#!/usr/bin/env bash
# Coverage-guided fuzzing of json-schema-check with libFuzzer (PLAN.md, stage
# 7; fuzz/README.md). Run it where cargo builds the validator (the
# maintainer's container):
#
#   tools/fuzz.sh build  [target...]                  # all targets by default
#   tools/fuzz.sh seed                                # the starting corpus
#   tools/fuzz.sh run    <target> [libFuzzer options...]
#   tools/fuzz.sh campaign WORKERS SLICE [target...]  # slices until STOP
#   tools/fuzz.sh replay <target> <file-or-dir>...
#   tools/fuzz.sh tmin   <target> <crash-file> [libFuzzer options...]
#   tools/fuzz.sh cmin   <target>                     # minimise corpus/<target>
#   tools/fuzz.sh hours                               # what has accumulated
#
# Targets: validate compile codegen bound number pattern (fuzz/fuzz_targets/).
#
# Variables, each optional:
#   FUZZ_WORK    where corpus/, artifacts/, logs/ and runs.log are (fuzz/)
#   FUZZ_TARGET  cargo's target directory (fuzz/target)
#   FUZZ_LOCK    a machine lock: held shared (flock -s) by each build and each
#                slice, so that neither overlaps a timed run, which holds it
#                exclusively
#   FUZZ_STOP    a file that, once there, ends every run within two seconds and
#                keeps a campaign from starting another (FUZZ_WORK/STOP)
#   FUZZ_SECONDS a run's length (60)
#   FUZZ_OPTIN   1: smalti-json's opt-in build, the counted one (AGENTS.md),
#                in a target directory of its own (FUZZ_TARGET-optin)
#
# `campaign` runs WORKERS processes, each taking the targets in turn for SLICE
# seconds a time, until STOP. The corpus and runs.log carry over, so a later
# campaign goes on where this one ended. A target with a crash under
# artifacts/ is passed over until the file is moved away (slow units, over 10 s,
# are kept there and stop nothing).
#
# No cargo-fuzz, as in smalti-json and es-regex. What it would do for a build
# is the RUSTFLAGS below, copied from es-regex's tools/fuzz.sh, whose header
# says which lines of cargo-fuzz 0.13.2 each comes from: --target, so that
# the flags skip build scripts, and --release. No sanitizer: the default
# build has no unsafe code, the harness none.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd -P)"
FUZZ="$ROOT/fuzz"
WORK="${FUZZ_WORK:-$FUZZ}"
STOP="${FUZZ_STOP:-$WORK/STOP}"
TARGET="${FUZZ_TARGET:-$FUZZ/target}"
TRIPLE="$(rustc -vV | sed -n 's/^host: //p')"
TARGETS="validate compile codegen bound number pattern"

FLAGS="-Cpasses=sancov-module"
FLAGS+=" -Cllvm-args=-sanitizer-coverage-level=4"
FLAGS+=" -Cllvm-args=-sanitizer-coverage-inline-8bit-counters"
FLAGS+=" -Cllvm-args=-sanitizer-coverage-pc-table"
FLAGS+=" -Cllvm-args=-sanitizer-coverage-trace-compares"
FLAGS+=" --cfg fuzzing"
FLAGS+=" -Cllvm-args=-simplifycfg-branch-fold-threshold=0"
FLAGS+=" -Cllvm-args=-sanitizer-coverage-stack-depth"
FLAGS+=" -Cdebug-assertions"
FLAGS+=" -Ccodegen-units=1"
# Not from cargo-fuzz: declares the cfg, so that check-cfg does not warn.
FLAGS+=" --check-cfg=cfg(fuzzing)"
if [ "${FUZZ_OPTIN:-0}" = 1 ]; then
  export RUSTC_BOOTSTRAP=1
  FLAGS+=" --cfg smalti_statefn --cfg smalti_unchecked --cfg smalti_unzeroed"
  TARGET+="-optin"
fi

die() { echo "fuzz.sh: $*" >&2; exit 1; }
check_target() { case " $TARGETS " in *" $1 "*) ;; *) die "unknown target '$1' ($TARGETS)" ;; esac; }
bin() { echo "$TARGET/$TRIPLE/release/$1"; }
built() { [ -x "$(bin "$1")" ] || die "$1 is not built; tools/fuzz.sh build $1"; }
# -F: flock becomes the command, so that its PID is the command's.
LOCKED=()
[ -z "${FUZZ_LOCK:-}" ] || LOCKED=(flock -F -s "$FUZZ_LOCK")
locked() { "${LOCKED[@]}" "$@"; }

max_len() {
  case "$1" in number) echo 512 ;; pattern) echo 1024 ;; *) echo 4096 ;; esac
}

options() {
  local t="$1"
  echo "-timeout=20 -rss_limit_mb=3000 -malloc_limit_mb=1500 -max_len=$(max_len "$t")"
}

cmd_build() {
  [ -d "$ROOT/vendor/fuzz/libfuzzer-sys-0.4.13" ] \
    || die "dependencies not vendored; run tools/fetch_fuzz_deps.sh (on the host)"
  local bins=()
  # shellcheck disable=SC2068
  for t in ${@:-$TARGETS}; do check_target "$t"; bins+=(--bin "$t"); done
  (cd "$FUZZ" && RUSTFLAGS="$FLAGS" locked cargo build --release --locked --target "$TRIPLE" \
    --target-dir "$TARGET" "${bins[@]}")
}

# One libFuzzer process, its output in a log, ended when STOP appears; a line
# in runs.log.
cmd_run() {
  local t="$1"; shift
  check_target "$t"; built "$t"
  if [ -e "$STOP" ]; then echo "fuzz.sh: $STOP is there" >&2; return 0; fi
  mkdir -p "$WORK/corpus/$t" "$WORK/artifacts/$t" "$WORK/logs"
  local log start rc=0 pid dict=()
  log="logs/$t-$(date +%Y%m%d-%H%M%S)-$$-$RANDOM.log"
  start=$(date +%s)
  case "$t" in number | pattern) ;; *) dict=(-dict="$FUZZ/schema.dict") ;; esac
  # shellcheck disable=SC2046
  "${LOCKED[@]}" "$(bin "$t")" $(options "$t") -max_total_time="${FUZZ_SECONDS:-60}" \
    -print_final_stats=1 "${dict[@]}" -artifact_prefix="$WORK/artifacts/$t/" \
    "$@" "$WORK/corpus/$t" > "$WORK/$log" 2>&1 &
  pid=$!
  while kill -0 "$pid" 2>/dev/null; do
    if [ -e "$STOP" ]; then kill -TERM "$pid" 2>/dev/null || true; fi
    sleep 1
  done
  wait "$pid" || rc=$?
  local execs last
  execs=$(sed -n 's/^stat::number_of_executed_units: *//p' "$WORK/$log" | tail -1)
  last=$(grep -aE '^#[0-9]+' "$WORK/$log" | tail -1 || true)
  [ -n "$execs" ] || execs=$(echo "$last" | sed -n 's/^#\([0-9]*\).*/\1/p')
  echo "$(date -Is) $t $(($(date +%s) - start))s rc=$rc execs=${execs:-0}" \
    "$(echo "$last" | grep -oE '(cov|ft|corp): [0-9]+' | tr -d ' ' | tr '\n' ' ')$log" \
    | tee -a "$WORK/runs.log"
  return "$rc"
}

campaign_worker() {
  local w="$1" slice="$2" i="$1" idle=0; shift 2
  local ts=("$@")
  while [ ! -e "$STOP" ]; do
    local t="${ts[$((i % ${#ts[@]}))]}"
    i=$((i + 1))
    if ls "$WORK/artifacts/$t" 2>/dev/null | grep -qv "^slow-unit"; then
      idle=$((idle + 1))
      if [ "$idle" -ge "${#ts[@]}" ]; then echo "worker $w: every target has a finding"; return 0; fi
      continue
    fi
    idle=0
    FUZZ_SECONDS="$slice" cmd_run "$t" > /dev/null || [ -e "$STOP" ] || echo "FINDING $t: $WORK/artifacts/$t"
  done
}

cmd_campaign() {
  local workers="$1" slice="$2"; shift 2
  # shellcheck disable=SC2206
  local ts=(${@:-$TARGETS})
  for t in "${ts[@]}"; do check_target "$t"; built "$t"; done
  for w in $(seq 0 $((workers - 1))); do campaign_worker "$w" "$slice" "${ts[@]}" & done
  wait
}

cmd_replay() {
  local t="$1"; shift
  check_target "$t"; built "$t"
  # Each input once, through the same entry point as fuzzing; no mutation.
  # shellcheck disable=SC2046
  find "$@" -type f -print0 | locked xargs -0 -r -n 500 "$(bin "$t")" $(options "$t") 2>&1 \
    | grep -aE "^(==|SUMMARY)|panicked|^ *(left|right|dialect|instance|https)" && return 1
  echo "replay $t: clean" >&2
}

cmd_tmin() {
  local t="$1" crash="$2"; shift 2; check_target "$t"; built "$t"
  # shellcheck disable=SC2046
  locked "$(bin "$t")" -minimize_crash=1 $(options "$t") -runs=200000 \
    -exact_artifact_path="$crash.min" "$@" "$crash" 2>&1 | tail -5
  echo "minimised: $crash.min" >&2
}

cmd_cmin() {
  local t="$1"; check_target "$t"; built "$t"
  local dir="$WORK/corpus/$t"
  mkdir -p "$dir.min"
  # shellcheck disable=SC2046
  locked "$(bin "$t")" -merge=1 $(options "$t") "$dir.min" "$dir" 2>&1 | tail -3
  rm -rf "$dir"
  mv "$dir.min" "$dir"
  echo "$dir: $(find "$dir" -type f | wc -l) files" >&2
}

# The starting corpus: the test suite's schemas and instances, the tuning
# set's (never the held-out set's), and inputs for the generator, written by
# seedgen (fuzz/src/bin/seedgen.rs), then merged into each target's corpus,
# keeping what adds coverage. Third-party data is not committed, so neither
# is the corpus.
cmd_seed() {
  for t in $TARGETS; do built "$t"; done
  local raw="$WORK/corpus/_seed"
  rm -rf "$raw"
  (cd "$FUZZ" && locked cargo run --release --locked --quiet --bin seedgen \
    --target-dir "$TARGET-tools" -- "$ROOT" "$raw")
  for t in $TARGETS; do
    local from=case
    case "$t" in number | pattern | bound) from="$t" ;; esac
    mkdir -p "$WORK/corpus/$t"
    # shellcheck disable=SC2046
    locked "$(bin "$t")" -merge=1 $(options "$t") -max_len=16384 "$WORK/corpus/$t" "$raw/$from" 2>&1 \
      | grep -aE "MERGE-OUTER: (the|[0-9]+ new)|panicked|SUMMARY" | tail -3
  done
  rm -rf "$raw"
}

cmd_hours() {
  awk '{ s = $3; sub("s", "", s); split($5, e, "="); n[$2]++; sec[$2] += s; ex[$2] += e[2]; bad[$2] += ($4 != "rc=0"); c[$2] = $6 " " $7 " " $8 }
    END { for (t in n) printf "%-9s %4d runs %7.2f h %12d executions, %d findings, last: %s\n", t, n[t], sec[t] / 3600, ex[t], bad[t], c[t] }' \
    "$WORK/runs.log"
}

case "${1:-}" in
  build) shift; cmd_build "$@" ;;
  seed) cmd_seed ;;
  run) shift; [ $# -ge 1 ] || die "run <target> [options]"; cmd_run "$@" ;;
  campaign) shift; [ $# -ge 2 ] || die "campaign WORKERS SLICE [target...]"; cmd_campaign "$@" ;;
  replay) shift; [ $# -ge 2 ] || die "replay <target> <file-or-dir>..."; cmd_replay "$@" ;;
  tmin) shift; [ $# -ge 2 ] || die "tmin <target> <crash>"; cmd_tmin "$@" ;;
  cmin) shift; [ $# -eq 1 ] || die "cmin <target>"; cmd_cmin "$@" ;;
  hours) cmd_hours ;;
  *) sed -n '2,40p' "$0"; exit 2 ;;
esac

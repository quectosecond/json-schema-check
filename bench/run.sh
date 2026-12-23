#!/usr/bin/env bash
# One timed process of the benchmark: one side, one binary, both sets.
#
#   bench/run.sh <machine> <session> <run> <side> [binary]
#
# side: jsc, js, jsfast, jsm or jscg (bench/src/main.rs). binary: a copy of the
# harness in bench/out/<machine>/ (bench/build.sh: jscb-a the default
# build, jsco-a the opt-in build, jscm-a the one with `jsm`, jscg-a the one
# with `jscg`, jscu-a the user's build of it, which has the scored rows
# alone; each -b is its A/A copy, the same bytes under a name of the same
# length; default jscb-a). Writes
# bench/out/<machine>/<session>/<side>.<binary>.<run>.txt.
#
# Two knobs (README.md, "Sessions"; PLAN.md, Decisions, 2026-11-07), the
# same for every process of a session: ROWS=scored times the scored rows
# alone (validate and total: `jsc-bench ab`), for every A/B outside a goal
# table; SETS=routine times the routine subsample (sets/routine/, written
# by routine_sets.sh), for routine A/Bs; SETS=smoke a handful of cases, for
# trying a session's chain and never for a figure. The defaults, ROWS=all and
# SETS=full, are a goal table's; a session before a merge keeps SETS=full.
# Each knob changes the arguments' length, so a session is compared only
# with sessions of the same knobs.
#
# A session interleaves these processes, each side once per run, for three
# runs at least, and `tables` (bench/src/bin/tables.rs) reads it:
#
#   for run in 1 2 3; do for p in "jsc jsco-a" "js jsco-a" "jsc jscb-a" "js jscb-a"; do
#     bench/run.sh zen3 main "$run" $p
#   done; done
#
# smalti-json's method (its bench/quiet.sh and AGENTS.md, "Before
# believing a benchmark"): before each process, wait until the one-minute
# load average is below QUIET_LOAD (default 1.5), giving up after
# QUIET_WAIT seconds (default 1800); run the binary under `env -i` with one
# fixed minimal environment (the environment's size moves every stack
# address), through a name and with arguments of fixed length (the path's
# length alone moved smalti-json's rows 7%, its round 132), pinned to one
# core, BENCH_CPU (default 4, the core smalti-json's Zen 3 tables use).
# Each file's first line records the load, the core, the time, the knobs
# and the kernel (`uname -r`; in a container, the host's), before the
# binary starts (Decision 2026-11-10, PLAN.md).
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"
[ $# -ge 4 ] || { sed -n '2,12p' "$0" >&2; exit 2; }
machine=$1 session=$2 run=$3 side=$4 bin=${5:-jscb-a}
case $side in jsc|js|jsfast|jsm|jscg) ;; *) echo "side is jsc, js, jsfast, jsm or jscg" >&2; exit 2 ;; esac
case ${ROWS:-all} in all) cmd=run ;; scored) cmd=ab ;; *) echo "ROWS is all or scored" >&2; exit 2 ;; esac
case ${SETS:-full} in full) sets=sets ;; routine|smoke) sets=sets/$SETS ;; *) echo "SETS is full, routine or smoke" >&2; exit 2 ;; esac
[ -f "$sets/tuning.txt" ] || { echo "no bench/$sets/tuning.txt: routine_sets.sh writes it" >&2; exit 1; }
[ -x "out/$machine/$bin" ] || { echo "no bench/out/$machine/$bin: bench/build.sh puts it there" >&2; exit 1; }
mkdir -p "out/$machine/$session"

wait_quiet() {
  [ "${QUIET:-1}" = 0 ] && return 0
  local max="${QUIET_LOAD:-1.5}" limit="${QUIET_WAIT:-1800}" waited=0 l
  while :; do
    l=$(cut -d' ' -f1 /proc/loadavg)
    if awk -v l="$l" -v m="$max" 'BEGIN { exit !(l < m) }'; then
      [ "$waited" -gt 0 ] && echo "quiet after ${waited}s (load $l)" >&2
      return 0
    fi
    if [ "$waited" -ge "$limit" ]; then
      echo "machine not quiet: load $l >= $max after ${waited}s; stopping" >&2
      exit 3
    fi
    [ "$waited" -eq 0 ] && echo "waiting for a quiet machine (load $l >= $max)..." >&2
    sleep 15
    waited=$((waited + 15))
  done
}

wait_quiet
cd "out/$machine"
log="$session/$side.$bin.$run.txt"
{
  echo "# load $(cut -d' ' -f1-3 /proc/loadavg) cpu ${BENCH_CPU:-4} $(date -u +%FT%TZ) rows=${ROWS:-all} sets=${SETS:-full} kernel $(uname -r)"
  env -i PATH=/usr/bin:/bin LANG=C taskset -c "${BENCH_CPU:-4}" \
    "./$bin" "$cmd" "$side" ../../../data/bench "../../$sets/tuning.txt" "../../$sets/heldout.txt"
} > "$log"
echo "bench/out/$machine/$log" >&2

#!/usr/bin/env bash
# The controls of the fuzz targets (fuzz/README.md): a one-line fault planted
# in the library for each target, which the target must find.
#
# For each control: a copy of this checkout's sources under OUT/<name>, the
# fault applied with sed (exactly one line must change), the target built in it
# and run on the corpus in FUZZ_WORK (tools/fuzz.sh) for at most
# FUZZ_SECONDS (300). OUT/controls.txt gets a line a control: what the target
# said and after how long, or NOT FOUND. With no change at all (`none-TARGET`)
# a target must find nothing in the same time. Run it where cargo builds the
# validator, FUZZ_WORK and FUZZ_LOCK as for tools/fuzz.sh:
#
#   tools/fuzz_controls.sh OUT [CONTROL...]     (default: all but none-*)
set -uo pipefail
[ $# -ge 1 ] || { sed -n '2,15p' "$0" >&2; exit 2; }
mkdir -p "$1"
out=$(realpath "$1")
root=$(cd "$(dirname "$0")/.." && pwd -P)
work=$(realpath "${FUZZ_WORK:-$root/fuzz}")
shift

# name, file, the target, sed script.
CONTROLS=(
  # What `unevaluatedProperties` evaluated is not passed on.
  "unevaluated-kept|src/validate.rs|validate|s/^        a.props.set_all(v.len());$//"
  # A malformed escape in a reference's fragment, cut without looking.
  "escape-cut|src/uri.rs|compile|s/let hex = s.get(i + 1..i + 3)?;/let hex = \&s[i + 1..i + 3];/"
  # A sign taken for a hexadecimal digit, a fault this package's writing found.
  "escape-sign|src/uri.rs|compile|s/if !hex.bytes().all(|h| h.is_ascii_hexdigit()) {/if hex.is_empty() {/"
  # A name looked for by another byte than the one its names are grouped by.
  "switch-byte|src/codegen/decide.rs|codegen|s/(len, Among::Byte { at, bytes })/(len, Among::Byte { at: at.saturating_sub(1), bytes })/"
  # The generated code leaves the bound's neighbourhood to the runtime too
  # late: past the bound. (A margin of nothing gives the same verdicts; the
  # tests of codegen-tests/ see that one.)
  "margin|src/codegen/decide.rs|bound|s/^const LIMIT: u32 = MAX_DEPTH as u32 - MARGIN;/const LIMIT: u32 = MAX_DEPTH as u32 + MARGIN;/"
  # A subschema past the depth bound holds.
  "depth-holds|src/validate.rs|bound|/fn refuse(/,/^    }/ s/^        false$/        deep/"
  # Decimals of 16 and 17 digits taken for their `f64`'s shortest spelling.
  "digits|src/num.rs|number|s/^    sig <= 15 \&\& f.is_normal()/    sig <= 17 \&\& f.is_normal()/"
  # `a.*b` finds its second literal in the first.
  "gap|src/ecma.rs|pattern|s/line\[i + a.len()..\].contains/line[i..].contains/"
)
for t in validate compile codegen bound number pattern; do CONTROLS+=("none-$t||$t|"); done

names=("$@")
if [ ${#names[@]} -eq 0 ]; then
  for c in "${CONTROLS[@]}"; do case "$c" in none-*) ;; *) names+=("${c%%|*}") ;; esac; done
fi

one() {
  local name=$1 spec="" c
  for c in "${CONTROLS[@]}"; do [ "${c%%|*}" = "$name" ] && spec=$c; done
  [ -n "$spec" ] || { echo "$name: no such control"; return; }
  local file target script d=$out/$name/json-schema-check
  IFS='|' read -r _ file target script <<< "$spec"
  rm -rf "${out:?}/$name"
  mkdir -p "$d/codegen-tests" "$d/bench"
  (cd "$root" && cp -r Cargo.toml Cargo.lock rust-toolchain.toml .cargo src tools "$d/" \
    && cp codegen-tests/tree.rs codegen-tests/design.rs "$d/codegen-tests/" \
    && mkdir -p "$d/fuzz" && cp -r fuzz/Cargo.toml fuzz/Cargo.lock fuzz/.cargo fuzz/src \
      fuzz/fuzz_targets fuzz/schema.dict "$d/fuzz/")
  local link
  for link in data vendor; do ln -s "$(realpath "$root/$link")" "$d/$link"; done
  for link in smalti-json es-regex; do ln -s "$(realpath "$root/../$link")" "$out/$name/$link"; done
  if [ -n "$file" ]; then
    sed -i "$script" "$d/$file"
    local changed
    changed=$(diff "$root/$file" "$d/$file" | grep -c '^[<>]')
    case "$changed" in 1 | 2) ;; *) echo "$name: the fault changed $changed lines: not run"; return ;; esac
    diff "$root/$file" "$d/$file" > "$out/$name/fault.diff"
  fi
  # The corpus is only read: what is new goes to the control's own.
  export FUZZ_WORK=$out/$name/work FUZZ_SECONDS=${FUZZ_SECONDS:-300}
  if ! FUZZ_TARGET="$out/target" "$d/tools/fuzz.sh" build "$target" > "$out/$name/build.log" 2>&1; then
    echo "$name: does not build"
    return
  fi
  local line log
  line=$(FUZZ_TARGET="$out/target" "$d/tools/fuzz.sh" run "$target" "$work/corpus/$target")
  log=$(echo "$line" | grep -o 'logs/.*')
  local how
  how=$(grep -aA2 -m1 'panicked at' "$FUZZ_WORK/$log" | tr '\n' ' ' | cut -c1-260)
  case "$line" in
    "" | *rc=72*) echo "$name: stopped" ;;
    *rc=0*) echo "$name: NOT FOUND by $target ($(echo "$line" | cut -d' ' -f3-5))" ;;
    *) echo "$name: found by $target ($(echo "$line" | cut -d' ' -f3-5)): $how" ;;
  esac
}

: > "$out/controls.txt"
export FUZZ_STOP=${FUZZ_STOP:-$work/STOP}
for n in "${names[@]}"; do
  [ ! -e "$FUZZ_STOP" ] || { echo "$FUZZ_STOP is there: $n and after it not run"; break; }
  (one "$n") | tee -a "$out/controls.txt"
done

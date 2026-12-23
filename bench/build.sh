#!/usr/bin/env bash
# Builds the harness for timing and puts the binary and its A/A copy where
# bench/run.sh runs them, with a record of what was built.
#
#   bench/build.sh <machine> [default|optin|macros|codegen|user]
#
# The builds (PLAN.md, Decisions, 2026-11-04), each a binary of its own:
#   default  on smalti-json's default build (no --cfg): jscb-a, jscb-b.
#   optin    on smalti-json's opt-in build, the one that counts: its
#            state-function reader with U1, U3 and Z1, `--cfg smalti_statefn
#            --cfg smalti_unchecked --cfg smalti_unzeroed`, with
#            RUSTC_BOOTSTRAP=1 (smalti-json's counted build), the same
#            flags on every target. `smalti_unchecked` compiles U3 on
#            x86-64 and aarch64 and U1 on aarch64 (since smalti-json's
#            17ad21c; at its 0.1.0, c505c1f, U1 alone, so nothing on
#            x86-64): jsco-a, jsco-b.
#   macros   the default build with jsonschema's compile-time validators,
#            the `jsm` side (`--features macros`, src/jsm.rs): jscm-a,
#            jscm-b. It first writes the schemas the macro compiles
#            (`jsc-bench gen`, with the default build's binary, so build
#            that first).
#   codegen  the opt-in build with json-schema-check's generated validators,
#            the `jscg` side (`--features codegen`, src/jscg.rs): jscg-a,
#            jscg-b. It first writes the modules (`cg-sets harness`, the
#            default build's too, into out/jscg/).
#   user     the same modules as a user builds them: the crate user/, on
#            smalti-json's default build under Cargo's default release
#            profile: jscu-a, jscu-b.
# RUSTFLAGS: the caller's (a code layout, say), to which the machine flags
# of smalti-json's counted build are added, for every binary alike
# (Decision 2026-11-04, PLAN.md, open question 12): smalti-json's
# bench/machine.sh finds the machine file by the CPU, and its flags for the
# opt-in build (SMALTI_RUSTFLAGS_STATEFN) are taken, whatever this build's
# kind. They are none on Zen 3 and none on the N2, so no binary has
# `-C target-cpu=native` and neither side gets an edge from it. Both sides
# are one binary, so they get the same flags. Each build has its
# own target directory (target/, target/optin/, target/macros/). Writes
# bench/out/<machine>/<binary>-a, its byte-identical copy <binary>-b, and
# build-<build>.txt: the compiler, the flags, the binary's md5, and the
# commit of json-schema-check and of the smalti-json and es-regex
# checkouts it was built from, each marked "+dirty" if its tree had
# uncommitted changes (AGENTS.md: a measurement is taken on committed trees
# and names them).
# It refuses to build unless es-regex is the commit ../es-regex.pin names
# (PLAN.md, Decisions, 2026-11-16): the directory Cargo.toml's `[patch]`
# names, a git checkout at that commit with its tracked files unchanged, or
# a `git archive` copy of it (its .archive-commit). tests/pin.rs checks that
# the lockfiles name the same commit.
# N2BUILD=cross or native builds the N2's binaries in the form that is the
# same bytes whichever machine builds them and wherever the trees lie
# (METRICS.md, "Building the N2's binaries on Zen 3"): `--target
# aarch64-unknown-linux-gnu`, through cross/rustc-wrapper (cargo's
# host-dependent hashes replaced, the trees' paths mapped to /src), with the
# N2's machine flags. `cross` builds them on another machine and links them
# with cross/n2-gcc, the N2's link on the copy of its libraries and linker
# script that cross/setup.sh puts in N2SYSROOT (default out/xc); `native`
# builds them on the N2 with its own cc, the same bytes. The binary is
# written as without N2BUILD, and the record says which. The macros build
# runs `gen` with GEN, a harness binary that runs here (the schemas it
# writes do not depend on the machine); codegen and user take theirs from
# GEN too, a `cg-sets` of this tree that runs here.
# GEN_SETS: the set lists whose schemas are written (default both sets).
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"
[ $# -ge 1 ] && [ $# -le 2 ] || { sed -n '2,5p' "$0" >&2; exit 2; }
machine=$1 build=${2:-default}
out="out/$machine"
pin=$(grep -v '^[[:space:]]*\(#\|$\)' ../es-regex.pin | tr -d '[:space:]')
er_dir=$(sed -n 's/^es-regex[[:space:]]*=.*path[[:space:]]*=[[:space:]]*"\([^"]*\)".*/\1/p' Cargo.toml)
er_head= er_dirty=
if [ -e "$er_dir/.git" ]; then
  er_head=$(git -C "$er_dir" --no-optional-locks rev-parse HEAD 2>/dev/null) || er_head=
  er_dirty=$(git -C "$er_dir" --no-optional-locks status --porcelain --untracked-files=no 2>/dev/null | head -c1) || er_dirty=?
elif [ -f "$er_dir/.archive-commit" ]; then
  er_head=$(tr -d '[:space:]' < "$er_dir/.archive-commit")
fi
if [ ${#er_head} -lt 7 ] || [ "${pin#"$er_head"}" = "$pin" ] || [ -n "$er_dirty" ]; then
  echo "es-regex ($er_dir) is at ${er_head:-an unknown commit}${er_dirty:++dirty}, not the pinned $pin (es-regex.pin): refusing to build" >&2
  exit 1
fi
cargo_target=() n2b= package=() program=jsc-bench
read -ra gen_sets <<< "${GEN_SETS:-sets/tuning.txt sets/heldout.txt}"
case ${N2BUILD:-} in
  '') ;;
  cross|native)
    n2b=$N2BUILD
    export BENCH_MACHINE=odroid-n2 RUSTC_WRAPPER=$PWD/cross/rustc-wrapper
    cargo_target=(--target aarch64-unknown-linux-gnu)
    repo=$(cd .. && pwd -P)
    # the three trees as cargo names them: this one, and its parent's
    # smalti-json and es-regex (Cargo.toml's paths)
    XC_REMAP="$(dirname "$repo")=/src
$repo=/src/json-schema-check"
    export XC_REMAP
    if [ "$n2b" = cross ]; then
      sys=$(cd "${N2SYSROOT:-out/xc}" && pwd)
      [ -s "$sys/ld.x" ] && [ -d "$sys/sysroot" ] || { echo "no N2 libraries in $sys: bench/cross/setup.sh first" >&2; exit 1; }
      export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=$PWD/cross/n2-gcc \
        XC_SYSROOT=$sys/sysroot XC_LDSCRIPT=$sys/ld.x
    fi
    ;;
  *) echo "N2BUILD is cross or native" >&2; exit 2 ;;
esac
# shellcheck source=/dev/null
source ../../smalti-json/bench/machine.sh
flags=${RUSTFLAGS:-}
features=()
case $build in
  default) bin=jscb target=target ;;
  optin)
    bin=jsco target=target/optin
    flags="$flags${flags:+ }--cfg smalti_statefn --cfg smalti_unchecked --cfg smalti_unzeroed"
    export RUSTC_BOOTSTRAP=1
    ;;
  macros)
    bin=jscm target=target/macros
    features=(--features macros)
    gen=${GEN:-$out/jscb-a}
    [ "$n2b" = cross ] && [ -z "${GEN:-}" ] && { echo "N2BUILD=cross: GEN names a harness binary that runs here (it writes the schemas)" >&2; exit 1; }
    [ -x "$gen" ] || { echo "no $gen: bench/build.sh $machine default first (it writes the schemas)" >&2; exit 1; }
    "$gen" gen ../data/bench out/jsm "${gen_sets[@]}"
    # Draft 7's content keywords are asserted on no side (src/main.rs,
    # js_build); the macro asserts them unless it is given checks of its own.
    # Written here and not by `gen`, which every harness binary holds.
    if grep -lq '"contentEncoding"' out/jsm/s*.json; then
      echo "a schema has contentEncoding, which the macro would assert in draft 7: turn it off here as contentMediaType is" >&2; exit 1
    fi
    sed -i 's|^    draft = Draft7,$|&\n    content_media_types = { "application/json" => crate::jsm::compiled::not_asserted },|' out/jsm/cases.rs
    printf '\npub fn not_asserted(_: &str) -> bool {\n    true\n}\n' >> out/jsm/cases.rs
    ;;
  codegen|user)
    if [ "$build" = codegen ]; then
      bin=jscg target=target/codegen
      features=(--features codegen)
      flags="$flags${flags:+ }--cfg smalti_statefn --cfg smalti_unchecked --cfg smalti_unzeroed"
      export RUSTC_BOOTSTRAP=1
    else
      bin=jscu target=target/user program=jsc-user
      package=(--manifest-path user/Cargo.toml)
    fi
    gen=${GEN:-target/${n2b:+aarch64-unknown-linux-gnu/}release/cg-sets}
    [ "$n2b" = cross ] && [ -z "${GEN:-}" ] && { echo "N2BUILD=cross: GEN names a cg-sets of this tree that runs here (it writes the modules)" >&2; exit 1; }
    [ -x "$gen" ] || { echo "no $gen: bench/build.sh $machine default first (it writes the modules)" >&2; exit 1; }
    "$gen" harness out/jscg ../data/bench "${gen_sets[@]}"
    ;;
  *) echo "build is default, optin, macros, codegen or user" >&2; exit 2 ;;
esac
extra=$(smalti_machine_rustflags statefn)
RUSTFLAGS="$flags${extra:+${flags:+ }$extra}"
export RUSTFLAGS
cargo build --release --locked "${package[@]}" --target-dir "$target" "${cargo_target[@]}" "${features[@]}"
built=$target/${n2b:+aarch64-unknown-linux-gnu/}release/$program
mkdir -p "$out"
cp "$built" "$out/$bin-a"
cp "$built" "$out/$bin-b"
rev() { # repository: its HEAD, +dirty if its tracked files differ from it
  local c d
  if c=$(git -C "$1" --no-optional-locks rev-parse --short=12 HEAD 2>/dev/null); then
    d=$(git -C "$1" --no-optional-locks status --porcelain --untracked-files=no 2>/dev/null | head -c1)
    echo "$c${d:++dirty}"
  elif [ -f "$1/.archive-commit" ]; then
    # a copy made by `git archive` (a machine without the repository),
    # with the commit written beside it
    echo "$(cat "$1/.archive-commit") (git archive)"
  else
    echo unknown
  fi
}
{
  echo "built $(date -u +%FT%TZ): $build ($bin-a)"
  echo "rustc: $(rustc --version)"
  echo "RUSTFLAGS: \"$RUSTFLAGS\""
  echo "RUSTC_BOOTSTRAP: \"${RUSTC_BOOTSTRAP:-}\""
  echo "features: \"${features[*]}\""
  case $build in codegen|user)
    echo "modules: $(grep -c '^include!' out/jscg/cases.rs), md5 $(cd out/jscg && sed -n 's/^include!("\(.*\)");$/\1/p' cases.rs | xargs cat cases.rs | md5sum | cut -c1-12)" ;;
  esac
  if [ -n "$n2b" ]; then
    echo "N2BUILD: $n2b on $(uname -m), aarch64-unknown-linux-gnu, cross/rustc-wrapper $(md5sum < cross/rustc-wrapper | cut -c1-12)"
    if [ "$n2b" = cross ]; then
      echo "linker: cross/n2-gcc $(md5sum < cross/n2-gcc | cut -c1-12), $(${XC_LD:-aarch64-linux-gnu-ld} --version | head -1), N2 files $(md5sum < "$sys/versions.txt" | cut -c1-12)"
    fi
  fi
  echo "json-schema-check: $(rev ..)"
  echo "smalti-json: $(rev ../../smalti-json)"
  echo "es-regex: $(rev "$er_dir") (pinned $pin)"
  echo "jsonschema: $(awk '/^name = "jsonschema"$/ { getline; print $3 }' Cargo.lock | tr -d '"')"
  echo "md5: $(md5sum < "$out/$bin-a" | cut -c1-12)"
} > "$out/build-$build.txt"
cat "$out/build-$build.txt"

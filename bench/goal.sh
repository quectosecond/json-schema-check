#!/usr/bin/env bash
# One session of a goal table of the generated code (CODEGEN.md, "A goal
# table" and "The protocol"): every side's processes, interleaved run by
# run, the order reversed on even runs.
#
#   bench/goal.sh <machine> <d16|f64> <session> [runs]
#
# machine: a directory of bench/out/ with one layout's binaries, as
# bench/build.sh writes them: jsco-a (optin), jscg-a (codegen) and jscm-a
# (macros), and jscu-a (user) where the session has the user-build column.
# The layout says what is timed (it does not choose the binaries):
#   d16  every row of `jscg` and the control (`jsc` in jscg-a), of `jsc` and
#        `js` in jsco-a, and of `jsm`; with jscu-a, its two sides' scored
#        rows as well.
#   f64  the scored rows of `jscg`, `jsc`, `js` and `jsm`, the control left
#        out.
# Three runs by default. LOCK, a file: each timed process holds it
# (flock), so that no other user of the machine's lock overlaps one. SETS,
# BENCH_CPU and QUIET_* are run.sh's. Before the first process and after
# the last, each binary is checked against its build's record
# (build-<kind>.txt). `tables goal bench/out/<machine>/<session>` reads it.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"
[ $# -ge 3 ] && [ $# -le 4 ] || { sed -n '2,7p' "$0" >&2; exit 2; }
machine=$1 layout=$2 session=$3 runs=${4:-3}
out=out/$machine
[ ! -e "$out/$session" ] || { echo "bench/$out/$session exists: a session is timed once, into a directory of its own" >&2; exit 1; }
kinds="jsco-a:optin jscg-a:codegen jscm-a:macros"
case $layout in
  d16)
    list="all:jscg:jscg-a all:jsc:jscg-a all:jsc:jsco-a all:js:jsco-a all:jsm:jscm-a"
    if [ -e "$out/jscu-a" ]; then
      kinds="$kinds jscu-a:user"
      list="$list scored:jscg:jscu-a scored:jsc:jscu-a"
    fi
    ;;
  f64) list="scored:jscg:jscg-a scored:jsc:jsco-a scored:js:jsco-a scored:jsm:jscm-a" ;;
  *) echo "layout is d16 or f64" >&2; exit 2 ;;
esac
recorded() { # every binary is the one its record names
  local k bin want got
  for k in $kinds; do
    bin=${k%%:*}
    want=$(sed -n 's/^md5: //p' "$out/build-${k#*:}.txt")
    got=$(md5sum < "$out/$bin" | cut -c1-12)
    [ -n "$want" ] && [ "$want" = "$got" ] || { echo "bench/$out/$bin is $got, its record says ${want:-nothing}" >&2; exit 1; }
  done
}
recorded
echo "start $machine $layout $session runs=$runs sets=${SETS:-full} $(date -u +%FT%TZ)"
for ((run = 1; run <= runs; run++)); do
  order=$list
  [ $((run % 2)) = 1 ] || order=$(tr ' ' '\n' <<< "$list" | tac | tr '\n' ' ')
  for p in $order; do
    IFS=: read -r rows side bin <<< "$p"
    ROWS=$rows ${LOCK:+flock "$LOCK"} ./run.sh "$machine" "$session" "$run" "$side" "$bin"
  done
done
recorded
echo "end $machine $layout $session $(date -u +%FT%TZ)"

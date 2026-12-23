#!/usr/bin/env bash
# The long run of the differential of generated code against the
# interpreter (CODEGEN.md, step 10.5; codegen-tests/diff/). Runs the
# batches of BATCHES, one line each (`DESIGN@PART,PART;DESIGN@PART...`, as
# codegen-tests/build.rs reads JSC_CG_DIFF; `#` starts a comment), on WORKERS
# workers, each taking the next batch none has taken and building
# codegen-tests for it in a target directory of its own
# under OUT, then running tests/diff.rs on it (a batch's build time and
# peak memory in its log). Every batch's output goes
# to OUT/batch-<n>.log; OUT/summary.txt gets one line a batch (its parts'
# lines, or FAILED with the step) and, at the end, the totals. Run it where
# cargo builds the validator (the maintainer's container):
#
#   tools/cg_diff.sh BATCHES OUT WORKERS
#
# Exits 1 if a batch failed to build or found a disagreement.
set -uo pipefail
[ $# -eq 3 ] || { sed -n '2,15p' "$0" >&2; exit 2; }
batches=$(realpath "$1") out=$2 workers=$3
pkg=$(cd "$(dirname "$0")/../codegen-tests" && pwd)
mkdir -p "$out"
out=$(realpath "$out")
grep -v '^[[:space:]]*\(#\|$\)' "$batches" > "$out/batches.txt"
: > "$out/summary.txt"
rm -rf "$out"/claim-*
total=$(wc -l < "$out/batches.txt")
echo "start $(date -u +%FT%TZ): $total batches, $workers workers" >> "$out/summary.txt"

worker() {
  local w=$1 n=0 line log  # a worker takes the next batch no worker has claimed
  while IFS= read -r line; do
    n=$((n + 1))
    mkdir "$out/claim-$n" 2>/dev/null || continue
    log=$out/batch-$n.log
    {
      echo "batch $n: $line"
      echo "start $(date -u +%T)"
    } > "$log"
    if ! (cd "$pkg" && JSC_CG_DIFF="$line" /usr/bin/time -f "build: %e s, peak %M KB" cargo build --release --locked --tests \
          --target-dir "$out/target-$w") >> "$log" 2>&1; then
      echo "batch $n FAILED (build): $line" >> "$out/summary.txt"
      continue
    fi
    echo "built $(date -u +%T)" >> "$log"
    if (cd "$pkg" && JSC_CG_DIFF="$line" cargo test --release --locked --target-dir "$out/target-$w" \
          --test diff -- --nocapture) >> "$log" 2>&1; then
      grep '^diff ' "$log" | grep -v '^diff total' | sed "s/^/batch $n: /" >> "$out/summary.txt"
    else
      echo "batch $n FAILED (test): $line" >> "$out/summary.txt"
      grep '^diff ' "$log" | sed "s/^/batch $n: /" >> "$out/summary.txt"
    fi
    echo "end $(date -u +%T)" >> "$log"
  done < "$out/batches.txt"
}

for w in $(seq 0 $((workers - 1))); do
  worker "$w" &
done
wait

# The totals over every part's line.
awk '/^batch [0-9]+: diff / && !/diff total/ {
       for (i = 1; i <= NF; i++) if ($i ~ /^[0-9]+[,)]*$/) { v = $i; gsub(/[,)]/, "", v); x[++k] = v }
       s += x[1]; c += x[2]; r += x[3]; runs += x[4]; inv += x[5]; d += x[6]; parts++; k = 0
     }
     /FAILED/ { failed++ }
     END { printf "total: parts %d, schemas %d (verdict code %d, refused %d), instance runs %d (invalid %d), disagreements %d, batches failed %d\n",
                  parts, s, c, r, runs, inv, d, failed + 0 }' "$out/summary.txt" >> "$out/summary.txt"
echo "end $(date -u +%FT%TZ)" >> "$out/summary.txt"
tail -2 "$out/summary.txt"
! grep -q 'FAILED\|disagreements [1-9]' "$out/summary.txt"

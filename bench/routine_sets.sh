#!/usr/bin/env bash
# Writes sets/routine/tuning.txt and sets/routine/heldout.txt, the routine
# A/B subsample of the two sets (README.md, "Sessions"; PLAN.md, Decisions,
# 2026-11-07), from sets/tuning.txt, sets/heldout.txt and sets/pool.txt:
#
#   bench/routine_sets.sh        # deterministic
#
# Of each set it keeps every case but SchemaStore's draft 7 ones, and of
# SchemaStore's draft 7 schemas the first 50 by the split's own key,
# sha256("<seed>\n<name>") with the seed the set lists name: jsonschema's
# cases, the 2020-12 and 2019-09 schemas (few, and the drafts' own paths)
# and 50 draft 7 schemas a set, about a third of the cases. The lists are
# committed; rerun this after select_sets rewrites the full ones.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"
KEEP=50
seed=$(sed -n "s/^# Seed: '\(.*\)'\.$/\1/p" sets/tuning.txt)
[ -n "$seed" ] || { echo "no seed in sets/tuning.txt" >&2; exit 1; }
mkdir -p sets/routine
for set in tuning heldout; do
  # The set's draft 7 schemas in key order, the first $KEEP of them.
  keep=$(awk -v s="$set" '$1 == s && $3 == "[draft" && $4 == "7]" { print $2 }' sets/pool.txt |
    while read -r name; do
      printf '%s %s\n' "$(printf '%s\n%s' "$seed" "$name" | sha256sum | cut -d' ' -f1)" "$name"
    done | LC_ALL=C sort | head -n "$KEEP" | cut -d' ' -f2 | tr '\n' ' ')
  d7=$(awk -v s="$set" '$1 == s && $3 == "[draft" && $4 == "7]" { print $2 }' sets/pool.txt | tr '\n' ' ')
  {
    echo "# Written by bench/routine_sets.sh from sets/$set.txt; do not edit."
    echo "# The routine A/B subsample: every case but SchemaStore's draft 7 ones, and the"
    echo "# first $KEEP of its draft 7 schemas by the split's key, sha256 of the seed, a"
    echo "# newline and the name. Seed: '$seed'."
    echo "# Goal tables and sessions before a merge use the whole set."
    echo
    awk -v keep="$keep" -v d7="$d7" '
      BEGIN {
        RS = ""
        n = split(keep, k, " "); for (i = 1; i <= n; i++) kept[k[i]] = 1
        n = split(d7, d, " "); for (i = 1; i <= n; i++) seven[d[i]] = 1
      }
      /^#/ { next }
      {
        split($0, line, "\n"); split(line[1], f, " "); split(f[2], id, "/")
        if (id[1] == "ss" && (id[2] in seven) && !(id[2] in kept)) next
        if (out++) print ""
        print
      }' "sets/$set.txt"
  } > "sets/routine/$set.txt"
  echo "sets/routine/$set.txt: $(grep -c '^case ' "sets/routine/$set.txt") of $(grep -c '^case ' "sets/$set.txt") cases" >&2
done

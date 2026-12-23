#!/usr/bin/env bash
# Counts source lines of Rust files the way the maintainer's size limit
# for multi-draft support counts them (2026-11-04): code lines only, no
# comments, no blank lines, no tests (a `#[cfg(test)]` item and
# everything after it in the file; the tests here sit at the end).
#
#   tools/sloc.sh <file.rs>...
set -euo pipefail
[ $# -ge 1 ] || { sed -n '2,7p' "$0" >&2; exit 2; }
total=0
for f in "$@"; do
  n=$(awk '
    /^[[:space:]]*#\[cfg\(test\)\]/ { exit }
    { line = $0 }
    in_block { if (line ~ /\*\//) { in_block = 0; sub(/.*\*\//, "", line) } else next }
    { sub(/^[[:space:]]+/, "", line) }
    line ~ /^\/\*/ { if (line !~ /\*\//) in_block = 1; next }
    line == "" { next }
    line ~ /^\/\// { next }
    { n++ }
    END { print n + 0 }' "$f")
  printf '%6d %s\n' "$n" "$f"
  total=$((total + n))
done
printf '%6d total\n' "$total"

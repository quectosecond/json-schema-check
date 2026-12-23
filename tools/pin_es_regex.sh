#!/usr/bin/env bash
# Moves the pin of es-regex: writes a commit of its public repository into
# es-regex.pin and into the lockfiles that name it (Cargo.lock,
# codegen-tests/Cargo.lock).
#
#   tools/pin_es_regex.sh COMMIT      # the full hash of the tag Cargo.toml names
#
# The tag is Cargo.toml's: for a new version change it there first. Cargo
# checks the pair at the next build: it fetches the tag and refuses a commit
# the repository does not have. Moving the pin is a change like any other
# (AGENTS.md, "Building and testing").
set -euo pipefail
cd "$(dirname "$0")/.."
commit=${1:-}
[[ $commit =~ ^[0-9a-f]{40}$ ]] || { echo "usage: tools/pin_es_regex.sh COMMIT (40 hexadecimal digits)" >&2; exit 2; }
tag=$(sed -n 's/^es-regex *=.*tag *= *"\([^"]*\)".*/\1/p' Cargo.toml)
[ -n "$tag" ] || { echo "Cargo.toml names no tag of es-regex" >&2; exit 1; }
for lock in Cargo.lock codegen-tests/Cargo.lock; do
  sed -i -E "s|(\"git\+https://github.com/quectosecond/es-regex\?tag=)[^#\"]*#[0-9a-f]{40}\"|\1$tag#$commit\"|" "$lock"
  grep -q "es-regex?tag=$tag#$commit\"" "$lock" || { echo "$lock does not name es-regex's repository" >&2; exit 1; }
done
sed -i -E "s/^[0-9a-f]{40}\$/$commit/" es-regex.pin
grep -qx "$commit" es-regex.pin
echo "es-regex $tag is pinned at $commit"

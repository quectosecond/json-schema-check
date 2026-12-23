#!/usr/bin/env bash
# Fetches the benchmark harness's crates (bench/, never the validator's own)
# into a cargo local registry, vendor/bench/, so that the harness builds
# offline (bench/.cargo/config.toml):
#
#   tools/fetch_bench_deps.sh
#   tools/fetch_bench_deps.sh index NAME...
#
# The first form fetches what bench/Cargo.lock (committed) names:
#   - the crates.io sparse-index entry of every locked crate, which cargo's
#     resolver reads, the crates of other platforms included;
#   - the .crate file of every locked crate a Linux build compiles (x86-64
#     and aarch64), that is all of them but NOT_BUILT below. Each is checked
#     against the lockfile's `checksum` and against the index's `cksum` for
#     that version; a mismatch deletes the file and stops.
# The lockfile is the pin: versions and sha256 checksums. bench/README.md
# lists every crate with what it runs at build time and its `unsafe`.
#
# The second form fetches index entries only, to resolve a new lockfile
# offline when the pin moves (bench/index_closure.py lists the
# entries cargo will read; then `cargo generate-lockfile --offline` in
# bench/). A pin move is a scheduled round of its own (AGENTS.md).
#
# Index entries are not pinned: the index only ever appends versions (or
# marks them yanked), and a locked version resolves even when yanked.
# Nothing here is committed (vendor/ is ignored).
set -euo pipefail
cd "$(dirname "$0")/.."

if [ -e /run/.containerenv ]; then
  echo "run this on the host, not in the container." >&2
  exit 1
fi

REG="$PWD/vendor/bench"
LOCK="$PWD/bench/Cargo.lock"
mkdir -p "$REG/index"

# Locked, but compiled by no Linux build: dependencies under a target cfg
# for wasm32 (bumpalo, js-sys, rustversion, wasm-bindgen*, wasip2,
# wit-bindgen), UEFI (r-efi), Redox (redox_syscall, bitflags) or Windows
# (windows-link), and zerocopy-derive, which zerocopy names under
# `cfg(any())`, a cfg that is never true, only to keep the two versions in
# step. `cargo tree --target {x86_64,aarch64}-unknown-linux-gnu -e
# normal,build` in bench/ confirms the list.
NOT_BUILT=" bumpalo js-sys rustversion wasm-bindgen wasm-bindgen-macro wasm-bindgen-macro-support wasm-bindgen-shared wasip2 wit-bindgen r-efi redox_syscall bitflags windows-link zerocopy-derive "

index_path() { # the crates.io index path of a crate name
  local n=${1,,}
  case ${#n} in
    1) echo "1/$n" ;;
    2) echo "2/$n" ;;
    3) echo "3/${n:0:1}/$n" ;;
    *) echo "${n:0:2}/${n:2:2}/$n" ;;
  esac
}

fetch_index() { # name
  local p; p=$(index_path "$1")
  mkdir -p "$REG/index/$(dirname "$p")"
  curl -sSfL --max-time 60 -o "$REG/index/$p" "https://index.crates.io/$p"
}

if [ "${1:-}" = index ]; then
  shift
  for n in "$@"; do echo "index $n" >&2; fetch_index "$n"; done
  exit 0
fi

# name version checksum, for every registry package in the lockfile
PINS=$(awk '
  /^\[\[package\]\]/ { n = ""; v = ""; c = "" }
  /^name = /     { n = $3 }
  /^version = /  { v = $3 }
  /^checksum = / { c = $3; gsub(/"/, "", n); gsub(/"/, "", v); gsub(/"/, "", c); print n, v, c }
' "$LOCK")
[ -n "$PINS" ] || { echo "no registry packages in $LOCK" >&2; exit 1; }

fetched=0 skipped=0
while read -r name vers sum; do
  echo "index $name" >&2
  fetch_index "$name"
  idx="$REG/index/$(index_path "$name")"
  # the index's cksum for this version: one JSON object per line
  isum=$(grep -F "\"vers\":\"$vers\"" "$idx" | grep -o '"cksum":"[0-9a-f]*"' | cut -d'"' -f4 | head -1)
  if [ "$isum" != "$sum" ]; then
    echo "INDEX MISMATCH for $name $vers: lockfile $sum, index ${isum:-none}" >&2
    exit 1
  fi
  case $NOT_BUILT in *" $name "*) skipped=$((skipped + 1)); continue ;; esac
  f="$REG/$name-$vers.crate"
  if [ -f "$f" ] && [ "$(sha256sum "$f" | cut -d' ' -f1)" = "$sum" ]; then
    fetched=$((fetched + 1))
    continue
  fi
  echo "fetching $name $vers" >&2
  curl -sSfL --max-time 120 -o "$f" \
    "https://static.crates.io/crates/$name/$name-$vers.crate"
  got=$(sha256sum "$f" | cut -d' ' -f1)
  if [ "$got" != "$sum" ]; then
    echo "CHECKSUM MISMATCH for $name $vers: expected $sum, got $got" >&2
    rm -f "$f"
    exit 1
  fi
  fetched=$((fetched + 1))
done <<< "$PINS"

echo "$fetched .crate files in $REG, each matching the lockfile and the index;" \
  "$skipped locked crates for other platforms not fetched" >&2

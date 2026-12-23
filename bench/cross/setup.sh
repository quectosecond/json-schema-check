#!/usr/bin/env bash
# Copies from the N2 what cross/n2-gcc links with: its crt files and the
# libraries rustc's link names (glibc 2.39, libgcc of gcc 13), into
# <dir>/sysroot, and its ld's default linker script for the driver's
# options into <dir>/ld.x, with <dir>/versions.txt (the N2's gcc and ld,
# each file's sha256). Reads the N2 only; runs where `ssh <host>` reaches it.
#
#   bench/cross/setup.sh <ssh host> [dir]     # dir: default bench/out/xc
set -euo pipefail
[ $# -ge 1 ] || { sed -n '8p' "$0" >&2; exit 2; }
host=$1 dir=${2:-$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/out/xc}
g=usr/lib/gcc/aarch64-linux-gnu/13 l=usr/lib/aarch64-linux-gnu
files="$g/crtbeginS.o $g/crtendS.o $g/libgcc.a $g/libgcc_eh.a $g/libgcc_s.so
  $l/Scrt1.o $l/crti.o $l/crtn.o $l/libc.so $l/libc.so.6 $l/libc_nonshared.a
  $l/libm.so $l/libm.so.6 $l/libmvec.so $l/libmvec.so.1 $l/libdl.a $l/libdl.so.2
  $l/libpthread.a $l/libpthread.so.0 $l/librt.a $l/librt.so.1 $l/libutil.a
  $l/libutil.so.1 $l/ld-linux-aarch64.so.1 $l/libgcc_s.so.1 usr/lib/ld-linux-aarch64.so.1"
rm -rf "$dir/sysroot"
mkdir -p "$dir/sysroot"
# shellcheck disable=SC2086
ssh "$host" "cd / && tar -cf - $(echo $files)" | tar -xf - -C "$dir/sysroot"
ln -s usr/lib "$dir/sysroot/lib"
ssh "$host" 'ld -pie -z now -z relro -maarch64linux -X -EL --hash-style=gnu --build-id --eh-frame-hdr --as-needed --fix-cortex-a53-843419 --verbose' \
  | awk '/^={10,}/ { f = !f; next } f' > "$dir/ld.x"
[ -s "$dir/ld.x" ] || { echo "no linker script from $host" >&2; exit 1; }
{ ssh "$host" 'gcc --version | head -1; ld --version | head -1'
  (cd "$dir" && find sysroot ld.x -type f | LC_ALL=C sort | xargs sha256sum)
} > "$dir/versions.txt"
cat "$dir/versions.txt"

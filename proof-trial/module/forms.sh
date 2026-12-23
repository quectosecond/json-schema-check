#!/usr/bin/env bash
# Which printed Rust forms Verus takes: the functions of a module the
# generator wrote (order.rs, unchanged), then the same text with one form
# after another written another way, until Verus translates all of it.
# Nothing is proved here (--no-verify); forms.sh <out dir> <verus...>.
set -uo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)"; out=$1; shift
mkdir -p "$out"; cp "$here/../gen/sem.rs" "$out/sem.rs"; cp "$here/stub.rs" "$out/rt.rs"
# The verdict's functions: from `/// The verdict.` to the module's end.
sed -n '/^    \/\/\/ The verdict\.$/,/^}$/p' "$here/order.rs" | sed '$d' > "$out/text.0"
wrap() {
    { echo 'use vstd::prelude::*;'; echo 'mod sem; mod rt;'; echo 'verus! {'
      echo '#[verifier::external_body] pub struct Schema { p: u8 }'
      echo 'impl Schema { #[verifier::external_body] fn is_valid(&self, v: rt::Value<'"'"'_>) -> bool { unimplemented!() } }'
      echo '#[verifier::external_body] fn runtime() -> &'"'"'static Schema { unimplemented!() }'
      cat "$1"; echo '}'; } > "$out/try.rs"
}
i=0; VERUS=("$@")
try() { # <what> <perl substitution applied before it>
    i=$((i + 1)); cp "$out/text.$((i - 1))" "$out/text.$i"
    [ -z "$2" ] || perl -0pi -e "$2" "$out/text.$i"
    if [ -n "$2" ] && cmp -s "$out/text.$i" "$out/text.$((i - 1))"; then echo "FAIL  not applied: $1"; return; fi
    wrap "$out/text.$i"
    if "${VERUS[@]}" "$out/try.rs" --crate-type=lib --no-verify > "$out/log.$i" 2>&1; then r=accepted
    else r="$(grep -E '^error' "$out/log.$i" | grep -v aborting | sort | uniq -c | sort -rn | sed 's/^ *//' | cut -c1-170 | head -4 | paste -sd'|')"; fi
    printf '%-46s %s\n' "$1" "$r"
}

try 'as the generator writes it' ''
try 'the flag: two functions of the support module' 's/    thread_local! \{.*?\n    \}\n//s; s/NEAR\.with\(\|n\| n\.set\(true\)\);\n        false/rt::near()/; s/NEAR\.with\(\|n\| n\.replace\(false\)\)/rt::take()/'
try '`.enumerate()`: a counter beside the loop' 's/for \(j, \(key, val\)\) in v\.object_iter\(\)\.enumerate\(\) \{\n/let mut it = v.object_iter();\n    let mut j = 0usize;\n    while let Some((key, val)) = it.step() {\n    let i = j;\n    j += 1;\n/g; s/Some\(\(slot, key, val, j\)\)/Some((slot, key, val, i))/g; s/rest = j; \} continue/rest = i; } continue/g'
try '`.skip(n)`: an iterator of the support module' 's/let mut it = v\.object_iter\(\)\.enumerate\(\)\.skip\((.*?)\);/let mut it = rt::from(v, $1);/g; s/match it\.next\(\) \{ Some\(\(j, \(key, val\)\)\)/match it.step() { Some((key, val))/g; s/, key, val, j\) \} None/, key, val, 0usize) } None/g'
# Taken, but a proof learns nothing from them.
try '`for` over an array: `while let` over `next`' 's/for item in v\.array_iter\(\) \{/let mut it = v.array_iter();\n    while let Some(item) = it.step() {/g'
try '`match` on a name: a chain of `==`' 's/match key \{ (.*?)_ => u32::MAX \}/my $a = $1; $a =~ s{("[^"]*") => (\d+)u32, }{if key == $1 { $2u32 } else }g; "($a\{ u32::MAX })"/ge'
cp "$out/text.$i" "$out/accepted"

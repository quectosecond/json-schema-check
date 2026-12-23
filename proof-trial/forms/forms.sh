#!/usr/bin/env bash
# forms.sh <out dir> <verus...>: what Verus says of each form of list.sh.
set -uo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)"; out=$1; shift; V=("$@"); mkdir -p "$out"
say() { # <file> <signature> <body>
    cat > "$out/$1.rs" <<RS
use vstd::prelude::*;
use std::cmp::Ordering;
use std::sync::LazyLock;
thread_local! { static NEAR: ::std::cell::Cell<bool> = const { ::std::cell::Cell::new(false) }; }
verus! {
pub open spec fn is_one(v: u8) -> bool { v == 1 }
fn one(v: u8) -> (r: bool) ensures r == is_one(v) { v == 1 }
#[verifier::external_body] fn set_near() -> (r: bool) ensures !r { unimplemented!() }
#[verifier::external_body] struct Pattern { p: u8 }
impl Pattern { #[verifier::external_body] fn is_match(&self, s: &str) -> bool { unimplemented!() } }
#[verifier::external_body] fn pattern1() -> &'static Pattern { unimplemented!() }
#[verifier::external_body] fn cmp(a: i64, b: i64) -> (r: Ordering) ensures r == (if a < b { Ordering::Less } else if a == b { Ordering::Equal } else { Ordering::Greater }) { unimplemented!() }
fn set(a: &mut u32) ensures *final(a) == 1 { *a = 1; }
$(case "$3" in *'P['*) echo '} static P: LazyLock<Vec<Pattern>> = LazyLock::new(Vec::new); verus! {' ;; *'N['*) echo "static N: &'static [u32] = &[0, 7];" ;; *'M['*) echo 'exec static M: [u32; 2] ensures M@ == seq![0u32, 7u32] { [0, 7] }' ;; esac)
$2 { $3 }
}
RS
    if "${V[@]}" "$out/$1.rs" --crate-type=lib > "$out/$1.log" 2>&1; then echo yes; else grep -E '^error' "$out/$1.log" | grep -v aborting | head -1 | sed 's/^error[^:]*: //; s/ (note.*//' | cut -c1-110; fi
}
f() {
    local a b=""; a="$(say "$1" "$2" "$3")"; [ -z "$4" ] || b="$(say "$1-other" "$2" "$4")"
    printf '%-16s %-112s %s\n' "$1" "$a" "${b:+instead: $b}"
}
. "$here/list.sh"
# A shared loop that calls back into a recursive module, three ways, and the
# first with a depth that does not grow.
sed 's|/\*deeper\*/ d + 1|d|' "$here/closure.rs" > "$out/closure-flat.rs"
for p in "$here"/closure*.rs "$out/closure-flat.rs"; do
    if "${V[@]}" "$p" --crate-type=lib > "$out/cb.log" 2>&1; then r=yes; else r="$(grep -E '^error' "$out/cb.log" | head -1 | cut -c1-110)"; fi
    printf '%-16s %s\n' "$(basename "$p" .rs)" "$r"
done

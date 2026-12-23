#!/usr/bin/env bash
# The fallback: one module's proof, for an object of N names (types, every
# second one required), as two stages and as arms. modules.sh <out dir>.
set -euo pipefail
out=$1; rm -rf "$out"; mkdir -p "$out"
prelude() { cat <<'RS'
use vstd::prelude::*;
use vstd::string::*;
verus! {
pub enum J { Null, Bool(bool), Num(bool, int), Str(Seq<char>), Arr(Seq<J>), Obj(Seq<(Seq<char>, J)>) }
pub open spec fn has_type(bits: u8, v: J) -> bool {
    match v { J::Null => bits & 1 != 0, J::Bool(_) => bits & 2 != 0, J::Obj(_) => bits & 4 != 0, J::Arr(_) => bits & 8 != 0,
        J::Str(_) => bits & 32 != 0, J::Num(whole, _) => bits & 16 != 0 || (bits & 64 != 0 && whole) }
}
#[verifier::external_body] #[derive(Clone, Copy)] pub struct Value<'a> { p: &'a u8 }
pub uninterp spec fn json(v: Value<'_>) -> J;
pub open spec fn members(v: J) -> Seq<(Seq<char>, J)> { match v { J::Obj(m) => m, _ => Seq::empty() } }
#[verifier::external_body] pub struct ObjectIter<'a> { p: &'a u8 }
impl<'a> ObjectIter<'a> {
    pub uninterp spec fn rest(self) -> Seq<(Seq<char>, J)>;
    #[verifier::external_body]
    pub fn next(&mut self) -> (r: Option<(&'a str, Value<'a>)>)
        ensures old(self).rest().len() == 0 ==> r is None && final(self).rest() == old(self).rest(),
            old(self).rest().len() > 0 ==> (r matches Some((k, v)) && (k@, json(v)) == old(self).rest()[0]) && final(self).rest() == old(self).rest().drop_first(),
    { unimplemented!() }
}
#[verifier::external_body] pub fn object_iter<'a>(v: Value<'a>) -> (it: ObjectIter<'a>) ensures it.rest() == members(json(v)) { unimplemented!() }
#[verifier::external_body] pub fn type_matches(b: u8, v: Value<'_>) -> (r: bool) ensures r == has_type(b, json(v)) { unimplemented!() }
pub open spec fn bit(w: u64, s: int) -> bool { (w >> (s as u64)) & 1 == 1 }
proof fn lemma_set(w: u64, s: u64)
    requires s < 64,
    ensures forall|t: int| 0 <= t < 64 ==> #[trigger] bit(w | (1u64 << s), t) == (bit(w, t) || t == s),
{
    assert forall|t: int| 0 <= t < 64 implies #[trigger] bit(w | (1u64 << s), t) == (bit(w, t) || t == s) by {
        let t = t as u64;
        assert(((w | (1u64 << s)) >> t) & 1 == 1 <==> ((w >> t) & 1 == 1 || t == s)) by (bit_vector) requires s < 64, t < 64;
    }
}
proof fn lemma_zero() ensures forall|t: int| 0 <= t < 64 ==> !#[trigger] bit(0, t) {
    assert forall|t: int| 0 <= t < 64 implies !#[trigger] bit(0, t) by { let t = t as u64; assert((0u64 >> t) & 1 == 0) by (bit_vector); }
}
proof fn lemma_mask(seen: u64, w: u64) ensures seen & w == w <==> forall|s: int| 0 <= s < 64 && #[trigger] bit(w, s) ==> bit(seen, s) {
    assert((seen & w == w) <==> forall|s: u64| s < 64 && #[trigger] ((w >> s) & 1) == 1 ==> (seen >> s) & 1 == 1) by (bit_vector);
    if forall|s: int| 0 <= s < 64 && #[trigger] bit(w, s) ==> bit(seen, s) {
        assert forall|s: u64| s < 64 && #[trigger] ((w >> s) & 1) == 1 implies (seen >> s) & 1 == 1 by { assert(bit(w, s as int)); }
    }
    if seen & w == w { assert forall|s: int| 0 <= s < 64 && #[trigger] bit(w, s) implies bit(seen, s) by { let x = s as u64; assert((w >> x) & 1 == 1); } }
}
// ---- the module ----
RS
}
ty() { case $(($1 % 3)) in 0) echo 64 ;; 1) echo 32 ;; 2) echo 4 ;; esac; }
nm() { printf 'field_%03d' "$1"; }
module() { # <N> <two|arms>
    local N=$1 form=$2 k mask=0
    for ((k = 0; k < N; k += 2)); do mask=$((mask | (1 << k))); done
    prelude
    # The schema.
    echo "pub open spec fn slot_spec(key: Seq<char>) -> int {"
    for ((k = 0; k < N; k++)); do echo "    if key == \"$(nm $k)\"@ { $k } else"; done; echo "    { -1 } }"
    echo "pub open spec fn code_spec(s: int, v: J) -> bool {"
    for ((k = 0; k < N; k++)); do echo "    if s == $k { has_type($(ty $k), v) } else"; done; echo "    { true } }"
    echo "pub open spec fn valid(v: J) -> bool { let m = members(v); &&& forall|i: int| 0 <= i < m.len() ==> code_spec(slot_spec((#[trigger] m[i]).0), m[i].1)"
    for ((k = 0; k < N; k += 2)); do echo "    &&& exists|i: int| 0 <= i < m.len() && (#[trigger] m[i]).0 == \"$(nm $k)\"@"; done; echo "}"
    # Each name is its own slot's: the names are distinct.
    echo "proof fn lemma_names() ensures"
    for ((k = 0; k < N; k++)); do echo "    slot_spec(\"$(nm $k)\"@) == $k,"; done; echo "{"
    for ((k = 0; k < N; k++)); do echo "    reveal_strlit(\"$(nm $k)\");"; done
    for ((k = 0; k < N; k++)); do local d=$((k % 10)) e=$((k / 10 % 10)); echo "    assert(\"$(nm $k)\"@[8] == '$d' && \"$(nm $k)\"@[7] == '$e');"; done
    echo "}"
    if [ "$form" = two ]; then
        echo "fn slot(key: &str) -> (s: u32) ensures s == u32::MAX ==> slot_spec(key@) == -1, s != u32::MAX ==> s < $N && slot_spec(key@) == s { proof { lemma_names(); }"
        for ((k = 0; k < N; k++)); do echo "    if key == \"$(nm $k)\" { $k } else"; done; echo "    { u32::MAX } }"
        echo "fn member(slot: u32, val: Value<'_>) -> (r: bool) ensures r == code_spec(if slot == u32::MAX { -1 } else { slot as int }, json(val)) { match slot {"
        for ((t = 0; t < 3; t++)); do printf '    '; for ((k = t; k < N; k += 3)); do [ $k -gt $t ] && printf ' | '; printf '%d' $k; done; [ $t -lt $N ] && echo " => type_matches($(ty $t), val),"; done
        echo "    _ => true } }"
    fi
    cat <<RS
fn verdict(v: Value<'_>) -> (r: bool) requires json(v) is Obj ensures r == valid(json(v)) {
    let ghost m = members(json(v));
    let mut seen = 0u64; let mut it = object_iter(v); let ghost mut j: int = 0;
    proof { lemma_zero(); assert(it.rest() =~= m.skip(0)); }
    while let Some((key, val)) = it.next()
        invariant 0 <= j <= m.len(), it.rest() == m.skip(j), m == members(json(v)),
            forall|i: int| 0 <= i < j ==> code_spec(slot_spec((#[trigger] m[i]).0), m[i].1),
            forall|s: int| 0 <= s < 64 ==> (#[trigger] bit(seen, s) <==> exists|i: int| 0 <= i < j && slot_spec((#[trigger] m[i]).0) == s),
        ensures j == m.len(),
        decreases m.len() - j,
    {
        proof { assert(m.skip(j)[0] == m[j]); assert(m.skip(j).drop_first() =~= m.skip(j + 1)); }
        let ghost seen0 = seen;
RS
    if [ "$form" = two ]; then
        echo "        let s = slot(key); if s != u32::MAX { proof { lemma_set(seen, s as u64); } seen = seen | (1u64 << s); }"
        echo "        if !member(s, val) { return false; }"
    else
        echo "        proof { lemma_names(); }"
        for ((k = 0; k < N; k++)); do printf '        if key == "%s" { proof { lemma_set(seen, %d); assert(1u64 << %du64 == 0x%xu64) by (bit_vector); } seen = seen | 0x%x; if !type_matches(%d, val) { return false; } } else\n' "$(nm $k)" $k $k $((1 << k)) $((1 << k)) "$(ty $k)"; done
        echo "        {}"
    fi
    cat <<RS
        proof { assert forall|s: int| 0 <= s < 64 implies (#[trigger] bit(seen, s) <==> exists|i: int| 0 <= i < j + 1 && slot_spec((#[trigger] m[i]).0) == s) by {
            if bit(seen0, s) { let i = choose|i: int| 0 <= i < j && slot_spec((#[trigger] m[i]).0) == s; assert(slot_spec(m[i].0) == s); }
            if slot_spec(m[j].0) == s { assert(bit(seen, s)); } }
            j = j + 1; }
    }
    let r = seen & $(printf '0x%x' $mask) == $(printf '0x%x' $mask);
    proof { lemma_names(); lemma_mask(seen, $(printf '0x%x' $mask));
RS
    for ((k = 0; k < N; k++)); do printf '        assert(bit(0x%x, %d) == %s) by { assert((0x%xu64 >> %du64) & 1 == %d) by (bit_vector); }\n' $mask $k "$([ $((k % 2)) = 0 ] && echo true || echo false)" $mask $k $((1 - k % 2)); done
    printf '        assert forall|s: int| %d <= s < 64 implies !#[trigger] bit(0x%x, s) by { let x = s as u64; assert((0x%xu64 >> x) & 1 == 0) by (bit_vector) requires %d <= x < 64; }\n' $N $mask $mask $N
    for ((k = 0; k < N; k += 2)); do echo "        assert(bit(seen, $k) <==> exists|i: int| 0 <= i < m.len() && (#[trigger] m[i]).0 == \"$(nm $k)\"@) by { if exists|i: int| 0 <= i < m.len() && (#[trigger] m[i]).0 == \"$(nm $k)\"@ { let i = choose|i: int| 0 <= i < m.len() && (#[trigger] m[i]).0 == \"$(nm $k)\"@; assert(slot_spec(m[i].0) == $k); } }"; done
    echo "    }"; echo "    r"; echo "}"; echo "}"
}
for N in ${SIZES:-4 8 16 32}; do for f in two arms; do module "$N" $f > "$out/$f-$(printf %03d "$N").rs"; done; done

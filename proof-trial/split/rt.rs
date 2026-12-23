//! The support module as a generated module needs it: what it assumes of
//! smalti-json's accessors and of the flag, and the facts of an object's
//! two loops, proved once.
// The support module as the printed text needs it, with what it promises.
// ASSUMED: every `external_body` here (smalti-json's accessors as functions
// of an abstract value, `rt`'s two helpers).
use vstd::prelude::*;
use vstd::string::*;
use crate::program::*;
use crate::tree::*;
use crate::step::*;

verus! {

#[verifier::external_body]
#[derive(Clone, Copy)]
pub struct Value<'a> { p: &'a u8 }

pub uninterp spec fn json(v: Value<'_>) -> J;

#[verifier::external_body]
pub struct ObjectIter<'a> { p: &'a u8 }

#[verifier::external_body]
pub struct ArrayIter<'a> { p: &'a u8 }

impl<'a> Value<'a> {
    #[verifier::external_body]
    pub fn is_object(self) -> (r: bool) ensures r == (json(self) is Obj) { unimplemented!() }
    #[verifier::external_body]
    pub fn is_array(self) -> (r: bool) ensures r == (json(self) is Arr) { unimplemented!() }
    #[verifier::external_body]
    pub fn len(self) -> (r: usize)
        ensures json(self) is Obj ==> r == members(json(self)).len(), json(self) is Arr ==> r == elements(json(self)).len(),
    { unimplemented!() }
    #[verifier::external_body]
    pub fn object_iter(self) -> (it: ObjectIter<'a>)
        ensures it.rest() == members(json(self)), it.rest().len() < usize::MAX,
    { unimplemented!() }
    #[verifier::external_body]
    pub fn array_iter(self) -> (it: ArrayIter<'a>) ensures it.rest() == elements(json(self)) { unimplemented!() }
}

impl<'a> ObjectIter<'a> { pub uninterp spec fn rest(self) -> Seq<(Seq<char>, J)>; }
impl<'a> ArrayIter<'a> { pub uninterp spec fn rest(self) -> Seq<J>; }

#[verifier::external]
impl<'a> Iterator for ObjectIter<'a> { type Item = (&'a str, Value<'a>); fn next(&mut self) -> Option<Self::Item> { unimplemented!() } }
#[verifier::external]
impl<'a> Iterator for ArrayIter<'a> { type Item = Value<'a>; fn next(&mut self) -> Option<Self::Item> { unimplemented!() } }

impl<'a> ObjectIter<'a> {
    #[verifier::external_body]
    pub fn step(&mut self) -> (r: Option<(&'a str, Value<'a>)>)
        ensures
            old(self).rest().len() == 0 ==> r is None && final(self).rest() == old(self).rest(),
            old(self).rest().len() > 0 ==> {
                &&& r matches Some((k, v)) && (k@, json(v)) == old(self).rest()[0]
                &&& final(self).rest() == old(self).rest().drop_first()
            },
    { unimplemented!() }
}
impl<'a> ArrayIter<'a> {
    #[verifier::external_body]
    pub fn step(&mut self) -> (r: Option<Value<'a>>)
        ensures
            old(self).rest().len() == 0 ==> r is None && final(self).rest() == old(self).rest(),
            old(self).rest().len() > 0 ==> (r matches Some(v) && json(v) == old(self).rest()[0]) && final(self).rest() == old(self).rest().drop_first(),
    { unimplemented!() }
}

#[verifier::external_body]
pub fn type_matches(bits: u8, v: Value<'_>) -> (r: bool) ensures r == has_type(bits, json(v)) { unimplemented!() }

#[verifier::external_body]
pub fn is_container(v: Value<'_>) -> (r: bool) ensures r == (json(v) is Arr || json(v) is Obj) { unimplemented!() }

/// The depth flag as a token: what `near` sets is what `take` returns.
/// ASSUMED: the support module's thread-local behaves as this token.
#[verifier::external_body]
pub proof fn token() -> (tracked f: bool) { unimplemented!() }
#[verifier::external_body]
pub fn near(Tracked(f): Tracked<&mut bool>) -> (r: bool) ensures !r, *final(f) { unimplemented!() }
#[verifier::external_body]
pub fn take(Tracked(f): Tracked<bool>) -> (r: bool) ensures r == f { unimplemented!() }

/// The members from the `n`th on.
#[verifier::external_body]
pub fn from<'a>(v: Value<'a>, n: usize) -> (it: ObjectIter<'a>)
    ensures n <= members(json(v)).len() ==> it.rest() == members(json(v)).skip(n as int), it.rest().len() < usize::MAX,
{ unimplemented!() }

// ---- the loop's facts, proved once ----

pub open spec fn bit(w: u64, s: int) -> bool { (w >> (s as u64)) & 1 == 1 }
pub open spec fn container(v: J) -> bool { v is Arr || v is Obj }

pub type Kept<'a> = Seq<Option<(u32, &'a str, Value<'a>, usize)>>;

pub open spec fn as_slot(s: u32) -> Option<int> { if s == u32::MAX { None } else { Some(s as int) } }

/// Member `i` is among those kept for later, from the `k`th on.
pub open spec fn kept(def: Kept<'_>, k: int, n: int, i: int) -> bool {
    exists|q: int| k <= q < n && (#[trigger] def[q]) is Some && (def[q]->0).3 == i
}

pub open spec fn defs(names: Seq<Seq<char>>, m: Members, def: Kept<'_>, n: int) -> bool {
    forall|q: int| 0 <= q < n ==> ((#[trigger] def[q]) matches Some(e) && e.3 < m.len() && as_slot(e.0) == slot_of(names, m[e.3 as int].0) && json(e.2) == m[e.3 as int].1)
}

/// The slots the `required` word asks for.
pub open spec fn word(required: Seq<int>, w: u64) -> bool {
    &&& forall|r: int| 0 <= r < required.len() ==> 0 <= #[trigger] required[r] < 64 && bit(w, required[r])
    &&& forall|s: int| 0 <= s < 64 && #[trigger] bit(w, s) ==> required.contains(s)
}

/// After `j` members of the first loop: `res` is what each member's node
/// gives, `near` the flag.
pub open spec fn first(names: Seq<Seq<char>>, m: Members, res: Seq<Option<bool>>, near: bool, seen: u64, def: Kept<'_>, n: int, rest: int, j: int) -> bool {
    &&& 0 <= j <= m.len() && res.len() == m.len() && 0 <= n <= 4 && def.len() == 4
    &&& rest == usize::MAX || (n == 4 && 0 <= rest < j)
    &&& defs(names, m, def, n)
    &&& forall|s: int| 0 <= s < 64 ==> (#[trigger] bit(seen, s) <==> exists|i: int| 0 <= i < j && slot_of(names, (#[trigger] m[i]).0) == Some(s))
    &&& forall|i: int| 0 <= i < j ==> near || #[trigger] res[i] == Some(true) || kept(def, 0, n, i) || (rest <= i && container(m[i].1))
}

/// In the second loop, the `k`th kept member next, then those from `j` on.
pub open spec fn second(m: Members, res: Seq<Option<bool>>, near: bool, def: Kept<'_>, k: int, n: int, j: int) -> bool {
    &&& 0 <= k <= n <= 4 && def.len() == 4 && 0 <= j <= m.len() && res.len() == m.len()
    &&& forall|i: int| 0 <= i < m.len() ==> near || #[trigger] res[i] == Some(true) || kept(def, k, n, i) || (j <= i && container(m[i].1))
}

pub proof fn lemma_start(names: Seq<Seq<char>>, m: Members, res: Seq<Option<bool>>, near: bool, def: Kept<'_>)
    requires res.len() == m.len(), def.len() == 4,
    ensures first(names, m, res, near, 0, def, 0, usize::MAX as int, 0),
{
    assert forall|s: int| 0 <= s < 64 implies !#[trigger] bit(0, s) by { let t = s as u64; assert((0u64 >> t) & 1 == 0) by (bit_vector); }
}

pub proof fn lemma_bit(w: u64, s: u64)
    requires s < 64,
    ensures forall|t: int| 0 <= t < 64 ==> #[trigger] bit(w | (1u64 << s), t) == (bit(w, t) || t == s),
{
    assert forall|t: int| 0 <= t < 64 implies #[trigger] bit(w | (1u64 << s), t) == (bit(w, t) || t == s) by {
        let t = t as u64;
        assert(((w | (1u64 << s)) >> t) & 1 == 1 <==> ((w >> t) & 1 == 1 || t == s)) by (bit_vector) requires s < 64, t < 64;
    }
}

/// One member of the first loop: decided (`def` as it was) or kept.
pub proof fn lemma_first(names: Seq<Seq<char>>, m: Members, res: Seq<Option<bool>>, near0: bool, near1: bool, seen0: u64, seen1: u64, def0: Kept<'_>, def1: Kept<'_>, n0: int, n1: int, rest0: int, rest1: int, j: int, s: u32)
    requires
        first(names, m, res, near0, seen0, def0, n0, rest0, j), j < m.len() < usize::MAX, near0 ==> near1,
        as_slot(s) == slot_of(names, m[j].0), s == u32::MAX || s < 64,
        seen1 == if s == u32::MAX { seen0 } else { seen0 | (1u64 << s) },
        ({
            ||| def1 == def0 && n1 == n0 && rest1 == rest0 && (near1 || res[j] == Some(true))
            ||| container(m[j].1) && n0 < 4 && n1 == n0 + 1 && rest1 == rest0 && (def1[n0] matches Some(e) && def1 == def0.update(n0, Some(e)) && e.0 == s && e.3 == j && json(e.2) == m[j].1)
            ||| container(m[j].1) && n0 == 4 && def1 == def0 && n1 == n0 && rest1 == if rest0 == usize::MAX { j } else { rest0 }
        }),
    ensures first(names, m, res, near1, seen1, def1, n1, rest1, j + 1),
{
    if s != u32::MAX { lemma_bit(seen0, s as u64); }
    assert forall|t: int| 0 <= t < 64 implies (#[trigger] bit(seen1, t) <==> exists|i: int| 0 <= i < j + 1 && slot_of(names, (#[trigger] m[i]).0) == Some(t)) by {
        if bit(seen0, t) { let i = choose|i: int| 0 <= i < j && slot_of(names, (#[trigger] m[i]).0) == Some(t); assert(slot_of(names, m[i].0) == Some(t)); }
        if s != u32::MAX && t == s { assert(slot_of(names, m[j].0) == Some(t)); }
    }
    assert forall|i: int| 0 <= i < j + 1 implies near1 || #[trigger] res[i] == Some(true) || kept(def1, 0, n1, i) || (rest1 <= i && container(m[i].1)) by {
        if i < j {
            if kept(def0, 0, n0, i) {
                let q = choose|q: int| 0 <= q < n0 && (#[trigger] def0[q]) is Some && (def0[q]->0).3 == i;
                assert(def1[q] == def0[q]);
            }
        } else if n1 == n0 + 1 { assert((def1[n0]->0).3 == j); }
    }
    assert forall|q: int| 0 <= q < n1 implies ((#[trigger] def1[q]) matches Some(e) && e.3 < m.len() && as_slot(e.0) == slot_of(names, m[e.3 as int].0) && json(e.2) == m[e.3 as int].1) by {
        if q < n0 { assert(def1[q] == def0[q]); }
    }
}

/// `seen & w == w` is `required`.
pub proof fn lemma_required(names: Seq<Seq<char>>, m: Members, required: Seq<int>, seen: u64, w: u64)
    requires
        word(required, w),
        forall|s: int| 0 <= s < 64 ==> (#[trigger] bit(seen, s) <==> exists|i: int| 0 <= i < m.len() && slot_of(names, (#[trigger] m[i]).0) == Some(s)),
    ensures (seen & w == w) == held(names, required, m),
{
    assert((seen & w == w) <==> forall|s: u64| s < 64 && #[trigger] ((w >> s) & 1) == 1 ==> (seen >> s) & 1 == 1) by (bit_vector);
    if seen & w == w {
        assert forall|r: int| 0 <= r < required.len() implies occurs(names, m, #[trigger] required[r]) by {
            let s = required[r] as u64;
            assert(bit(w, required[r]));
            assert((w >> s) & 1 == 1);
            assert(bit(seen, required[r]));
        }
    }
    if held(names, required, m) {
        assert forall|s: u64| s < 64 && #[trigger] ((w >> s) & 1) == 1 implies (seen >> s) & 1 == 1 by {
            assert(bit(w, s as int));
            let r = choose|r: int| 0 <= r < required.len() && required[r] == s as int;
            assert(occurs(names, m, required[r]));
            assert(bit(seen, s as int));
        }
    }
}

/// The reason for the early `len` test: fewer members than required names
/// cannot hold them all.
pub proof fn lemma_len(names: Seq<Seq<char>>, m: Members, required: Seq<int>)
    requires held(names, required, m), required.no_duplicates(),
    ensures required.len() <= m.len(),
{
    let at = |r: int| choose|i: int| 0 <= i < m.len() && slot_of(names, (#[trigger] m[i]).0) == Some(required[r]);
    let is = Seq::new(required.len(), at);
    let all = vstd::set_lib::set_int_range(0, m.len() as int);
    vstd::set_lib::lemma_int_range(0, m.len() as int);
    assert forall|r: int| 0 <= r < is.len() implies all.contains(#[trigger] is[r]) && slot_of(names, m[is[r]].0) == Some(required[r]) by {
        assert(occurs(names, m, required[r]));
    }
    assert(is.no_duplicates());
    is.unique_seq_to_set();
    assert(is.to_set().subset_of(all));
    vstd::set_lib::lemma_len_subset(is.to_set(), all);
}

/// The second loop's start, its two steps and its end.
pub proof fn lemma_turn(names: Seq<Seq<char>>, m: Members, res: Seq<Option<bool>>, near: bool, seen: u64, def: Kept<'_>, n: int, rest: int)
    requires first(names, m, res, near, seen, def, n, rest, m.len() as int), m.len() < usize::MAX,
    ensures second(m, res, near, def, 0, n, if rest == usize::MAX { m.len() as int } else { rest }), defs(names, m, def, n),
{}

pub proof fn lemma_kept(m: Members, res: Seq<Option<bool>>, near0: bool, near1: bool, def: Kept<'_>, k: int, n: int, j: int)
    requires second(m, res, near0, def, k, n, j), k < n, near0 ==> near1, def[k] matches Some(e) && (near1 || res[e.3 as int] == Some(true)),
    ensures second(m, res, near1, def, k + 1, n, j),
{
    assert forall|i: int| 0 <= i < m.len() implies near1 || #[trigger] res[i] == Some(true) || kept(def, k + 1, n, i) || (j <= i && container(m[i].1)) by {
        if kept(def, k, n, i) && !near1 && res[i] != Some(true) {
            let q = choose|q: int| k <= q < n && (#[trigger] def[q]) is Some && (def[q]->0).3 == i;
            assert(q != k);
            assert((def[q]->0).3 == i);
        }
    }
}

/// A member the second walk passes: not a container, or just decided.
pub proof fn lemma_rest(m: Members, res: Seq<Option<bool>>, near0: bool, near1: bool, def: Kept<'_>, k: int, n: int, j: int)
    requires second(m, res, near0, def, k, n, j), j < m.len(), near0 ==> near1, !container(m[j].1) || near1 || res[j] == Some(true),
    ensures second(m, res, near1, def, k, n, j + 1),
{}

pub proof fn lemma_slots(names: Seq<Seq<char>>, key: Seq<char>)
    requires names.no_duplicates(),
    ensures forall|k: int| 0 <= k < names.len() && #[trigger] names[k] == key ==> slot_of(names, key) == Some(k),
{}

// ---- the two shapes of function the module has, by their tree ----

/// The node of a member's slot, on its value.
pub open spec fn uses(tr: Tree, t: int, n: Node, slot: Option<int>, v: J, d: int) -> Option<bool> {
    match n { Node::Members(_, codes, other, _) => eval(tr, t, code(codes, *other, slot), v, d), _ => None }
}

pub proof fn lemma_two(s: Seq<Option<bool>>, a: bool)
    requires s.len() == 2, s[0] == Some(a),
    ensures all(s) == and(s[1], a),
{
    if !a {
        assert(s[0] == Some(false));
    } else if s[1] == Some(false) {
        assert(s[1] == Some(false));
    } else {
        assert forall|i: int| 0 <= i < s.len() implies #[trigger] s[i] != Some(false) by { assert(i == 0 || i == 1); }
        if s[1] is None { assert(s[1] != Some(true)); } else {
            assert(s[1] == Some(true));
            assert forall|i: int| 0 <= i < s.len() implies #[trigger] s[i] == Some(true) by { assert(i == 0 || i == 1); }
        }
    }
}

pub proof fn lemma_range(names: Seq<Seq<char>>, key: Seq<char>)
    ensures slot_of(names, key) matches Some(k) ==> 0 <= k < names.len() && names[k] == key,
{}

/// `type: object` and an object's keywords.
pub proof fn lemma_object_fn(p: Program, g: Cert, t: int, o: Obj, v: J, d: int)
    requires good(p, g), 0 <= t < p.subs.len(), p.subs[t] == seq![Op::Type(4), Op::Object(o)],
    ensures
        func(compile(p, g), t, v, d) == if !(v is Obj) { Some(false) } else {
            and(all(member_evals(compile(p, g), t, node_of(p, Op::Object(o)), members(v), d)), held(o.names, o.required, members(v)))
        },
{
    let tr = compile(p, g);
    let s = body_evals(tr, t, v, d);
    assert(4u8 & 4 != 0 && 4u8 & 1 == 0 && 4u8 & 2 == 0 && 4u8 & 8 == 0 && 4u8 & 16 == 0 && 4u8 & 32 == 0 && 4u8 & 64 == 0) by (bit_vector);
    assert(tr.fns[t].body[0] == Node::Test(4));
    assert(tr.fns[t].body[1] == node_of(p, Op::Object(o)));
    lemma_two(s, v is Obj);
}

/// `type: array` and `items`.
pub proof fn lemma_array_fn(p: Program, g: Cert, t: int, bits: u8, c: int, v: J, d: int)
    requires good(p, g), 0 <= t < p.subs.len(), bits == 8, p.subs[t] == seq![Op::Type(bits), Op::Items(c)],
    ensures func(compile(p, g), t, v, d) == if !(v is Arr) { Some(false) } else { all(item_evals(compile(p, g), t, use_of(p, c), elements(v), d)) },
{
    let tr = compile(p, g);
    let s = body_evals(tr, t, v, d);
    assert(8u8 & 8 != 0 && 8u8 & 1 == 0 && 8u8 & 2 == 0 && 8u8 & 4 == 0 && 8u8 & 16 == 0 && 8u8 & 32 == 0 && 8u8 & 64 == 0) by (bit_vector);
    assert(tr.fns[t].body[0] == Node::Test(8));
    assert(tr.fns[t].body[1] == node_of(p, Op::Items(c)));
    lemma_two(s, v is Arr);
}

} // verus!

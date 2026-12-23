//! An object's pass as code (`rt::walk_required`; the same loop stands in
//! today's two-stage text), proved once to give the tree's `pass`: slots
//! seen as bits, containers deferred, four held and the rest walked again.
//! What an object supplies, its names and its members' code, is a trait
//! here, because Verus has no function pointers.
use vstd::prelude::*;
use crate::sem::*;
use crate::tree::*;

verus! {

/// ASSUMED: smalti-json's accessors, as functions of the abstract value.
#[verifier::external_body]
#[derive(Clone, Copy)]
pub struct Value<'a> {
    p: &'a u8,
}

pub uninterp spec fn json(v: Value<'_>) -> J;

pub open spec fn members(v: J) -> Seq<(Seq<char>, J)> {
    match v {
        J::Obj(m) => m,
        _ => Seq::empty(),
    }
}

#[verifier::external_body]
pub struct ObjectIter<'a> {
    p: &'a u8,
}

impl<'a> ObjectIter<'a> {
    pub uninterp spec fn rest(self) -> Seq<(Seq<char>, J)>;

    #[verifier::external_body]
    pub fn next(&mut self) -> (r: Option<(&'a str, Value<'a>)>)
        ensures
            old(self).rest().len() == 0 ==> r is None && final(self).rest() == old(self).rest(),
            old(self).rest().len() > 0 ==> {
                &&& r matches Some((k, v)) && (k@, json(v)) == old(self).rest()[0]
                &&& final(self).rest() == old(self).rest().drop_first()
            },
    {
        unimplemented!()
    }
}

#[verifier::external_body]
pub fn object_iter<'a>(v: Value<'a>) -> (it: ObjectIter<'a>)
    ensures it.rest() == members(json(v)), it.rest().len() < usize::MAX,
{
    unimplemented!()
}

#[verifier::external_body]
pub fn is_container(v: Value<'_>) -> (r: bool)
    ensures r == container(json(v)),
{
    unimplemented!()
}

/// What the generated code supplies for one object. `near` is the
/// module's flag, a ghost beside the code.
pub trait Object {
    spec fn slot(&self, key: Seq<char>) -> Option<int>;
    spec fn decided(&self, slot: Option<int>) -> bool;
    spec fn run(&self, slot: Option<int>, v: J, d: int) -> Out;

    fn find(&self, key: &str) -> (s: u32)
        ensures
            s == u32::MAX ==> self.slot(key@) is None,
            s != u32::MAX ==> s < 64 && self.slot(key@) == Some(s as int),
    ;

    /// `rt::Code::data`.
    fn data(&self, s: u32) -> (r: bool)
        ensures r == self.decided(as_slot(s)),
    ;

    fn member(&self, s: u32, v: Value<'_>, d: u32, Tracked(near): Tracked<&mut bool>) -> (r: bool)
        ensures
            r == self.run(as_slot(s), json(v), d as int).r,
            *final(near) == (*old(near) || self.run(as_slot(s), json(v), d as int).near),
    ;
}

pub open spec fn as_slot(s: u32) -> Option<int> {
    if s == u32::MAX { None } else { Some(s as int) }
}

type Members = Seq<(Seq<char>, J)>;

pub open spec fn o_slots<O: Object>(o: &O, m: Members) -> Seq<Option<int>> {
    Seq::new(m.len(), |i: int| o.slot(m[i].0))
}

pub open spec fn o_early<O: Object>(o: &O, m: Members) -> Seq<bool> {
    Seq::new(m.len(), |i: int| o.decided(o.slot(m[i].0)) || !container(m[i].1))
}

pub open spec fn o_outs<O: Object>(o: &O, m: Members, d: int) -> Seq<Out> {
    Seq::new(m.len(), |i: int| o.run(o.slot(m[i].0), m[i].1, d))
}

pub open spec fn bit(w: u64, s: int) -> bool {
    (w >> (s as u64)) & 1 == 1
}

/// `required` as the mask the generator writes.
pub open spec fn mask_of(required: Seq<usize>, w: u64) -> bool {
    forall|s: int| 0 <= s < 64 ==> (#[trigger] bit(w, s) <==> required.contains(s as usize))
}

proof fn lemma_set(w: u64, s: u32)
    requires s < 64,
    ensures forall|t: int| 0 <= t < 64 ==> #[trigger] bit(w | (1u64 << s), t) == (bit(w, t) || t == s),
{
    assert forall|t: int| 0 <= t < 64 implies #[trigger] bit(w | (1u64 << s), t) == (bit(w, t) || t == s) by {
        let t = t as u64;
        let s = s as u64;
        assert(((w | (1u64 << s)) >> t) & 1 == 1 <==> ((w >> t) & 1 == 1 || t == s)) by (bit_vector)
            requires s < 64, t < 64;
    }
}

proof fn lemma_mask(seen: u64, w: u64)
    ensures seen & w == w <==> forall|s: int| 0 <= s < 64 && #[trigger] bit(w, s) ==> bit(seen, s),
{
    assert((seen & w == w) <==> forall|s: u64| s < 64 && #[trigger] ((w >> s) & 1) == 1 ==> (seen >> s) & 1 == 1) by (bit_vector);
    if forall|s: int| 0 <= s < 64 && #[trigger] bit(w, s) ==> bit(seen, s) {
        assert forall|s: u64| s < 64 && #[trigger] ((w >> s) & 1) == 1 implies (seen >> s) & 1 == 1 by {
            assert(bit(w, s as int));
        }
    }
    if seen & w == w {
        assert forall|s: int| 0 <= s < 64 && #[trigger] bit(w, s) implies bit(seen, s) by {
            let x = s as u64;
            assert((w >> x) & 1 == 1);
        }
    }
}

/// Nothing to take between `a` and `b`.
proof fn lemma_skip(outs: Seq<Out>, sel: Seq<bool>, a: int, b: int)
    requires 0 <= a <= b <= outs.len(), forall|i: int| a <= i < b ==> !sel[i],
    ensures scan(outs, sel, a) == scan(outs, sel, b),
    decreases b - a,
{
    if a < b {
        lemma_skip(outs, sel, a + 1, b);
    }
}

/// `rt::walk_required` (its one-word form), for any object.
#[verifier::loop_isolation(false)]
#[verifier::allow_complex_invariants]
pub fn walk_required<O: Object>(o: &O, v: Value<'_>, d: u32, required: u64, Ghost(req): Ghost<Seq<usize>>, Tracked(near): Tracked<&mut bool>) -> (r: bool)
    requires
        mask_of(req, required),
        forall|i: int| 0 <= i < req.len() ==> #[trigger] req[i] < 64,
    ensures
        ({
            let m = members(json(v));
            let p = pass(o_outs(o, m, d as int), o_early(o, m), o_slots(o, m), req);
            r == p.r && *final(near) == (*old(near) || p.near)
        }),
{
    let ghost m = members(json(v));
    let ghost outs = o_outs(o, m, d as int);
    let ghost early = o_early(o, m);
    let ghost late = others(early);
    let ghost slots = o_slots(o, m);
    let ghost near0 = *near;
    let ghost mut near1 = false;
    let ghost mut held4: Seq<int> = Seq::empty();
    let mut seen = 0u64;
    let mut def: [Option<(u32, Value<'_>)>; 4] = [None; 4];
    let mut n = 0usize;
    let mut rest = usize::MAX;
    let mut it = object_iter(v);
    let mut j = 0usize;
    proof {
        assert forall|t: int| 0 <= t < 64 implies !#[trigger] bit(0, t) by {
            let t = t as u64;
            assert((0u64 >> t) & 1 == 0) by (bit_vector);
        }
        assert(it.rest() =~= m.skip(0));
    }
    while let Some((key, val)) = it.next()
        invariant
            j <= m.len() < usize::MAX, it.rest() == m.skip(j as int),
            outs == o_outs(o, m, d as int), early == o_early(o, m), slots == o_slots(o, m),
            late == others(early),
            *near == (near0 || near1),
            scan(outs, early, 0).r == scan(outs, early, j as int).r,
            scan(outs, early, 0).near == (near1 || scan(outs, early, j as int).near),
            forall|s: int| 0 <= s < 64 ==> (#[trigger] bit(seen, s) <==> exists|i: int| 0 <= i < j && #[trigger] slots[i] == Some(s)),
            n <= 4, n == held4.len(), rest != usize::MAX ==> n == 4 && rest < j,
            forall|i: int| 0 <= i < n ==> {
                let x = #[trigger] held4[i];
                &&& 0 <= x < if rest == usize::MAX { j as int } else { rest as int }
                &&& late[x]
                &&& def@[i] matches Some((s, w)) && as_slot(s) == slots[x] && json(w) == m[x].1
            },
            forall|a: int, b: int| 0 <= a < b < n ==> #[trigger] held4[a] < #[trigger] held4[b],
            forall|x: int| 0 <= x < (if rest == usize::MAX { j as int } else { rest as int }) && #[trigger] late[x] ==> held4.contains(x),
        ensures
            j == m.len(),
        decreases m.len() - j,
    {
        proof {
            assert(m.skip(j as int)[0] == m[j as int]);
            assert(m.skip(j as int).drop_first() =~= m.skip(j + 1));
            assert(slots[j as int] == o.slot(key@));
        }
        let s = o.find(key);
        let ghost seen0 = seen;
        if s != u32::MAX {
            proof { lemma_set(seen, s); }
            seen = seen | (1u64 << s);
        }
        proof {
            assert forall|t: int| 0 <= t < 64 implies (#[trigger] bit(seen, t) <==> exists|i: int| 0 <= i < j + 1 && #[trigger] slots[i] == Some(t)) by {
                if bit(seen0, t) {
                    let i = choose|i: int| 0 <= i < j && #[trigger] slots[i] == Some(t);
                    assert(slots[i] == Some(t));
                }
                if s != u32::MAX && t == s { assert(slots[j as int] == Some(t)); }
            }
        }
        if o.data(s) || !is_container(val) {
            assert(early[j as int]);
            if !o.member(s, val, d, Tracked(near)) {
                proof {
                    assert(outs[j as int] == o.run(as_slot(s), json(val), d as int));
                    assert(scan(outs, early, j as int) == outs[j as int]);
                    assert(!pass(outs, early, slots, req).r);
                    assert(*near == (near0 || near1 || outs[j as int].near));
                }
                return false;
            }
            proof { near1 = near1 || outs[j as int].near; }
        } else {
            assert(late[j as int] && !early[j as int]);
            if n < 4 {
                def[n] = Some((s, val));
                n += 1;
                proof {
                    let h0 = held4;
                    held4 = held4.push(j as int);
                    assert forall|x: int| 0 <= x < j + 1 && #[trigger] late[x] implies held4.contains(x) by {
                        if x < j {
                            assert(h0.contains(x));
                            let i = choose|i: int| 0 <= i < h0.len() && h0[i] == x;
                            assert(held4[i] == x);
                        } else {
                            assert(held4[h0.len() as int] == x);
                        }
                    }
                }
            } else if rest == usize::MAX {
                rest = j;
            }
        }
        j += 1;
    }
    proof {
        assert(j == m.len());
        lemma_mask(seen, required);
        assert((seen & required == required) == held(slots, req)) by {
            if seen & required == required {
                assert forall|r: int| 0 <= r < req.len() implies slots.contains(Some(#[trigger] req[r] as int)) by {
                    assert(req.contains(req[r]));
                    assert(bit(required, req[r] as int));
                    assert(bit(seen, req[r] as int));
                    let i = choose|i: int| 0 <= i < j && #[trigger] slots[i] == Some(req[r] as int);
                    assert(slots[i] == Some(req[r] as int));
                }
            }
            if held(slots, req) {
                assert forall|s: int| 0 <= s < 64 && #[trigger] bit(required, s) implies bit(seen, s) by {
                    let r = choose|r: int| 0 <= r < req.len() && req[r] == s as usize;
                    assert(slots.contains(Some(req[r] as int)));
                    let i = choose|i: int| 0 <= i < slots.len() && slots[i] == Some(req[r] as int);
                    assert(slots[i] == Some(s));
                }
            }
        }
    }
    if seen & required != required {
        return false;
    }
    let ghost near2 = near1;
    let ghost mut near3 = false;
    let ghost end = if rest == usize::MAX { m.len() as int } else { rest as int };
    let ghost mut from: int = 0;
    let mut k = 0usize;
    while k < n
        invariant
            k <= n <= 4, n == held4.len(), 0 <= from <= end <= m.len(),
            outs == o_outs(o, m, d as int), slots == o_slots(o, m), late.len() == m.len(), outs.len() == m.len(),
            *near == (near0 || near2 || near3),
            scan(outs, late, 0).r == scan(outs, late, from).r,
            scan(outs, late, 0).near == (near3 || scan(outs, late, from).near),
            forall|i: int| 0 <= i < n ==> {
                let x = #[trigger] held4[i];
                &&& 0 <= x < end
                &&& late[x]
                &&& def@[i] matches Some((s, w)) && as_slot(s) == slots[x] && json(w) == m[x].1
            },
            forall|a: int, b: int| 0 <= a < b < n ==> #[trigger] held4[a] < #[trigger] held4[b],
            forall|x: int| 0 <= x < end && #[trigger] late[x] ==> held4.contains(x),
            forall|i: int| k <= i < n ==> from <= #[trigger] held4[i],
            forall|i: int| 0 <= i < k ==> #[trigger] held4[i] < from,
            scan(outs, early, 0).r, scan(outs, early, 0).near == near2, held(slots, req),
            late == others(early),
        decreases n - k,
    {
        let ghost x = held4[k as int];
        proof {
            assert forall|i: int| from <= i < x implies !#[trigger] late[i] by {
                if late[i] {
                    assert(held4.contains(i));
                    let q = choose|q: int| 0 <= q < held4.len() && held4[q] == i;
                    if q < k { } else if q > k { assert(held4[k as int] < held4[q]); }
                }
            }
            lemma_skip(outs, late, from, x);
        }
        if let Some((s, w)) = def[k] {
            if !o.member(s, w, d, Tracked(near)) {
                proof {
                    assert(outs[x] == o.run(as_slot(s), json(w), d as int));
                    assert(scan(outs, late, x) == outs[x]);
                }
                return false;
            }
        }
        proof {
            near3 = near3 || outs[x].near;
            from = x + 1;
            assert forall|i: int| k < i < n implies from <= #[trigger] held4[i] by { assert(held4[k as int] < held4[i]); }
        }
        k += 1;
    }
    proof {
        assert forall|i: int| from <= i < end implies !#[trigger] late[i] by {
            if late[i] { assert(held4.contains(i)); }
        }
        lemma_skip(outs, late, from, end);
    }
    if rest == usize::MAX {
        return true;
    }
    // The members from the fifth container on, walked again.
    let mut it = object_iter(v);
    let mut j = 0usize;
    proof { assert(it.rest() =~= m.skip(0)); }
    while let Some((key, val)) = it.next()
        invariant
            j <= m.len() < usize::MAX, it.rest() == m.skip(j as int), rest < m.len(),
            outs == o_outs(o, m, d as int), slots == o_slots(o, m), early == o_early(o, m),
            late == others(early),
            *near == (near0 || near2 || near3),
            ({
                let f = if j < rest { rest as int } else { j as int };
                scan(outs, late, 0).r == scan(outs, late, f).r && scan(outs, late, 0).near == (near3 || scan(outs, late, f).near)
            }),
            scan(outs, early, 0).r, scan(outs, early, 0).near == near2, held(slots, req),
        ensures
            j == m.len(),
        decreases m.len() - j,
    {
        proof {
            assert(m.skip(j as int)[0] == m[j as int]);
            assert(m.skip(j as int).drop_first() =~= m.skip(j + 1));
        }
        if j >= rest && is_container(val) {
            let s = o.find(key);
            if !o.data(s) {
                assert(late[j as int]);
                if !o.member(s, val, d, Tracked(near)) {
                    proof {
                        assert(outs[j as int] == o.run(as_slot(s), json(val), d as int));
                        assert(scan(outs, late, j as int) == outs[j as int]);
                    }
                    return false;
                }
                proof { near3 = near3 || outs[j as int].near; }
            }
        }
        j += 1;
    }
    true
}

} // verus!

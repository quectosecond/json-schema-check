//! The verdict of a module the generator wrote (`module/order.rs`, from
//! `module/order.json`), in the forms Verus takes (`module/forms.sh`), and
//! its proof. Every line ending in `// +` and every `Tracked` argument is
//! the proof's; without them the code is `forms.sh`'s accepted text, which
//! `run.sh` checks.
use vstd::prelude::*;
use vstd::string::*;
use crate::program::*;
use crate::tree::*;
use crate::step::*;
use crate::rt;
use crate::rt::*;

verus! {

// ---- what the module is proved against ----

pub open spec fn object0() -> Obj {
    Obj { names: seq!["at"@, "id"@, "name"@, "parts"@], props: seq![Some(1int), Some(3int), Some(4int), Some(2int)], other: None, required: seq![0int, 1int] }
}
pub open spec fn object1() -> Obj {
    Obj { names: seq!["x"@, "y"@], props: seq![Some(5int), Some(5int)], other: None, required: seq![0int, 1int] }
}
/// The lowered program of `order.json` (written by hand).
pub open spec fn order() -> Program {
    Program { subs: seq![
        seq![Op::Type(4), Op::Object(object0())],
        seq![Op::Type(4), Op::Object(object1())],
        seq![Op::Type(8), Op::Items(6)],
        seq![Op::Type(64)], seq![Op::Type(32)], seq![Op::Type(16)],
        seq![Op::Ref(0)],
    ] }
}
pub open spec fn cert() -> Cert {
    Cert { check: seq![Some(2nat), None, Some(1nat), None, None, None, None], rank: seq![1nat, 0, 1, 0, 0, 0, 0] }
}
pub open spec fn tree() -> Tree { compile(order(), cert()) }

proof fn lemma_tree() ensures good(order(), cert()) {
    let (p, g) = (order(), cert());
    assert forall|t: int, f: int| 0 <= t < p.subs.len() && #[trigger] edge(p, t, f) implies 0 <= f < p.subs.len() && (g.check[f] is Some || g.rank[f] < g.rank[t]) by {
        let (i, c) = choose|i: int, c: int| 0 <= i < p.subs[t].len() && #[trigger] child(p.subs[t][i], c) && target(p, c) == Some(f);
        assert(child(p.subs[t][i], c));
        if t == 0 && i == 1 { let k = choose|k: int| 0 <= k < 4 && object0().props[k] == Some(c); assert(object0().props[k] == Some(c)); }
        if t == 1 && i == 1 { let k = choose|k: int| 0 <= k < 2 && object1().props[k] == Some(c); assert(object1().props[k] == Some(c)); }
    }
}

proof fn lemma_names0() ensures object0().names.no_duplicates(), object0().required.no_duplicates() {
    reveal_strlit("at"); reveal_strlit("id"); reveal_strlit("name"); reveal_strlit("parts");
    assert("at"@[0] == 'a' && "id"@[0] == 'i' && "name"@[0] == 'n' && "parts"@[0] == 'p');
}
proof fn lemma_names1() ensures object1().names.no_duplicates(), object1().required.no_duplicates() {
    reveal_strlit("x"); reveal_strlit("y");
    assert("x"@[0] == 'x' && "y"@[0] == 'y');
}
proof fn lemma_slot0(key: Seq<char>)
    ensures
        key == "at"@ ==> slot_of(object0().names, key) == Some(0int), key == "id"@ ==> slot_of(object0().names, key) == Some(1int),
        key == "name"@ ==> slot_of(object0().names, key) == Some(2int), key == "parts"@ ==> slot_of(object0().names, key) == Some(3int),
        key != "at"@ && key != "id"@ && key != "name"@ && key != "parts"@ ==> slot_of(object0().names, key) is None,
{ lemma_names0(); lemma_slots(object0().names, key); let n = object0().names; assert(n[0] == "at"@ && n[1] == "id"@ && n[2] == "name"@ && n[3] == "parts"@); }
proof fn lemma_slot1(key: Seq<char>)
    ensures
        key == "x"@ ==> slot_of(object1().names, key) == Some(0int), key == "y"@ ==> slot_of(object1().names, key) == Some(1int),
        key != "x"@ && key != "y"@ ==> slot_of(object1().names, key) is None,
{ lemma_names1(); lemma_slots(object1().names, key); let n = object1().names; assert(n[0] == "x"@ && n[1] == "y"@); }
proof fn lemma_word0() ensures word(object0().required, 0x3) { lemma_word_3(object0().required); }
proof fn lemma_word1() ensures word(object1().required, 0x3) { lemma_word_3(object1().required); }
proof fn lemma_word_3(q: Seq<int>) requires q == seq![0int, 1int], ensures word(q, 0x3) {
    assert((3u64 >> 0u64) & 1 == 1 && (3u64 >> 1u64) & 1 == 1) by (bit_vector);
    assert forall|s: int| 0 <= s < 64 && #[trigger] bit(0x3, s) implies q.contains(s) by {
        let t = s as u64;
        assert(t < 64 && (3u64 >> t) & 1 == 1 ==> t == 0 || t == 1) by (bit_vector);
        assert(q[0] == 0 && q[1] == 1);
    }
}
/// `f3` reaches no function that checks the depth: its answer is the same at
/// every depth, so it is written without one.
proof fn lemma_flat(v: J) ensures forall|d: int| #[trigger] func(tree(), 1, v, d) == func(tree(), 1, v, 0) {
    lemma_tree();
    assert forall|d: int| #[trigger] func(tree(), 1, v, d) == func(tree(), 1, v, 0) by {
        let n = node_of(order(), Op::Object(object1()));
        lemma_object_fn(order(), cert(), 1, object1(), v, d);
        lemma_object_fn(order(), cert(), 1, object1(), v, 0);
        assert(member_evals(tree(), 1, n, members(v), d) =~= member_evals(tree(), 1, n, members(v), 0));
    }
}

// ---- the trusted runtime ----

#[verifier::external_body]
pub struct Schema { p: u8 }
impl Schema {
    /// ASSUMED: where generated code hands over, the interpreter gives the
    /// program's meaning.
    #[verifier::external_body]
    fn is_valid(&self, v: rt::Value<'_>) -> (r: bool) ensures forall|b: bool| says(order(), 0, json(v), b) ==> r == b { unimplemented!() }
}
#[verifier::external_body]
fn runtime() -> &'static Schema { unimplemented!() }

// ---- the module ----
    /// The verdict.
    #[inline(never)]
    fn verdict(v: rt::Value<'_>) -> (r: bool)
        ensures forall|b: bool| says(order(), 0, json(v), b) ==> r == b, // +
    {
    let tracked mut nr = rt::token(); // +
    proof { lemma_tree(); } // +
        let ok = f0(v, 0, Tracked(&mut nr));
        if rt::take(Tracked(nr)) {
        return runtime().is_valid(v);
        }
        proof { // +
            theorem(order(), cert(), 0, json(v), 0, ok); // +
            assert forall|b: bool| says(order(), 0, json(v), b) implies ok == b by { lemma_one_answer(order(), 0, json(v), ok, b); } // +
        } // +
        ok
    }


    /// Near the depth bound: the verdict is the runtime's.
    #[cold]
    #[inline(never)]
    fn near(Tracked(nr): Tracked<&mut bool>) -> (r: bool)
        ensures !r, *final(nr), // +
    {
        rt::near(Tracked(nr))
    }

    #[verifier::loop_isolation(false)] // +
    #[verifier::allow_complex_invariants] // +
    #[inline(never)]
    fn f0(v: rt::Value<'_>, d: u32, Tracked(nr): Tracked<&mut bool>) -> (r: bool)
        requires d <= 4066, // +
        ensures *old(nr) ==> *final(nr), *final(nr) || enter(tree(), 0, json(v), d as int) == Some(r), // +
        decreases left(d as int), 1int, // +
    {
    proof { lemma_tree(); } // +
    let ghost d0 = d as int; // +
    if d + 2 >= 4064 { return near(Tracked(nr)); }
    let d = d + 1;
    proof { lemma_names0(); lemma_object_fn(order(), cert(), 0, object0(), json(v), d0); } // +
    if !v.is_object() { return false; }
    {
    proof { // +
        if members(json(v)).len() < 2 && held(object0().names, object0().required, members(json(v))) { lemma_len(object0().names, members(json(v)), object0().required); } // +
    } // +
    if v.len() < 2 { return false; }
    let ghost m = members(json(v)); // +
    let ghost o = object0(); // +
    let ghost res = member_evals(tree(), 0, node_of(order(), Op::Object(o)), m, d0); // +
    let mut seen = 0u64;
    let mut def: [Option<(u32, &str, rt::Value<'_>, usize)>; 4] = [None; 4];
    let mut n = 0usize;
    let mut rest = usize::MAX;
    let mut it = v.object_iter();
    let mut j = 0usize;
    proof { lemma_start(o.names, m, res, *nr, def@); assert(it.rest() =~= m.skip(0)); } // +
    while let Some((key, val)) = it.step()
        invariant // +
            first(o.names, m, res, *nr, seen, def@, n as int, rest as int, j as int), it.rest() == m.skip(j as int), *old(nr) ==> *nr, d == d0 + 1, d0 + 2 < 4064, // +
            m == members(json(v)), m.len() < usize::MAX, o == object0(), res == member_evals(tree(), 0, node_of(order(), Op::Object(o)), m, d0), // +
            func(tree(), 0, json(v), d0) == and(all(res), held(o.names, o.required, m)), // +
        ensures // +
            j == m.len(), // +
        decreases m.len() - j, // +
    {
    proof { assert(m.skip(j as int)[0] == m[j as int]); assert(m.skip(j as int).drop_first() =~= m.skip(j + 1)); lemma_slot0(key@); } // +
    let ghost (near0, seen0, def0, n0, rest0) = (*nr, seen, def@, n as int, rest as int); // +
    let i = j;
    j += 1;
    let slot = (if key == "at" { 0u32 } else if key == "id" { 1u32 } else if key == "name" { 2u32 } else if key == "parts" { 3u32 } else { u32::MAX });
    if slot != u32::MAX { seen |= 1u64 << slot; }
    if rt::is_container(val) { if n < 4 { def[n] = Some((slot, key, val, i)); n += 1; } else if rest == usize::MAX { rest = i; }
    proof { lemma_first(o.names, m, res, near0, *nr, seen0, seen, def0, def@, n0, n as int, rest0, rest as int, i as int, slot); } // +
    continue; }
    if !m1(slot, key, val, d, Tracked(nr)) { 
    proof { assert(res[i as int] == uses(tree(), 0, node_of(order(), Op::Object(o)), as_slot(slot), json(val), d0)); } // +
    return false; }
    proof { lemma_first(o.names, m, res, near0, *nr, seen0, seen, def0, def@, n0, n as int, rest0, rest as int, i as int, slot); } // +
    }
    proof { assert(j == m.len()); lemma_word0(); lemma_required(o.names, m, o.required, seen, 0x3); lemma_turn(o.names, m, res, *nr, seen, def@, n as int, rest as int); } // +
    if !(seen & 0x3 == 0x3) { return false; }
    let mut k = 0usize;
    let mut it = rt::from(v, if rest == usize::MAX { v.len() } else { rest });
    let ghost mut at: int = if rest == usize::MAX { m.len() as int } else { rest as int }; // +
    loop
        invariant // +
            second(m, res, *nr, def@, k as int, n as int, at), defs(o.names, m, def@, n as int), it.rest() == m.skip(at), *old(nr) ==> *nr, d == d0 + 1, d0 + 2 < 4064, // +
            m == members(json(v)), m.len() < usize::MAX, o == object0(), res == member_evals(tree(), 0, node_of(order(), Op::Object(o)), m, d0), // +
            func(tree(), 0, json(v), d0) == and(all(res), held(o.names, o.required, m)), held(o.names, o.required, m), // +
        ensures // +
            *nr || all(res) == Some(true), // +
        decreases n - k, m.len() - at, // +
    {
    let ghost (near0, k0, at0) = (*nr, k as int, at); // +
    proof { // +
        if k >= n && at < m.len() { assert(m.skip(at)[0] == m[at]); assert(m.skip(at).drop_first() =~= m.skip(at + 1)); lemma_slot0(m[at].0); at = at + 1; } // +
    } // +
    let (slot, key, val, j) = if k < n { let Some(e) = def[k] else { break }; k += 1; e } else { match it.step() { Some((key, val)) => { if !rt::is_container(val) {
    proof { lemma_rest(m, res, near0, *nr, def@, k0, n as int, at0); } // +
    continue; } ((if key == "at" { 0u32 } else if key == "id" { 1u32 } else if key == "name" { 2u32 } else if key == "parts" { 3u32 } else { u32::MAX }), key, val, 0usize) } None => break } };
    proof { if k0 < n { assert(def@[k0] is Some); lemma_range(o.names, m[j as int].0); } } // +
    if !m1(slot, key, val, d, Tracked(nr)) { 
    proof { assert(res[if k0 < n { j as int } else { at0 }] == uses(tree(), 0, node_of(order(), Op::Object(o)), as_slot(slot), json(val), d0)); } // +
    return false; }
    proof { if k0 < n { assert(res[j as int] == uses(tree(), 0, node_of(order(), Op::Object(o)), as_slot(slot), json(val), d0)); lemma_kept(m, res, near0, *nr, def@, k0, n as int, at0); } else { assert(res[at0] == uses(tree(), 0, node_of(order(), Op::Object(o)), as_slot(slot), json(val), d0)); lemma_rest(m, res, near0, *nr, def@, k0, n as int, at0); } } // +
    }
    }
    true
    }
    #[verifier::loop_isolation(false)] // +
    #[verifier::allow_complex_invariants] // +
    #[inline(never)]
    fn f4(v: rt::Value<'_>, d: u32, Tracked(nr): Tracked<&mut bool>) -> (r: bool)
        requires d <= 4066, // +
        ensures *old(nr) ==> *final(nr), *final(nr) || enter(tree(), 2, json(v), d as int) == Some(r), // +
        decreases left(d as int), 1int, // +
    {
    proof { lemma_tree(); lemma_array_fn(order(), cert(), 2, 8, 6, json(v), d as int); } // +
    let ghost d0 = d as int; // +
    if d + 1 >= 4064 { return near(Tracked(nr)); }
    let d = d + 1;
    if !v.is_array() { return false; }
    let mut it = v.array_iter();
    let ghost xs = elements(json(v)); // +
    let ghost res = item_evals(tree(), 2, use_of(order(), 6), xs, d0); // +
    let ghost mut j: int = 0; // +
    proof { assert(it.rest() =~= xs.skip(0)); } // +
    while let Some(item) = it.step()
        invariant // +
            0 <= j <= xs.len(), it.rest() == xs.skip(j), *old(nr) ==> *nr, d == d0 + 1, d0 + 1 < 4064, xs == elements(json(v)), // +
            res == item_evals(tree(), 2, use_of(order(), 6), xs, d0), func(tree(), 2, json(v), d0) == all(res), // +
            forall|i: int| 0 <= i < j ==> *nr || #[trigger] res[i] == Some(true), // +
        ensures // +
            j == xs.len(), // +
        decreases xs.len() - j, // +
    {
    proof { lemma_tree(); assert(xs.skip(j)[0] == xs[j]); assert(xs.skip(j).drop_first() =~= xs.skip(j + 1)); assert(res[j] == eval(tree(), 2, Node::Call(0, 2), xs[j], d0)); assert(falls(tree(), 2, 0, 2)); } // +
    if !(f0(item, d + 1, Tracked(nr))) { return false; }
    proof { j = j + 1; } // +
    }
    true
    }
    #[verifier::loop_isolation(false)] // +
    #[verifier::allow_complex_invariants] // +
    #[inline]
    fn f3(v: rt::Value<'_>) -> (r: bool)
        ensures forall|d: int| #[trigger] func(tree(), 1, json(v), d) == Some(r), // +
        decreases 0nat, 1int, // +
    {
    proof { lemma_tree(); lemma_flat(json(v)); } // +
    proof { lemma_names1(); lemma_object_fn(order(), cert(), 1, object1(), json(v), 0int); } // +
    if !v.is_object() { return false; }
    {
    proof { // +
        if members(json(v)).len() < 2 && held(object1().names, object1().required, members(json(v))) { lemma_len(object1().names, members(json(v)), object1().required); } // +
    } // +
    if v.len() < 2 { return false; }
    let ghost m = members(json(v)); // +
    let ghost o = object1(); // +
    let ghost res = member_evals(tree(), 1, node_of(order(), Op::Object(o)), m, 0int); // +
    let mut seen = 0u64;
    let mut def: [Option<(u32, &str, rt::Value<'_>, usize)>; 4] = [None; 4];
    let mut n = 0usize;
    let mut rest = usize::MAX;
    let mut it = v.object_iter();
    let mut j = 0usize;
    proof { lemma_start(o.names, m, res, false, def@); assert(it.rest() =~= m.skip(0)); } // +
    while let Some((key, val)) = it.step()
        invariant // +
            first(o.names, m, res, false, seen, def@, n as int, rest as int, j as int), it.rest() == m.skip(j as int),  // +
            m == members(json(v)), m.len() < usize::MAX, o == object1(), res == member_evals(tree(), 1, node_of(order(), Op::Object(o)), m, 0int), // +
            func(tree(), 1, json(v), 0int) == and(all(res), held(o.names, o.required, m)), // +
        ensures // +
            j == m.len(), // +
        decreases m.len() - j, // +
    {
    proof { assert(m.skip(j as int)[0] == m[j as int]); assert(m.skip(j as int).drop_first() =~= m.skip(j + 1)); lemma_slot1(key@); } // +
    let ghost (near0, seen0, def0, n0, rest0) = (false, seen, def@, n as int, rest as int); // +
    let i = j;
    j += 1;
    let slot = (if key == "x" { 0u32 } else if key == "y" { 1u32 } else { u32::MAX });
    if slot != u32::MAX { seen |= 1u64 << slot; }
    if rt::is_container(val) { if n < 4 { def[n] = Some((slot, key, val, i)); n += 1; } else if rest == usize::MAX { rest = i; }
    proof { lemma_first(o.names, m, res, near0, false, seen0, seen, def0, def@, n0, n as int, rest0, rest as int, i as int, slot); } // +
    continue; }
    if !m2(slot, key, val) { 
    proof { assert(res[i as int] == uses(tree(), 1, node_of(order(), Op::Object(o)), as_slot(slot), json(val), 0int)); } // +
    return false; }
    proof { lemma_first(o.names, m, res, near0, false, seen0, seen, def0, def@, n0, n as int, rest0, rest as int, i as int, slot); } // +
    }
    proof { assert(j == m.len()); lemma_word1(); lemma_required(o.names, m, o.required, seen, 0x3); lemma_turn(o.names, m, res, false, seen, def@, n as int, rest as int); } // +
    if !(seen & 0x3 == 0x3) { return false; }
    let mut k = 0usize;
    let mut it = rt::from(v, if rest == usize::MAX { v.len() } else { rest });
    let ghost mut at: int = if rest == usize::MAX { m.len() as int } else { rest as int }; // +
    loop
        invariant // +
            second(m, res, false, def@, k as int, n as int, at), defs(o.names, m, def@, n as int), it.rest() == m.skip(at),  // +
            m == members(json(v)), m.len() < usize::MAX, o == object1(), res == member_evals(tree(), 1, node_of(order(), Op::Object(o)), m, 0int), // +
            func(tree(), 1, json(v), 0int) == and(all(res), held(o.names, o.required, m)), held(o.names, o.required, m), // +
        ensures // +
            false || all(res) == Some(true), // +
        decreases n - k, m.len() - at, // +
    {
    let ghost (near0, k0, at0) = (false, k as int, at); // +
    proof { // +
        if k >= n && at < m.len() { assert(m.skip(at)[0] == m[at]); assert(m.skip(at).drop_first() =~= m.skip(at + 1)); lemma_slot1(m[at].0); at = at + 1; } // +
    } // +
    let (slot, key, val, j) = if k < n { let Some(e) = def[k] else { break }; k += 1; e } else { match it.step() { Some((key, val)) => { if !rt::is_container(val) {
    proof { lemma_rest(m, res, near0, false, def@, k0, n as int, at0); } // +
    continue; } ((if key == "x" { 0u32 } else if key == "y" { 1u32 } else { u32::MAX }), key, val, 0usize) } None => break } };
    proof { if k0 < n { assert(def@[k0] is Some); lemma_range(o.names, m[j as int].0); } } // +
    if !m2(slot, key, val) { 
    proof { assert(res[if k0 < n { j as int } else { at0 }] == uses(tree(), 1, node_of(order(), Op::Object(o)), as_slot(slot), json(val), 0int)); } // +
    return false; }
    proof { if k0 < n { assert(res[j as int] == uses(tree(), 1, node_of(order(), Op::Object(o)), as_slot(slot), json(val), 0int)); lemma_kept(m, res, near0, false, def@, k0, n as int, at0); } else { assert(res[at0] == uses(tree(), 1, node_of(order(), Op::Object(o)), as_slot(slot), json(val), 0int)); lemma_rest(m, res, near0, false, def@, k0, n as int, at0); } } // +
    }
    }
    true
    }
    #[inline(never)]
    fn m1(slot: u32, key: &str, val: rt::Value<'_>, d: u32, Tracked(nr): Tracked<&mut bool>) -> (r: bool)
        requires 1 <= d <= 4063, slot == u32::MAX || slot < 4, // +
        ensures *old(nr) ==> *final(nr), *final(nr) || uses(tree(), 0, node_of(order(), Op::Object(object0())), as_slot(slot), json(val), d - 1) == Some(r), // +
        decreases left(d as int), 2int, // +
    {
    proof { // +
        lemma_tree(); // +
        assert(use_of(order(), 1) == Node::Call(1, 1) && use_of(order(), 2) == Node::Call(2, 1)); // +
        assert(falls(tree(), 0, 1, 1) && falls(tree(), 0, 2, 1)); // +
        assert(func(tree(), 1, json(val), d as int) == eval(tree(), 0, Node::Call(1, 1), json(val), d - 1)); // +
        assert(enter(tree(), 2, json(val), d as int) == eval(tree(), 0, Node::Call(2, 1), json(val), d - 1)); // +
    } // +
    match slot {
    0 => {
    if !(f3(val)) { return false; }
    true
    }
    1 => {
    if !(rt::type_matches(64, val)) { return false; }
    true
    }
    2 => {
    if !(rt::type_matches(32, val)) { return false; }
    true
    }
    3 => {
    if !(f4(val, d, Tracked(nr))) { return false; }
    true
    }
    _ => {
    true
    }
    }
    }
    #[inline(never)]
    fn m2(slot: u32, key: &str, val: rt::Value<'_>) -> (r: bool)
        requires slot == u32::MAX || slot < 2, // +
        ensures uses(tree(), 1, node_of(order(), Op::Object(object1())), as_slot(slot), json(val), 0) == Some(r), // +
        decreases 0nat, 0int, // +
    {
    proof { lemma_tree(); } // +
    match slot {
    0 | 1 => {
    if !(rt::type_matches(16, val)) { return false; }
    true
    }
    _ => {
    true
    }
    }
    }

} // verus!

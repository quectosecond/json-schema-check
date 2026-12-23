//! The generated code as a tree, and what each construct means. The
//! printer (not written) turns each construct into one fixed Rust pattern.
use vstd::prelude::*;
use crate::sem::*;
use crate::table::*;

verus! {

/// A condition on the value in hand.
pub enum Node {
    /// `true`, `false`.
    True,
    False,
    /// `rt::type_matches(bits, v)`.
    Type(u8),
    /// `if !(c) { return false; }` for each, then `true`.
    All(Vec<Node>),
    /// `c || c || ..`.
    Any(Vec<Node>),
    /// `!c`.
    Not(Box<Node>),
    /// `match v.value_type() { Array => for item in v.array_iter() { .. } }`.
    Items(Box<Node>),
    /// `f(v)`, or `f(v, d + hops)` where the function carries the depth.
    Call { f: usize, hops: usize, carry: bool },
    /// The object's pass, in its three forms.
    Two(Two),
    Arms(Arms),
    Table(Walk),
}

/// Two stages: the slot (a `match` on the name, or the hashed table), then
/// the member's code by a `match` on the slot, equal arms written once.
pub struct Two {
    pub look: Look,
    pub arms: Vec<(Vec<usize>, Node)>,
    pub other: Box<Node>,
    pub required: Vec<usize>,
    pub defer: bool,
}

pub enum Look {
    Match(Vec<String>),
    Hash(Table),
}

/// One `match` on the name, each arm its bit and the member's code.
pub struct Arms {
    pub arms: Vec<(String, Node)>,
    pub other: Box<Node>,
    pub required: Vec<usize>,
    pub defer: bool,
}

/// `rt::walk` and `rt::walk_required` over static data.
pub struct Walk {
    pub table: Table,
    pub codes: Vec<Node>,
    pub rest: Box<Node>,
    pub required: Vec<usize>,
}

/// A generated function: whether it takes the depth, the check at its head
/// (`if d + h >= LIMIT { return near(); }`) and its body, whose calls are
/// made at the depth plus one.
pub struct Func {
    pub carry: bool,
    pub check: Option<u32>,
    pub body: Node,
}

/// A condition's outcome: its value, and whether `near()` ran in it (the
/// module's flag, which nothing but `is_valid` clears).
pub struct Out {
    pub r: bool,
    pub near: bool,
}

pub open spec fn out(r: bool) -> Out {
    Out { r, near: false }
}

/// No meaning: the fuel ran out, a call that does not fit its function, a
/// depth past `u32`. Nothing is known of it, so that no proof of an
/// outcome can go through it.
pub uninterp spec fn stuck() -> Out;

/// Conditions in order, those of `sel` alone, stopping at the first false.
pub open spec fn scan(outs: Seq<Out>, sel: Seq<bool>, i: int) -> Out
    decreases outs.len() - i
{
    if i < 0 || i >= outs.len() {
        out(true)
    } else if !sel[i] {
        scan(outs, sel, i + 1)
    } else if !outs[i].r {
        outs[i]
    } else {
        let x = scan(outs, sel, i + 1);
        Out { r: x.r, near: outs[i].near || x.near }
    }
}

/// Conditions in order, stopping at the first true.
pub open spec fn scan_any(outs: Seq<Out>, i: int) -> Out
    decreases outs.len() - i
{
    if i < 0 || i >= outs.len() {
        out(false)
    } else if outs[i].r {
        outs[i]
    } else {
        let x = scan_any(outs, i + 1);
        Out { r: x.r, near: outs[i].near || x.near }
    }
}

pub open spec fn every(n: nat) -> Seq<bool> {
    Seq::new(n, |i: int| true)
}

pub open spec fn others(sel: Seq<bool>) -> Seq<bool> {
    Seq::new(sel.len(), |i: int| !sel[i])
}

/// An object's pass, whatever its form: the members of `early` in order,
/// then `required` from the slots seen, then the members left.
pub open spec fn pass(outs: Seq<Out>, early: Seq<bool>, slots: Seq<Option<int>>, required: Seq<usize>) -> Out {
    let a = scan(outs, early, 0);
    if !a.r {
        a
    } else if !held(slots, required) {
        Out { r: false, near: a.near }
    } else {
        let b = scan(outs, others(early), 0);
        Out { r: b.r, near: a.near || b.near }
    }
}

/// Every slot of `required` was seen.
pub open spec fn held(slots: Seq<Option<int>>, required: Seq<usize>) -> bool {
    forall|r: int| 0 <= r < required.len() ==> slots.contains(Some(#[trigger] required[r] as int))
}

pub open spec fn container(v: J) -> bool {
    v is Arr || v is Obj
}

/// `rt::Code::data`.
pub open spec fn data(n: Node) -> bool {
    n is True || n is False || n is Type
}

/// A `match` on strings: the first arm that is the key.
pub open spec fn first_name(names: Seq<String>, key: Seq<char>, k: int) -> Option<int>
    decreases names.len() - k
{
    if k < 0 || k >= names.len() {
        None
    } else if names[k]@ == key {
        Some(k)
    } else {
        first_name(names, key, k + 1)
    }
}

pub open spec fn arm_names(arms: Seq<(String, Node)>) -> Seq<String> {
    arms.map_values(|a: (String, Node)| a.0)
}

/// A `match` on the slot: the first arm one of whose patterns it is.
pub open spec fn first_arm(arms: Seq<(Vec<usize>, Node)>, slot: Option<int>, k: int) -> Option<int>
    decreases arms.len() - k
{
    if k < 0 || k >= arms.len() || slot is None {
        None
    } else if exists|j: int| 0 <= j < arms[k].0@.len() && #[trigger] arms[k].0@[j] == slot->0 {
        Some(k)
    } else {
        first_arm(arms, slot, k + 1)
    }
}

pub open spec fn look(l: Look, key: Seq<char>) -> Option<int> {
    match l {
        Look::Match(names) => first_name(names@, key, 0),
        Look::Hash(t) => t.spec_find(key),
    }
}

/// What a condition gives on `v`, the functions of `ir` called with one
/// unit of `fuel` each. `d` is the depth its calls are made at.
pub open spec fn eval(ir: Seq<Func>, n: Node, v: J, d: int, fuel: nat) -> Out
    decreases fuel, n, 0int
{
    match n {
        Node::True => out(true),
        Node::False => out(false),
        Node::Type(b) => out(has_type(b, v)),
        Node::All(cs) => scan(list_outs(ir, cs, v, d, fuel), every(cs@.len()), 0),
        Node::Any(cs) => scan_any(list_outs(ir, cs, v, d, fuel), 0),
        Node::Not(c) => {
            let o = eval(ir, *c, v, d, fuel);
            Out { r: !o.r, near: o.near }
        },
        Node::Items(c) => match v {
            J::Arr(xs) => scan(item_outs(ir, *c, xs, d, fuel), every(xs.len()), 0),
            _ => out(true),
        },
        Node::Call { f, hops, carry } => {
            let a = d + hops;
            if fuel == 0 || f >= ir.len() || ir[f as int].carry != carry || (carry && !(0 <= a <= u32::MAX)) {
                stuck()
            } else {
                let g = ir[f as int];
                match g.check {
                    Some(h) => if !carry || a + h > u32::MAX {
                        stuck()
                    } else if a + h >= LIMIT {
                        Out { r: false, near: true }
                    } else {
                        eval(ir, g.body, v, a + 1, (fuel - 1) as nat)
                    },
                    None => eval(ir, g.body, v, if carry { a + 1 } else { 0 }, (fuel - 1) as nat),
                }
            }
        },
        Node::Two(t) => match v {
            J::Obj(m) => pass(two_outs(ir, t, m, d, fuel), two_early(t, m), two_slots(t, m), t.required@),
            _ => out(true),
        },
        Node::Arms(t) => match v {
            J::Obj(m) => pass(arms_outs(ir, t, m, d, fuel), arms_early(t, m), arms_slots(t, m), t.required@),
            _ => out(true),
        },
        Node::Table(t) => match v {
            J::Obj(m) => pass(table_outs(ir, t, m, d, fuel), table_early(t, m), table_slots(t, m), t.required@),
            _ => out(true),
        },
    }
}

/// Each condition of a list on `v`, and one condition on each item.
pub open spec fn list_outs(ir: Seq<Func>, cs: Vec<Node>, v: J, d: int, fuel: nat) -> Seq<Out>
    decreases fuel, cs, 0int
{
    Seq::new(cs@.len(), |i: int| if 0 <= i < cs@.len() { eval(ir, cs@[i], v, d, fuel) } else { stuck() })
}

pub open spec fn item_outs(ir: Seq<Func>, c: Node, xs: Seq<J>, d: int, fuel: nat) -> Seq<Out>
    decreases fuel, c, 1int
{
    Seq::new(xs.len(), |i: int| eval(ir, c, xs[i], d, fuel))
}

type Members = Seq<(Seq<char>, J)>;

// Two stages: each member's slot, whether it is taken in the first pass
// (not a container, where the pass defers them), and its outcome.
pub open spec fn two_slots(t: Two, m: Members) -> Seq<Option<int>> {
    Seq::new(m.len(), |i: int| look(t.look, m[i].0))
}

pub open spec fn two_early(t: Two, m: Members) -> Seq<bool> {
    Seq::new(m.len(), |i: int| !t.defer || !container(m[i].1))
}

pub open spec fn two_outs(ir: Seq<Func>, t: Two, m: Members, d: int, fuel: nat) -> Seq<Out>
    decreases fuel, t, 0int
{
    Seq::new(m.len(), |i: int| match first_arm(t.arms@, look(t.look, m[i].0), 0) {
        Some(k) => if 0 <= k < t.arms@.len() { eval(ir, t.arms@[k].1, m[i].1, d, fuel) } else { stuck() },
        None => eval(ir, *t.other, m[i].1, d, fuel),
    })
}

// Arms.
pub open spec fn arms_slots(t: Arms, m: Members) -> Seq<Option<int>> {
    Seq::new(m.len(), |i: int| first_name(arm_names(t.arms@), m[i].0, 0))
}

pub open spec fn arms_early(t: Arms, m: Members) -> Seq<bool> {
    Seq::new(m.len(), |i: int| !t.defer || !container(m[i].1))
}

pub open spec fn arms_outs(ir: Seq<Func>, t: Arms, m: Members, d: int, fuel: nat) -> Seq<Out>
    decreases fuel, t, 0int
{
    Seq::new(m.len(), |i: int| match first_name(arm_names(t.arms@), m[i].0, 0) {
        Some(k) => if 0 <= k < t.arms@.len() { eval(ir, t.arms@[k].1, m[i].1, d, fuel) } else { stuck() },
        None => eval(ir, *t.other, m[i].1, d, fuel),
    })
}

// The table: `rt::walk_required` takes a container in the first pass where
// data decides it; `rt::walk`, without `required`, every member.
pub open spec fn table_slots(t: Walk, m: Members) -> Seq<Option<int>> {
    Seq::new(m.len(), |i: int| t.table.spec_find(m[i].0))
}

pub open spec fn table_early(t: Walk, m: Members) -> Seq<bool> {
    Seq::new(m.len(), |i: int| t.required@.len() == 0 || !container(m[i].1) || data(
        match t.table.spec_find(m[i].0) {
            Some(k) => if 0 <= k < t.codes@.len() { t.codes@[k] } else { Node::True },
            None => *t.rest,
        },
    ))
}

pub open spec fn table_outs(ir: Seq<Func>, t: Walk, m: Members, d: int, fuel: nat) -> Seq<Out>
    decreases fuel, t, 0int
{
    Seq::new(m.len(), |i: int| match t.table.spec_find(m[i].0) {
        Some(k) => if 0 <= k < t.codes@.len() { eval(ir, t.codes@[k], m[i].1, d, fuel) } else { stuck() },
        None => eval(ir, *t.rest, m[i].1, d, fuel),
    })
}

// The lemmas every form shares.

/// Near the bound, or the truth.
pub open spec fn ok(o: Out, truth: bool) -> bool {
    o.near || o.r == truth
}

pub proof fn lemma_scan(outs: Seq<Out>, sel: Seq<bool>, truth: Seq<bool>, i: int)
    requires
        0 <= i <= outs.len(),
        forall|j: int| i <= j < outs.len() && sel[j] ==> ok(#[trigger] outs[j], truth[j]),
    ensures
        ok(scan(outs, sel, i), forall|j: int| i <= j < outs.len() && sel[j] ==> #[trigger] truth[j]),
    decreases outs.len() - i,
{
    if i < outs.len() {
        lemma_scan(outs, sel, truth, i + 1);
        let rest = forall|j: int| i + 1 <= j < outs.len() && sel[j] ==> #[trigger] truth[j];
        let all = forall|j: int| i <= j < outs.len() && sel[j] ==> #[trigger] truth[j];
        assert(all == (rest && (sel[i] ==> truth[i])));
    }
}

pub proof fn lemma_scan_any(outs: Seq<Out>, truth: Seq<bool>, i: int)
    requires
        0 <= i <= outs.len(),
        forall|j: int| i <= j < outs.len() ==> ok(#[trigger] outs[j], truth[j]),
    ensures
        ok(scan_any(outs, i), exists|j: int| i <= j < outs.len() && #[trigger] truth[j]),
    decreases outs.len() - i,
{
    if i < outs.len() {
        lemma_scan_any(outs, truth, i + 1);
        let rest = exists|j: int| i + 1 <= j < outs.len() && #[trigger] truth[j];
        let any = exists|j: int| i <= j < outs.len() && #[trigger] truth[j];
        if truth[i] { assert(any); }
        if rest { assert(any); }
        assert(any == (rest || truth[i]));
    }
}

pub proof fn lemma_pass(outs: Seq<Out>, early: Seq<bool>, slots: Seq<Option<int>>, required: Seq<usize>, truth: Seq<bool>)
    requires
        early.len() == outs.len(),
        forall|j: int| 0 <= j < outs.len() ==> ok(#[trigger] outs[j], truth[j]),
    ensures
        ok(
            pass(outs, early, slots, required),
            held(slots, required) && forall|j: int| 0 <= j < outs.len() ==> #[trigger] truth[j],
        ),
{
    let late = others(early);
    lemma_scan(outs, early, truth, 0);
    lemma_scan(outs, late, truth, 0);
    let a = forall|j: int| 0 <= j < outs.len() && early[j] ==> #[trigger] truth[j];
    let b = forall|j: int| 0 <= j < outs.len() && late[j] ==> #[trigger] truth[j];
    let all = forall|j: int| 0 <= j < outs.len() ==> #[trigger] truth[j];
    assert(all == (a && b)) by {
        if a && b {
            assert forall|j: int| 0 <= j < outs.len() implies #[trigger] truth[j] by {
                if !early[j] { assert(late[j]); }
            }
        }
    }
}

} // verus!

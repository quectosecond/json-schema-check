//! The tree: six kinds of node and a function. `None` is a hand-over to the
//! runtime.
use vstd::prelude::*;
use crate::program::*;

verus! {

pub spec const LIMIT: int = 4064;

pub enum Node {
    /// The value has one of these types.
    Test(u8),
    /// Anything holds.
    True,
    /// Function `f` holds of the value, entered `inc` deeper.
    Call(int, nat),
    /// The node does not hold.
    Not(Box<Node>),
    /// The node holds of every element, if the value is an array.
    Each(Box<Node>),
    /// If the value is an object: each member's node holds of it, the one
    /// its name's slot has or `other`, and the required slots occur.
    Members(Seq<Seq<char>>, Seq<Node>, Box<Node>, Seq<int>),
}

/// A function holds if all its nodes do. `check` is the depth it adds to the
/// one it is entered at for the test against `LIMIT`.
pub struct Func { pub check: Option<nat>, pub body: Seq<Node> }

/// A function's `rank` bounds the calls below it before a checked one.
pub struct Tree { pub fns: Seq<Func>, pub rank: Seq<nat> }

pub open spec fn left(d: int) -> nat { if d < LIMIT { (LIMIT - d) as nat } else { 0 } }

pub open spec fn code(codes: Seq<Node>, other: Node, slot: Option<int>) -> Node {
    match slot { Some(k) if 0 <= k < codes.len() => codes[k], _ => other }
}

/// The call from `t` to `f` is one the measure allows: to a lower rank, or
/// deeper into a function that checks the depth.
pub open spec fn falls(tr: Tree, t: int, f: int, inc: nat) -> bool {
    &&& 0 <= f < tr.fns.len() && f < tr.rank.len() && 0 <= t < tr.rank.len()
    &&& tr.rank[f] < tr.rank[t] || (inc > 0 && tr.fns[f].check is Some)
}

pub open spec fn near(f: Func, d: int) -> bool {
    f.check matches Some(h) && d + h >= LIMIT
}

/// Node `n` of function `t`, on `v`, at the depth `d`.
pub open spec fn eval(tr: Tree, t: int, n: Node, v: J, d: int) -> Option<bool>
    decreases left(d), (if 0 <= t < tr.rank.len() { tr.rank[t] } else { 0 }), 1int, n, 1int,
{
    match n {
        Node::Test(b) => Some(has_type(b, v)),
        Node::True => Some(true),
        Node::Call(f, inc) => if !falls(tr, t, f, inc) { arbitrary() } else if near(tr.fns[f], d + inc) { None } else { func(tr, f, v, d + inc) },
        Node::Not(c) => not(eval(tr, t, *c, v, d)),
        Node::Each(c) => all(item_evals(tr, t, *c, elements(v), d)),
        Node::Members(names, codes, other, required) => if !(v is Obj) { Some(true) } else {
            and(all(member_evals(tr, t, n, members(v), d)),
                held(names, required, members(v)))
        },
    }
}

pub open spec fn item_evals(tr: Tree, t: int, c: Node, xs: Seq<J>, d: int) -> Seq<Option<bool>>
    decreases left(d), (if 0 <= t < tr.rank.len() { tr.rank[t] } else { 0 }), 1int, c, 2int,
{
    Seq::new(xs.len(), |i: int| eval(tr, t, c, xs[i], d))
}

pub open spec fn member_evals(tr: Tree, t: int, n: Node, m: Members, d: int) -> Seq<Option<bool>>
    decreases left(d), (if 0 <= t < tr.rank.len() { tr.rank[t] } else { 0 }), 1int, n, 0int,
{
    match n {
        Node::Members(names, codes, other, _) => Seq::new(m.len(), |i: int| match slot_of(names, m[i].0) {
            Some(k) if 0 <= k < codes.len() => eval(tr, t, codes[k], m[i].1, d),
            _ => eval(tr, t, *other, m[i].1, d),
        }),
        _ => Seq::empty(),
    }
}

pub open spec fn body_evals(tr: Tree, t: int, v: J, d: int) -> Seq<Option<bool>>
    decreases left(d), (if 0 <= t < tr.rank.len() { tr.rank[t] } else { 0 }), 2int,
{
    Seq::new(tr.fns[t].body.len(), |i: int| eval(tr, t, tr.fns[t].body[i], v, d))
}

pub open spec fn func(tr: Tree, f: int, v: J, d: int) -> Option<bool>
    decreases left(d), (if 0 <= f < tr.rank.len() { tr.rank[f] } else { 0 }), 3int,
{
    if 0 <= f < tr.fns.len() {
        all(body_evals(tr, f, v, d))
    } else { None }
}

/// A function as it is called: its check, then its body.
pub open spec fn enter(tr: Tree, f: int, v: J, d: int) -> Option<bool> {
    if 0 <= f < tr.fns.len() && near(tr.fns[f], d) { None } else { func(tr, f, v, d) }
}

} // verus!

//! What a lowered program means: no depth, no order of evaluation.
use vstd::prelude::*;

verus! {

/// A JSON value.
pub enum J {
    Null,
    Bool(bool),
    Num(bool, int), // whether it is a whole number, and which number
    Str(Seq<char>),
    Arr(Seq<J>),
    Obj(Seq<(Seq<char>, J)>),
}

pub open spec fn has_type(bits: u8, v: J) -> bool {
    match v {
        J::Null => bits & 1 != 0,
        J::Bool(_) => bits & 2 != 0,
        J::Obj(_) => bits & 4 != 0,
        J::Arr(_) => bits & 8 != 0,
        J::Str(_) => bits & 32 != 0,
        J::Num(whole, _) => bits & 16 != 0 || (bits & 64 != 0 && whole),
    }
}

pub type Members = Seq<(Seq<char>, J)>;

pub open spec fn members(v: J) -> Members {
    match v { J::Obj(m) => m, _ => Seq::empty() }
}

pub open spec fn elements(v: J) -> Seq<J> {
    match v { J::Arr(xs) => xs, _ => Seq::empty() }
}

/// `properties`, `additionalProperties` (`None`: anything), `required`
/// (slots into `names`).
pub struct Obj {
    pub names: Seq<Seq<char>>,
    pub props: Seq<Option<int>>,
    pub other: Option<int>,
    pub required: Seq<int>,
}

pub enum Op { Type(u8), Ref(int), Not(int), Items(int), Object(Obj) }

pub struct Program { pub subs: Seq<Seq<Op>> }

pub open spec fn slot_of(names: Seq<Seq<char>>, key: Seq<char>) -> Option<int> {
    if exists|k: int| 0 <= k < names.len() && names[k] == key {
        Some(choose|k: int| 0 <= k < names.len() && names[k] == key)
    } else { None }
}

pub open spec fn member_sub(o: Obj, slot: Option<int>) -> Option<int> {
    match slot { Some(k) if 0 <= k < o.props.len() => o.props[k], _ => o.other }
}

pub open spec fn occurs(names: Seq<Seq<char>>, m: Members, s: int) -> bool {
    exists|i: int| 0 <= i < m.len() && slot_of(names, (#[trigger] m[i]).0) == Some(s)
}

pub open spec fn held(names: Seq<Seq<char>>, required: Seq<int>, m: Members) -> bool {
    forall|r: int| 0 <= r < required.len() ==> occurs(names, m, #[trigger] required[r])
}

/// "And" of answers of which some may be missing, whatever their order.
pub open spec fn all(s: Seq<Option<bool>>) -> Option<bool> {
    if exists|i: int| 0 <= i < s.len() && #[trigger] s[i] == Some(false) { Some(false) }
    else if forall|i: int| 0 <= i < s.len() ==> #[trigger] s[i] == Some(true) { Some(true) }
    else { None }
}

pub open spec fn and(a: Option<bool>, b: bool) -> Option<bool> {
    if !b { Some(false) } else { a }
}

pub open spec fn not(a: Option<bool>) -> Option<bool> {
    match a { Some(b) => Some(!b), None => None }
}

/// The answer reached in at most `k` steps of unfolding, `None` if none is.
pub open spec fn mean(p: Program, t: int, v: J, k: nat) -> Option<bool>
    decreases k, 0int,
{
    if k == 0 || !(0 <= t < p.subs.len()) { None } else {
        all(op_means(p, t, v, (k - 1) as nat))
    }
}

pub open spec fn op_mean(p: Program, op: Op, v: J, k: nat) -> Option<bool>
    decreases k, 3int,
{
    match op {
        Op::Type(b) => Some(has_type(b, v)),
        Op::Ref(c) => mean(p, c, v, k),
        Op::Not(c) => not(mean(p, c, v, k)),
        Op::Items(c) => all(item_means(p, c, elements(v), k)),
        Op::Object(o) => if !(v is Obj) { Some(true) } else {
            and(all(member_means(p, o, members(v), k)),
                held(o.names, o.required, members(v)))
        },
    }
}

pub open spec fn sub_mean(p: Program, c: Option<int>, v: J, k: nat) -> Option<bool>
    decreases k, 1int,
{
    match c { Some(c) => mean(p, c, v, k), None => Some(true) }
}

pub open spec fn op_means(p: Program, t: int, v: J, k: nat) -> Seq<Option<bool>>
    decreases k, 4int,
{
    Seq::new(p.subs[t].len(), |i: int| op_mean(p, p.subs[t][i], v, k))
}

pub open spec fn item_means(p: Program, c: int, xs: Seq<J>, k: nat) -> Seq<Option<bool>>
    decreases k, 1int,
{
    Seq::new(xs.len(), |i: int| mean(p, c, xs[i], k))
}

pub open spec fn member_means(p: Program, o: Obj, m: Members, k: nat) -> Seq<Option<bool>>
    decreases k, 2int,
{
    Seq::new(m.len(), |i: int| sub_mean(p, member_sub(o, slot_of(o.names, m[i].0)), m[i].1, k))
}

/// The meaning: the program says `b` of `v`. A schema that never reaches an
/// answer (`{"$ref": "#"}`) says nothing.
pub open spec fn says(p: Program, t: int, v: J, b: bool) -> bool {
    exists|k: nat| #[trigger] mean(p, t, v, k) == Some(b)
}

/// `b` refines `a`: the same answers, perhaps more.
pub open spec fn more(a: Option<bool>, b: Option<bool>) -> bool {
    a is Some ==> b == a
}

pub proof fn lemma_all(a: Seq<Option<bool>>, b: Seq<Option<bool>>)
    requires a.len() == b.len(), forall|i: int| 0 <= i < a.len() ==> more(#[trigger] a[i], b[i]),
    ensures more(all(a), all(b)),
{
    if all(a) == Some(false) {
        let i = choose|i: int| 0 <= i < a.len() && #[trigger] a[i] == Some(false);
        assert(b[i] == Some(false));
    } else if all(a) == Some(true) {
        assert forall|i: int| 0 <= i < b.len() implies #[trigger] b[i] == Some(true) by { assert(a[i] == Some(true)); }
    }
}

/// More steps never change an answer, so the meaning is one answer.
pub proof fn lemma_more(p: Program, t: int, v: J, k: nat, l: nat)
    requires k <= l,
    ensures more(mean(p, t, v, k), mean(p, t, v, l)),
    decreases k,
{
    if k > 0 && 0 <= t < p.subs.len() {
        let a = op_means(p, t, v, (k - 1) as nat);
        let b = op_means(p, t, v, (l - 1) as nat);
        assert forall|i: int| 0 <= i < a.len() implies more(#[trigger] a[i], b[i]) by {
            let (k, l) = ((k - 1) as nat, (l - 1) as nat);
            match p.subs[t][i] {
                Op::Type(_) => {},
                Op::Ref(c) | Op::Not(c) => lemma_more(p, c, v, k, l),
                Op::Items(c) => {
                    let xs = elements(v);
                    let x = item_means(p, c, xs, k);
                    let y = item_means(p, c, xs, l);
                    assert forall|i: int| 0 <= i < x.len() implies more(#[trigger] x[i], y[i]) by { lemma_more(p, c, xs[i], k, l); }
                    lemma_all(x, y);
                },
                Op::Object(o) => {
                    let m = members(v);
                    let x = member_means(p, o, m, k);
                    let y = member_means(p, o, m, l);
                    assert forall|i: int| 0 <= i < x.len() implies more(#[trigger] x[i], y[i]) by {
                        if let Some(c) = member_sub(o, slot_of(o.names, m[i].0)) { lemma_more(p, c, m[i].1, k, l); }
                    }
                    lemma_all(x, y);
                },
            }
        }
        lemma_all(a, b);
    }
}

pub proof fn lemma_one_answer(p: Program, t: int, v: J, a: bool, b: bool)
    requires says(p, t, v, a), says(p, t, v, b),
    ensures a == b,
{
    let k = choose|k: nat| #[trigger] mean(p, t, v, k) == Some(a);
    let l = choose|l: nat| #[trigger] mean(p, t, v, l) == Some(b);
    if k <= l { lemma_more(p, t, v, k, l); } else { lemma_more(p, t, v, l, k); }
}

} // verus!

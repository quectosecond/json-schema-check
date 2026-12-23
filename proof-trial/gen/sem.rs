//! What a lowered program means (a subset of `src/program.rs`): the
//! verdict of a subschema on an abstract JSON value, entered at a depth.
use vstd::prelude::*;

verus! {

/// `validate::MAX_DEPTH` and `emit::LIMIT` (the bound less `MARGIN`).
pub const MAX: u32 = 4096;
pub const LIMIT: u32 = 4064;

/// An abstract JSON value: members in document order, duplicates kept.
pub enum J {
    Null,
    Bool(bool),
    Num(bool /* an integer */, int /* which number */),
    Str(Seq<char>),
    Arr(Seq<J>),
    Obj(Seq<(Seq<char>, J)>),
}

/// `rt::type_matches`, the bits of `schema::types`.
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

pub enum Op {
    False,
    Type(u8),
    Ref(usize),
    Not(usize),
    AnyOf(Vec<usize>),
    Items(usize),
    Object(ObjSpec),
}

/// `program::ObjSpec`: names, each one's subschema (`None` for a name only
/// `required` asks for), any other member's, and `required` as slots.
pub struct ObjSpec {
    pub names: Vec<String>,
    pub props: Vec<Option<usize>>,
    pub additional: Option<usize>,
    pub required: Vec<usize>,
}

/// A subschema: its ops, all of which must hold.
pub struct Sub {
    pub ops: Vec<Op>,
}

pub struct Program {
    pub subs: Vec<Sub>,
    pub root: usize,
}

/// `k` is the slot of `key`.
pub open spec fn is_slot(names: Seq<String>, key: Seq<char>, k: int) -> bool {
    0 <= k < names.len() && names[k]@ == key
}

pub open spec fn slot_of(names: Seq<String>, key: Seq<char>) -> Option<int> {
    if exists|k: int| is_slot(names, key, k) {
        Some(choose|k: int| is_slot(names, key, k))
    } else {
        None
    }
}

/// The subschema a member is held to: its name's, else `additional`.
pub open spec fn member_sub(o: ObjSpec, slot: Option<int>) -> Option<usize> {
    match slot {
        Some(k) if o.props@[k] is Some => o.props@[k],
        _ => o.additional,
    }
}

pub open spec fn required_held(o: ObjSpec, m: Seq<(Seq<char>, J)>) -> bool {
    forall|r: int| 0 <= r < o.required@.len() ==>
        exists|i: int| 0 <= i < m.len() && (#[trigger] m[i]).0 == o.names@[#[trigger] o.required@[r] as int]@
}

/// Subschema `t` on `v`, entered at depth `d`: the interpreter's verdict
/// (an evaluation nested deeper than `MAX` fails).
pub open spec fn sem(p: Program, t: int, v: J, d: int) -> bool
    decreases MAX - d, 1int
{
    if d < 0 || d >= MAX || t < 0 || t >= p.subs@.len() {
        false
    } else {
        forall|k: int| 0 <= k < p.subs@[t].ops@.len() ==> op_sem(p, #[trigger] p.subs@[t].ops@[k], v, d)
    }
}

/// One op of a frame at depth `d`, whose subschemas are entered at `d + 1`.
pub open spec fn op_sem(p: Program, op: Op, v: J, d: int) -> bool
    decreases MAX - d, 0int
{
    if d < 0 || d >= MAX {
        false
    } else {
        match op {
            Op::False => false,
            Op::Type(b) => has_type(b, v),
            Op::Ref(t) => sem(p, t as int, v, d + 1),
            Op::Not(t) => !sem(p, t as int, v, d + 1),
            Op::AnyOf(l) => exists|k: int| 0 <= k < l@.len() && sem(p, #[trigger] l@[k] as int, v, d + 1),
            Op::Items(t) => match v {
                J::Arr(xs) => forall|i: int| 0 <= i < xs.len() ==> sem(p, t as int, #[trigger] xs[i], d + 1),
                _ => true,
            },
            Op::Object(o) => match v {
                J::Obj(m) => required_held(o, m)
                    && forall|i: int| 0 <= i < m.len() ==>
                        match member_sub(o, slot_of(o.names@, (#[trigger] m[i]).0)) {
                            Some(t) => sem(p, t as int, m[i].1, d + 1),
                            None => true,
                        },
                _ => true,
            },
        }
    }
}

pub open spec fn has_id(l: Seq<usize>, t: int) -> bool {
    exists|k: int| 0 <= k < l.len() && #[trigger] l[k] == t
}

/// A subschema the op evaluates.
pub open spec fn op_child(op: Op, t: int) -> bool {
    match op {
        Op::False | Op::Type(_) => false,
        Op::Ref(u) | Op::Not(u) | Op::Items(u) => t == u,
        Op::AnyOf(l) => has_id(l@, t),
        Op::Object(o) => o.additional == Some(t as usize) && 0 <= t <= usize::MAX
            || exists|k: int| 0 <= k < o.props@.len() && #[trigger] o.props@[k] == Some(t as usize) && 0 <= t <= usize::MAX,
    }
}

pub open spec fn obj_wf(o: ObjSpec) -> bool {
    &&& o.names@.len() == o.props@.len()
    &&& o.names@.len() < 0x1000_0000
    &&& forall|r: int| 0 <= r < o.required@.len() ==> (#[trigger] o.required@[r]) < o.names@.len()
    &&& distinct(o.names@)
}

pub open spec fn distinct(names: Seq<String>) -> bool {
    forall|i: int, j: int| 0 <= i < names.len() && 0 <= j < names.len() && (#[trigger] names[i])@ == (#[trigger] names[j])@ ==> i == j
}

/// What the compile step asks of a program: ids in range, names distinct.
pub open spec fn wf(p: Program) -> bool {
    &&& p.subs@.len() < 0x1000_0000
    &&& p.root < p.subs@.len()
    &&& forall|t: int, k: int| 0 <= t < p.subs@.len() && 0 <= k < p.subs@[t].ops@.len() ==> {
        &&& forall|c: int| #[trigger] op_child(#[trigger] p.subs@[t].ops@[k], c) ==> 0 <= c < p.subs@.len()
        &&& p.subs@[t].ops@[k] matches Op::Object(o) ==> obj_wf(o)
    }
}

pub open spec fn edge(p: Program, t: int, c: int) -> bool {
    0 <= t < p.subs@.len() && exists|k: int| 0 <= k < p.subs@[t].ops@.len() && op_child(#[trigger] p.subs@[t].ops@[k], c)
}

} // verus!

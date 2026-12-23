//! The compile step: a lowered program to the tree, each emitter proved
//! for every program and every value (`computes`), and the theorem.
use vstd::prelude::*;
use crate::sem::*;
use crate::table::*;
use crate::tree::*;

verus! {

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Form {
    TwoStage,
    Arms,
    Table,
}

/// `graph.rs`'s analyses, as a certificate: the generator checks it
/// (`check_graph`), so that the analyses themselves need no proof.
pub struct Graph {
    pub on_cycle: Vec<bool>,
    pub carries: Vec<bool>,
    pub h: Vec<u32>,
}

/// The target of a `$ref` alone.
pub open spec fn ref_of(p: Program, t: int) -> Option<int> {
    if p.subs@[t].ops@.len() == 1 {
        match p.subs@[t].ops@[0] {
            Op::Ref(u) => Some(u as int),
            _ => None,
        }
    } else {
        None
    }
}

pub open spec fn cert_edge(g: Graph, t: int, c: int) -> bool {
    &&& g.h@[t] >= 1 + if g.on_cycle@[c] { 0 } else { g.h@[c] as int }
    &&& g.carries@[c] ==> g.carries@[t]
}

pub open spec fn cert(p: Program, g: Graph) -> bool {
    let n = p.subs@.len();
    &&& g.on_cycle@.len() == n && g.carries@.len() == n && g.h@.len() == n
    &&& forall|t: int, c: int| #[trigger] edge(p, t, c) ==> cert_edge(g, t, c)
    &&& forall|t: int| 0 <= t < n && #[trigger] g.on_cycle@[t] ==> g.carries@[t] && g.h@[t] < 0x1000_0000 && exists|c: int| edge(p, t, c)
    &&& forall|t: int| 0 <= t < n && #[trigger] g.on_cycle@[t] && ref_of(p, t) is Some ==> g.on_cycle@[ref_of(p, t)->0]
}

/// The depths a function may be entered at.
pub open spec fn room(p: Program, g: Graph, t: int, e: int) -> bool {
    0 <= e && if g.on_cycle@[t] { e <= LIMIT + p.subs@.len() } else { e + g.h@[t] < LIMIT }
}

/// Every call of a function gives its subschema's verdict, with this fuel
/// or less.
pub open spec fn calls_ok(p: Program, g: Graph, ir: Seq<Func>, fuel: nat) -> bool {
    forall|t: int, hops: usize, carry: bool, v: J, d: int, e: int, f: nat|
        #![trigger eval(ir, Node::Call { f: t as usize, hops, carry }, v, d, f), sem(p, t, v, e)]
        0 <= t < p.subs@.len() && f <= fuel && f >= 1 && f >= MAX - e + 1 && room(p, g, t, e)
            && carry == g.carries@[t] && (carry ==> e == d + hops)
            ==> ok(eval(ir, Node::Call { f: t as usize, hops, carry }, v, d, f), sem(p, t, v, e))
}

/// What a node stands for.
pub enum Src {
    Child(int),
    OpOf(Op),
    Body(int),
    Member(ObjSpec, Option<int>),
}

/// Its verdict, the subschemas of the frame it is in entered at `e`.
pub open spec fn truth(p: Program, s: Src, v: J, e: int) -> bool {
    match s {
        Src::Child(t) => sem(p, t, v, e),
        Src::OpOf(op) => op_sem(p, op, v, e - 1),
        Src::Body(t) => sem(p, t, v, e - 1),
        Src::Member(o, slot) => match member_sub(o, slot) {
            Some(t) => sem(p, t as int, v, e),
            None => true,
        },
    }
}

/// The frame of subschema `top`, whose subschemas are entered at `e`; `d`
/// is the depth its code holds, where it carries one.
pub open spec fn frame(g: Graph, top: int, e: int, d: int, fuel: nat) -> bool {
    e >= 1 && e - 1 + g.h@[top] < LIMIT && (g.carries@[top] ==> d == e) && fuel >= MAX - e + 1
}

/// `n`, in `top`'s function, gives `s`'s verdict on every value, whatever
/// the module, provided its calls do.
#[verifier::opaque]
pub open spec fn computes(p: Program, g: Graph, top: int, n: Node, s: Src) -> bool {
    forall|ir: Seq<Func>, v: J, e: int, d: int, fuel: nat|
        #![trigger eval(ir, n, v, d, fuel), truth(p, s, v, e)]
        calls_ok(p, g, ir, fuel) && frame(g, top, e, d, fuel) ==> ok(eval(ir, n, v, d, fuel), truth(p, s, v, e))
}

proof fn use_it(p: Program, g: Graph, top: int, n: Node, s: Src, ir: Seq<Func>, v: J, e: int, d: int, fuel: nat)
    requires
        computes(p, g, top, n, s),
        calls_ok(p, g, ir, fuel),
        frame(g, top, e, d, fuel),
    ensures
        ok(eval(ir, n, v, d, fuel), truth(p, s, v, e)),
{
    reveal(computes);
}

/// What a call writes: a test, or a call of a function.
pub open spec fn flat(n: Node) -> bool {
    data(n) || n is Call
}

// `$ref`s alone, followed (`Em::follow`).

pub open spec fn hop(p: Program, t: int, k: int) -> int
    decreases k
{
    if k <= 0 { t } else { ref_of(p, hop(p, t, k - 1))->0 }
}

pub open spec fn chain(p: Program, t: int, k: int) -> bool {
    forall|j: int| 0 <= j < k ==> ref_of(p, #[trigger] hop(p, t, j)) is Some
}

proof fn lemma_hop(p: Program, t: int, k: int)
    requires wf(p), 0 <= t < p.subs@.len(), chain(p, t, k), 0 <= k,
    ensures 0 <= hop(p, t, k) < p.subs@.len(),
    decreases k,
{
    if k > 0 {
        lemma_hop(p, t, k - 1);
        let x = hop(p, t, k - 1);
        assert(ref_of(p, x) is Some);
        assert(op_child(p.subs@[x].ops@[0], hop(p, t, k)));
    }
}

proof fn lemma_ref_sem(p: Program, x: int, v: J, e: int)
    requires wf(p), 0 <= x < p.subs@.len(), ref_of(p, x) is Some, 0 <= e,
    ensures sem(p, x, v, e) == sem(p, ref_of(p, x)->0, v, e + 1),
{
    let op = p.subs@[x].ops@[0];
    if e < MAX {
        assert(sem(p, x, v, e) == op_sem(p, op, v, e));
    } else {
    }
}

proof fn lemma_chain_sem(p: Program, t: int, k: int, v: J, e: int)
    requires wf(p), 0 <= t < p.subs@.len(), chain(p, t, k), 0 <= k, 0 <= e,
    ensures sem(p, t, v, e) == sem(p, hop(p, t, k), v, e + k),
    decreases k,
{
    if k > 0 {
        lemma_chain_sem(p, t, k - 1, v, e);
        lemma_hop(p, t, k - 1);
        assert(ref_of(p, hop(p, t, k - 1)) is Some);
        lemma_ref_sem(p, hop(p, t, k - 1), v, e + k - 1);
    }
}

/// A loop of `$ref`s alone holds of nothing (the depth bound).
proof fn lemma_loop(p: Program, t: int, i: int, j: int, k: int, v: J, e: int)
    requires wf(p), 0 <= t < p.subs@.len(), chain(p, t, k), 0 <= i <= k, 0 <= j < k, hop(p, t, k) == hop(p, t, j), 0 <= e,
    ensures !sem(p, hop(p, t, i), v, e),
    decreases MAX - e,
{
    let i = if i == k { j } else { i };
    lemma_hop(p, t, i);
    if e < MAX {
        assert(ref_of(p, hop(p, t, i)) is Some);
        lemma_ref_sem(p, hop(p, t, i), v, e);
        lemma_loop(p, t, i + 1, j, k, v, e + 1);
    }
}

/// The depths a subschema may be entered at, before its `$ref`s.
pub open spec fn start(g: Graph, t: int, e: int) -> bool {
    0 <= e && if g.on_cycle@[t] { e <= LIMIT } else { e + g.h@[t] < LIMIT }
}

/// The room a call has, and whether its function carries the depth.
proof fn lemma_chain_room(p: Program, g: Graph, t: int, k: int, e: int)
    requires
        wf(p), cert(p, g), 0 <= t < p.subs@.len(), chain(p, t, k), 0 <= k, start(g, t, e),
    ensures
        0 <= hop(p, t, k) < p.subs@.len(),
        g.carries@[hop(p, t, k)] ==> g.carries@[t],
        g.on_cycle@[hop(p, t, k)] ==> e + k <= LIMIT + k,
        !g.on_cycle@[hop(p, t, k)] ==> e + k + g.h@[hop(p, t, k)] < LIMIT,
    decreases k,
{
    if k > 0 {
        lemma_chain_room(p, g, t, k - 1, e);
        let x = hop(p, t, k - 1);
        assert(ref_of(p, x) is Some);
        assert(op_child(p.subs@[x].ops@[0], hop(p, t, k)));
        assert(edge(p, x, hop(p, t, k)));
        lemma_hop(p, t, k);
        assert(cert_edge(g, x, hop(p, t, k)));
    }
}

proof fn lemma_edge(p: Program, t: int, c: int)
    requires wf(p), edge(p, t, c),
    ensures 0 <= t < p.subs@.len(), 0 <= c < p.subs@.len(),
{
}

fn has(v: &Vec<usize>, x: usize) -> (r: bool)
    ensures r == exists|j: int| 0 <= j < v@.len() && #[trigger] v@[j] == x,
{
    let mut i = 0;
    while i < v.len()
        invariant i <= v@.len(), forall|j: int| 0 <= j < i ==> #[trigger] v@[j] != x,
        decreases v@.len() - i,
    {
        if v[i] == x {
            return true;
        }
        i += 1;
    }
    false
}

/// Distinct ids below `n` are at most `n`.
proof fn lemma_pigeon(s: Seq<usize>, n: nat)
    requires
        forall|i: int| 0 <= i < s.len() ==> (#[trigger] s[i]) < n,
        forall|i: int, j: int| 0 <= i < j < s.len() ==> #[trigger] s[i] != #[trigger] s[j],
    ensures
        s.len() <= n,
{
    let ints = s.map_values(|x: usize| x as int);
    assert(ints.no_duplicates());
    ints.unique_seq_to_set();
    let all = vstd::set_lib::set_int_range(0, n as int);
    vstd::set_lib::lemma_int_range(0, n as int);
    assert(ints.to_set().subset_of(all));
    vstd::set_lib::lemma_len_subset(ints.to_set(), all);
}

fn follow(p: &Program, t0: usize) -> (r: Option<(usize, usize)>)
    requires
        wf(*p),
        t0 < p.subs@.len(),
    ensures
        match r {
            Some((u, k)) => k <= p.subs@.len() && chain(*p, t0 as int, k as int) && u == hop(*p, t0 as int, k as int)
                && u < p.subs@.len() && ref_of(*p, u as int) is None,
            None => forall|v: J, e: int| 0 <= e ==> !#[trigger] sem(*p, t0 as int, v, e),
        },
{
    let mut t = t0;
    let mut seen: Vec<usize> = Vec::new();
    loop
        invariant
            wf(*p),
            t0 < p.subs@.len(),
            t < p.subs@.len(),
            t == hop(*p, t0 as int, seen@.len() as int),
            chain(*p, t0 as int, seen@.len() as int),
            forall|i: int| 0 <= i < seen@.len() ==> (#[trigger] seen@[i]) < p.subs@.len() && seen@[i] == hop(*p, t0 as int, i),
            forall|i: int, j: int| 0 <= i < j < seen@.len() ==> #[trigger] seen@[i] != #[trigger] seen@[j],
        decreases p.subs@.len() - seen@.len(),
    {
        proof { lemma_pigeon(seen@, p.subs@.len()); }
        let ops = &p.subs[t].ops;
        if ops.len() != 1 {
            return Some((t, seen.len()));
        }
        let u = match ops[0] {
            Op::Ref(u) => u,
            _ => return Some((t, seen.len())),
        };
        if has(&seen, t) {
            proof {
                let k = seen@.len() as int;
                let j = choose|j: int| 0 <= j < seen@.len() && #[trigger] seen@[j] == t;
                assert forall|v: J, e: int| 0 <= e implies !#[trigger] sem(*p, t0 as int, v, e) by {
                    lemma_loop(*p, t0 as int, 0, j, k, v, e);
                }
            }
            return None;
        }
        seen.push(t);
        proof {
            lemma_pigeon(seen@, p.subs@.len());
            assert(chain(*p, t0 as int, seen@.len() as int));
            lemma_hop(*p, t0 as int, seen@.len() as int);
        }
        t = u;
    }
}

/// `n` is how subschema `t` is called.
pub open spec fn called(p: Program, g: Graph, t: int, n: Node) -> bool {
    ||| n == Node::False && forall|v: J, e: int| 0 <= e ==> !#[trigger] sem(p, t, v, e)
    ||| exists|hops: int| 0 <= hops <= p.subs@.len() && chain(p, t, hops) && ref_of(p, hop(p, t, hops)) is None
            && #[trigger] node_for(p, g, hop(p, t, hops), hops, n)
}

pub open spec fn node_for(p: Program, g: Graph, u: int, hops: int, n: Node) -> bool {
    let ops = p.subs@[u].ops@;
    0 <= u < p.subs@.len() && match n {
        Node::True => ops.len() == 0,
        Node::False => ops.len() == 1 && ops[0] == Op::False,
        Node::Type(b) => ops.len() == 1 && ops[0] == Op::Type(b),
        Node::Call { f, hops: h, carry } => f == u && h == hops && carry == g.carries@[u],
        _ => false,
    }
}

/// A call gives its subschema's verdict, wherever it may be entered.
proof fn lemma_called(p: Program, g: Graph, t: int, n: Node, ir: Seq<Func>, v: J, e: int, d: int, fuel: nat)
    requires
        wf(p), cert(p, g), 0 <= t < p.subs@.len(), called(p, g, t, n), calls_ok(p, g, ir, fuel),
        start(g, t, e), g.carries@[t] ==> d == e, fuel >= 1, fuel >= MAX - e + 1,
    ensures
        ok(eval(ir, n, v, d, fuel), sem(p, t, v, e)),
{
    if !(n == Node::False && forall|v: J, e: int| 0 <= e ==> !#[trigger] sem(p, t, v, e)) {
        let hops = choose|hops: int| 0 <= hops <= p.subs@.len() && chain(p, t, hops) && ref_of(p, hop(p, t, hops)) is None
            && #[trigger] node_for(p, g, hop(p, t, hops), hops, n);
        let x = hop(p, t, hops);
        lemma_chain_sem(p, t, hops, v, e);
        lemma_chain_room(p, g, t, hops, e);
        if n is Call {
            assert(room(p, g, x, e + hops));
            assert(sem(p, x, v, e + hops) == sem(p, t, v, e));
            assert(Node::Call { f: x as usize, hops: hops as usize, carry: g.carries@[x] } == n);
        } else {
            assert(!g.on_cycle@[x]) by {
                if g.on_cycle@[x] {
                    let c = choose|c: int| edge(p, x, c);
                    assert(edge(p, x, c));
                }
            }
            if p.subs@[x].ops@.len() == 1 {
                assert(sem(p, x, v, e + hops) == op_sem(p, p.subs@[x].ops@[0], v, e + hops));
            }
        }
    }
}

/// `Em::call` (and `Em::code`): subschema `t` evaluated on a value.
fn call_of(p: &Program, g: &Graph, t: usize) -> (n: Node)
    requires
        wf(*p),
        cert(*p, *g),
        t < p.subs@.len(),
    ensures
        called(*p, *g, t as int, n),
        flat(n),
{
    let (u, hops) = match follow(p, t) {
        None => return Node::False,
        Some(x) => x,
    };
    let ops = &p.subs[u].ops;
    let n = if ops.len() == 0 {
        Node::True
    } else if ops.len() == 1 && matches!(ops[0], Op::False) {
        Node::False
    } else if ops.len() == 1 && matches!(ops[0], Op::Type(_)) {
        match ops[0] {
            Op::Type(b) => Node::Type(b),
            _ => Node::False,
        }
    } else {
        Node::Call { f: u, hops, carry: g.carries[u] }
    };
    assert(node_for(*p, *g, hop(*p, t as int, hops as int), hops as int, n));
    n
}

/// A call from subschema `top`'s function.
fn call(p: &Program, g: &Graph, Ghost(top): Ghost<int>, t: usize) -> (n: Node)
    requires
        wf(*p),
        cert(*p, *g),
        edge(*p, top, t as int),
    ensures
        computes(*p, *g, top, n, Src::Child(t as int)),
        flat(n),
{
    proof { lemma_edge(*p, top, t as int); }
    let n = call_of(p, g, t);
    proof {
        reveal(computes);
        assert(cert_edge(*g, top, t as int));
        assert forall|ir: Seq<Func>, v: J, e: int, d: int, fuel: nat|
            calls_ok(*p, *g, ir, fuel) && frame(*g, top, e, d, fuel) implies
            ok(#[trigger] eval(ir, n, v, d, fuel), #[trigger] truth(*p, Src::Child(t as int), v, e)) by {
            lemma_called(*p, *g, t as int, n, ir, v, e, d, fuel);
        }
    }
    n
}

// The object's pass.

/// A member's code by its slot: its own subschema's, else any other's.
fn member(p: &Program, g: &Graph, Ghost(top): Ghost<int>, o: &ObjSpec, slot: Option<usize>) -> (n: Node)
    requires
        wf(*p),
        cert(*p, *g),
        forall|c: int| #[trigger] op_child(Op::Object(*o), c) ==> edge(*p, top, c),
        slot matches Some(k) ==> k < o.props@.len(),
    ensures
        computes(*p, *g, top, n, Src::Member(*o, match slot { Some(k) => Some(k as int), None => None })),
        flat(n),
{
    let ghost gs = match slot { Some(k) => Some(k as int), None => None };
    let sub = match slot {
        Some(k) => match o.props[k] {
            Some(t) => Some(t),
            None => o.additional,
        },
        None => o.additional,
    };
    assert(sub == member_sub(*o, gs));
    match sub {
        Some(t) => {
            assert(op_child(Op::Object(*o), t as int));
            let n = call(p, g, Ghost(top), t);
            proof {
                reveal(computes);
                assert forall|ir: Seq<Func>, v: J, e: int, d: int, fuel: nat|
                    calls_ok(*p, *g, ir, fuel) && frame(*g, top, e, d, fuel) implies
                    ok(#[trigger] eval(ir, n, v, d, fuel), #[trigger] truth(*p, Src::Member(*o, gs), v, e)) by {
                    assert(truth(*p, Src::Child(t as int), v, e) == truth(*p, Src::Member(*o, gs), v, e));
                }
            }
            n
        }
        None => {
            proof { reveal(computes); }
            Node::True
        }
    }
}

/// What the three forms share: a pass whose slots are the names' and whose
/// outcomes are the members' gives the object's verdict.
proof fn lemma_object(p: Program, o: ObjSpec, m: Seq<(Seq<char>, J)>, e: int, outs: Seq<Out>, early: Seq<bool>, slots: Seq<Option<int>>, required: Seq<usize>)
    requires
        obj_wf(o),
        1 <= e <= MAX,
        required == o.required@,
        outs.len() == m.len(), early.len() == m.len(), slots.len() == m.len(),
        forall|i: int| 0 <= i < m.len() ==> #[trigger] slots[i] == slot_of(o.names@, m[i].0),
        forall|i: int| 0 <= i < m.len() ==> ok(#[trigger] outs[i], truth(p, Src::Member(o, slots[i]), m[i].1, e)),
    ensures
        ok(pass(outs, early, slots, required), op_sem(p, Op::Object(o), J::Obj(m), e - 1)),
{
    let t = Seq::new(m.len(), |i: int| truth(p, Src::Member(o, slots[i]), m[i].1, e));
    lemma_pass(outs, early, slots, required, t);
    assert(held(slots, required) == required_held(o, m)) by {
        if held(slots, required) {
            assert forall|r: int| 0 <= r < o.required@.len() implies
                exists|i: int| 0 <= i < m.len() && (#[trigger] m[i]).0 == o.names@[#[trigger] o.required@[r] as int]@ by {
                assert(slots.contains(Some(required[r] as int)));
                let i = choose|i: int| 0 <= i < slots.len() && slots[i] == Some(required[r] as int);
                assert(m[i].0 == o.names@[o.required@[r] as int]@);
            }
        }
        if required_held(o, m) {
            assert forall|r: int| 0 <= r < required.len() implies slots.contains(Some(#[trigger] required[r] as int)) by {
                let i = choose|i: int| 0 <= i < m.len() && (#[trigger] m[i]).0 == o.names@[o.required@[r] as int]@;
                lemma_slot(o.names@, m[i].0, required[r] as int);
                assert(slots[i] == Some(required[r] as int));
            }
        }
    }
    let all = forall|j: int| 0 <= j < outs.len() ==> #[trigger] t[j];
    let want = forall|i: int| 0 <= i < m.len() ==>
                        match member_sub(o, slot_of(o.names@, (#[trigger] m[i]).0)) {
                            Some(t) => sem(p, t as int, m[i].1, e),
                            None => true,
                        };
    assert(all == want) by {
        if all {
            assert forall|i: int| 0 <= i < m.len() implies
                        match member_sub(o, slot_of(o.names@, (#[trigger] m[i]).0)) {
                            Some(t) => sem(p, t as int, m[i].1, e),
                            None => true,
                        } by { assert(t[i]); assert(slots[i] == slot_of(o.names@, m[i].0)); }
        }
        if want {
            assert forall|j: int| 0 <= j < outs.len() implies #[trigger] t[j] by {
                let x = m[j];
                assert(slots[j] == slot_of(o.names@, m[j].0));
            }
        }
    }
}

proof fn lemma_slot(names: Seq<String>, key: Seq<char>, k: int)
    requires distinct(names), is_slot(names, key, k),
    ensures slot_of(names, key) == Some(k),
{
}

proof fn lemma_first_name(names: Seq<String>, key: Seq<char>, k: int)
    requires distinct(names), 0 <= k <= names.len(), forall|j: int| 0 <= j < k ==> !#[trigger] is_slot(names, key, j),
    ensures first_name(names, key, k) == slot_of(names, key),
    decreases names.len() - k,
{
    if k < names.len() {
        if names[k]@ == key {
            lemma_slot(names, key, k);
        } else {
            assert(!is_slot(names, key, k));
            lemma_first_name(names, key, k + 1);
        }
    }
}

} // verus!

// ---- the forms, one lemma and one emitter each ----
verus! {

fn copy_names(names: &Vec<String>) -> (r: Vec<String>)
    ensures r@.len() == names@.len(), forall|i: int| 0 <= i < names@.len() ==> (#[trigger] r@[i])@ == names@[i]@,
{
    let mut r: Vec<String> = Vec::new();
    let mut i = 0;
    while i < names.len()
        invariant i <= names@.len(), r@.len() == i, forall|j: int| 0 <= j < i ==> (#[trigger] r@[j])@ == names@[j]@,
        decreases names@.len() - i,
    {
        r.push(names[i].clone());
        i += 1;
    }
    r
}

fn copy_ids(ids: &Vec<usize>) -> (r: Vec<usize>)
    ensures r@ == ids@,
{
    let mut r: Vec<usize> = Vec::new();
    let mut i = 0;
    while i < ids.len()
        invariant i <= ids@.len(), r@ == ids@.take(i as int),
        decreases ids@.len() - i,
    {
        r.push(ids[i]);
        i += 1;
        assert(r@ =~= ids@.take(i as int));
    }
    assert(r@ =~= ids@);
    r
}

proof fn lemma_names_alike(a: Seq<String>, b: Seq<String>, key: Seq<char>, k: int)
    requires a.len() == b.len(), 0 <= k, forall|i: int| 0 <= i < a.len() ==> (#[trigger] a[i])@ == b[i]@,
    ensures first_name(a, key, k) == first_name(b, key, k),
    decreases a.len() - k,
{
    if k < a.len() {
        lemma_names_alike(a, b, key, k + 1);
    }
}

/// Two flat nodes that are the same text.
fn same(a: &Node, b: &Node) -> (r: bool)
    ensures r ==> *a == *b && flat(*a),
{
    match (a, b) {
        (Node::True, Node::True) => true,
        (Node::False, Node::False) => true,
        (Node::Type(x), Node::Type(y)) => *x == *y,
        (Node::Call { f, hops, carry }, Node::Call { f: f2, hops: h2, carry: c2 }) => *f == *f2 && *hops == *h2 && *carry == *c2,
        _ => false,
    }
}

// Two stages.

/// An arm's code is each of its slots' own.
pub open spec fn arm_ok(p: Program, g: Graph, top: int, o: ObjSpec, arm: (Vec<usize>, Node)) -> bool {
    forall|j: int| 0 <= j < arm.0@.len() ==> computes(p, g, top, arm.1, Src::Member(o, Some(#[trigger] arm.0@[j] as int)))
}

pub open spec fn in_arms(arms: Seq<(Vec<usize>, Node)>, s: int) -> bool {
    exists|a: int, j: int| 0 <= a < arms.len() && 0 <= j < arms[a].0@.len() && #[trigger] arms[a].0@[j] == s
}

proof fn lemma_first_arm(arms: Seq<(Vec<usize>, Node)>, s: int, k: int)
    requires 0 <= k <= arms.len(),
    ensures
        first_arm(arms, Some(s), k) matches Some(a) ==> k <= a < arms.len() && exists|j: int| 0 <= j < arms[a].0@.len() && #[trigger] arms[a].0@[j] == s,
        first_arm(arms, Some(s), k) is None ==> forall|a: int, j: int| k <= a < arms.len() && 0 <= j < arms[a].0@.len() ==> #[trigger] arms[a].0@[j] != s,
    decreases arms.len() - k,
{
    if k < arms.len() {
        lemma_first_arm(arms, s, k + 1);
    }
}

proof fn lemma_two(p: Program, g: Graph, top: int, o: ObjSpec, t: Two)
    requires
        obj_wf(o),
        t.required@ == o.required@,
        forall|key: Seq<char>| #[trigger] look(t.look, key) == slot_of(o.names@, key),
        forall|a: int| 0 <= a < t.arms@.len() ==> arm_ok(p, g, top, o, #[trigger] t.arms@[a]),
        forall|s: int| 0 <= s < o.names@.len() && o.props@[s] is Some ==> #[trigger] in_arms(t.arms@, s),
        computes(p, g, top, *t.other, Src::Member(o, None)),
    ensures
        computes(p, g, top, Node::Two(t), Src::OpOf(Op::Object(o))),
{
    assert forall|ir: Seq<Func>, v: J, e: int, d: int, fuel: nat|
        calls_ok(p, g, ir, fuel) && frame(g, top, e, d, fuel) implies
        ok(#[trigger] eval(ir, Node::Two(t), v, d, fuel), #[trigger] truth(p, Src::OpOf(Op::Object(o)), v, e)) by {
        if let J::Obj(m) = v {
            let (slots, early, outs) = (two_slots(t, m), two_early(t, m), two_outs(ir, t, m, d, fuel));
            assert forall|i: int| 0 <= i < m.len() implies ok(#[trigger] outs[i], truth(p, Src::Member(o, slots[i]), m[i].1, e)) by {
                match slots[i] {
                    Some(s) => {
                        lemma_first_arm(t.arms@, s, 0);
                        match first_arm(t.arms@, Some(s), 0) {
                            Some(a) => {
                                assert(arm_ok(p, g, top, o, t.arms@[a]));
                                use_it(p, g, top, t.arms@[a].1, Src::Member(o, Some(s)), ir, m[i].1, e, d, fuel);
                            }
                            None => {
                                assert(!in_arms(t.arms@, s));
                                use_it(p, g, top, *t.other, Src::Member(o, None), ir, m[i].1, e, d, fuel);
                            }
                        }
                    }
                    None => use_it(p, g, top, *t.other, Src::Member(o, None), ir, m[i].1, e, d, fuel),
                }
            }
            lemma_object(p, o, m, e, outs, early, slots, t.required@);
        }
    }
    reveal(computes);
}

fn two_stage(p: &Program, g: &Graph, Ghost(top): Ghost<int>, o: &ObjSpec) -> (n: Node)
    requires
        wf(*p), cert(*p, *g), obj_wf(*o),
        forall|c: int| #[trigger] op_child(Op::Object(*o), c) ==> edge(*p, top, c),
    ensures
        computes(*p, *g, top, n, Src::OpOf(Op::Object(*o))),
{
    let l = if o.names.len() <= 8 { Look::Match(copy_names(&o.names)) } else { Look::Hash(build(&o.names)) };
    assert forall|key: Seq<char>| #[trigger] look(l, key) == slot_of(o.names@, key) by {
        if let Look::Match(names) = l {
            lemma_names_alike(names@, o.names@, key, 0);
            lemma_first_name(o.names@, key, 0);
        }
    }
    let mut arms: Vec<(Vec<usize>, Node)> = Vec::new();
    let mut k = 0;
    while k < o.names.len()
        invariant
            k <= o.names@.len(),
            wf(*p), cert(*p, *g), obj_wf(*o),
            forall|c: int| #[trigger] op_child(Op::Object(*o), c) ==> edge(*p, top, c),
            forall|a: int| 0 <= a < arms@.len() ==> arm_ok(*p, *g, top, *o, #[trigger] arms@[a]),
            forall|s: int| 0 <= s < k && o.props@[s] is Some ==> #[trigger] in_arms(arms@, s),
        decreases o.names@.len() - k,
    {
        if o.props[k].is_some() {
            let c = member(p, g, Ghost(top), o, Some(k));
            let mut a = 0;
            while a < arms.len() && !same(&arms[a].1, &c)
                invariant a <= arms@.len(),
                decreases arms@.len() - a,
            {
                a += 1;
            }
            let ghost old = arms@;
            if a < arms.len() {
                // An equal arm: one more slot (`Em::object`'s `arms_of`).
                let (mut ks, body) = arms.swap_remove(a);
                let ghost ks0 = ks@;
                ks.push(k);
                arms.push((ks, body));
                proof {
                    let last = arms@.len() - 1;
                    assert(body == c);
                    assert(arm_ok(*p, *g, top, *o, old[a as int]));
                    assert(arm_ok(*p, *g, top, *o, arms@[last]));
                    assert forall|s: int| 0 <= s < k + 1 && o.props@[s] is Some implies #[trigger] in_arms(arms@, s) by {
                        if s == k {
                            assert(arms@[last].0@[ks0.len() as int] == s);
                        } else {
                            assert(in_arms(old, s));
                            let (b, j) = choose|b: int, j: int| 0 <= b < old.len() && 0 <= j < old[b].0@.len() && #[trigger] old[b].0@[j] == s;
                            if b == a {
                                assert(arms@[last].0@[j] == s);
                            } else if b == old.len() - 1 {
                                assert(arms@[a as int].0@[j] == s);
                            } else {
                                assert(arms@[b].0@[j] == s);
                            }
                        }
                    }
                }
            } else {
                let mut ks = Vec::new();
                ks.push(k);
                arms.push((ks, c));
                proof {
                    let last = arms@.len() - 1;
                    assert(arm_ok(*p, *g, top, *o, arms@[last]));
                    assert forall|s: int| 0 <= s < k + 1 && o.props@[s] is Some implies #[trigger] in_arms(arms@, s) by {
                        if s == k {
                            assert(arms@[last].0@[0] == s);
                        } else {
                            assert(in_arms(old, s));
                            let (b, j) = choose|b: int, j: int| 0 <= b < old.len() && 0 <= j < old[b].0@.len() && #[trigger] old[b].0@[j] == s;
                            assert(arms@[b].0@[j] == s);
                        }
                    }
                }
            }
        }
        k += 1;
    }
    let other = member(p, g, Ghost(top), o, None);
    let t = Two { look: l, arms, other: Box::new(other), required: copy_ids(&o.required), defer: o.required.len() > 0 };
    proof { lemma_two(*p, *g, top, *o, t); }
    Node::Two(t)
}

// Arms.

proof fn lemma_arms(p: Program, g: Graph, top: int, o: ObjSpec, t: Arms)
    requires
        obj_wf(o),
        t.required@ == o.required@,
        t.arms@.len() == o.names@.len(),
        forall|k: int| 0 <= k < t.arms@.len() ==> (#[trigger] t.arms@[k]).0@ == o.names@[k]@ && computes(p, g, top, t.arms@[k].1, Src::Member(o, Some(k))),
        computes(p, g, top, *t.other, Src::Member(o, None)),
    ensures
        computes(p, g, top, Node::Arms(t), Src::OpOf(Op::Object(o))),
{
    assert forall|ir: Seq<Func>, v: J, e: int, d: int, fuel: nat|
        calls_ok(p, g, ir, fuel) && frame(g, top, e, d, fuel) implies
        ok(#[trigger] eval(ir, Node::Arms(t), v, d, fuel), #[trigger] truth(p, Src::OpOf(Op::Object(o)), v, e)) by {
        if let J::Obj(m) = v {
            let names = arm_names(t.arms@);
            let (slots, early, outs) = (arms_slots(t, m), arms_early(t, m), arms_outs(ir, t, m, d, fuel));
            assert forall|i: int| 0 <= i < m.len() implies #[trigger] slots[i] == slot_of(o.names@, m[i].0)
                && ok(outs[i], truth(p, Src::Member(o, slots[i]), m[i].1, e)) by {
                lemma_names_alike(names, o.names@, m[i].0, 0);
                lemma_first_name(o.names@, m[i].0, 0);
                match slots[i] {
                    Some(k) => {
                        let _ = t.arms@[k];
                        use_it(p, g, top, t.arms@[k].1, Src::Member(o, Some(k)), ir, m[i].1, e, d, fuel);
                    }
                    None => use_it(p, g, top, *t.other, Src::Member(o, None), ir, m[i].1, e, d, fuel),
                }
            }
            lemma_object(p, o, m, e, outs, early, slots, t.required@);
        }
    }
    reveal(computes);
}

fn arms_form(p: &Program, g: &Graph, Ghost(top): Ghost<int>, o: &ObjSpec) -> (n: Node)
    requires
        wf(*p), cert(*p, *g), obj_wf(*o),
        forall|c: int| #[trigger] op_child(Op::Object(*o), c) ==> edge(*p, top, c),
    ensures
        computes(*p, *g, top, n, Src::OpOf(Op::Object(*o))),
{
    let names = copy_names(&o.names);
    let mut arms: Vec<(String, Node)> = Vec::new();
    let mut k = 0;
    while k < o.names.len()
        invariant
            k <= o.names@.len(), arms@.len() == k,
            wf(*p), cert(*p, *g), obj_wf(*o),
            forall|c: int| #[trigger] op_child(Op::Object(*o), c) ==> edge(*p, top, c),
            forall|j: int| 0 <= j < k ==> (#[trigger] arms@[j]).0@ == o.names@[j]@ && computes(*p, *g, top, arms@[j].1, Src::Member(*o, Some(j))),
        decreases o.names@.len() - k,
    {
        let c = member(p, g, Ghost(top), o, Some(k));
        arms.push((o.names[k].clone(), c));
        k += 1;
    }
    let other = member(p, g, Ghost(top), o, None);
    let t = Arms { arms, other: Box::new(other), required: copy_ids(&o.required), defer: o.required.len() > 0 };
    proof { lemma_arms(*p, *g, top, *o, t); }
    Node::Arms(t)
}

// The table.

proof fn lemma_table(p: Program, g: Graph, top: int, o: ObjSpec, t: Walk)
    requires
        obj_wf(o),
        t.required@ == o.required@,
        forall|key: Seq<char>| #[trigger] t.table.spec_find(key) == slot_of(o.names@, key),
        t.codes@.len() == o.names@.len(),
        forall|k: int| 0 <= k < t.codes@.len() ==> computes(p, g, top, #[trigger] t.codes@[k], Src::Member(o, Some(k))),
        computes(p, g, top, *t.rest, Src::Member(o, None)),
    ensures
        computes(p, g, top, Node::Table(t), Src::OpOf(Op::Object(o))),
{
    assert forall|ir: Seq<Func>, v: J, e: int, d: int, fuel: nat|
        calls_ok(p, g, ir, fuel) && frame(g, top, e, d, fuel) implies
        ok(#[trigger] eval(ir, Node::Table(t), v, d, fuel), #[trigger] truth(p, Src::OpOf(Op::Object(o)), v, e)) by {
        if let J::Obj(m) = v {
            let (slots, early, outs) = (table_slots(t, m), table_early(t, m), table_outs(ir, t, m, d, fuel));
            assert forall|i: int| 0 <= i < m.len() implies ok(#[trigger] outs[i], truth(p, Src::Member(o, slots[i]), m[i].1, e)) by {
                match slots[i] {
                    Some(k) => use_it(p, g, top, t.codes@[k], Src::Member(o, Some(k)), ir, m[i].1, e, d, fuel),
                    None => use_it(p, g, top, *t.rest, Src::Member(o, None), ir, m[i].1, e, d, fuel),
                }
            }
            lemma_object(p, o, m, e, outs, early, slots, t.required@);
        }
    }
    reveal(computes);
}

fn table_form(p: &Program, g: &Graph, Ghost(top): Ghost<int>, o: &ObjSpec) -> (n: Node)
    requires
        wf(*p), cert(*p, *g), obj_wf(*o),
        forall|c: int| #[trigger] op_child(Op::Object(*o), c) ==> edge(*p, top, c),
    ensures
        computes(*p, *g, top, n, Src::OpOf(Op::Object(*o))),
{
    let table = build(&o.names);
    let mut codes: Vec<Node> = Vec::new();
    let mut k = 0;
    while k < o.names.len()
        invariant
            k <= o.names@.len(), codes@.len() == k,
            wf(*p), cert(*p, *g), obj_wf(*o),
            forall|c: int| #[trigger] op_child(Op::Object(*o), c) ==> edge(*p, top, c),
            forall|j: int| 0 <= j < k ==> computes(*p, *g, top, #[trigger] codes@[j], Src::Member(*o, Some(j))),
        decreases o.names@.len() - k,
    {
        codes.push(member(p, g, Ghost(top), o, Some(k)));
        k += 1;
    }
    let rest = member(p, g, Ghost(top), o, None);
    let t = Walk { table, codes, rest: Box::new(rest), required: copy_ids(&o.required) };
    proof { lemma_table(*p, *g, top, *o, t); }
    Node::Table(t)
}

/// The form by the design and the object's names (`Design`, T1 = 8).
fn object(p: &Program, g: &Graph, Ghost(top): Ghost<int>, o: &ObjSpec, form: Form) -> (n: Node)
    requires
        wf(*p), cert(*p, *g), obj_wf(*o),
        forall|c: int| #[trigger] op_child(Op::Object(*o), c) ==> edge(*p, top, c),
    ensures
        computes(*p, *g, top, n, Src::OpOf(Op::Object(*o))),
{
    match form {
        Form::TwoStage => two_stage(p, g, Ghost(top), o),
        _ if o.names.len() <= 8 => arms_form(p, g, Ghost(top), o),
        Form::Arms => two_stage(p, g, Ghost(top), o),
        Form::Table => table_form(p, g, Ghost(top), o),
    }
}

} // verus!

// ---- the ops, the functions, the theorem ----
verus! {

proof fn lemma_any_child(l: Vec<usize>, k: int)
    requires 0 <= k < l@.len(),
    ensures op_child(Op::AnyOf(l), l@[k] as int),
{
    assert(has_id(l@, l@[k] as int));
}

/// One op of subschema `t` (`Em::op`).
fn op(p: &Program, g: &Graph, t: usize, k: usize, form: Form) -> (n: Node)
    requires
        wf(*p), cert(*p, *g), t < p.subs@.len(), k < p.subs@[t as int].ops@.len(),
    ensures
        computes(*p, *g, t as int, n, Src::OpOf(p.subs@[t as int].ops@[k as int])),
{
    let ghost top = t as int;
    let ghost o = p.subs@[top].ops@[k as int];
    assert forall|c: int| #[trigger] op_child(o, c) implies edge(*p, top, c) by {}
    match &p.subs[t].ops[k] {
        Op::False => {
            proof { reveal(computes); }
            Node::False
        }
        Op::Type(b) => {
            proof { reveal(computes); }
            Node::Type(*b)
        }
        Op::Ref(u) => {
            assert(op_child(o, *u as int));
            let n = call(p, g, Ghost(top), *u);
            proof {
                reveal(computes);
                assert forall|ir: Seq<Func>, v: J, e: int, d: int, fuel: nat|
                    calls_ok(*p, *g, ir, fuel) && frame(*g, top, e, d, fuel) implies
                    ok(#[trigger] eval(ir, n, v, d, fuel), #[trigger] truth(*p, Src::OpOf(o), v, e)) by {
                    assert(truth(*p, Src::Child(*u as int), v, e) == truth(*p, Src::OpOf(o), v, e));
                }
            }
            n
        }
        Op::Not(u) => {
            assert(op_child(o, *u as int));
            let c = call(p, g, Ghost(top), *u);
            let n = Node::Not(Box::new(c));
            proof {
                assert forall|ir: Seq<Func>, v: J, e: int, d: int, fuel: nat|
                    calls_ok(*p, *g, ir, fuel) && frame(*g, top, e, d, fuel) implies
                    ok(#[trigger] eval(ir, n, v, d, fuel), #[trigger] truth(*p, Src::OpOf(o), v, e)) by {
                    use_it(*p, *g, top, c, Src::Child(*u as int), ir, v, e, d, fuel);
                }
                reveal(computes);
            }
            n
        }
        Op::AnyOf(l) => {
            let mut cs: Vec<Node> = Vec::new();
            let mut i = 0;
            while i < l.len()
                invariant
                    i <= l@.len(), cs@.len() == i, wf(*p), cert(*p, *g), o == Op::AnyOf(*l),
                    forall|c: int| #[trigger] op_child(o, c) ==> edge(*p, top, c),
                    forall|j: int| 0 <= j < i ==> computes(*p, *g, top, #[trigger] cs@[j], Src::Child(l@[j] as int)),
                decreases l@.len() - i,
            {
                proof {
                    lemma_any_child(*l, i as int);
                }
                cs.push(call(p, g, Ghost(top), l[i]));
                i += 1;
            }
            let n = Node::Any(cs);
            proof {
                assert forall|ir: Seq<Func>, v: J, e: int, d: int, fuel: nat|
                    calls_ok(*p, *g, ir, fuel) && frame(*g, top, e, d, fuel) implies
                    ok(#[trigger] eval(ir, n, v, d, fuel), #[trigger] truth(*p, Src::OpOf(o), v, e)) by {
                    let outs = list_outs(ir, cs, v, d, fuel);
                    let t = Seq::new(cs@.len(), |i: int| sem(*p, l@[i] as int, v, e));
                    assert forall|i: int| 0 <= i < outs.len() implies ok(#[trigger] outs[i], t[i]) by {
                        use_it(*p, *g, top, cs@[i], Src::Child(l@[i] as int), ir, v, e, d, fuel);
                    }
                    lemma_scan_any(outs, t, 0);
                    assert(eval(ir, n, v, d, fuel) == scan_any(outs, 0));
                    let some = exists|j: int| 0 <= j < outs.len() && #[trigger] t[j];
                    let want = exists|k: int| 0 <= k < l@.len() && sem(*p, #[trigger] l@[k] as int, v, e);
                    if some {
                        let j = choose|j: int| 0 <= j < outs.len() && #[trigger] t[j];
                        assert(sem(*p, l@[j] as int, v, e));
                    }
                    if want {
                        let k = choose|k: int| 0 <= k < l@.len() && sem(*p, #[trigger] l@[k] as int, v, e);
                        assert(t[k]);
                    }
                }
                reveal(computes);
            }
            n
        }
        Op::Items(u) => {
            assert(op_child(o, *u as int));
            let c = call(p, g, Ghost(top), *u);
            let n = Node::Items(Box::new(c));
            proof {
                assert forall|ir: Seq<Func>, v: J, e: int, d: int, fuel: nat|
                    calls_ok(*p, *g, ir, fuel) && frame(*g, top, e, d, fuel) implies
                    ok(#[trigger] eval(ir, n, v, d, fuel), #[trigger] truth(*p, Src::OpOf(o), v, e)) by {
                    if let J::Arr(xs) = v {
                        let outs = item_outs(ir, c, xs, d, fuel);
                        let t = Seq::new(xs.len(), |i: int| sem(*p, *u as int, xs[i], e));
                        assert forall|i: int| 0 <= i < outs.len() implies ok(#[trigger] outs[i], t[i]) by {
                            use_it(*p, *g, top, c, Src::Child(*u as int), ir, xs[i], e, d, fuel);
                        }
                        lemma_scan(outs, every(xs.len()), t, 0);
                        assert(eval(ir, n, v, d, fuel) == scan(outs, every(xs.len()), 0));
                        let all = forall|j: int| 0 <= j < outs.len() && every(xs.len())[j] ==> #[trigger] t[j];
                        let want = forall|i: int| 0 <= i < xs.len() ==> sem(*p, *u as int, #[trigger] xs[i], e);
                        if all {
                            assert forall|i: int| 0 <= i < xs.len() implies sem(*p, *u as int, #[trigger] xs[i], e) by {
                                assert(t[i]);
                            }
                        }
                        if want {
                            assert forall|j: int| 0 <= j < outs.len() && every(xs.len())[j] implies #[trigger] t[j] by {
                                let x = xs[j];
                            }
                        }
                    }
                }
                reveal(computes);
            }
            n
        }
        Op::Object(ob) => object(p, g, Ghost(top), ob, form),
    }
}

/// A subschema's function (`Em::function`, `Em::body`).
pub open spec fn func_ok(p: Program, g: Graph, t: int, f: Func) -> bool {
    &&& f.carry == g.carries@[t]
    &&& f.check == if g.on_cycle@[t] { Some(g.h@[t]) } else { None }
    &&& computes(p, g, t, f.body, Src::Body(t))
}

fn function(p: &Program, g: &Graph, t: usize, form: Form) -> (f: Func)
    requires
        wf(*p), cert(*p, *g), t < p.subs@.len(),
    ensures
        func_ok(*p, *g, t as int, f),
{
    let ghost top = t as int;
    let mut cs: Vec<Node> = Vec::new();
    let mut k = 0;
    while k < p.subs[t].ops.len()
        invariant
            k <= p.subs@[top].ops@.len(), cs@.len() == k, wf(*p), cert(*p, *g), t < p.subs@.len(), top == t,
            forall|j: int| 0 <= j < k ==> computes(*p, *g, top, #[trigger] cs@[j], Src::OpOf(p.subs@[top].ops@[j])),
        decreases p.subs@[top].ops@.len() - k,
    {
        cs.push(op(p, g, t, k, form));
        k += 1;
    }
    let body = Node::All(cs);
    proof {
        assert forall|ir: Seq<Func>, v: J, e: int, d: int, fuel: nat|
            calls_ok(*p, *g, ir, fuel) && frame(*g, top, e, d, fuel) implies
            ok(#[trigger] eval(ir, body, v, d, fuel), #[trigger] truth(*p, Src::Body(top), v, e)) by {
            let outs = list_outs(ir, cs, v, d, fuel);
            let t = Seq::new(cs@.len(), |i: int| op_sem(*p, p.subs@[top].ops@[i], v, e - 1));
            assert forall|i: int| 0 <= i < outs.len() implies ok(#[trigger] outs[i], t[i]) by {
                use_it(*p, *g, top, cs@[i], Src::OpOf(p.subs@[top].ops@[i]), ir, v, e, d, fuel);
            }
            lemma_scan(outs, every(cs@.len()), t, 0);
            assert(eval(ir, body, v, d, fuel) == scan(outs, every(cs@.len()), 0));
            let all = forall|j: int| 0 <= j < outs.len() && every(cs@.len())[j] ==> #[trigger] t[j];
            if all {
                assert forall|k: int| 0 <= k < p.subs@[top].ops@.len() implies op_sem(*p, #[trigger] p.subs@[top].ops@[k], v, e - 1) by {
                    assert(t[k]);
                }
            }
            if sem(*p, top, v, e - 1) {
                assert forall|j: int| 0 <= j < outs.len() && every(cs@.len())[j] implies #[trigger] t[j] by {
                    let x = p.subs@[top].ops@[j];
                }
            }
        }
        reveal(computes);
    }
    Func { carry: g.carries[t], check: if g.on_cycle[t] { Some(g.h[t]) } else { None }, body }
}

pub open spec fn module_ok(p: Program, g: Graph, ir: Seq<Func>) -> bool {
    ir.len() == p.subs@.len() && forall|t: int| 0 <= t < ir.len() ==> func_ok(p, g, t, #[trigger] ir[t])
}

/// Every call gives its subschema's verdict, by induction on the calls
/// left: the depth grows at each, and a cycle's functions check it.
proof fn lemma_calls(p: Program, g: Graph, ir: Seq<Func>, fuel: nat)
    requires wf(p), cert(p, g), module_ok(p, g, ir),
    ensures calls_ok(p, g, ir, fuel),
    decreases fuel,
{
    assert forall|t: int, hops: usize, carry: bool, v: J, d: int, e: int, f: nat|
        0 <= t < p.subs@.len() && f <= fuel && f >= 1 && f >= MAX - e + 1 && room(p, g, t, e)
            && carry == g.carries@[t] && (carry ==> e == d + hops) implies
        ok(#[trigger] eval(ir, Node::Call { f: t as usize, hops, carry }, v, d, f), #[trigger] sem(p, t, v, e)) by {
        let fun = ir[t];
        assert(func_ok(p, g, t, fun));
        let a = d + hops;
        let m = (f - 1) as nat;
        lemma_calls(p, g, ir, m);
        if e + g.h@[t] < LIMIT {
            let d2 = if carry { a + 1 } else { 0 };
            assert(frame(g, t, e + 1, d2, m));
            use_it(p, g, t, fun.body, Src::Body(t), ir, v, e + 1, d2, m);
            assert(truth(p, Src::Body(t), v, e + 1) == sem(p, t, v, e));
        } else {
            assert(g.on_cycle@[t]);
        }
    }
}

/// A generated module: its functions and what `verdict` calls.
pub struct Module {
    pub ir: Vec<Func>,
    pub entry: Node,
}

/// `is_valid`: the call's own outcome, or the runtime's verdict where
/// `near()` ran.
pub open spec fn is_valid(p: Program, m: Module, v: J, fuel: nat) -> bool {
    let o = eval(m.ir@, m.entry, v, 0, fuel);
    if o.near { sem(p, p.root as int, v, 0) } else { o.r }
}

/// **The theorem.** For every program of the subset and every form, the
/// module's `is_valid` is the program's verdict on every value, and it
/// ends (within `MAX + 1` nested calls). `None`: left to the runtime.
pub fn compile(p: &Program, g: &Graph, form: Form) -> (r: Option<Module>)
    requires
        wf(*p),
    ensures
        r matches Some(m) ==> forall|v: J, fuel: nat| fuel >= MAX + 1 ==> #[trigger] is_valid(*p, m, v, fuel) == sem(*p, p.root as int, v, 0),
{
    if !check_graph(p, g) || g.h[p.root] >= LIMIT {
        return None;
    }
    let mut ir: Vec<Func> = Vec::new();
    let mut t = 0;
    while t < p.subs.len()
        invariant
            t <= p.subs@.len(), ir@.len() == t, wf(*p), cert(*p, *g),
            forall|j: int| 0 <= j < t ==> func_ok(*p, *g, j, #[trigger] ir@[j]),
        decreases p.subs@.len() - t,
    {
        ir.push(function(p, g, t, form));
        t += 1;
    }
    let entry = call_of(p, g, p.root);
    let m = Module { ir, entry };
    proof {
        assert forall|v: J, fuel: nat| fuel >= MAX + 1 implies #[trigger] is_valid(*p, m, v, fuel) == sem(*p, p.root as int, v, 0) by {
            lemma_calls(*p, *g, m.ir@, fuel);
            lemma_called(*p, *g, p.root as int, entry, m.ir@, v, 0, 0, fuel);
        }
    }
    Some(m)
}

// The certificate's check.

/// An op's subschemas (`graph::children`).
fn children(op: &Op) -> (r: Vec<usize>)
    ensures forall|c: int| #[trigger] op_child(*op, c) <==> exists|j: int| 0 <= j < r@.len() && #[trigger] r@[j] == c,
{
    let mut r: Vec<usize> = Vec::new();
    match op {
        Op::False | Op::Type(_) => {}
        Op::Ref(u) | Op::Not(u) | Op::Items(u) => {
            r.push(*u);
            assert(r@[0] == *u);
        }
        Op::AnyOf(l) => {
            return copy_ids(l);
        }
        Op::Object(o) => {
            let mut k = 0;
            while k < o.props.len()
                invariant
                    k <= o.props@.len(),
                    forall|j: int| 0 <= j < r@.len() ==> exists|i: int| 0 <= i < k && #[trigger] o.props@[i] == Some(#[trigger] r@[j]),
                    forall|i: int| 0 <= i < k && o.props@[i] is Some ==> exists|j: int| 0 <= j < r@.len() && #[trigger] r@[j] == (#[trigger] o.props@[i])->0,
                decreases o.props@.len() - k,
            {
                let ghost old = r@;
                if let Some(t) = o.props[k] {
                    r.push(t);
                    assert(r@[old.len() as int] == t);
                }
                proof {
                    assert forall|i: int| 0 <= i < k + 1 && o.props@[i] is Some implies exists|j: int| 0 <= j < r@.len() && #[trigger] r@[j] == (#[trigger] o.props@[i])->0 by {
                        if i < k {
                            let j = choose|j: int| 0 <= j < old.len() && #[trigger] old[j] == o.props@[i]->0;
                            assert(r@[j] == o.props@[i]->0);
                        } else {
                            assert(r@[old.len() as int] == o.props@[i]->0);
                        }
                    }
                }
                k += 1;
            }
            let ghost old = r@;
            if let Some(t) = o.additional {
                r.push(t);
                assert(r@[old.len() as int] == t);
            }
            proof {
                assert forall|c: int| #[trigger] op_child(*op, c) implies exists|j: int| 0 <= j < r@.len() && #[trigger] r@[j] == c by {
                    if !(o.additional == Some(c as usize) && 0 <= c <= usize::MAX) {
                        let i = choose|k: int| 0 <= k < o.props@.len() && #[trigger] o.props@[k] == Some(c as usize) && 0 <= c <= usize::MAX;
                        let j = choose|j: int| 0 <= j < old.len() && #[trigger] old[j] == o.props@[i]->0;
                        assert(r@[j] == c);
                    }
                }
                assert forall|j: int| 0 <= j < r@.len() implies op_child(*op, #[trigger] r@[j] as int) by {
                    if j < old.len() {
                        assert(old[j] == r@[j]);
                        let i = choose|i: int| 0 <= i < o.props@.len() && #[trigger] o.props@[i] == Some(old[j]);
                        assert(o.props@[i] == Some(r@[j]));
                    }
                }
            }
        }
    }
    r
}

fn check_graph(p: &Program, g: &Graph) -> (r: bool)
    requires wf(*p),
    ensures r ==> cert(*p, *g),
{
    let n = p.subs.len();
    if g.on_cycle.len() != n || g.carries.len() != n || g.h.len() != n {
        return false;
    }
    let mut t = 0;
    while t < n
        invariant
            n == p.subs@.len(), wf(*p), t <= n,
            g.on_cycle@.len() == n, g.carries@.len() == n, g.h@.len() == n,
            forall|s: int, c: int| 0 <= s < t && #[trigger] edge(*p, s, c) ==> cert_edge(*g, s, c),
            forall|s: int| 0 <= s < t && #[trigger] g.on_cycle@[s] ==> g.carries@[s] && g.h@[s] < 0x1000_0000 && exists|c: int| edge(*p, s, c),
            forall|s: int| 0 <= s < t && #[trigger] g.on_cycle@[s] && ref_of(*p, s) is Some ==> g.on_cycle@[ref_of(*p, s)->0],
        decreases n - t,
    {
        let ops = &p.subs[t].ops;
        let mut any = false;
        let mut k = 0;
        while k < ops.len()
            invariant
                n == p.subs@.len(), wf(*p), t < n, *ops == p.subs@[t as int].ops, k <= ops@.len(),
                g.on_cycle@.len() == n, g.carries@.len() == n, g.h@.len() == n,
                any ==> exists|c: int| edge(*p, t as int, c),
                forall|i: int, c: int| 0 <= i < k && #[trigger] op_child(#[trigger] ops@[i], c) ==> cert_edge(*g, t as int, c),
            decreases ops@.len() - k,
        {
            let cs = children(&ops[k]);
            let mut j = 0;
            while j < cs.len()
                invariant
                    n == p.subs@.len(), wf(*p), t < n, *ops == p.subs@[t as int].ops, k < ops@.len(), j <= cs@.len(),
                    g.on_cycle@.len() == n, g.carries@.len() == n, g.h@.len() == n,
                    any ==> exists|c: int| edge(*p, t as int, c),
                    forall|c: int| #[trigger] op_child(ops@[k as int], c) <==> exists|j: int| 0 <= j < cs@.len() && #[trigger] cs@[j] == c,
                    forall|i: int| 0 <= i < j ==> cert_edge(*g, t as int, #[trigger] cs@[i] as int),
                decreases cs@.len() - j,
            {
                let c = cs[j];
                assert(op_child(ops@[k as int], cs@[j as int] as int));
                assert(edge(*p, t as int, c as int));
                let below: u32 = if g.on_cycle[c] { 0 } else { g.h[c] };
                if below >= g.h[t] || (g.carries[c] && !g.carries[t]) {
                    return false;
                }
                any = true;
                j += 1;
            }
            k += 1;
        }
        if g.on_cycle[t] {
            if !any || !g.carries[t] || g.h[t] >= 0x1000_0000 {
                return false;
            }
            if ops.len() == 1 {
                if let Op::Ref(u) = ops[0] {
                    assert(op_child(ops@[0], u as int));
                    if !g.on_cycle[u] {
                        return false;
                    }
                }
            }
        }
        proof {
            assert forall|s: int, c: int| 0 <= s < t + 1 && #[trigger] edge(*p, s, c) implies cert_edge(*g, s, c) by {
                if s == t {
                    let k = choose|k: int| 0 <= k < p.subs@[s].ops@.len() && op_child(#[trigger] p.subs@[s].ops@[k], c);
                    assert(op_child(ops@[k], c));
                }
            }
        }
        t += 1;
    }
    true
}

} // verus!

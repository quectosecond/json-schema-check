//! The deciding step, the certificate of the cycles, and the theorem.
use vstd::prelude::*;
use crate::program::*;
use crate::tree::*;

verus! {

/// What the graph analysis hands over: which functions check the depth
/// (with which addition), and a rank for each. Not trusted: `good` is
/// checked.
pub struct Cert { pub check: Seq<Option<nat>>, pub rank: Seq<nat> }

/// A use of subschema `c`: a lone `type` written in, a lone `$ref` passed
/// through, anything else a call.
pub open spec fn use_of(p: Program, c: int) -> Node {
    if 0 <= c < p.subs.len() && p.subs[c].len() == 1 {
        match p.subs[c][0] {
            Op::Type(b) => Node::Test(b),
            Op::Ref(u) => Node::Call(u, 2),
            _ => Node::Call(c, 1),
        }
    } else { Node::Call(c, 1) }
}

pub open spec fn use_opt(p: Program, c: Option<int>) -> Node {
    match c { Some(c) => use_of(p, c), None => Node::True }
}

/// Where a use of `c` lands: the function called, if one is.
pub open spec fn target(p: Program, c: int) -> Option<int> {
    match use_of(p, c) { Node::Call(f, _) => Some(f), _ => None }
}

pub open spec fn node_of(p: Program, op: Op) -> Node {
    match op {
        Op::Type(b) => Node::Test(b),
        Op::Ref(c) => use_of(p, c),
        Op::Not(c) => Node::Not(Box::new(use_of(p, c))),
        Op::Items(c) => Node::Each(Box::new(use_of(p, c))),
        Op::Object(o) => Node::Members(o.names, Seq::new(o.props.len(), |k: int| use_opt(p, o.props[k])), Box::new(use_opt(p, o.other)), o.required),
    }
}

pub open spec fn compile(p: Program, g: Cert) -> Tree {
    Tree {
        fns: Seq::new(p.subs.len(), |t: int| Func { check: g.check[t], body: Seq::new(p.subs[t].len(), |i: int| node_of(p, p.subs[t][i])) }),
        rank: g.rank,
    }
}

pub open spec fn child(op: Op, c: int) -> bool {
    match op {
        Op::Type(_) => false,
        Op::Ref(x) | Op::Not(x) | Op::Items(x) => x == c,
        Op::Object(o) => o.other == Some(c) || o.props.contains(Some(c)),
    }
}

pub open spec fn edge(p: Program, t: int, f: int) -> bool {
    exists|i: int, c: int| 0 <= i < p.subs[t].len() && #[trigger] child(p.subs[t][i], c) && target(p, c) == Some(f)
}

/// Every call lands on a lower rank or in a function that checks the depth
/// (each call enters it deeper): so every cycle has a check, and the depth
/// grows round it.
pub open spec fn good(p: Program, g: Cert) -> bool {
    &&& g.check.len() == p.subs.len() && g.rank.len() == p.subs.len()
    &&& forall|t: int, f: int| 0 <= t < p.subs.len() && #[trigger] edge(p, t, f) ==>
        0 <= f < p.subs.len() && (g.check[f] is Some || g.rank[f] < g.rank[t])
}

/// The certificate's check, as code: `calls[t]` are the functions `t` calls.
pub fn check(calls: &Vec<Vec<usize>>, checked: &Vec<bool>, rank: &Vec<usize>, Ghost(p): Ghost<Program>, Ghost(g): Ghost<Cert>) -> (r: bool)
    requires
        calls@.len() == p.subs.len(), g.check.len() == p.subs.len(), g.rank.len() == p.subs.len(),
        checked@.len() == p.subs.len(), rank@.len() == p.subs.len(),
        forall|t: int| 0 <= t < p.subs.len() ==> #[trigger] checked@[t] == g.check[t] is Some,
        forall|t: int| 0 <= t < p.subs.len() ==> #[trigger] rank@[t] == g.rank[t],
        forall|t: int, f: int| 0 <= t < p.subs.len() && #[trigger] edge(p, t, f) ==> exists|i: int| 0 <= i < calls@[t]@.len() && #[trigger] calls@[t]@[i] == f,
    ensures r ==> good(p, g),
{
    let n = calls.len();
    let mut t = 0;
    while t < n
        invariant
            n == p.subs.len(), t <= n, calls@.len() == n, g.check.len() == n, g.rank.len() == n, checked@.len() == n, rank@.len() == n,
            forall|t: int| 0 <= t < n ==> #[trigger] checked@[t] == g.check[t] is Some,
            forall|t: int| 0 <= t < n ==> #[trigger] rank@[t] == g.rank[t],
            forall|a: int, i: int| 0 <= a < t && 0 <= i < calls@[a]@.len() ==> ({
                let f = #[trigger] calls@[a]@[i] as int;
                f < n && (g.check[f] is Some || g.rank[f] < g.rank[a])
            }),
        decreases n - t,
    {
        let fs = &calls[t];
        let mut i = 0;
        while i < fs.len()
            invariant
                n == p.subs.len(), t < n, *fs == calls@[t as int], i <= fs@.len(), g.check.len() == n, g.rank.len() == n, checked@.len() == n, rank@.len() == n,
                forall|t: int| 0 <= t < n ==> #[trigger] checked@[t] == g.check[t] is Some,
                forall|t: int| 0 <= t < n ==> #[trigger] rank@[t] == g.rank[t],
                forall|j: int| 0 <= j < i ==> ({
                    let f = #[trigger] fs@[j] as int;
                    f < n && (g.check[f] is Some || g.rank[f] < g.rank[t as int])
                }),
            decreases fs@.len() - i,
        {
            let f = fs[i];
            if f >= n || !(checked[f] || rank[f] < rank[t]) { return false; }
            i += 1;
        }
        t += 1;
    }
    proof {
        assert forall|t: int, f: int| 0 <= t < p.subs.len() && #[trigger] edge(p, t, f) implies
            0 <= f < p.subs.len() && (g.check[f] is Some || g.rank[f] < g.rank[t]) by {
            let i = choose|i: int| 0 <= i < calls@[t]@.len() && #[trigger] calls@[t]@[i] == f;
            assert(calls@[t]@[i] == f);
        }
    }
    true
}

/// `eval` gave an answer, and it is the meaning's.
pub open spec fn right(p: Program, c: int, v: J, e: Option<bool>) -> bool {
    e matches Some(b) ==> says(p, c, v, b)
}

/// A step count that does for every member of a sequence.
proof fn lemma_common(p: Program, cs: Seq<Option<int>>, vs: Seq<J>, es: Seq<Option<bool>>, n: nat) -> (k: nat)
    requires
        n <= cs.len(), cs.len() == vs.len(), cs.len() == es.len(),
        forall|i: int| 0 <= i < cs.len() && (#[trigger] cs[i]) is Some ==> right(p, cs[i]->0, vs[i], es[i]),
        forall|i: int| 0 <= i < cs.len() && (#[trigger] cs[i]) is None ==> es[i] == Some(true),
    ensures forall|i: int| 0 <= i < n ==> more(#[trigger] es[i], sub_mean(p, cs[i], vs[i], k)),
    decreases n,
{
    if n == 0 { 0 } else {
        let i = n - 1;
        let k = lemma_common(p, cs, vs, es, i as nat);
        let l = if cs[i] is Some && es[i] is Some { choose|l: nat| #[trigger] mean(p, cs[i]->0, vs[i], l) == es[i] } else { 0 };
        if cs[i] is Some && es[i] is Some {
            assert(right(p, cs[i]->0, vs[i], es[i]));
            assert(says(p, cs[i]->0, vs[i], es[i]->0));
        }
        let h = if k > l { k } else { l };
        assert forall|j: int| 0 <= j < n implies more(#[trigger] es[j], sub_mean(p, cs[j], vs[j], h)) by {
            if cs[j] is Some {
                if j < i { lemma_more(p, cs[j]->0, vs[j], k, h); } else { lemma_more(p, cs[j]->0, vs[j], l, h); }
            }
        }
        h
    }
}

/// A use of `c` gives `c`'s answer.
proof fn lemma_use(p: Program, g: Cert, t: int, op: Op, c: int, v: J, d: int)
    requires good(p, g), 0 <= t < p.subs.len(), p.subs[t].contains(op), child(op, c),
    ensures right(p, c, v, eval(compile(p, g), t, use_of(p, c), v, d)),
    decreases left(d), g.rank[t], 1int, 0int,
{
    let tr = compile(p, g);
    let e = eval(tr, t, use_of(p, c), v, d);
    let i = choose|i: int| 0 <= i < p.subs[t].len() && p.subs[t][i] == op;
    assert(child(p.subs[t][i], c));
    match use_of(p, c) {
        Node::Test(b) => {
            let s = op_means(p, c, v, 0);
            assert(s[0] == Some(has_type(b, v)));
            assert(mean(p, c, v, 1) == all(s));
            assert(all(s) == s[0]);
        },
        Node::Call(f, inc) => {
            assert(edge(p, t, f));
            assert(falls(tr, t, f, inc));
            if !near(tr.fns[f], d + inc) && e is Some {
                lemma_func(p, g, f, v, d + inc);
                if f != c || inc == 2 {
                    let k = choose|k: nat| #[trigger] mean(p, f, v, k) == e;
                    let s = op_means(p, c, v, k);
                    assert(s[0] == mean(p, f, v, k));
                    assert(mean(p, c, v, k + 1) == all(s));
                    assert(all(s) == s[0]);
                }
            }
        },
        _ => {},
    }
}

proof fn lemma_op(p: Program, g: Cert, t: int, i: int, v: J, d: int) -> (k: nat)
    requires good(p, g), 0 <= t < p.subs.len(), 0 <= i < p.subs[t].len(),
    ensures more(eval(compile(p, g), t, node_of(p, p.subs[t][i]), v, d), op_mean(p, p.subs[t][i], v, k)),
    decreases left(d), g.rank[t], 1int, 1int,
{
    let tr = compile(p, g);
    let op = p.subs[t][i];
    let e = eval(tr, t, node_of(p, op), v, d);
    match op {
        Op::Type(_) => 0,
        Op::Ref(c) | Op::Not(c) => {
            lemma_use(p, g, t, op, c, v, d);
            let u = eval(tr, t, use_of(p, c), v, d);
            if u is Some { choose|k: nat| #[trigger] mean(p, c, v, k) == u } else { 0 }
        },
        Op::Items(c) => {
            let xs = elements(v);
            let cs = Seq::new(xs.len(), |i: int| Some(c));
            let es = item_evals(tr, t, use_of(p, c), xs, d);
            assert forall|i: int| 0 <= i < cs.len() && (#[trigger] cs[i]) is Some implies right(p, cs[i]->0, xs[i], es[i]) by { lemma_use(p, g, t, op, c, xs[i], d); }
            let k = lemma_common(p, cs, xs, es, xs.len());
            let ms = item_means(p, c, xs, k);
            assert forall|i: int| 0 <= i < es.len() implies more(#[trigger] es[i], ms[i]) by { assert(cs[i] == Some(c)); }
            lemma_all(es, ms);
            k
        },
        Op::Object(o) => if !(v is Obj) { 0 } else {
            let m = members(v);
            let n = node_of(p, op);
            let cs = Seq::new(m.len(), |i: int| member_sub(o, slot_of(o.names, m[i].0)));
            let vs = Seq::new(m.len(), |i: int| m[i].1);
            let codes = Seq::new(o.props.len(), |k: int| use_opt(p, o.props[k]));
            let es = member_evals(tr, t, n, m, d);
            assert(n == Node::Members(o.names, codes, Box::new(use_opt(p, o.other)), o.required));
            assert forall|i: int| 0 <= i < cs.len() implies
                (cs[i] is Some ==> right(p, cs[i]->0, vs[i], es[i])) && ((#[trigger] cs[i]) is None ==> es[i] == Some(true)) by {
                let s = slot_of(o.names, m[i].0);
                assert(es[i] == eval(tr, t, use_opt(p, cs[i]), vs[i], d));
                if let Some(c) = cs[i] {
                    assert(child(op, c)) by { if let Some(k) = s { if 0 <= k < o.props.len() { assert(o.props[k] == Some(c)); } } }
                    lemma_use(p, g, t, op, c, vs[i], d);
                }
            }
            let k = lemma_common(p, cs, vs, es, m.len());
            let ms = member_means(p, o, m, k);
            assert forall|i: int| 0 <= i < es.len() implies more(#[trigger] es[i], ms[i]) by { assert(ms[i] == sub_mean(p, cs[i], vs[i], k)); }
            lemma_all(es, ms);
            k
        },
    }
}

proof fn lemma_func(p: Program, g: Cert, t: int, v: J, d: int)
    requires good(p, g), 0 <= t < p.subs.len(),
    ensures right(p, t, v, func(compile(p, g), t, v, d)),
    decreases left(d), g.rank[t], 2int,
{
    let tr = compile(p, g);
    let n = p.subs[t].len();
    let es = body_evals(tr, t, v, d);
    let k = lemma_body(p, g, t, v, d, n);
    let ms = op_means(p, t, v, k);
    assert forall|i: int| 0 <= i < n implies more(#[trigger] es[i], ms[i]) by { assert(tr.fns[t].body[i] == node_of(p, p.subs[t][i])); }
    lemma_all(es, ms);
    assert(mean(p, t, v, k + 1) == all(ms));
}

proof fn lemma_op_more(p: Program, op: Op, v: J, k: nat, l: nat)
    requires k <= l,
    ensures more(op_mean(p, op, v, k), op_mean(p, op, v, l)),
{
    match op {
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

proof fn lemma_body(p: Program, g: Cert, t: int, v: J, d: int, n: nat) -> (k: nat)
    requires good(p, g), 0 <= t < p.subs.len(), n <= p.subs[t].len(),
    ensures forall|i: int| 0 <= i < n ==> more(eval(compile(p, g), t, node_of(p, p.subs[t][i]), v, d), op_mean(p, #[trigger] p.subs[t][i], v, k)),
    decreases left(d), g.rank[t], 1int, 2int, n,
{
    if n == 0 { 0 } else {
        let k = lemma_body(p, g, t, v, d, (n - 1) as nat);
        let l = lemma_op(p, g, t, n - 1, v, d);
        let h = if k > l { k } else { l };
        assert forall|i: int| 0 <= i < n implies more(eval(compile(p, g), t, node_of(p, p.subs[t][i]), v, d), op_mean(p, #[trigger] p.subs[t][i], v, h)) by {
            if i < n - 1 { lemma_op_more(p, p.subs[t][i], v, k, h); } else { lemma_op_more(p, p.subs[t][i], v, l, h); }
        }
        h
    }
}

/// THE THEOREM. Whenever the tree decides by itself, its verdict is the
/// meaning of the program: for every program, value, function and depth.
pub proof fn theorem(p: Program, g: Cert, t: int, v: J, d: int, b: bool)
    requires good(p, g), 0 <= t < p.subs.len(), enter(compile(p, g), t, v, d) == Some(b),
    ensures says(p, t, v, b),
{
    lemma_func(p, g, t, v, d);
}

} // verus!

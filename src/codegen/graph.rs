//! The analyses of the program's graph that the generator adds
//! (`CODEGEN.md`, "The analyses the generator adds"): which subschemas lie
//! on a cycle, which can reach one (their functions carry the depth), each
//! cycle member's `h`, the root's own, and which subschemas use the record
//! of evaluated items and members a caller gives them.
//!
//! The graph's nodes are the program's subschemas, its edges the
//! subschemas each one's ops evaluate (`$ref`s alone included, as nodes of
//! their own), so that a path's length in edges is the number of entries
//! the interpreter counts along it (`validate.rs`: a frame adds one, and so
//! does each `$ref` alone a pass-through follows).
//!
//! Every function here is `#[inline]` (`super`, "Every function here is
//! `#[inline]`").

use crate::program::{Kind, Op, Program, SubId, NONE};

/// What the generator reads of the graph.
pub(crate) struct Graph {
    /// Lies on a cycle of the graph.
    pub(crate) on_cycle: Vec<bool>,
    /// Can reach a subschema on a cycle (itself included): its function
    /// carries the depth.
    pub(crate) carries: Vec<bool>,
    /// For a subschema on a cycle: the longest path in edges from it down
    /// to a leaf or into another subschema on a cycle (entering it
    /// counted); for any other, the longest path down to a leaf or into a
    /// subschema on a cycle.
    pub(crate) h: Vec<u32>,
    /// Uses a record of evaluated items and members given to it
    /// (`unevaluated*`): a schema object that records into it, keeps one
    /// of its own (merged into the caller's), or passes it to a subschema
    /// evaluated in place that uses it.
    pub(crate) uses_rec: Vec<bool>,
}

/// A subschema's ops, all five sections.
#[inline]
pub(crate) fn ops_of<'p>(p: &'p Program<'_>, t: SubId) -> &'p [Op] {
    let s = &p.subs[t as usize];
    &p.ops[s.at(0) as usize..s.at(5) as usize]
}

/// The subschemas a subschema's ops evaluate, each with whether it is
/// evaluated in place (on the same instance, under the same record).
#[inline]
pub(crate) fn children(p: &Program<'_>, t: SubId) -> Vec<(SubId, bool)> {
    let mut out = Vec::new();
    let mut push = |c: SubId, here: bool| {
        if c != NONE {
            out.push((c, here));
        }
    };
    for op in ops_of(p, t) {
        match *op {
            Op::DynRef(i) => {
                let d = &p.dyns[i as usize];
                push(d.target, true);
                if let Some(m) = &d.by_resource {
                    for &c in m {
                        push(c, true);
                    }
                }
            }
            Op::Ref(u) => push(u, true),
            Op::UnevalItems(u) | Op::UnevalProps(u) | Op::Not(u) => push(u, false),
            Op::IfBy(k, _) | Op::If(k) => {
                let (c, th, e) = p.ifs[k as usize];
                push(c, true);
                push(th, true);
                push(e, true);
            }
            Op::OneOfBy(a, n, _)
            | Op::OneOf(a, n)
            | Op::AllOfBy(a, n, _)
            | Op::AllOf(a, n)
            | Op::AnyOfBy(a, n, _)
            | Op::AnyOf(a, n) => {
                for &c in &p.lists[a as usize..(a + n) as usize] {
                    push(c, true);
                }
            }
            Op::Items(i) => {
                let s = &p.arrs[i as usize];
                for &c in &p.lists[s.prefix.0 as usize..(s.prefix.0 + s.prefix.1) as usize] {
                    push(c, false);
                }
                if let Some(c) = s.items {
                    push(c, false);
                }
                if let Some((c, _)) = s.contains {
                    push(c, false);
                }
            }
            Op::Object(i) | Op::Required(i) => {
                let s = &p.objs[i as usize];
                for &c in &s.props {
                    push(c, false);
                }
                for &(_, c) in &s.patterns {
                    push(c, false);
                }
                push(s.additional, false);
                for &(_, c) in &s.dep_schemas {
                    push(c, true);
                }
                if let Some(c) = s.names_schema {
                    push(c, false);
                }
            }
            Op::Type(_)
            | Op::Const(_)
            | Op::Enum(_)
            | Op::Number(..)
            | Op::String(_)
            | Op::Unique
            | Op::MaxItems(_)
            | Op::MinItems(_)
            | Op::MaxProps(_)
            | Op::MinProps(_) => {}
        }
    }
    out
}

/// The graph's analyses for program `p`.
#[inline]
pub(crate) fn graph(p: &Program<'_>) -> Graph {
    let n = p.subs.len();
    let adj: Vec<Vec<(SubId, bool)>> = (0..n as u32).map(|t| children(p, t)).collect();
    let comp = tarjan(&adj);
    let ncomp = comp.iter().map(|&c| c as usize + 1).max().unwrap_or(0);
    let mut size = vec![0usize; ncomp];
    for &c in &comp {
        size[c as usize] += 1;
    }
    let on_cycle: Vec<bool> = (0..n)
        .map(|v| size[comp[v] as usize] > 1 || adj[v].iter().any(|&(w, _)| w as usize == v))
        .collect();
    let mut radj: Vec<Vec<u32>> = vec![Vec::new(); n];
    for (v, out) in adj.iter().enumerate() {
        for &(w, _) in out {
            radj[w as usize].push(v as u32);
        }
    }
    // Who can reach a cycle: reverse reachability from its members.
    let mut carries = on_cycle.clone();
    let mut todo: Vec<usize> = (0..n).filter(|&v| on_cycle[v]).collect();
    while let Some(v) = todo.pop() {
        for &u in &radj[v] {
            if !carries[u as usize] {
                carries[u as usize] = true;
                todo.push(u as usize);
            }
        }
    }
    // `h`. Below a subschema off every cycle the graph is acyclic: by
    // components in Tarjan's order (a component's successors numbered
    // lower; a component off the cycles is one subschema), the longest
    // path down to a leaf or into a cycle's member, entering it counted.
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by_key(|&v| comp[v]);
    let mut down = vec![0u32; n];
    let step = |down: &[u32], c: SubId| {
        1 + if on_cycle[c as usize] {
            0
        } else {
            down[c as usize]
        }
    };
    for &v in &order {
        if on_cycle[v] {
            continue;
        }
        down[v] = adj[v]
            .iter()
            .map(|&(c, _)| step(&down, c))
            .max()
            .unwrap_or(0);
    }
    let h: Vec<u32> = (0..n)
        .map(|v| {
            if on_cycle[v] {
                adj[v]
                    .iter()
                    .map(|&(c, _)| step(&down, c))
                    .max()
                    .unwrap_or(0)
            } else {
                down[v]
            }
        })
        .collect();
    // Who uses a record given to it, to a fixed point (cycles included).
    let mut uses_rec: Vec<bool> = (0..n as u32).map(|t| records(p, t)).collect();
    loop {
        let mut changed = false;
        for v in 0..n {
            if uses_rec[v] || p.subs[v].kind != Kind::Schema && p.subs[v].kind != Kind::Ref {
                continue;
            }
            if adj[v].iter().any(|&(c, here)| here && uses_rec[c as usize]) {
                uses_rec[v] = true;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    Graph {
        on_cycle,
        carries,
        h,
        uses_rec,
    }
}

/// A schema object that writes into a record given to it by itself: it
/// keeps one of its own (`unevaluated*`, merged into the caller's), or
/// marks items or members. (An `if` whose condition records merges the
/// condition's record: the condition is a child in place.)
#[inline]
fn records(p: &Program<'_>, t: SubId) -> bool {
    let s = &p.subs[t as usize];
    if s.kind != Kind::Schema {
        return false;
    }
    s.uneval
        || ops_of(p, t).iter().any(|op| match *op {
            Op::Items(_) => true,
            Op::Object(i) | Op::Required(i) => p.objs[i as usize].members,
            _ => false,
        })
}

/// The strongly connected components of `adj` by Tarjan's algorithm,
/// iteratively: each node's component, numbered so that a component's
/// successors have lower numbers.
#[inline]
fn tarjan(adj: &[Vec<(SubId, bool)>]) -> Vec<u32> {
    let n = adj.len();
    let mut index = vec![u32::MAX; n];
    let mut low = vec![0u32; n];
    let mut on = vec![false; n];
    let mut comp = vec![u32::MAX; n];
    let mut stack: Vec<u32> = Vec::new();
    let mut next = 0u32;
    let mut ncomp = 0u32;
    for root in 0..n {
        if index[root] != u32::MAX {
            continue;
        }
        let mut call: Vec<(u32, usize)> = vec![(root as u32, 0)];
        index[root] = next;
        low[root] = next;
        next += 1;
        stack.push(root as u32);
        on[root] = true;
        while let Some(&mut (v, ref mut i)) = call.last_mut() {
            let v = v as usize;
            if *i < adj[v].len() {
                let w = adj[v][*i].0 as usize;
                *i += 1;
                if index[w] == u32::MAX {
                    index[w] = next;
                    low[w] = next;
                    next += 1;
                    stack.push(w as u32);
                    on[w] = true;
                    call.push((w as u32, 0));
                } else if on[w] {
                    low[v] = low[v].min(index[w]);
                }
            } else {
                call.pop();
                if let Some(&(u, _)) = call.last() {
                    low[u as usize] = low[u as usize].min(low[v]);
                }
                if low[v] == index[v] {
                    while let Some(w) = stack.pop() {
                        on[w as usize] = false;
                        comp[w as usize] = ncomp;
                        if w as usize == v {
                            break;
                        }
                    }
                    ncomp += 1;
                }
            }
        }
    }
    comp
}

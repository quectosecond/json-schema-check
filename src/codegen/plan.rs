//! The deciding half's second step: the functions `decide.rs` made, equal
//! ones written once, which of them are written into their callers, and the
//! parts they are cut into. None of it changes an answer.
//!
//! - **Sharing:** functions that say the same, the functions they call aside,
//!   are written once, to a fixed point. Equal is equality of the tree's
//!   nodes: a name is an id there, so nothing a schema holds is renamed with
//!   it. The slots of an object's members that are asked the same once
//!   functions are shared share an arm, and functions whose arms then say the
//!   same are shared in turn.
//! - **Inlining** ([`Inlining`]): by a size budget, or step 10.1's
//!   attribute policy.
//! - **Parts:** a module past [`Design::part_lines`] lines is cut into
//!   submodules, so that no function's module is one huge item list.
//!
//! Sizes are lines, worked out from a function's nodes (`trace.rs`).
//!
//! Every function here is `#[inline]` (`super`, "Every function here is
//! `#[inline]`").

use std::collections::{HashMap, HashSet};

use super::decide::{Design, Inlining};
use super::trace::{Atom, Trace};
use super::tree::{Code, Kind, Module, Name, Static};

/// Writes equal functions once. Each round groups the functions by what they
/// say, a function's own name set aside and every other name given the last
/// round's group; a group's first function stands for it. Renaming merges the
/// member arms that come to say the same (`BySlot::rename`), which depends on
/// what each slot is asked alone: codes equal under one round's groups are
/// equal under any coarser ones. So the groups only grow, and this ends. The
/// plan ([`lay_out`]) reads the sizes of what is left and changes no code, so
/// it comes after and once.
#[inline]
pub(crate) fn share(m: &mut Module) {
    let mut group: HashMap<Name, Name> = m.funcs.iter().map(|f| (f.name, f.name)).collect();
    loop {
        let mut first: HashMap<Code, Name> = HashMap::new();
        let mut next: HashMap<Name, Name> = HashMap::new();
        for f in &m.funcs {
            let mut code = f.code.clone();
            code.rename(&|n| if n == f.name { Name::This } else { group[&n] });
            next.insert(f.name, *first.entry(code).or_insert(f.name));
        }
        let done = next == group;
        group = next;
        if done {
            break;
        }
    }
    // A shared function stands on a cycle if any of its subschemas does.
    let cyclic: HashSet<Name> = m
        .funcs
        .iter()
        .filter(|f| f.on_cycle)
        .map(|f| group[&f.name])
        .collect();
    let to = |n: Name| group[&n];
    m.funcs.retain(|f| group[&f.name] == f.name);
    for f in &mut m.funcs {
        f.on_cycle = cyclic.contains(&f.name);
        f.code.rename(&to);
    }
    for (_, s) in &mut m.statics {
        if let Static::Walked(w) = s {
            w.codes.iter_mut().for_each(|u| u.rename(&to));
            w.rest.rename(&to);
        }
    }
    m.entry.rename(&to);
}

/// Estimated bytes of a call left out of line (its site).
const CALL: usize = 16;
/// Estimated bytes of a line of generated code (step 10.1b's estimate).
const LINE: usize = 24;
/// Estimated bytes up to which a callee with several sites is written in.
const SMALL: usize = 256;

/// A function of the plan.
struct Planned {
    kind: Kind,
    on_cycle: bool,
    /// Its own estimated bytes.
    own: usize,
    /// Its callees and their sites.
    callees: Vec<(usize, usize)>,
    /// Its address is taken (a member table).
    addr: bool,
}

/// Which functions are written into their callers, and the parts.
#[inline]
pub(crate) fn lay_out(m: &mut Module, design: Design) {
    let index: HashMap<Name, usize> = m
        .funcs
        .iter()
        .enumerate()
        .map(|(k, f)| (f.name, k))
        .collect();
    let called = |t: &Trace<'_>, own: Option<Name>| -> Vec<usize> {
        t.atoms
            .iter()
            .filter_map(|a| match a {
                Atom::Name(n) if Some(*n) != own => index.get(n).copied(),
                _ => None,
            })
            .collect()
    };
    let mut addr = vec![false; m.funcs.len()];
    for (k, s) in &m.statics {
        for c in called(&Trace::of_static(*k, s), None) {
            addr[c] = true;
        }
    }
    let mut lines = Vec::with_capacity(m.funcs.len());
    let mut fns = Vec::with_capacity(m.funcs.len());
    for (f, &addr) in m.funcs.iter().zip(&addr) {
        let t = Trace::of_func(f, m.limit);
        let mut sites: HashMap<usize, usize> = HashMap::new();
        for c in called(&t, Some(f.name)) {
            *sites.entry(c).or_default() += 1;
        }
        let mut callees: Vec<(usize, usize)> = sites.into_iter().collect();
        callees.sort_unstable();
        fns.push(Planned {
            kind: f.kind,
            on_cycle: f.on_cycle,
            own: t.lines * LINE,
            callees,
            addr,
        });
        lines.push(t.lines);
    }
    // The plan, and each function's estimated size with what it writes in
    // (under the probe's policy, the small kinds alone).
    let (inline, size) = match design.inlining {
        Inlining::Budget(b) => plan(&fns, b),
        Inlining::Probe => (vec![false; fns.len()], plan(&fns, 0).1),
    };
    m.largest = (0..fns.len())
        .filter(|&k| !inline[k])
        .map(|k| size[k])
        .max()
        .unwrap_or(0);
    // A function no other calls: the root's, whose one site is `verdict`.
    let mut has_caller = vec![false; fns.len()];
    let mut sites = vec![0usize; fns.len()];
    for f in &fns {
        for &(c, s) in &f.callees {
            has_caller[c] = true;
            sites[c] += s;
        }
    }
    for (k, f) in m.funcs.iter_mut().enumerate() {
        f.inline = match (design.inlining, f.kind) {
            (_, Kind::Small) => true,
            (Inlining::Probe, Kind::Frame) => false,
            (Inlining::Probe, Kind::Member) => true,
            // An object's member function with one site is `#[inline]`
            // whatever its size (step 10.8, round 3): the compiler decides.
            // The plan's sizes and what it writes in are as if it were not,
            // so that no frame is put out of line to make room for it. One
            // with several sites (a deferring pass calls it from two) is
            // written in only where the plan writes it in: copied at each
            // site it made those passes slower (`METRICS.md`, round 80).
            (Inlining::Budget(_), Kind::Member) => inline[k] || sites[k] == 1,
            (Inlining::Budget(_), _) => {
                inline[k] || !(has_caller[k] || fns[k].on_cycle || fns[k].addr)
            }
        };
    }
    m.parts = parts(&lines, design.part_lines);
}

/// The functions in the order written, cut every `most` lines, when they
/// have more (0: never): how many each part holds.
#[inline]
fn parts(lines: &[usize], most: usize) -> Option<Vec<usize>> {
    if most == 0 || lines.iter().sum::<usize>() <= most {
        return None;
    }
    let mut parts = vec![0usize];
    let mut sum = 0usize;
    for &n in lines {
        if sum > 0 && sum + n > most {
            parts.push(0);
            sum = 0;
        }
        sum += n;
        if let Some(last) = parts.last_mut() {
            *last += 1;
        }
    }
    Some(parts)
}

/// The size-budget plan over the call graph: which functions are written
/// into their callers.
#[inline]
fn plan(nodes: &[Planned], budget: usize) -> (Vec<bool>, Vec<usize>) {
    let n = nodes.len();
    let mut sites = vec![0usize; n];
    for nd in nodes {
        for &(c, s) in &nd.callees {
            sites[c] += s;
        }
    }
    // Out of line whatever the budget: the functions on a cycle, and those
    // whose address is taken.
    let never: Vec<bool> = nodes
        .iter()
        .map(|nd| nd.on_cycle || (nd.addr && nd.kind != Kind::Small))
        .collect();
    // Post-order (callees first), not entering a function out of line by
    // force.
    let mut order = Vec::with_capacity(n);
    let mut state = vec![0u8; n];
    for s in 0..n {
        if state[s] != 0 {
            continue;
        }
        let mut stack = vec![(s, 0usize)];
        state[s] = 1;
        while let Some(&mut (v, ref mut i)) = stack.last_mut() {
            if *i < nodes[v].callees.len() {
                let c = nodes[v].callees[*i].0;
                *i += 1;
                if state[c] == 0 && !never[c] {
                    state[c] = 1;
                    stack.push((c, 0));
                }
            } else {
                state[v] = 2;
                order.push(v);
                stack.pop();
            }
        }
    }
    let mut inline = vec![false; n];
    let mut exp = vec![0usize; n];
    for &v in &order {
        let nd = &nodes[v];
        let mut base = nd.own;
        let mut single = Vec::new();
        for &(c, s) in &nd.callees {
            let cn = &nodes[c];
            if never[c] || c == v {
                base += s * CALL;
            } else if cn.kind == Kind::Small {
                inline[c] = true;
                base = base.saturating_add(s.saturating_mul(exp[c]));
            } else if sites[c] > 1 || cn.addr {
                if exp[c] <= SMALL && !cn.addr {
                    inline[c] = true;
                    base = base.saturating_add(s.saturating_mul(exp[c]));
                } else {
                    base += s * CALL;
                }
            } else {
                single.push((exp[c], c, s));
            }
        }
        single.sort_unstable();
        for (e, c, s) in single {
            if base.saturating_add(s.saturating_mul(e)) <= budget {
                inline[c] = true;
                base += s * e;
            } else {
                base += s * CALL;
            }
        }
        exp[v] = base;
    }
    (inline, exp)
}

#[cfg(test)]
mod tests {
    use super::super::decide::{self, Design};
    use super::super::tree::Code;
    use crate::{Registry, Schema};

    /// The slots by arm of every member function, under the default design.
    fn arms(schema: &str) -> Vec<Vec<Vec<u32>>> {
        let mut reg = Registry::new();
        let root = reg.add("https://example.invalid/s.json", schema.as_bytes());
        let schema = Schema::compile(&reg, root.unwrap()).unwrap();
        let m = decide::verdict(&schema.program, Design::DEFAULT);
        let funcs = m.ok().unwrap().funcs;
        let by = funcs.iter().filter_map(|f| match &f.code {
            Code::Member(m) => Some(m.by.arms.iter().map(|(ks, _)| ks.clone()).collect()),
            Code::Value(_) => None,
        });
        by.collect()
    }

    /// `a` and `b` of `x` are equal and written apart: one arm. `y` asks the
    /// same of one subschema: it shares `x`'s function, and so its arm in the
    /// root's. `z` and its `a` each differ in one thing: an arm of their own.
    #[test]
    fn arms_that_become_equal_are_merged_and_their_functions_shared() {
        let s = r##"{"type": "string", "minLength": 1}"##;
        let t = r##"{"type": "string", "minLength": 2}"##;
        let d = r##"{"$ref": "#/$defs/s"}"##;
        let found = arms(&format!(
            r##"{{"$defs": {{"s": {s}}}, "properties": {{
                "x": {{"properties": {{"a": {s}, "b": {s}, "c": {t}}}}},
                "y": {{"properties": {{"a": {d}, "b": {d}, "c": {t}}}}},
                "z": {{"properties": {{"a": {s}, "b": {t}, "c": {t}}}}}}}}}"##
        ));
        let mut found: Vec<String> = found.iter().map(|a| format!("{a:?}")).collect();
        found.sort();
        assert_eq!(found, ["[[0, 1], [2]]", "[[0, 1], [2]]", "[[0], [1, 2]]"]);
    }
}

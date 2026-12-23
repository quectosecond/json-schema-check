//! How many subschema evaluations a case can take.
//!
//! JSON Schema lets a short schema ask for exponential work (`{"allOf":
//! [{"$ref":"#/$defs/a"},{"$ref":"#/$defs/a"}]}`, thirty times over), and a
//! schema that refers to itself twice without consuming the instance asks for
//! 2^4096 evaluations before the depth bound ends them all. A fuzzer finds
//! both at once, and every such input would be a timeout. So a case is run
//! only where this estimate, an upper bound made from the schema's text
//! alone, is small; a timeout then is a finding.
//!
//! The estimate counts paths. The schema's subschemas are a graph, with
//! edges that stay at the instance (`$ref`, `allOf`, `if`, ...) and edges
//! that go down into it (`properties`, `items`, ...). The evaluations at the
//! instance's values of depth k are at most their number times the paths from
//! the root with k edges down. A cycle that stays at the instance is walked to
//! the depth bound: 4,096 evaluations if it is a simple one, too many if it
//! branches. Every draft's keywords are read, whatever the draft; a dynamic
//! reference has an edge to every place it could land.

use std::collections::HashMap;

use json_schema_check::Registry;
use json_schema_check::registry::DocId;
use json_schema_check::validate::MAX_DEPTH;
use json_schema_check::{pointer, uri};
use smalti_json::Value;

/// What the estimate says of a schema.
pub struct Cost {
    /// The evaluations one instance can take, at most (infinite for a cycle
    /// that branches).
    pub total: f64,
    /// A cycle stays at the instance: evaluation runs into the depth bound,
    /// where the specification leaves the result undefined.
    pub cyclic: bool,
    /// Two places name themselves by one URI or anchor, which the
    /// specification leaves undefined: which is meant may depend on the
    /// order of members.
    pub ambiguous: bool,
}

const ONE: &[&str] = &[
    "additionalProperties",
    "items",
    "contains",
    "propertyNames",
    "if",
    "then",
    "else",
    "not",
    "unevaluatedItems",
    "unevaluatedProperties",
    "contentSchema",
    "additionalItems",
];
const ARRAY: &[&str] = &["allOf", "anyOf", "oneOf", "prefixItems", "items"];
const OBJECT: &[&str] = &[
    "$defs",
    "definitions",
    "properties",
    "patternProperties",
    "dependentSchemas",
    "dependencies",
];
/// The keywords that hold their subschemas to the same value.
const IN_PLACE: &[&str] = &[
    "if",
    "then",
    "else",
    "not",
    "allOf",
    "anyOf",
    "oneOf",
    "dependentSchemas",
    "dependencies",
];
/// Keywords whose subschemas are not evaluated where they stand.
const APART: &[&str] = &["$defs", "definitions", "contentSchema"];
/// The evaluations a value under a bundled metaschema is counted as.
const META: f64 = 300.0;

type Loc = (DocId, String);

fn child(ptr: &str, tokens: &[&str]) -> String {
    let mut p = ptr.to_string();
    for t in tokens {
        pointer::push_token(&mut p, t);
    }
    p
}

#[derive(Default)]
struct Index {
    uris: HashMap<String, Loc>,
    anchors: HashMap<String, Loc>,
    /// Every dynamic anchor's name (`""` for `$recursiveAnchor`).
    dynamic: Vec<(String, Loc)>,
    bases: HashMap<Loc, String>,
    ambiguous: bool,
}

impl Index {
    fn name(&mut self, uri: String, loc: &Loc, anchor: bool) {
        let map = if anchor {
            &mut self.anchors
        } else {
            &mut self.uris
        };
        let first = map.entry(uri).or_insert_with(|| loc.clone());
        self.ambiguous |= first != loc;
    }

    fn walk(&mut self, v: Value<'_>, loc: Loc, base: &str) {
        if !v.is_object() {
            return;
        }
        let mut base = base.to_string();
        if let Some(id) = v.get("$id").as_str() {
            let abs = uri::resolve(&base, id);
            let (b, frag) = uri::split_fragment(&abs);
            base = b.to_string();
            if frag.is_empty() {
                self.name(base.clone(), &loc, false);
            } else {
                self.name(abs.clone(), &loc, true);
            }
        }
        for k in ["$anchor", "$dynamicAnchor"] {
            if let Some(a) = v.get(k).as_str() {
                self.name(format!("{base}#{a}"), &loc, true);
                if k == "$dynamicAnchor" {
                    self.dynamic.push((a.to_string(), loc.clone()));
                }
            }
        }
        if v.get("$recursiveAnchor").as_bool() == Some(true) {
            self.dynamic.push((String::new(), loc.clone()));
        }
        for (_, _, s, ptr) in subschemas(v, &loc.1) {
            self.walk(s, (loc.0, ptr), &base);
        }
        self.bases.insert(loc, base);
    }
}

/// Every subschema right below `v`: its keyword, whether the keyword holds
/// one, itself and its pointer.
fn subschemas<'a>(v: Value<'a>, at: &str) -> Vec<(&'static str, bool, Value<'a>, String)> {
    let mut out = Vec::new();
    for &k in ONE {
        let s = v.get(k);
        if s.is_object() || s.is_bool() {
            out.push((k, true, s, child(at, &[k])));
        }
    }
    for &k in ARRAY {
        for (i, s) in v.get(k).array_iter().enumerate() {
            out.push((k, false, s, child(at, &[k, &i.to_string()])));
        }
    }
    for &k in OBJECT {
        for (name, s) in v.get(k).object_iter() {
            out.push((k, false, s, child(at, &[k, name])));
        }
    }
    out
}

#[derive(Default)]
struct Node {
    stay: Vec<usize>,
    down: Vec<usize>,
    /// References into the bundled metaschemas.
    metas: usize,
}

/// The estimate for the schema at `root`, a document of the caller's in
/// `reg`, whose own documents start at `first`; `levels` is the number of
/// values of an instance at each depth, the most over the instances.
pub fn of(reg: &Registry, first: DocId, root: DocId, levels: &[usize]) -> Cost {
    let mut ix = Index::default();
    for id in first..reg.len() {
        ix.name(reg.uri(id).to_string(), &(id, String::new()), false);
    }
    for id in first..reg.len() {
        let base = reg.uri(id).to_string();
        ix.walk(reg.document(id).root(), (id, String::new()), &base);
    }
    let mut ids: HashMap<Loc, usize> = HashMap::new();
    let mut nodes: Vec<Node> = Vec::new();
    let mut queue: Vec<Loc> = Vec::new();
    let mut node = |loc: Loc, nodes: &mut Vec<Node>, queue: &mut Vec<Loc>| -> usize {
        *ids.entry(loc.clone()).or_insert_with(|| {
            nodes.push(Node::default());
            queue.push(loc);
            nodes.len() - 1
        })
    };
    node((root, String::new()), &mut nodes, &mut queue);
    let mut next = 0;
    while let Some(loc) = queue.get(next).cloned() {
        let at = next;
        next += 1;
        // A malformed pointer (`~u`) leads nowhere: the schema is refused.
        let Some(tokens) = pointer::parse(&loc.1) else {
            continue;
        };
        let v = pointer::follow(reg.document(loc.0).root(), &tokens);
        if !v.is_object() {
            continue;
        }
        for (k, _, _, ptr) in subschemas(v, &loc.1) {
            if APART.contains(&k) {
                continue;
            }
            let to = node((loc.0, ptr), &mut nodes, &mut queue);
            if IN_PLACE.contains(&k) {
                nodes[at].stay.push(to);
            } else {
                nodes[at].down.push(to);
            }
        }
        // Its base: its own, or its nearest indexed ancestor's.
        let mut ptr = loc.1.as_str();
        let base = loop {
            if let Some(b) = ix.bases.get(&(loc.0, ptr.to_string())) {
                break b.clone();
            }
            match ptr.rfind('/') {
                Some(cut) => ptr = &ptr[..cut],
                None => break reg.uri(loc.0).to_string(),
            }
        };
        for k in ["$ref", "$dynamicRef", "$recursiveRef"] {
            let Some(r) = v.get(k).as_str() else { continue };
            let abs = uri::resolve(&base, r);
            let (b, frag) = uri::split_fragment(&abs);
            let frag = uri::percent_decode(frag).unwrap_or_default();
            if (0..first).any(|id| reg.uri(id) == b) {
                nodes[at].metas += 1;
                continue;
            }
            let mut to: Vec<Loc> = Vec::new();
            if frag.is_empty() || frag.starts_with('/') {
                if let Some((doc, p)) = ix.uris.get(b) {
                    to.push((*doc, format!("{p}{frag}")));
                }
            } else {
                to.extend(ix.anchors.get(&format!("{b}#{frag}")).cloned());
            }
            if k != "$ref" {
                let name = if k == "$recursiveRef" { "" } else { &frag };
                let dynamic = ix.dynamic.iter().filter(|(n, _)| n == name);
                for (_, loc) in dynamic {
                    if !to.contains(loc) {
                        to.push(loc.clone());
                    }
                }
            }
            for loc in to {
                let to = node(loc, &mut nodes, &mut queue);
                nodes[at].stay.push(to);
            }
        }
    }
    let (total, cyclic) = paths(&nodes, levels);
    Cost {
        total,
        cyclic,
        ambiguous: ix.ambiguous,
    }
}

/// The evaluations along every path from node 0, and whether a cycle stays
/// at the instance.
fn paths(nodes: &[Node], levels: &[usize]) -> (f64, bool) {
    // The strongly connected components of the edges that stay, in reverse
    // topological order (Tarjan's).
    let mut t = Tarjan {
        nodes,
        index: vec![usize::MAX; nodes.len()],
        low: vec![0; nodes.len()],
        on: vec![false; nodes.len()],
        stack: Vec::new(),
        count: 0,
        components: Vec::new(),
    };
    for v in 0..nodes.len() {
        if t.index[v] == usize::MAX {
            t.visit(v);
        }
    }
    let mut of = vec![0; nodes.len()];
    for (c, vs) in t.components.iter().enumerate() {
        for &v in vs {
            of[v] = c;
        }
    }
    let mut cyclic = false;
    // The rounds of each component's cycle, 0 for none.
    let mut rounds = vec![0.0; t.components.len()];
    for (c, vs) in t.components.iter().enumerate() {
        let inside = |v: &usize| nodes[*v].stay.iter().filter(|&&w| of[w] == c).count();
        if vs.len() == 1 && inside(&vs[0]) == 0 {
            continue;
        }
        cyclic = true;
        if vs.iter().any(|v| inside(v) > 1) {
            return (f64::INFINITY, true);
        }
        rounds[c] = (MAX_DEPTH / vs.len() + 1) as f64;
    }
    let mut total = 0.0;
    let mut enter = vec![0.0; nodes.len()];
    enter[0] = 1.0;
    for &wide in levels {
        let mut visits = std::mem::replace(&mut enter, vec![0.0; nodes.len()]);
        for (c, vs) in t.components.iter().enumerate().rev() {
            if rounds[c] > 0.0 {
                let all: f64 = vs.iter().map(|&v| visits[v]).sum();
                for &v in vs {
                    visits[v] = all * rounds[c];
                }
            }
            for &v in vs {
                for &w in &nodes[v].stay {
                    if of[w] != c {
                        visits[w] += visits[v];
                    }
                }
            }
        }
        let mut any = false;
        for (v, n) in visits.iter().zip(nodes) {
            if *v == 0.0 {
                continue;
            }
            any = true;
            total += v * wide as f64 * (1.0 + META * n.metas as f64);
            for &w in &n.down {
                enter[w] += v;
            }
        }
        if !any || total > 1e12 {
            break;
        }
    }
    (total, cyclic)
}

struct Tarjan<'a> {
    nodes: &'a [Node],
    index: Vec<usize>,
    low: Vec<usize>,
    on: Vec<bool>,
    stack: Vec<usize>,
    count: usize,
    components: Vec<Vec<usize>>,
}

impl Tarjan<'_> {
    fn visit(&mut self, v: usize) {
        self.index[v] = self.count;
        self.low[v] = self.count;
        self.count += 1;
        self.stack.push(v);
        self.on[v] = true;
        for &w in &self.nodes[v].stay {
            if self.index[w] == usize::MAX {
                self.visit(w);
                self.low[v] = self.low[v].min(self.low[w]);
            } else if self.on[w] {
                self.low[v] = self.low[v].min(self.index[w]);
            }
        }
        if self.low[v] == self.index[v] {
            let mut c = Vec::new();
            loop {
                let w = self.stack.pop().expect("v is on the stack");
                self.on[w] = false;
                c.push(w);
                if w == v {
                    break;
                }
            }
            self.components.push(c);
        }
    }
}

/// Adds `v`'s values to the count at each depth.
pub fn levels(v: Value<'_>, depth: usize, out: &mut Vec<usize>) {
    if out.len() <= depth {
        out.push(0);
    }
    out[depth] += 1;
    // A name is a value too (`propertyNames`).
    if v.is_object() {
        if out.len() <= depth + 1 {
            out.push(0);
        }
        out[depth + 1] += v.len();
        for (_, x) in v.object_iter() {
            levels(x, depth + 1, out);
        }
    } else if v.is_array() {
        for x in v.array_iter() {
            levels(x, depth + 1, out);
        }
    }
}

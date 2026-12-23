//! Where a schema's references go, for two uses: leaving out schemas that
//! may loop without consuming the instance (draft 2020-12 core, 9.4.1, and
//! the same words in the older drafts: such a schema's behaviour is
//! undefined, and the two sides differ on it by design), and following
//! references while an instance is made to fit a schema.

use super::json::J;
use super::Dr;
use json_schema_check::uri;
use std::collections::{HashMap, HashSet};

pub struct Refs<'a> {
    pub draft: Dr,
    /// The schemas followed for the instance being made (`gen::fit`).
    pub steps: usize,
    /// Whether a resource gives two schemas one anchor.
    pub twice: bool,
    /// Whether two schemas have one URI.
    pub same_uri: bool,
    /// Each absolute URI, with an anchor's fragment or none, and its schema.
    at: HashMap<String, &'a J>,
    /// Each schema object's base URI, by its address.
    base: HashMap<usize, String>,
    /// The schemas a dynamic reference of a name may go to ("" for
    /// `$recursiveAnchor`).
    dynamic: HashMap<String, Vec<&'a J>>,
}

fn addr(j: &J) -> usize {
    j as *const J as usize
}

/// The keywords that hold subschemas: one, a list, or a map of them; and
/// whether they apply to the same instance.
const ONE: &[(&str, bool)] = &[
    ("not", true),
    ("if", true),
    ("then", true),
    ("else", true),
    ("items", false),
    ("additionalItems", false),
    ("contains", false),
    ("additionalProperties", false),
    ("propertyNames", false),
    ("unevaluatedItems", false),
    ("unevaluatedProperties", false),
];
const LIST: &[(&str, bool)] = &[
    ("allOf", true),
    ("anyOf", true),
    ("oneOf", true),
    ("items", false),
    ("prefixItems", false),
];
const MAP: &[(&str, bool)] = &[
    ("dependentSchemas", true),
    ("dependencies", true),
    ("properties", false),
    ("patternProperties", false),
    ("$defs", false),
    ("definitions", false),
];

/// A schema's subschemas, each with whether it applies in place.
pub fn subs(s: &J) -> Vec<(&J, bool)> {
    let mut v = Vec::new();
    for (k, here) in ONE {
        if let Some(x @ (J::Obj(_) | J::Bool(_))) = s.get(k) {
            v.push((x, *here));
        }
    }
    for (k, here) in LIST {
        if let Some(J::Arr(l)) = s.get(k) {
            v.extend(l.iter().map(|x| (x, *here)));
        }
    }
    for (k, here) in MAP {
        if let Some(J::Obj(m)) = s.get(k) {
            v.extend(m.iter().map(|(_, x)| (x, *here)));
        }
    }
    v
}

impl<'a> Refs<'a> {
    pub fn new(docs: &'a [(String, J)], draft: Dr) -> Refs<'a> {
        let mut r = Refs {
            draft,
            steps: 0,
            twice: false,
            same_uri: false,
            at: HashMap::new(),
            base: HashMap::new(),
            dynamic: HashMap::new(),
        };
        for (u, d) in docs {
            r.at.insert(u.clone(), d);
            r.walk(d, u.clone());
        }
        r
    }

    fn walk(&mut self, s: &'a J, mut base: String) {
        let ref_alone = self.draft == Dr::D7 && s.get("$ref").is_some();
        if let Some(id) = s.get("$id").and_then(J::str) {
            if !ref_alone {
                if let (true, Some(f)) = (self.draft == Dr::D7, id.strip_prefix('#')) {
                    if !f.is_empty() {
                        self.twice |= self.at.insert(format!("{base}#{f}"), s).is_some();
                    }
                } else {
                    base = uri::resolve(&base, id).trim_end_matches('#').to_string();
                    let was = self.at.insert(base.clone(), s);
                    self.same_uri |= was.is_some_and(|x| addr(x) != addr(s));
                }
            }
        }
        for k in ["$anchor", "$dynamicAnchor"] {
            if let Some(a) = s.get(k).and_then(J::str) {
                let was = self.at.insert(format!("{base}#{a}"), s);
                self.twice |= was.is_some_and(|x| addr(x) != addr(s));
                if k == "$dynamicAnchor" {
                    self.dynamic.entry(a.to_string()).or_default().push(s);
                }
            }
        }
        if s.get("$recursiveAnchor") == Some(&J::Bool(true)) {
            self.dynamic.entry(String::new()).or_default().push(s);
        }
        self.base.insert(addr(s), base.clone());
        for (x, _) in subs(s) {
            self.walk(x, base.clone());
        }
    }

    /// The schema `reference` names from the schema `from`.
    pub fn find(&mut self, from: &J, reference: &str) -> Option<&'a J> {
        let base = self.base.get(&addr(from))?.clone();
        let full = uri::resolve(&base, reference);
        let (u, frag) = full.split_once('#').unwrap_or((&full, ""));
        if !frag.starts_with('/') {
            return self
                .at
                .get(if frag.is_empty() { u } else { full.as_str() })
                .copied();
        }
        let mut j = *self.at.get(u)?;
        let mut b = u.to_string();
        for raw in frag[1..].split('/') {
            let t = percent(raw).replace("~1", "/").replace("~0", "~");
            j = match j {
                J::Obj(_) => j.get(&t)?,
                J::Arr(v) => v.get(t.parse::<usize>().ok()?)?,
                _ => return None,
            };
            if let Some(x) = self.base.get(&addr(j)) {
                b = x.clone();
            }
        }
        self.base.entry(addr(j)).or_insert(b);
        Some(j)
    }

    /// The schemas that may be applied to the instance `s` is applied to.
    pub fn in_place(&mut self, s: &'a J) -> Vec<&'a J> {
        let mut v = Vec::new();
        if let Some(t) = s.get("$ref").and_then(J::str) {
            v.extend(self.find(s, t));
            if self.draft == Dr::D7 {
                return v;
            }
        }
        if let Some(t) = s.get("$dynamicRef").and_then(J::str) {
            v.extend(self.find(s, t));
            let name = t.rsplit_once('#').map_or("", |x| x.1);
            v.extend(self.dynamic.get(name).into_iter().flatten().copied());
        }
        if let Some(t) = s.get("$recursiveRef").and_then(J::str) {
            v.extend(self.find(s, t));
            v.extend(self.dynamic.get("").into_iter().flatten().copied());
        }
        v.extend(subs(s).into_iter().filter(|x| x.1).map(|x| x.0));
        v
    }

    /// Whether a schema may be applied again to the instance it is being
    /// applied to.
    pub fn loops(&mut self, docs: &'a [(String, J)]) -> bool {
        let mut all: Vec<&J> = docs.iter().map(|(_, d)| d).collect();
        let mut i = 0;
        let mut seen: HashSet<usize> = all.iter().map(|x| addr(x)).collect();
        while i < all.len() {
            let s = all[i];
            i += 1;
            let mut next: Vec<&'a J> = subs(s).into_iter().map(|x| x.0).collect();
            next.extend(self.in_place(s));
            for x in next {
                if seen.insert(addr(x)) {
                    all.push(x);
                }
            }
        }
        // 1: on the path; 2: done.
        let mut state: HashMap<usize, u8> = HashMap::new();
        for s in all {
            if self.cycle(s, &mut state, 0) {
                return true;
            }
        }
        false
    }

    fn cycle(&mut self, s: &'a J, state: &mut HashMap<usize, u8>, depth: usize) -> bool {
        match state.get(&addr(s)) {
            Some(1) => return true,
            Some(_) => return false,
            None => {}
        }
        if depth > 2000 {
            return true;
        }
        state.insert(addr(s), 1);
        for x in self.in_place(s) {
            if self.cycle(x, state, depth + 1) {
                return true;
            }
        }
        state.insert(addr(s), 2);
        false
    }
}

fn percent(s: &str) -> String {
    let b = s.as_bytes();
    let mut o = Vec::new();
    let mut i = 0;
    while i < b.len() {
        match (b[i], s.get(i + 1..i + 3)) {
            (b'%', Some(h)) if u8::from_str_radix(h, 16).is_ok() => {
                o.push(u8::from_str_radix(h, 16).unwrap());
                i += 3;
            }
            (c, _) => {
                o.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&o).into_owned()
}

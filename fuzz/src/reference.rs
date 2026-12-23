//! A slow validator with no depth bound, written from the specification's text
//! for a part of the language: every assertion, every applicator,
//! `unevaluated*` with what it needs to know, and `$ref` within the document. A schema with anything else
//! that changes a verdict (`$id`, the dynamic references, a reference
//! elsewhere) is not read ([`Reference::read`] gives `None`).
//!
//! It reads the schema's JSON itself, compares numbers and values by
//! [`crate::number`], matches patterns by es-regex, and shares nothing with
//! the validator but smalti-json's reader and es-regex.
//!
//! **Without a bound.** Each subschema is asked of each value once and the
//! answer kept, so a deep instance takes time linear in its depth, and a
//! schema that is exponential for the validator is not for this. A subschema
//! asked of a value while that very question is open is a loop, which the
//! specification leaves undefined: the answer there is "unknown", and what is
//! built on it is unknown unless the rest decides it (`anyOf` with another
//! branch that holds). A definite answer never depends on the loop's.

use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

use json_schema_check::pointer;
use json_schema_check::registry::{DRAFT_7, DRAFT_2019_09, DRAFT_2020_12};
use smalti_json::{Value, ValueType};

use crate::case::BASE;
use crate::number::{Exact, Plain};

/// Questions asked before giving up.
const FUEL: usize = 400_000;

/// What the reference says of one instance.
#[derive(Clone, Copy, Debug)]
pub struct Answer {
    /// The verdict, `None` where a loop leaves it undefined.
    pub valid: Option<bool>,
    /// The most subschema evaluations nested in one another, counted as the
    /// validator counts them (a `$ref` and its target are two);
    /// `usize::MAX` where there is a loop.
    pub height: usize,
}

/// A count or a bound of one.
type Count = Option<Exact>;

#[derive(Default)]
struct Sub {
    fixed: Option<bool>,
    types: Option<Vec<String>>,
    consts: Vec<Vec<Plain>>,
    /// Which bound (0 maximum, 1 exclusiveMaximum, 2 minimum, 3
    /// exclusiveMinimum) and its value.
    bounds: Vec<(u8, Exact)>,
    multiple: Option<Exact>,
    min_length: Count,
    max_length: Count,
    min_items: Count,
    max_items: Count,
    min_properties: Count,
    max_properties: Count,
    pattern: Option<es_regex::Regex>,
    unique: bool,
    required: Vec<String>,
    needs: Vec<(String, Vec<String>)>,
    all: Vec<usize>,
    any: Vec<usize>,
    one: Vec<usize>,
    not: Option<usize>,
    cond: Option<(usize, Option<usize>, Option<usize>)>,
    dependents: Vec<(String, usize)>,
    prefix: Vec<usize>,
    items: Option<usize>,
    contains: Option<usize>,
    min_contains: Count,
    max_contains: Count,
    properties: Vec<(String, usize)>,
    patterns: Vec<(es_regex::Regex, usize)>,
    additional: Option<usize>,
    names: Option<usize>,
    /// `unevaluatedItems` and `unevaluatedProperties`.
    rest_items: Option<usize>,
    rest_members: Option<usize>,
    /// `contains` evaluates the items it holds for (2020-12 alone).
    contains_marks: bool,
}

pub struct Reference {
    subs: Vec<Sub>,
}

#[derive(Clone, Copy, PartialEq)]
enum Draft {
    D7,
    D2019,
    D2020,
}

struct Reader<'a> {
    root: Value<'a>,
    draft: Draft,
    ids: HashMap<String, usize>,
    queue: Vec<(usize, String)>,
    subs: Vec<Sub>,
}

impl Reference {
    /// The schema `root` (parsed with its number literals kept), read as
    /// `dialect` if it names none; `None` if it holds what this does not
    /// know. The schema is one the validator compiles.
    pub fn read(root: Value<'_>, dialect: &str) -> Option<Reference> {
        let named = root.get("$schema").as_str().unwrap_or(dialect);
        let draft = match named.trim_end_matches('#') {
            DRAFT_2020_12 => Draft::D2020,
            DRAFT_2019_09 => Draft::D2019,
            DRAFT_7 => Draft::D7,
            _ => return None,
        };
        let mut r = Reader {
            root,
            draft,
            ids: HashMap::new(),
            queue: Vec::new(),
            subs: Vec::new(),
        };
        r.sub(String::new());
        while let Some((id, ptr)) = r.queue.pop() {
            r.subs[id] = r.one(&ptr)?;
        }
        Some(Reference { subs: r.subs })
    }

    /// The answer for `v` (parsed with its literals kept), or `None` if it
    /// takes too long or a number's exponent is past [`Exact::read`].
    pub fn ask(&self, v: Value<'_>) -> Option<Answer> {
        let mut a = Asked {
            subs: &self.subs,
            items: Vec::new(),
            kept: HashMap::new(),
            fuel: FUEL,
        };
        let root = a.add(v)?;
        let got = a.ask(0, root)?;
        Some(Answer {
            valid: got.held,
            height: got.height,
        })
    }
}

impl Reader<'_> {
    fn sub(&mut self, ptr: String) -> usize {
        if let Some(&id) = self.ids.get(&ptr) {
            return id;
        }
        let id = self.subs.len();
        self.subs.push(Sub::default());
        self.ids.insert(ptr.clone(), id);
        self.queue.push((id, ptr));
        id
    }

    fn below(&mut self, ptr: &str, tokens: &[&str]) -> usize {
        let mut p = ptr.to_string();
        for t in tokens {
            pointer::push_token(&mut p, t);
        }
        self.sub(p)
    }

    fn one(&mut self, ptr: &str) -> Option<Sub> {
        let v = pointer::follow(self.root, &pointer::parse(ptr)?);
        let mut s = Sub::default();
        if let Some(b) = v.as_bool() {
            s.fixed = Some(b);
            return Some(s);
        }
        if !v.is_object() {
            return None;
        }
        let (d7, d2020) = (self.draft == Draft::D7, self.draft == Draft::D2020);
        let changes = ["$id", "$dynamicRef", "$recursiveRef"];
        if changes.iter().any(|k| v.get(k).exists()) || !ptr.is_empty() && v.get("$schema").exists()
        {
            return None;
        }
        if let Some(r) = v.get("$ref").as_str() {
            let p = r.strip_prefix(BASE).unwrap_or(r).strip_prefix('#')?;
            if p.contains('%') || !p.is_empty() && !p.starts_with('/') {
                return None;
            }
            // In its one spelling, so that a place has one name.
            let p = pointer::render(&pointer::parse(p)?);
            let to = self.sub(p);
            s.all.push(to);
            if d7 {
                return Some(s);
            }
        }
        let t = v.get("type");
        if let Some(t) = t.as_str() {
            s.types = Some(vec![t.to_string()]);
        } else if t.is_array() {
            let names = t.array_iter().filter_map(|t| t.as_str());
            s.types = Some(names.map(str::to_string).collect());
        }
        if v.get("const").exists() {
            s.consts.push(vec![Plain::read(v.get("const"))?]);
        }
        if v.get("enum").exists() {
            let all = v.get("enum").array_iter().map(Plain::read);
            s.consts.push(all.collect::<Option<_>>()?);
        }
        let number = |k: &str| -> Option<Count> {
            match v.get(k) {
                n if n.exists() => Some(Some(Exact::read(n.as_number_text()?)?)),
                _ => Some(None),
            }
        };
        let kinds = ["maximum", "exclusiveMaximum", "minimum", "exclusiveMinimum"];
        for (i, k) in kinds.iter().enumerate() {
            s.bounds.extend(number(k)?.map(|n| (i as u8, n)));
        }
        s.multiple = number("multipleOf")?;
        // A longer divisor could go unanswered ([`Exact::is_multiple_of`]).
        if s.multiple.as_ref().is_some_and(|d| d.digits.len() > 700) {
            return None;
        }
        s.min_length = number("minLength")?;
        s.max_length = number("maxLength")?;
        s.min_items = number("minItems")?;
        s.max_items = number("maxItems")?;
        s.min_properties = number("minProperties")?;
        s.max_properties = number("maxProperties")?;
        if let Some(p) = v.get("pattern").as_str() {
            s.pattern = Some(es_regex::Regex::new(p).ok()?);
        }
        s.unique = v.get("uniqueItems").as_bool() == Some(true);
        let names = |a: Value<'_>| -> Vec<String> {
            a.array_iter()
                .filter_map(|n| n.as_str())
                .map(str::to_string)
                .collect()
        };
        s.required = names(v.get("required"));
        if !d7 {
            for (k, a) in v.get("dependentRequired").object_iter() {
                s.needs.push((k.to_string(), names(a)));
            }
        }
        for (k, n) in [("allOf", 0), ("anyOf", 1), ("oneOf", 2)] {
            for i in 0..v.get(k).len() {
                let to = self.below(ptr, &[k, &i.to_string()]);
                [&mut s.all, &mut s.any, &mut s.one][n].push(to);
            }
        }
        let mut single = |k: &str| v.get(k).exists().then(|| self.below(ptr, &[k]));
        s.not = single("not");
        if let Some(cond) = single("if") {
            s.cond = Some((cond, single("then"), single("else")));
        }
        s.contains = single("contains");
        s.additional = single("additionalProperties");
        s.names = single("propertyNames");
        if !d2020 && v.get("items").is_array() {
            s.items = single("additionalItems");
        } else {
            s.items = single("items");
        }
        if !d7 {
            s.rest_items = single("unevaluatedItems");
            s.rest_members = single("unevaluatedProperties");
        }
        s.contains_marks = d2020;
        if !d7 {
            s.min_contains = number("minContains")?;
            s.max_contains = number("maxContains")?;
        }
        let prefix = if d2020 { "prefixItems" } else { "items" };
        if v.get(prefix).is_array() {
            for i in 0..v.get(prefix).len() {
                s.prefix.push(self.below(ptr, &[prefix, &i.to_string()]));
            }
        }
        for (k, _) in v.get("properties").object_iter() {
            let to = self.below(ptr, &["properties", k]);
            s.properties.push((k.to_string(), to));
        }
        for (k, _) in v.get("patternProperties").object_iter() {
            let to = self.below(ptr, &["patternProperties", k]);
            s.patterns.push((es_regex::Regex::new(k).ok()?, to));
        }
        let deps = if d7 {
            "dependencies"
        } else {
            "dependentSchemas"
        };
        for (k, x) in v.get(deps).object_iter() {
            if d7 && x.is_array() {
                s.needs.push((k.to_string(), names(x)));
            } else {
                let to = self.below(ptr, &[deps, k]);
                s.dependents.push((k.to_string(), to));
            }
        }
        Some(s)
    }
}

/// One of the instance's values, or a member's name as a value.
struct Item {
    plain: Plain,
    items: Vec<usize>,
    /// Name, the name as a value, the member's value.
    members: Vec<(String, usize, usize)>,
}

type Verdict = Option<bool>;

/// What a subschema says of a value.
#[derive(Clone)]
struct Got {
    held: Verdict,
    height: usize,
    /// The places of the items or members evaluated, for `unevaluated*`, if
    /// it held.
    seen: Rc<BTreeSet<usize>>,
    /// What was evaluated hangs on an unknown answer.
    open: bool,
}

/// What the subschemas at one value have evaluated of it so far.
#[derive(Default)]
struct Marks {
    height: usize,
    seen: BTreeSet<usize>,
    open: bool,
}

impl Marks {
    /// A subschema of the same value: what it evaluated counts if it held.
    fn stay(&mut self, g: &Got) -> Verdict {
        self.height = self.height.max(g.height);
        match g.held {
            Some(true) => {
                self.seen.extend(g.seen.iter());
                self.open |= g.open;
            }
            Some(false) => {}
            None => self.open = true,
        }
        g.held
    }

    /// One of a value below, or denied.
    fn down(&mut self, g: &Got) -> Verdict {
        self.height = self.height.max(g.height);
        g.held
    }
}

struct Asked<'s> {
    subs: &'s [Sub],
    items: Vec<Item>,
    /// `None` while the question is open.
    kept: HashMap<(usize, usize), Option<Got>>,
    fuel: usize,
}

fn both(a: Verdict, b: Verdict) -> Verdict {
    match (a, b) {
        (Some(false), _) | (_, Some(false)) => Some(false),
        (Some(true), Some(true)) => Some(true),
        _ => None,
    }
}

fn within(n: usize, least: &Count, most: &Count) -> bool {
    let n = Exact::read(&n.to_string()).expect("a count");
    least.as_ref().is_none_or(|m| n.order(m).is_ge())
        && most.as_ref().is_none_or(|m| n.order(m).is_le())
}

impl Asked<'_> {
    fn add(&mut self, v: Value<'_>) -> Option<usize> {
        let mut item = Item {
            // A container's own value is read where it is compared.
            plain: match v.value_type() {
                ValueType::Array => Plain::Array(Vec::new()),
                ValueType::Object => Plain::Object(Default::default()),
                _ => Plain::read(v)?,
            },
            items: Vec::new(),
            members: Vec::new(),
        };
        for x in v.array_iter() {
            item.items.push(self.add(x)?);
        }
        for (k, x) in v.object_iter() {
            self.items.push(Item {
                plain: Plain::String(k.to_string()),
                items: Vec::new(),
                members: Vec::new(),
            });
            let name = self.items.len() - 1;
            let x = self.add(x)?;
            item.members.push((k.to_string(), name, x));
        }
        self.items.push(item);
        Some(self.items.len() - 1)
    }

    /// The item is the constant.
    fn equal(&self, i: usize, c: &Plain) -> bool {
        let item = &self.items[i];
        match (&item.plain, c) {
            (Plain::Array(_), Plain::Array(cs)) => {
                item.items.len() == cs.len()
                    && item.items.iter().zip(cs).all(|(&i, c)| self.equal(i, c))
            }
            (Plain::Object(_), Plain::Object(cs)) => {
                item.members.len() == cs.len()
                    && item
                        .members
                        .iter()
                        .all(|(k, _, i)| cs.get(k).is_some_and(|c| self.equal(*i, c)))
            }
            (a, b) => a == b,
        }
    }

    fn whole(&self, i: usize) -> Plain {
        let item = &self.items[i];
        match &item.plain {
            Plain::Array(_) => Plain::Array(item.items.iter().map(|&i| self.whole(i)).collect()),
            Plain::Object(_) => Plain::Object(
                item.members
                    .iter()
                    .map(|(k, _, i)| (k.clone(), self.whole(*i)))
                    .collect(),
            ),
            p => p.clone(),
        }
    }

    /// The subschema `s` on the item `i`; `None` out of fuel.
    fn ask(&mut self, s: usize, i: usize) -> Option<Got> {
        match self.kept.get(&(s, i)) {
            Some(Some(known)) => return Some(known.clone()),
            Some(None) => {
                return Some(Got {
                    held: None,
                    height: usize::MAX,
                    seen: Rc::default(),
                    open: true,
                });
            }
            None => {}
        }
        self.fuel = self.fuel.checked_sub(1)?;
        self.kept.insert((s, i), None);
        let got = self.evaluate(s, i)?;
        // An unknown answer may owe itself to a question that is open now and
        // decided later: asked again then.
        if got.held.is_some() && !(got.held == Some(true) && got.open) {
            self.kept.insert((s, i), Some(got.clone()));
        } else {
            self.kept.remove(&(s, i));
        }
        Some(got)
    }

    fn evaluate(&mut self, s: usize, i: usize) -> Option<Got> {
        let sub = &self.subs[s];
        let mut m = Marks::default();
        let held = match sub.fixed {
            Some(b) => Some(b),
            None => self.keywords(sub, i, &mut m)?,
        };
        Some(Got {
            held,
            height: m.height.saturating_add(1),
            seen: Rc::new(m.seen),
            open: m.open,
        })
    }

    fn keywords(&mut self, sub: &Sub, i: usize, m: &mut Marks) -> Option<Verdict> {
        let mut held = Some(self.asserts(sub, i));
        for &t in &sub.all {
            held = both(held, m.stay(&self.ask(t, i)?));
        }
        if !sub.any.is_empty() {
            let (mut yes, mut open) = (false, false);
            for &t in &sub.any {
                match m.stay(&self.ask(t, i)?) {
                    Some(b) => yes |= b,
                    None => open = true,
                }
            }
            held = both(held, (yes || !open).then_some(yes));
        }
        if !sub.one.is_empty() {
            let (mut yes, mut open) = (0, 0);
            for &t in &sub.one {
                match m.stay(&self.ask(t, i)?) {
                    Some(b) => yes += usize::from(b),
                    None => open += 1,
                }
            }
            let one = match (yes, open) {
                (2.., _) => Some(false),
                (n, 0) => Some(n == 1),
                _ => None,
            };
            held = both(held, one);
        }
        if let Some(t) = sub.not {
            held = both(held, m.down(&self.ask(t, i)?).map(|b| !b));
        }
        if let Some((cond, then, els)) = sub.cond {
            let c = m.stay(&self.ask(cond, i)?);
            // Only the branch taken; both where that is unknown.
            let mut branch = |me: &mut Self, t: Option<usize>, taken: bool| match t {
                Some(t) if taken => Some(m.stay(&me.ask(t, i)?)),
                _ => Some(Some(true)),
            };
            let t = branch(self, then, c != Some(false))?;
            let e = branch(self, els, c != Some(true))?;
            let taken = match c {
                Some(true) => t,
                Some(false) => e,
                None if t == e => t,
                None => None,
            };
            held = both(held, taken);
        }
        let members = self.items[i].members.clone();
        for (k, t) in &sub.dependents {
            if members.iter().any(|(n, _, _)| n == k) {
                held = both(held, m.stay(&self.ask(*t, i)?));
            }
        }
        let items = self.items[i].items.clone();
        for (j, &x) in items.iter().enumerate() {
            if let Some(t) = sub.prefix.get(j).copied().or(sub.items) {
                held = both(held, m.down(&self.ask(t, x)?));
                m.seen.insert(j);
            }
        }
        if let Some(t) = sub.contains
            && matches!(self.items[i].plain, Plain::Array(_))
        {
            let (mut yes, mut open) = (0, 0);
            for (j, &x) in items.iter().enumerate() {
                match m.down(&self.ask(t, x)?) {
                    Some(true) => {
                        yes += 1;
                        if sub.contains_marks {
                            m.seen.insert(j);
                        }
                    }
                    Some(false) => {}
                    None => {
                        open += 1;
                        m.open |= sub.contains_marks;
                    }
                }
            }
            let least = sub.min_contains.clone().or(Exact::read("1"));
            let holds = |n| within(n, &least, &sub.max_contains);
            let first = holds(yes);
            let same = (yes..=yes + open).all(|n| holds(n) == first);
            held = both(held, same.then_some(first));
        }
        for (j, (k, name, x)) in members.iter().enumerate() {
            let named = sub.properties.iter().filter(|(n, _)| n == k);
            let matched = sub.patterns.iter().filter(|(p, _)| p.is_match(k));
            let mut own: Vec<usize> = named.map(|p| p.1).chain(matched.map(|p| p.1)).collect();
            if own.is_empty() {
                own.extend(sub.additional);
            }
            for t in own {
                held = both(held, m.down(&self.ask(t, *x)?));
                m.seen.insert(j);
            }
            if let Some(t) = sub.names {
                held = both(held, m.down(&self.ask(t, *name)?));
            }
        }
        // Last, by what everything beside them evaluated.
        let below = items.into_iter().map(|x| (sub.rest_items, x));
        let below = below.chain(members.iter().map(|x| (sub.rest_members, x.2)));
        for (j, (t, x)) in below.enumerate() {
            let Some(t) = t else { continue };
            if !m.seen.contains(&j) {
                let rest = m.down(&self.ask(t, x)?);
                // Perhaps evaluated, perhaps not: only success is sure.
                let open = m.open && rest != Some(true);
                held = both(held, if open { None } else { rest });
            }
        }
        if sub.rest_items.is_some() && !self.items[i].items.is_empty()
            || sub.rest_members.is_some() && !members.is_empty()
        {
            m.seen
                .extend(0..self.items[i].items.len().max(members.len()));
            m.open = false;
        }
        Some(held)
    }

    /// The assertions that ask no subschema.
    fn asserts(&self, s: &Sub, i: usize) -> bool {
        let item = &self.items[i];
        let kind = |t: &String| {
            matches!(
                (t.as_str(), &item.plain),
                ("null", Plain::Null)
                    | ("boolean", Plain::Bool(_))
                    | ("number", Plain::Number(_))
                    | ("string", Plain::String(_))
                    | ("array", Plain::Array(_))
                    | ("object", Plain::Object(_))
            ) || t == "integer" && matches!(&item.plain, Plain::Number(n) if n.is_integer())
        };
        if s.types.as_ref().is_some_and(|ts| !ts.iter().any(kind)) {
            return false;
        }
        if !s
            .consts
            .iter()
            .all(|cs| cs.iter().any(|c| self.equal(i, c)))
        {
            return false;
        }
        match &item.plain {
            Plain::Number(n) => {
                s.bounds.iter().all(|(which, b)| {
                    let o = n.order(b);
                    match which {
                        0 => o.is_le(),
                        1 => o.is_lt(),
                        2 => o.is_ge(),
                        _ => o.is_gt(),
                    }
                }) && s
                    .multiple
                    .as_ref()
                    .is_none_or(|d| n.is_multiple_of(d).expect("a short divisor"))
            }
            Plain::String(t) => {
                within(t.chars().count(), &s.min_length, &s.max_length)
                    && s.pattern.as_ref().is_none_or(|p| p.is_match(t))
            }
            Plain::Array(_) => {
                within(item.items.len(), &s.min_items, &s.max_items) && {
                    let all: Vec<Plain> = match s.unique {
                        true => item.items.iter().map(|&i| self.whole(i)).collect(),
                        false => Vec::new(),
                    };
                    (0..all.len()).all(|i| !all[..i].contains(&all[i]))
                }
            }
            Plain::Object(_) => {
                let there = |k: &String| item.members.iter().any(|(n, _, _)| n == k);
                within(item.members.len(), &s.min_properties, &s.max_properties)
                    && s.required.iter().all(there)
                    && s.needs
                        .iter()
                        .all(|(k, ns)| !there(k) || ns.iter().all(there))
            }
            _ => true,
        }
    }
}

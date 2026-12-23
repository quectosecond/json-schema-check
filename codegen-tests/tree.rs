//! An evaluator of the tree the generator prints (`src/codegen/tree.rs`,
//! `CODEGEN.md`, "Deciding and printing"): the differential's third side
//! (`tests/diff.rs`). Where generated code and the runtime differ, it says
//! which half of the generator is at fault: deciding, if the tree differs
//! from the runtime as well, or printing, if it does not.
//!
//! It reads each node as `tree.rs` documents it, the choices included (a
//! switch's bytes, the tests of an `i64`, what is counted and what is kept),
//! and shares no code with the support module but what that takes from the
//! runtime as it is (comparing numbers and values, patterns): a fault of the
//! support module is printing's. Where code hands over to the runtime
//! near the depth bound, so does this.
//!
//! Test code: it is slow and panics on a tree that makes no sense (a name of
//! nothing, a depth where none is at hand), which the differential reports.

use std::collections::{HashMap, HashSet};

use json_schema_check::codegen::rt::{self, Document, Num, Pattern, Value, ValueType, tree::*};
use json_schema_check::num;
use json_schema_check::registry::{parse_options, parse_with};
use json_schema_check::schema::types;

/// A tree ready to evaluate.
pub struct Tree {
    m: Module,
    funcs: HashMap<Name, usize>,
    numbers: Vec<Num<'static>>,
    patterns: Vec<Pattern>,
    constants: Vec<Document>,
}

/// The items and members evaluated.
#[derive(Default)]
struct Marks {
    items: HashSet<usize>,
    members: HashSet<usize>,
}

impl Marks {
    fn merge(&mut self, o: Marks) {
        self.items.extend(o.items);
        self.members.extend(o.members);
    }
}

/// Whether something holds; `None` where code hands over to the runtime.
type Held = Option<bool>;

/// The depth at hand in a function that takes it.
type Depth = Option<u32>;

impl Tree {
    pub fn new(m: Module) -> Tree {
        let parse = |s: &String| {
            let o = parse_options().keep_number_text(true);
            parse_with(s.as_bytes(), &o).unwrap()
        };
        Tree {
            funcs: m
                .funcs
                .iter()
                .enumerate()
                .map(|(k, f)| (f.name, k))
                .collect(),
            numbers: m
                .numbers
                .iter()
                .map(|n| match n {
                    Const::Int(i) => Num::Int(*i),
                    Const::Float(f) => Num::Float(f64::from_bits(*f)),
                    Const::Literal(f, t) => Num::Lit(f64::from_bits(*f), t.clone().into()),
                })
                .collect(),
            patterns: m
                .patterns
                .iter()
                .map(|s| Pattern::compile(s).unwrap())
                .collect(),
            constants: m.constants.iter().map(parse).collect(),
            m,
        }
    }

    /// The verdict, or `None` where it is left to the runtime.
    pub fn is_valid(&self, v: Value<'_>) -> Held {
        self.used(&self.m.entry, v, Some(0), &mut Marks::default())
    }

    fn fixed(&self, k: u32) -> &Static {
        let (_, s) = self
            .m
            .statics
            .iter()
            .find(|(n, _)| *n == k)
            .expect("a static");
        s
    }

    fn used(&self, u: &Use, v: Value<'_>, d: Depth, rec: &mut Marks) -> Held {
        let c = match u {
            Use::Const(b) => return Some(*b),
            Use::Test(bits) => return Some(has_type(*bits, v)),
            Use::Call(c) => c,
        };
        let Code::Value(f) = &self.m.funcs[self.funcs[&c.f]].code else {
            panic!("a subschema's use calls a subschema's function");
        };
        assert_eq!(
            c.deeper.is_some(),
            f.depth,
            "the depth is passed where it is taken"
        );
        assert_eq!(
            c.record,
            matches!(f.record, Record::Given | Record::Added),
            "the record is passed where it is taken"
        );
        let mut d = c.deeper.as_ref().map(|terms| {
            let d = d.expect("the caller has the depth");
            d + terms.iter().sum::<u32>()
        });
        if let Some(h) = f.check
            && d.expect("a check reads the depth") + h >= self.m.limit
        {
            return None;
        }
        d = d.map(|d| d + 1);
        if f.lead.is_some_and(|bits| !has_type(bits, v)) {
            return Some(false);
        }
        match f.record {
            Record::No | Record::Given => self.nodes(&f.nodes, v, d, rec),
            Record::Own | Record::Added => {
                let mut own = Marks::default();
                let held = self.nodes(&f.nodes, v, d, &mut own)?;
                if held && f.record == Record::Added {
                    rec.merge(own);
                }
                Some(held)
            }
        }
    }

    /// A subschema of another value, or whose record is not kept.
    fn alone(&self, u: &Use, v: Value<'_>, d: Depth) -> Held {
        assert!(!u.records(), "no record is at hand");
        self.used(u, v, d, &mut Marks::default())
    }

    fn nodes(&self, nodes: &[Node], v: Value<'_>, d: Depth, rec: &mut Marks) -> Held {
        for n in nodes {
            if !self.node(n, v, d, rec)? {
                return Some(false);
            }
        }
        Some(true)
    }

    fn node(&self, n: &Node, v: Value<'_>, d: Depth, rec: &mut Marks) -> Held {
        match n {
            Node::Holds(u) => self.used(u, v, d, rec),
            Node::Not(u) => self.alone(u, v, d).map(|held| !held),
            Node::Equal(e) => Some(self.equal(e, v)),
            Node::Number(n) => Some(self.number(n, v)),
            Node::Text(t) => Some(self.text(t, v.as_str().unwrap())),
            Node::Count(rel, m) => Some(compares(*rel, (v.len() as u64).cmp(m))),
            Node::Unique => {
                let items: Vec<_> = v.array_iter().collect();
                let twice = |i: usize| items[..i].iter().any(|&x| rt::equal(x, items[i]));
                Some(!(0..items.len()).any(twice))
            }
            Node::Of(o) => self.of(o, v, d, rec),
            Node::If(i) => {
                let held = match &i.cond {
                    Cond::Use(u) => {
                        let mut own = Marks::default();
                        let held = self.used(u, v, d, &mut own)?;
                        if held {
                            rec.merge(own);
                        }
                        held
                    }
                    Cond::Tagged { tag, out, holds } => {
                        !self.ruled_out(out, v, tag)
                            && match holds {
                                Some(u) => self.alone(u, v, d)?,
                                None => true,
                            }
                    }
                };
                self.used(if held { &i.then } else { &i.els }, v, d, rec)
            }
            Node::Elements(e) => self.elements(e, v, d, rec),
            Node::Members(m) => self.members(m, v, d, rec),
            Node::Walk(w) => {
                let Static::Walked(m) = self.fixed(w.members) else {
                    panic!("a walk reads a member table");
                };
                if w.least.is_some_and(|n| v.len() < n) {
                    return Some(false);
                }
                let mut seen = HashSet::new();
                for (key, val) in v.object_iter() {
                    let slot = self.find(m.table, key);
                    seen.extend(slot);
                    let code = slot.map_or(&m.rest, |k| &m.codes[k as usize]);
                    if !self.alone(code, val, d.or(Some(0)))? {
                        return Some(false);
                    }
                }
                let bit = |k: u32| m.required[k as usize / 64] >> (k % 64) & 1 != 0;
                let words = m.required.len() as u32;
                Some(!w.required || (0..64 * words).all(|k| !bit(k) || seen.contains(&k)))
            }
            Node::Unevaluated(Entries::Items, u) => {
                for (j, item) in v.array_iter().enumerate() {
                    if !rec.items.contains(&j) && !self.alone(u, item, d)? {
                        return Some(false);
                    }
                }
                rec.items.extend(0..v.len());
                Some(true)
            }
            Node::Unevaluated(Entries::Members, u) => {
                for (j, (_, val)) in v.object_iter().enumerate() {
                    if !rec.members.contains(&j) && !self.alone(u, val, d)? {
                        return Some(false);
                    }
                }
                rec.members.extend(0..v.len());
                Some(true)
            }
            Node::ByType(b) => {
                for (ty, nodes) in &b.arms {
                    let is = match ty {
                        Type::Number => ValueType::Number,
                        Type::String => ValueType::String,
                        Type::Array => ValueType::Array,
                        Type::Object => ValueType::Object,
                    };
                    if (b.known || v.value_type() == is) && !self.nodes(nodes, v, d, rec)? {
                        return Some(false);
                    }
                }
                Some(true)
            }
        }
    }

    fn equal(&self, e: &Equal, v: Value<'_>) -> bool {
        let number =
            |k: u32| Num::of(v).is_some_and(|x| num::cmp(&x, &self.numbers[k as usize]).is_eq());
        let json = |k: u32| rt::equal(v, self.constants[k as usize].root());
        match e {
            Equal::Null => v.is_null(),
            Equal::Bool(b) => v.as_bool() == Some(*b),
            Equal::Str(s) => v.as_str() == Some(s),
            Equal::Int(i, k) => v.as_i64().map_or_else(|| number(*k), |x| x == *i),
            Equal::Number(k) => number(*k),
            Equal::Json(k) => json(*k),
            Equal::OneOf(o) => match v.value_type() {
                ValueType::String => self.slot(&o.strings, v.as_str().unwrap()).is_some(),
                ValueType::Number => match (&o.ints, v.as_i64()) {
                    (Some(ints), Some(i)) => ints.contains(&i),
                    _ => o.numbers.iter().any(|&k| number(k)),
                },
                _ => o.others.iter().any(|&k| json(k)),
            },
        }
    }

    fn number(&self, n: &Number, v: Value<'_>) -> bool {
        let Static::Exact(e) = self.fixed(n.exact) else {
            panic!("a number's function");
        };
        let exact = |x: &Num<'_>| {
            e.bounds
                .iter()
                .all(|&(rel, k)| compares(rel, num::cmp(x, &self.numbers[k as usize])))
                && e.multiple.is_none_or(|(k, d)| match d {
                    // The divisor as prepared, by the exact rule.
                    Divisor::Int(d) => num::is_multiple_of(x, &Num::Int(d)),
                    Divisor::Dec(m, p) => {
                        let text = format!("{m}e{p}");
                        num::is_multiple_of(x, &Num::Lit(text.parse().unwrap(), text.into()))
                    }
                    Divisor::Exact => num::is_multiple_of(x, &self.numbers[k as usize]),
                })
        };
        match (v.as_i64(), &n.ints) {
            (Some(i), Ints::Tests(ts)) => ts.iter().all(|t| match t {
                IntTest::Const(b) => *b,
                IntTest::Bound(rel, b) => compares(*rel, i.cmp(b)),
                IntTest::Multiple(d) => i % d == 0,
            }),
            (Some(i), Ints::Range(lo, hi)) if (i64::from(*lo)..=i64::from(*hi)).contains(&i) => {
                true
            }
            _ => exact(&Num::of(v).unwrap()),
        }
    }

    /// The slot of `key`: one after another, or by the switch, as it is read,
    /// which must give the same.
    fn slot(&self, n: &Names, key: &str) -> Option<u32> {
        let place = n.names.iter().position(|n| n == key).map(|k| k as u32);
        if let Some(s) = n.switch {
            assert_eq!(
                self.switched(s, key),
                place,
                "the switch gives {key:?}'s place"
            );
        }
        place
    }

    fn switched(&self, switch: u32, key: &str) -> Option<u32> {
        let Static::Switch(s) = self.fixed(switch) else {
            panic!("a switch over names");
        };
        let (_, among) = s.lengths.iter().find(|(len, _)| *len == key.len())?;
        let ks = match among {
            Among::Each(ks) => ks,
            Among::Byte { at, bytes } => {
                let b = key.as_bytes()[*at];
                &bytes.iter().find(|(x, _)| *x == b)?.1
            }
        };
        ks.iter().copied().find(|&k| s.names[k as usize] == key)
    }

    fn find(&self, table: u32, key: &str) -> Option<u32> {
        let Static::Table(t) = self.fixed(table) else {
            panic!("a table of names");
        };
        let head = rt::KeyHead::of(key);
        let mut h = (head.hash() >> t.shift) as usize;
        while let Some(i) = t.slots[h].checked_sub(1) {
            // Two names of one head can differ past 16 bytes, which the code
            // compares then.
            let same = t.heads[i as usize] == (head.head, head.tail, head.len);
            let named = t.names[i as usize] == key;
            assert!(
                same == named || same && key.len() > 16,
                "a name and its head"
            );
            if named {
                return Some(i);
            }
            h = (h + 1) & t.mask;
        }
        None
    }

    fn ruled_out(&self, o: &Out, v: Value<'_>, tag: &Option<String>) -> bool {
        let tagged = |t: &TagOut| {
            let name = tag.as_ref().expect("a dispatch with a tag names it");
            match v.object_iter().find(|(k, _)| k == name) {
                _ if !v.is_object() => false,
                None => t.absent,
                Some((_, x)) => t.unless.as_ref().is_some_and(|e| !self.equal(e, x)),
            }
        };
        (o.types != 0 && !has_type(o.types, v)) || o.tag.as_ref().is_some_and(tagged)
    }

    fn of(&self, o: &Of, v: Value<'_>, d: Depth, rec: &mut Marks) -> Held {
        let record = o.entries.iter().any(|e| e.holds.records());
        let mut held = 0;
        for e in &o.entries {
            let out = self.ruled_out(&e.out, v, &o.tag);
            if o.many == Many::All {
                if !out && !self.used(&e.holds, v, d, rec)? {
                    return Some(false);
                }
                continue;
            }
            let mut own = Marks::default();
            if out || !self.used(&e.holds, v, d, &mut own)? {
                continue;
            }
            held += 1;
            match o.many {
                Many::One if held == 2 => return Some(false),
                Many::Any if !record => return Some(true),
                _ => rec.merge(own),
            }
        }
        Some(o.many == Many::All || held > 0)
    }

    fn elements(&self, e: &Elements, v: Value<'_>, d: Depth, rec: &mut Marks) -> Held {
        let mut contained = 0;
        for (j, item) in v.array_iter().enumerate() {
            if let Some(u) = e.prefix.get(j).or(e.rest.as_ref()) {
                if e.marks {
                    rec.items.insert(j);
                }
                if !self.alone(u, item, d)? {
                    return Some(false);
                }
            }
            if let Some(c) = &e.contains
                && !(c.early && contained >= c.least)
                && self.alone(&c.holds, item, d)?
            {
                contained += 1;
                if c.marks {
                    rec.items.insert(j);
                }
            }
        }
        Some(
            e.contains.as_ref().is_none_or(|c| {
                contained >= c.least && c.most.is_none_or(|most| contained <= most)
            }),
        )
    }

    fn members(&self, m: &Members, v: Value<'_>, d: Depth, rec: &mut Marks) -> Held {
        if m.pass.least.is_some_and(|n| v.len() < n) {
            return Some(false);
        }
        let by = m.member.as_ref().map(|p| match p {
            Place::Arms(b) | Place::Within(b) => b,
            Place::Apart(f) => match &self.m.funcs[self.funcs[f]].code {
                Code::Member(f) => {
                    assert_eq!(
                        (f.depth, f.record),
                        (d.is_some(), m.marks),
                        "its parameters"
                    );
                    &f.by
                }
                Code::Value(_) => panic!("a member's function"),
            },
        });
        let mut seen = HashSet::new();
        for (j, (key, val)) in v.object_iter().enumerate() {
            let slot = match m.pass.by_name {
                true => m
                    .names
                    .names
                    .iter()
                    .position(|n| n == key)
                    .map(|k| k as u32),
                false => self.slot(&m.names, key),
            };
            match m.pass.seen {
                Seen::No => {}
                Seen::Word => seen.extend(slot.inspect(|&k| assert!(k < 64, "a bit of the word"))),
                Seen::Set => seen.extend(slot),
            }
            let Some(by) = by else { continue };
            let ask = slot.map_or(&by.rest, |k| by.of(k));
            let matching = ask
                .patterns
                .iter()
                .filter(|(k, _)| self.patterns[*k as usize].is_match(key))
                .map(|(_, u)| u);
            let mut asked: Vec<&Use> = ask.own.iter().chain(matching).collect();
            if asked.is_empty() {
                asked.extend(&ask.other);
            }
            if m.marks && !asked.is_empty() {
                rec.members.insert(j);
            }
            for u in asked {
                if !self.alone(u, val, d)? {
                    return Some(false);
                }
            }
        }
        let there = |k: u32| {
            assert!(m.pass.seen != Seen::No, "the slots there are kept");
            seen.contains(&k)
        };
        let required = match &m.required {
            Required::Word(w) => (0..64).all(|k| w >> k & 1 == 0 || there(k)),
            Required::Each(ks) => ks.iter().all(|&k| there(k)),
        };
        let needed = |(k, ks): &(u32, Vec<u32>)| !there(*k) || ks.iter().all(|&k| there(k));
        if !required || !m.needs.iter().all(needed) {
            return Some(false);
        }
        for (k, u) in &m.dependents {
            if there(*k) && !self.used(u, v, d, rec)? {
                return Some(false);
            }
        }
        match &m.each_name {
            Some(EachName::Value(u)) => {
                for (key, _) in v.object_iter() {
                    let name = format!("[{}]", quoted(key));
                    let name = parse_with(name.as_bytes(), &parse_options()).unwrap();
                    if !self.alone(u, name.root().array_iter().next().unwrap(), d)? {
                        return Some(false);
                    }
                }
            }
            // The name as a string: its length in characters, the pattern,
            // the list of names.
            Some(EachName::Tests(tests)) => {
                let holds = |key: &str, t: &NameTest| match t {
                    NameTest::Text(t) => self.text(t, key),
                    NameTest::In(names) => self.slot(names, key).is_some(),
                };
                if !v
                    .object_iter()
                    .all(|(key, _)| tests.iter().all(|t| holds(key, t)))
                {
                    return Some(false);
                }
            }
            None => {}
        }
        Some(true)
    }

    /// The string `s` passes `t`: its length in characters within the
    /// bounds, the pattern matching it.
    fn text(&self, t: &Text, s: &str) -> bool {
        let n = s.chars().count() as u64;
        t.min.is_none_or(|m| n >= m)
            && t.max.is_none_or(|m| n <= m)
            && t.pattern
                .is_none_or(|k| self.patterns[k as usize].is_match(s))
    }
}

/// `s` as a JSON string.
fn quoted(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if c < ' ' => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out + "\""
}

fn compares(rel: Rel, o: std::cmp::Ordering) -> bool {
    match rel {
        Rel::Le => o.is_le(),
        Rel::Lt => o.is_lt(),
        Rel::Ge => o.is_ge(),
        Rel::Gt => o.is_gt(),
    }
}

fn has_type(bits: u8, v: Value<'_>) -> bool {
    let own = match v.value_type() {
        ValueType::Null => types::NULL,
        ValueType::Bool => types::BOOLEAN,
        ValueType::Object => types::OBJECT,
        ValueType::Array => types::ARRAY,
        ValueType::String => types::STRING,
        _ if Num::of(v).unwrap().is_integer() => types::NUMBER | types::INTEGER,
        _ => types::NUMBER,
    };
    bits & own != 0
}

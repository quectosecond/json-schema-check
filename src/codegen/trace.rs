//! What a piece of the tree prints, worked out from the piece alone: how many
//! lines, and which names, numbers and strings of the tree in which order.
//! No text is read or made.
//!
//! Two things use it. The plan (`plan.rs`) reads a function's lines as its
//! size and its names as its calls, so that no decision reads printed text.
//! And the check of what was printed (`read.rs`) compares the names, numbers
//! and strings here with those it reads in the module. So this and `print.rs`
//! are two accounts of the same forms, kept apart on purpose: a slip in one
//! does not agree with the other, and no module is written.
//!
//! Every function here is `#[inline]` (`super`, "Every function here is
//! `#[inline]`").

use std::borrow::Cow;
use std::fmt;

use super::tree::{
    Among, Ask, BySlot, Code, Cond, Const, Divisor, EachName, Elements, Equal, Func, IntTest, Ints,
    Many, Members, Module, Name, NameTest, Names, Node, Of, Out, Place, Record, Required, Seen,
    Static, Text, Use, Value,
};

/// A name, number or string of the tree as it stands in the module.
#[derive(Clone, PartialEq, Eq)]
pub(crate) enum Atom<'t> {
    /// A function's, a constant's or a part's name.
    Name(Name),
    /// An integer.
    Int(i128),
    /// An `f64`, by its bits.
    Float(u64),
    /// A string of the schema's.
    Str(Cow<'t, str>),
}

impl fmt::Display for Atom<'_> {
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Atom::Int(i) => write!(f, "{i}"),
            Atom::Float(b) => write!(f, "{:?}", f64::from_bits(*b)),
            Atom::Str(s) => {
                let start: String = s.chars().take(60).collect();
                write!(f, "the string {start:?} ({} bytes)", s.len())
            }
            Atom::Name(n) => match n {
                Name::Sub(t, a) => write!(f, "subschema {t}'s function (record: {a})"),
                Name::Own(t, a) => write!(f, "subschema {t}'s body (record: {a})"),
                Name::Member(k) => write!(f, "member function {k}"),
                Name::Number(k) => write!(f, "number {k}"),
                Name::Exact(k) => write!(f, "number function {k}"),
                Name::Switch(k) => write!(f, "name switch {k}"),
                Name::Table(k) => write!(f, "table {k}"),
                Name::Walked(k) => write!(f, "member table {k}"),
                Name::Part(k) => write!(f, "part {k}"),
                Name::This => write!(f, "a function's own name"),
            },
        }
    }
}

/// What a piece of the tree prints.
pub(crate) struct Trace<'t> {
    /// Its lines.
    pub(crate) lines: usize,
    /// Its names, numbers and strings, in order; a form's own (`+= 1`) are
    /// not the tree's and not here.
    pub(crate) atoms: Vec<Atom<'t>>,
}

impl<'t> Trace<'t> {
    #[inline]
    fn new() -> Trace<'t> {
        Trace {
            lines: 0,
            atoms: Vec::new(),
        }
    }

    /// A function's; `limit` is the depth its check names.
    #[inline]
    pub(crate) fn of_func(f: &'t Func, limit: u32) -> Trace<'t> {
        let mut t = Trace::new();
        t.func(f, limit);
        t
    }

    /// A static's, `k` the number in its name.
    #[inline]
    pub(crate) fn of_static(k: u32, s: &'t Static) -> Trace<'t> {
        let mut t = Trace::new();
        t.constant(k, s);
        t
    }

    /// The module's verdict code's, in the order it is written.
    #[inline]
    pub(crate) fn of_module(m: &'t Module) -> Trace<'t> {
        let mut t = Trace::new();
        t.used(&m.entry);
        for (k, n) in m.numbers.iter().enumerate() {
            t.name(Name::Number(k as u32));
            match n {
                Const::Int(i) => t.atoms.push(Atom::Int(*i)),
                Const::Float(f) => t.atoms.push(Atom::Float(*f)),
                Const::Literal(f, s) => {
                    t.atoms.push(Atom::Float(*f));
                    t.string(s);
                }
            }
        }
        for s in m.patterns.iter().chain(&m.constants) {
            t.string(s);
        }
        for (k, s) in &m.statics {
            t.constant(*k, s);
        }
        let mut funcs = m.funcs.iter();
        let parts = m.parts.as_deref().unwrap_or(&[]);
        for k in 0..parts.len() {
            t.name(Name::Part(k as u32));
        }
        for (k, &n) in parts.iter().enumerate() {
            t.name(Name::Part(k as u32));
            for f in funcs.by_ref().take(n) {
                t.func(f, m.limit);
            }
        }
        for f in funcs {
            t.func(f, m.limit);
        }
        t
    }

    #[inline]
    fn name(&mut self, n: Name) {
        self.atoms.push(Atom::Name(n));
    }

    #[inline]
    fn string(&mut self, s: &'t str) {
        self.atoms.push(Atom::Str(Cow::Borrowed(s)));
    }

    #[inline]
    fn int(&mut self, i: impl Into<i128>) {
        self.atoms.push(Atom::Int(i.into()));
    }

    #[inline]
    fn size(&mut self, n: usize) {
        self.atoms.push(Atom::Int(n as i128));
    }

    #[inline]
    fn constant(&mut self, k: u32, s: &'t Static) {
        match s {
            Static::Exact(e) => {
                self.name(Name::Exact(k));
                for &(_, n) in &e.bounds {
                    self.name(Name::Number(n));
                }
                if let Some((n, d)) = e.multiple {
                    match d {
                        Divisor::Int(d) => self.int(d),
                        Divisor::Dec(m, x) => {
                            self.int(m);
                            self.int(x);
                        }
                        Divisor::Exact => {}
                    }
                    self.name(Name::Number(n));
                }
            }
            Static::Switch(s) => {
                self.name(Name::Switch(k));
                let places = |t: &mut Trace<'t>, ks: &[u32]| {
                    for &k in ks {
                        t.string(&s.names[k as usize]);
                        t.int(k);
                    }
                };
                for (len, among) in &s.lengths {
                    self.size(*len);
                    match among {
                        Among::Each(ks) => places(self, ks),
                        Among::Byte { at, bytes } => {
                            self.size(*at);
                            for (b, ks) in bytes {
                                self.int(*b);
                                places(self, ks);
                            }
                        }
                    }
                }
            }
            Static::Table(t) => {
                self.name(Name::Table(k));
                self.int(t.shift);
                self.size(t.mask);
                t.slots.iter().for_each(|&s| self.int(s));
                for &(head, tail, len) in &t.heads {
                    self.int(head);
                    self.int(tail);
                    self.size(len);
                }
                t.names.iter().for_each(|n| self.string(n));
            }
            Static::Walked(w) => {
                self.name(Name::Walked(k));
                self.name(Name::Table(w.table));
                for u in w.codes.iter().chain([&w.rest]) {
                    match u {
                        Use::Call(c) => {
                            self.name(c.f);
                            if let Some(terms) = &c.deeper {
                                self.int(terms.iter().sum::<u32>());
                            }
                        }
                        u => self.used(u),
                    }
                }
                w.required.iter().for_each(|&word| self.int(word));
            }
        }
    }

    #[inline]
    fn func(&mut self, f: &'t Func, limit: u32) {
        match &f.code {
            Code::Value(v) => {
                let own = match (v.record, f.name) {
                    (Record::Own | Record::Added, Name::Sub(t, a)) => Some(Name::Own(t, a)),
                    _ => None,
                };
                if let Some(own) = own {
                    self.name(own);
                    self.lines += 3;
                    self.body(v);
                }
                self.name(f.name);
                self.lines += 3 + usize::from(v.depth);
                if let Some(h) = v.check {
                    self.int(h);
                    self.int(limit);
                    self.lines += 1;
                }
                match own {
                    Some(own) => {
                        self.name(own);
                        self.lines += 3 + usize::from(v.record == Record::Added);
                    }
                    None => self.body(v),
                }
            }
            Code::Member(m) => {
                self.name(f.name);
                self.lines += 3;
                self.by_slot(&m.by);
            }
        }
    }

    #[inline]
    fn body(&mut self, v: &'t Value) {
        if let Some(bits) = v.lead {
            self.lines += 1;
            if bits.count_ones() != 1 {
                self.int(bits);
            }
        }
        v.nodes.iter().for_each(|n| self.node(n));
        self.lines += 1;
    }

    /// A subschema used as a test.
    #[inline]
    fn used(&mut self, u: &'t Use) {
        match u {
            Use::Const(_) => {}
            Use::Test(bits) => self.int(*bits),
            Use::Call(c) => {
                self.name(c.f);
                c.deeper.iter().flatten().for_each(|&n| self.int(n));
            }
        }
    }

    /// A subschema that must hold, on a line of its own if it says anything.
    #[inline]
    fn must(&mut self, u: &'t Use) {
        self.used(u);
        self.lines += usize::from(*u != Use::Const(true));
    }

    #[inline]
    fn names(&mut self, n: &'t Names, slots: bool) {
        match n.switch {
            Some(k) => self.name(Name::Switch(k)),
            None => {
                for (k, s) in n.names.iter().enumerate() {
                    self.string(s);
                    if slots {
                        self.size(k);
                    }
                }
            }
        }
    }

    #[inline]
    fn equal(&mut self, e: &'t Equal) {
        match e {
            Equal::Null | Equal::Bool(_) => {}
            Equal::Str(s) => self.string(s),
            Equal::Int(i, k) => {
                self.int(*i);
                self.name(Name::Number(*k));
            }
            Equal::Number(k) => self.name(Name::Number(*k)),
            Equal::Json(k) => self.int(*k),
            Equal::OneOf(o) => {
                self.names(&o.strings, false);
                o.ints.iter().flatten().for_each(|&i| self.int(i));
                o.numbers.iter().for_each(|&k| self.name(Name::Number(k)));
                o.others.iter().for_each(|&k| self.int(k));
            }
        }
    }

    #[inline]
    fn out(&mut self, o: &'t Out) {
        if o.types != 0 {
            self.int(o.types);
        }
        if let Some(e) = o.tag.as_ref().and_then(|t| t.unless.as_ref()) {
            self.equal(e);
        }
    }

    #[inline]
    fn tag(&mut self, tag: &'t Option<String>) {
        if let Some(s) = tag {
            self.string(s);
            self.lines += 1;
        }
    }

    #[inline]
    fn node(&mut self, n: &'t Node) {
        match n {
            Node::Holds(u) => self.must(u),
            Node::Not(u) => {
                self.used(u);
                self.lines += 1;
            }
            Node::Equal(e) => {
                self.equal(e);
                self.lines += 1;
            }
            Node::Number(n) => {
                match &n.ints {
                    Ints::Tests(ts) => {
                        for t in ts {
                            match t {
                                IntTest::Const(_) => {}
                                IntTest::Bound(_, i) | IntTest::Multiple(i) => self.int(*i),
                            }
                        }
                    }
                    Ints::Range(lo, hi) => {
                        self.int(*lo);
                        self.int(*hi);
                        self.name(Name::Exact(n.exact));
                    }
                    Ints::Exact => self.name(Name::Exact(n.exact)),
                }
                self.name(Name::Exact(n.exact));
                self.lines += 1;
            }
            Node::Text(t) => self.text(t),
            Node::Count(_, m) => {
                self.int(*m);
                self.lines += 1;
            }
            Node::Unique => self.lines += 1,
            Node::Of(o) => self.of(o),
            Node::If(i) => {
                match &i.cond {
                    Cond::Use(u) => self.used(u),
                    Cond::Tagged { tag, out, holds } => {
                        self.tag(tag);
                        self.out(out);
                        holds.iter().for_each(|u| self.used(u));
                    }
                }
                self.must(&i.then);
                self.must(&i.els);
                self.lines += 3;
            }
            Node::Elements(e) => self.elements(e),
            Node::Members(m) => self.members(m),
            Node::Walk(w) => {
                if let Some(n) = w.least {
                    self.size(n);
                    self.lines += 1;
                }
                self.name(Name::Walked(w.members));
                self.lines += 3;
            }
            Node::Unevaluated(_, u) => {
                self.used(u);
                self.lines += 2;
            }
            Node::ByType(b) => {
                if !b.known {
                    self.lines += 3 + 2 * b.arms.len();
                }
                for n in b.arms.iter().flat_map(|(_, ns)| ns) {
                    self.node(n);
                }
            }
        }
    }

    #[inline]
    fn text(&mut self, t: &'t Text) {
        let empty = t.min.is_none() && t.max.is_none() && t.pattern.is_none();
        self.text_test(t);
        self.lines += if empty { 1 } else { 2 };
    }

    /// The numbers of a string's test (`Page::text`).
    #[inline]
    fn text_test(&mut self, t: &'t Text) {
        let bounds = match (t.min, t.max) {
            (None, None) => vec![],
            (Some(n), None) | (None, Some(n)) => vec![n, n],
            (Some(min), Some(max)) => vec![max, min, min, max],
        };
        bounds.iter().for_each(|&n| self.int(n));
        t.pattern.iter().for_each(|&k| self.int(k));
    }

    #[inline]
    fn of(&mut self, o: &'t Of) {
        self.tag(&o.tag);
        for e in &o.entries {
            self.out(&e.out);
            self.used(&e.holds);
        }
        let n = o.entries.len();
        let record = o.entries.iter().any(|e| e.holds.records());
        self.lines += 2 + match o.many {
            Many::All => n + usize::from(o.entries.iter().any(|e| e.out.types != 0)),
            Many::Any if record => n + 2,
            Many::Any => n.max(1),
            Many::One => n + if record { 4 } else { 2 },
        };
    }

    #[inline]
    fn elements(&mut self, e: &'t Elements) {
        if e.plain {
            self.lines += 1;
            e.rest.iter().for_each(|u| self.must(u));
            return;
        }
        for (j, u) in e.prefix.iter().enumerate() {
            self.size(j);
            self.used(u);
        }
        e.rest.iter().for_each(|u| self.used(u));
        let early = e.contains.as_ref().filter(|c| c.early);
        let by_position = e.rest.is_some() || !e.prefix.is_empty();
        self.lines += 5 + usize::from(by_position || early.is_some() || e.contains.is_none());
        early.iter().for_each(|c| self.int(c.least));
        if let Some(c) = &e.contains {
            early.iter().for_each(|c| self.int(c.least));
            self.used(&c.holds);
            self.lines += 1;
            if c.least > 0 {
                self.int(c.least);
                self.lines += 1;
            }
            if let Some(m) = c.most {
                self.int(m);
                self.lines += 1;
            }
        }
    }

    /// What is asked of a member; its last line is the form's.
    #[inline]
    fn ask(&mut self, a: &'t Ask) {
        a.own.iter().for_each(|u| self.must(u));
        for (k, u) in &a.patterns {
            self.int(*k);
            self.used(u);
        }
        match &a.other {
            Some(u) if a.patterns.is_empty() => self.must(u),
            Some(u) => {
                self.used(u);
                self.lines += a.patterns.len() + 2;
            }
            None => self.lines += a.patterns.len(),
        }
    }

    #[inline]
    fn by_slot(&mut self, b: &'t BySlot) {
        self.lines += 2 + 3;
        for (ks, a) in &b.arms {
            ks.iter().for_each(|&k| self.int(k));
            self.ask(a);
            self.lines += 3;
        }
        self.ask(&b.rest);
    }

    #[inline]
    fn members(&mut self, m: &'t Members) {
        self.lines += 2;
        if let Some(n) = m.pass.least {
            self.size(n);
            self.lines += 1;
        }
        if let Some(Place::Within(b)) = &m.member {
            self.lines += 3;
            self.by_slot(b);
        }
        // A call of the member function, where it is the module's.
        let apart = match m.member {
            Some(Place::Apart(f)) => Some(f),
            _ => None,
        };
        let call = |t: &mut Trace<'t>| apart.iter().for_each(|&f| t.name(f));
        let seen = usize::from(m.pass.seen != Seen::No);
        if m.member.is_some() || m.pass.seen != Seen::No {
            self.lines += 2 + seen + if m.pass.defer { 3 } else { 0 };
            if m.pass.by_name {
                self.lines += 4 + m.names.names.len();
                for (k, n) in m.names.names.iter().enumerate() {
                    self.string(n);
                    if m.pass.seen != Seen::No {
                        self.int(1u64 << k);
                    }
                    if m.pass.defer {
                        self.size(k);
                        call(self);
                        self.size(k);
                    } else if let Some(Place::Arms(b)) = &m.member {
                        self.ask(b.of(k as u32));
                    }
                }
                if m.pass.defer {
                    call(self);
                } else if let Some(Place::Arms(b)) = &m.member {
                    self.ask(&b.rest);
                }
            } else {
                self.names(&m.names, true);
                self.lines +=
                    1 + seen + usize::from(m.pass.defer) + usize::from(m.member.is_some());
                call(self);
            }
            let mut slots = 0;
            match &m.required {
                Required::Word(w) => {
                    self.int(*w);
                    self.int(*w);
                    slots += 1;
                }
                Required::Each(ks) => {
                    ks.iter().for_each(|&k| self.int(k));
                    slots += ks.len();
                }
            }
            for (t, ks) in &m.needs {
                self.int(*t);
                ks.iter().for_each(|&k| self.int(k));
                slots += 1;
            }
            self.lines += usize::from(slots > 0);
            if m.pass.defer {
                if apart.is_none() {
                    self.lines += 2;
                } else {
                    self.lines += 6;
                }
                self.names(&m.names, true);
                call(self);
            }
        }
        for (t, u) in &m.dependents {
            self.int(*t);
            self.used(u);
            self.lines += 1;
        }
        match &m.each_name {
            Some(EachName::Value(u)) => {
                self.used(u);
                self.lines += 1;
            }
            Some(EachName::Tests(tests)) => {
                for t in tests {
                    match t {
                        NameTest::Text(t) => self.text_test(t),
                        NameTest::In(names) => self.names(names, false),
                    }
                }
                self.lines += 1;
            }
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::super::decide::{self, Design, Form, Inlining};
    use super::super::print::Page;
    use super::super::tree::Func;
    use super::Trace;
    use crate::{Registry, Schema};

    fn printed(f: &Func, limit: u32) -> String {
        let mut p = Page::new(0);
        p.func(f, limit, "");
        p.text
    }

    /// Over every schema of the suite, under every design: a function's
    /// lines are those worked out from its tree, on which the plan rests;
    /// and no two functions kept print alike, on which sharing rests (equal
    /// code is equal trees, so nothing that prints nothing is in a tree).
    #[test]
    fn lines_are_as_printed_and_no_two_functions_print_alike() {
        let suite = concat!(env!("CARGO_MANIFEST_DIR"), "/data/suite/tests");
        if !std::path::Path::new(suite).is_dir() {
            eprintln!("trace: data/suite is missing; run tools/fetch_suite.sh first. Skipped.");
            return;
        }
        let mut dirs: Vec<std::path::PathBuf> = ["draft2020-12", "draft2019-09", "draft7"]
            .iter()
            .map(|d| std::path::Path::new(suite).join(d))
            .collect();
        let mut funcs = 0;
        while let Some(d) = dirs.pop() {
            for e in std::fs::read_dir(&d).unwrap() {
                let path = e.unwrap().path();
                if path.is_dir() {
                    dirs.push(path);
                    continue;
                }
                let doc = std::fs::read(&path).unwrap();
                let doc = crate::registry::parse(&doc).unwrap();
                for group in doc.root().array_iter() {
                    let mut reg = Registry::new();
                    let text = group.get("schema").to_json();
                    let root = reg.add("https://example.invalid/s.json", text.as_bytes());
                    let Ok(schema) = Schema::compile(&reg, root.unwrap()) else {
                        continue;
                    };
                    for inlining in [Inlining::Budget(4096), Inlining::Probe] {
                        for form in [Form::TwoStage, Form::Arms, Form::Table] {
                            let design = Design {
                                inlining,
                                form,
                                ..Design::DEFAULT
                            };
                            let Ok(m) = decide::verdict(&schema.program, design) else {
                                continue;
                            };
                            let mut texts = HashMap::new();
                            for f in &m.funcs {
                                let text = printed(f, m.limit);
                                let lines = text.lines().count();
                                assert_eq!(lines, Trace::of_func(f, m.limit).lines, "{text}");
                                // Its body, and past its name its parameters.
                                let own = text.split_once("fn ").unwrap().1;
                                let own = own[..own.find('(').unwrap()].trim_end_matches("_own");
                                let same = text.replace(&format!("{own}_own("), "_own(");
                                let same = same.replace(&format!("fn {own}("), "fn (");
                                let same = same.split_once('\n').unwrap().1.to_string();
                                let other = texts.insert(same, own.to_string());
                                assert_eq!(other, None, "{}: {text}", path.display());
                                funcs += 1;
                            }
                        }
                    }
                }
            }
        }
        assert!(funcs > 5_000, "{funcs} functions");
    }
}

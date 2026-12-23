//! The printing half (`CODEGEN.md`, "Deciding and printing"): the tree
//! (`tree.rs`) as Rust. It decides nothing: each kind of node has one form,
//! and what varies in it is a field of the node.
//!
//! A name is an id up to here. Every name, number and string of the tree is
//! put through [`Put`], which notes where it stands in the text, and
//! `read.rs` reads each one there again and compares it with the tree's.
//!
//! Every function here is `#[inline]` (`super`, "Every function here is
//! `#[inline]`").

use std::fmt::Write as _;

use super::decide::Near;
use super::tree::{
    Among, Ask, BySlot, Code, Cond, Const, Divisor, EachName, Elements, Entries, Equal, Func, If,
    IntTest, Ints, Many, Members, Module, Name, NameTest, Names, Node, Number, Of, Out, Place,
    Record, Rel, Required, Seen, Static, Text, Type, Use, Value, Walk,
};
use crate::schema::types;

/// Generated text, and where the tree's names, numbers and strings start in
/// it.
pub(crate) struct Page {
    pub(crate) text: String,
    pub(crate) marks: Vec<usize>,
    /// How many levels each line is indented.
    level: usize,
    /// The function being written takes the depth.
    depth: bool,
}

/// Something written into a [`Page`]: a form's own text as it is, the
/// tree's marked.
pub(crate) trait Put {
    fn put(self, w: &mut Page);
}

/// Writes its arguments one after another.
macro_rules! put {
    ($w:expr; $($x:expr),+ $(,)?) => {{ $(Put::put($x, &mut *$w);)+ }};
}
pub(super) use put;

impl Put for &str {
    #[inline]
    fn put(self, w: &mut Page) {
        for line in self.split_inclusive('\n') {
            if line != "\n" {
                w.indent();
            }
            w.text.push_str(line);
        }
    }
}

impl Put for bool {
    #[inline]
    fn put(self, w: &mut Page) {
        put!(w; if self { "true" } else { "false" });
    }
}

impl Put for u8 {
    #[inline]
    fn put(self, w: &mut Page) {
        w.mark(&self.to_string());
    }
}

impl Put for u32 {
    #[inline]
    fn put(self, w: &mut Page) {
        w.mark(&self.to_string());
    }
}

impl Put for i32 {
    #[inline]
    fn put(self, w: &mut Page) {
        w.mark(&self.to_string());
    }
}

impl Put for u64 {
    #[inline]
    fn put(self, w: &mut Page) {
        w.mark(&self.to_string());
    }
}

impl Put for usize {
    #[inline]
    fn put(self, w: &mut Page) {
        w.mark(&self.to_string());
    }
}

/// Its least value by name, which no literal spells.
impl Put for i64 {
    #[inline]
    fn put(self, w: &mut Page) {
        match self {
            i64::MIN => w.mark("i64::MIN"),
            i => w.mark(&i.to_string()),
        }
    }
}

/// Its least value by name; not `i64`'s, which is an `i64`
/// (`rt::Num::Int(i64::MIN)` does not build; step 10.5's differential).
impl Put for i128 {
    #[inline]
    fn put(self, w: &mut Page) {
        match self {
            i128::MIN => w.mark("i128::MIN"),
            i => w.mark(&i.to_string()),
        }
    }
}

/// A number in hexadecimal, in at least so many characters.
pub(crate) struct Hex(pub(crate) u64, pub(crate) usize);

impl Put for Hex {
    #[inline]
    fn put(self, w: &mut Page) {
        w.mark(&format!("{:#01$x}", self.0, self.1));
    }
}

/// An `f64` by its bits: its shortest spelling, which reads back as the same
/// value.
struct Real(u64);

impl Put for Real {
    #[inline]
    fn put(self, w: &mut Page) {
        match f64::from_bits(self.0) {
            f64::INFINITY => w.mark("f64::INFINITY"),
            f64::NEG_INFINITY => w.mark("f64::NEG_INFINITY"),
            f => {
                let s = format!("{f:?}");
                let whole = !s.contains(['.', 'e']);
                w.mark(&if whole { format!("{s}.0") } else { s });
            }
        }
    }
}

/// A string of the schema's, as a literal.
pub(crate) struct Lit<'s>(pub(crate) &'s str);

impl Put for Lit<'_> {
    #[inline]
    fn put(self, w: &mut Page) {
        w.mark(&literal(self.0));
    }
}

impl Put for Name {
    #[inline]
    fn put(self, w: &mut Page) {
        w.mark(&match self {
            Name::Sub(t, false) => format!("f{t}"),
            Name::Sub(t, true) => format!("f{t}_a"),
            Name::Own(t, false) => format!("f{t}_own"),
            Name::Own(t, true) => format!("f{t}_a_own"),
            Name::Member(k) => format!("m{k}"),
            Name::Number(k) => format!("N{k}"),
            Name::Exact(k) => format!("n{k}"),
            Name::Switch(k) => format!("s{k}"),
            Name::Table(k) => format!("T{k}"),
            Name::Walked(k) => format!("M{k}"),
            Name::Part(k) => format!("p{k}"),
            Name::This => unreachable!("only functions being compared name themselves so"),
        });
    }
}

/// `s` as a Rust string literal: `\`, `"` and the control characters
/// escaped, and the bidirectional controls, which rustc refuses raw in a
/// literal and in a comment. Everything else as it is, so that the bytes do
/// not depend on the Unicode tables of the compiler that built the generator.
#[inline]
pub(super) fn literal(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                let _ = write!(out, "\\u{{{:x}}}", c as u32);
            }
            '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => {
                let _ = write!(out, "\\u{{{:x}}}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// What the module's writer (`super`) puts around the verdict's code.
pub(crate) struct Printed {
    /// Statics and functions, at the module's level.
    pub(crate) items: Page,
    /// The body of `fn verdict(v: rt::Value<'_>) -> bool`.
    pub(crate) entry: Page,
    /// What `Validator::new` forces.
    pub(crate) force: Vec<&'static str>,
    /// The header's line.
    pub(crate) summary: String,
}

/// Writes the verdict's code.
#[inline]
pub(crate) fn print(m: &Module) -> Printed {
    let mut entry = Page::new(2);
    entry.entry(m);
    let mut items = Page::new(1);
    let force = items.constants(m);
    items.funcs(m);
    let summary = format!(
        "generated: {} lines, {} functions ({} written, {} shared away), the largest about {} bytes, {}",
        items.text.lines().count(),
        m.funcs.len(),
        m.written,
        m.written - m.funcs.len(),
        m.largest,
        match &m.parts {
            Some(p) => format!("{} parts", p.len()),
            None => "one part".to_string(),
        }
    );
    Printed {
        items,
        entry,
        force,
        summary,
    }
}

impl Page {
    /// A page whose lines stand `level` levels in.
    #[inline]
    pub(crate) fn new(level: usize) -> Page {
        Page {
            text: String::new(),
            marks: Vec::new(),
            level,
            depth: false,
        }
    }

    /// The text of `p` after this one's.
    #[inline]
    pub(crate) fn append(&mut self, p: &Page) {
        let at = self.text.len();
        self.marks.extend(p.marks.iter().map(|m| at + m));
        self.text.push_str(&p.text);
    }

    /// At the start of a line, its indent.
    #[inline]
    fn indent(&mut self) {
        if self.text.is_empty() || self.text.ends_with('\n') {
            for _ in 0..self.level {
                self.text.push_str("    ");
            }
        }
    }

    /// Something of the tree's.
    #[inline]
    fn mark(&mut self, s: &str) {
        self.indent();
        self.marks.push(self.text.len());
        self.text.push_str(s);
    }

    /// The body of `verdict`: the root's function at depth 0, and the
    /// runtime's verdict where code came near the bound.
    #[inline]
    fn entry(&mut self, m: &Module) {
        if !m.hands_over {
            self.used_at(&m.entry, "v", "0", "");
            put!(self; "\n");
            return;
        }
        put!(self; "let ok = ");
        self.used_at(&m.entry, "v", "0", "");
        put!(self; ";\n", match m.near {
            Near::Runtime => {
                "if rt::take() {\nreturn runtime().is_valid(v);\n}\n"
            }
            Near::Count => {
                "if rt::take() {\nNEAR_HITS.fetch_add(1, ::std::sync::atomic::Ordering::Relaxed);\nreturn runtime().is_valid(v);\n}\n"
            }
            Near::Fail => "rt::take();\n",
        }, "ok\n");
    }

    /// The statics; gives what `Validator::new` forces.
    #[inline]
    fn constants(&mut self, m: &Module) -> Vec<&'static str> {
        if m.hands_over {
            put!(self; "/// Near the depth bound: the verdict is the runtime's.\n#[cold]\n#[inline(never)]\nfn near() -> bool {\n    rt::near()\n}\n\n");
        }
        for (k, n) in m.numbers.iter().enumerate() {
            put!(self; "static ", Name::Number(k as u32), ": rt::Num<'static> = ");
            match n {
                Const::Int(i) => put!(self; "rt::Num::Int(", *i, ")"),
                Const::Float(f) => put!(self; "rt::Num::Float(", Real(*f), ")"),
                Const::Literal(f, t) => {
                    put!(self; "rt::Num::Lit(", Real(*f), ", rt::Cow::Borrowed(", Lit(t), "))");
                }
            }
            put!(self; ";\n");
        }
        let mut force = Vec::new();
        if !m.patterns.is_empty() {
            put!(self; "/// The schema's patterns, compiled once.\nstatic P: rt::LazyLock<Vec<rt::Pattern>> = rt::LazyLock::new(|| [");
            self.list(&m.patterns, ", ", |w, s| put!(w; Lit(s)));
            put!(self; "].iter().map(|s| rt::pattern(s)).collect());\n#[inline]\nfn pattern(k: usize) -> &'static rt::Pattern {\n    &P[k]\n}\n");
            force.push("P");
        }
        if !m.constants.is_empty() {
            put!(self; "/// The schema's array and object constants, parsed once.\nstatic K: rt::LazyLock<Vec<rt::Document>> = rt::LazyLock::new(|| [");
            self.list(&m.constants, ", ", |w, s| put!(w; Lit(s)));
            put!(self; "].iter().map(|s| rt::constant(s)).collect());\n#[inline]\nfn constant(k: usize) -> &'static rt::Document {\n    &K[k]\n}\n");
            force.push("K");
        }
        if m.near == Near::Count {
            put!(self; "/// The instances handed to the runtime near the depth bound.\npub static NEAR_HITS: ::std::sync::atomic::AtomicUsize = ::std::sync::atomic::AtomicUsize::new(0);\n");
        }
        for (k, s) in &m.statics {
            self.constant(*k, s);
        }
        force
    }

    /// `xs`, each by `each`, `sep` between them.
    #[inline]
    fn list<T>(&mut self, xs: &[T], sep: &str, each: impl Fn(&mut Page, &T)) {
        for (i, x) in xs.iter().enumerate() {
            if i > 0 {
                put!(self; sep);
            }
            each(self, x);
        }
    }

    #[inline]
    fn constant(&mut self, k: u32, s: &Static) {
        match s {
            Static::Exact(e) => {
                put!(self; "#[inline(never)]\nfn ", Name::Exact(k), "(n: &rt::Num<'_>) -> bool {\n");
                for &(rel, n) in &e.bounds {
                    let (order, then, or) = match rel {
                        Rel::Le => ("Greater", "return false", "{}"),
                        Rel::Lt => ("Less", "{}", "return false"),
                        Rel::Ge => ("Less", "return false", "{}"),
                        Rel::Gt => ("Greater", "{}", "return false"),
                    };
                    put!(self; "    match rt::cmp(n, &", Name::Number(n), ") { ::std::cmp::Ordering::", order, " => ", then, ", _ => ", or, " }\n");
                }
                match e.multiple {
                    Some((k, Divisor::Int(d))) => {
                        put!(self; "    rt::multiple_int(n, ", d, ", &", Name::Number(k), ")\n");
                    }
                    Some((k, Divisor::Dec(m, x))) => {
                        put!(self; "    rt::multiple_dec(n, ", m, ", ", x, ", &", Name::Number(k), ")\n");
                    }
                    Some((k, Divisor::Exact)) => {
                        put!(self; "    rt::multiple_of(n, &", Name::Number(k), ")\n");
                    }
                    None => put!(self; "    true\n"),
                }
                put!(self; "}\n");
            }
            Static::Switch(s) => {
                let attribute = match s.inline {
                    true => "#[inline]\n",
                    false => "#[inline(never)]\n",
                };
                put!(self; attribute, "fn ", Name::Switch(k), "(key: &str) -> u32 {\n    match key.len() {\n");
                for (len, among) in &s.lengths {
                    put!(self; "        ", *len, " => ");
                    match among {
                        Among::Each(ks) => self.place(&s.names, ks.iter().copied()),
                        Among::Byte { at, bytes } => {
                            put!(self; "match key.as_bytes()[", *at, "] {\n");
                            for (b, ks) in bytes {
                                put!(self; "            ", *b, " => ");
                                self.place(&s.names, ks.iter().copied());
                                put!(self; ",\n");
                            }
                            put!(self; "            _ => u32::MAX,\n        }");
                        }
                    }
                    put!(self; ",\n");
                }
                put!(self; "        _ => u32::MAX,\n    }\n}\n");
            }
            Static::Table(t) => {
                put!(self; "static ", Name::Table(k), ": rt::Table = rt::Table { shift: ", t.shift, ", mask: ", t.mask, ", slots: &[");
                self.list(&t.slots, ", ", |w, &s| put!(w; s));
                put!(self; "], heads: &[");
                for &(head, tail, len) in &t.heads {
                    put!(self; "(", Hex(head, 0), ", ", Hex(tail, 0), ", ", len, "), ");
                }
                put!(self; "], names: &[");
                for n in &t.names {
                    put!(self; Lit(n), ", ");
                }
                put!(self; "] };\n");
            }
            Static::Walked(w) => {
                put!(self; "static ", Name::Walked(k), ": rt::Members = rt::Members { table: &", Name::Table(w.table), ", codes: &[");
                self.list(&w.codes, ", ", |p, u| p.code(u));
                put!(self; "], rest: ");
                self.code(&w.rest);
                put!(self; ", required: &[");
                self.list(&w.required, ", ", |p, &word| put!(p; Hex(word, 0)));
                put!(self; "] };\n");
            }
        }
    }

    /// A subschema in a member table (`rt::Code`).
    #[inline]
    fn code(&mut self, u: &Use) {
        match u {
            Use::Const(true) => put!(self; "rt::Code::Any"),
            Use::Const(false) => put!(self; "rt::Code::Never"),
            Use::Test(bits) => put!(self; "rt::Code::Type(", *bits, ")"),
            Use::Call(c) => match &c.deeper {
                Some(terms) => {
                    put!(self; "rt::Code::D(", c.f, ", ", terms.iter().sum::<u32>(), ")");
                }
                None => put!(self; "rt::Code::F(", c.f, ")"),
            },
        }
    }

    /// The functions, in their parts.
    #[inline]
    fn funcs(&mut self, m: &Module) {
        let Some(parts) = &m.parts else {
            m.funcs.iter().for_each(|f| self.func(f, m.limit, ""));
            return;
        };
        for k in 0..parts.len() {
            put!(self; "use self::", Name::Part(k as u32), "::*;\n");
        }
        let mut funcs = m.funcs.iter();
        for (k, &n) in parts.iter().enumerate() {
            put!(self; "mod ", Name::Part(k as u32), " {\nuse super::*;\n");
            for f in funcs.by_ref().take(n) {
                self.func(f, m.limit, "pub(super) ");
            }
            put!(self; "}\n");
        }
    }

    /// A function; `vis` is its visibility.
    #[inline]
    pub(super) fn func(&mut self, f: &Func, limit: u32, vis: &str) {
        let attribute = match f.inline {
            true => "#[inline]\n",
            false => "#[inline(never)]\n",
        };
        match &f.code {
            Code::Value(v) => {
                self.depth = v.depth;
                let dp = if v.depth { ", d: u32" } else { "" };
                let own = match (v.record, f.name) {
                    (Record::Own | Record::Added, Name::Sub(t, a)) => Some(Name::Own(t, a)),
                    _ => None,
                };
                if let Some(own) = own {
                    put!(self; "#[inline(always)]\n", vis, "fn ", own, "(v: rt::Value<'_>", dp, ", a: &mut rt::Ann) -> bool {\n");
                    self.body(v);
                    put!(self; "}\n");
                }
                let ap = match v.record {
                    Record::Given | Record::Added => ", a: &mut rt::Ann",
                    Record::No | Record::Own => "",
                };
                put!(self; attribute, vis, "fn ", f.name, "(v: rt::Value<'_>", dp, ap, ") -> bool {\n");
                if let Some(h) = v.check {
                    put!(self; "if d + ", h, " >= ", limit, " { return near(); }\n");
                }
                if v.depth {
                    put!(self; "let d = d + 1;\n");
                }
                match own {
                    Some(own) => {
                        put!(self; "let mut own = rt::Ann::new();\nlet ok = ", own, "(v", if v.depth { ", d" } else { "" }, ", &mut own);\n");
                        if v.record == Record::Added {
                            put!(self; "if ok { a.merge(&own); }\n");
                        }
                        put!(self; "ok\n");
                    }
                    None => self.body(v),
                }
                put!(self; "}\n");
            }
            Code::Member(m) => {
                self.depth = m.depth;
                put!(self; attribute, vis, "fn ", f.name);
                self.by_slot(&m.by, m.record);
            }
        }
    }

    /// What a function says, as its last statements.
    #[inline]
    fn body(&mut self, v: &Value) {
        if let Some(bits) = v.lead {
            put!(self; "if !");
            match bits {
                types::OBJECT => put!(self; "v.is_object()"),
                types::ARRAY => put!(self; "v.is_array()"),
                types::STRING => put!(self; "v.is_str()"),
                types::NULL => put!(self; "v.is_null()"),
                types::BOOLEAN => put!(self; "v.is_bool()"),
                types::NUMBER => put!(self; "v.is_number()"),
                types::INTEGER => put!(self; "rt::is_whole(v)"),
                bits => self.used(&Use::Test(bits), "v"),
            }
            put!(self; " { return false; }\n");
        }
        v.nodes.iter().for_each(|n| self.node(n));
        put!(self; "true\n");
    }

    /// A subschema used as a test of `v`: `d` is the depth it is entered at
    /// but for its own terms, `rec` the record.
    #[inline]
    fn used_at(&mut self, u: &Use, v: &str, d: &str, rec: &str) {
        match u {
            Use::Const(b) => put!(self; *b),
            Use::Test(bits) => put!(self; "rt::type_matches(", *bits, ", ", v, ")"),
            Use::Call(c) => {
                put!(self; c.f, "(", v);
                if let Some(terms) = &c.deeper {
                    put!(self; ", ", d);
                    terms.iter().for_each(|&n| put!(self; " + ", n));
                }
                if c.record {
                    put!(self; ", ", rec);
                }
                put!(self; ")");
            }
        }
    }

    /// [`Self::used_at`] a function's own depth and record.
    #[inline]
    fn used(&mut self, u: &Use, v: &str) {
        self.used_at(u, v, "d", "a");
    }

    /// A subschema that must hold of `v`, as a statement; nothing for one
    /// that always does.
    #[inline]
    fn must(&mut self, u: &Use, v: &str) {
        match u {
            Use::Const(true) => {}
            Use::Const(false) => put!(self; "return false;"),
            u => {
                put!(self; "if !(");
                self.used(u, v);
                put!(self; ") { return false; }");
            }
        }
    }

    /// [`Self::must`] on a line of its own.
    #[inline]
    fn must_line(&mut self, u: &Use, v: &str) {
        self.must(u, v);
        if *u != Use::Const(true) {
            put!(self; "\n");
        }
    }

    #[inline]
    fn node(&mut self, n: &Node) {
        match n {
            Node::Holds(u) => self.must_line(u, "v"),
            Node::Not(u) => {
                put!(self; "if ");
                self.used(u, "v");
                put!(self; " { return false; }\n");
            }
            Node::Equal(e) => {
                put!(self; "if !(");
                self.equal(e, "v");
                put!(self; ") { return false; }\n");
            }
            Node::Number(n) => {
                put!(self; "if !(");
                self.number(n);
                put!(self; ") { return false; }\n");
            }
            Node::Text(t) => self.text_node(t),
            Node::Count(rel, n) => {
                put!(self; "if !(v.len() as u64 ", sign(*rel), " ", *n, ") { return false; }\n");
            }
            Node::Unique => put!(self; "if rt::has_duplicate(v) { return false; }\n"),
            Node::Of(o) => self.of(o),
            Node::If(i) => self.if_node(i),
            Node::Elements(e) => self.elements(e),
            Node::Members(m) => self.members(m),
            Node::Walk(w) => self.walk(w),
            Node::Unevaluated(what, u) => {
                let (item, var, of) = match what {
                    Entries::Items => ("item", "item", "a.items"),
                    Entries::Members => ("(_, val)", "val", "a.props"),
                };
                self.each(*what, item, true);
                put!(self; " if !", of, ".get(j) && !(");
                self.used(u, var);
                put!(self; ") { return false; } }\n", of, ".set_all(v.len());\n");
            }
            Node::ByType(b) => {
                if !b.known {
                    put!(self; "match v.value_type() {\n");
                }
                for (ty, nodes) in &b.arms {
                    if !b.known {
                        put!(self; "rt::ValueType::", match ty {
                            Type::Number => "Number",
                            Type::String => "String",
                            Type::Array => "Array",
                            Type::Object => "Object",
                        }, " => {\n");
                    }
                    nodes.iter().for_each(|n| self.node(n));
                    if !b.known {
                        put!(self; "}\n");
                    }
                }
                if !b.known {
                    put!(self; "_ => {}\n}\n");
                }
            }
        }
    }

    /// `const` or `enum` of `x`.
    #[inline]
    fn equal(&mut self, e: &Equal, x: &str) {
        match e {
            Equal::Null => put!(self; x, ".is_null()"),
            Equal::Bool(b) => put!(self; "(", x, ".as_bool() == Some(", *b, "))"),
            Equal::Str(s) => put!(self; "(", x, ".as_str() == Some(", Lit(s), "))"),
            Equal::Int(i, k) => {
                put!(self; "(match ", x, ".as_i64() { Some(i) => i == ", *i, ", None => rt::num_eq(", x, ", &", Name::Number(*k), ") })");
            }
            Equal::Number(k) => put!(self; "rt::num_eq(", x, ", &", Name::Number(*k), ")"),
            Equal::Json(k) => put!(self; "rt::equal(", x, ", constant(", *k, ").root())"),
            Equal::OneOf(o) => {
                put!(self; "(match ", x, ".value_type() { rt::ValueType::String => ");
                match o.strings.switch {
                    _ if o.strings.names.is_empty() => put!(self; "false"),
                    Some(s) => {
                        put!(self; Name::Switch(s), "(", x, ".as_str().unwrap_or(\"\")) != u32::MAX");
                    }
                    None => {
                        put!(self; "{ let s = ", x, ".as_str().unwrap_or(\"\"); ");
                        self.list(&o.strings.names, " || ", |w, s| put!(w; "s == ", Lit(s)));
                        put!(self; " }");
                    }
                }
                put!(self; ", rt::ValueType::Number => ");
                if o.numbers.is_empty() {
                    put!(self; "false");
                } else {
                    if let Some(ints) = &o.ints {
                        put!(self; "match ", x, ".as_i64() { Some(i) => matches!(i, ");
                        self.list(ints, " | ", |w, &i| put!(w; i));
                        put!(self; "), None => ");
                    }
                    put!(self; "rt::num_in(", x, ", &[");
                    self.list(&o.numbers, ", ", |w, &k| put!(w; "&", Name::Number(k)));
                    put!(self; "])");
                    if o.ints.is_some() {
                        put!(self; " }");
                    }
                }
                put!(self; ", _ => ");
                if o.others.is_empty() {
                    put!(self; "false");
                }
                self.list(&o.others, " || ", |w, &k| {
                    put!(w; "rt::equal(", x, ", constant(", k, ").root())");
                });
                put!(self; " })");
            }
        }
    }

    #[inline]
    fn number(&mut self, n: &Number) {
        let exact = Name::Exact(n.exact);
        put!(self; "(match v.as_i64() { Some(i) => ");
        match &n.ints {
            Ints::Tests(ts) if ts.is_empty() => put!(self; "true"),
            Ints::Tests(ts) => self.list(ts, " && ", |w, t| match t {
                IntTest::Const(b) => put!(w; *b),
                IntTest::Bound(rel, i) => put!(w; "i ", sign(*rel), " ", *i),
                IntTest::Multiple(d) => put!(w; "i % ", *d, " == 0"),
            }),
            Ints::Range(lo, hi) => {
                put!(self; "(", *lo, " <= i && i <= ", *hi, ") || ", exact, "(&rt::Num::Int(i128::from(i)))");
            }
            Ints::Exact => put!(self; exact, "(&rt::Num::Int(i128::from(i)))"),
        }
        put!(self; ", None => match rt::num(v) { Some(n) => ", exact, "(&n), None => true } })");
    }

    #[inline]
    fn text_node(&mut self, t: &Text) {
        put!(self; "{ let s = v.as_str().unwrap_or(\"\"); ");
        if t.min.is_some() || t.max.is_some() || t.pattern.is_some() {
            put!(self; "if !(");
            self.text(t, "s");
            put!(self; ") { return false; }\n");
        }
        put!(self; "}\n");
    }

    /// That the string `s`'s length is within `t`'s bounds and `t`'s
    /// pattern matches it: a test of an `&str`.
    #[inline]
    fn text(&mut self, t: &Text, s: &str) {
        let bounded = t.min.is_some() || t.max.is_some();
        match (t.min, t.max) {
            (None, None) => {}
            (Some(min), None) => {
                put!(self; "(rt::fewest(", s, ") >= ", min, " || rt::chars(", s, ") >= ", min, ")");
            }
            (None, Some(max)) => {
                put!(self; "(", s, ".len() as u64 <= ", max, " || rt::chars(", s, ") <= ", max, ")");
            }
            (Some(min), Some(max)) => {
                put!(self; "((", s, ".len() as u64 <= ", max, " && rt::fewest(", s, ") >= ", min, ") || { let n = rt::chars(", s, "); n >= ", min, " && n <= ", max, " })");
            }
        }
        if let Some(k) = t.pattern {
            put!(self; if bounded { " && " } else { "" }, "pattern(", k, ").is_match(", s, ")");
        }
    }

    /// A test of a member's name, `key` ([`NameTest`]).
    #[inline]
    fn name_test(&mut self, t: &NameTest) {
        match t {
            NameTest::Text(t) => self.text(t, "key"),
            NameTest::In(names) => match names.switch {
                Some(k) => put!(self; Name::Switch(k), "(key) != u32::MAX"),
                None => {
                    put!(self; "(");
                    self.list(&names.names, " || ", |w, s| put!(w; "key == ", Lit(s)));
                    put!(self; ")");
                }
            },
        }
    }

    /// The line reading a tag.
    #[inline]
    fn tag(&mut self, tag: &Option<String>) {
        if let Some(s) = tag {
            put!(self; "let tag = if v.is_object() { Some(v.get(", Lit(s), ")) } else { None };\n");
        }
    }

    /// What rules a subschema out, as a test; `bits`: the value's types are
    /// at hand.
    #[inline]
    fn out(&mut self, o: &Out, bits: bool) {
        if o.never() {
            put!(self; "false");
        }
        if o.types != 0 {
            match bits {
                true => put!(self; "bits & ", o.types, " == 0"),
                false => put!(self; "!rt::type_matches(", o.types, ", v)"),
            }
        }
        if let Some(t) = &o.tag {
            put!(self; if o.types != 0 { " || " } else { "" }, "(match tag { None => false, Some(t) if !t.exists() => ", t.absent, ", Some(t) => ");
            match &t.unless {
                None => put!(self; "false"),
                Some(e) => {
                    put!(self; "!");
                    self.equal(e, "t");
                }
            }
            put!(self; " })");
        }
    }

    /// An entry of `anyOf` or `oneOf` as a test.
    #[inline]
    fn entry_holds(&mut self, e: &super::tree::Entry, rec: &str) {
        if !e.out.never() {
            put!(self; "!(");
            self.out(&e.out, false);
            put!(self; ") && ");
        }
        self.used_at(&e.holds, "v", "d", rec);
    }

    #[inline]
    fn of(&mut self, o: &Of) {
        put!(self; "{\n");
        self.tag(&o.tag);
        let record = o.entries.iter().any(|e| e.holds.records());
        match o.many {
            Many::All => {
                if o.entries.iter().any(|e| e.out.types != 0) {
                    put!(self; "let bits = rt::type_bits(v);\n");
                }
                for e in &o.entries {
                    if e.out.never() {
                        self.must_line(&e.holds, "v");
                    } else {
                        put!(self; "if !(");
                        self.out(&e.out, true);
                        put!(self; ") { ");
                        self.must(&e.holds, "v");
                        put!(self; "}\n");
                    }
                }
            }
            Many::Any if record => {
                put!(self; "let mut any = false;\n");
                for e in &o.entries {
                    let own = e.holds.records();
                    put!(self; if own { "{ let mut b = rt::Ann::new(); if " } else { "if " });
                    self.entry_holds(e, "&mut b");
                    put!(self; if own { " { any = true; a.merge(&b); } }\n" } else { " { any = true; }\n" });
                }
                put!(self; "if !any { return false; }\n");
            }
            Many::Any if o.entries.is_empty() => put!(self; "return false;\n"),
            Many::Any => {
                put!(self; "if !(");
                self.list(&o.entries, "\n || ", |w, e| {
                    let (open, close) = if e.out.never() { ("", "") } else { ("(", ")") };
                    put!(w; open);
                    w.entry_holds(e, "");
                    put!(w; close);
                });
                put!(self; ") { return false; }\n");
            }
            Many::One => {
                put!(self; "let mut n = false;\n", if record { "let mut first = rt::Ann::new();\n" } else { "" });
                for e in &o.entries {
                    let own = e.holds.records();
                    put!(self; if own { "{ let mut b = rt::Ann::new(); if " } else { "if " });
                    self.entry_holds(e, "&mut b");
                    put!(self; " { if n { return false; } n = true; ", if own { "first = b; } }\n" } else { "}\n" });
                }
                put!(self; "if !n { return false; }\n", if record { "a.merge(&first);\n" } else { "" });
            }
        }
        put!(self; "}\n");
    }

    #[inline]
    fn if_node(&mut self, i: &If) {
        let record = matches!(&i.cond, Cond::Use(u) if u.records());
        put!(self; if record { "{ let mut b = rt::Ann::new(); if " } else { "if " });
        match &i.cond {
            Cond::Use(u) => self.used_at(u, "v", "d", "&mut b"),
            Cond::Tagged { tag, out, holds } => {
                put!(self; "{ ");
                self.tag(tag);
                match holds {
                    None => {
                        put!(self; "!(");
                        self.out(out, false);
                        put!(self; ")");
                    }
                    Some(u) => {
                        put!(self; "if ");
                        self.out(out, false);
                        put!(self; " { false } else { ");
                        self.used(u, "v");
                        put!(self; " }");
                    }
                }
                put!(self; " }");
            }
        }
        put!(self; if record { " { a.merge(&b);\n" } else { " {\n" });
        self.must_line(&i.then, "v");
        put!(self; "} else {\n");
        self.must_line(&i.els, "v");
        put!(self; if record { "} }\n" } else { "}\n" });
    }

    /// The head of a loop over `v`'s elements or members, each as `item`, its
    /// position in `j` if it is `counted`: the iterator's `next` and a counter,
    /// not a `for` over `enumerate`, which Verus refuses (`CODEGEN-PROOF.md`).
    #[inline]
    fn each(&mut self, what: Entries, item: &str, counted: bool) {
        let iter = match what {
            Entries::Items => "array_iter",
            Entries::Members => "object_iter",
        };
        put!(self; "let mut it = v.", iter, "(); ", if counted { "let mut next = 0usize; " } else { "" }, "while let Some(", item, ") = it.next() {", if counted { " let j = next; next += 1;" } else { "" });
    }

    #[inline]
    fn elements(&mut self, e: &Elements) {
        if e.plain {
            self.each(Entries::Items, "item", false);
            put!(self; " ");
            e.rest.iter().for_each(|u| self.must_line(u, "item"));
            put!(self; "}\n");
            return;
        }
        let marks = e.marks || e.contains.as_ref().is_some_and(|c| c.marks);
        put!(self; "{\nlet mut contained = 0u64;\n");
        self.each(Entries::Items, "item", marks || !e.prefix.is_empty());
        put!(self; "\n");
        // What ends the loop at an item no position asks anything of.
        let end = |w: &mut Page| match &e.contains {
            None => put!(w; "break"),
            Some(c) if c.early => put!(w; "if contained >= ", c.least, " { break; }"),
            Some(_) => put!(w; "{}"),
        };
        if e.rest.is_some() || !e.prefix.is_empty() {
            put!(self; "match ");
            if !e.prefix.is_empty() {
                put!(self; "match j { ");
                for (j, u) in e.prefix.iter().enumerate() {
                    put!(self; j, " => Some(");
                    self.used(u, "item");
                    put!(self; "), ");
                }
                put!(self; "_ => ");
            }
            match &e.rest {
                Some(u) => {
                    put!(self; "Some(");
                    self.used(u, "item");
                    put!(self; ")");
                }
                None => put!(self; "None::<bool>"),
            }
            put!(self; if e.prefix.is_empty() { "" } else { " }" }, " { Some(ok) => { ", if e.marks { "a.items.set(j); " } else { "" }, "if !ok { return false; } } None => ");
            end(self);
            put!(self; " }\n");
        } else if e.contains.as_ref().is_none_or(|c| c.early) {
            end(self);
            put!(self; "\n");
        }
        if let Some(c) = &e.contains {
            put!(self; "if ");
            if c.early {
                put!(self; "contained < ", c.least, " && ");
            }
            self.used(&c.holds, "item");
            put!(self; " { contained += 1; ", if c.marks { "a.items.set(j); " } else { "" }, "}\n");
        }
        put!(self; "}\n");
        if let Some(c) = &e.contains {
            if c.least > 0 {
                put!(self; "if contained < ", c.least, " { return false; }\n");
            }
            if let Some(most) = c.most {
                put!(self; "if contained > ", most, " { return false; }\n");
            }
        }
        put!(self; "}\n");
    }

    #[inline]
    fn walk(&mut self, w: &Walk) {
        put!(self; "{\n");
        self.least(w.least);
        put!(self; "if !rt::", if w.required { "walk_required" } else { "walk" }, "(&", Name::Walked(w.members), ", v, ", if self.depth { "d" } else { "0" }, ") { return false; }\n}\n");
    }

    /// An object with too few members fails at once.
    #[inline]
    fn least(&mut self, n: Option<usize>) {
        if let Some(n) = n {
            put!(self; "if v.len() < ", n, " { return false; }\n");
        }
    }

    /// What is asked of a member, as statements.
    #[inline]
    fn ask(&mut self, a: &Ask, marks: bool) {
        let set = if marks { "a.props.set(j); " } else { "" };
        if let Some(u) = &a.own {
            put!(self; set);
            self.must_line(u, "val");
        }
        if a.patterns.is_empty() {
            if let Some(u) = &a.other {
                put!(self; set);
                self.must_line(u, "val");
            }
            return;
        }
        if a.other.is_some() {
            put!(self; "let mut matched = ", a.own.is_some(), ";\n");
        }
        for (k, u) in &a.patterns {
            put!(self; "if pattern(", *k, ").is_match(key) { ", if a.other.is_some() { "matched = true; " } else { "" }, set);
            self.must(u, "val");
            put!(self; "}\n");
        }
        if let Some(u) = &a.other {
            put!(self; "if !matched { ", set);
            self.must(u, "val");
            put!(self; "}\n");
        }
    }

    /// A member function past its name: its parameters, and a `match` on
    /// the slot.
    #[inline]
    fn by_slot(&mut self, b: &BySlot, marks: bool) {
        put!(
            self;
            "(slot: u32, key: &str, val: rt::Value<'_>",
            if marks { ", j: usize" } else { "" },
            if self.depth { ", d: u32" } else { "" },
            if marks { ", a: &mut rt::Ann" } else { "" },
            ") -> bool {\nmatch slot {\n",
        );
        for (ks, a) in &b.arms {
            self.list(ks, " | ", |w, &k| put!(w; k));
            put!(self; " => {\n");
            self.ask(a, marks);
            put!(self; "true\n}\n");
        }
        put!(self; "_ => {\n");
        self.ask(&b.rest, marks);
        put!(self; "true\n}\n}\n}\n");
    }

    /// The member function must hold of the member at hand, `slot` its slot.
    #[inline]
    fn asked(&mut self, m: &Members, slot: Slot) {
        put!(self; "if !");
        match m.member {
            Some(Place::Apart(f)) => put!(self; f),
            _ => put!(self; "m"),
        }
        put!(
            self;
            "(",
            slot,
            ", key, val",
            if m.marks { ", j" } else { "" },
            if self.depth { ", d" } else { "" },
            if m.marks { ", &mut *a" } else { "" },
            ") { return false; }",
        );
    }

    /// The slot of `key`.
    #[inline]
    fn lookup(&mut self, n: &Names) {
        match n.switch {
            Some(s) => put!(self; Name::Switch(s), "(key)"),
            None => self.place(&n.names, 0..n.names.len() as u32),
        }
    }

    /// Which of the names at the places `ks` is `key`, one after another.
    #[inline]
    fn place(&mut self, names: &[String], ks: impl ExactSizeIterator<Item = u32>) {
        let none = ks.len() == 0;
        for k in ks {
            put!(self; "if key == ", Lit(&names[k as usize]), " { ", k, "u32 } else ");
        }
        put!(self; if none { "u32::MAX" } else { "{ u32::MAX }" });
    }

    /// Whether slot `k` is there.
    #[inline]
    fn there(&mut self, m: &Members, k: u32) {
        match m.pass.seen {
            Seen::Set => put!(self; "seen.get(", k, ")"),
            _ => put!(self; "(seen >> ", k, ") & 1 != 0"),
        }
    }

    #[inline]
    fn members(&mut self, m: &Members) {
        put!(self; "{\n");
        self.least(m.pass.least);
        if let Some(Place::Within(b)) = &m.member {
            put!(self; "#[inline(always)]\nfn m");
            self.by_slot(b, m.marks);
        }
        if m.member.is_some() || m.pass.seen != Seen::No {
            self.over(m);
        }
        for (k, u) in &m.dependents {
            put!(self; "if ");
            self.there(m, *k);
            put!(self; " && !(");
            self.used(u, "v");
            put!(self; ") { return false; }\n");
        }
        match &m.each_name {
            Some(EachName::Value(u)) => {
                self.each(Entries::Members, "(key, _)", false);
                put!(self; " let k = rt::key_doc(key); if !(");
                self.used(u, "k.root()");
                put!(self; ") { return false; } }\n");
            }
            Some(EachName::Tests(tests)) => {
                self.each(Entries::Members, "(key, _)", false);
                put!(self; " if !(");
                self.list(tests, " && ", |w, t| w.name_test(t));
                put!(self; ") { return false; } }\n");
            }
            None => {}
        }
        put!(self; "}\n");
    }

    /// The pass over the members, and the slots that must be there.
    #[inline]
    fn over(&mut self, m: &Members) {
        put!(self; match m.pass.seen {
            Seen::No => "",
            Seen::Word => "let mut seen = 0u64;\n",
            Seen::Set => "let mut seen = rt::Bits::new();\n",
        });
        if m.pass.defer {
            put!(self; "let mut def: [Option<(u32, &str, rt::Value<'_>, usize)>; 4] = [None; 4];\nlet mut n = 0usize;\nlet mut rest = usize::MAX;\n");
        }
        self.each(Entries::Members, "(key, val)", m.marks || m.pass.defer);
        put!(self; "\n");
        if m.pass.by_name {
            self.by_name(m);
        } else {
            put!(self; "let slot = ");
            self.lookup(&m.names);
            put!(self; ";\n");
            put!(self; match m.pass.seen {
                Seen::No => "",
                Seen::Word => "if slot != u32::MAX { seen |= 1u64 << slot; }\n",
                Seen::Set => "if slot != u32::MAX { seen.set(slot as usize); }\n",
            });
            if m.pass.defer {
                put!(self; "if rt::is_container(val) { ");
                self.later(Slot::Found);
                put!(self; " continue; }\n");
            }
            if m.member.is_some() {
                self.asked(m, Slot::Found);
                put!(self; "\n");
            }
        }
        put!(self; "}\n");
        self.required(m);
        if m.pass.defer {
            self.deferred(m);
        }
    }

    /// One `match` on the name, each arm what is asked of its member.
    #[inline]
    fn by_name(&mut self, m: &Members) {
        if m.pass.defer {
            put!(self; "let c = rt::is_container(val);\n");
        }
        put!(self; "match key {\n");
        for (k, n) in m.names.names.iter().enumerate() {
            put!(self; Lit(n), " => { ");
            if m.pass.seen != Seen::No {
                put!(self; "seen |= ", Hex(1 << k, 0), "; ");
            }
            if m.pass.defer {
                // Written once, in the member function, which the deferred
                // pass calls too.
                put!(self; "if c { ");
                self.later(Slot::Of(k));
                put!(self; " } else ");
                self.asked(m, Slot::Of(k));
            } else if let Some(Place::Arms(b)) = &m.member {
                self.ask(b.of(k as u32), m.marks);
            }
            put!(self; " }\n");
        }
        if m.pass.defer {
            put!(self; "_ => { if c { ");
            self.later(Slot::None);
            put!(self; " } else ");
            self.asked(m, Slot::None);
            put!(self; " }\n");
        } else {
            put!(self; "_ => {\n");
            if let Some(Place::Arms(b)) = &m.member {
                self.ask(&b.rest, m.marks);
            }
            put!(self; "}\n");
        }
        put!(self; "}\n");
    }

    /// The member at hand is put off.
    #[inline]
    fn later(&mut self, slot: Slot) {
        put!(self; "if n < 4 { def[n] = Some((", slot, ", key, val, j)); n += 1; } else if rest == usize::MAX { rest = j; }");
    }

    /// `required` and `dependentRequired`.
    #[inline]
    fn required(&mut self, m: &Members) {
        let one_by_one = matches!(&m.required, Required::Each(ks) if ks.is_empty());
        if one_by_one && m.needs.is_empty() {
            return;
        }
        put!(self; "if !(");
        match &m.required {
            Required::Word(w) => put!(self; "seen & ", Hex(*w, 0), " == ", Hex(*w, 0)),
            Required::Each(ks) => self.list(ks, " && ", |w, &k| w.there(m, k)),
        }
        if !one_by_one && !m.needs.is_empty() {
            put!(self; " && ");
        }
        self.list(&m.needs, " && ", |w, (k, needs)| {
            put!(w; "(!");
            w.there(m, *k);
            put!(w; " || (");
            w.list(needs, " && ", |w, &k| w.there(m, k));
            put!(w; "))");
        });
        put!(self; ") { return false; }\n");
    }

    /// The members put off, and those past the buffer, in member order.
    #[inline]
    fn deferred(&mut self, m: &Members) {
        if let Some(Place::Within(_)) = &m.member {
            put!(self; "for e in &def[..n] { let &Some((slot, key, val, j)) = e else { break }; ");
            self.asked(m, Slot::Found);
            put!(self; " }\nif rest != usize::MAX { let mut it = rt::from(v, rest); let mut next = rest; while let Some((key, val)) = it.next() { let j = next; next += 1; if rt::is_container(val) { let slot = ");
            self.lookup(&m.names);
            put!(self; "; ");
            self.asked(m, Slot::Found);
            put!(self; " } } }\n");
        } else {
            put!(self; "let mut k = 0usize;\nlet mut it = rt::from(v, rest); let mut next = rest;\nloop {\nlet (slot, key, val, j) = if k < n { let Some(e) = def[k] else { break }; k += 1; e } else { match it.next() { Some((key, val)) => { let j = next; next += 1; if !rt::is_container(val) { continue; } (");
            self.lookup(&m.names);
            put!(self; ", key, val, j) } None => break } };\n");
            self.asked(m, Slot::Found);
            put!(self; "\n}\n");
        }
    }
}

/// A member's slot as the code at hand has it.
#[derive(Clone, Copy)]
enum Slot {
    /// In `slot`.
    Found,
    /// This one.
    Of(usize),
    /// None.
    None,
}

impl Put for Slot {
    #[inline]
    fn put(self, w: &mut Page) {
        match self {
            Slot::Found => put!(w; "slot"),
            Slot::Of(k) => put!(w; k, "u32"),
            Slot::None => put!(w; "u32::MAX"),
        }
    }
}

/// A comparison's sign.
#[inline]
fn sign(rel: Rel) -> &'static str {
    match rel {
        Rel::Le => "<=",
        Rel::Lt => "<",
        Rel::Ge => ">=",
        Rel::Gt => ">",
    }
}

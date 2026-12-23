//! The printer, the step the proof trusts: each construct of the tree as
//! one fixed Rust pattern, in the text `src/codegen/emit.rs` writes today
//! (names aside). Ordinary Rust, not seen by Verus.
use crate::compile::Module;
use crate::sem::LIMIT;
use crate::table::Table;
use crate::tree::*;
use std::fmt::Write;

#[derive(Default)]
pub struct P {
    statics: String,
    members: String,
    fresh: usize,
}

/// `c` as an expression on `v`, its calls made at the depth `d`.
fn expr(n: &Node, v: &str) -> String {
    match n {
        Node::True => "true".into(),
        Node::False => "false".into(),
        Node::Type(b) => format!("rt::type_matches({b}, {v})"),
        Node::Not(c) => format!("!{}", expr(c, v)),
        Node::Any(cs) => format!("({})", cs.iter().map(|c| expr(c, v)).collect::<Vec<_>>().join(" || ")),
        Node::Call { f, hops: 0, carry: true } => format!("f{f}({v}, d)"),
        Node::Call { f, hops, carry: true } => format!("f{f}({v}, d + {hops})"),
        Node::Call { f, .. } => format!("f{f}({v})"),
        _ => unreachable!("a statement"),
    }
}

impl P {
    /// `if !(c) { return false; }`.
    fn stmt(&mut self, n: &Node, v: &str, d: bool) -> String {
        match n {
            // An object's pass holds of any other value (the first version
            // left this test out, which no proof of the tree can see).
            Node::Two(_) | Node::Arms(_) | Node::Table(_) => format!("if {v}.is_object() {{\n{}}}\n", self.object(n, v, d)),
            Node::True => String::new(),
            Node::False => "return false;\n".into(),
            Node::All(cs) => cs.iter().map(|c| self.stmt(c, v, d)).collect(),
            Node::Items(c) => format!("if {v}.is_array() {{ for item in {v}.array_iter() {{ {}}} }}\n", self.stmt(c, "item", d)),
            _ => format!("if !({}) {{ return false; }}\n", expr(n, v)),
        }
    }

    fn object(&mut self, n: &Node, v: &str, d: bool) -> String {
        match n {
            Node::Two(t) => {
                let find = match &t.look {
                    Look::Match(names) => format!("match key {{ {}_ => u32::MAX }}", names.iter().enumerate().map(|(k, n)| format!("{n:?} => {k}u32, ")).collect::<String>()),
                    Look::Hash(h) => format!("{}.find(key)", self.table(h)),
                };
                let mut arms = String::new();
                for (ks, c) in &t.arms {
                    let ks: Vec<String> = ks.iter().map(|k| k.to_string()).collect();
                    let _ = writeln!(arms, "{} => {{ {}true }}", ks.join(" | "), self.stmt(c, "val", d));
                }
                let rest = self.stmt(&t.other, "val", d);
                let m = self.name("m");
                let (dp, da) = if d { (", d: u32", ", d") } else { ("", "") };
                let _ = writeln!(self.members, "fn {m}(slot: u32, val: rt::Value<'_>{dp}) -> bool {{\nmatch slot {{\n{arms}_ => {{ {rest}true }}\n}}\n}}");
                pass(v, &format!("let slot = {find};\nif slot != u32::MAX {{ seen |= 1u64 << slot; }}\n"), &format!("{m}(slot, val{da})"), &t.required, t.defer)
            }
            Node::Arms(t) => {
                let mut arms = String::new();
                for (k, (n, c)) in t.arms.iter().enumerate() {
                    let _ = writeln!(arms, "{n:?} => {{ seen |= {:#x}; {} }}", 1u64 << k, self.stmt(c, "val", d).trim_end());
                }
                let rest = self.stmt(&t.other, "val", d);
                // (With `required`, `emit.rs` defers containers here too.)
                format!("let mut seen = 0u64;\nfor (key, val) in {v}.object_iter() {{\nmatch key {{\n{arms}_ => {{ {rest} }}\n}}\n}}\n{}", required(&t.required))
            }
            Node::Table(t) => {
                let h = self.table(&t.table);
                let codes: Vec<String> = t.codes.iter().map(code).collect();
                let m = self.name("M");
                let _ = writeln!(self.statics, "static {m}: rt::Members = rt::Members {{ table: &{h}, codes: &[{}], rest: {}, required: &[{}] }};", codes.join(", "), code(&t.rest), if t.required.is_empty() { String::new() } else { format!("{:#x}", mask(&t.required)) });
                format!("if !rt::{}(&{m}, {v}, {}) {{ return false; }}\n", if t.required.is_empty() { "walk" } else { "walk_required" }, if d { "d" } else { "0" })
            }
            _ => unreachable!("not an object's pass"),
        }
    }

    fn name(&mut self, p: &str) -> String {
        self.fresh += 1;
        format!("{p}{}", self.fresh)
    }

    fn table(&mut self, t: &Table) -> String {
        let n = self.name("T");
        let _ = writeln!(self.statics, "static {n}: rt::Table = rt::Table {{ shift: {}, mask: {}, slots: &{:?}, heads: &{:?}, names: &{:?} }};", t.shift, t.mask, t.slots, t.heads, t.names);
        n
    }
}

/// `rt::Code`.
fn code(n: &Node) -> String {
    match n {
        Node::True => "rt::Code::Any".into(),
        Node::False => "rt::Code::Never".into(),
        Node::Type(b) => format!("rt::Code::Type({b})"),
        Node::Call { f, hops, carry: true } => format!("rt::Code::D(f{f}, {hops})"),
        Node::Call { f, .. } => format!("rt::Code::F(f{f})"),
        _ => unreachable!("a member's code is a test or a call"),
    }
}

fn mask(required: &[usize]) -> u64 {
    required.iter().fold(0, |w, r| w | 1 << r)
}

fn required(r: &[usize]) -> String {
    if r.is_empty() { String::new() } else { format!("if !(seen & {0:#x} == {0:#x}) {{ return false; }}\n", mask(r)) }
}

/// The two-stage loop (`walk.rs`), the lookup and the member's code in it.
fn pass(v: &str, look: &str, member: &str, req: &[usize], defer: bool) -> String {
    if !defer {
        return format!("let mut seen = 0u64;\nfor (key, val) in {v}.object_iter() {{\n{look}if !{member} {{ return false; }}\n}}\n{}", required(req));
    }
    format!("let mut seen = 0u64;\nlet mut def: [Option<(u32, rt::Value<'_>)>; 4] = [None; 4];\nlet (mut n, mut rest) = (0usize, usize::MAX);\nfor (j, (key, val)) in {v}.object_iter().enumerate() {{\n{look}if rt::is_container(val) {{ if n < 4 {{ def[n] = Some((slot, val)); n += 1; }} else if rest == usize::MAX {{ rest = j; }} continue; }}\nif !{member} {{ return false; }}\n}}\n{}for e in &def[..n] {{ let &Some((slot, val)) = e else {{ break }}; if !{member} {{ return false; }} }}\nif rest != usize::MAX {{ for (key, val) in {v}.object_iter().skip(rest) {{ if rt::is_container(val) {{ {look}if !{member} {{ return false; }} }} }} }}\n", required(req))
}

/// The module's text. The inlining attribute is this step's alone: any
/// choice prints the same tree.
pub fn module(m: &Module) -> String {
    let mut p = P::default();
    let mut fns = String::new();
    for (t, f) in m.ir.iter().enumerate() {
        let body = p.stmt(&f.body, "v", f.carry);
        let check = f.check.map_or(String::new(), |h| format!("if d + {h} >= {LIMIT} {{ return near(); }}\n"));
        let (dp, inc) = if f.carry { (", d: u32", "let d = d + 1;\n") } else { ("", "") };
        let _ = write!(fns, "fn f{t}(v: rt::Value<'_>{dp}) -> bool {{\n{check}{inc}{body}true\n}}\n");
    }
    format!("{}{}{fns}fn verdict(v: rt::Value<'_>) -> bool {{ let d = 0; {} }}\n", p.statics, p.members, expr(&m.entry, "v"))
}

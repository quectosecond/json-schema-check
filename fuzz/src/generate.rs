//! The generator: a schema of one of the three drafts and instances for it,
//! every choice read from the input's bytes, so that libFuzzer's mutations
//! change a schema's structure. Its choice 0 is always the smallest thing, so
//! an input that runs out ends the schema.
//!
//! It writes every keyword of every draft (now and then one the draft does
//! not have), references of every kind (to `$defs`, into them, by anchor, by
//! `$id`, dynamic), resources of their own, names of every length class the
//! runtime and the generator tell apart, and numbers in every spelling. A
//! reference back is written mostly where the instance has been entered since
//! ([`Gen::ref_target`]), because a cycle that is not entered is not run
//! ([`crate::cost`]). The instances draw half their names, strings and
//! numbers from the schema.

use json_schema_check::registry::{DRAFT_7, DRAFT_2019_09, DRAFT_2020_12};
use libfuzzer_sys::arbitrary::Unstructured;

use crate::case::BASE;

pub struct Generated {
    pub schema: String,
    pub instances: Vec<String>,
}

/// Names of every length class (up to 8 bytes, 9 to 16, longer), with pairs
/// that share their first and last eight bytes, and names that need escapes
/// in JSON or in a JSON Pointer.
pub const NAMES: &[&str] = &[
    "a",
    "b",
    "c",
    "x",
    "ab",
    "",
    "a/b",
    "m~n",
    "abcd",
    "abce",
    "abcdefg",
    "abcdefh",
    "abcdefgh",
    "abcdefgi",
    "abcdefghi",
    "abcdefghijklmnop",
    "abcdefghijklmnoq",
    "abcdefghijklmnopq",
    "abcdefgh-1-ijklmnop",
    "abcdefgh-2-ijklmnop",
    "\u{e9}",
    "\u{1F600}",
    "\"\\",
    "\n\u{1}",
    "$ref",
    "0",
    "1",
    "%25",
    "\u{27ea}f1\u{27eb}",
];

/// More names, for objects past 8 and past 64 of them.
const WIDE: usize = 80;

const STRINGS: &[&str] = &[
    "",
    "a",
    "b",
    "ab",
    "ba",
    "aab",
    "abc",
    "x-1",
    "2020-01-01",
    "A1_",
    " ",
    "\u{e9}",
    "\u{1F600}",
    "\u{1F600}\u{1F600}",
    "a\nb",
    "\u{2029}",
    "foo/bar",
    "0123456789abcdef0",
];

const PATTERNS: &[&str] = &[
    "^a",
    "b$",
    "^[ab]+$",
    "x",
    ".*",
    "",
    "^$",
    "^x-",
    "^.$",
    "\\u0061",
    "(?<=a)b",
    "^(a|ab)*c",
    "^[a-z0-9._-]+$",
    "[^/]+/.+",
    "a.*b",
    "^a$|^b$",
    "^\\d{4}-(0[1-9]|1[0-2])-01$",
    "\\s",
    "^\\p{L}+$",
    "^(?!x)",
    "^[^+#\\s.]*$",
    "^\\S{1,3}$",
    "(a|b)\\1",
];

const NUMBERS: &[&str] = &[
    "0",
    "1",
    "2",
    "3",
    "-1",
    "1.0",
    "2.5",
    "0.5",
    "-0.0",
    "-0",
    "1e0",
    "10e-1",
    "0.1",
    "0.3",
    "0.30000000000000004",
    "1e23",
    "100000000000000000000000",
    "9007199254740992",
    "9007199254740993",
    "9007199254740993.0",
    "9223372036854775807",
    "9223372036854775808",
    "-9223372036854775808",
    "-9223372036854775809",
    "18446744073709551615",
    "18446744073709551616",
    "1.8446744073709552e19",
    "170141183460469231731687303715884105727",
    "170141183460469231731687303715884105728",
    "1e308",
    "1.7976931348623157e308",
    "1e400",
    "10e399",
    "-1e400",
    "1e-400",
    "4.9e-324",
    "2.2250738585072014e-308",
    "0e999",
    "1.0000000000000000001",
    "1e65536",
    "1e99999999999999999999",
];

/// The bytes as choices.
pub struct Choices<'u, 'a>(pub &'u mut Unstructured<'a>);

impl Choices<'_, '_> {
    /// A number below `n`; 0 when the input has run out.
    pub fn below(&mut self, n: usize) -> usize {
        self.0.int_in_range(0..=n.max(1) - 1).unwrap_or(0)
    }

    /// True `p` times in a hundred; false when the input has run out.
    pub fn pct(&mut self, p: usize) -> bool {
        self.below(100) >= 100 - p
    }

    pub fn pick<T: Copy>(&mut self, xs: &[T]) -> T {
        xs[self.below(xs.len())]
    }

    pub fn done(&self) -> bool {
        self.0.is_empty()
    }

    fn digits(&mut self, most: usize) -> String {
        let n = 1 + self.below(most);
        (0..n)
            .map(|_| char::from(b'0' + self.below(10) as u8))
            .collect()
    }

    /// A number literal: one of [`NUMBERS`], or composed.
    pub fn number(&mut self) -> String {
        match self.below(4) {
            0 => self.below(5).to_string(),
            1 | 2 => self.pick(NUMBERS).to_string(),
            _ => self.composed(),
        }
    }

    /// A number literal composed of its parts, near the places where the
    /// reader and `num.rs` change form: 15 to 19 digits, 64 and 128 bits,
    /// `f64`'s range, exponents about 65,536 and past `i64`.
    pub fn composed(&mut self) -> String {
        let mut s = String::new();
        if self.pct(25) {
            s.push('-');
        }
        let int = match self.below(4) {
            0 => "0".to_string(),
            1 => self.digits(3),
            2 => self.digits(20),
            _ => {
                let mut d = self.digits(4);
                let zeros = self.below(40);
                d.push_str(&"0".repeat(zeros));
                d
            }
        };
        let int = int.trim_start_matches('0');
        s.push_str(if int.is_empty() { "0" } else { int });
        if self.pct(50) {
            s.push('.');
            let zeros = self.pick(&[0, 0, 0, 1, 5, 16, 30, 320]);
            s.push_str(&"0".repeat(zeros));
            s.push_str(&self.digits(19));
            if self.pct(20) {
                s.push_str("000");
            }
        }
        if self.pct(50) {
            s.push(self.pick(&['e', 'E']));
            s.push_str(self.pick(&["", "+", "-", "-"]));
            let e = match self.below(8) {
                0..=3 => self.below(30),
                4 => 300 + self.below(50),
                5 => 65_530 + self.below(12),
                6 => 2_147_483_640 + self.below(16),
                _ => 9_223_372_036_854_775_800 + self.below(16),
            };
            if self.pct(10) {
                s.push('0');
            }
            s.push_str(&e.to_string());
        }
        s
    }
}

/// `s` as a JSON string, at times every character escaped.
pub fn quoted(c: &mut Choices<'_, '_>, s: &str) -> String {
    if c.pct(5) {
        let units: String = s.encode_utf16().map(|u| format!("\\u{u:04x}")).collect();
        return format!("\"{units}\"");
    }
    quote(s)
}

/// `s` as a JSON string.
pub fn quote(s: &str) -> String {
    let mut out = Vec::new();
    smalti_json::write_str(s, &mut out);
    String::from_utf8(out).expect("the writer writes UTF-8")
}

/// What the instances draw from.
#[derive(Default)]
struct Pool {
    names: Vec<String>,
    /// JSON texts: the schema's constants and bounds.
    values: Vec<String>,
}

#[derive(Clone, Copy, PartialEq)]
enum Draft {
    D7,
    D2019,
    D2020,
}

struct Gen<'c, 'u, 'a> {
    c: &'c mut Choices<'u, 'a>,
    draft: Draft,
    defs: usize,
    /// The def being written (`usize::MAX`: the root).
    cur: usize,
    /// The instance was entered since the def or the resource began.
    entered: bool,
    /// Subschemas left to write.
    left: usize,
    ids: usize,
    dynamic: bool,
    /// Whether each def has an `$id`, and an anchor.
    marked: Vec<(bool, bool)>,
    pool: Pool,
}

/// A schema and its instances. A schema of a draft other than `dialect`
/// names it in `$schema`.
pub fn case(u: &mut Unstructured<'_>, dialect: &str) -> Generated {
    let mut c = Choices(u);
    let own = c.pct(30);
    let named = match c.below(3) {
        _ if !own => dialect,
        0 => DRAFT_2020_12,
        1 => DRAFT_2019_09,
        _ => DRAFT_7,
    };
    let draft = match named {
        DRAFT_7 => Draft::D7,
        DRAFT_2019_09 => Draft::D2019,
        _ => Draft::D2020,
    };
    let defs = c.below(5);
    let dynamic = c.pct(30);
    let marked: Vec<(bool, bool)> = (0..defs)
        .map(|_| (c.pct(25), draft != Draft::D7 && c.pct(25)))
        .collect();
    let left = 4 + c.below(60);
    let mut g = Gen {
        c: &mut c,
        draft,
        defs,
        cur: usize::MAX,
        entered: false,
        left,
        ids: 0,
        dynamic,
        marked,
        pool: Pool::default(),
    };
    let mut m = Members::default();
    if own {
        m.add("$schema", quote(named));
    }
    g.marks(&mut m);
    // The root before the defs, so that a short input has one.
    g.object(&mut m, 0);
    if defs > 0 {
        let mut texts = Vec::new();
        for d in 0..defs {
            g.cur = d;
            g.entered = false;
            let mut dm = Members::default();
            let (id, anchor) = g.marked[d];
            if id {
                dm.add("$id", format!("\"https://jsc.invalid/d{d}.json\""));
                g.marks(&mut dm);
            }
            if anchor {
                dm.add("$anchor", format!("\"a{d}\""));
            }
            let text = if dm.0.is_empty() && g.c.pct(50) {
                g.sub(1)
            } else {
                g.object(&mut dm, 1);
                dm.text()
            };
            texts.push(format!("\"d{d}\":{text}"));
        }
        let k = g.defs_kw();
        m.add(k, format!("{{{}}}", texts.join(",")));
    }
    let schema = m.text();
    let pool = std::mem::take(&mut g.pool);
    let n = 1 + c.below(4);
    let instances = (0..n).map(|_| value(&mut c, &pool, 0)).collect();
    Generated { schema, instances }
}

/// A value alone, with nothing to draw from.
pub fn any_value(c: &mut Choices<'_, '_>) -> String {
    value(c, &Pool::default(), 1)
}

/// A schema that nests deep and an instance to match, for the `bound` target:
/// a few defs, each a stack of keywords around references to one another,
/// below a member, an item or nothing at all, and an instance of up to 3,000
/// levels of the members and items they go through. References that consume
/// nothing are as likely as the rest.
pub fn deep(u: &mut Unstructured<'_>) -> Generated {
    let mut c = Choices(u);
    let defs = 1 + c.below(3);
    let mut texts = Vec::new();
    for d in 0..defs {
        texts.push(format!("\"d{d}\":{}", deep_sub(&mut c, defs, 0)));
    }
    let root = deep_sub(&mut c, defs, 1);
    let inner = root.strip_prefix('{').and_then(|r| r.strip_suffix('}'));
    let schema = match inner {
        Some(inner) if !inner.is_empty() => {
            format!("{{{inner},\"$defs\":{{{}}}}}", texts.join(","))
        }
        _ => format!(
            "{{\"$ref\":\"#/$defs/d0\",\"$defs\":{{{}}}}}",
            texts.join(",")
        ),
    };
    let instances = (0..1 + c.below(2)).map(|_| nested(&mut c)).collect();
    Generated { schema, instances }
}

fn deep_sub(c: &mut Choices<'_, '_>, defs: usize, depth: usize) -> String {
    if depth > 9 {
        return format!("{{\"$ref\":\"#/$defs/d{}\"}}", c.below(defs));
    }
    let next = |c: &mut Choices<'_, '_>| deep_sub(c, defs, depth + 1);
    // A sibling that asks nothing more of the instance's depth.
    let flat = |c: &mut Choices<'_, '_>| {
        c.pick(&[
            "true",
            "false",
            "{\"type\":\"object\"}",
            "{\"type\":\"integer\"}",
            "{\"required\":[\"b\"]}",
            "{\"maxProperties\":1}",
        ])
    };
    let list = |c: &mut Choices<'_, '_>| {
        let s = next(c);
        match c.below(4) {
            0 | 1 => format!("[{s}]"),
            2 => format!("[{s},{}]", flat(c)),
            _ => format!("[{},{s}]", flat(c)),
        }
    };
    match c.below(16) {
        0..=2 => format!("{{\"$ref\":\"#/$defs/d{}\"}}", c.below(defs)),
        3 | 4 => {
            let (k, more) = (c.pick(&["a", "b"]), c.pick(&["", ",\"required\":[\"a\"]"]));
            format!("{{\"properties\":{{\"{k}\":{}}}{more}}}", next(c))
        }
        5 => format!("{{\"items\":{}}}", next(c)),
        6 => format!("{{\"additionalProperties\":{}}}", next(c)),
        7 => format!("{{\"allOf\":{}}}", list(c)),
        8 => format!("{{\"anyOf\":{}}}", list(c)),
        9 => format!("{{\"oneOf\":{}}}", list(c)),
        10 => format!("{{\"not\":{}}}", next(c)),
        11 => {
            let (s, t, e) = (next(c), flat(c), flat(c));
            format!("{{\"if\":{s},\"then\":{t},\"else\":{e}}}")
        }
        12 => {
            let (s, t) = (next(c), flat(c));
            let k = c.pick(&["then", "else"]);
            format!("{{\"if\":{t},\"{k}\":{s}}}")
        }
        13 => {
            let counts = c.pick(&[
                "",
                ",\"minContains\":0",
                ",\"maxContains\":0,\"minContains\":0",
                ",\"maxContains\":1",
            ]);
            format!("{{\"contains\":{}{counts}}}", next(c))
        }
        14 if c.pct(50) => {
            let k = c.pick(&["unevaluatedProperties", "unevaluatedItems"]);
            format!("{{\"anyOf\":{},\"{k}\":{}}}", list(c), flat(c))
        }
        14 => format!("{{\"patternProperties\":{{\"^a\":{}}}}}", next(c)),
        _ => flat(c).to_string(),
    }
}

/// An instance nested by a short sequence of members and items over and over,
/// to a depth near the bound's or far from it, with something at its end.
fn nested(c: &mut Choices<'_, '_>) -> String {
    let steps: Vec<(&str, &str)> = (0..1 + c.below(3))
        .map(|_| {
            c.pick(&[
                ("{\"a\":", "}"),
                ("[", "]"),
                ("{\"b\":", "}"),
                ("{\"b\":1,\"a\":", "}"),
                ("[1,", "]"),
            ])
        })
        .collect();
    let depth = match c.below(6) {
        0 => c.below(20),
        // Where 1 to 7 evaluations a level meet 4,096.
        1..=4 => 4_096 / (1 + c.below(7)) + c.below(12),
        _ => c.below(3_000),
    };
    let depth = depth.saturating_sub(8).min(3_000);
    let mut s = String::new();
    for i in 0..depth {
        s.push_str(steps[i % steps.len()].0);
    }
    s.push_str(c.pick(&["1", "\"x\"", "{}", "[]", "{\"b\":1}", "null"]));
    for i in (0..depth).rev() {
        s.push_str(steps[i % steps.len()].1);
    }
    s
}

/// An object's members, each name once.
#[derive(Default)]
struct Members(Vec<(String, String)>);

impl Members {
    fn has(&self, k: &str) -> bool {
        self.0.iter().any(|(n, _)| n == k)
    }

    fn add(&mut self, k: &str, v: String) {
        if !self.has(k) {
            self.0.push((k.to_string(), v));
        }
    }

    fn text(&self) -> String {
        let ms: Vec<String> = self
            .0
            .iter()
            .map(|(k, v)| format!("{}:{v}", quote(k)))
            .collect();
        format!("{{{}}}", ms.join(","))
    }
}

/// A name: a listed one or, for a wide object, one of [`WIDE`].
fn name(c: &mut Choices<'_, '_>) -> String {
    match c.pct(20) {
        true => format!("k{}", c.below(WIDE)),
        false => c.pick(NAMES).to_string(),
    }
}

/// A value for an instance or a constant.
fn value(c: &mut Choices<'_, '_>, pool: &Pool, depth: usize) -> String {
    if !pool.values.is_empty() && c.pct(20) {
        let i = c.below(pool.values.len());
        return pool.values[i].clone();
    }
    let kinds = if depth >= 4 || c.done() { 5 } else { 9 };
    match c.below(kinds) {
        0 | 1 => c.number(),
        2 => c.pick(&["null", "true", "false"]).to_string(),
        3 | 4 => {
            let s = c.pick(STRINGS);
            quoted(c, s)
        }
        5 | 6 => {
            // Past 16 items `uniqueItems` changes its way.
            let n = if c.pct(10) {
                14 + c.below(8)
            } else {
                c.below(5)
            };
            let mut items: Vec<String> = Vec::new();
            for _ in 0..n {
                items.push(if n > 8 {
                    c.number()
                } else {
                    value(c, pool, depth + 1)
                });
            }
            format!("[{}]", items.join(","))
        }
        _ => {
            let mut m = Members::default();
            if c.pct(4) {
                for k in 0..62 + c.below(WIDE - 62) {
                    m.add(&format!("k{k}"), "1".into());
                }
            }
            let mut n = c.below(6);
            if c.pct(25) {
                // Most of the schema's names at once.
                for k in &pool.names {
                    if c.pct(75) {
                        m.add(k, value(c, pool, depth + 2));
                    }
                }
                n /= 2;
            }
            for _ in 0..n {
                let k = if !pool.names.is_empty() && c.pct(60) {
                    let i = c.below(pool.names.len());
                    pool.names[i].clone()
                } else {
                    name(c)
                };
                let v = value(c, pool, depth + 1);
                // Now and then a name twice, which the validator's own
                // options refuse and a caller's may not.
                if m.has(&k) && c.pct(10) {
                    m.0.push((k, v));
                } else {
                    m.add(&k, v);
                }
            }
            m.text()
        }
    }
}

const ASSERTIONS: &[&str] = &[
    "type",
    "const",
    "enum",
    "minimum",
    "maximum",
    "exclusiveMinimum",
    "exclusiveMaximum",
    "multipleOf",
    "minLength",
    "maxLength",
    "pattern",
    "minItems",
    "maxItems",
    "uniqueItems",
    "minProperties",
    "maxProperties",
    "required",
    "dependentRequired",
    "format",
];

const APPLICATORS: &[&str] = &[
    "properties",
    "items",
    "anyOf",
    "oneOf",
    "allOf",
    "not",
    "if",
    "$ref",
    "patternProperties",
    "additionalProperties",
    "prefixItems",
    "contains",
    "propertyNames",
    "dependentSchemas",
    "unevaluatedProperties",
    "unevaluatedItems",
    "dynamic",
    "tagged",
    "properties",
    "unevaluatedProperties",
];

const TYPES: &[&str] = &[
    "object", "array", "string", "integer", "number", "null", "boolean",
];

impl Gen<'_, '_, '_> {
    fn defs_kw(&self) -> &'static str {
        match self.draft {
            Draft::D7 => "definitions",
            _ => "$defs",
        }
    }

    /// A resource's dynamic anchor.
    fn marks(&mut self, m: &mut Members) {
        if self.dynamic && self.c.pct(75) {
            match self.draft {
                Draft::D2020 => m.add("$dynamicAnchor", "\"node\"".into()),
                Draft::D2019 => m.add("$recursiveAnchor", "true".into()),
                Draft::D7 => {}
            }
        }
    }

    /// Where a reference goes: a def, any once the instance is entered,
    /// otherwise a later one, so that most schemas have no cycle that stays
    /// at the instance.
    fn ref_target(&mut self) -> String {
        let free = self.entered || self.c.pct(2);
        let lo = match self.cur {
            usize::MAX => 0,
            _ if free => 0,
            d => d + 1,
        };
        if lo >= self.defs {
            return match free {
                true => self.c.pick(&["#", BASE, "s.json"]).to_string(),
                // Nothing to refer to but what is always there.
                false => format!("{}#", self.meta()),
            };
        }
        let d = lo + self.c.below(self.defs - lo);
        let k = self.defs_kw();
        let (id, anchor) = self.marked[d];
        let base = match id {
            true => format!("https://jsc.invalid/d{d}.json"),
            false => BASE.to_string(),
        };
        // Right below the root's own resource a reference may be relative.
        let here = self.ids == 0 && (self.cur == usize::MAX || !self.marked[self.cur].0);
        match self.c.below(12) {
            7 if here => format!("#/{k}/d{d}"),
            8 if anchor => format!("{base}#a{d}"),
            9 if id => base,
            10 if free => "#".into(),
            10 if k == "$defs" => format!("{BASE}#/%24defs/d{d}"),
            11 if self.c.pct(10) => format!("{BASE}#/{k}/d{d}/not"),
            _ => format!("{BASE}#/{k}/d{d}"),
        }
    }

    fn meta(&self) -> &'static str {
        match self.draft {
            Draft::D7 => DRAFT_7,
            Draft::D2019 => DRAFT_2019_09,
            Draft::D2020 => DRAFT_2020_12,
        }
    }

    fn names(&mut self, most: usize) -> Vec<String> {
        let mut n = 1 + self.c.below(most);
        let mut v: Vec<String> = Vec::new();
        if self.c.pct(8) {
            // Past 8 names the generator switches, past 64 it keeps a set.
            n = self.c.pick(&[9, 12, 40, 66]);
            v = (0..n).map(|k| format!("k{k}")).collect();
            n = 1;
        }
        for _ in 0..n {
            let k = name(self.c);
            if !v.contains(&k) {
                v.push(k);
            }
        }
        for k in &v {
            if self.pool.names.len() < 100 && !self.pool.names.contains(k) {
                self.pool.names.push(k.clone());
            }
        }
        v
    }

    fn constant(&mut self) -> String {
        let v = value(self.c, &Pool::default(), 2);
        self.pool.values.push(v.clone());
        v
    }

    fn assertion(&mut self, m: &mut Members) {
        let kw = self.c.pick(ASSERTIONS);
        let v = match kw {
            "type" => {
                let n = if self.c.pct(30) { 2 } else { 1 };
                let ts: Vec<String> = (0..n)
                    .map(|_| format!("\"{}\"", self.c.pick(TYPES)))
                    .collect();
                match n {
                    1 => ts[0].clone(),
                    _ => format!("[{}]", ts.join(",")),
                }
            }
            "const" => self.constant(),
            "enum" => {
                let n = if self.c.pct(10) {
                    9 + self.c.below(8)
                } else {
                    1 + self.c.below(4)
                };
                let vs: Vec<String> = (0..n).map(|_| self.constant()).collect();
                format!("[{}]", vs.join(","))
            }
            "minimum" | "maximum" | "exclusiveMinimum" | "exclusiveMaximum" => {
                let n = self.c.number();
                self.pool.values.push(n.clone());
                n
            }
            "multipleOf" => {
                let n = self.c.number();
                n.trim_start_matches('-').to_string()
            }
            "pattern" => {
                let p = self.c.pick(PATTERNS);
                quote(p)
            }
            "uniqueItems" => self.c.pick(&["true", "true", "false"]).to_string(),
            "required" => {
                let ns: Vec<String> = self.names(3).iter().map(|n| quote(n)).collect();
                format!("[{}]", ns.join(","))
            }
            "dependentRequired" => {
                let ps: Vec<String> = self
                    .names(2)
                    .iter()
                    .map(|n| format!("{}:{}", quote(n), self.list_of_names()))
                    .collect();
                format!("{{{}}}", ps.join(","))
            }
            "format" => self.c.pick(&["\"email\"", "\"date\"", "\"x\\\"y\""]).into(),
            _ => self
                .c
                .pick(&["0", "1", "2", "3", "2.0", "1e0", "4", "17", "1e30"])
                .to_string(),
        };
        let kw = match (kw, self.draft) {
            ("dependentRequired", Draft::D7) => "dependencies",
            _ => kw,
        };
        m.add(kw, v);
    }

    fn list_of_names(&mut self) -> String {
        let n = self.c.below(3);
        let ns: Vec<String> = (0..n).map(|_| quote(&name(self.c))).collect();
        format!("[{}]", ns.join(","))
    }

    /// A subschema of a value within the instance.
    fn enter(&mut self, depth: usize) -> String {
        let was = std::mem::replace(&mut self.entered, true);
        let s = self.sub(depth + 1);
        self.entered = was;
        s
    }

    fn list(&mut self, depth: usize, enter: bool) -> String {
        let n = 1 + self.c.below(3);
        let subs: Vec<String> = (0..n)
            .map(|_| match enter {
                true => self.enter(depth),
                false => self.sub(depth + 1),
            })
            .collect();
        format!("[{}]", subs.join(","))
    }

    fn sub(&mut self, depth: usize) -> String {
        if self.left == 0 || depth > 7 || self.c.done() {
            return self.c.pick(&["true", "false", "{}"]).to_string();
        }
        self.left -= 1;
        match self.c.below(12) {
            0 => "true".into(),
            1 => "false".into(),
            2 => "{}".into(),
            3 | 4 => {
                let mut m = Members::default();
                m.add("$ref", quote(&self.ref_target()));
                m.text()
            }
            5 => {
                let mut m = Members::default();
                m.add("type", format!("\"{}\"", self.c.pick(TYPES)));
                m.text()
            }
            _ => {
                let mut m = Members::default();
                let was = self.entered;
                if self.draft != Draft::D7 && self.c.pct(6) {
                    self.ids += 1;
                    m.add("$id", format!("\"https://jsc.invalid/n{}.json\"", self.ids));
                    self.marks(&mut m);
                    // `#` is now here.
                    self.entered = false;
                }
                self.object(&mut m, depth);
                self.entered = was;
                m.text()
            }
        }
    }

    /// The keywords of an object schema, added to `m`.
    fn object(&mut self, m: &mut Members, depth: usize) {
        let n = 1 + self.c.below(5);
        for _ in 0..n {
            if self.c.pct(45) || depth > 6 {
                self.assertion(m);
            } else {
                self.applicator(m, depth);
            }
        }
    }

    fn applicator(&mut self, m: &mut Members, depth: usize) {
        let kw = self.c.pick(APPLICATORS);
        if m.has(kw) {
            return;
        }
        match kw {
            "properties" | "dependentSchemas" | "patternProperties" => {
                let names = match kw {
                    "patternProperties" => {
                        let mut v: Vec<String> = Vec::new();
                        for _ in 0..1 + self.c.below(3) {
                            let p = self.c.pick(PATTERNS).to_string();
                            if !v.contains(&p) {
                                v.push(p);
                            }
                        }
                        v
                    }
                    _ => self.names(4),
                };
                let ps: Vec<String> = names
                    .iter()
                    .map(|n| {
                        let s = match kw {
                            "dependentSchemas" => self.sub(depth + 1),
                            _ => self.enter(depth),
                        };
                        format!("{}:{s}", quote(n))
                    })
                    .collect();
                let kw = match (kw, self.draft) {
                    ("dependentSchemas", Draft::D7) => "dependencies",
                    _ => kw,
                };
                m.add(kw, format!("{{{}}}", ps.join(",")));
            }
            "items" if self.draft != Draft::D2020 && self.c.pct(50) => {
                m.add("items", self.list(depth, true));
                if self.c.pct(60) {
                    let s = self.enter(depth);
                    m.add("additionalItems", s);
                }
            }
            "prefixItems" => m.add(kw, self.list(depth, true)),
            "contains" => {
                let s = self.enter(depth);
                m.add(kw, s);
                if self.c.pct(30) {
                    m.add("minContains", self.c.below(4).to_string());
                }
                if self.c.pct(30) {
                    m.add("maxContains", self.c.below(4).to_string());
                }
            }
            "allOf" | "anyOf" | "oneOf" => m.add(kw, self.list(depth, false)),
            "not" => {
                let s = self.sub(depth + 1);
                m.add(kw, s);
            }
            "if" => {
                let s = self.sub(depth + 1);
                m.add(kw, s);
                if self.c.pct(80) {
                    let s = self.sub(depth + 1);
                    m.add("then", s);
                }
                if self.c.pct(60) {
                    let s = self.sub(depth + 1);
                    m.add("else", s);
                }
            }
            // Alternatives told apart by a member's value: the dispatch.
            "tagged" => {
                let tag = name(self.c);
                self.pool.names.push(tag.clone());
                let n = 2 + self.c.below(3);
                let alts: Vec<String> = (0..n)
                    .map(|_| {
                        let v = self.constant();
                        let mut a = Members::default();
                        let test = match self.c.below(3) {
                            0 => format!("{{\"const\":{v}}}"),
                            1 => format!("{{\"enum\":[{v},{}]}}", self.constant()),
                            _ => format!("{{\"type\":\"string\",\"const\":{v}}}"),
                        };
                        a.add("properties", format!("{{{}:{test}}}", quote(&tag)));
                        if self.c.pct(70) {
                            a.add("required", format!("[{}]", quote(&tag)));
                        }
                        self.object(&mut a, depth + 2);
                        a.text()
                    })
                    .collect();
                let kw = self.c.pick(&["oneOf", "anyOf"]);
                m.add(kw, format!("[{}]", alts.join(",")));
            }
            "$ref" => m.add(kw, quote(&self.ref_target())),
            "dynamic" => match self.draft {
                Draft::D2020 => {
                    let to = match self.entered && self.c.pct(80) {
                        true => "#node".to_string(),
                        false => self.ref_target(),
                    };
                    m.add("$dynamicRef", quote(&to));
                }
                Draft::D2019 if self.entered => m.add("$recursiveRef", "\"#\"".into()),
                _ => {}
            },
            // additionalProperties, items, propertyNames, unevaluated*
            _ => {
                let s = self.enter(depth);
                m.add(kw, s);
            }
        }
    }
}

//! The generator: schemas of the three drafts over every keyword the
//! validator reads, written for these comparisons (the generators of
//! `codegen-tests/diff/`, which are run too, were weighted for what a
//! generator of code gets wrong), and instances made to fit each schema,
//! then changed in one or two places.

use super::json::{Rng, J};
use super::refs::{subs, Refs};
use super::Dr;

pub const BASE: &str = "https://jsc.invalid/s.json";
pub const EXT: &str = "https://jsc.invalid/ext/x.json";

/// Member names: short ones that collide often, and ones that need
/// escaping in a pointer, in a URI fragment or in JSON.
pub const NAMES: &[&str] = &[
    "a",
    "b",
    "c",
    "ab",
    "foo",
    "bar",
    "a",
    "b",
    "c",
    "x-1",
    "",
    "a/b",
    "m~n",
    "c%d",
    "e^f",
    "é",
    "e\u{301}",
    "\u{1F600}",
    "k\"l",
    "0",
    "1",
    "$ref",
    "properties",
    "__proto__",
    "a b",
    "A",
    "\n",
];
pub const STRS: &[&str] = &[
    "",
    "a",
    "b",
    "ab",
    "abc",
    "foo",
    "bar",
    "é",
    "e\u{301}",
    "\u{1F600}",
    "\u{1F600}\u{1F600}",
    "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}",
    "a\n",
    "\n",
    "\0",
    "1",
    "null",
    "A",
    "ABC",
    "\u{2028}",
    " ",
    "a b",
    "\u{FEFF}",
    "ß",
    "\u{3b1}\u{3b2}",
    "\u{FFFF}",
    "\u{10FFFF}",
    "0a",
];
/// Numbers in the spellings and at the sizes where readings differ.
pub const NUMS: &[&str] = &[
    "0",
    "1",
    "2",
    "3",
    "-1",
    "0",
    "1",
    "2",
    "3",
    "1.0",
    "2.0",
    "1e0",
    "10",
    "1.5",
    "0.5",
    "-0",
    "-0.0",
    "0.0",
    "1e2",
    "100",
    "100.0",
    "0.1",
    "0.2",
    "0.3",
    "0.30000000000000004",
    "1e-7",
    "0.01",
    "4.35",
    "19.99",
    "9007199254740991",
    "9007199254740992",
    "9007199254740993",
    "9007199254740992.0",
    "9223372036854775807",
    "9223372036854775808",
    "-9223372036854775808",
    "-9223372036854775809",
    "18446744073709551615",
    "18446744073709551616",
    "1e19",
    "1e18",
    "1e22",
    "1e23",
    "123456789012345678901234567890",
    "1e300",
    "1.7976931348623157e308",
    "5e-324",
    "1e-300",
    "-1.5",
    "2.5",
    "1E1",
    "1e+1",
    "12345678.9",
    "0.0001",
];
/// Patterns, each with strings that match or nearly do.
pub const PATTERNS: &[(&str, &[&str])] = &[
    ("^a", &["a", "ab", "ba"]),
    ("a$", &["a", "ba", "a\n", "ab"]),
    ("^ab$", &["ab", "ab\n", "abc"]),
    ("^[a-c]+$", &["abc", "abd", ""]),
    ("b", &["abc", "ac"]),
    ("^$", &["", "\n", " "]),
    ("", &["", "x"]),
    ("^\\d+$", &["12", "\u{664}\u{662}", "", "1a"]),
    ("^\\w+$", &["ab_1", "é", "a-b", "\u{17f}", "\u{212a}"]),
    ("^\\W$", &["é", "-", "a", "_"]),
    (
        "^\\s$",
        &[
            " ", "\u{a0}", "\u{FEFF}", "\u{85}", "\u{180e}", "\u{2028}", "a",
        ],
    ),
    ("^\\S$", &["a", "\u{FEFF}", "\u{85}", " ", "\u{200b}"]),
    ("^\\p{L}+$", &["é", "abc", "a1", "\u{3b1}\u{3b2}"]),
    ("^\\p{Lu}$", &["A", "a", "É"]),
    ("^\\p{Script=Greek}+$", &["\u{3b1}\u{3b2}", "ab"]),
    ("^\\p{Letter}\\P{L}$", &["a1", "ab"]),
    ("^\\p{ASCII}*$", &["ab", "é"]),
    ("^(?!x)", &["x", "ax", ""]),
    ("^(?=a)\\w{2}$", &["ab", "ba", "a"]),
    ("(?<=a)b", &["ab", "bb"]),
    ("(?<!a)b", &["ab", "bb", "b"]),
    ("^(a|b)\\1$", &["aa", "ab", "bb"]),
    ("^(?:ab|a)(?:c|bcd)$", &["abcd", "ac", "abc"]),
    ("^a{2,3}$", &["a", "aa", "aaa", "aaaa"]),
    ("^a{2}$", &["a", "aa", "aaa"]),
    ("^a{2,}?b", &["ab", "aab"]),
    ("^\\u0061\\x62$", &["ab", "a"]),
    ("^\\u{1F600}$", &["\u{1F600}", "u"]),
    ("^[\u{1F600}-\u{1F610}]$", &["\u{1F600}", "a"]),
    ("^[^a]$", &["b", "a", "\n", "\u{1F600}"]),
    ("^[^\\n]*$", &["ab", "a\n"]),
    ("^[\\w-]+$", &["a-b", "a b"]),
    ("^[\\w.]+$", &["a.b", "a-b"]),
    ("^[a\\-z]$", &["-", "b", "a"]),
    ("^\\t\\/\\.$", &["\t/.", "t/."]),
    ("^(a+)+$", &["aaaa", "aaab"]),
    ("^\\S*$", &["ab", "a b", "\u{FEFF}"]),
    ("^(foo|bar)$", &["foo", "bar", "foobar", "foo\n"]),
    ("(^|/)a$", &["a", "/a", "ba"]),
    ("^a|b$", &["ax", "xb", "x"]),
    ("^\\$ref$", &["$ref", "ref"]),
    ("^[^\\W_]$", &["a", "_", "é"]),
    ("^[\\s\\S]$", &["\n", "ab", "\u{1F600}"]),
];
/// Patterns the engines may read differently, or that ECMA-262 refuses: rare in a
/// schema, so that they hide nothing else, and always among `pattern`'s.
pub const ODD: &[(&str, &[&str])] = &[
    (".", &["", "\n", "\r", "\u{2028}", "a", "\u{85}"]),
    ("^.$", &["a", "\u{1F600}", "e\u{301}", "\n", "é"]),
    ("^..$", &["ab", "\u{1F600}", "e\u{301}"]),
    ("^\\D$", &["a", "\u{664}", "1"]),
    ("\\bfoo\\b", &["a foo b", "afoo", "éfoo", "foo"]),
    ("\\Bfoo", &["afoo", "foo", "éfoo"]),
    ("^(?<n>a)\\k<n>$", &["aa", "a", "ab"]),
    ("^\\ud83d\\ude00$", &["\u{1F600}", "u"]),
    ("[^]", &["", "a", "\n"]),
    ("[]", &["", "a"]),
    ("^[\\b]$", &["\u{8}", "b"]),
    ("^\\cA$", &["\u{1}", "A"]),
    ("^\\0$", &["\0", "0"]),
    ("^[[:alpha:]]$", &["a:]", ":]", "a]"]),
    ("^[a&&b]$", &["a", "&", "b"]),
    ("(?i:a)", &["A", "a", "b"]),
    ("^\\p{RGI_Emoji}$", &["\u{1F600}"]),
    ("a{", &["a{"]),
    ("^\\-$", &["-"]),
    ("}", &["}"]),
    ("\\Aa", &["a", "Aa"]),
    ("a\\z", &["a", "az"]),
    ("(?i)a", &["A"]),
    ("(", &["("]),
];
const TYPES: &[&str] = &[
    "null", "boolean", "integer", "number", "string", "array", "object",
];

fn strings_for(p: &str) -> Option<&'static (&'static str, &'static [&'static str])> {
    PATTERNS.iter().chain(ODD).find(|x| x.0 == p)
}

fn some_pattern(r: &mut Rng) -> &'static str {
    match r.pct(1) {
        true => r.pick(ODD).0,
        false => r.pick(PATTERNS).0,
    }
}

/// A pattern by itself, with strings for it.
pub fn pattern(r: &mut Rng) -> (String, Vec<String>) {
    const ATOMS: &[&str] = &[
        "a",
        "b",
        "c",
        "é",
        "\u{1F600}",
        "1",
        "_",
        "-",
        " ",
        ".",
        "\\d",
        "\\D",
        "\\w",
        "\\W",
        "\\s",
        "\\S",
        "[ab]",
        "[^a]",
        "[a-c]",
        "[^\\d]",
        "[\\w-]",
        "[\\s\\S]",
        "[é-ü]",
        "[^\\W\\d]",
        "\\n",
        "\\.",
        "\\/",
        "\\x61",
        "\\u0062",
        "\\u{63}",
        "\\p{L}",
        "\\P{L}",
        "\\p{Lu}",
        "\\p{Nd}",
        "[\\p{L}1]",
        "\\p{Script=Latin}",
        "\\p{ASCII}",
        "\\p{Alphabetic}",
        "\\t",
        "\\$",
        "\\^",
        "\\[",
        "\\\\",
        "\\p{Emoji}",
        "[^\\p{L}]",
        "[.]",
        "[$]",
        "[a^]",
        "[\\]]",
        "[+*]",
    ];
    const TIMES: &[&str] = &[
        "*", "+", "?", "{2}", "{1,2}", "{1,}", "*?", "+?", "??", "{0,1}", "{0}",
    ];
    fn alt(r: &mut Rng, depth: usize) -> String {
        let n = if r.pct(75) { 1 } else { 2 + r.below(2) };
        (0..n).map(|_| seq(r, depth)).collect::<Vec<_>>().join("|")
    }
    fn seq(r: &mut Rng, depth: usize) -> String {
        let mut o = String::new();
        for _ in 0..r.below(4) + (depth == 0) as usize {
            match r.below(if depth < 3 { 14 } else { 9 }) {
                9 | 10 => o.push_str(&format!("({})", alt(r, depth + 1))),
                11 => o.push_str(&format!("(?:{})", alt(r, depth + 1))),
                12 => {
                    let l = *r.pick(&["(?=", "(?!", "(?<=", "(?<!"]);
                    o.push_str(&format!("{l}{})", alt(r, depth + 1)));
                    continue;
                }
                13 => {
                    o.push_str(r.pick(&["^", "$", "\\b", "\\B"]));
                    continue;
                }
                _ => o.push_str(r.pick(ATOMS)),
            }
            if r.pct(35) {
                o.push_str(r.pick(TIMES));
            }
        }
        o
    }
    const CHARS: &[char] = &[
        'a',
        'b',
        'c',
        'a',
        'b',
        'A',
        '1',
        '_',
        '-',
        ' ',
        '\n',
        '\r',
        '.',
        '/',
        'é',
        'É',
        '\u{1F600}',
        '\u{2028}',
        '\u{85}',
        '\u{FEFF}',
        '\u{664}',
        '\u{17F}',
        '\u{212A}',
        '$',
        '^',
        '\\',
        '[',
        ']',
        '\t',
    ];
    let some = |r: &mut Rng| -> String { (0..r.below(6)).map(|_| *r.pick(CHARS)).collect() };
    if r.pct(10) {
        let list = if r.pct(60) { ODD } else { PATTERNS };
        let x = r.pick(list);
        let mut v: Vec<String> = x.1.iter().map(|s| s.to_string()).collect();
        v.extend((0..10).map(|_| some(r)));
        return (x.0.to_string(), v);
    }
    let mut p = alt(r, 0);
    if r.pct(40) {
        p.insert(0, '^');
    }
    if r.pct(40) {
        p.push('$');
    }
    // Three in four without the characters the engines are known to differ
    // on, so that another difference shows.
    let v: Vec<String> = (0..30).map(|_| some(r)).collect();
    if r.pct(25) {
        return (p, v);
    }
    let edge = p.contains("\\b") || p.contains("\\B") || p.contains("(?");
    let v = v
        .iter()
        .map(|s| {
            s.chars()
                .filter(|&c| {
                    !"\r\u{2028}".contains(c) && (c.is_ascii() || !edge || c == '\u{1F600}')
                })
                .collect()
        })
        .collect();
    (p, v)
}

fn obj(m: Vec<(&str, J)>) -> J {
    J::Obj(m.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

/// Any value.
pub fn value(r: &mut Rng, depth: usize) -> J {
    match r.below(if depth >= 3 { 7 } else { 11 }) {
        0 => J::Null,
        1 => J::Bool(r.pct(50)),
        2..=4 => J::n(r.pick(NUMS)),
        5 | 6 => J::s(r.pick(STRS)),
        7 | 8 => J::Arr((0..r.below(5)).map(|_| value(r, depth + 1)).collect()),
        _ => {
            let mut o = J::Obj(Vec::new());
            for _ in 0..r.below(5) {
                let k = *r.pick(NAMES);
                o.set(k, value(r, depth + 1));
            }
            o
        }
    }
}

/// A schema planned before it is written, so that references may name it.
struct Target {
    /// Its document or enclosing resource, and its pointer there.
    holder: String,
    pointer: String,
    id: Option<String>,
    anchor: Option<String>,
}

pub struct Gen<'r> {
    pub r: &'r mut Rng,
    pub draft: Dr,
    targets: Vec<Target>,
    base: String,
    ids: usize,
    dynamic: bool,
    /// References wanted at all.
    refs: bool,
    /// Malformed keywords wanted.
    broken: bool,
    /// A keyword left out: in most 2019-09 schemas `contains` or
    /// `unevaluatedItems`, on which `jsonschema` is known to differ when
    /// they meet.
    without: &'static str,
}

pub fn escape(k: &str, r: &mut Rng) -> String {
    let t = k.replace('~', "~0").replace('/', "~1");
    let mut o = String::new();
    for c in t.chars() {
        // What a URI's fragment may not hold is percent-encoded; at times
        // what it may hold is too.
        let plain = c.is_ascii_alphanumeric() || "-._~!$&'()*+,;=:@/?".contains(c);
        if plain && !(c == '~' && r.pct(3)) {
            o.push(c);
        } else {
            let mut b = [0; 4];
            for x in c.encode_utf8(&mut b).bytes() {
                o.push_str(&format!("%{x:02X}"));
            }
        }
    }
    o
}

impl<'r> Gen<'r> {
    /// The documents of one case, the first the root.
    pub fn case(r: &'r mut Rng, draft: Dr) -> Vec<(String, J)> {
        let refs = r.pct(65);
        let mut g = Gen {
            draft,
            targets: Vec::new(),
            base: String::new(),
            ids: 0,
            dynamic: r.pct(35),
            refs,
            broken: r.pct(5),
            without: match draft {
                Dr::D2019 if r.pct(95) => r.pick(&["contains", "unevaluatedItems"]),
                _ => "",
            },
            r,
        };
        let two = refs && g.r.pct(20);
        let docs: Vec<&str> = if two { vec![BASE, EXT] } else { vec![BASE] };
        // Plan the definitions of every document first.
        let mut plans: Vec<Vec<(String, usize)>> = Vec::new();
        for d in &docs {
            let mut p = Vec::new();
            let n = if refs { 1 + g.r.below(4) } else { 0 };
            for _ in 0..n {
                let name = if g.r.pct(70) {
                    format!("d{}", p.len())
                } else {
                    (*g.r.pick(NAMES)).to_string()
                };
                if p.iter().any(|(n, _)| *n == name) {
                    continue;
                }
                let k = g.targets.len();
                let id =
                    g.r.pct(25)
                        .then(|| format!("https://jsc.invalid/r{k}.json"));
                let anchor = g.r.pct(25).then(|| format!("k{k}"));
                let kw = if draft == Dr::D7 {
                    "definitions"
                } else {
                    "$defs"
                };
                let pointer = format!("/{kw}/{}", escape(&name, g.r));
                g.targets.push(Target {
                    holder: d.to_string(),
                    pointer,
                    id,
                    anchor,
                });
                p.push((name, k));
            }
            plans.push(p);
        }
        docs.iter()
            .zip(plans)
            .map(|(d, p)| (d.to_string(), g.document(d, p)))
            .collect()
    }

    fn document(&mut self, uri: &str, plan: Vec<(String, usize)>) -> J {
        self.base = uri.to_string();
        let mut m = Vec::new();
        if self.r.pct(70) {
            m.push(("$schema".to_string(), J::s(self.draft.uri())));
        }
        if self.r.pct(20) {
            m.push(("$id".to_string(), J::s(uri)));
        }
        if self.dynamic && self.r.pct(70) {
            self.dynamic_mark(&mut m);
        }
        let mut body = J::Obj(m);
        // A root that is a `$ref` in draft 7 ignores its siblings: rarer.
        self.fill(&mut body, 0);
        if !plan.is_empty() {
            let mut defs = Vec::new();
            for (name, k) in plan {
                let (id, anchor) = (self.targets[k].id.clone(), self.targets[k].anchor.clone());
                let was = self.base.clone();
                let mut m = Vec::new();
                if let Some(i) = &id {
                    // At times relative to the document.
                    let rel = uri == BASE && self.r.pct(40);
                    let text = match rel {
                        true => i.trim_start_matches("https://jsc.invalid/").to_string(),
                        false => i.clone(),
                    };
                    m.push(("$id".to_string(), J::Str(text)));
                    self.base = i.clone();
                }
                if let Some(a) = &anchor {
                    match self.draft {
                        Dr::D7 if id.is_none() => {
                            m.push(("$id".to_string(), J::Str(format!("#{a}"))))
                        }
                        Dr::D7 => {}
                        Dr::D2020 if self.r.pct(20) => {
                            m.push(("$dynamicAnchor".to_string(), J::s(a)))
                        }
                        _ => m.push(("$anchor".to_string(), J::s(a))),
                    }
                }
                if self.dynamic && id.is_some() && self.r.pct(70) {
                    self.dynamic_mark(&mut m);
                }
                let s = if m.is_empty() {
                    self.sub(1)
                } else {
                    let mut s = J::Obj(m);
                    self.fill(&mut s, 1);
                    s
                };
                self.base = was;
                defs.push((name, s));
            }
            let kw = if self.draft == Dr::D7 {
                "definitions"
            } else {
                "$defs"
            };
            body.set(kw, J::Obj(defs));
        }
        body
    }

    fn dynamic_mark(&mut self, m: &mut Vec<(String, J)>) {
        match self.draft {
            Dr::D2020 if !m.iter().any(|(k, _)| k == "$dynamicAnchor") => {
                m.push(("$dynamicAnchor".to_string(), J::s("node")))
            }
            Dr::D2019 => m.push(("$recursiveAnchor".to_string(), J::Bool(self.r.pct(85)))),
            _ => {}
        }
    }

    fn reference(&mut self) -> String {
        if self.targets.is_empty() || self.r.pct(12) {
            return match self.r.below(5) {
                4 => String::new(),
                0 => BASE.to_string(),
                1 => self.draft.uri().to_string(),
                _ => "#".to_string(),
            };
        }
        if self.r.below(400) == 0 {
            return "#/nowhere".to_string();
        }
        let k = self.r.below(self.targets.len());
        let roll = self.r.below(100);
        let t = &self.targets[k];
        let same = t.holder == self.base;
        match (&t.id, &t.anchor) {
            (Some(i), Some(a)) if self.draft != Dr::D7 && roll < 40 => format!("{i}#{a}"),
            (Some(i), _) if roll < 40 => i.trim_start_matches("https://jsc.invalid").to_string(),
            (Some(i), _) if roll < 75 => i.clone(),
            (None, Some(a)) if roll < 75 => match same {
                true => format!("#{a}"),
                false => format!("{}#{a}", t.holder),
            },
            _ if same => format!("#{}", t.pointer),
            _ => format!("{}#{}", t.holder, t.pointer),
        }
    }

    /// A schema for another place.
    fn sub(&mut self, depth: usize) -> J {
        let roll = self.r.below(100);
        if roll < 7 {
            return J::Bool(true);
        }
        if roll < 14 {
            return J::Bool(false);
        }
        if roll < 17 {
            return J::Obj(Vec::new());
        }
        let mut s = J::Obj(Vec::new());
        // A resource of its own.
        if depth > 0 && self.refs && self.draft != Dr::D7 && self.r.pct(5) {
            self.ids += 1;
            let id = format!("https://jsc.invalid/n{}.json", self.ids);
            let was = std::mem::replace(&mut self.base, id.clone());
            s.set("$id", J::Str(id));
            if self.dynamic {
                let mut m = Vec::new();
                self.dynamic_mark(&mut m);
                for (k, v) in m {
                    s.set(&k, v);
                }
            }
            self.fill(&mut s, depth);
            self.base = was;
            return s;
        }
        self.fill(&mut s, depth);
        s
    }

    fn list(&mut self, depth: usize, max: usize) -> J {
        let n = 1 + self.r.below(max);
        J::Arr((0..n).map(|_| self.sub(depth + 1)).collect())
    }

    fn names(&mut self, max: usize) -> Vec<String> {
        let mut v: Vec<String> = Vec::new();
        for _ in 0..1 + self.r.below(max) {
            let k = self.r.pick(NAMES).to_string();
            if !v.contains(&k) {
                v.push(k);
            }
        }
        v
    }

    fn map(&mut self, depth: usize, max: usize) -> J {
        let names = self.names(max);
        J::Obj(
            names
                .into_iter()
                .map(|k| (k, self.sub(depth + 1)))
                .collect(),
        )
    }

    fn count(&mut self) -> J {
        let n = self.r.below(5);
        J::Num(match self.r.below(20) {
            0 => format!("{n}.0"),
            1 => format!("{n}e0"),
            2 => "1e20".to_string(),
            _ => n.to_string(),
        })
    }

    fn kinds(&mut self) -> J {
        if self.r.pct(75) {
            return J::s(self.r.pick(TYPES));
        }
        let mut v: Vec<J> = Vec::new();
        for _ in 0..1 + self.r.below(3) {
            let t = J::s(self.r.pick(TYPES));
            if !v.contains(&t) {
                v.push(t);
            }
        }
        J::Arr(v)
    }

    /// Adds keywords to `s`.
    pub fn fill(&mut self, s: &mut J, depth: usize) {
        let n = 1 + self.r.below(4) + (depth == 0) as usize;
        // Most schemas keep to one kind of value, so that their keywords
        // meet in one instance.
        let theme = self.r.below(5);
        for _ in 0..n {
            let deep = depth >= 4 || self.r.pct(35 + 12 * depth);
            let applicators: &[&str] = &[
                "allOf", "anyOf", "oneOf", "not", "if", "if", "$ref", "$ref", "dynamic",
            ];
            let kws: &[&str] = match (theme, deep) {
                _ if !deep && self.r.pct(45) => applicators,
                (0 | 1, false) => &[
                    "properties",
                    "properties",
                    "patternProperties",
                    "additionalProperties",
                    "propertyNames",
                    "dependentSchemas",
                    "unevaluatedProperties",
                    "required",
                    "unevaluatedProperties",
                    "dependencies",
                ],
                (2 | 3, false) => &[
                    "items",
                    "prefixItems",
                    "contains",
                    "unevaluatedItems",
                    "additionalItems",
                    "uniqueItems",
                    "unevaluatedItems",
                    "contains",
                ],
                (0 | 1, true) => &[
                    "required",
                    "minProperties",
                    "maxProperties",
                    "dependentRequired",
                    "type",
                    "const",
                    "enum",
                    "$ref",
                ],
                (2 | 3, true) => &[
                    "minItems",
                    "maxItems",
                    "uniqueItems",
                    "type",
                    "const",
                    "enum",
                    "$ref",
                ],
                _ => &[
                    "type",
                    "const",
                    "enum",
                    "minimum",
                    "maximum",
                    "exclusiveMinimum",
                    "exclusiveMaximum",
                    "multipleOf",
                    "multipleOf",
                    "minLength",
                    "maxLength",
                    "pattern",
                    "pattern",
                    "format",
                    "annotation",
                    "type",
                ],
            };
            let kw = *self.r.pick(kws);
            self.keyword(s, kw, depth);
        }
        if self.broken && self.r.pct(15) {
            self.break_one(s);
        }
    }

    pub fn keyword(&mut self, s: &mut J, kw: &str, depth: usize) {
        let d = self.draft;
        // A keyword the draft does not know is written at times: it must
        // be ignored.
        let foreign = self.r.pct(if kw == "dependencies" { 1 } else { 4 });
        if kw == self.without {
            return;
        }
        match kw {
            "type" => {
                let v = self.kinds();
                s.set(kw, v)
            }
            "const" => {
                let v = value(self.r, 1);
                s.set(kw, v)
            }
            "enum" => {
                let mut v: Vec<J> = Vec::new();
                for _ in 0..1 + self.r.below(4) {
                    let x = value(self.r, 1);
                    if !v.contains(&x) {
                        v.push(x);
                    }
                }
                s.set(kw, J::Arr(v))
            }
            "minimum" | "maximum" | "exclusiveMinimum" | "exclusiveMaximum" => {
                let v = J::n(self.r.pick(NUMS));
                s.set(kw, v)
            }
            "multipleOf" => {
                const BY: &[&str] = &[
                    "2",
                    "3",
                    "0.5",
                    "0.1",
                    "0.01",
                    "1",
                    "1.0",
                    "1.5",
                    "1e-7",
                    "7",
                    "2.0",
                    "9007199254740993",
                    "0.3",
                    "1e2",
                    "0.0001",
                    "1e22",
                    "5e-324",
                    "4.35",
                ];
                let v = J::n(self.r.pick(BY));
                s.set(kw, v)
            }
            "minLength" | "maxLength" | "minItems" | "maxItems" | "minProperties"
            | "maxProperties" => {
                let v = self.count();
                s.set(kw, v)
            }
            "pattern" => {
                let v = J::s(some_pattern(self.r));
                s.set(kw, v)
            }
            "uniqueItems" => {
                let v = J::Bool(self.r.pct(85));
                s.set(kw, v)
            }
            "format" => {
                let v = J::s(self.r.pick(&["email", "date", "ipv4", "regex", "no-such"]));
                s.set(kw, v)
            }
            "annotation" => match self.r.below(4) {
                0 => s.set("title", J::s("t")),
                1 => s.set("default", J::n(1)),
                2 => s.set("contentMediaType", J::s("application/json")),
                _ => s.set("contentEncoding", J::s("base64")),
            },
            "required" => {
                let v = self.names(3).into_iter().map(J::Str).collect();
                s.set(kw, J::Arr(v))
            }
            "dependentRequired" if d != Dr::D7 || foreign => {
                let m = self.names(2);
                let v = m
                    .into_iter()
                    .map(|k| (k, J::Arr(self.names(2).into_iter().map(J::Str).collect())))
                    .collect();
                s.set(kw, J::Obj(v))
            }
            "properties" => {
                let v = self.map(depth, 4);
                s.set(kw, v)
            }
            "patternProperties" => {
                let mut o = J::Obj(Vec::new());
                for _ in 0..1 + self.r.below(2) {
                    let p = some_pattern(self.r);
                    let v = self.sub(depth + 1);
                    o.set(p, v);
                }
                s.set(kw, o)
            }
            "dependentSchemas" if d != Dr::D7 || foreign => {
                let v = self.map(depth, 2);
                s.set(kw, v)
            }
            "dependencies" if d == Dr::D7 || foreign => {
                let m = self.names(3);
                let v = m
                    .into_iter()
                    .map(|k| {
                        let x = if self.r.pct(50) {
                            J::Arr(self.names(2).into_iter().map(J::Str).collect())
                        } else {
                            self.sub(depth + 1)
                        };
                        (k, x)
                    })
                    .collect();
                s.set(kw, J::Obj(v))
            }
            "items" => {
                let v = if d != Dr::D2020 && self.r.pct(50) {
                    if self.r.pct(50) {
                        let x = self.sub(depth + 1);
                        s.set("additionalItems", x);
                    }
                    self.list(depth, 3)
                } else {
                    self.sub(depth + 1)
                };
                s.set(kw, v)
            }
            "prefixItems" if d == Dr::D2020 || foreign => {
                let v = self.list(depth, 3);
                s.set(kw, v)
            }
            "contains" => {
                let v = self.sub(depth + 1);
                s.set(kw, v);
                if d != Dr::D7 || foreign {
                    if self.r.pct(35) {
                        let v = self.count();
                        s.set("minContains", v);
                    }
                    if self.r.pct(35) {
                        let v = self.count();
                        s.set("maxContains", v);
                    }
                }
            }
            "additionalProperties" | "propertyNames" | "additionalItems" => {
                let v = self.sub(depth + 1);
                s.set(kw, v)
            }
            "unevaluatedProperties" | "unevaluatedItems" if d != Dr::D7 || foreign => {
                let v = if self.r.pct(55) {
                    J::Bool(false)
                } else {
                    self.sub(depth + 1)
                };
                s.set(kw, v)
            }
            "allOf" | "anyOf" | "oneOf" => {
                let v = self.list(depth, 3);
                s.set(kw, v)
            }
            "not" => {
                let v = self.sub(depth + 1);
                s.set(kw, v)
            }
            "if" => {
                let v = self.sub(depth + 1);
                s.set(kw, v);
                for (k, p) in [("then", 75), ("else", 60)] {
                    if self.r.pct(p) {
                        let v = self.sub(depth + 1);
                        s.set(k, v);
                    }
                }
            }
            "$ref" if self.refs => {
                // In draft 7 it silences its siblings: at times alone.
                let named = d == Dr::D7 && s.get("$id").is_some() && depth > 0;
                if named && self.r.pct(90) {
                    return;
                }
                let v = J::Str(self.reference());
                s.set(kw, v)
            }
            "dynamic" if self.refs => match d {
                Dr::D2020 => {
                    let v = if self.dynamic && self.r.pct(75) {
                        "#node".to_string()
                    } else {
                        self.reference()
                    };
                    s.set("$dynamicRef", J::Str(v))
                }
                Dr::D2019 => s.set("$recursiveRef", J::s("#")),
                Dr::D7 => {}
            },
            _ => {}
        }
    }

    /// One keyword with a value the draft's metaschema may refuse.
    pub fn break_one(&mut self, s: &mut J) {
        let kw = *self.r.pick(&[
            "type",
            "enum",
            "required",
            "minimum",
            "multipleOf",
            "minLength",
            "maxItems",
            "pattern",
            "uniqueItems",
            "allOf",
            "properties",
            "items",
            "not",
            "if",
            "$ref",
            "$id",
            "$anchor",
            "title",
            "contains",
            "dependentRequired",
            "patternProperties",
            "minContains",
            "$comment",
            "additionalProperties",
            "format",
            "$defs",
            "definitions",
            "dependencies",
            "propertyNames",
            "deprecated",
            "examples",
            "const",
        ]);
        let v = match self.r.below(16) {
            0 => J::Null,
            1 => J::Arr(Vec::new()),
            2 => J::Obj(Vec::new()),
            3 => J::n(0),
            4 => J::n(-1),
            5 => J::n("1.5"),
            6 => J::s("x"),
            7 => J::Bool(true),
            8 => J::Arr(vec![J::s("a"), J::s("a")]),
            9 => J::Arr(vec![J::s("string"), J::s("string")]),
            10 => J::Arr(vec![J::n(1), J::n("1.0")]),
            11 => obj(vec![("a", J::n(1))]),
            12 => obj(vec![("a", J::Arr(vec![J::s("b"), J::s("b")]))]),
            13 => J::s(""),
            14 => J::s("#"),
            _ => value(self.r, 1),
        };
        s.set(kw, v);
    }

    /// For changing a schema that was not made here.
    pub fn over(r: &'r mut Rng, draft: Dr) -> Gen<'r> {
        Gen {
            r,
            draft,
            targets: Vec::new(),
            base: String::new(),
            ids: 0,
            dynamic: false,
            refs: false,
            broken: false,
            without: "",
        }
    }
}

/// A chain of schemas, each referring to the next in place, most of them
/// resources of their own, with dynamic anchors that are there, missing,
/// `false` or plain; each asks for something of its own, and members refer
/// back dynamically, so that the verdict says which resource was found.
pub fn scopes(r: &mut Rng, draft: Dr) -> (Vec<(String, J)>, Vec<J>) {
    const KEYS: [&str; 4] = ["a", "b", "c", "d"];
    let n = 2 + r.below(4);
    // The root is a resource by its URI.
    let ids: Vec<bool> = (0..n).map(|i| i == 0 || r.pct(75)).collect();
    let to = |r: &mut Rng, i: usize| match ids[i] {
        true if i > 0 && r.pct(75) => J::s(&format!("https://jsc.invalid/r{i}")),
        _ if i == 0 => J::s(BASE),
        _ => J::s(&format!("{BASE}#/$defs/r{i}")),
    };
    let mut made: Vec<J> = Vec::new();
    let mut root_has = false;
    for (i, &own) in ids.iter().enumerate() {
        let mut s = J::Obj(Vec::new());
        if own && i > 0 {
            s.set("$id", J::s(&format!("https://jsc.invalid/r{i}")));
        }
        // Whether `#n` is a dynamic anchor of the resource this one is in. A
        // schema without an `$id` is in the root's, and brings no anchor.
        let mut found = !own && root_has;
        match (draft, r.below(10)) {
            (_, 0 | 1) => {}
            (Dr::D2020, _) if !own => {}
            (Dr::D2019, 2..=4) => s.set("$recursiveAnchor", J::Bool(false)),
            (Dr::D2019, _) => s.set("$recursiveAnchor", J::Bool(true)),
            (_, 2) => s.set("$anchor", J::s("n")),
            (_, 3) => s.set("$dynamicAnchor", J::s("m")),
            _ => {
                s.set("$dynamicAnchor", J::s("n"));
                found = true;
            }
        }
        if i == 0 {
            root_has = found;
        }
        let key = *r.pick(&KEYS);
        match r.below(4) {
            0 => s.set("required", J::Arr(vec![J::s(key)])),
            1 => s.set("maxProperties", J::n(r.below(4))),
            2 => s.set("minProperties", J::n(1 + r.below(2))),
            _ => s.set(
                "propertyNames",
                obj(vec![("not", obj(vec![("const", J::s(key))]))]),
            ),
        }
        let back = match draft {
            Dr::D2019 => obj(vec![("$recursiveRef", J::s("#"))]),
            _ if found => obj(vec![("$dynamicRef", J::s("#n"))]),
            _ => {
                let k = r.below(n);
                obj(vec![("$dynamicRef", to(r, k))])
            }
        };
        if r.pct(70) {
            s.set("properties", obj(vec![(*r.pick(&KEYS), back)]));
        } else if r.pct(50) {
            s.set("additionalProperties", back);
        }
        if i + 1 < n {
            let next = obj(vec![("$ref", to(r, i + 1))]);
            match r.below(6) {
                0 => s.set("allOf", J::Arr(vec![next])),
                1 => s.set(
                    "anyOf",
                    J::Arr(vec![next, obj(vec![("maxProperties", J::n(1))])]),
                ),
                2 => s.set("not", obj(vec![("not", next)])),
                3 => {
                    s.set("if", next);
                    s.set("else", J::Bool(false));
                }
                _ => {
                    let t = to(r, i + 1);
                    s.set("$ref", t);
                }
            }
        }
        made.push(s);
    }
    let mut root = made.remove(0);
    let defs = made
        .into_iter()
        .enumerate()
        .map(|(i, s)| (format!("r{}", i + 1), s));
    root.set("$defs", J::Obj(defs.collect()));
    fn tree(r: &mut Rng, left: usize) -> J {
        if left == 0 || r.pct(15) {
            return if r.pct(50) {
                J::n(1)
            } else {
                J::Obj(Vec::new())
            };
        }
        let mut m = Vec::new();
        for k in KEYS {
            if r.pct(45) {
                m.push((k.to_string(), tree(r, left - 1)));
            }
        }
        J::Obj(m)
    }
    let inst = (0..24).map(|_| tree(r, 4)).collect();
    (vec![(BASE.to_string(), root)], inst)
}

/// A schema that refers to itself a level further down the instance, after
/// a few links in place, and instances of many levels.
pub fn deep(r: &mut Rng, draft: Dr) -> (Vec<(String, J)>, Vec<J>) {
    let (defs, arrays) = (
        if draft == Dr::D7 {
            "definitions"
        } else {
            "$defs"
        },
        r.pct(40),
    );
    let to = J::s(&format!("#/{defs}/n"));
    let back = obj(vec![("$ref", to.clone())]);
    let leaf = |r: &mut Rng| {
        obj(vec![(
            "type",
            J::Arr(
                ["array", "object", *r.pick(&["string", "null", "integer"])]
                    .map(J::s)
                    .to_vec(),
            ),
        )])
    };
    let mut body = leaf(r);
    let mut lone = Vec::new();
    match arrays {
        true if r.pct(30) && draft == Dr::D2020 => lone.push(("prefixItems", J::Arr(vec![back]))),
        true => lone.push((*r.pick(&["items", "items", "contains"]), back)),
        false => match r.below(4) {
            0 => lone.push(("additionalProperties", back)),
            1 => lone.push(("patternProperties", obj(vec![("^a", back)]))),
            _ => lone.push(("properties", obj(vec![("a", back)]))),
        },
    }
    for (k, v) in lone {
        body.set(k, v);
    }
    if draft != Dr::D7 && r.pct(20) {
        body.set(
            if arrays {
                "unevaluatedItems"
            } else {
                "unevaluatedProperties"
            },
            J::Bool(false),
        );
    }
    for _ in 0..r.below(6) {
        let other = leaf(r);
        body = match r.below(8) {
            0 | 1 => obj(vec![("allOf", J::Arr(vec![body]))]),
            2 => obj(vec![("allOf", J::Arr(vec![other, body]))]),
            3 => obj(vec![("anyOf", J::Arr(vec![J::Bool(false), body]))]),
            4 => obj(vec![("oneOf", J::Arr(vec![J::Bool(false), body]))]),
            5 => obj(vec![
                ("if", other),
                ("then", body),
                ("else", J::Bool(false)),
            ]),
            6 => obj(vec![("not", obj(vec![("not", body)]))]),
            _ => obj(vec![("if", body), ("else", J::Bool(false))]),
        };
    }
    let start = obj(vec![("$ref", to)]);
    let mut root = match r.below(8) {
        0 => obj(vec![("not", start)]),
        1 => obj(vec![("if", start), ("then", J::Bool(false))]),
        2 => obj(vec![
            ("if", start),
            ("then", J::Bool(true)),
            ("else", J::Bool(false)),
        ]),
        3 => obj(vec![("oneOf", J::Arr(vec![start, J::Bool(true)]))]),
        4 => obj(vec![("anyOf", J::Arr(vec![start, J::Bool(false)]))]),
        5 => obj(vec![("contains", start)]),
        6 => obj(vec![("allOf", J::Arr(vec![start]))]),
        _ => obj(vec![("properties", obj(vec![("a", start)]))]),
    };
    root.set(defs, obj(vec![("n", body)]));
    let mut v = Vec::new();
    for _ in 0..12 {
        let levels = *r.pick(&[20, 100, 130, 300, 500, 600, 700, 800, 1000]) - r.below(9);
        let mut x = match r.below(5) {
            0 => J::s("a"),
            1 => J::Null,
            2 => J::n(1),
            3 => J::Bool(true),
            _ => J::Obj(Vec::new()),
        };
        // At times something else on the way.
        let odd = if r.pct(30) { r.below(levels) } else { levels };
        for i in 0..levels {
            x = match arrays != (i == odd) {
                true => J::Arr(vec![x]),
                false => obj(vec![("a", x)]),
            };
        }
        v.push(x);
    }
    (vec![(BASE.to_string(), root)], v)
}

// -------------------------------------------------------------- instances

/// What an instance's values are taken from: the names, strings, numbers
/// and values of the schema itself.
pub struct Words {
    names: Vec<String>,
    values: Vec<J>,
}

impl Words {
    pub fn of(docs: &[(String, J)]) -> Words {
        let mut w = Words {
            names: Vec::new(),
            values: Vec::new(),
        };
        for (_, d) in docs {
            w.take(d, 0);
        }
        w
    }
    fn take(&mut self, s: &J, depth: usize) {
        if self.values.len() > 3000 || depth > 200 {
            return;
        }
        if let J::Obj(m) = s {
            for (k, v) in m {
                match (k.as_str(), v) {
                    (
                        "properties" | "dependentSchemas" | "dependentRequired" | "dependencies",
                        J::Obj(p),
                    ) => self.names.extend(p.iter().map(|x| x.0.clone())),
                    ("patternProperties", J::Obj(p)) => {
                        for (k, _) in p {
                            if let Some(x) = strings_for(k) {
                                self.names.extend(x.1.iter().map(|s| s.to_string()));
                            }
                        }
                    }
                    ("required", J::Arr(p)) => self
                        .names
                        .extend(p.iter().filter_map(|x| x.str().map(str::to_string))),
                    ("const", v) => self.values.push(v.clone()),
                    ("enum", J::Arr(v)) => self.values.extend(v.iter().cloned()),
                    ("pattern", J::Str(p)) => {
                        if let Some(x) = strings_for(p) {
                            self.values.extend(x.1.iter().map(|s| J::s(s)));
                        }
                    }
                    (_, J::Num(n)) => self.values.push(J::Num(n.clone())),
                    _ => {}
                }
            }
        }
        for (x, _) in subs(s) {
            self.take(x, depth + 1);
        }
    }
    fn name(&self, r: &mut Rng) -> String {
        if !self.names.is_empty() && r.pct(75) {
            r.pick(&self.names).clone()
        } else {
            r.pick(NAMES).to_string()
        }
    }
    fn value(&self, r: &mut Rng) -> J {
        if !self.values.is_empty() && r.pct(60) {
            let v = r.pick(&self.values).clone();
            if r.pct(30) {
                near(&v, r)
            } else {
                v
            }
        } else {
            value(r, 1)
        }
    }
}

/// A number beside `n`, or `n` in another spelling.
fn near_number(n: &str, r: &mut Rng) -> String {
    let int = n.parse::<i128>().ok();
    match (int, r.below(9)) {
        (Some(i), 0) => format!("{i}.0"),
        (Some(i), 1) => format!("{i}e0"),
        (Some(i), 2 | 3) => (i + 1).to_string(),
        (Some(i), 4 | 5) => (i - 1).to_string(),
        (Some(i), 6) => format!("{i}.5"),
        (Some(i), 7) => (-i).to_string(),
        (Some(i), _) => i.checked_mul(10).map_or(n.to_string(), |x| x.to_string()),
        (None, k) => match n.parse::<f64>() {
            Ok(f) if f.is_finite() => {
                let g = match k {
                    0 => f.next_up(),
                    1 => f.next_down(),
                    2 => f + 1.0,
                    3 => f - 1.0,
                    4 => f * 2.0,
                    5 => f * 3.0,
                    6 => -f,
                    7 => f.trunc(),
                    _ => f / 2.0,
                };
                if g.is_finite() {
                    format!("{g:?}")
                } else {
                    n.to_string()
                }
            }
            _ => n.to_string(),
        },
    }
}

/// `v` changed a little.
pub fn near(v: &J, r: &mut Rng) -> J {
    match v {
        J::Null => J::Bool(false),
        J::Bool(b) => match r.below(3) {
            0 => J::n(*b as u8),
            _ => J::Bool(!b),
        },
        J::Num(n) => J::Num(near_number(n, r)),
        J::Str(s) => {
            let mut c: Vec<char> = s.chars().collect();
            let any = *r.pick(&['a', 'b', '\n', 'é', '\u{1F600}', '1', '\u{301}', ' ']);
            match r.below(4) {
                0 => {
                    c.pop();
                }
                1 if !c.is_empty() => {
                    let k = r.below(c.len());
                    c[k] = any;
                }
                2 => c.insert(0, any),
                _ => c.push(any),
            }
            J::Str(c.into_iter().collect())
        }
        J::Arr(x) => {
            let mut x = x.clone();
            let n = x.len();
            match r.below(6) {
                0 if n > 0 => {
                    x.remove(r.below(n));
                }
                1 if n > 1 => {
                    let k = r.below(n - 1);
                    x.swap(k, k + 1);
                }
                2 if n > 0 => {
                    let k = r.below(n);
                    let c = near(&x[k], r);
                    x[k] = c;
                }
                3 if n > 0 => {
                    // Long enough for a hashed comparison.
                    let k = x[r.below(n)].clone();
                    for i in 0..r.below(20) {
                        x.push(J::n(1000 + i));
                    }
                    x.push(k);
                }
                _ => {
                    let c = match x.is_empty() {
                        true => value(r, 2),
                        false => x[r.below(n)].clone(),
                    };
                    x.push(c);
                }
            }
            J::Arr(x)
        }
        J::Obj(m) => {
            let mut m = m.clone();
            let n = m.len();
            match r.below(4) {
                0 if n > 0 => {
                    m.remove(r.below(n));
                }
                1 if n > 1 => m.rotate_left(1),
                2 if n > 0 => {
                    let k = r.below(n);
                    m[k].1 = near(&m[k].1, r);
                }
                _ => {
                    let mut o = J::Obj(m);
                    let k = *r.pick(NAMES);
                    o.set(k, value(r, 2));
                    return o;
                }
            }
            J::Obj(m)
        }
    }
}

/// `v` with one place changed.
pub fn edit(v: &J, w: &Words, r: &mut Rng) -> J {
    let mut out = v.clone();
    // Near the root more often than its share of a large instance.
    let n = v.count();
    let mut k = if r.pct(30) { 0 } else { r.below(n) };
    let Some(x) = out.at_mut(&mut k) else {
        return out;
    };
    let new = match (&*x, r.below(10)) {
        (_, 0) => w.value(r),
        (J::Obj(m), 1..=4) => {
            let mut o = J::Obj(m.clone());
            let k = w.name(r);
            let v = w.value(r);
            o.set(&k, v);
            o
        }
        (J::Arr(a), 1..=3) => {
            let mut a = a.clone();
            let v = w.value(r);
            a.insert(r.below(a.len() + 1), v);
            J::Arr(a)
        }
        (x, _) => near(x, r),
    };
    *x = new;
    out
}

/// An instance made to fit `s`, as far as a single pass over its keywords
/// goes; both sides then say whether it does.
pub fn fit<'a>(refs: &mut Refs<'a>, s: &'a J, w: &Words, r: &mut Rng, depth: usize) -> J {
    // Schemas that refer to each other many times over would take for ever.
    refs.steps = if depth == 0 { 0 } else { refs.steps + 1 };
    if depth > 12 || refs.steps > 400 || !matches!(s, J::Obj(_)) || r.pct(2) {
        return w.value(r);
    }
    if refs.draft == Dr::D7 && s.get("$ref").is_some() {
        return match refs.in_place(s).first() {
            Some(t) => fit(refs, t, w, r, depth + 1),
            None => w.value(r),
        };
    }
    if let Some(c) = s.get("const") {
        return if r.pct(15) { near(c, r) } else { c.clone() };
    }
    if let Some(J::Arr(e)) = s.get("enum") {
        if !e.is_empty() {
            return r.pick(e).clone();
        }
    }
    // What the schemas beside it make of the instance.
    let mut out: Option<J> = None;
    let mut here = refs.in_place(s);
    while here.len() > 3 {
        here.swap_remove(r.below(here.len()));
    }
    for t in here {
        if r.pct(70) {
            let v = fit(refs, t, w, r, depth + 1);
            out = Some(match (out, v) {
                (Some(J::Obj(mut a)), J::Obj(b)) => {
                    for (k, v) in b {
                        if !a.iter().any(|x| x.0 == k) {
                            a.push((k, v));
                        }
                    }
                    J::Obj(a)
                }
                (Some(J::Arr(a)), J::Arr(b)) if a.len() >= b.len() => J::Arr(a),
                (_, v) => v,
            });
        }
    }
    let has = |ks: &[&str]| ks.iter().any(|k| s.get(k).is_some());
    let named = match s.get("type") {
        Some(J::Str(t)) => t.clone(),
        Some(J::Arr(v)) if !v.is_empty() => r.pick(v).str().unwrap_or("").to_string(),
        _ => String::new(),
    };
    let kind = match named.as_str() {
        "" => {
            let mut k = Vec::new();
            if has(&[
                "properties",
                "patternProperties",
                "additionalProperties",
                "required",
                "minProperties",
                "maxProperties",
                "dependentSchemas",
                "dependentRequired",
                "unevaluatedProperties",
                "propertyNames",
                "dependencies",
            ]) {
                k.push("object");
            }
            if has(&[
                "items",
                "prefixItems",
                "contains",
                "minItems",
                "maxItems",
                "uniqueItems",
                "unevaluatedItems",
                "additionalItems",
            ]) {
                k.push("array");
            }
            if has(&["pattern", "minLength", "maxLength"]) {
                k.push("string");
            }
            if has(&[
                "minimum",
                "maximum",
                "exclusiveMinimum",
                "exclusiveMaximum",
                "multipleOf",
            ]) {
                k.push("number");
            }
            match k.is_empty() {
                true => return out.unwrap_or_else(|| w.value(r)),
                false => r.pick(&k).to_string(),
            }
        }
        t => t.to_string(),
    };
    let int = |k: &str| {
        s.get(k).and_then(|v| match v {
            J::Num(n) => n.parse::<f64>().ok().map(|f| f.min(40.0) as usize),
            _ => None,
        })
    };
    match kind.as_str() {
        "null" => J::Null,
        "boolean" => J::Bool(r.pct(50)),
        "integer" | "number" => {
            let near_to: Vec<&str> = [
                "minimum",
                "maximum",
                "exclusiveMinimum",
                "exclusiveMaximum",
                "multipleOf",
            ]
            .iter()
            .filter_map(|k| match s.get(k) {
                Some(J::Num(n)) => Some(n.as_str()),
                _ => None,
            })
            .collect();
            match near_to.is_empty() {
                true => J::n(r.pick(NUMS)),
                false => {
                    let n = *r.pick(&near_to);
                    J::Num(match r.pct(35) {
                        true => n.to_string(),
                        false => near_number(n, r),
                    })
                }
            }
        }
        "string" => {
            let from = s
                .get("pattern")
                .and_then(J::str)
                .and_then(|p| strings_for(p));
            let mut t: Vec<char> = match from {
                Some(x) => r.pick(x.1).chars().collect(),
                None => r.pick(STRS).chars().collect(),
            };
            if r.pct(80) {
                if let Some(n) = int("maxLength") {
                    t.truncate(n);
                }
                while int("minLength").is_some_and(|n| t.len() < n) {
                    t.push(*r.pick(&['a', '\u{1F600}', 'é', '\u{301}']));
                }
            }
            J::Str(t.into_iter().collect())
        }
        "array" => {
            let mut a = match out {
                Some(J::Arr(a)) => a,
                _ => Vec::new(),
            };
            let (pre, rest) = match (s.get("prefixItems"), s.get("items")) {
                (Some(J::Arr(p)), i) => (p.as_slice(), i),
                (_, Some(J::Arr(p))) => (p.as_slice(), s.get("additionalItems")),
                (_, i) => (&[][..], i),
            };
            let n = int("minItems")
                .unwrap_or(0)
                .max(r.below(5))
                .max(if r.pct(60) { pre.len() } else { 0 });
            let n = n.min(int("maxItems").unwrap_or(40)).max(a.len());
            let more = rest.or(s.get("contains")).or(s.get("unevaluatedItems"));
            for i in a.len()..n {
                a.push(match pre.get(i).or(more) {
                    Some(t @ J::Obj(_)) => fit(refs, t, w, r, depth + 1),
                    _ => w.value(r),
                });
            }
            if let (Some(t), true) = (s.get("contains"), r.pct(60)) {
                let v = fit(refs, t, w, r, depth + 1);
                match a.is_empty() || r.pct(50) {
                    true => a.push(v),
                    false => {
                        let k = r.below(a.len());
                        a[k] = v
                    }
                }
            }
            J::Arr(a)
        }
        _ => {
            let mut o = match out {
                Some(x @ J::Obj(_)) => x,
                _ => J::Obj(Vec::new()),
            };
            let mut want: Vec<String> = Vec::new();
            if let Some(J::Arr(q)) = s.get("required") {
                want.extend(q.iter().filter_map(|x| x.str().map(str::to_string)));
            }
            if let Some(J::Obj(p)) = s.get("properties") {
                let keep = if p.len() > 8 { 15 } else { 55 };
                for (k, _) in p {
                    if r.pct(keep) {
                        want.push(k.clone());
                    }
                }
            }
            if let Some(J::Obj(p)) = s.get("patternProperties") {
                for (k, _) in p {
                    if let (Some(x), true) = (strings_for(k), r.pct(60)) {
                        want.push(r.pick(x.1).to_string());
                    }
                }
            }
            while r.pct(30) {
                want.push(w.name(r));
            }
            for k in want {
                if o.get(&k).is_some() {
                    continue;
                }
                let t = s
                    .get("properties")
                    .and_then(|p| p.get(&k))
                    .or(s.get("additionalProperties"))
                    .or(s.get("unevaluatedProperties"));
                let v = match t {
                    Some(t @ J::Obj(_)) => fit(refs, t, w, r, depth + 1),
                    _ => w.value(r),
                };
                o.set(&k, v);
            }
            if let (Some(n), J::Obj(m)) = (int("maxProperties"), &mut o) {
                if r.pct(70) {
                    m.truncate(n);
                }
            }
            o
        }
    }
}

/// A schema with one place changed: a keyword added, dropped or given a
/// near value, or a subschema replaced.
pub fn edit_schema(s: &J, draft: Dr, w: &Words, r: &mut Rng) -> J {
    let mut out = s.clone();
    // A schema below, at random.
    let mut paths: Vec<usize> = Vec::new();
    index(&out, &mut 0, &mut paths, true);
    let mut k = *r.pick(&paths);
    let Some(x) = out.at_mut(&mut k) else {
        return out;
    };
    let roll = r.below(10);
    match x {
        J::Obj(m) if roll < 3 && !m.is_empty() => {
            m.remove(r.below(m.len()));
        }
        J::Obj(m) if roll < 6 && !m.is_empty() => {
            let i = r.below(m.len());
            let v = &mut m[i].1;
            let mut at = r.below(v.count().min(6));
            if let Some(y) = v.at_mut(&mut at) {
                *y = match r.pct(70) {
                    true => near(y, r),
                    false => w.value(r),
                };
            }
        }
        J::Obj(_) => {
            let kw = *r.pick(&[
                "type",
                "const",
                "enum",
                "minimum",
                "maximum",
                "exclusiveMinimum",
                "multipleOf",
                "minLength",
                "maxLength",
                "minItems",
                "maxItems",
                "minProperties",
                "required",
                "maxProperties",
                "pattern",
                "uniqueItems",
                "properties",
                "patternProperties",
                "additionalProperties",
                "propertyNames",
                "items",
                "contains",
                "allOf",
                "anyOf",
                "oneOf",
                "not",
                "if",
                "dependentRequired",
                "dependencies",
                "dependentSchemas",
                "unevaluatedProperties",
                "unevaluatedItems",
                "prefixItems",
            ]);
            Gen::over(r, draft).keyword(x, kw, 3);
        }
        J::Bool(b) => *x = J::Bool(!*b),
        _ => {}
    }
    out
}

/// The places of `s` that are schemas, as node numbers.
fn index(s: &J, at: &mut usize, out: &mut Vec<usize>, schema: bool) {
    if schema {
        out.push(*at);
    }
    *at += 1;
    match s {
        J::Arr(v) => v.iter().for_each(|x| index(x, at, out, false)),
        J::Obj(m) => {
            let below: Vec<*const J> = match schema {
                true => subs(s).iter().map(|x| x.0 as *const J).collect(),
                false => Vec::new(),
            };
            for (_, v) in m {
                // The members of a map of schemas, and the items of a list.
                match v {
                    J::Obj(_) | J::Arr(_) if schema && !below.contains(&(v as *const J)) => {
                        out_children(v, at, out, &below)
                    }
                    _ => index(v, at, out, below.contains(&(v as *const J))),
                }
            }
        }
        _ => {}
    }
}

fn out_children(v: &J, at: &mut usize, out: &mut Vec<usize>, below: &[*const J]) {
    *at += 1;
    match v {
        J::Arr(l) => l
            .iter()
            .for_each(|x| index(x, at, out, below.contains(&(x as *const J)))),
        J::Obj(m) => m
            .iter()
            .for_each(|(_, x)| index(x, at, out, below.contains(&(x as *const J)))),
        _ => {}
    }
}

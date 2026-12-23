// The depth bound against a reference (`validate::MAX_DEPTH`): random
// schemas and instances, evaluated from every depth near the bound, and an
// evaluator of its own that decides them in three values, its third for
// what the bound cuts off. Used by `tests/bound.rs` for the runtime and by
// `codegen-tests/tests/trees.rs` for the generator's trees.
//
// The reference reads the schema as JSON and shares nothing with the
// library but the comparison of values and of numbers. It evaluates every
// subschema, whatever it knows already: so it says of an instance what holds
// whatever the subschemas cut off would have come to.

use json_schema_check::codegen::rt::{Document, Value, ValueType};
use json_schema_check::equal::equal;
use json_schema_check::num::{self, Num};
use json_schema_check::registry::{parse_options, parse_with};
use json_schema_check::validate::MAX_DEPTH;

/// A result, `Unknown` where it rests on a subschema past the bound; the
/// least of several is what holds of all of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Known {
    False,
    Unknown,
    True,
}

use Known::{False, True, Unknown};

impl Known {
    fn not(self) -> Known {
        match self {
            False => True,
            Unknown => Unknown,
            True => False,
        }
    }

    /// `n` of them hold, or `n` to `n + more`: whether that is `lo` to `hi`.
    fn count(n: u64, more: u64, lo: u64, hi: u64) -> Known {
        if n >= lo && n + more <= hi {
            True
        } else if n > hi || n + more < lo {
            False
        } else {
            Unknown
        }
    }
}

/// How each item or member was evaluated, for `unevaluated*`.
type Marks = Vec<Known>;

/// Every one of them that holds counts, those of a result that may not hold
/// perhaps.
fn merge(into: &mut Marks, of: Marks, known: Known) {
    for (m, o) in into.iter_mut().zip(of) {
        *m = (*m).max(o.min(known));
    }
}

/// The reference.
pub struct Reference<'s> {
    root: Value<'s>,
    /// The depth at and past which a schema object is cut off.
    bound: usize,
    /// The bound was met.
    pub met: bool,
    /// Subschemas left to evaluate before it gives up: a schema whose
    /// subschemas each lead to two more on the same instance.
    pub steps: usize,
}

impl<'s> Reference<'s> {
    pub fn new(root: Value<'s>, bound: usize) -> Self {
        let (met, steps) = (false, 20_000);
        Reference {
            root,
            bound,
            met,
            steps,
        }
    }

    /// Schema `s` on `v`, entered at `depth`.
    pub fn eval(&mut self, s: Value<'s>, v: Value<'_>, depth: usize) -> (Known, Marks) {
        let mut marks = vec![False; if is_container(v) { v.len() } else { 0 }];
        if let Some(b) = s.as_bool() {
            return (if b { True } else { False }, marks);
        }
        if depth >= self.bound || self.steps == 0 {
            self.met = true;
            marks.fill(Unknown);
            return (Unknown, marks);
        }
        self.steps -= 1;
        let mut known = if asserts(s, v) { True } else { False };
        let d = depth + 1;

        // In place, with what each evaluates.
        if let Some(name) = s.get("$ref").as_str() {
            let name = name.strip_prefix("#/$defs/").expect("a $ref to $defs");
            let (k, m) = self.eval(self.root.get("$defs").get(name), v, d);
            known = known.min(k);
            merge(&mut marks, m, k);
        }
        for (kw, lo) in [("allOf", u64::MAX), ("anyOf", 1), ("oneOf", 1)] {
            if !s.get(kw).is_array() {
                continue;
            }
            let (mut n, mut more) = (0, 0);
            for c in s.get(kw).array_iter() {
                let (k, m) = self.eval(c, v, d);
                n += u64::from(k == True);
                more += u64::from(k == Unknown);
                merge(&mut marks, m, k);
            }
            let all = s.get(kw).len() as u64;
            let hi = if kw == "oneOf" { 1 } else { all };
            known = known.min(Known::count(n, more, lo.min(all), hi));
        }
        if s.get("not").exists() {
            known = known.min(self.eval(s.get("not"), v, d).0.not());
        }
        if s.get("if").exists() {
            let (c, m) = self.eval(s.get("if"), v, d);
            merge(&mut marks, m, c);
            let mut branch = |kw: &str, taken: Known| {
                if taken == False || !s.get(kw).exists() {
                    return True;
                }
                let (k, m) = self.eval(s.get(kw), v, d);
                merge(&mut marks, m, k.min(taken));
                k
            };
            let (t, e) = (branch("then", c), branch("else", c.not()));
            known = known.min(match c {
                True => t,
                False => e,
                Unknown if t == e => t,
                Unknown => Unknown,
            });
        }

        if v.is_array() {
            let prefix = s.get("prefixItems").len();
            let (mut n, mut more) = (0, 0);
            for (j, item) in v.array_iter().enumerate() {
                let of = match j < prefix {
                    true => s.get("prefixItems").at(j),
                    false => s.get("items"),
                };
                if of.exists() {
                    known = known.min(self.eval(of, item, d).0);
                    marks[j] = True;
                }
                if s.get("contains").exists() {
                    let k = self.eval(s.get("contains"), item, d).0;
                    n += u64::from(k == True);
                    more += u64::from(k == Unknown);
                    marks[j] = marks[j].max(k);
                }
            }
            if s.get("contains").exists() {
                let lo = s.get("minContains").as_u64().unwrap_or(1);
                let hi = s.get("maxContains").as_u64().unwrap_or(u64::MAX);
                known = known.min(Known::count(n, more, lo, hi));
            }
        }
        if v.is_object() {
            for (j, (key, val)) in v.object_iter().enumerate() {
                let mut of = vec![s.get("properties").get(key)];
                for (start, sub) in s.get("patternProperties").object_iter() {
                    let start = start.strip_prefix('^').expect("a pattern `^name`");
                    if key.starts_with(start) {
                        of.push(sub);
                    }
                }
                of.retain(|o| o.exists());
                if of.is_empty() && s.get("additionalProperties").exists() {
                    of.push(s.get("additionalProperties"));
                }
                for sub in of {
                    known = known.min(self.eval(sub, val, d).0);
                    marks[j] = True;
                }
                if s.get("propertyNames").exists() {
                    let name = parse(&format!("\"{key}\""));
                    known = known.min(self.eval(s.get("propertyNames"), name.root(), d).0);
                }
            }
            for (key, sub) in s.get("dependentSchemas").object_iter() {
                if v.get(key).exists() {
                    let (k, m) = self.eval(sub, v, d);
                    known = known.min(k);
                    merge(&mut marks, m, k);
                }
            }
        }

        // What nothing above evaluated.
        let (kw, values): (_, Vec<Value<'_>>) = match v.value_type() {
            ValueType::Array => ("unevaluatedItems", v.array_iter().collect()),
            ValueType::Object => {
                let values = v.object_iter().map(|(_, val)| val).collect();
                ("unevaluatedProperties", values)
            }
            _ => return (known, marks),
        };
        if s.get(kw).exists() {
            for (m, val) in marks.iter_mut().zip(values) {
                if *m != True {
                    // Where it is perhaps evaluated, a failure perhaps counts.
                    known = known.min(self.eval(s.get(kw), val, d).0.max(*m));
                }
                *m = True;
            }
        }
        (known, marks)
    }
}

fn is_container(v: Value<'_>) -> bool {
    v.is_array() || v.is_object()
}

/// The keywords of `s` that evaluate no subschema.
fn asserts(s: Value<'_>, v: Value<'_>) -> bool {
    let is = |name: &str| match name {
        "null" => v.is_null(),
        "boolean" => v.is_bool(),
        "object" => v.is_object(),
        "array" => v.is_array(),
        "string" => v.is_str(),
        "number" => v.is_number(),
        "integer" => Num::of(v).is_some_and(|n| n.is_integer()),
        _ => unreachable!("a type"),
    };
    let t = s.get("type");
    let typed = !t.exists()
        || t.as_str().is_some_and(is)
        || t.array_iter().any(|t| t.as_str().is_some_and(is));
    let num = |kw: &str, ok: fn(&Num<'_>, &Num<'_>) -> bool| match (Num::of(v), Num::of(s.get(kw)))
    {
        (Some(n), Some(b)) => ok(&n, &b),
        _ => true,
    };
    let len = |kw: &str, of: Option<usize>, ok: fn(u64, u64) -> bool| match (of, s.get(kw).as_u64())
    {
        (Some(n), Some(b)) => ok(n as u64, b),
        _ => true,
    };
    let chars = v.as_str().map(|t| t.chars().count());
    let items = v.is_array().then(|| v.len());
    let members = v.is_object().then(|| v.len());
    let has = |names: Value<'_>| {
        !v.is_object()
            || names
                .array_iter()
                .all(|n| v.get(n.as_str().unwrap()).exists())
    };
    typed
        && (!s.get("const").exists() || equal(s.get("const"), v))
        && (!s.get("enum").exists() || s.get("enum").array_iter().any(|e| equal(e, v)))
        && num("minimum", |n, b| num::cmp(n, b).is_ge())
        && num("maximum", |n, b| num::cmp(n, b).is_le())
        && num("multipleOf", num::is_multiple_of)
        && len("minLength", chars, |n, b| n >= b)
        && len("maxLength", chars, |n, b| n <= b)
        && len("minItems", items, |n, b| n >= b)
        && len("maxItems", items, |n, b| n <= b)
        && len("minProperties", members, |n, b| n >= b)
        && len("maxProperties", members, |n, b| n <= b)
        && has(s.get("required"))
        && (s.get("dependentRequired").object_iter())
            .all(|(key, needs)| !v.get(key).exists() || has(needs))
}

/// Parsed as deep as a test nests it.
pub fn parse(text: &str) -> Document {
    parse_with(text.as_bytes(), &parse_options().depth_limit(1 << 16)).unwrap()
}

/// Random numbers (xorshift64*).
pub struct Rng(pub u64);

impl Rng {
    pub fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        ((self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 33) % n as u64) as usize
    }

    fn pick<'t>(&mut self, of: &[&'t str]) -> &'t str {
        of[self.below(of.len())]
    }
}

const NAMES: [&str; 4] = ["a", "ab", "b", "c"];
const TYPES: [&str; 7] = [
    "null", "boolean", "object", "array", "string", "number", "integer",
];
const SMALL: [&str; 8] = ["null", "true", "0", "1", "1.5", "\"\"", "\"a\"", "\"xyz\""];

/// A random instance, nested `deep` at most.
pub fn instance(r: &mut Rng, deep: usize) -> String {
    let n = r.below(4);
    match if deep == 0 { 0 } else { r.below(5) } {
        0 => r.pick(&SMALL).into(),
        1 | 2 => {
            let items: Vec<String> = (0..n).map(|_| instance(r, deep - 1)).collect();
            format!("[{}]", items.join(","))
        }
        _ => {
            // In a random order, each name once.
            let mut names = NAMES.to_vec();
            let members: Vec<String> = (0..n)
                .map(|_| {
                    let name = names.swap_remove(r.below(names.len()));
                    format!("\"{name}\":{}", instance(r, deep - 1))
                })
                .collect();
            format!("{{{}}}", members.join(","))
        }
    }
}

/// How many `$defs` a random schema has beside its root, `t`: `d0` on.
const DEFS: usize = 3;

/// A random schema's `$defs`, as members: `t` and what it refers to.
pub fn defs(r: &mut Rng) -> String {
    let mut out = format!("\"t\":{}", schema(r, 3));
    for i in 0..DEFS {
        out += &format!(",\"d{i}\":{}", schema(r, 2));
    }
    out
}

fn schema(r: &mut Rng, deep: usize) -> String {
    if deep == 0 || r.below(8) == 0 {
        return match r.below(6) {
            0 => "true".into(),
            1 => "false".into(),
            2 => "{}".into(),
            3 => format!("{{\"type\":\"{}\"}}", r.pick(&TYPES)),
            4 => {
                let (kw, value) = assertion(r);
                format!("{{\"{kw}\":{value}}}")
            }
            _ => format!("{{\"$ref\":\"#/$defs/d{}\"}}", r.below(DEFS)),
        };
    }
    let mut keywords: Vec<(&str, String)> = Vec::new();
    for _ in 0..1 + r.below(3) {
        for kw in keyword(r, deep - 1) {
            if keywords.iter().all(|(k, _)| *k != kw.0) {
                keywords.push(kw);
            }
        }
    }
    let texts = keywords.iter().map(|(k, value)| format!("\"{k}\":{value}"));
    format!("{{{}}}", texts.collect::<Vec<_>>().join(","))
}

fn assertion(r: &mut Rng) -> (&'static str, String) {
    let n = r.below(3);
    let kw = r.pick(&[
        "type",
        "type",
        "const",
        "enum",
        "minimum",
        "maximum",
        "multipleOf",
        "minLength",
        "maxLength",
        "minItems",
        "maxItems",
        "minProperties",
        "maxProperties",
        "required",
        "required",
        "dependentRequired",
    ]);
    let value = match kw {
        "type" if n == 0 => format!("[\"{}\",\"string\"]", TYPES[r.below(4)]),
        "type" => format!("\"{}\"", r.pick(&TYPES)),
        "const" => instance(r, 1),
        "enum" => format!("[{},{},[]]", r.pick(&SMALL[..2]), r.pick(&SMALL[2..])),
        "multipleOf" => ["1", "0.5", "3"][n].into(),
        "required" => format!("[\"{}\"]", r.pick(&NAMES)),
        "dependentRequired" => {
            format!("{{\"{}\":[\"{}\"]}}", r.pick(&NAMES), r.pick(&NAMES))
        }
        _ => n.to_string(),
    };
    (kw, value)
}

/// A keyword, with those that go with it.
fn keyword(r: &mut Rng, deep: usize) -> Vec<(&'static str, String)> {
    if r.below(4) == 0 {
        return vec![assertion(r)];
    }
    // The members' keywords and those that invert or count come up most.
    let kw = r.pick(&[
        "$ref",
        "allOf",
        "anyOf",
        "anyOf",
        "oneOf",
        "oneOf",
        "not",
        "not",
        "not",
        "if",
        "if",
        "items",
        "prefixItems",
        "contains",
        "contains",
        "properties",
        "properties",
        "properties",
        "properties",
        "patternProperties",
        "additionalProperties",
        "propertyNames",
        "dependentSchemas",
        "unevaluatedItems",
        "unevaluatedProperties",
    ]);
    let n = 1 + r.below(3);
    let mut with = Vec::new();
    let value = match kw {
        "$ref" => format!("\"#/$defs/d{}\"", r.below(DEFS)),
        "allOf" | "anyOf" | "oneOf" | "prefixItems" => {
            let all: Vec<String> = (0..n).map(|_| schema(r, deep)).collect();
            format!("[{}]", all.join(","))
        }
        "properties" | "dependentSchemas" => {
            let mut names = NAMES.to_vec();
            let all: Vec<String> = (0..n)
                .map(|_| {
                    let name = names.swap_remove(r.below(names.len()));
                    format!("\"{name}\":{}", schema(r, deep))
                })
                .collect();
            if r.below(3) == 0 {
                with.push(("required", format!("[\"{}\"]", r.pick(&NAMES))));
            }
            format!("{{{}}}", all.join(","))
        }
        "patternProperties" => format!("{{\"^{}\":{}}}", r.pick(&NAMES[..3]), schema(r, deep)),
        _ => schema(r, deep),
    };
    for branch in ["then", "else"] {
        if kw == "if" && r.below(3) > 0 {
            with.push((branch, schema(r, deep)));
        }
    }
    for limit in ["minContains", "maxContains"] {
        if kw == "contains" && r.below(2) > 0 {
            with.push((limit, r.below(3).to_string()));
        }
    }
    with.push((kw, value));
    with
}

/// The schema whose root leads to `t` of `defs` at any depth the instance
/// asks for: a `$ref` a level of members named `w`, one more first if `odd`.
pub fn wrapped(defs: &str, odd: bool) -> String {
    let root = if odd { "z" } else { "w" };
    format!(
        r##"{{"$ref":"#/$defs/{root}","$defs":{{"z":{{"$ref":"#/$defs/w"}},"w":{{"properties":{{"w":{{"$ref":"#/$defs/w"}},"x":{{"$ref":"#/$defs/t"}}}}}},{defs}}}}}"##
    )
}

/// The instance that [`wrapped`] gives to `t` as `inner` at `depth` (3 or
/// more), and whether the schema is the odd one: the root and its `$ref`s
/// alone take one level each, `w`'s object one, and `x`'s `$ref` one.
pub fn nested(inner: &str, depth: usize) -> (String, bool) {
    let odd = depth.is_multiple_of(2);
    let levels = (depth - 3 - usize::from(odd)) / 2;
    let text = format!(
        "{}{{\"x\":{inner}}}{}",
        "{\"w\":".repeat(levels),
        "}".repeat(levels)
    );
    (text, odd)
}

/// What the reference says of `inner` under `t`, entered at `depth`: with
/// the bound where it is, whether it was met, and with the bound 40 levels
/// further, which nothing but a loop meets. `None` where it gave up.
pub fn reference(schema: &Document, inner: &str, depth: usize) -> Option<(Known, bool, Known)> {
    let doc = parse(inner);
    let t = schema.root().get("$defs").get("t");
    let of = |bound: usize| {
        let mut e = Reference::new(schema.root(), bound);
        let known = e.eval(t, doc.root(), depth).0;
        (e.steps > 0).then_some((known, e.met))
    };
    let (known, met) = of(MAX_DEPTH)?;
    let further = match met {
        true => of(MAX_DEPTH + 40).map_or(Unknown, |(known, _)| known),
        false => known,
    };
    Some((known, met, further))
}

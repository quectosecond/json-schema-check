//! `hurt [MILLIS [BYTES [NAME]]]`: instances made to cost much against small schemas,
//! each doubled in size until a step takes MILLIS (300) or has BYTES (a
//! million); the cases whose name has NAME in it, or all. Prints, for the
//! parse, the verdict, every error and (`uniqueItems`) the generated code's
//! routine, the last time and by how much the last step multiplied it: for a
//! doubling 2 is in proportion and 4 the square.
//!
//! `hurt patterns REPOSITORY`: the tuning set's patterns
//! (`bench/sets/tuning.txt`; the held-out set is not read) against strings
//! made of their own characters, 20,000 and 80,000 bytes long.
//!
//! The clock is rough, nothing for the record. Run it with a limit on memory.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Mutex;
use std::time::Instant;
use std::{env, fs};

use json_schema_check::codegen::rt;
use json_schema_check::ecma::Pattern;
use json_schema_check::registry::{parse, parse_options, parse_with};
use json_schema_check::{Registry, Schema};
use json_schema_check_fuzz::on_big_stack;
use smalti_json::Value;

type Make = fn(usize) -> String;

fn list(n: usize, f: impl Fn(usize) -> String) -> String {
    let all: Vec<String> = (0..n).map(f).collect();
    format!("[{}]", all.join(","))
}

fn members(n: usize, f: impl Fn(usize) -> String) -> String {
    let all: Vec<String> = (0..n).map(|i| format!("\"{}\":1", f(i))).collect();
    format!("{{{}}}", all.join(","))
}

fn nest(n: usize, open: &str, last: &str, close: &str) -> String {
    format!("{}{last}{}", open.repeat(n), close.repeat(n))
}

/// Strings that the support module's hash (`src/codegen/rt.rs`, `mix`) takes
/// to one value: 16 ASCII characters, the first eight free and the last eight
/// chosen for them.
fn one_hash(n: usize) -> Vec<String> {
    let mix = |h: u64, x: u64| {
        let y = (h.rotate_left(26) ^ x).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        y ^ (y >> 32)
    };
    // One in some 3,000 will do, so they are looked for once, and kept.
    static ALL: Mutex<(u32, Vec<String>)> = Mutex::new((0, Vec::new()));
    let mut all = ALL.lock().unwrap();
    while all.1.len() < n {
        let i = all.0;
        all.0 += 1;
        let first: [u8; 8] =
            std::array::from_fn(|k| b"0123456789abcdef"[(i >> (4 * k)) as usize & 15]);
        let second = mix(16, u64::from_le_bytes(first)).rotate_left(26) ^ 0x4242_4242_4242_4242;
        let b = second.to_le_bytes();
        let plain = |c: &u8| (0x20..0x7F).contains(c) && !b"\"\\".contains(c);
        if b.iter().all(plain) {
            let both = [first, b].concat();
            all.1.push(String::from_utf8(both).unwrap());
        }
    }
    all.1[..n].to_vec()
}

/// `(name, schema, the instance of size n)`; one named "nested" grows by
/// levels. `R` stands for a reference to the root and `A` for `properties`
/// whose `a` is one.
#[rustfmt::skip]
const CASES: &[(&str, &str, Make)] = &[
    ("unique, integers of one f64", r#"{"uniqueItems":true}"#, |n| list(n, |i| format!("1000000000{i:016}"))),
    ("unique, decimals of one f64", r#"{"uniqueItems":true}"#, |n| list(n, |i| format!("0.1000000000000000000{i:08}1"))),
    ("unique, short strings", r#"{"uniqueItems":true}"#, |n| list(n, |i| format!("\"{i:x}\""))),
    ("unique, strings of one hash", r#"{"uniqueItems":true}"#, |n| { let all = one_hash(n); list(n, |i| format!("\"{}\"", all[i])) }),
    ("unique, strings with a long prefix", r#"{"uniqueItems":true}"#, |n| list(n, |i| format!("\"{}{i:08}\"", "p".repeat(200)))),
    ("unique, arrays with a long prefix", r#"{"uniqueItems":true}"#, |n| list(n, |i| format!("[{}{i}]", "1,".repeat(100)))),
    ("unique, arrays of one f64", r#"{"uniqueItems":true}"#, |n| list(n, |i| format!("[1000000000{i:016}]"))),
    ("unique, objects of one f64", r#"{"uniqueItems":true}"#, |n| list(n, |i| format!("{{\"a\":1000000000{i:016}}}"))),
    ("unique, nested, 20 items a level", r#"{"uniqueItems":true,"items":R}"#, |n| nest(n, "[", "0", ",1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20]")),
    ("unique, nested, two that differ last", r#"{"uniqueItems":true,"items":R}"#, |n| format!("[{},{}]", nest(n, "[", "1", "]"), nest(n, "[", "2", "]"))),
    ("members with a long prefix", r#"{"properties":{"a":true},"required":["a"],"additionalProperties":{"type":"integer"}}"#, |n| members(n, |i| format!("{}{i:08}", "p".repeat(200)))),
    ("members, none known", r#"{"properties":{"a":true},"additionalProperties":false}"#, |n| members(n, |i| format!("k{i}"))),
    ("members, names of one hash", r#"{"required":["a"]}"#, |n| { let all = one_hash(n); members(n, |i| all[i].clone()) }),
    ("propertyNames", r#"{"propertyNames":{"pattern":"^a.*z$","maxLength":3}}"#, |n| members(n, |i| format!("a{i}"))),
    ("unevaluatedProperties past anyOf", r#"{"anyOf":[{"properties":{"a":true}},{"patternProperties":{"^k":true}},{"required":["b"]}],"unevaluatedProperties":false}"#, |n| members(n, |i| format!("k{i}"))),
    ("unevaluatedItems past contains", r#"{"contains":{"type":"integer"},"unevaluatedItems":{"type":"string"}}"#, |n| list(n, |i| ["1", "\"x\""][i % 2].into())),
    ("unevaluatedProperties past allOf, nested", r#"{"allOf":[{A}],"unevaluatedProperties":false}"#, |n| nest(n, "{\"a\":", "{\"b\":1}", "}")),
    ("unevaluatedProperties recursing, nested", r#"{"unevaluatedProperties":R,"required":["a"]}"#, |n| nest(n, "{\"a\":", "{}", "}")),
    ("contains, nested", r#"{"type":"array","contains":R}"#, |n| nest(n, "[", "", "]")),
    ("contains, nested, two items a level", r#"{"type":"array","contains":R,"maxContains":5}"#, |n| nest(n, "[1,", "[]", "]")),
    ("items and contains, nested: asked twice by the schema", r#"{"items":R,"contains":R}"#, |n| nest(n, "[", "1", "]")),
    ("an error a level, nested", r#"{A,"required":["b"]}"#, |n| nest(n, "{\"a\":", "{}", "}")),
    ("oneOf by a tag, nested, wrong last", r#"{"oneOf":[{"properties":{"t":{"const":1},"a":R},"required":["t"]},{"properties":{"t":{"const":2},"a":R},"required":["t"]}]}"#, |n| nest(n, "{\"a\":", "{\"t\":3}", ",\"t\":1}")),
    ("multipleOf 7, a long integer", r#"{"multipleOf":7}"#, |n| "1".repeat(n * 8)),
    ("multipleOf 0.7, a long decimal", r#"{"multipleOf":0.7}"#, |n| format!("1.{}", "1".repeat(n * 8))),
    ("multipleOf 1e-300, a long integer", r#"{"multipleOf":1e-300}"#, |n| "3".repeat(n * 8)),
    ("multipleOf 1.7976931348623157e308, a long integer", r#"{"multipleOf":1.7976931348623157e308}"#, |n| "3".repeat(n * 8)),
    ("multipleOf 9007199254740993, a long decimal", r#"{"multipleOf":9007199254740993}"#, |n| format!("{}.5", "9".repeat(n * 8))),
    ("multipleOf 7, a large exponent", r#"{"multipleOf":7}"#, |n| format!("1e{}", n * 1_000)),
    ("multipleOf 0.7, large negative exponents", r#"{"items":{"multipleOf":0.7}}"#, |n| list(n, |i| format!("{}e-{}", i + 1, i * 999))),
    ("multipleOf 7, digits and an exponent, long both", r#"{"multipleOf":7}"#, |n| format!("{}e{}", "7".repeat(n * 8), "9".repeat(n))),
    ("multipleOf 7, many long numbers", r#"{"items":{"multipleOf":7}}"#, |n| list(n / 16 + 1, |_| "1".repeat(2_000))),
    ("integer, a long decimal", r#"{"type":"integer"}"#, |n| format!("1.{}1", "0".repeat(n * 8))),
    ("integer, a long number with an exponent", r#"{"type":"integer"}"#, |n| format!("1.{}1e{}", "0".repeat(n * 8), n * 8)),
    ("bounds, a long decimal at the bound", r#"{"minimum":1,"maximum":1,"exclusiveMinimum":0.1,"exclusiveMaximum":1.1}"#, |n| format!("1.{}1", "0".repeat(n * 8))),
    ("bounds, a long integer", r#"{"minimum":1e308,"maximum":1e309}"#, |n| "1".repeat(n * 8)),
    ("bounds, many long numbers", r#"{"items":{"minimum":1,"maximum":2}}"#, |n| list(n / 16 + 1, |_| format!("1.{}1", "0".repeat(2_000)))),
    ("const 1, a long decimal", r#"{"const":1}"#, |n| format!("1.{}1", "0".repeat(n * 8))),
    ("const 1e400, digits of its value", r#"{"const":1e400}"#, |n| format!("1{}.{}", "0".repeat(400), "0".repeat(n * 8))),
    ("const, an object of long numbers", r#"{"const":{"a":[1,1e400]}}"#, |n| format!("{{\"a\":[1.{0},1e400{1}]}}", "0".repeat(n * 8), "")),
    ("an enum of numbers, long numbers", r#"{"items":{"enum":[1,2.5,1e400]}}"#, |n| list(n / 16 + 1, |i| format!("1.{}{i}", "0".repeat(400)))),
    ("lengths", r#"{"items":{"minLength":3,"maxLength":9000000}}"#, |n| format!("[\"{}\"]", "\u{e9}".repeat(n * 8))),
];

fn time<T>(f: impl FnOnce() -> T) -> f64 {
    let t = Instant::now();
    std::hint::black_box(f());
    t.elapsed().as_secs_f64() * 1e3
}

fn run(name: &str, schema: &str, make: Make, millis: f64, most_bytes: usize) {
    let r = r##"{"$ref":"#"}"##;
    let schema = schema
        .replace(":R", &format!(":{r}"))
        .replace("{A", &format!("{{\"properties\":{{\"a\":{r}}}"));
    let mut reg = Registry::new();
    let root = reg
        .add("https://jsc.invalid/s.json", schema.as_bytes())
        .unwrap();
    let schema = Schema::compile(&reg, root).unwrap();
    let unique = name.starts_with("unique, ");
    let nested = name.contains("nested");
    let opts = parse_options();
    let mut n = if nested { 4 } else { 64 };
    let mut before = [0.0f64; 4];
    let mut step = "once";
    loop {
        let text = make(n);
        let parsing = time(|| parse_with(text.as_bytes(), &opts).map(|_| ()));
        let doc = parse_with(text.as_bytes(), &opts).unwrap();
        let v: Value<'_> = doc.root();
        let now = [
            parsing,
            time(|| schema.is_valid(v)),
            time(|| schema.validate(v).errors.len()),
            if unique {
                time(|| rt::has_duplicate(v))
            } else {
                0.0
            },
        ];
        let most = now.iter().fold(0.0f64, |a, &b| a.max(b));
        // A cost that doubles with each level is met before it is past
        // waiting for.
        let near = nested && most > 1.0;
        let next = if near { n + n / 8 + 1 } else { n * 2 };
        if most > millis || text.len() > most_bytes || n > 1 << 24 || nested && next > 1_000 {
            print!("{name}: n {n}, {} bytes, {step}:", text.len());
            for (i, k) in ["parse", "verdict", "every error", "generated"]
                .iter()
                .enumerate()
                .take(if unique { 4 } else { 3 })
            {
                print!(
                    " {k} {:.2} ms (x{:.1})",
                    now[i],
                    now[i] / before[i].max(1e-4)
                );
            }
            println!();
            return;
        }
        step = if near { "an eighth more" } else { "doubled" };
        before = now;
        n = next;
    }
}

fn walk(v: Value<'_>, all: &mut BTreeSet<String>) {
    for x in v.array_iter() {
        walk(x, all);
    }
    for (k, x) in v.object_iter() {
        match k {
            "pattern" => all.extend(x.as_str().map(str::to_string)),
            "patternProperties" => all.extend(x.object_iter().map(|(k, _)| k.to_string())),
            _ => {}
        }
        walk(x, all);
    }
}

fn patterns(root: &Path) {
    let mut all = BTreeSet::new();
    let sets = fs::read_to_string(root.join("bench/sets/tuning.txt")).unwrap();
    for l in sets.lines().filter(|l| l.starts_with("schema ")) {
        let p = root
            .join("data/bench")
            .join(l.split_whitespace().last().unwrap());
        if let Ok(d) = parse(&fs::read(p).unwrap()) {
            walk(d.root(), &mut all);
        }
    }
    // Times for four times the length, milliseconds, pattern and string.
    let mut rows: Vec<(f64, f64, String)> = Vec::new();
    let mut tried = 0;
    for p in &all {
        let Ok(re) = Pattern::compile(p) else {
            continue;
        };
        tried += 1;
        let word: String = p.chars().filter(|c| c.is_alphanumeric()).collect();
        let mut units: BTreeSet<String> = p.chars().map(|c| c.to_string()).collect();
        units.extend([p.as_str(), &word, "a", "0", " ", "a.", "a-", "/a"].map(str::to_string));
        units.remove("");
        for u in &units {
            for (head, tail) in [("", ""), ("", "\u{0}"), (word.as_str(), "!")] {
                let of = |n: usize| format!("{head}{}{tail}", u.repeat(n / u.len() + 1));
                let best = |s: &str| {
                    let runs = (0..3).map(|_| time(|| re.is_match(s)));
                    runs.fold(f64::MAX, f64::min)
                };
                let (a, b) = (best(&of(20_000)), best(&of(80_000)));
                rows.push((b / a, b, format!("{p:?} on {u:?} ({head:?}, {tail:?})")));
            }
        }
    }
    let show = |what: &str, rows: &[(f64, f64, String)]| {
        println!("{what}:");
        for (r, ms, t) in rows.iter().take(8) {
            let t: String = t.chars().take(300).collect();
            println!("  x{r:.1}, {ms:.2} ms: {t}");
        }
    };
    println!("{tried} patterns, {} strings", rows.len());
    rows.sort_by(|a, b| b.1.total_cmp(&a.1));
    show("the slowest at 80,000 bytes", &rows);
    rows.retain(|r| r.1 > 0.05);
    rows.sort_by(|a, b| b.0.total_cmp(&a.0));
    show("the most for four times the length", &rows);
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.get(1).is_some_and(|a| a == "patterns") {
        return patterns(Path::new(&args[2]));
    }
    let millis = args.get(1).map_or(300.0, |m| m.parse().unwrap());
    let most_bytes = args.get(2).map_or(1_000_000, |m| m.parse().unwrap());
    let only = args.get(3).map_or("", |s| s);
    for &(name, schema, make) in CASES.iter().filter(|c| c.0.contains(only)) {
        on_big_stack(move || run(name, schema, make, millis, most_bytes));
    }
}

//! The differential of generated code against the interpreter (step 10.5,
//! `CODEGEN.md`): the inputs. Stage 6's differential (a scratch harness that
//! compared two builds of the runtime, `METRICS.md`, rounds 27 to 64)
//! ported, with generated code as the second side: random schemas of the
//! three drafts weighted towards small subschemas, chains of every kind of
//! link to the depth bound, and the rounds' hand-written cases; with
//! instances that hold duplicate keys added (`dups`, and a few for every
//! random schema).
//!
//! Included by `build.rs`, which writes a module for each case of each part
//! it is given, and by `tests/diff.rs`, which builds the same cases again
//! and compares each module's `is_valid` with the runtime's on every
//! instance. Both read a part by its name ([`part`]), so the two always
//! see the same cases. Every schema is loaded under `https://jsc.invalid/`
//! (the generator refuses `file:` URIs, which stage 6's cases used). Each
//! round's file (`r27.rs` to `r64.rs`) keeps its header, which says what
//! that round changed in the runtime and what its cases reach; here they
//! are inputs, and only the verdict is compared.
//!
//! A part's name:
//! - `random:SEED:FROM:TO`: the random schemas FROM to TO (exclusive) of
//!   the stream SEED gives; `patterns:...` the same with two assertions in
//!   five a `pattern` (round 29), `objects:...` with half the composites a
//!   `type` `object` with `required` and an in-place applicator (round 30),
//!   `wide:...` as `objects` with names of every length class, objects of
//!   up to 15 names and at times more than 64, and instances to match
//!   ([`WIDE_KEYS`]; round 81: `KEYS`' six short names never reach the
//!   switch, the table form's hashed table or the bit set);
//! - `corpus:N:K`: every N-th case of the hand-written corpus ([`corpus`]),
//!   from the K-th;
//! - `chains:PATTERN:WHERE`: chains of links of the pattern's kinds, `far`
//!   from the depth bound (1 to 60 links), at the runtime's `bound`, or at
//!   the `limit` past which generated code leaves the verdict to the
//!   runtime;
//! - `edges`: `tests/edges.rs`' numbers, strings and patterns;
//! - `loops`: references that lead to themselves and consume nothing, under
//!   the keywords that invert or count results ([`loops`]);
//! - `marks`: the characters that mean something in the generator's text
//!   (the pair it once marked names with) or to rustc (the bidirectional
//!   controls), in every place a schema's text is written;
//!   `marked:SEED:FROM:TO`: `random`'s schemas with their strings written
//!   with them;
//! - `dups`: schemas of every member keyword against objects with
//!   duplicate keys;
//! - `names`: more names than the generator compares one after another, in
//!   every kind of group its switch makes of them (step 10.8).

#![allow(dead_code, clippy::all, clippy::pedantic)]

mod r27;
mod r32;
mod r34;
mod r35;
mod r53;
mod r54;
mod r55;
mod r60;
mod r61;
mod r62;
mod r63;
mod r64;

/// The base URI of every case's first document.
pub const BASE: &str = "https://jsc.invalid/s.json";

/// One schema (its documents, the first the root) and its instances.
pub struct Case {
    /// The group it belongs to.
    pub label: String,
    pub docs: Vec<(String, String)>,
    pub instances: Vec<String>,
}

/// Where the cases go as they are written (stage 6's tally, which ran
/// them).
#[derive(Default)]
pub struct Tally {
    pub label: String,
    pub cases: Vec<Case>,
}

pub fn check(t: &mut Tally, docs: &[(&str, &str)], instances: &[String]) {
    t.cases.push(Case {
        label: t.label.clone(),
        docs: docs
            .iter()
            .map(|(u, s)| (u.to_string(), s.to_string()))
            .collect(),
        instances: instances.to_vec(),
    });
}

/// The cases of the part `name` (the module's documentation).
pub fn part(name: &str) -> Vec<Case> {
    let f: Vec<&str> = name.split(':').collect();
    let num = |i: usize| -> usize {
        f.get(i)
            .and_then(|s| s.parse().ok())
            .unwrap_or_else(|| panic!("{name}: field {i} is not a number"))
    };
    match f[0] {
        "random" | "patterns" | "objects" => random(
            num(1) as u64,
            num(2),
            num(3),
            f[0] == "patterns",
            f[0] == "objects",
        ),
        "wide" => {
            WIDE.with(|w| w.set(true));
            let cases = random(num(1) as u64, num(2), num(3), false, true);
            WIDE.with(|w| w.set(false));
            cases
        }
        "corpus" => {
            let (n, k) = (num(1), num(2));
            corpus().into_iter().skip(k).step_by(n.max(1)).collect()
        }
        "chains" => {
            let mut t = Tally {
                label: name.to_string(),
                ..Tally::default()
            };
            chains(&mut t, f[1].as_bytes(), f[2]);
            t.cases
        }
        "dups" => {
            let mut t = Tally {
                label: "dups".to_string(),
                ..Tally::default()
            };
            dups(&mut t);
            t.cases
        }
        "names" => {
            let mut t = Tally {
                label: "names".to_string(),
                ..Tally::default()
            };
            names(&mut t);
            t.cases
        }
        "edges" => edges(),
        "loops" => loops(),
        "marks" => {
            let mut t = Tally {
                label: "marks".to_string(),
                ..Tally::default()
            };
            marks(&mut t);
            t.cases
        }
        "marked" => marked(num(1) as u64, num(2), num(3)),
        _ => panic!("{name}: no such part"),
    }
}

/// References that lead to themselves and consume nothing: only the depth
/// bound ends them, so the runtime refuses each instance that enters one,
/// whatever the keyword does with its result. A loop of `$ref`s alone (`l`,
/// `m`) has no result generated code could know, and it took it for
/// `false`, which `not` made valid; one through another keyword (`n`) hands
/// over. The last schemas enter theirs with some instances or none.
fn loops() -> Vec<Case> {
    const KEYWORDS: &[&str] = &[
        r##""$ref":"#/$defs/l""##,
        r##""not":{"$ref":"#/$defs/l"}"##,
        r##""not":{"$ref":"#/$defs/m"}"##,
        r##""oneOf":[{"$ref":"#/$defs/l"},true]"##,
        r##""anyOf":[{"$ref":"#/$defs/l"},true]"##,
        r##""if":{"$ref":"#/$defs/l"},"then":false"##,
        r##""contains":{"$ref":"#/$defs/l"},"minContains":0,"maxContains":0"##,
        r##""not":{"properties":{"a":{"$ref":"#/$defs/l"}}}"##,
        r##""not":{"items":{"$ref":"#/$defs/l"}}"##,
        r##""items":{"not":{"$ref":"#/$defs/m"}}"##,
        r##""not":{"$ref":"#/$defs/n"}"##,
        r##""not":{"items":{"$ref":"#/$defs/n"}}"##,
        r##""properties":{"z":{"not":{"$ref":"#/$defs/l"}}}"##,
        r##""anyOf":[true,{"$ref":"#/$defs/l"}]"##,
        r##""if":true,"else":{"$ref":"#/$defs/l"}"##,
    ];
    let instances = ["1", r#""x""#, "[]", "[1]", r#"{"a":1}"#, r#"{"z":1}"#];
    let case = |keywords: &&str| Case {
        label: "loops".to_string(),
        docs: vec![(
            BASE.to_string(),
            format!(
                r##"{{{keywords},"$defs":{{"l":{{"$ref":"#/$defs/l"}},"m":{{"$ref":"#/$defs/o"}},"o":{{"$ref":"#/$defs/m"}},"n":{{"allOf":[{{"$ref":"#/$defs/n"}}]}}}}}}"##
            ),
        )],
        instances: instances.map(str::to_string).to_vec(),
    };
    KEYWORDS.iter().map(case).collect()
}

/// `tests/edges.rs`' numbers, strings and patterns (step 10.5): each schema
/// with the instances those tests give it, one case a schema.
fn edges() -> Vec<Case> {
    let big = |a: &str, b: &str| format!("[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,{a},{b}]");
    let zeros = |n: usize| "0".repeat(n);
    let large = format!("0.{}15e700000", zeros(69_999));
    let one = format!("0.{}1e700000", zeros(699_999));
    let huge = format!("0.{}1e7000000", zeros(69_700));
    let long_one = "1.0000000000000000001";
    let mut by: Vec<(String, Vec<String>)> = Vec::new();
    let mut add = |schema: &str, instance: &str| match by.iter_mut().find(|(s, _)| s == schema) {
        Some((_, v)) => v.push(instance.to_string()),
        None => by.push((schema.to_string(), vec![instance.to_string()])),
    };
    for i in [
        "1.0",
        "1e3",
        "123456789012345678901234567890123456789012345",
        "1e400",
        "1.5e400",
        "1.5",
        "1.0000000000000002",
        "1e-400",
        "3",
        &large,
        &one,
        &huge,
    ] {
        add(r#"{"type":"integer"}"#, i);
    }
    for (s, i) in [
        (r#"{"maximum":9007199254740992}"#, "9007199254740993"),
        (r#"{"maximum":9007199254740992.0}"#, "9007199254740993"),
        (r#"{"maximum":1e400}"#, "1e399"),
        (r#"{"maximum":1e400}"#, "1e10000000000000000000"),
        (r#"{"exclusiveMaximum":1e400}"#, "1e400"),
        (r#"{"minimum":-1e400}"#, "-1e399"),
        (r#"{"const":1e400}"#, "10e399"),
        (
            r#"{"const":18446744073709551616}"#,
            "18446744073709551616.0",
        ),
        (r#"{"enum":[[1,{"a":2}]]}"#, r#"[1.0,{"a":2e0}]"#),
        (r#"{"const":100000000000000000000000}"#, "1e23"),
        (r#"{"maximum":99999999999999991611392}"#, "1e23"),
        (r#"{"multipleOf":7}"#, "7e22"),
        (r#"{"multipleOf":7}"#, "1e400"),
        (r#"{"multipleOf":7}"#, "1e-400"),
        (r#"{"multipleOf":0.01}"#, "19.99"),
        (r#"{"multipleOf":0.1}"#, "0.3"),
        (r#"{"multipleOf":0.1}"#, "0.30000000000000004"),
        (r#"{"multipleOf":0.1}"#, "0.1000000000000000000001"),
        (r#"{"multipleOf":0.1}"#, "0.35"),
        (r#"{"multipleOf":0.1}"#, "1"),
        (r#"{"multipleOf":0.1000000000000000000001}"#, "1"),
        (r#"{"multipleOf":0.1000000000000000000001}"#, "0.35"),
        (r#"{"multipleOf":0.05}"#, "1"),
        (r#"{"multipleOf":0.05}"#, "0.35"),
        (r#"{"multipleOf":3}"#, "3e400"),
        (r#"{"multipleOf":1e-300}"#, "1e300"),
        (
            r#"{"multipleOf":123456789012345678901234567890}"#,
            "246913578024691357802469135780",
        ),
        (r#"{"maximum":0.1}"#, "0.1000000000000000000001"),
        (r#"{"maximum":0.1}"#, "0.1"),
        (r#"{"maximum":0.1}"#, "0.2"),
        (r#"{"const":0.1}"#, "0.1000000000000000000001"),
        (r#"{"const":0.1}"#, "0.1"),
        (
            r#"{"minimum":100000000000000000000000000000000000000001}"#,
            "1e41",
        ),
        (
            r#"{"minimum":100000000000000000000000000000000000000001}"#,
            "100000000000000000000000000000000000000000",
        ),
        (
            r#"{"minimum":100000000000000000000000000000000000000000}"#,
            "1e41",
        ),
        (r#"{"enum":[1.5, 2]}"#, "1.5"),
        (r#"{"minimum":0}"#, "0.5"),
        (r#"{"multipleOf":2}"#, "3.5"),
        (r#"{"multipleOf":2}"#, "1e10000000000000000000"),
        (r#"{"multipleOf":0.5}"#, "1e10000000000000000000"),
        (r#"{"enum":[0.5, 1.5]}"#, "2.5"),
        (r#"{"exclusiveMinimum":1e400}"#, "1e10000000000000000000"),
        (r#"{"maximum":1e-10000000000000000000}"#, "1e-400"),
        (
            r#"{"const":1e1152921504606846976}"#,
            "1e1152921504606846977",
        ),
        (
            r#"{"const":0.5e1152921504606846977}"#,
            "5e1152921504606846975",
        ),
        (
            r#"{"const":0.5e1152921504606846977}"#,
            "5e1152921504606846976",
        ),
        (
            r#"{"const":1e-1152921504606846976}"#,
            "1e-1152921504606846977",
        ),
        (r#"{"multipleOf":1e-2147483648}"#, "1e39"),
        (r#"{"multipleOf":1e-2147483648}"#, "1e-2147483649"),
        (r#"{"const":1.5}"#, &large),
        (r#"{"maximum":2}"#, &large),
        (r#"{"multipleOf":3}"#, &large),
        (r#"{"maximum":1e300}"#, &huge),
        (r#"{"const":1e299}"#, &huge),
        (r#"{"const":1}"#, &one),
        (r#"{"enum":[1]}"#, &one),
        (r#"{"minimum":1}"#, &one),
        (r#"{"maximum":0.5}"#, &one),
        (r#"{"maxLength":1}"#, "\"\u{1F600}\""),
        (r#"{"maxLength":1}"#, r#""😀""#),
        (r#"{"minLength":2}"#, "\"\u{1F600}\""),
        (r#"{"pattern":"^\\s$"}"#, "\"\u{3000}\""),
        (r#"{"pattern":"^.$"}"#, "\"\u{2029}\""),
        (r#"{"pattern":"^\\cA$"}"#, r#""\u0001""#),
        (r#"{"pattern":"(?=a)a"}"#, r#""ba""#),
        (r#"{"pattern":"^(?!x-)"}"#, r#""x-a""#),
        (r#"{"pattern":"^\\p{Lu}\\p{Ll}+$"}"#, "\"\u{c9}lan\""),
        (r#"{"pattern":"^(a|b)\\1$"}"#, r#""ab""#),
        (
            r#"{"patternProperties":{"^\\p{digit}+$":{"type":"string"}}}"#,
            "{\"\u{0664}\u{0662}\":\"x\",\"a\":1}",
        ),
    ] {
        add(s, i);
    }
    let unique = r#"{"uniqueItems":true}"#;
    for i in [
        "[1e400, 10e399]".to_string(),
        "[0.5, 1.5]".to_string(),
        "[1, 1.0]".to_string(),
        format!("[1, {long_one}]"),
        format!("[1, {one}]"),
        big("9007199254740993", "9007199254740993.0"),
        big("200000000000000000000000000000000000000000", "2e41"),
        big("9007199254740993", "9007199254740992.0"),
        big("[9007199254740993]", "[9007199254740992.0]"),
        big(
            "{\"a\":2e41}",
            "{\"a\":200000000000000000000000000000000000000000}",
        ),
    ] {
        add(unique, &i);
    }
    by.into_iter()
        .map(|(schema, instances)| Case {
            label: "edges".to_string(),
            docs: vec![(BASE.to_string(), schema)],
            instances,
        })
        .collect()
}
/// The characters that mean something in the text the generator writes, or
/// to rustc where they stand raw in it: the pair it marked names with up to
/// step 10.5b, and the bidirectional controls, in pairs.
const MARKS: &[(&str, &str)] = &[
    ("\u{27ea}", "\u{27eb}"),
    ("\u{202a}", "\u{202c}"),
    ("\u{202e}", "\u{202d}"),
    ("\u{202b}", "\u{2069}"),
    ("\u{2066}", "\u{2069}"),
    ("\u{2067}", "\u{2068}"),
];

/// Every place a schema's text is written, with each pair of [`MARKS`] for
/// `<` and `>`: alone, as a pair, the wrong way round, and shaped like the
/// generator's own name tokens. Each instance is run as it is and with the
/// characters taken out, which is what a generator that drops them accepts.
fn marks(t: &mut Tally) {
    let eight = |f: &dyn Fn(usize) -> String| (0..8).map(f).collect::<Vec<_>>().join(",");
    // Constants that name each other's functions, or their own, beside
    // functions that are one: a token read in a constant would be renamed,
    // and two functions that differ there alone taken for one.
    let named = format!(
        r#"{{"properties":{{{},{}}}}}"#,
        eight(&|i| format!(r#""p{i}":{{"type":["string","null"],"enum":["<f{i}>",null]}}"#)),
        eight(&|i| format!(r#""q{i}":{{"type":"array","items":{{"type":"string"}}}}"#)),
    );
    let mut named_by: Vec<String> = Vec::new();
    for i in 0..8 {
        for j in 0..8 {
            named_by.push(format!(r#"{{"p{i}":"<f{j}>"}}"#));
        }
        named_by.push(format!(r#"{{"q{i}":["<f{i}>"]}}"#));
        named_by.push(format!(r#"{{"q{i}":[1]}}"#));
    }
    let many = format!(
        r#"{{"properties":{{{}}},"required":["n3>"],"additionalProperties":false}}"#,
        (0..12)
            .map(|i| format!(r#""n{i}>":{{"maximum":{i}}}"#))
            .collect::<Vec<_>>()
            .join(",")
    );
    let own = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<String>>();
    let cases: Vec<(String, Vec<String>)> = vec![
        (
            r#"{"properties":{"a<":{"type":"string"}},"required":["b>"]}"#.into(),
            own(&[
                r#"{"b>":1}"#,
                r#"{"a<":1,"b>":1}"#,
                r#"{"a<":"s","b>":1}"#,
                r#"{"a":1,"b>":1}"#,
                r#"{"a<":"s"}"#,
            ]),
        ),
        (
            r#"{"properties":{"<f1>":{"const":"<f2>"},"<v>":{"enum":["<@>","<NAME>","><"]}},"required":["<SELF>"]}"#.into(),
            own(&[
                r#"{"<SELF>":1}"#,
                r#"{"<SELF>":1,"<f1>":"<f2>","<v>":"<@>"}"#,
                r#"{"<SELF>":1,"<f1>":"<f1>"}"#,
                r#"{"<SELF>":1,"<v>":"<NAME>"}"#,
                r#"{"<SELF>":1,"<v>":"><"}"#,
                r#"{"<SELF>":1,"<v>":"<>"}"#,
            ]),
        ),
        (named, named_by),
        (
            many,
            own(&[
                r#"{"n3>":3}"#,
                r#"{"n3>":4}"#,
                r#"{"n3>":1,"n11>":12}"#,
                r#"{"n3>":1,"n11>":11}"#,
                r#"{"n3":1}"#,
            ]),
        ),
        (
            r#"{"pattern":"^a<+(<f1>)?>$"}"#.into(),
            own(&[r#""a<>""#, r#""a<<<f1>>""#, r#""a<""#, r#""af1""#]),
        ),
        (
            r#"{"patternProperties":{"^<":{"type":"integer"}},"propertyNames":{"enum":["<a","a>","b"]}}"#.into(),
            own(&[
                r#"{"<a":1}"#,
                r#"{"<a":"x"}"#,
                r#"{"a>":"x"}"#,
                r#"{"b":"x"}"#,
                r#"{"<b":1}"#,
            ]),
        ),
        (
            r#"{"enum":[{"a<":["b>","<f1>"]},["<f0>"],1]}"#.into(),
            own(&[r#"{"a<":["b>","<f1>"]}"#, r#"["<f0>"]"#, r#"["f0>"]"#, "1"]),
        ),
        (
            r#"{"oneOf":[{"properties":{"t<":{"const":"x<"}},"required":["t<"]},{"properties":{"t<":{"const":"x>"},"u":{"type":"null"}},"required":["t<","u"]}]}"#.into(),
            own(&[
                r#"{"t<":"x<"}"#,
                r#"{"t<":"x>"}"#,
                r#"{"t<":"x>","u":null}"#,
                r#"{"t<":"x","u":null}"#,
            ]),
        ),
        (
            r##"{"$id":"https://jsc.invalid/<f0>/s>.json","title":"<f0>","$comment":"> <","$defs":{"d<":{"$anchor":"a","const":"<"}},"items":{"$ref":"#a"},"dependentRequired":{"a<":["b>"]},"unevaluatedProperties":{"const":">"}}"##.into(),
            own(&[
                r#"["<"]"#,
                r#"[">"]"#,
                r#"{"a<":">"}"#,
                r#"{"a<":">","b>":">"}"#,
                r#"{"c":"<"}"#,
            ]),
        ),
        (
            r#"{"minLength":2,"maxLength":3,"not":{"const":"<>"}}"#.into(),
            own(&[r#""<>""#, r#""<a>""#, r#""<""#, r#""><""#, r#""<<>>""#]),
        ),
    ];
    for (l, r) in MARKS {
        let set = |s: &str| s.replace('<', l).replace('>', r);
        for (schema, instances) in &cases {
            let mut all: Vec<String> = instances.iter().map(|s| set(s)).collect();
            all.extend(instances.iter().map(|s| s.replace(['<', '>'], "")));
            check(
                t,
                &[(&set("https://jsc.invalid/<f0>/s>.json"), &set(schema))],
                &all,
            );
        }
    }
}

/// `random`'s schemas and instances with their names and strings written
/// with [`MARKS`]' characters: each of the ten they are made of changed for
/// one of a list, another choice for each schema, the same in the schema
/// and its instances. A part of its own, so that the streams of `random`
/// stay as they were.
fn marked(seed: u64, from: usize, to: usize) -> Vec<Case> {
    const WORDS: [&str; 10] = ["a", "b", "c", "x", "y", "ab", "abc", "xyz", "aaaa", "ba"];
    const FOR: [&str; 19] = [
        "a\u{27ea}",
        "\u{27eb}b",
        "\u{27ea}f1\u{27eb}",
        "\u{27ea}f2\u{27eb}",
        "\u{27ea}v\u{27eb}",
        "\u{27ea}@\u{27eb}",
        "\u{27ea}",
        "\u{27eb}",
        "\u{202e}",
        "\u{27ea}m1\u{27eb}",
        "\u{27ea}NAME\u{27eb}",
        "a",
        "\u{2066}a\u{2069}",
        "\u{27ea}SELF\u{27eb}",
        "\u{27eb}\u{27ea}",
        "\u{27ea}f1_a\u{27eb}",
        "\u{202a}b\u{202c}",
        "\u{27ea}f0_own\u{27eb}",
        "f1",
    ];
    let mut cases = random(seed, from, to, false, false);
    for (i, case) in cases.iter_mut().enumerate() {
        let k = from + i;
        let put = |s: &str| -> String {
            // No string of `random`'s holds an escaped quote.
            s.split('"')
                .enumerate()
                .map(|(n, w)| match w {
                    _ if n % 2 == 0 => w.to_string(),
                    "^a" => "^a?\u{27ea}".to_string(),
                    "b$" => "\u{27eb}$".to_string(),
                    "^[ab]+$" => "^[ab\u{27ea}\u{27eb}\u{202e}]+$".to_string(),
                    _ => match WORDS.iter().position(|x| *x == w) {
                        Some(at) => FOR[(at + k) % FOR.len()].to_string(),
                        None => w.to_string(),
                    },
                })
                .collect::<Vec<_>>()
                .join("\"")
        };
        case.label = format!("marked {seed}");
        for (_, text) in &mut case.docs {
            *text = put(text);
        }
        for text in &mut case.instances {
            *text = put(text);
        }
    }
    cases
}

/// The hand-written corpus: every round's cases, in a fixed order.
pub fn corpus() -> Vec<Case> {
    let mut t = Tally::default();
    cases30(&mut t);
    r32::cases32(&mut t);
    r34::cases34(&mut t);
    r35::cases35(&mut t);
    r27::cases27(&mut t);
    r53::cases53(&mut t);
    r54::cases54(&mut t);
    r55::cases55(&mut t);
    r60::cases60(&mut t);
    r61::cases61(&mut t);
    r61::cases61b(&mut t);
    r62::cases62(&mut t);
    r63::cases63(&mut t);
    r64::cases64(&mut t);
    t.cases
}

/// The chains' link patterns (stage 6's, rounds 32 to 54).
pub const CHAINS: &[&str] = &[
    "R", "S", "A", "B", "N", "P", "T", "U", "I", "J", "F", "H", "G", "K", "L", "M", "RA", "AN",
    "IR", "IJ", "IA", "FA", "FG", "GK", "HF", "KL", "KR", "LA", "LF", "LG", "LM", "ALM",
];

// ---------------------------------------------------------------- random

/// The random schemas FROM to TO of the stream `seed` gives, each with
/// stage 6's 18 instances and three more with a duplicate key.
fn random(seed: u64, from: usize, to: usize, patterns: bool, objects: bool) -> Vec<Case> {
    let mut r = Rng(seed | 1);
    let mut out = Vec::new();
    for i in 0..to {
        let schema = random_schema(&mut r, patterns, objects);
        let mut instances: Vec<String> = (0..12).map(|_| value(&mut r, 0)).collect();
        // Objects and arrays of the schema's own names, more often.
        let mut objs: Vec<Vec<String>> = Vec::new();
        let wide = WIDE.with(std::cell::Cell::get);
        if wide {
            // An object of 70 of them, for the schemas' objects past 64.
            let members: Vec<String> = WIDE_KEYS[..70]
                .iter()
                .map(|k| format!("\"{k}\":{}", value(&mut r, 1)))
                .collect();
            instances.push(format!("{{{}}}", members.join(",")));
        }
        for _ in 0..6 {
            let n = 1 + r.below(if wide { 12 } else { 4 });
            let mut keys: Vec<&str> = Vec::new();
            for _ in 0..n {
                let k = *r.pick(key_list());
                if !keys.contains(&k) {
                    keys.push(k);
                }
            }
            let members: Vec<String> = keys
                .iter()
                .map(|k| format!("\"{k}\":{}", value(&mut r, 1)))
                .collect();
            instances.push(format!("{{{}}}", members.join(",")));
            objs.push(members);
        }
        if i < from {
            continue;
        }
        // A member of three of the objects written again, with another
        // value, after the others or before them (an instance parsed with
        // duplicate keys allowed; `tests/diff.rs`): from a stream of the
        // schema's own, so that the stream of schemas stays stage 6's.
        let mut d = Rng((seed ^ (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)) | 1);
        for m in objs.iter().take(3) {
            let k = m[d.below(m.len())].split(':').next().unwrap_or("\"a\"");
            let again = format!("{k}:{}", value(&mut d, 1));
            let mut ms = m.clone();
            if d.pct(50) {
                ms.push(again);
            } else {
                ms.insert(0, again);
            }
            instances.push(format!("{{{}}}", ms.join(",")));
        }
        out.push(Case {
            label: format!("random {seed}"),
            docs: vec![(BASE.to_string(), schema)],
            instances,
        });
    }
    out
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn pct(&mut self, p: usize) -> bool {
        self.below(100) < p
    }
    fn pick<'a, T>(&mut self, xs: &'a [T]) -> &'a T {
        &xs[self.below(xs.len())]
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Draft {
    D2020,
    D2019,
    D7,
}

const KEYS: &[&str] = &["a", "b", "c", "x", "y", "ab"];

/// The `wide` parts' names (round 81): the first [`WIDE_CORE`] are picked
/// as `KEYS` are, so that an object's names pass eight (a switch, and in the
/// table form a hashed table), and of every length class `KeyHead` reads
/// (under four bytes, four to seven, eight to 16, past 16), with names of one
/// length that share their first and last eight bytes and differ between them
/// (in the hashed table the long name's own comparison decides them) and two
/// of six bytes that share their first four; the rest, with the core, make
/// the objects of more than 64 names (the bit set).
const WIDE_KEYS: &[&str] = &[
    "a",
    "b",
    "ab",
    "abc",
    "acb",
    "abcd_1",
    "abcd_2",
    "name",
    "nome",
    "type",
    "value",
    "items_01",
    "items_02",
    "properties",
    "description",
    "additional_01",
    "additional_02",
    "0123456789abcdef",
    "0123456789abcdeg",
    "0123456789abcdef0",
    "x0123456789abcdef",
    "abcdefgh_12_ijklmnop",
    "abcdefgh_34_ijklmnop",
    "member_name_0_of_object",
    "member_name_1_of_object",
    "member_name_2_of_object",
    "member_name_3_of_object",
    "a_name_well_past_sixteen_bytes",
    "\u{e9}t\u{e9}_\u{e9}lev\u{e9}",
    "$ref",
    "f00",
    "f01",
    "f02",
    "f03",
    "f04",
    "f05",
    "f06",
    "f07",
    "f08",
    "f09",
    "f10",
    "f11",
    "f12",
    "f13",
    "f14",
    "f15",
    "f16",
    "f17",
    "f18",
    "f19",
    "f20",
    "f21",
    "f22",
    "f23",
    "f24",
    "f25",
    "f26",
    "f27",
    "f28",
    "f29",
    "f30",
    "f31",
    "f32",
    "f33",
    "f34",
    "f35",
    "f36",
    "f37",
    "f38",
    "f39",
    "f40",
    "f41",
    "f42",
    "f43",
    "f44",
    "f45",
    "f46",
    "f47",
    "f48",
    "f49",
    "f50",
    "f51",
];
/// How many of [`WIDE_KEYS`] are picked one by one.
const WIDE_CORE: usize = 30;

thread_local! {
    /// Set while a `wide` part is made.
    static WIDE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The names random schemas and their instances are made of: [`KEYS`], or
/// in a `wide` part the core of [`WIDE_KEYS`].
fn key_list() -> &'static [&'static str] {
    if WIDE.with(std::cell::Cell::get) {
        &WIDE_KEYS[..WIDE_CORE]
    } else {
        KEYS
    }
}
const STRS: &[&str] = &[
    "",
    "a",
    "ab",
    "b",
    "abc",
    "xyz",
    "aaaa",
    "ba",
    "a@b.c",
    "2020-01-01",
    "x",
];
const NUMS: &[&str] = &[
    "-1", "0", "1", "2", "3", "4", "5", "10", "0.5", "1.5", "2.0", "2.5", "1e2", "-0.5",
];

fn value(r: &mut Rng, depth: usize) -> String {
    let k = if depth >= 3 { r.below(5) } else { r.below(8) };
    match k {
        0 => "null".into(),
        1 => r.pick(&["true", "false"]).to_string(),
        2 | 3 => r.pick(NUMS).to_string(),
        4 => format!("\"{}\"", r.pick(STRS)),
        5 | 6 if r.pct(50) => {
            let n = r.below(5);
            let items: Vec<String> = (0..n).map(|_| value(r, depth + 1)).collect();
            format!("[{}]", items.join(","))
        }
        _ => {
            let n = r.below(5);
            let mut keys: Vec<&str> = Vec::new();
            for _ in 0..n {
                let k = *r.pick(key_list());
                if !keys.contains(&k) {
                    keys.push(k);
                }
            }
            let members: Vec<String> = keys
                .iter()
                .map(|k| format!("\"{k}\":{}", value(r, depth + 1)))
                .collect();
            format!("{{{}}}", members.join(","))
        }
    }
}

struct Gen {
    draft: Draft,
    defs: usize,
    /// Each def's base, for anchors.
    def_ids: Vec<Option<String>>,
    anchors: Vec<bool>,
    dynamic: bool,
    inner: usize,
    /// The def being written (`usize::MAX`: the root).
    cur_def: usize,
    /// An applicator that moves to another instance (a member, an item, a
    /// name) lies between the current def or resource root and here, so a
    /// reference back cannot loop without consuming the instance.
    consuming: bool,
    /// Round 29: two assertions in five are `pattern`.
    patterns: bool,
    /// Round 30: half the composites are `type` `object` with `required` and
    /// an in-place applicator.
    objects: bool,
}

impl Gen {
    fn defs_kw(&self) -> &'static str {
        if self.draft == Draft::D7 {
            "definitions"
        } else {
            "$defs"
        }
    }

    /// A def this place may refer to: any, once consuming (or from the
    /// root); otherwise only later ones; else the terminal def.
    fn def(&self, r: &mut Rng) -> Option<usize> {
        if self.consuming || self.cur_def == usize::MAX {
            return Some(r.below(self.defs));
        }
        let lo = self.cur_def + 1;
        (lo < self.defs).then(|| lo + r.below(self.defs - lo))
    }

    fn ref_target(&self, r: &mut Rng) -> String {
        let terminal = format!("https://jsc.invalid/s.json#/{}/dt", self.defs_kw());
        let roll = r.below(10);
        if roll < 2 && !self.consuming {
            return match self.def(r) {
                Some(d) => format!("https://jsc.invalid/s.json#/{}/d{d}", self.defs_kw()),
                None => terminal,
            };
        }
        let Some(d) = self.def(r) else {
            return terminal;
        };
        match roll {
            0 => "#".into(),
            1 => "https://jsc.invalid/s.json".into(),
            2 if self.draft == Draft::D2020 => {
                if self.anchors[d] {
                    let base = self.def_ids[d]
                        .clone()
                        .unwrap_or("https://jsc.invalid/s.json".into());
                    format!("{base}#a{d}")
                } else {
                    format!("https://jsc.invalid/s.json#/{}/d{d}", self.defs_kw())
                }
            }
            3 => {
                // Into a def that has an `$id`, by its own URI.
                match &self.def_ids[d] {
                    Some(id) => id.clone(),
                    None => format!("https://jsc.invalid/s.json#/{}/d{d}", self.defs_kw()),
                }
            }
            _ => format!("https://jsc.invalid/s.json#/{}/d{d}", self.defs_kw()),
        }
    }

    fn types(&self, r: &mut Rng) -> String {
        const T: &[&str] = &[
            "null", "boolean", "integer", "number", "string", "array", "object",
        ];
        if r.pct(25) {
            format!("[\"{}\",\"{}\"]", r.pick(T), r.pick(T))
        } else {
            format!("\"{}\"", r.pick(T))
        }
    }

    fn assertion(&self, r: &mut Rng, m: &mut Vec<String>, used: &mut Vec<&'static str>) {
        let kws: &[&'static str] = &[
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
            "format",
            "type",
            "enum",
            "minimum",
        ];
        // Round 29 (`patterns`): two assertions in five are `pattern`.
        let kw = if self.patterns && r.pct(40) {
            "pattern"
        } else {
            *r.pick(kws)
        };
        if used.contains(&kw) {
            return;
        }
        used.push(kw);
        let v = match kw {
            "type" => self.types(r),
            "const" => value(r, 1),
            "enum" => {
                let n = 1 + r.below(3);
                let items: Vec<String> = (0..n).map(|_| value(r, 2)).collect();
                format!("[{}]", items.join(","))
            }
            "minimum" | "maximum" | "exclusiveMinimum" | "exclusiveMaximum" => {
                r.pick(&["0", "1", "2", "3", "2.5", "-1", "4"]).to_string()
            }
            "multipleOf" => r.pick(&["2", "0.5", "3", "1.5", "1"]).to_string(),
            "minLength" | "maxLength" | "minItems" | "maxItems" | "minProperties"
            | "maxProperties" => r.below(4).to_string(),
            // Round 29: escapes of one source, engine-matched sources, and
            // rarely a refused one, each likely written again elsewhere.
            "pattern" => {
                let p = if r.pct(2) {
                    "a{"
                } else {
                    r.pick(&[
                        "^a",
                        "b$",
                        "^[ab]+$",
                        "x",
                        ".*",
                        "^$",
                        "^\\u0061",
                        "(?<=a)b",
                        "^(a|ab)*c",
                    ])
                };
                format!("\"{p}\"")
            }
            "uniqueItems" => r.pick(&["true", "true", "false"]).to_string(),
            "format" => format!("\"{}\"", r.pick(&["email", "date", "ipv4", "uri"])),
            _ => unreachable!(),
        };
        m.push(format!("\"{kw}\":{v}"));
    }

    fn list(&mut self, r: &mut Rng, depth: usize, max: usize) -> String {
        let n = 1 + r.below(max);
        let items: Vec<String> = (0..n).map(|_| self.sub(r, depth + 1)).collect();
        format!("[{}]", items.join(","))
    }

    /// A subschema applied to another instance (a member, an item, a name).
    fn csub(&mut self, r: &mut Rng, depth: usize) -> String {
        let was = std::mem::replace(&mut self.consuming, true);
        let s = self.sub(r, depth);
        self.consuming = was;
        s
    }

    fn clist(&mut self, r: &mut Rng, depth: usize, max: usize) -> String {
        let was = std::mem::replace(&mut self.consuming, true);
        let s = self.list(r, depth, max);
        self.consuming = was;
        s
    }

    /// Round 53: an `if`'s condition on a tag: `properties` with one
    /// name tested by `const` or `enum` (perhaps through a `$ref`), with
    /// `type` and `required` of the tag at times (exact), or a keyword
    /// more (one away from exact).
    fn tag_cond(&self, r: &mut Rng) -> String {
        let k = *r.pick(key_list());
        let val = |r: &mut Rng| -> String {
            if r.pct(50) {
                format!("\"{}\"", r.pick(STRS))
            } else {
                r.pick(NUMS).to_string()
            }
        };
        let test = if r.pct(60) {
            format!("{{\"const\":{}}}", val(r))
        } else {
            format!("{{\"enum\":[{},{}]}}", val(r), val(r))
        };
        let mut m = vec![format!("\"properties\":{{\"{k}\":{test}}}")];
        if r.pct(30) {
            m.push("\"type\":\"object\"".to_string());
        }
        if r.pct(30) {
            m.push(format!("\"required\":[\"{k}\"]"));
        }
        if r.pct(15) {
            m.push(
                r.pick(&[
                    "\"minProperties\":2",
                    "\"required\":[\"b\"]",
                    "\"format\":\"email\"",
                    "\"maxProperties\":1",
                ])
                .to_string(),
            );
        }
        format!("{{{}}}", m.join(","))
    }

    fn names(&self, r: &mut Rng, max: usize) -> Vec<&'static str> {
        // A `wide` part: five times as many, and at times more than 64.
        if WIDE.with(std::cell::Cell::get) {
            if r.pct(4) {
                return WIDE_KEYS[..66 + r.below(WIDE_KEYS.len() - 65)].to_vec();
            }
            let n = 1 + r.below(5 * max);
            let mut v: Vec<&'static str> = Vec::new();
            for _ in 0..n {
                let k = *r.pick(key_list());
                if !v.contains(&k) {
                    v.push(k);
                }
            }
            return v;
        }
        let n = 1 + r.below(max);
        let mut v: Vec<&'static str> = Vec::new();
        for _ in 0..n {
            let k = *r.pick(key_list());
            if !v.contains(&k) {
                v.push(k);
            }
        }
        v
    }

    fn resource_marks(&self, m: &mut Vec<String>) {
        if self.dynamic {
            match self.draft {
                Draft::D2020 => m.push("\"$dynamicAnchor\":\"node\"".into()),
                Draft::D2019 => m.push("\"$recursiveAnchor\":true".into()),
                Draft::D7 => {}
            }
        }
    }

    fn dyn_ref(&self, r: &mut Rng) -> Option<String> {
        match self.draft {
            Draft::D2020 => Some(if self.dynamic && self.consuming && r.pct(80) {
                "\"$dynamicRef\":\"#node\"".into()
            } else {
                format!("\"$dynamicRef\":\"{}\"", self.ref_target(r))
            }),
            Draft::D2019 if self.consuming => Some("\"$recursiveRef\":\"#\"".into()),
            Draft::D2019 => None,
            Draft::D7 => None,
        }
    }

    fn sub(&mut self, r: &mut Rng, depth: usize) -> String {
        let roll = if depth >= 3 {
            r.below(60)
        } else {
            r.below(100)
        };
        match roll {
            0..=5 => "true".into(),
            6..=9 => "false".into(),
            10..=13 => r
                .pick(&[
                    "{}",
                    "{\"title\":\"t\"}",
                    "{\"format\":\"email\"}",
                    "{\"$comment\":\"c\"}",
                ])
                .to_string(),
            14..=25 => {
                // `$ref` alone, sometimes with an `$id` (a resource of its own).
                // With an `$id`, `#` would be itself: a target as if nothing
                // consumed the instance.
                let id = r.pct(15) && self.draft != Draft::D7;
                let was = self.consuming;
                if id {
                    self.consuming = false;
                }
                let mut m = vec![format!("\"$ref\":\"{}\"", self.ref_target(r))];
                self.consuming = was;
                if id {
                    self.inner += 1;
                    m.push(format!(
                        "\"$id\":\"https://jsc.invalid/n{}.json\"",
                        self.inner
                    ));
                    self.resource_marks(&mut m);
                }
                if r.pct(5) {
                    m.push("\"title\":\"t\"".into());
                }
                format!("{{{}}}", m.join(","))
            }
            26..=33 => {
                let mut m = vec![format!("\"type\":{}", self.types(r))];
                if r.pct(20) {
                    m.push("\"format\":\"date\"".into());
                }
                format!("{{{}}}", m.join(","))
            }
            34..=59 => {
                let mut m = Vec::new();
                let mut used = Vec::new();
                let n = 1 + r.below(5);
                for _ in 0..n {
                    self.assertion(r, &mut m, &mut used);
                }
                format!("{{{}}}", m.join(","))
            }
            _ => self.composite(r, depth),
        }
    }

    fn composite(&mut self, r: &mut Rng, depth: usize) -> String {
        // A resource of its own: `#` is this subschema, so nothing below it
        // has consumed the instance yet.
        let id = depth > 0 && r.pct(10) && self.draft != Draft::D7;
        let was = self.consuming;
        if id {
            self.consuming = false;
        }
        let mut m: Vec<String> = Vec::new();
        let mut used: Vec<&'static str> = Vec::new();
        // Round 30 (`objects`): half the composites are `type` `object`
        // with `required` and an in-place applicator (what the lowering moves).
        let forced = self.objects && r.pct(50);
        if forced {
            m.push("\"type\":\"object\"".into());
            let needs: Vec<String> = self
                .names(r, 3)
                .iter()
                .map(|n| format!("\"{n}\""))
                .collect();
            m.push(format!("\"required\":[{}]", needs.join(",")));
            used.push("required");
            let kw = *r.pick(&["allOf", "anyOf", "oneOf", "not", "if", "$ref", "dynamic"]);
            used.push(kw);
            match kw {
                "allOf" | "anyOf" | "oneOf" => {
                    m.push(format!("\"{kw}\":{}", self.list(r, depth, 3)))
                }
                "not" => m.push(format!("\"not\":{}", self.sub(r, depth + 1))),
                "if" => {
                    let cond = if r.pct(40) {
                        self.tag_cond(r)
                    } else {
                        self.sub(r, depth + 1)
                    };
                    m.push(format!("\"if\":{cond}"));
                    m.push(format!("\"then\":{}", self.sub(r, depth + 1)));
                }
                "$ref" => m.push(format!("\"$ref\":\"{}\"", self.ref_target(r))),
                _ => {
                    if let Some(d) = self.dyn_ref(r) {
                        m.push(d);
                    }
                }
            }
        }
        let n = 1 + r.below(3);
        for _ in 0..n {
            let kw = *r.pick(&[
                "properties",
                "patternProperties",
                "additionalProperties",
                "items",
                "prefixItems",
                "contains",
                "allOf",
                "anyOf",
                "oneOf",
                "not",
                "if",
                "dependentSchemas",
                "propertyNames",
                "unevaluatedProperties",
                "unevaluatedItems",
                "$ref",
                "dynamic",
                "required",
                "dependentRequired",
                "anyOf",
                "allOf",
                "properties",
                "items",
            ]);
            if used.contains(&kw) {
                continue;
            }
            used.push(kw);
            let d7 = self.draft == Draft::D7;
            let d2020 = self.draft == Draft::D2020;
            match kw {
                "properties" => {
                    let ps: Vec<String> = self
                        .names(r, 3)
                        .iter()
                        .map(|k| format!("\"{k}\":{}", self.csub(r, depth + 1)))
                        .collect();
                    m.push(format!("\"properties\":{{{}}}", ps.join(",")));
                }
                "patternProperties" => {
                    let pats = [
                        "^a",
                        "b$",
                        "x",
                        "^[ab]+$",
                        "^\\u0061",
                        "(?<=a)b",
                        "^(a|ab)*c",
                    ];
                    let n = 1 + r.below(2);
                    let mut ps: Vec<String> = Vec::new();
                    let mut seen = Vec::new();
                    for _ in 0..n {
                        let p = if r.pct(2) { "a{" } else { *r.pick(&pats) };
                        if seen.contains(&p) {
                            continue;
                        }
                        seen.push(p);
                        ps.push(format!("\"{p}\":{}", self.csub(r, depth + 1)));
                    }
                    m.push(format!("\"patternProperties\":{{{}}}", ps.join(",")));
                }
                "additionalProperties" => m.push(format!(
                    "\"additionalProperties\":{}",
                    self.csub(r, depth + 1)
                )),
                "items" => {
                    if !d2020 && r.pct(50) {
                        m.push(format!("\"items\":{}", self.clist(r, depth, 3)));
                        if r.pct(60) {
                            m.push(format!("\"additionalItems\":{}", self.csub(r, depth + 1)));
                        }
                    } else {
                        m.push(format!("\"items\":{}", self.csub(r, depth + 1)));
                    }
                }
                "prefixItems" if d2020 => {
                    m.push(format!("\"prefixItems\":{}", self.clist(r, depth, 3)));
                }
                "contains" => {
                    m.push(format!("\"contains\":{}", self.csub(r, depth + 1)));
                    if !d7 && r.pct(30) {
                        m.push(format!("\"minContains\":{}", r.below(3)));
                    }
                    if !d7 && r.pct(30) {
                        m.push(format!("\"maxContains\":{}", r.below(3)));
                    }
                }
                "allOf" | "anyOf" | "oneOf" => {
                    // Round 53: at times an `allOf` of `if`s on one tag, without `else`.
                    if kw == "allOf" && r.pct(25) {
                        let k = *r.pick(key_list());
                        let mut es = Vec::new();
                        for _ in 0..2 + r.below(3) {
                            let v = if r.pct(50) {
                                format!("\"{}\"", r.pick(STRS))
                            } else {
                                r.pick(NUMS).to_string()
                            };
                            let req = if r.pct(30) {
                                format!(",\"required\":[\"{k}\"]")
                            } else {
                                String::new()
                            };
                            let then = self.sub(r, depth + 1);
                            es.push(format!("{{\"if\":{{\"properties\":{{\"{k}\":{{\"const\":{v}}}}}{req}}},\"then\":{then}}}"));
                        }
                        m.push(format!("\"allOf\":[{}]", es.join(",")));
                    } else {
                        m.push(format!("\"{kw}\":{}", self.list(r, depth, 3)));
                    }
                }
                "not" => m.push(format!("\"not\":{}", self.sub(r, depth + 1))),
                "if" => {
                    let cond = if r.pct(40) {
                        self.tag_cond(r)
                    } else {
                        self.sub(r, depth + 1)
                    };
                    m.push(format!("\"if\":{cond}"));
                    if r.pct(70) {
                        m.push(format!("\"then\":{}", self.sub(r, depth + 1)));
                    }
                    if r.pct(60) {
                        m.push(format!("\"else\":{}", self.sub(r, depth + 1)));
                    }
                }
                "dependentSchemas" => {
                    let ps: Vec<String> = self
                        .names(r, 2)
                        .iter()
                        .map(|k| format!("\"{k}\":{}", self.sub(r, depth + 1)))
                        .collect();
                    let kw = if d7 {
                        "dependencies"
                    } else {
                        "dependentSchemas"
                    };
                    m.push(format!("\"{kw}\":{{{}}}", ps.join(",")));
                }
                "dependentRequired" if !d7 => {
                    let k = *r.pick(key_list());
                    let needs: Vec<String> = self
                        .names(r, 2)
                        .iter()
                        .map(|n| format!("\"{n}\""))
                        .collect();
                    m.push(format!(
                        "\"dependentRequired\":{{\"{k}\":[{}]}}",
                        needs.join(",")
                    ));
                }
                "required" => {
                    let needs: Vec<String> = self
                        .names(r, 2)
                        .iter()
                        .map(|n| format!("\"{n}\""))
                        .collect();
                    m.push(format!("\"required\":[{}]", needs.join(",")));
                }
                "propertyNames" => m.push(format!("\"propertyNames\":{}", self.csub(r, depth + 1))),
                "unevaluatedProperties" | "unevaluatedItems" if !d7 => {
                    m.push(format!("\"{kw}\":{}", self.csub(r, depth + 1)))
                }
                "$ref" => m.push(format!("\"$ref\":\"{}\"", self.ref_target(r))),
                "dynamic" => {
                    if let Some(d) = self.dyn_ref(r) {
                        m.push(d);
                    }
                }
                _ => {}
            }
        }
        // Some assertions beside the applicators.
        if r.pct(40) {
            let mut used = Vec::new();
            if forced {
                used.push("type");
            }
            for _ in 0..1 + r.below(2) {
                self.assertion(r, &mut m, &mut used);
            }
        }
        self.consuming = was;
        if id {
            self.inner += 1;
            m.push(format!(
                "\"$id\":\"https://jsc.invalid/n{}.json\"",
                self.inner
            ));
            self.resource_marks(&mut m);
        }
        if m.is_empty() {
            return "{}".into();
        }
        format!("{{{}}}", m.join(","))
    }
}

fn random_schema(r: &mut Rng, patterns: bool, objects: bool) -> String {
    let draft = *r.pick(&[Draft::D2020, Draft::D2020, Draft::D2019, Draft::D7]);
    let defs = 1 + r.below(5);
    let dynamic = draft != Draft::D7 && r.pct(40);
    let mut g = Gen {
        draft,
        defs,
        def_ids: Vec::new(),
        anchors: Vec::new(),
        dynamic,
        inner: 0,
        cur_def: usize::MAX,
        consuming: false,
        patterns,
        objects,
    };
    for d in 0..defs {
        let id = (r.pct(30)).then(|| format!("https://jsc.invalid/d{d}.json"));
        g.def_ids.push(id);
        g.anchors.push(draft == Draft::D2020 && r.pct(30));
    }
    let mut parts: Vec<String> = Vec::new();
    match draft {
        Draft::D2020 => {
            if r.pct(50) {
                parts.push("\"$schema\":\"https://json-schema.org/draft/2020-12/schema\"".into())
            }
        }
        Draft::D2019 => {
            parts.push("\"$schema\":\"https://json-schema.org/draft/2019-09/schema\"".into())
        }
        Draft::D7 => parts.push("\"$schema\":\"http://json-schema.org/draft-07/schema#\"".into()),
    }
    g.resource_marks(&mut parts);
    let mut defs_text: Vec<String> = Vec::new();
    for d in 0..defs {
        g.cur_def = d;
        g.consuming = false;
        let body = g.sub(r, 1);
        // Wrap the def's body with its `$id`, anchors and resource marks.
        let mut extra: Vec<String> = Vec::new();
        if let Some(id) = &g.def_ids[d] {
            extra.push(format!("\"$id\":\"{id}\""));
            g.resource_marks(&mut extra);
        }
        if g.anchors[d] {
            extra.push(format!("\"$anchor\":\"a{d}\""));
        }
        let text = if extra.is_empty() {
            body
        } else if body == "true" || body == "false" {
            // A boolean cannot carry them: an object that refers to it would
            // not be the same shape, so give an object instead.
            let inner = if body == "true" { "" } else { "\"not\":{}," };
            format!("{{{}{}}}", inner, extra.join(","))
        } else {
            let inner = body
                .strip_prefix('{')
                .and_then(|x| x.strip_suffix('}'))
                .unwrap();
            if inner.is_empty() {
                format!("{{{}}}", extra.join(","))
            } else {
                format!("{{{},{}}}", extra.join(","), inner)
            }
        };
        defs_text.push(format!("\"d{d}\":{text}"));
    }
    // The terminal def: refers to nothing.
    let dt = *r.pick(&[
        "true",
        "false",
        "{}",
        "{\"type\":\"integer\"}",
        "{\"minimum\":2,\"type\":\"number\"}",
        "{\"properties\":{\"a\":{\"type\":\"string\"}},\"required\":[\"b\"]}",
    ]);
    defs_text.push(format!("\"dt\":{dt}"));
    // The root's own keywords.
    g.cur_def = usize::MAX;
    g.consuming = false;
    let root = g.composite(r, 0);
    let inner = root
        .strip_prefix('{')
        .and_then(|x| x.strip_suffix('}'))
        .unwrap();
    if !inner.is_empty() {
        parts.push(inner.to_string());
    }
    parts.push(format!("\"{}\":{{{}}}", g.defs_kw(), defs_text.join(",")));
    format!("{{{}}}", parts.join(","))
}

// ----------------------------------------------------------------- cases

fn chain(pattern: &[u8], len: usize, end: &str, root_extra: &str) -> String {
    // c0 .. c{len-1}, each passing on to the next by its pattern letter,
    // then the end.
    let mut defs: Vec<String> = Vec::new();
    for i in 0..len {
        let next = format!("#/$defs/c{}", i + 1);
        let c = pattern[i % pattern.len()];
        let body = match c {
            b'R' => format!("{{\"$ref\":\"{next}\"}}"),
            b'S' => format!("{{\"$ref\":\"{next}\",\"minimum\":0}}"),
            b'A' => format!("{{\"allOf\":[{{\"$ref\":\"{next}\"}}]}}"),
            b'B' => format!("{{\"allOf\":[{{\"$ref\":\"{next}\"}},{{\"type\":\"string\"}}]}}"),
            b'N' => format!("{{\"not\":{{\"not\":{{\"$ref\":\"{next}\"}}}}}}"),
            b'P' => {
                format!("{{\"properties\":{{\"a\":{{\"$ref\":\"{next}\"}}}},\"$ref\":\"{next}\"}}")
            }
            // Round 32: frames with a leading `type` every instance of the
            // chains holds (through `allOf`, and beside the `$ref`).
            b'T' => format!(
                "{{\"type\":[\"string\",\"integer\",\"object\",\"array\"],\"allOf\":[{{\"$ref\":\"{next}\"}}]}}"
            ),
            b'U' => format!(
                "{{\"type\":[\"string\",\"integer\",\"object\",\"array\"],\"$ref\":\"{next}\",\"minimum\":0}}"
            ),
            // Round 52: `items` whose subschema is a `$ref` alone (I) and a schema
            // object with a `$ref` (J), each consuming one level of the instance.
            b'I' => format!("{{\"items\":{{\"$ref\":\"{next}\"}}}}"),
            b'J' => format!("{{\"items\":{{\"$ref\":\"{next}\",\"minimum\":0}}}}"),
            // Round 53: an `if` whose condition is exact (F) and one a keyword
            // away from it (H), `then` and `else` both going on; an `allOf` of
            // `if`s on one tag, typed and required, one of which goes on (G);
            // and one passing over two such `if`s to a `$ref` alone (K).
            b'F' => format!(
                "{{\"if\":{{\"properties\":{{\"t\":{{\"const\":1}}}}}},\"then\":{{\"$ref\":\"{next}\"}},\"else\":{{\"$ref\":\"{next}\"}}}}"
            ),
            b'H' => format!(
                "{{\"if\":{{\"properties\":{{\"t\":{{\"const\":1}}}},\"minProperties\":1}},\"then\":{{\"$ref\":\"{next}\"}},\"else\":{{\"$ref\":\"{next}\"}}}}"
            ),
            b'G' => format!(
                "{{\"allOf\":[{{\"if\":{{\"type\":\"object\",\"properties\":{{\"t\":{{\"const\":1}}}},\"required\":[\"t\"]}},\"then\":{{\"$ref\":\"{next}\"}}}},{{\"if\":{{\"type\":\"object\",\"properties\":{{\"t\":{{\"const\":2}}}},\"required\":[\"t\"]}},\"then\":{{\"$ref\":\"{next}\"}}}}]}}"
            ),
            b'K' => format!(
                "{{\"allOf\":[{{\"if\":{{\"type\":\"object\",\"properties\":{{\"t\":{{\"const\":8}}}},\"required\":[\"t\"]}},\"then\":false}},{{\"if\":{{\"type\":\"object\",\"properties\":{{\"t\":{{\"const\":9}}}},\"required\":[\"t\"]}},\"then\":false}},{{\"$ref\":\"{next}\"}}]}}"
            ),
            // Round 54: an `allOf` of exact `if`s without `required`, whose
            // decided `then` goes on (L: a `$ref` alone; M: a frame with the
            // `$ref` beside a keyword, and an `if` alone after it), on the
            // tag present or absent: the verdict evaluates that `then`
            // where the entry's frame would have (form n's `next_held`).
            b'L' => format!(
                "{{\"allOf\":[{{\"if\":{{\"properties\":{{\"t\":{{\"const\":1}}}}}},\"then\":{{\"$ref\":\"{next}\"}}}},{{\"if\":{{\"properties\":{{\"t\":{{\"const\":2}}}}}},\"then\":{{\"minimum\":0}}}}]}}"
            ),
            b'M' => format!(
                "{{\"allOf\":[{{\"if\":{{\"properties\":{{\"t\":{{\"enum\":[1,3]}}}}}},\"then\":{{\"$ref\":\"{next}\",\"minProperties\":0}}}},{{\"if\":{{\"properties\":{{\"t\":{{\"const\":9}}}}}}}}]}}"
            ),
            _ => unreachable!(),
        };
        defs.push(format!("\"c{i}\":{body}"));
    }
    defs.push(format!("\"c{len}\":{end}"));
    format!(
        "{{{root_extra}\"$ref\":\"#/$defs/c0\",\"$defs\":{{{}}}}}",
        defs.join(",")
    )
}

/// The hand-written cases of rounds 27 to 30 (the scratch differential's
/// `cases`, without the later rounds' groups it called).
fn cases30(t: &mut Tally) {
    let save = std::mem::replace(&mut t.label, "r30 (rounds to 30)".to_string());
    let insts = |xs: &[&str]| -> Vec<String> { xs.iter().map(|s| s.to_string()).collect() };
    let common = insts(&[
        "null",
        "true",
        "0",
        "1",
        "2.5",
        "-1",
        "10",
        "\"\"",
        "\"a\"",
        "\"abc\"",
        "\"xyz\"",
        "[]",
        "[1]",
        "[1,1]",
        "[1,\"a\",[2]]",
        "{}",
        "{\"a\":1}",
        "{\"a\":\"x\",\"b\":[1,1]}",
        "{\"x\":{\"a\":1},\"y\":[1,2,2]}",
        "{\"ab\":null,\"c\":{}}",
    ]);
    let schemas: &[&str] = &[
        // Small roots (the root always takes a frame).
        "true",
        "false",
        "{}",
        r#"{"format":"email"}"#,
        r#"{"type":"string"}"#,
        r#"{"type":"string","format":"date","minLength":2,"pattern":"^a"}"#,
        r##"{"$ref":"#/$defs/a","$defs":{"a":{"type":"integer"}}}"##,
        r##"{"$ref":"#/$defs/a","$defs":{"a":{"$ref":"#/$defs/b"},"b":false}}"##,
        r##"{"$schema":"http://json-schema.org/draft-07/schema#","$ref":"#/definitions/a","type":"string","definitions":{"a":{"$ref":"#/definitions/b"},"b":{"enum":[1,"a"]}}}"##,
        // Cycles and chains through small subschemas.
        r##"{"$ref":"#"}"##,
        r##"{"$defs":{"a":{"$ref":"#/$defs/b"},"b":{"$ref":"#/$defs/a"}},"properties":{"a":{"$ref":"#/$defs/a"}}}"##,
        r##"{"$defs":{"a":{"$ref":"#/$defs/b"},"b":{"$ref":"#/$defs/f"},"f":false},"items":{"$ref":"#/$defs/a"},"properties":{"a":{"$ref":"#/$defs/a"}}}"##,
        r##"{"$defs":{"a":{"$ref":"#/$defs/b"},"b":{"$ref":"#/$defs/t"},"t":true},"not":{"$ref":"#/$defs/a"}}"##,
        r##"{"$defs":{"a":{"$ref":"#/$defs/b"},"b":{"$ref":"#/$defs/e"},"e":{}},"not":{"$ref":"#/$defs/a"}}"##,
        r##"{"$defs":{"a":{"$ref":"#/$defs/b"},"b":{"$ref":"#/$defs/s"},"s":{"type":"string","minLength":2,"pattern":"^a","enum":["a","abc"]}},"properties":{"a":{"$ref":"#/$defs/a"}},"items":{"$ref":"#/$defs/a"},"propertyNames":{"$ref":"#/$defs/a"}}"##,
        r##"{"items":{"$ref":"#"},"properties":{"a":{"$ref":"#"},"x":{"$ref":"#"}},"type":["array","object","integer"]}"##,
        r##"{"$ref":"#/$defs/a","$defs":{"a":{"$ref":"#/$defs/a"}}}"##,
        r##"{"anyOf":[{"$ref":"#/$defs/a"},{"$ref":"#/$defs/b"}],"$defs":{"a":{"$ref":"#/$defs/b"},"b":{"$ref":"#/$defs/a"}}}"##,
        r##"{"oneOf":[{"$ref":"#/$defs/a"},{"type":"integer"},{"minimum":1}],"$defs":{"a":{"$ref":"#/$defs/b"},"b":{"maximum":2,"multipleOf":0.5,"exclusiveMinimum":0}}}"##,
        // `$ref` with siblings, per draft.
        r##"{"$ref":"#/$defs/s","minimum":3,"$defs":{"s":{"$ref":"#/$defs/t","maximum":1},"t":{"type":"integer"}}}"##,
        r##"{"$schema":"http://json-schema.org/draft-07/schema#","properties":{"a":{"$ref":"#/definitions/s","minimum":3,"type":"string"}},"definitions":{"s":{"$ref":"#/definitions/t","maximum":1},"t":{"type":"integer"}}}"##,
        r##"{"$schema":"http://json-schema.org/draft-07/schema#","items":{"$ref":"#","$id":"x.json"},"properties":{"a":{"$ref":"#/definitions/s","format":"email"}},"definitions":{"s":{"type":"string","format":"date"}}}"##,
        r##"{"$schema":"http://json-schema.org/draft-07/schema#","$id":"http://e/root.json","properties":{"a":{"$id":"http://e/other.json","$ref":"#/definitions/x"}},"definitions":{"x":{"type":"integer"}}}"##,
        // Formats beside small subschemas.
        r##"{"properties":{"a":{"format":"email"},"b":{"type":"string","format":"date"},"c":{"$ref":"#/$defs/f"}},"items":{"format":"ipv4","maxLength":3},"$defs":{"f":{"format":"uri"}}}"##,
        r##"{"anyOf":[{"format":"email"},{"type":"string","format":"date"},{"$ref":"#/$defs/f"}],"$defs":{"f":{"$ref":"#/$defs/g"},"g":{"format":"uri","minLength":1}}}"##,
        // unevaluated* with small subschemas and refs alone.
        r##"{"allOf":[{"$ref":"#/$defs/p"}],"unevaluatedProperties":false,"$defs":{"p":{"$ref":"#/$defs/q"},"q":{"properties":{"a":true,"b":{"type":"integer"}}}}}"##,
        r##"{"allOf":[{"$ref":"#/$defs/p"},{"properties":{"x":false}}],"anyOf":[{"$ref":"#/$defs/q"},{}],"unevaluatedProperties":{"type":"string"},"$defs":{"p":{"$ref":"#/$defs/q"},"q":{"properties":{"a":{"minimum":2}}}}}"##,
        r##"{"prefixItems":[{"$ref":"#/$defs/a"},true,{}],"contains":{"$ref":"#/$defs/a"},"unevaluatedItems":{"const":1},"$defs":{"a":{"$ref":"#/$defs/b"},"b":{"type":"integer","maximum":1}}}"##,
        r##"{"if":{"$ref":"#/$defs/a"},"then":{"$ref":"#/$defs/u"},"else":{"$ref":"#/$defs/u2"},"unevaluatedProperties":false,"$defs":{"a":{"$ref":"#/$defs/b"},"b":{"required":["a"],"properties":{"a":true}},"u":{"properties":{"b":{"type":"integer"}}},"u2":{"$ref":"#/$defs/u"}}}"##,
        r##"{"dependentSchemas":{"a":{"$ref":"#/$defs/d"},"b":{"maxProperties":1}},"unevaluatedProperties":false,"$defs":{"d":{"$ref":"#/$defs/e"},"e":{"properties":{"a":true,"x":{"type":"object"}}}}}"##,
        // Dynamic references across resources.
        r##"{"$id":"https://e/root","$dynamicAnchor":"node","$ref":"list","$defs":{"list":{"$id":"list","$dynamicAnchor":"node","items":{"$dynamicRef":"#node"},"properties":{"a":{"$ref":"#"}}},"strict":{"$id":"strict","$dynamicAnchor":"node","$ref":"list","maxItems":1}}}"##,
        r##"{"$id":"https://e/strict","$dynamicAnchor":"node","$ref":"https://e/list","unevaluatedProperties":false,"$defs":{"l":{"$id":"https://e/list","$dynamicAnchor":"node","properties":{"a":{"$dynamicRef":"#node"},"b":{"$ref":"#/$defs/r"}},"$defs":{"r":{"$ref":"#/$defs/s"},"s":{"$dynamicRef":"#node"}}}},"properties":{"c":{"type":"integer"}}}"##,
        r##"{"$id":"https://e/a","$dynamicAnchor":"node","properties":{"x":{"$ref":"https://e/b"},"y":{"$ref":"#/$defs/z"}},"$defs":{"z":{"$ref":"https://e/b"},"b":{"$id":"https://e/b","$dynamicAnchor":"node","items":{"$ref":"#/$defs/w"},"$defs":{"w":{"$ref":"#/$defs/v"},"v":{"$dynamicRef":"#node"}}}},"type":["array","object","integer"],"minimum":1}"##,
        r##"{"$id":"https://e/a","$dynamicAnchor":"node","properties":{"x":{"$id":"https://e/inner","$dynamicAnchor":"node","$ref":"https://e/a#/$defs/q"}},"$defs":{"q":{"items":{"$dynamicRef":"#node"},"type":"array"}},"type":"object"}"##,
        r##"{"$schema":"https://json-schema.org/draft/2019-09/schema","$id":"https://e/t","$recursiveAnchor":true,"properties":{"a":{"$recursiveRef":"#"},"b":{"$ref":"#/$defs/r"}},"$defs":{"r":{"$ref":"https://e/u"},"u":{"$id":"https://e/u","$recursiveAnchor":true,"items":{"$recursiveRef":"#"},"type":["array","integer"]}},"type":"object"}"##,
        // Several assertions of one small subschema fail together.
        r##"{"properties":{"a":{"type":"string","const":"x","enum":["y"],"minLength":3,"maxLength":1,"pattern":"^q"}},"items":{"type":"integer","enum":[1,2],"const":3,"maximum":0,"minimum":9,"exclusiveMaximum":0,"exclusiveMinimum":9,"multipleOf":7},"additionalProperties":{"maxItems":0,"minItems":5,"uniqueItems":true,"type":"object","maxProperties":0,"minProperties":3}}"##,
        r##"{"patternProperties":{"^a":{"pattern":"z","type":"integer"},"b":{"uniqueItems":true,"const":[1]}},"propertyNames":{"pattern":"^[ab]","maxLength":1,"enum":["a"],"type":"string"},"contains":{"pattern":"^a","minLength":5}}"##,
        r##"{"not":{"pattern":"^a","uniqueItems":true},"if":{"pattern":"^a","minLength":2},"then":{"pattern":"c$","uniqueItems":true},"else":{"uniqueItems":true,"pattern":"^x"}}"##,
        r##"{"anyOf":[{"pattern":"^b","minLength":5},{"uniqueItems":true,"maxItems":1},{"$ref":"#/$defs/u"}],"oneOf":[{"pattern":"^a"},{"uniqueItems":true},{"type":"string","maxLength":1}],"$defs":{"u":{"$ref":"#/$defs/v"},"v":{"uniqueItems":true,"pattern":"^x"}}}"##,
        // Booleans and `{}` in every applicator.
        r##"{"properties":{"a":true,"b":false,"c":{}},"patternProperties":{"x":false,"y":{}},"additionalProperties":false,"items":{},"contains":false,"not":true,"propertyNames":false}"##,
        r##"{"prefixItems":[true,false,{}],"items":false,"unevaluatedItems":false,"if":true,"then":false,"else":true,"dependentSchemas":{"a":false,"b":{}}}"##,
        r##"{"allOf":[true,{},{"title":"x"}],"anyOf":[false,{"$ref":"#/$defs/f"}],"oneOf":[true,{}],"$defs":{"f":{"$ref":"#/$defs/g"},"g":false}}"##,
        // A `$ref` to a `$ref` to a boolean.
        r##"{"properties":{"a":{"$ref":"#/$defs/r"}},"items":{"$ref":"#/$defs/r"},"$defs":{"r":{"$ref":"#/$defs/s"},"s":{"$ref":"#/$defs/f"},"f":false}}"##,
    ];
    for s in schemas {
        check(t, &[("https://jsc.invalid/s.json", s)], &common);
    }
    // Two documents: a `$ref` alone into another document.
    check(
        t,
        &[
            (
                "https://jsc.invalid/s.json",
                r##"{"properties":{"a":{"$ref":"other.json#/$defs/x"},"b":{"$ref":"other.json"}},"items":{"$ref":"other.json#/$defs/y"}}"##,
            ),
            (
                "https://jsc.invalid/other.json",
                r##"{"$defs":{"x":{"$ref":"#/$defs/y"},"y":{"type":"integer","minimum":2},"z":{"$ref":"s.json"}},"type":"object","properties":{"q":{"$ref":"#/$defs/z"}}}"##,
            ),
        ],
        &common,
    );
    // Round 27: the verdict first with a record, and the walk.
    let r27: &[(&str, Vec<String>)] = &[
        // A subschema that fails at its second op under `if` (a write at
        // its level), then at its first op as a member's.
        (
            r##"{"properties":{"o":{"if":{"$ref":"#/$defs/x"},"then":true,"properties":{"a":{"$ref":"#/$defs/x"},"b":{"$ref":"#/$defs/x"}}}},"$defs":{"x":{"type":"object","enum":[{"k":1}],"properties":{"k":{"type":"integer"}}}}}"##,
            insts(&[
                r#"{"o":{"k":2,"a":"s"}}"#,
                r#"{"o":{"k":1,"a":{"k":2},"b":3}}"#,
                r#"{"o":{"k":2,"a":{"k":1},"b":{"k":"z"}}}"#,
                r#"{"o":{"a":{"k":1}}}"#,
            ]),
        ),
        // Patterns, the buffer of four containers and past it, `required`
        // after scalar members, `dependentSchemas`, `propertyNames`.
        (
            r##"{"properties":{"o":{"required":["n"],"properties":{"a":{"$ref":"#/$defs/c"},"n":{"type":"integer"},"z":{"type":"string","minLength":2}},"patternProperties":{"^p":{"$ref":"#/$defs/c"},"q$":{"$ref":"#/$defs/c"}},"additionalProperties":{"$ref":"#/$defs/c"},"dependentSchemas":{"a":{"$ref":"#/$defs/d"}},"propertyNames":{"maxLength":3}}},"$defs":{"c":{"type":["object","array"],"items":{"type":"integer"},"properties":{"x":{"type":"integer"}}},"d":{"required":["z"],"properties":{"z":{"minLength":3}}}}}"##,
            insts(&[
                r#"{"o":{"n":1,"a":{"x":1},"p1":[1],"pq":{"x":2},"b":[1,2],"c":{"x":"s"},"d":[1],"e":{"x":1},"z":"zz"}}"#,
                r#"{"o":{"n":"x","a":{"x":"s"},"p1":[1,"s"],"z":"q"}}"#,
                r#"{"o":{"a":{"x":1},"p1":[1],"pq":["x"],"b":[1],"c":[2],"d":[3],"e":["s"],"z":"zz"}}"#,
                r#"{"o":{"n":1,"a":{"x":1},"pq":{"x":1},"b":[],"c":[],"d":[],"e":[],"f":["s"],"g":{"x":"s"},"z":"zz"}}"#,
                r#"{"o":{"n":1,"a":{"x":1},"z":"zz","toolong":[1]}}"#,
                r#"{"o":{"n":1,"a":{"x":1},"z":"z"}}"#,
            ]),
        ),
        // Items with and without `contains`, `allOf`, `if`/`else`, `oneOf`
        // matching none and two, `anyOf`, `not`.
        (
            r##"{"properties":{"l":{"prefixItems":[{"$ref":"#/$defs/o"}],"items":{"$ref":"#/$defs/o"},"contains":{"$ref":"#/$defs/k"},"minContains":2},"m":{"items":{"allOf":[{"$ref":"#/$defs/o"},{"if":{"$ref":"#/$defs/k"},"else":{"$ref":"#/$defs/o"}}]}},"n":{"oneOf":[{"$ref":"#/$defs/o"},{"$ref":"#/$defs/k"}],"anyOf":[{"$ref":"#/$defs/k"},{"type":"string"}],"not":{"$ref":"#/$defs/p"}}},"$defs":{"o":{"type":"object","properties":{"v":{"type":"integer"}}},"k":{"required":["k"],"properties":{"k":{"const":1}}},"p":{"properties":{"p":false},"required":["p"]}}}"##,
            insts(&[
                r#"{"l":[{"v":1},{"k":1},{"v":"x"}]}"#,
                r#"{"l":[{"v":1},{"k":1,"v":2}]}"#,
                r#"{"m":[{"v":1},{"k":2},{"v":"s","k":1},3]}"#,
                r#"{"n":{"v":1,"k":1}}"#,
                r#"{"n":{"v":"s","k":2}}"#,
                r#"{"n":{"p":1,"k":1,"v":"s"}}"#,
                r#"{"n":{"v":1}}"#,
            ]),
        ),
    ];
    for (s, i) in r27 {
        check(t, &[("https://jsc.invalid/s.json", s)], i);
    }
    // Round 28: `required` counted first; in-place applicators after the
    // instance type's keywords below the root.
    let objs = insts(&[
        "{}",
        r#"{"a":1}"#,
        r#"{"a":1,"b":2}"#,
        r#"{"a":"s","b":"t","c":3}"#,
        r#"{"a":1,"b":"s","z":0}"#,
        r#"{"a":0,"b":"s"}"#,
        r#"{"a":1,"c":null}"#,
        r#"{"b":"s","c":1}"#,
        r#"{"a":1,"b":2,"c":3,"d":4}"#,
        r#"{"a":[1],"b":{"x":1}}"#,
        r#"{"a":1,"d":2}"#,
    ]);
    // Each object alone, as a member `o`, as items; and `o` of other types.
    let mut r28_insts: Vec<String> = objs
        .iter()
        .flat_map(|o| [o.clone(), format!("{{\"o\":{o}}}"), format!("[{o},{o}]")])
        .collect();
    for x in ["1", "\"a\"", "[]"] {
        r28_insts.push(format!("{{\"o\":{x}}}"));
    }
    let r28: &[&str] = &[
        r##"{"required":["a","b","a"],"properties":{"a":{"type":"integer"}}}"##,
        r##"{"required":["a"],"dependentRequired":{"a":["b","c"]},"properties":{"o":{"$ref":"#"}}}"##,
        r##"{"properties":{"o":{"required":["a","b","c"],"properties":{"a":{"type":"integer"}}}},"items":{"$ref":"#/properties/o"}}"##,
        r##"{"anyOf":[{"required":["a","b"]},{"required":["c"]}],"oneOf":[{"required":["a","b","c"]},{"required":["z"]},{"required":["a"]}],"not":{"required":["a","b","c","d"]}}"##,
        r##"{"if":{"required":["a","b"]},"then":{"required":["c"]},"else":{"required":["a","d"]},"items":{"$ref":"#"}}"##,
        r##"{"properties":{"o":{"type":"object","required":["a"],"properties":{"a":{"type":"integer"}},"allOf":[{"$ref":"#/$defs/x"}],"anyOf":[{"required":["b"]},{"required":["c"]}],"not":{"required":["z"]},"if":{"required":["a"]},"then":{"properties":{"a":{"minimum":1}}}}},"items":{"$ref":"#/properties/o"},"$defs":{"x":{"properties":{"b":{"type":"string"}}}}}"##,
        r##"{"properties":{"o":{"$ref":"#/$defs/x","const":{"a":1,"b":2},"required":["a","b"],"minProperties":2}},"$defs":{"x":{"required":["a"],"properties":{"a":{"maximum":1}}}}}"##,
        r##"{"properties":{"o":{"enum":[{"a":1},{"a":1,"b":2},1],"oneOf":[{"required":["a"]},{"required":["b"]}],"properties":{"b":false}}},"items":{"$ref":"#/properties/o"}}"##,
        r##"{"items":{"type":["string","number","object"],"minimum":2,"maxLength":1,"$ref":"#/$defs/s","oneOf":[{"type":"string"},{"type":"number","minimum":3},{"required":["a"]}],"required":["a","b"]},"$defs":{"s":{"enum":[3,4,"a",{"a":1,"b":2},{"a":0}]}}}"##,
        r##"{"properties":{"u":{"allOf":[{"properties":{"a":true},"anyOf":[{"properties":{"b":true}}],"required":["a"]}],"unevaluatedProperties":false},"v":{"properties":{"a":true},"anyOf":[{"properties":{"b":true}}],"unevaluatedProperties":false,"required":["a","b"]}},"items":{"$ref":"#/properties/u"}}"##,
        r##"{"properties":{"o":{"allOf":[{"$ref":"#/$defs/d"}],"unevaluatedProperties":false,"properties":{"c":{"type":"integer"}}}},"$defs":{"d":{"properties":{"a":true},"if":{"required":["b"]},"then":{"properties":{"b":{"type":"string"}}},"required":["a"]}}}"##,
        r##"{"$id":"https://e/r","$dynamicAnchor":"node","properties":{"o":{"$dynamicRef":"#node","required":["a","b"],"properties":{"a":{"$ref":"#/$defs/l"}}}},"$defs":{"l":{"$id":"https://e/l","$dynamicAnchor":"node","type":["object","integer"],"properties":{"o":{"$dynamicRef":"#node"}},"required":["a"]}}}"##,
        r##"{"$schema":"https://json-schema.org/draft/2019-09/schema","$id":"https://e/t","$recursiveAnchor":true,"properties":{"o":{"$recursiveRef":"#","required":["a","b","c"],"allOf":[{"properties":{"a":{"type":"integer"}}}]}},"type":"object"}"##,
        r##"{"$schema":"http://json-schema.org/draft-07/schema#","properties":{"o":{"$ref":"#/definitions/x","required":["a","b","c","d","e"]}},"definitions":{"x":{"required":["a","b"],"allOf":[{"properties":{"b":{"type":"string"}}}],"properties":{"a":{"type":"integer"}}}}}"##,
        r##"{"properties":{"o":{"type":"object","required":["a"],"allOf":[{"$ref":"#/$defs/deep"}],"properties":{"a":{"const":1}}}},"$defs":{"deep":{"properties":{"b":{"properties":{"x":{"$ref":"#/$defs/deep"}},"required":["x","y"]}}}}}"##,
    ];
    for s in r28 {
        check(t, &[("https://jsc.invalid/s.json", s)], &r28_insts);
    }
    // Failing chains deeper than the record's levels: an object every
    // level of which fails (`required`) and holds a child that fails too.
    let nest = |d: usize, leaf: &str| -> String {
        let mut s = leaf.to_string();
        for _ in 0..d {
            s = format!("{{\"a\":{s},\"c\":1}}");
        }
        s
    };
    let deep: Vec<String> = [1, 3, 7, 8, 9, 15, 40, 200]
        .iter()
        .flat_map(|&d| [nest(d, "{}"), nest(d, "{\"b\":1}"), nest(d, "\"s\"")])
        .collect();
    for s in [
        r##"{"type":"object","required":["b"],"properties":{"a":{"$ref":"#"},"c":{"type":"string"}}}"##,
        r##"{"type":"object","properties":{"a":{"$ref":"#"},"c":{"type":"integer"}},"additionalProperties":false,"required":["a"]}"##,
        r##"{"allOf":[{"$ref":"#/$defs/n"}],"$defs":{"n":{"type":"object","properties":{"a":{"allOf":[{"$ref":"#/$defs/n"}]}},"required":["b"]}}}"##,
        r##"{"type":"object","properties":{"a":{"$ref":"#"},"c":true},"unevaluatedProperties":false}"##,
    ] {
        check(t, &[("https://jsc.invalid/s.json", s)], &deep);
    }
    // Round 29: each distinct pattern compiled once and shared. One
    // source as `pattern` and as a `patternProperties` key, through
    // `$ref`s and resources, in each draft; one source in other escapes;
    // refused sources written twice (the compile's error, its location
    // and message); engine-matched sources used many times; a document
    // the schema refers to that writes the same sources.
    let r29_insts = insts(&[
        "null",
        "1",
        "\"\"",
        "\"a\"",
        "\"ab\"",
        "\"b\"",
        "\"ba\"",
        "\"xb\"",
        "\"123\"",
        "\"a1b\"",
        "\"aabc\"",
        "\"abc\"",
        "\"c\"",
        r#"{"ab":"ab"}"#,
        r#"{"ab":"xb"}"#,
        r#"{"ab":"ax"}"#,
        r#"{"b":"a","x":"ab"}"#,
        r#"{"y":"12","z":"ba"}"#,
        r#"{"x":"ab","y":"123","z":"ab"}"#,
        r#"{"ab":"abc","b":"c"}"#,
        r#"[{"ab":"xb"},"ba",{"a":1}]"#,
        r#"["ab","ba","xb",["a",{"ab":"b"}]]"#,
        r#"{"x":"ba","y":"ab","a":"b","ab":{"ab":"ab"}}"#,
    ]);
    let r29: &[&str] = &[
        r##"{"$defs":{"a":{"type":"string","pattern":"^a"},"c":{"patternProperties":{"^a":{"pattern":"b$"},"b$":{"pattern":"^a"}}},"d":{"$id":"d.json","$schema":"http://json-schema.org/draft-07/schema#","pattern":"b$"}},"allOf":[{"$ref":"#/$defs/c"},{"$ref":"d.json"}],"properties":{"x":{"$ref":"#/$defs/a"},"y":{"pattern":"[0-9]{3}"},"z":{"pattern":"^a","minLength":2}},"items":{"$ref":"#"}}"##,
        r##"{"properties":{"x":{"pattern":"^a"},"y":{"pattern":"^a"}},"patternProperties":{"^a":{"pattern":"^a"}},"items":{"pattern":"^a"}}"##,
        r##"{"$schema":"https://json-schema.org/draft/2019-09/schema","properties":{"x":{"pattern":"^a"}},"patternProperties":{"^a":{"pattern":"^a"}},"items":[{"pattern":"^a"},{"pattern":"b$"}],"additionalItems":{"pattern":"b$"},"unevaluatedProperties":{"pattern":"^a"}}"##,
        r##"{"$schema":"http://json-schema.org/draft-07/schema#","properties":{"x":{"pattern":"^a"},"y":{"$ref":"#/definitions/p","pattern":"^a"}},"patternProperties":{"^a":{"pattern":"^a"}},"definitions":{"p":{"pattern":"b$"}},"items":{"$ref":"#/definitions/p"}}"##,
        r##"{"properties":{"x":{"pattern":"a{"},"y":{"pattern":"a{"}}}"##,
        r##"{"properties":{"x":{"pattern":"^a"},"y":{"pattern":"^a"},"z":{"patternProperties":{"a{":true}}},"patternProperties":{"a{":{"pattern":"^a"}}}"##,
        r##"{"$defs":{"r":{"pattern":"(?<n>a)\\k<m>"}},"anyOf":[{"$ref":"#/$defs/r"},{"pattern":"(?<n>a)\\k<m>"}]}"##,
        r##"{"properties":{"a":{"pattern":"^(a|ab)*c"},"b":{"pattern":"(?<=a)b"},"c":{"pattern":"^(a|ab)*c"},"x":{"pattern":"(?<=a)b"}},"patternProperties":{"(?<=a)b":{"pattern":"^(a|ab)*c"},"^(a|ab)*c":false},"items":{"$ref":"#"}}"##,
        r##"{"if":{"pattern":"^a"},"then":{"pattern":"b$"},"else":{"pattern":"^a"},"not":{"pattern":"b$"},"items":{"$ref":"#"},"additionalProperties":{"$ref":"#"}}"##,
        r##"{"patternProperties":{"^a":true},"allOf":[{"patternProperties":{"^a":{"pattern":"b$"}}}],"unevaluatedProperties":{"pattern":"^a"},"items":{"$ref":"#"}}"##,
        r##"{"$id":"https://e/r","$dynamicAnchor":"n","patternProperties":{"^a":{"$dynamicRef":"#n"}},"items":{"$ref":"#/$defs/l"},"$defs":{"l":{"$id":"https://e/l","$dynamicAnchor":"n","pattern":"^a","patternProperties":{"^a":{"pattern":"^a"}}}}}"##,
    ];
    for s in r29 {
        check(t, &[("https://jsc.invalid/s.json", s)], &r29_insts);
    }
    // A schema that refers to another document writing the same sources.
    check(
        t,
        &[
            (
                "https://jsc.invalid/s.json",
                r##"{"properties":{"x":{"pattern":"^a"},"y":{"$ref":"o.json"}},"patternProperties":{"b$":{"$ref":"o.json#/$defs/p"}}}"##,
            ),
            (
                "https://jsc.invalid/o.json",
                r##"{"pattern":"^a","$defs":{"p":{"pattern":"b$","patternProperties":{"^a":{"pattern":"^a"}}}}}"##,
            ),
        ],
        &r29_insts,
    );
    // Many occurrences of three sources: 300 members, each with two as
    // `pattern` and one as a `patternProperties` key.
    let many: Vec<String> = (0..300)
        .map(|i| {
            let p = ["^a", "b$", "(?<=a)b"][i % 3];
            let q = ["^a", "b$", "(?<=a)b"][(i / 3) % 3];
            format!(
                "\"m{i}\":{{\"pattern\":\"{p}\",\"patternProperties\":{{\"{q}\":{{\"pattern\":\"{p}\"}}}}}}"
            )
        })
        .collect();
    let many = format!(
        "{{\"properties\":{{{}}},\"items\":{{\"$ref\":\"#\"}}}}",
        many.join(",")
    );
    let many_insts = insts(&[
        r#"{"m0":"ab","m1":"ab","m2":"ab","m3":"ba"}"#,
        r#"{"m4":"ba","m5":"b","m299":"ab"}"#,
        r#"[{"m0":"ab"},{"m1":"x"}]"#,
        "{}",
    ]);
    check(t, &[("https://jsc.invalid/s.json", &many)], &many_insts);
    // Round 30: the lowering moves the in-place applicators of a subschema
    // below the root with `type` `object` and `required` after its object
    // keywords. Each kind failing in turn beside `required` and members
    // that fail too; `format` annotations in the moved applicators and in
    // the members (their order); every draft (2019-09's `$ref` and
    // `$recursiveRef` with siblings, draft 7's); `$ref` beside `enum` too
    // (moved and reordered); `$dynamicRef` with siblings; inside `anyOf`,
    // `oneOf`, `not`, `if` (muted); under `unevaluatedProperties`; as
    // tagged branches of a dispatched `oneOf`; recursion through itself.
    let o30 = insts(&[
        "{}",
        r#"{"a":1}"#,
        r#"{"a":"d","b":2}"#,
        r#"{"a":1,"b":"s","c":3}"#,
        r#"{"a":"2020-01-01","b":"x@y","c":"1.2.3.4","z":0}"#,
        r#"{"a":0,"b":"s"}"#,
        r#"{"a":"x","c":null}"#,
        r#"{"b":"s","c":1}"#,
        r#"{"a":1,"b":2,"c":3,"d":4}"#,
        r#"{"a":[1],"b":{"x":1}}"#,
        r#"{"kind":"p","a":1}"#,
        r#"{"kind":"q","b":"s"}"#,
        r#"{"kind":"r"}"#,
        r#"{"a":{"a":{"a":1,"b":2},"b":2},"b":2}"#,
    ]);
    let mut r30_insts: Vec<String> = o30
        .iter()
        .flat_map(|o| [format!("{{\"o\":{o}}}"), format!("[{o},{o}]")])
        .collect();
    for x in ["null", "1", "\"a\"", "[]", "true"] {
        r30_insts.push(format!("{{\"o\":{x}}}"));
        r30_insts.push(format!("[{x}]"));
    }
    let r30: &[&str] = &[
        r##"{"properties":{"o":{"type":"object","required":["a","b"],"properties":{"a":{"type":"string","format":"date"},"b":{"format":"email"}},"allOf":[{"properties":{"c":{"format":"ipv4"}}},{"maxProperties":3}],"anyOf":[{"properties":{"a":{"format":"uri"}}},{"required":["q"]}],"oneOf":[{"required":["c"]},{"properties":{"z":{"format":"date"}}}],"not":{"required":["z","d"]},"if":{"properties":{"b":{"format":"email","type":"string"}}},"then":{"properties":{"c":{"format":"ipv4"}}},"else":{"minProperties":2}}},"items":{"$ref":"#/properties/o"}}"##,
        r##"{"properties":{"o":{"type":"object","required":["a"],"allOf":[{"required":["b"]}],"properties":{"a":{"type":"integer"}},"additionalProperties":{"type":"string"}}},"items":{"$ref":"#/properties/o"}}"##,
        r##"{"properties":{"o":{"type":"object","required":["a"],"not":{"properties":{"a":{"type":"integer"}}},"minProperties":2}},"items":{"$ref":"#/properties/o"}}"##,
        r##"{"properties":{"o":{"type":"object","dependentRequired":{"a":["b"]},"if":{"required":["c"]},"then":{"required":["d"]},"else":{"properties":{"a":{"const":1}}}}},"items":{"$ref":"#/properties/o"}}"##,
        r##"{"properties":{"o":{"type":"object","required":["a"],"$ref":"#/$defs/x","enum":[{"a":1},{"a":1,"b":2},{"a":"x","c":null}],"anyOf":[{"required":["b"]},{"required":["c"]}]}},"items":{"$ref":"#/properties/o"},"$defs":{"x":{"properties":{"a":{"type":"integer"}},"required":["a","b"]}}}"##,
        r##"{"properties":{"o":{"type":"object","required":["a"],"const":{"a":1,"b":2},"$ref":"#/$defs/x"}},"$defs":{"x":{"maxProperties":1}}}"##,
        r##"{"$schema":"https://json-schema.org/draft/2019-09/schema","properties":{"o":{"type":"object","required":["a"],"$ref":"#/$defs/x","dependentRequired":{"b":["c"]},"allOf":[{"properties":{"b":{"type":"string"}}}]}},"items":{"$ref":"#/properties/o"},"$defs":{"x":{"properties":{"a":{"type":"string"}}}}}"##,
        r##"{"$schema":"https://json-schema.org/draft/2019-09/schema","$id":"https://e/t","$recursiveAnchor":true,"type":["object","array"],"properties":{"o":{"type":"object","$recursiveRef":"#","required":["a"],"oneOf":[{"required":["b"]},{"required":["c"]}]}},"items":{"$ref":"#/properties/o"}}"##,
        r##"{"$schema":"http://json-schema.org/draft-07/schema#","properties":{"o":{"type":"object","required":["a","b"],"allOf":[{"$ref":"#/definitions/x"}],"anyOf":[{"properties":{"a":{"type":"integer"}}},{"properties":{"b":{"type":"integer"}}}]}},"items":{"$ref":"#/properties/o"},"definitions":{"x":{"properties":{"c":{"type":"integer"}}}}}"##,
        r##"{"$schema":"http://json-schema.org/draft-07/schema#","properties":{"o":{"type":"object","required":["a"],"$ref":"#/definitions/x"}},"definitions":{"x":{"required":["b"]}}}"##,
        r##"{"$id":"https://e/r","$dynamicAnchor":"node","properties":{"o":{"type":"object","$dynamicRef":"#node","required":["a"],"properties":{"a":{"$ref":"#/$defs/l"}}}},"items":{"$ref":"#/properties/o"},"$defs":{"l":{"$id":"https://e/l","$dynamicAnchor":"node","type":["object","integer"],"properties":{"o":{"$dynamicRef":"#node"}},"required":["a"]}}}"##,
        r##"{"anyOf":[{"properties":{"o":{"$ref":"#/$defs/m"}}},{"items":{"$ref":"#/$defs/m"}}],"oneOf":[{"properties":{"o":{"$ref":"#/$defs/m"}},"required":["o"]},{"type":"array"}],"not":{"properties":{"o":{"$ref":"#/$defs/m"}},"required":["o","p"]},"if":{"properties":{"o":{"$ref":"#/$defs/m"}}},"then":{"properties":{"o":{"minProperties":2}}},"$defs":{"m":{"type":"object","required":["a"],"allOf":[{"properties":{"a":{"type":"integer","format":"date"}}}],"properties":{"b":{"format":"email"}}}}}"##,
        r##"{"properties":{"o":{"allOf":[{"$ref":"#/$defs/m"}],"unevaluatedProperties":false}},"items":{"properties":{"o":{"$ref":"#/$defs/m"}},"unevaluatedProperties":{"type":"object"}},"$defs":{"m":{"type":"object","required":["a"],"properties":{"a":true},"anyOf":[{"properties":{"b":true}},{"properties":{"c":true},"required":["c"]}]}}}"##,
        r##"{"properties":{"o":{"oneOf":[{"$ref":"#/$defs/p"},{"$ref":"#/$defs/q"},{"$ref":"#/$defs/r"}]}},"items":{"$ref":"#/properties/o"},"$defs":{"p":{"type":"object","required":["kind","a"],"properties":{"kind":{"const":"p"}},"allOf":[{"properties":{"a":{"type":"integer"}}}]},"q":{"type":"object","required":["kind"],"properties":{"kind":{"const":"q"}},"anyOf":[{"required":["b"]}]},"r":{"type":"object","required":["kind"],"properties":{"kind":{"enum":["r","s"]}},"not":{"required":["a"]}}}}"##,
        r##"{"properties":{"o":{"$ref":"#/$defs/n"}},"items":{"$ref":"#/$defs/n"},"$defs":{"n":{"type":"object","required":["b"],"properties":{"a":{"$ref":"#/$defs/n"}},"allOf":[{"properties":{"b":{"type":"integer"}}}],"if":{"required":["a"]},"then":{"properties":{"a":{"required":["a"]}}}}}}"##,
        r##"{"type":"object","required":["o"],"allOf":[{"properties":{"o":{"type":"object"}}}],"properties":{"o":{"$ref":"#"}}}"##,
    ];
    for s in r30 {
        check(t, &[("https://jsc.invalid/s.json", s)], &r30_insts);
    }
    t.label = save;
}
/// Round 52: for a pattern with `items` (I, J), arrays nested as deep as the
/// chain's `items` go (k), with every kind of innermost value, one level
/// short, and a first item that is not an array before the deep one.
fn nested(pat: &[u8], len: usize) -> Option<Vec<String>> {
    if !pat.iter().any(|c| matches!(c, b'I' | b'J')) {
        return None;
    }
    let k = (0..len)
        .filter(|i| matches!(pat[i % pat.len()], b'I' | b'J'))
        .count();
    let nest = |n: usize, inner: &str| format!("{}{inner}{}", "[".repeat(n), "]".repeat(n));
    Some(vec![
        nest(k, "\"a\""),
        nest(k, "\"abc\""),
        nest(k, "1"),
        nest(k, "[]"),
        nest(k + 1, "{\"a\":1}"),
        nest(k.saturating_sub(1), "\"a\""),
        format!("[1,{}]", nest(k.saturating_sub(1), "\"a\"")),
        format!("[{},2]", nest(k.saturating_sub(1), "-1")),
        "[]".to_string(),
    ])
}

/// Chains of the pattern's links (`chain`), each ended by every kind of
/// end, at lengths `far` from the depth bound, at the runtime's `bound`
/// (where generated code must leave every verdict to the runtime), or at
/// the `limit` where generated code stops writing the verdict itself.
fn chains(t: &mut Tally, pat: &[u8], at: &str) {
    let insts = |xs: &[&str]| -> Vec<String> { xs.iter().map(|s| s.to_string()).collect() };
    let ends = [
        "true",
        "false",
        "{}",
        "{\"type\":\"string\"}",
        "{\"type\":\"string\",\"minLength\":2}",
        "{\"properties\":{\"a\":false},\"type\":\"object\"}",
        "{\"format\":\"email\"}",
        "{\"$ref\":\"#\"}",
        // Round 32: ends of assertions alone and frames, with and without
        // a leading `type`.
        "{\"type\":\"integer\",\"minimum\":3}",
        "{\"type\":[\"string\",\"number\"],\"minLength\":2,\"minimum\":3}",
        "{\"type\":\"object\",\"required\":[\"a\"],\"properties\":{\"a\":{\"type\":\"integer\"}}}",
        "{\"minimum\":3,\"maxLength\":2}",
        "{\"items\":{\"type\":\"integer\"},\"minimum\":1}",
    ];
    // Levels of depth one cycle of the pattern adds (a frame or a `$ref`
    // passed through each).
    let cycle: usize = pat
        .iter()
        .map(|c| match c {
            b'R' | b'S' | b'P' | b'U' => 1,
            b'A' | b'B' | b'T' | b'I' | b'J' | b'F' | b'H' | b'K' => 2,
            _ => 3,
        })
        .sum();
    let center = 4096 * pat.len() / cycle;
    // A member `a` doubles the work at every `P`: only near the root.
    // Round 53: objects with the tag for the `if` patterns.
    let tagged = pat
        .iter()
        .any(|c| matches!(c, b'F' | b'G' | b'H' | b'K' | b'L' | b'M'));
    let deep = if tagged {
        insts(&[
            "\"a\"",
            "1",
            "{\"a\":1}",
            "{\"t\":1}",
            "{\"t\":2}",
            "{\"t\":1.0,\"a\":1}",
            "{\"t\":8}",
            "[]",
        ])
    } else if pat.contains(&b'P') {
        insts(&["\"a\"", "1", "[]"])
    } else {
        insts(&["\"a\"", "\"abc\"", "1", "{\"a\":1}", "[]"])
    };
    let far = if pat.contains(&b'P') || tagged {
        deep.clone()
    } else {
        insts(&["\"a\"", "\"abc\"", "1", "{\"a\":1}", "[]"])
    };
    let (lens, ends, insts): (Vec<usize>, &[&str], &[String]) = match at {
        "far" => (vec![1, 2, 3, 10, 60], &ends, &far),
        "bound" => (
            (center.saturating_sub(8)..center + 8).collect(),
            &ends,
            &deep,
        ),
        // Generated code leaves a root whose paths come within 32 of the
        // bound to the runtime: two ends, one of them a cycle back to the
        // root.
        "limit" => {
            let limit = (4096 - 32) * pat.len() / cycle;
            (
                (limit.saturating_sub(6)..limit + 3).collect(),
                &ends[3..=7][..],
                &deep,
            )
        }
        _ => panic!("chains: {at}: far, bound or limit"),
    };
    for len in lens {
        for end in ends.iter().copied() {
            if at == "limit" && !matches!(end, "{\"type\":\"string\"}" | "{\"$ref\":\"#\"}") {
                continue;
            }
            let s = chain(pat, len, end, "");
            check(
                t,
                &[(BASE, &s)],
                &nested(pat, len).unwrap_or_else(|| insts.to_vec()),
            );
        }
    }
}

// ------------------------------------------------------------------ dups

/// Schemas of every member keyword (each form of an object's pass: the
/// arms, the table past 8 names, a bit set past 64; members deferred past
/// `required`, past the buffer of four containers), against objects that
/// write a member twice: an instance parsed with duplicate keys allowed
/// (smalti-json's default; `tests/diff.rs`), whose every member the
/// runtime's passes visit. Stage 6's harness parsed instances as the
/// validator does, rejecting them.
fn dups(t: &mut Tally) {
    let many = |n: usize, sub: &str| -> String {
        (0..n)
            .map(|i| format!("\"n{i}\":{sub}"))
            .collect::<Vec<_>>()
            .join(",")
    };
    let c = r#"{"type":["object","array"],"required":["x"],"maxItems":1}"#;
    let schemas: Vec<String> = vec![
        r#"{"properties":{"a":{"type":"integer"},"b":{"type":"object","required":["x"]}}}"#.into(),
        r#"{"required":["a"],"properties":{"a":{"type":"integer"},"b":{"type":"object","required":["x"]}}}"#.into(),
        format!(r#"{{"required":["a","b"],"properties":{{"a":{{"type":"integer"}},"b":{c}}},"additionalProperties":{c}}}"#),
        format!(r#"{{"type":"object","required":["a"],"properties":{{"a":{{"minimum":0}},"b":{c},"c":{c},"d":{c}}},"additionalProperties":{{"type":"array","maxItems":1}}}}"#),
        // The table form (past 8 names), with `required` and without.
        format!(r#"{{"properties":{{{},"a":{{"type":"integer"}},"b":{c}}}}}"#, many(9, c)),
        format!(r#"{{"required":["a","n3"],"properties":{{{},"a":{{"type":"integer"}},"b":{c}}},"additionalProperties":false}}"#, many(9, c)),
        // Past 64 names: the bit set.
        format!(r#"{{"required":["a","n70"],"properties":{{{},"a":{{"type":"integer"}},"b":{c}}}}}"#, many(72, r#"{"type":["integer","object"],"required":["x"]}"#)),
        format!(r#"{{"properties":{{{},"a":{{"type":"integer"}}}},"additionalProperties":{{"type":"object"}}}}"#, many(70, "true")),
        r#"{"patternProperties":{"^a":{"type":"integer"},"b$":{"type":"object","required":["x"]}},"additionalProperties":{"type":"string"}}"#.into(),
        r#"{"required":["a"],"properties":{"a":true},"patternProperties":{"^b":{"type":"object","required":["x"]}},"additionalProperties":false}"#.into(),
        r#"{"allOf":[{"properties":{"a":{"type":"integer"}}}],"properties":{"b":{"type":"object"}},"unevaluatedProperties":false}"#.into(),
        r#"{"anyOf":[{"properties":{"a":{"type":"integer"}}},{"required":["b"]}],"unevaluatedProperties":{"type":"object","required":["x"]}}"#.into(),
        r#"{"propertyNames":{"maxLength":1},"maxProperties":3,"minProperties":3}"#.into(),
        r#"{"dependentRequired":{"a":["b"]},"dependentSchemas":{"b":{"properties":{"a":{"type":"string"}}}}}"#.into(),
        r#"{"$schema":"http://json-schema.org/draft-07/schema#","dependencies":{"a":["b"],"b":{"properties":{"a":{"type":"integer"}}}},"properties":{"b":{"type":"object","required":["x"]}}}"#.into(),
        r#"{"$schema":"https://json-schema.org/draft/2019-09/schema","required":["a"],"properties":{"a":{"type":"integer"},"b":{"type":"object","required":["x"]}},"unevaluatedProperties":false}"#.into(),
        r#"{"items":{"uniqueItems":true},"uniqueItems":true}"#.into(),
        r#"{"enum":[{"a":1},{"a":1,"b":{"x":1}}],"const":{"a":1}}"#.into(),
        r#"{"oneOf":[{"properties":{"t":{"const":1}},"required":["t"]},{"properties":{"t":{"const":2}},"required":["t"]}]}"#.into(),
        r#"{"if":{"properties":{"t":{"const":1}},"required":["t"]},"then":{"required":["a"]},"else":{"properties":{"a":false}}}"#.into(),
        r##"{"type":"object","required":["o"],"properties":{"o":{"$ref":"#"}},"additionalProperties":{"type":"integer"}}"##.into(),
    ];
    // Members: the name, a value that holds wherever the name's member
    // keywords apply, and one that fails them.
    let members: &[(&str, &str, &str)] = &[
        ("a", "1", "\"s\""),
        ("b", r#"{"x":1}"#, "{}"),
        ("c", r#"{"x":1}"#, "[1,2]"),
        ("n3", r#"{"x":1}"#, "{}"),
        ("n70", r#"{"x":1}"#, "{}"),
        ("t", "1", "2"),
        ("zz", r#"{"x":1}"#, "\"s\""),
        ("o", r#"{"o":{}}"#, "1"),
    ];
    let fill = [
        r#""f1":{"x":1}"#,
        r#""f2":[1]"#,
        r#""f3":{"x":2}"#,
        r#""f4":[2]"#,
        r#""f5":{"x":3}"#,
    ];
    let mut insts: Vec<String> = Vec::new();
    for &(k, ok, bad) in members {
        for (first, second) in [(ok, bad), (bad, ok), (ok, ok)] {
            // Adjacent, after the containers that fill the buffer of four
            // deferred members, and apart with them between.
            insts.push(format!(r#"{{"a":1,"{k}":{first},"{k}":{second}}}"#));
            insts.push(format!(
                r#"{{{},"{k}":{first},"a":1,"{k}":{second}}}"#,
                fill.join(",")
            ));
            insts.push(format!(
                r#"{{"{k}":{first},{},"{k}":{second},"a":1}}"#,
                fill[..4].join(",")
            ));
        }
        insts.push(format!(r#"{{"{k}":{bad},"{k}":{bad},"{k}":{ok}}}"#));
    }
    insts.push(r#"{"a":1,"a":1}"#.into());
    insts.push(r#"{"a":1,"b":{"x":1},"a":1,"b":{"x":1}}"#.into());
    insts.push(r#"{"o":{"a":1,"a":"s"},"o":{}}"#.into());
    insts.push(r#"[{"a":1,"a":2},{"a":1,"a":2}]"#.into());
    insts.push(r#"[{"a":1,"a":2},{"a":2,"a":1}]"#.into());
    for s in &schemas {
        check(t, &[(BASE, s)], &insts);
        // The same below a member and an item, and as a `$ref`'s target.
        let wrapped =
            format!(r##"{{"properties":{{"o":{s}}},"items":{{"$ref":"#/properties/o"}}}}"##);
        let w: Vec<String> = insts
            .iter()
            .take(24)
            .flat_map(|i| [format!("{{\"o\":{i}}}"), format!("[{i},{i}]")])
            .collect();
        check(t, &[(BASE, &wrapped)], &w);
    }
}

// ----------------------------------------------------------------- names

/// Objects and `enum`s of more than 8 names, which generated code finds by
/// their length, then a byte, then whole: lengths of one, two and more
/// names, names told apart by their first, a middle or their last byte, by
/// no one byte, past 16 bytes, of characters of two to four bytes beside
/// ASCII of the same length, escaped ones, the empty name, and past 64 names.
/// Each name's member is asked something of its own, so that a wrong slot is
/// a wrong verdict, and the keys are the names and strings a byte away.
fn names(t: &mut Tally) {
    let text = |s: &str| {
        let mut out = String::from("\"");
        for c in s.chars() {
            match c {
                '"' | '\\' => out.extend(['\\', c]),
                c if c < ' ' => out.push_str(&format!("\\u{:04x}", c as u32)),
                c => out.push(c),
            }
        }
        out + "\""
    };
    let of = |f: &dyn Fn(usize) -> String, n: usize| (0..n).map(f).collect::<Vec<String>>();
    let list = |xs: &[&str]| xs.iter().map(|s| s.to_string()).collect::<Vec<String>>();
    let digit = |i: usize| char::from(b'0' + i as u8);
    let sets: Vec<Vec<String>> = vec![
        of(&|i| "a".repeat(i), 11),
        of(&|i| format!("{}zz", digit(i)), 10),
        of(&|i| format!("z{}z", digit(i)), 10),
        of(&|i| format!("zz{}", digit(i)), 10),
        // No byte tells them apart alone.
        of(&|i| format!("{}{}", digit(i / 4), digit(i % 4)), 16),
        of(
            &|i| format!("{}-{}-{}", digit(i / 9), digit(i / 3 % 3), digit(i % 3)),
            27,
        ),
        // Two a length, then three.
        of(
            &|i| format!("{}{}", "n".repeat(i / 2), ["p", "q"][i % 2]),
            12,
        ),
        of(
            &|i| format!("{}{}", "n".repeat(i / 3), ["p", "q", "r"][i % 3]),
            12,
        ),
        // Past 16 bytes, the same first and last eight.
        of(&|i| format!("abcdefgh{}ijklmnop", digit(i)), 10),
        of(
            &|i| format!("abcdefgh{}{}ijklmnop", digit(i / 4), digit(i % 4)),
            12,
        ),
        list(&[
            "é", "è", "ê", "ab", "a", "日", "本", "語", "abc", "日本", "éab", "𝄞", "𝄢", "𝄡",
            "abcd", "éè", "ñ",
        ]),
        list(&[
            "", "\"", "\\", "\n", "\t", "\u{1}", "\u{7f}", "\u{0}", " ", "\u{202e}", "\\n", "{",
            "}",
        ]),
        of(&|i| format!("n{i}"), 70),
    ];
    for names in &sets {
        // The names, and strings that are nearly one: a byte changed where it
        // is a letter, one more, one less, the length with nothing else.
        let mut keys = names.clone();
        for n in names.iter().take(30) {
            for (i, c) in n.char_indices().filter(|(_, c)| c.is_ascii()) {
                let other = if c == 'q' { 'r' } else { 'q' };
                keys.push(format!("{}{other}{}", &n[..i], &n[i + 1..]));
            }
            keys.push(format!("{n}z"));
            keys.push(n.chars().skip(1).collect());
            keys.push("~".repeat(n.len()));
        }
        let mut seen = std::collections::HashSet::new();
        keys.retain(|k| seen.insert(k.clone()));
        let place = |k: &String| names.iter().position(|n| n == k);
        let members = |each: &dyn Fn(usize) -> String| -> String {
            let m = names.iter().enumerate();
            m.map(|(i, n)| format!("{}:{}", text(n), each(i)))
                .collect::<Vec<_>>()
                .join(",")
        };
        let numbers = members(&|i| format!("{{\"const\":{i}}}"));
        // Containers: what is put off, and past four of them found again.
        let holding =
            members(&|i| format!("{{\"type\":\"array\",\"minItems\":{i},\"maxItems\":{i}}}"));
        let nulls = |i: usize| format!("[{}]", vec!["null"; i].join(","));
        let mut some = Vec::new();
        for k in &keys {
            for v in [place(k).map_or(-1, |i| i as i64), 1] {
                some.push(format!("{{{}:{v}}}", text(k)));
            }
        }
        check(
            t,
            &[(
                BASE,
                &format!(
                    "{{\"properties\":{{{numbers}}},\"additionalProperties\":{{\"const\":-1}}}}"
                ),
            )],
            &some,
        );
        // Every member, one left out, and one that is another's.
        let whole = |each: &dyn Fn(usize) -> String| {
            let all = |skip: usize, wrong: usize| {
                let m = names.iter().enumerate().filter(|(i, _)| *i != skip);
                let m =
                    m.map(|(i, n)| format!("{}:{}", text(n), each(i + usize::from(i == wrong))));
                format!("{{{}}}", m.collect::<Vec<_>>().join(","))
            };
            let none = names.len();
            let mut v = vec![all(none, none)];
            v.extend((0..none.min(30)).flat_map(|i| [all(i, none), all(none, i)]));
            v
        };
        let required: Vec<String> = names.iter().step_by(2).map(|n| text(n)).collect();
        for required in [&required[..], &required[..1]] {
            let required = required.join(",");
            for (props, insts) in [
                (&numbers, whole(&|i| i.to_string())),
                (&holding, whole(&nulls)),
            ] {
                check(
                    t,
                    &[(
                        BASE,
                        &format!(
                            "{{\"type\":\"object\",\"required\":[{required}],\"properties\":{{{props}}},\"additionalProperties\":false}}"
                        ),
                    )],
                    &insts,
                );
            }
        }
        // As values: a string, a number beside them, and the names again as a
        // member's.
        let values: Vec<String> = names.iter().map(|n| text(n)).collect();
        let mut strings: Vec<String> = keys.iter().map(|k| text(k)).collect();
        strings.extend(["7", "null", "[]"].map(String::from));
        strings.extend(keys.iter().map(|k| format!("{{\"o\":{}}}", text(k))));
        let values = values.join(",");
        check(
            t,
            &[(
                BASE,
                &format!("{{\"enum\":[{values},7],\"type\":[\"string\",\"number\"]}}"),
            )],
            &strings,
        );
        check(
            t,
            &[(
                BASE,
                &format!(
                    "{{\"properties\":{{\"o\":{{\"enum\":[{values}]}}}},\"propertyNames\":{{\"enum\":[\"o\",{values}]}}}}"
                ),
            )],
            &strings,
        );
    }
}

//! Round 62's hand-written cases: what the scalar
//! family's forms change. A number op carries the integers of `i32`'s range
//! that hold its bounds, found when the schema is compiled, and an integer
//! instance among them holds without the spec; `type`'s `integer` is told by
//! the node first; a subschema of assertions alone that runs one op at most
//! for any instance is decided by a table by the instance's type (its
//! `type` and that op), in the verdict (`scalar_one`) and in the reporting
//! evaluator's check (`one_check`), a number under a leading `integer` only
//! once it is whole. These cases give numeric bounds of every form (64-bit
//! integers at and past `i32`'s ends, floats with and without a fraction,
//! literals past `f64`'s range and its precision, exclusive bounds, bounds
//! no integer of `i32` holds, `multipleOf` beside them) under every kind of
//! leading `type`, and subschemas of assertions alone of one op and of two
//! for some type, against numbers of every form and values of every type,
//! as the root, as members (the plain passes), behind `$ref`s alone, in
//! every applicator, and in drafts 2019-09 and 7.

use super::r53::group;
use super::{Tally, check};

/// Numeric keywords.
const BOUNDS: &[&str] = &[
    r#""minimum":0"#,
    r#""minimum":-1"#,
    r#""maximum":3"#,
    r#""minimum":1,"maximum":1"#,
    r#""exclusiveMinimum":0"#,
    r#""exclusiveMaximum":3"#,
    r#""exclusiveMinimum":1,"exclusiveMaximum":2"#,
    r#""minimum":2,"maximum":1"#,
    r#""minimum":2.5"#,
    r#""maximum":2.5"#,
    r#""exclusiveMinimum":2.0"#,
    r#""exclusiveMaximum":-2.5"#,
    r#""minimum":-0.0,"maximum":0.0"#,
    r#""minimum":0.5,"maximum":0.75"#,
    r#""minimum":2147483647"#,
    r#""maximum":2147483647"#,
    r#""minimum":2147483648"#,
    r#""maximum":-2147483648"#,
    r#""minimum":-2147483649"#,
    r#""exclusiveMaximum":-2147483648"#,
    r#""exclusiveMinimum":2147483646.5"#,
    r#""maximum":2147483647.5"#,
    r#""minimum":-2147483648.5"#,
    r#""maximum":9223372036854775807"#,
    r#""minimum":-9223372036854775808"#,
    r#""maximum":18446744073709551616"#,
    r#""minimum":1e400"#,
    r#""maximum":1e400"#,
    r#""minimum":-1e400"#,
    r#""maximum":1e-400"#,
    r#""minimum":1.0000000000000000000001"#,
    r#""maximum":0.9999999999999999999999"#,
    r#""maximum":3.0000000000000000000001"#,
    r#""minimum":1e2,"maximum":1e3"#,
    r#""minimum":0,"multipleOf":2"#,
    r#""multipleOf":0.5,"maximum":4"#,
    r#""multipleOf":3"#,
];

/// Leading `type`s, with `None` for none.
const LEADS: &[Option<&str>] = &[
    None,
    Some(r#""integer""#),
    Some(r#""number""#),
    Some(r#"["integer","null"]"#),
    Some(r#"["integer","string"]"#),
    Some(r#"["integer","number"]"#),
    Some(r#"["string","null"]"#),
];

/// Numbers of every form, and a value of each other type.
const NUMBERS: &[&str] = &[
    "0",
    "-0",
    "1",
    "-1",
    "2",
    "3",
    "4",
    "100",
    "1000",
    "2147483646",
    "2147483647",
    "2147483648",
    "-2147483647",
    "-2147483648",
    "-2147483649",
    "9223372036854775807",
    "-9223372036854775808",
    "9223372036854775808",
    "18446744073709551615",
    "18446744073709551616",
    "-9223372036854775809",
    "0.0",
    "-0.0",
    "1.0",
    "2.0",
    "2.5",
    "-2.5",
    "0.5",
    "0.75",
    "1e2",
    "1E3",
    "2147483647.0",
    "2147483647.5",
    "-2147483648.5",
    "1e400",
    "-1e400",
    "1e-400",
    "1.0000000000000000000001",
    "0.9999999999999999999999",
    "12345678901234567890123",
    "1234567890123456789012.5",
    "null",
    "true",
    r#""s""#,
    r#""2""#,
    "[]",
    "[1]",
    "{}",
];

/// Subschemas of assertions alone that run one op at most for any instance
/// after their `type`, and some that run two for some type.
const SCALARS: &[&str] = &[
    r#"{"enum":[1,"a",null]}"#,
    r#"{"const":2}"#,
    r#"{"const":"a"}"#,
    r#"{"type":"integer","enum":[1,2,2147483648]}"#,
    r#"{"type":"integer","const":1}"#,
    r#"{"type":["integer","null"],"maxLength":1}"#,
    r#"{"type":["integer","string"],"minLength":2}"#,
    r#"{"type":["integer","string"],"pattern":"^a"}"#,
    r#"{"type":["integer","array"],"maxItems":1}"#,
    r#"{"type":"number","enum":[1.5,2]}"#,
    r#"{"type":"string","enum":["a","bb"]}"#,
    r#"{"type":"string","pattern":"^a"}"#,
    r#"{"type":"string","minLength":2}"#,
    r#"{"type":"string","maxLength":1,"pattern":"b"}"#,
    r#"{"type":["string","null"],"pattern":"^a$"}"#,
    r#"{"type":["string","array"],"maxItems":2}"#,
    r#"{"type":["string","array"],"uniqueItems":true}"#,
    r#"{"pattern":"^a"}"#,
    r#"{"minLength":2}"#,
    r#"{"maxLength":0}"#,
    r#"{"maxItems":1}"#,
    r#"{"minItems":1}"#,
    r#"{"uniqueItems":true}"#,
    r#"{"minProperties":1}"#,
    r#"{"maxProperties":0}"#,
    r#"{"type":"object","maxProperties":1}"#,
    r#"{"type":"array","minItems":1}"#,
    r#"{"pattern":"^a","maxItems":1}"#,
    r#"{"minLength":1,"minItems":1,"minProperties":1,"minimum":1}"#,
    r#"{"type":["array","object","string"],"minItems":1,"minProperties":1}"#,
    // A leading `type` that fails for a type whose ops are still checked.
    r#"{"type":"string","maxItems":1}"#,
    r#"{"type":"integer","minLength":1}"#,
    r#"{"type":"null","minimum":5}"#,
    r#"{"type":["boolean","string"],"maxProperties":0}"#,
    // Two ops for some type.
    r#"{"type":"string","enum":["a","bb"],"minLength":2}"#,
    r#"{"enum":[1,"a"],"const":1}"#,
    r#"{"type":"integer","minimum":0,"enum":[0,1,5]}"#,
    r#"{"pattern":"^a","minLength":2}"#,
    r#"{"enum":["a",[1]],"maxItems":0}"#,
];

/// Values of every type for the scalars.
const VALUES: &[&str] = &[
    "null",
    "true",
    "false",
    "0",
    "1",
    "2",
    "5",
    "1.5",
    "2.0",
    "-0.0",
    "2147483648",
    "1e400",
    r#""""#,
    r#""a""#,
    r#""ab""#,
    r#""bb""#,
    r#""b""#,
    r#""ba""#,
    r#""aé""#,
    r#""é""#,
    "[]",
    "[1]",
    "[1,1]",
    "[1,2,3]",
    "{}",
    r#"{"x":1}"#,
    r#"{"x":1,"y":2}"#,
];

/// The positions of a subschema `s`; with `D` its definition by `$ref`.
fn positions(s: &str) -> Vec<String> {
    let d = |x: &str| format!(r##"{{{x},"$defs":{{"s":{s},"r":{{"$ref":"#/$defs/s"}}}}}}"##);
    vec![
        s.to_string(),
        format!(r#"{{"properties":{{"a":{s}}}}}"#),
        format!(
            r#"{{"properties":{{"a":{s},"b":{s}}},"required":["b"],"additionalProperties":false}}"#
        ),
        format!(r#"{{"additionalProperties":{s}}}"#),
        d(
            r##""properties":{"a":{"$ref":"#/$defs/s"},"b":{"$ref":"#/$defs/r"}},"additionalProperties":{"$ref":"#/$defs/s"}"##,
        ),
        d(
            r##""type":"object","properties":{"n":{"type":"integer"},"a":{"$ref":"#/$defs/s"}},"required":["n"]"##,
        ),
        format!(r#"{{"properties":{{"a":{s}}},"patternProperties":{{"^[ab]":{s}}}}}"#),
        format!(r#"{{"items":{s}}}"#),
        format!(r#"{{"prefixItems":[{s},true],"items":{s}}}"#),
        format!(r#"{{"contains":{s},"minContains":2}}"#),
        format!(r#"{{"anyOf":[{s},{{"type":"boolean"}}]}}"#),
        format!(r#"{{"oneOf":[{s},{{"type":"string"}}]}}"#),
        format!(r#"{{"allOf":[{s},{{"title":"t"}}]}}"#),
        format!(r#"{{"not":{s}}}"#),
        format!(r#"{{"if":{s},"then":{{"type":"number"}},"else":{{"type":"string"}}}}"#),
        format!(r#"{{"if":{{"type":"string"}},"then":{s},"else":{s}}}"#),
        d(r##""$ref":"#/$defs/r""##),
        d(r##""$ref":"#/$defs/s","title":"t""##),
        format!(r#"{{"propertyNames":{s}}}"#),
        format!(r#"{{"dependentSchemas":{{"a":{{"properties":{{"b":{s}}}}}}}}}"#),
        format!(r#"{{"properties":{{"a":{s}}},"unevaluatedProperties":{s}}}"#),
        format!(r#"{{"items":{s},"unevaluatedItems":false}}"#),
    ]
}

/// Instances that put each value where `positions` looks.
fn placed(values: &[&str]) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for (i, x) in values.iter().enumerate() {
        let y = values[(i * 7 + 3) % values.len()];
        v.push(x.to_string());
        v.push(format!(r#"{{"a":{x}}}"#));
        v.push(format!(r#"{{"a":{x},"b":{y},"c":{x}}}"#));
        v.push(format!(r#"{{"b":{x},"n":1,"a":{y}}}"#));
        v.push(format!(r#"{{"{i}":{x}}}"#));
        v.push(format!("[{x}]"));
        v.push(format!("[{x},{y},{x}]"));
    }
    v.push(r#"{"aa":1,"ab":"s","b":[]}"#.to_string());
    v
}

/// Numeric bounds under every lead, in every position.
fn numbers(t: &mut Tally) {
    let ii = placed(NUMBERS);
    for (i, b) in BOUNDS.iter().enumerate() {
        for (j, lead) in LEADS.iter().enumerate() {
            let s = match lead {
                None => format!("{{{b}}}"),
                Some(l) => format!(r#"{{"type":{l},{b}}}"#),
            };
            for (k, x) in positions(&s).iter().enumerate() {
                if k == 0 || (i + j + k) % 4 == 0 {
                    check(t, &[("https://jsc.invalid/s.json", x)], &ii);
                }
            }
        }
    }
}

/// Each numeric subschema at the root against every number, plainly.
fn numbers_root(t: &mut Tally) {
    let ii: Vec<String> = NUMBERS.iter().map(|s| s.to_string()).collect();
    for b in BOUNDS {
        for lead in LEADS {
            for extra in ["", r#","enum":[1,2,2147483647,2.5,1e400]"#, r#","const":2"#] {
                let s = match lead {
                    None => format!("{{{b}{extra}}}"),
                    Some(l) => format!(r#"{{"type":{l},{b}{extra}}}"#),
                };
                check(t, &[("https://jsc.invalid/s.json", &s)], &ii);
            }
        }
    }
}

/// Subschemas of assertions alone in every position.
fn scalars(t: &mut Tally) {
    let ii = placed(VALUES);
    for (i, s) in SCALARS.iter().enumerate() {
        for (k, x) in positions(s).iter().enumerate() {
            if k < 8 || (i + k) % 3 == 0 {
                check(t, &[("https://jsc.invalid/s.json", x)], &ii);
            }
        }
    }
}

/// Drafts 2019-09 and 7, and a program with a dynamic scope.
fn drafts(t: &mut Tally) {
    let ii = placed(VALUES);
    let nn = placed(NUMBERS);
    let subs: Vec<String> = SCALARS
        .iter()
        .map(|s| s.to_string())
        .chain(
            BOUNDS
                .iter()
                .step_by(3)
                .map(|b| format!(r#"{{"type":"integer",{b}}}"#)),
        )
        .collect();
    for (i, s) in subs.iter().enumerate() {
        let instances = if i < SCALARS.len() { &ii } else { &nn };
        for x in [
            format!(
                r##"{{"$schema":"https://json-schema.org/draft/2019-09/schema","properties":{{"a":{s},"b":{{"$ref":"#/$defs/s"}}}},"items":{s},"$defs":{{"s":{s}}}}}"##
            ),
            format!(
                r##"{{"$schema":"http://json-schema.org/draft-07/schema#","properties":{{"a":{s},"b":{{"$ref":"#/definitions/s"}}}},"items":[{s}],"additionalItems":{s},"definitions":{{"s":{s}}}}}"##
            ),
            format!(
                r##"{{"$schema":"http://json-schema.org/draft-07/schema#","allOf":[{s}],"dependencies":{{"a":{s}}}}}"##
            ),
            format!(
                r##"{{"$dynamicAnchor":"n","properties":{{"a":{s},"z":{{"$dynamicRef":"#n"}}}},"items":{s}}}"##
            ),
            format!(
                r##"{{"$schema":"https://json-schema.org/draft/2019-09/schema","$recursiveAnchor":true,"properties":{{"a":{s},"z":{{"$recursiveRef":"#"}}}}}}"##
            ),
        ] {
            check(t, &[("https://jsc.invalid/s.json", &x)], instances);
        }
    }
}

pub fn cases62(t: &mut Tally) {
    group(t, "r62 numbers at the root", numbers_root);
    group(t, "r62 numbers in every position", numbers);
    group(
        t,
        "r62 subschemas of assertions alone in every position",
        scalars,
    );
    group(t, "r62 drafts and a dynamic scope", drafts);
}

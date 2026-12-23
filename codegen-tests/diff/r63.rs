//! Round 63's hand-written cases: what form e
//! changes beside round 62's form d. The verdict's `object_quick` is
//! written into `op`, so its choice between the plain pass and the general
//! ones is made there; a dispatch's test of a branch's types tells an
//! integer by its value (`ruled_out` for `anyOf` and `oneOf`, `next_kept`
//! for the reporting evaluator's `allOf` of `if`s; the verdict's
//! `next_held` reads the instance's type bits). These cases give
//! dispatched `anyOf`, `oneOf` and `allOf`s of `if`s whose branches are
//! typed by every kind of `type` (integer, number, integer or null, ...)
//! or told by a tag, against numbers of every form and values of every
//! type, at the root, as members of objects of every kind of spec (plain,
//! with `required`, with patterns, with `additionalProperties` or
//! `unevaluatedProperties`, nested), as items and behind `$ref`s.

use super::r53::group;
use super::{Tally, check};

/// Numbers of every form, and a value of each other type.
const VALUES: &[&str] = &[
    "0",
    "-0",
    "1",
    "3",
    "7",
    "-7",
    "2147483648",
    "9223372036854775807",
    "9223372036854775808",
    "-9223372036854775809",
    "1.0",
    "7.0",
    "2.5",
    "-0.0",
    "1e2",
    "1e400",
    "1e-400",
    "1.0000000000000000000001",
    "12345678901234567890123",
    "null",
    "true",
    r#""""#,
    r#""ab""#,
    r#""abc""#,
    "[]",
    "[1,2]",
    "{}",
    r#"{"kind":"a"}"#,
    r#"{"kind":"a","x":1}"#,
    r#"{"kind":"b","y":"s"}"#,
    r#"{"kind":"c","x":2.5}"#,
    r#"{"kind":1}"#,
];

/// Dispatched applicators: branches typed by every kind of `type`, or
/// told by a tag.
const DISPATCHED: &[&str] = &[
    r#"{"anyOf":[{"type":"integer","minimum":5},{"type":"string","minLength":3}]}"#,
    r#"{"anyOf":[{"type":"integer","maximum":2},{"type":"number","minimum":3},{"type":"null"}]}"#,
    r#"{"oneOf":[{"type":"integer"},{"type":"number","maximum":2}]}"#,
    r#"{"oneOf":[{"type":["integer","null"],"maximum":5},{"type":"string"},{"type":"array","maxItems":1}]}"#,
    r#"{"anyOf":[{"type":["integer","string"],"minimum":1,"minLength":3},{"type":"object","required":["x"]}]}"#,
    r#"{"oneOf":[{"type":"object","properties":{"kind":{"const":"a"}},"required":["kind","x"]},{"type":"object","properties":{"kind":{"const":"b"}},"required":["kind","y"]},{"type":"integer","multipleOf":7}]}"#,
    r#"{"anyOf":[{"properties":{"kind":{"const":"a"},"x":{"type":"integer"}},"required":["kind"]},{"properties":{"kind":{"const":"c"},"x":{"type":"number"}},"required":["kind"]},{"type":"integer"}]}"#,
    r#"{"allOf":[{"if":{"type":"integer"},"then":{"minimum":5}},{"if":{"type":"string"},"then":{"minLength":3}},{"if":{"type":"number"},"then":{"maximum":3}}]}"#,
    r#"{"allOf":[{"if":{"type":["integer","null"]},"then":{"const":1}},{"if":{"type":"object"},"then":{"required":["x"]}},{"if":{"type":"integer"},"then":{"multipleOf":7}}]}"#,
    r#"{"allOf":[{"if":{"type":"integer"},"then":{"maximum":2}},{"if":{"type":"integer"},"then":{"minimum":-1}},{"type":"number"}]}"#,
    r#"{"allOf":[{"if":{"properties":{"kind":{"const":"a"}},"required":["kind"]},"then":{"required":["x"],"properties":{"x":{"type":"integer"}}}},{"if":{"properties":{"kind":{"const":"b"}},"required":["kind"]},"then":{"required":["y"]}},{"if":{"properties":{"kind":{"const":"c"}},"required":["kind"]},"then":{"properties":{"x":{"type":"integer"}}}}]}"#,
    r#"{"allOf":[{"if":{"type":"integer","minimum":3},"then":{"maximum":5}},{"if":{"type":"integer","maximum":0},"then":{"multipleOf":2}}]}"#,
    // An `allOf` is dispatched only where one `if` at least tests a tag;
    // entries whose `if` tests the type alone are passed over by it too,
    // where the `if` is more than its `type` (a lone `type` is a leaf,
    // tested inline, with no dispatch of its own). Both kinds, below and
    // with a lone `type`.
    r#"{"allOf":[{"if":{"properties":{"kind":{"const":"a"}},"required":["kind"]},"then":{"required":["x"]}},{"if":{"type":"integer","minimum":1},"then":{"minimum":5}},{"if":{"type":["integer","null"],"maximum":10},"then":{"maximum":3}},{"if":{"type":"number","minimum":0},"then":{"multipleOf":2}}]}"#,
    r#"{"allOf":[{"if":{"properties":{"kind":{"const":"b"}},"required":["kind"]},"then":{"required":["y"]}},{"if":{"properties":{"kind":{"const":"c"}},"required":["kind"]},"then":{"properties":{"x":{"type":"integer"}}}},{"if":{"type":"integer","multipleOf":2},"then":{"multipleOf":7}},{"if":{"type":["integer","string"],"minLength":1},"then":{"minLength":3,"maximum":2}}]}"#,
    r#"{"allOf":[{"if":{"type":"integer","minimum":-5},"then":{"maximum":2}},{"if":{"properties":{"kind":{"const":"a"}},"required":["kind"]},"then":{"properties":{"x":{"type":"string"}}}},{"if":{"type":"integer","maximum":100},"then":{"minimum":0}}]}"#,
    r#"{"allOf":[{"if":{"properties":{"kind":{"const":"a"}},"required":["kind"]},"then":{"required":["x"]}},{"if":{"type":"integer"},"then":{"minimum":5}},{"if":{"type":["integer","null"]},"then":{"maximum":3}},{"if":{"type":"number"},"then":{"multipleOf":2}}]}"#,
];

/// A schema in the positions round 63 touches: the root, members of
/// objects of every kind of spec, items, behind `$ref`s, nested.
fn positions(s: &str) -> Vec<String> {
    vec![
        s.to_string(),
        format!(r#"{{"properties":{{"a":{s},"b":{{"type":"integer"}}}}}}"#),
        format!(r#"{{"properties":{{"a":{s}}},"required":["a"]}}"#),
        format!(r#"{{"properties":{{"a":{s}}},"patternProperties":{{"^z":{s}}}}}"#),
        format!(r#"{{"properties":{{"a":{s}}},"additionalProperties":false}}"#),
        format!(r#"{{"properties":{{"a":{s}}},"additionalProperties":{s}}}"#),
        format!(r#"{{"properties":{{"a":{s}}},"unevaluatedProperties":false}}"#),
        format!(
            r#"{{"properties":{{"o":{{"properties":{{"a":{s},"o":{{"properties":{{"a":{s}}}}}}}}}}}}}"#
        ),
        format!(r#"{{"items":{s}}}"#),
        format!(
            r##"{{"$defs":{{"s":{s}}},"properties":{{"a":{{"$ref":"#/$defs/s"}}}},"items":{{"$ref":"#/$defs/s"}}}}"##
        ),
        format!(r#"{{"anyOf":[{{"properties":{{"a":{s}}}}},{{"type":"string"}}]}}"#),
    ]
}

/// Each value placed where the positions read it.
fn placed() -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for (i, x) in VALUES.iter().enumerate() {
        let y = VALUES[(i * 7 + 3) % VALUES.len()];
        v.push(x.to_string());
        v.push(format!(r#"{{"a":{x}}}"#));
        v.push(format!(r#"{{"a":{x},"b":1}}"#));
        v.push(format!(r#"{{"a":{x},"b":{y},"z1":{y}}}"#));
        v.push(format!(r#"{{"z2":{x},"a":{y}}}"#));
        v.push(format!(r#"{{"o":{{"a":{x},"o":{{"a":{y}}}}}}}"#));
        v.push(format!("[{x},{y}]"));
    }
    v.push("{}".to_string());
    v
}

/// The dispatched applicators in every position.
fn dispatched(t: &mut Tally) {
    let ii = placed();
    for s in DISPATCHED {
        for x in positions(s) {
            check(t, &[("https://jsc.invalid/s.json", &x)], &ii);
        }
    }
}

/// The same in drafts 2019-09 and 7 (draft 7 has no `$defs` or
/// `unevaluatedProperties`: those positions are left out there).
fn drafts(t: &mut Tally) {
    let ii = placed();
    for s in DISPATCHED {
        for x in [
            format!(
                r##"{{"$schema":"https://json-schema.org/draft/2019-09/schema","properties":{{"a":{s}}},"items":{s}}}"##
            ),
            format!(
                r##"{{"$schema":"http://json-schema.org/draft-07/schema#","properties":{{"a":{s}}},"additionalProperties":{s}}}"##
            ),
        ] {
            check(t, &[("https://jsc.invalid/s.json", &x)], &ii);
        }
    }
}

pub fn cases63(t: &mut Tally) {
    group(
        t,
        "r63 dispatched applicators in every position",
        dispatched,
    );
    group(t, "r63 drafts", drafts);
}

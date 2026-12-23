//! Round 64's hand-written cases: what form c
//! changes. A schema object that runs one op at most for an instance of
//! any type, whose op for an object is the member keywords of a spec with
//! an evaluator's plain pass and which runs no op for an instance of any
//! other type, is marked when the program is built (`Sub::obj`, `Sub::oi`,
//! with `required`'s count for the verdict); `framed` (with no record of
//! evaluated members) then goes to `object_frame`, which takes an object
//! (in the reporting evaluator, not while `format` annotations are kept or
//! errors muted) straight into the plain pass at the depth the frame
//! gives, the verdict with `required`'s length test first, and anything
//! else to `one`. These cases give such schema objects (with and without
//! a leading `type`, with `required` or without, wide and narrow, nested,
//! with `format` in their members) and their near misses (a second op for
//! objects, an op for another type, specs without the plain pass) at the
//! root, as members of objects of every kind of spec, as items (alone,
//! behind a `$ref`, beside other keywords), behind `$ref`s, in
//! applicators, and under `unevaluatedProperties` (a record of evaluated
//! members), against objects of every size and other values, in every
//! mode (the verdict, every error or the first, with `format` annotations
//! or without).

use super::r53::group;
use super::{Tally, check};

/// Schema objects `object_frame` takes, and near misses it must not.
const SCHEMAS: &[&str] = &[
    // Taken: the member keywords alone, every other type holds.
    r#"{"properties":{"x":{"type":"integer"},"y":{"type":"string"}}}"#,
    r#"{"properties":{"x":{"minimum":2},"o":{"properties":{"x":{"type":"string"}}}}}"#,
    r#"{"properties":{"x":true,"y":false}}"#,
    r#"{"additionalProperties":{"type":"integer"}}"#,
    r#"{"properties":{"x":{"type":"integer"}},"additionalProperties":false}"#,
    r#"{"properties":{"x":{"type":"integer"}},"additionalProperties":{"type":"object","properties":{"x":{"type":"string"}}}}"#,
    r#"{"properties":{"x":{"type":"array","items":{"type":"object","required":["x"]}}}}"#,
    // Taken: a leading `type` (an object only, or with others that hold).
    r#"{"type":"object","properties":{"x":{"type":"integer"}}}"#,
    r#"{"type":["object","null"],"properties":{"x":{"maximum":3}}}"#,
    r#"{"type":["object","string","integer"],"properties":{"x":{"type":"object","properties":{"x":{"type":"integer"}}}}}"#,
    // Taken: `required` (its length test first) with members.
    r#"{"type":"object","required":["x"],"properties":{"x":{"type":"integer"}}}"#,
    r#"{"required":["x","y"],"properties":{"x":{"type":"integer"},"y":{}}}"#,
    r#"{"type":"object","required":["x","y","x"],"properties":{"x":{},"y":{"type":"string"},"o":{"type":"object","required":["x"]}}}"#,
    r#"{"required":["x"],"properties":{"x":{"type":"object","required":["y"],"properties":{"y":{"minimum":1}}}},"additionalProperties":false}"#,
    r#"{"required":["x"]}"#,
    r#"{"type":"object","required":["o"],"properties":{"o":{"properties":{"x":{"type":"integer"}}},"a":{"type":"array","items":{"properties":{"x":{"type":"string"}}}}}}"#,
    // Taken: `format` in the members (an annotation the plain pass does not
    // keep, so not taken while annotations are kept).
    r#"{"properties":{"x":{"type":"string","format":"email"},"y":{"format":"date"}}}"#,
    r#"{"type":"object","required":["x"],"properties":{"x":{"format":"uri"},"o":{"properties":{"x":{"format":"date"}}}}}"#,
    r#"{"additionalProperties":{"type":"string","format":"ipv4"}}"#,
    // Near misses: a second op for objects.
    r#"{"properties":{"x":{"type":"integer"}},"minProperties":2}"#,
    r#"{"type":"object","properties":{"x":{"type":"integer"}},"maxProperties":1}"#,
    r#"{"required":["x"],"properties":{"x":{}},"not":{"required":["y"]}}"#,
    // Near misses: an op for another type.
    r#"{"properties":{"x":{"type":"integer"}},"items":{"type":"integer"}}"#,
    r#"{"properties":{"x":{"type":"integer"}},"minLength":2}"#,
    r#"{"type":["object","number"],"properties":{"x":{}},"minimum":3}"#,
    r#"{"required":["x"],"maxItems":1}"#,
    // Near misses: specs without the verdict's plain pass.
    r#"{"required":["x"],"patternProperties":{"^z":{"type":"integer"}},"properties":{"x":{}}}"#,
    r#"{"properties":{"x":{}},"patternProperties":{"^z":{"type":"integer"}}}"#,
    r#"{"properties":{"x":{}},"dependentRequired":{"x":["y"]}}"#,
    r#"{"properties":{"x":{}},"dependentSchemas":{"x":{"required":["y"]}}}"#,
    r#"{"properties":{"x":{}},"propertyNames":{"maxLength":1}}"#,
];

/// More than 64 names, with and without `required` (whose slots then do not
/// fit in a word, so the plain pass is not taken).
fn wide(required: bool) -> String {
    let props: Vec<String> = (0..70)
        .map(|i| format!(r#""p{i}":{{"type":"integer"}}"#))
        .collect();
    let req = if required {
        r#","required":["p0","p69"]"#
    } else {
        ""
    };
    format!(
        r#"{{"type":"object","properties":{{{}}}{req}}}"#,
        props.join(",")
    )
}

/// Every schema, the wide ones included.
fn schemas() -> Vec<String> {
    let mut v: Vec<String> = SCHEMAS.iter().map(|s| s.to_string()).collect();
    v.push(wide(false));
    v.push(wide(true));
    v
}

/// A schema in the positions `object_frame` is entered from (`framed`, by
/// `eval`; `items_all`) and the ones it is not (with a record of evaluated
/// members, under `unevaluatedProperties`).
fn positions(s: &str) -> Vec<String> {
    vec![
        s.to_string(),
        format!(r#"{{"properties":{{"a":{s},"b":{{"type":"integer"}}}}}}"#),
        format!(r#"{{"type":"object","properties":{{"a":{s}}},"required":["a"]}}"#),
        format!(r#"{{"properties":{{"a":{s}}},"patternProperties":{{"^z":{s}}}}}"#),
        format!(r#"{{"properties":{{"a":{s}}},"additionalProperties":{s}}}"#),
        format!(r#"{{"properties":{{"a":{s}}},"unevaluatedProperties":false}}"#),
        format!(r#"{{"allOf":[{s}],"unevaluatedProperties":false}}"#),
        format!(
            r#"{{"allOf":[{s},{{"properties":{{"z1":true}}}}],"unevaluatedProperties":{{"type":"integer"}}}}"#
        ),
        format!(r#"{{"items":{s}}}"#),
        format!(r#"{{"type":"array","items":{s}}}"#),
        format!(r#"{{"items":{s},"minItems":1}}"#),
        format!(r#"{{"prefixItems":[{s}],"items":{s}}}"#),
        format!(r#"{{"items":{s},"unevaluatedItems":false}}"#),
        format!(
            r##"{{"$defs":{{"s":{s}}},"properties":{{"a":{{"$ref":"#/$defs/s"}}}},"items":{{"$ref":"#/$defs/s"}}}}"##
        ),
        format!(
            r##"{{"$defs":{{"s":{s},"r":{{"$ref":"#/$defs/s"}}}},"items":{{"$ref":"#/$defs/r"}},"properties":{{"a":{{"$ref":"#/$defs/r"}}}}}}"##
        ),
        format!(r#"{{"anyOf":[{s},{{"type":"string"}}]}}"#),
        format!(r#"{{"oneOf":[{s},{{"type":"array"}}]}}"#),
        format!(r#"{{"not":{s}}}"#),
        format!(r#"{{"if":{s},"then":{{"required":["x"]}},"else":{{"type":"array"}}}}"#),
        format!(r#"{{"properties":{{"a":{{"properties":{{"a":{s}}}}}}}}}"#),
        format!(r#"{{"contains":{s}}}"#),
    ]
}

/// Objects of every size the schemas read (none, fewer members than
/// `required` names, exactly as many, more; members missing, of the wrong
/// type, nested), and a value of each other type.
const VALUES: &[&str] = &[
    "{}",
    r#"{"x":1}"#,
    r#"{"x":"s"}"#,
    r#"{"y":"s"}"#,
    r#"{"x":1,"y":"s"}"#,
    r#"{"x":1,"y":2}"#,
    r#"{"y":"s","x":1}"#,
    r#"{"x":3,"y":"s","z1":4}"#,
    r#"{"x":1,"z1":"no"}"#,
    r#"{"x":1,"y":"s","o":{"x":1}}"#,
    r#"{"x":1,"y":"s","o":{"y":1}}"#,
    r#"{"x":{"y":2},"y":"s"}"#,
    r#"{"x":{"y":0}}"#,
    r#"{"x":{"x":1}}"#,
    r#"{"x":{"x":"s"}}"#,
    r#"{"o":{"x":1},"a":[{"x":"s"},{"x":"t"}]}"#,
    r#"{"o":{"x":"s"},"a":[{"x":"s"},{"x":1}]}"#,
    r#"{"x":[{"x":1},{"y":1}]}"#,
    r#"{"x":[{"x":1},{"x":2}]}"#,
    r#"{"p0":1,"p69":2}"#,
    r#"{"p0":1,"p69":"s"}"#,
    r#"{"p0":1}"#,
    r#"{"x":1,"x2":1,"x3":1}"#,
    "null",
    "true",
    "0",
    "7",
    "2.5",
    r#""""#,
    r#""ab""#,
    "[]",
    "[1]",
];

/// Each value placed where the positions read it: whole, as a member, as
/// items, and nested.
fn placed() -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for (i, x) in VALUES.iter().enumerate() {
        let y = VALUES[(i * 7 + 3) % VALUES.len()];
        v.push(x.to_string());
        v.push(format!(r#"{{"a":{x}}}"#));
        v.push(format!(r#"{{"a":{x},"b":1}}"#));
        v.push(format!(r#"{{"a":{x},"b":{y},"z1":{y}}}"#));
        v.push(format!(r#"{{"a":{{"a":{x}}}}}"#));
        v.push(format!("[{x}]"));
        v.push(format!("[{x},{y}]"));
        v.push(format!("[{y},{x},{x}]"));
    }
    v.push("{}".to_string());
    v
}

/// The schemas in every position.
fn every_position(t: &mut Tally) {
    let ii = placed();
    for s in schemas() {
        for x in positions(&s) {
            check(t, &[("https://jsc.invalid/s.json", &x)], &ii);
        }
    }
}

/// The same in drafts 2019-09 and 7 (draft 7 has no `$defs`,
/// `prefixItems`, `unevaluated*` or `dependentRequired`: the positions
/// here are the ones it reads, and a keyword it does not know is
/// ignored).
fn drafts(t: &mut Tally) {
    let ii = placed();
    for s in schemas() {
        for x in [
            format!(
                r##"{{"$schema":"https://json-schema.org/draft/2019-09/schema","properties":{{"a":{s}}},"items":{s}}}"##
            ),
            format!(
                r##"{{"$schema":"https://json-schema.org/draft/2019-09/schema","allOf":[{s}],"unevaluatedProperties":false}}"##
            ),
            format!(
                r##"{{"$schema":"http://json-schema.org/draft-07/schema#","properties":{{"a":{s}}},"additionalProperties":{s}}}"##
            ),
            format!(
                r##"{{"$schema":"http://json-schema.org/draft-07/schema#","definitions":{{"s":{s}}},"items":{{"$ref":"#/definitions/s"}}}}"##
            ),
        ] {
            check(t, &[("https://jsc.invalid/s.json", &x)], &ii);
        }
    }
}

/// Schema objects that `object_frame` takes, chained to the depth bound:
/// a member's subschema and an item's, each the next (by a `$ref` alone,
/// or directly), against instances nested to every depth about the bound.
fn deep(t: &mut Tally) {
    // A level: an object whose member `a` is the next level (`O`: the
    // member keywords alone; `Q`: with `type` and `required`), or an array
    // whose items are (`I`), by a `$ref` alone.
    let level = |c: u8, next: &str| match c {
        b'O' => format!(r#"{{"properties":{{"a":{{"$ref":"{next}"}}}}}}"#),
        b'Q' => format!(
            r#"{{"type":"object","required":["a"],"properties":{{"a":{{"$ref":"{next}"}}}}}}"#
        ),
        _ => format!(r#"{{"items":{{"$ref":"{next}"}}}}"#),
    };
    for pat in [&b"O"[..], b"Q", b"OI", b"QI"] {
        // Each level takes two of the bound: its frame and the `$ref`.
        let center = 4096 / 2;
        for len in (center - 6..center + 6).chain([1, 2, 5]) {
            let mut defs: Vec<String> = (0..len)
                .map(|i| {
                    format!(
                        r#""c{i}":{}"#,
                        level(pat[i % pat.len()], &format!("#/$defs/c{}", i + 1))
                    )
                })
                .collect();
            defs.push(format!(r#""c{len}":{{"type":"object","required":["x"],"properties":{{"x":{{"type":"integer"}}}}}}"#));
            let s = format!(
                r##"{{"$ref":"#/$defs/c0","$defs":{{{}}}}}"##,
                defs.join(",")
            );
            // Instances nested as deep as the levels go, with every end.
            let nest = |n: usize, inner: &str| {
                let (mut open, mut close) = (String::new(), String::new());
                for i in 0..n {
                    if pat[i % pat.len()] == b'I' {
                        open.push('[');
                        close.insert(0, ']');
                    } else {
                        open.push_str(r#"{"a":"#);
                        close.insert(0, '}');
                    }
                }
                format!("{open}{inner}{close}")
            };
            let ii: Vec<String> = [r#"{"x":1}"#, r#"{"x":"s"}"#, "{}", "1", "[]"]
                .iter()
                .flat_map(|e| {
                    [
                        nest(len, e),
                        nest(len.saturating_sub(1), e),
                        nest(len + 1, e),
                    ]
                })
                .collect();
            check(t, &[("https://jsc.invalid/s.json", &s)], &ii);
        }
    }
}

pub fn cases64(t: &mut Tally) {
    group(t, "r64 object frames in every position", every_position);
    group(t, "r64 drafts", drafts);
    group(t, "r64 object frames to the depth bound", deep);
}

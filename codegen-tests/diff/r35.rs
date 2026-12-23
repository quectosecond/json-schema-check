//! Round 35's hand-written cases: what form c
//! changes over round 34's form b. The reporting frame without a leading
//! `type` (and with one that fails) chooses its section by master's match;
//! `scalar_kept`'s check says what it found of the op that fails, and
//! `scalar_report` reports a failing `pattern` whose string's lengths hold
//! and a pair of equal items from it, runs any other failing op again, and
//! enters its loop only if an op follows the failing one. Round 34's
//! placements run these paths; these add frames without a leading `type`
//! on every type, arrays long enough for `uniqueItems`' hashed search, and
//! strings whose lengths and pattern fail apart and together.

use super::{Tally, check};

/// Instances of every type; strings about the lengths and patterns below;
/// arrays of more than sixteen items (the hashed search for equal items),
/// with and without a pair of equal items.
fn insts() -> Vec<String> {
    let mut v: Vec<String> = [
        "null",
        "true",
        "false",
        "0",
        "1",
        "2.5",
        "-3",
        "1e400",
        "\"\"",
        "\"a\"",
        "\"b\"",
        "\"ab\"",
        "\"ba\"",
        "\"abc\"",
        "\"bcd\"",
        "\"abcdef\"",
        "\"\\u00e9\\u00e9\"",
        "[]",
        "[1]",
        "[1,1]",
        "[1,\"a\",[1],{\"a\":1}]",
        "{}",
        "{\"a\":1}",
        "{\"a\":\"x\",\"b\":[1,1]}",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let long = |dup: Option<(usize, usize)>, obj: bool| {
        let items: Vec<String> = (0..20)
            .map(|k| {
                let k = match dup {
                    Some((i, j)) if k == j => i,
                    _ => k,
                };
                if obj {
                    format!("{{\"k\":{k},\"v\":[{k}]}}")
                } else {
                    format!("{k}")
                }
            })
            .collect();
        format!("[{}]", items.join(","))
    };
    for obj in [false, true] {
        v.push(long(None, obj));
        v.push(long(Some((3, 17)), obj));
        v.push(long(Some((0, 19)), obj));
        v.push(long(Some((18, 19)), obj));
    }
    v.push("[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,1.0]".to_string());
    v
}

/// Subschemas of assertions alone: a dear op failing first, last and
/// between others, alone in its section and with ops after it in both.
const SCALARS: &[&str] = &[
    r#"{"pattern":"^a"}"#,
    r#"{"type":"string","pattern":"^a"}"#,
    r#"{"type":"string","minLength":2,"pattern":"^a"}"#,
    r#"{"type":"string","maxLength":2,"minLength":1,"pattern":"b$"}"#,
    r#"{"type":["string","array"],"pattern":"^a","uniqueItems":true}"#,
    r#"{"uniqueItems":true}"#,
    r#"{"type":"array","uniqueItems":true}"#,
    r#"{"type":"array","uniqueItems":true,"maxItems":3,"minItems":1}"#,
    r#"{"enum":[1,"a",[1,1]],"uniqueItems":true,"pattern":"^b","maxLength":1}"#,
    r#"{"const":"ab","pattern":"^a","minLength":3}"#,
    r#"{"type":"string","pattern":"^(a|b)c","maxLength":5,"minLength":3,"enum":["abc","bcd"]}"#,
];

/// Frames (schema objects) without a leading `type`, or with one that
/// fails, and ops in every section.
const FRAMES: &[&str] = &[
    r#"{"minimum":3,"maxLength":1,"minItems":2,"required":["a"],"properties":{"a":{"type":"string"}}}"#,
    r#"{"enum":[null,true,1,"a",[1],{"a":1}],"items":{"type":"string","pattern":"^a"},"properties":{"a":{"minimum":5}}}"#,
    r#"{"not":{"type":"null"},"pattern":"b","uniqueItems":true,"maxProperties":1}"#,
    r#"{"const":"ab","minLength":3,"items":false,"properties":{"a":{"type":"integer"}}}"#,
    r#"{"anyOf":[{"type":"integer"},{"type":"string"}],"maximum":1,"maxLength":1,"items":{"pattern":"^a"}}"#,
    r#"{"properties":{"a":{"pattern":"^a","minLength":2}},"items":{"uniqueItems":true},"minimum":0}"#,
    r#"{"type":"null","minimum":2,"pattern":"^a","properties":{"a":false}}"#,
    r#"{"type":["boolean","integer"],"maxLength":0,"uniqueItems":true,"required":["b"]}"#,
];

fn group(t: &mut Tally, label: &str, f: impl FnOnce(&mut Tally)) {
    let save = std::mem::replace(&mut t.label, label.to_string());
    f(t);
    t.label = save;
}

/// Each subschema bare, as a member's and an item's subschema, under a
/// `$ref`, beside a frame's ops and inside `allOf`, `anyOf` and `not`.
fn placements(sc: &str) -> Vec<(String, Vec<String>)> {
    let bare = insts();
    let wrap = |w: &str| -> Vec<String> { bare.iter().map(|i| w.replace("{}", i)).collect() };
    let xi: Vec<String> = [wrap(r#"{"x":{}}"#), wrap("[{}]"), wrap("[{},{}]")].concat();
    vec![
        (sc.to_string(), bare.clone()),
        (
            format!(r#"{{"properties":{{"x":{sc}}},"items":{sc}}}"#),
            xi.clone(),
        ),
        (
            format!(
                r##"{{"properties":{{"x":{{"$ref":"#/$defs/t"}}}},"items":{{"$ref":"#/$defs/t"}},"$defs":{{"t":{sc}}}}}"##
            ),
            xi.clone(),
        ),
        (
            format!(r#"{{"allOf":[{sc},{{"minProperties":1}}],"minLength":1}}"#),
            bare.clone(),
        ),
        (
            format!(r#"{{"anyOf":[{sc},{{"const":"zz"}}]}}"#),
            bare.clone(),
        ),
        (format!(r#"{{"not":{{"not":{sc}}}}}"#), bare.clone()),
        (
            format!(r#"{{"properties":{{"x":{{"properties":{{"y":{sc}}},"items":{sc}}}}}}}"#),
            wrap(r#"{"x":{"y":{}}}"#),
        ),
        (
            format!(
                r#"{{"$schema":"http://json-schema.org/draft-07/schema#","items":{sc},"properties":{{"x":{sc}}}}}"#
            ),
            xi,
        ),
    ]
}

fn scalars(t: &mut Tally) {
    for sc in SCALARS {
        for (s, i) in placements(sc) {
            check(t, &[("https://jsc.invalid/s.json", &s)], &i);
        }
    }
}

fn frames(t: &mut Tally) {
    for f in FRAMES {
        for (s, i) in placements(f) {
            check(t, &[("https://jsc.invalid/s.json", &s)], &i);
        }
    }
}

pub fn cases35(t: &mut Tally) {
    group(t, "r35 scalars (dear ops failing x placement)", scalars);
    group(
        t,
        "r35 frames (no leading type, or a failing one, x placement)",
        frames,
    );
}

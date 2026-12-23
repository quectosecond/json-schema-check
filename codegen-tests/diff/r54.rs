//! Round 54's hand-written cases: what form n
//! changes over form k. The verdict's `allOf` with a dispatch reads the tag
//! once and decides each entry from it (`next_held`): an entry whose
//! condition is exact and not ruled out is evaluated as its `then`, one
//! level deeper, or passed over if it has none, where no annotation is
//! wanted, the program has no dynamic scope and the depth bound is far
//! enough; the instance's type is read once as type bits. These cases give
//! entries whose conditions test types (integers written as floats, big
//! and tiny numbers), entries without `then` or with `true` and `false`,
//! entries that cannot be passed over before, between and after them,
//! parents that collect annotations, and entries that are resources of
//! their own in a dynamic program, where skipping the entry's frame would
//! leave its resource out of the dynamic scope.

use super::check;
use super::r53::group;

fn insts() -> Vec<String> {
    [
        "null",
        "true",
        "false",
        "0",
        "-0",
        "1",
        "1.0",
        "1.5",
        "-3",
        "1e400",
        "-1e400",
        "12345678901234567890",
        "1e-400",
        "2.0000000000000000001",
        "\"a\"",
        "\"ab\"",
        "\"1\"",
        "[]",
        "[1]",
        "{}",
        "{\"t\":1}",
        "{\"t\":1.0}",
        "{\"t\":2}",
        "{\"t\":\"a\"}",
        "{\"t\":\"b\"}",
        "{\"t\":\"a\",\"x\":1}",
        "{\"t\":\"a\",\"x\":\"s\"}",
        "{\"t\":\"b\",\"x\":5}",
        "{\"x\":1}",
        "{\"x\":\"s\",\"u\":1}",
        "{\"t\":null}",
        "{\"t\":[1]}",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect()
}

/// An entry `if` on condition `c` with `then` `th` (none if empty).
fn e(c: &str, th: &str) -> String {
    if th.is_empty() {
        format!(r#"{{"if":{c}}}"#)
    } else {
        format!(r#"{{"if":{c},"then":{th}}}"#)
    }
}

fn tag(k: &str) -> String {
    format!(r#"{{"properties":{{"t":{{"const":{k}}}}}}}"#)
}

/// Lists of `allOf` entries: typed conditions, entries without `then`,
/// `true` and `false`, entries that are not passed over, in every order.
fn lists() -> Vec<Vec<String>> {
    let ti = |k: &str, ty: &str| format!(r#"{{"type":{ty},"properties":{{"t":{{"const":{k}}}}}}}"#);
    vec![
        // Types alone and tags, every type.
        vec![
            e(r#"{"type":"integer"}"#, r#"{"minimum":5}"#),
            e(r#"{"type":"number"}"#, r#"{"maximum":2}"#),
            e(r#"{"type":"null"}"#, "false"),
            e(r#"{"type":"boolean"}"#, r#"{"const":true}"#),
            e(r#"{"type":"array"}"#, r#"{"minItems":1}"#),
            e(r#"{"type":"string"}"#, r#"{"minLength":2}"#),
            e(&tag("\"a\""), r#"{"required":["x"]}"#),
            e(&tag("\"b\""), r#"{"properties":{"x":{"type":"string"}}}"#),
        ],
        // Exact conditions with a type.
        vec![
            e(&ti("1", r#""integer""#), r#"{"maximum":0}"#),
            e(&ti("1", r#"["object","integer"]"#), r#"{"required":["x"]}"#),
            e(
                &ti("\"a\"", r#""object""#),
                r#"{"properties":{"x":{"type":"integer"}}}"#,
            ),
            e(&ti("2", r#"["number","string"]"#), "false"),
            e(&ti("\"b\"", r#""string""#), r#"{"maxLength":1}"#),
        ],
        // Without `then`, `then` true and false.
        vec![e(&tag("\"a\""), ""), e(&tag("\"b\""), "")],
        vec![
            e(&tag("\"a\""), "true"),
            e(&tag("\"b\""), ""),
            e(&tag("1"), "false"),
            e(&tag("2"), "true"),
        ],
        vec![
            e(&tag("\"a\""), ""),
            e(&tag("\"b\""), "false"),
            e(&tag("\"c\""), ""),
        ],
        // Entries that are not passed over, first, between, last, and failing.
        vec![
            r#"{"required":["zz"]}"#.into(),
            e(&tag("\"a\""), r#"{"required":["x"]}"#),
            e(&tag("\"b\""), "false"),
        ],
        vec![
            e(&tag("\"a\""), r#"{"required":["x"]}"#),
            r#"{"minProperties":2}"#.into(),
            e(&tag("\"b\""), "false"),
            r#"{"maxProperties":1}"#.into(),
        ],
        vec![
            r#"{"type":"object"}"#.into(),
            e(&tag("\"a\""), "false"),
            e(&tag("1"), r#"{"required":["u"]}"#),
            r#"true"#.into(),
        ],
        // Exact with `required` of the tag, absent tags ruled out.
        vec![
            e(
                r#"{"properties":{"t":{"const":"a"}},"required":["t"]}"#,
                r#"{"required":["x"]}"#,
            ),
            e(
                r#"{"properties":{"t":{"enum":["b",1]}},"required":["t"]}"#,
                "false",
            ),
            e(&tag("2"), r#"{"required":["u"]}"#),
        ],
        // A near-exact condition among exact ones (evaluated, not decided).
        vec![
            e(&tag("\"a\""), r#"{"required":["x"]}"#),
            e(
                r#"{"properties":{"t":{"const":"b"}},"minProperties":2}"#,
                "false",
            ),
            e(&tag("1"), r#"{"properties":{"x":{"minimum":3}}}"#),
        ],
        // Exact conditions typed `integer`, whose `then` alone fails an
        // integer (added during the round: control 7, the integer's type
        // bits without INTEGER, went uncaught, every list above failing a
        // number through another entry).
        vec![
            e(&ti("1", r#""integer""#), r#"{"maximum":0}"#),
            e(&tag("\"a\""), r#"{"required":["x"]}"#),
        ],
        vec![
            e(&ti("1", r#"["object","integer"]"#), "false"),
            e(&tag("\"b\""), "false"),
        ],
    ]
}

fn all_ofs(t: &mut Tally) {
    let i = insts();
    for l in lists() {
        let all = format!(r#""allOf":[{}]"#, l.join(","));
        for s in [
            format!("{{{all}}}"),
            format!(r#"{{{all},"unevaluatedProperties":false}}"#),
            format!(r#"{{{all},"properties":{{"x":true}},"unevaluatedProperties":false}}"#),
            format!(r#"{{"properties":{{"o":{{{all}}}}},"items":{{{all}}}}}"#),
            format!(r#"{{"anyOf":[{{{all}}},{{"type":"string"}}]}}"#),
            format!(r#"{{"not":{{{all}}}}}"#),
            format!(
                r##"{{"$id":"https://e/d","$dynamicAnchor":"n","properties":{{"o":{{"$dynamicRef":"#n"}}}},{all}}}"##
            ),
        ] {
            let mut ii = i.clone();
            for x in &i {
                ii.push(format!(r#"{{"o":{x}}}"#));
            }
            ii.push(format!("[{},{}]", i[20], i[23]));
            check(t, &[("https://jsc.invalid/s.json", &s)], &ii);
        }
    }
}

/// Entries that are resources of their own, in a dynamic program: the
/// entry's frame puts its resource in the dynamic scope, which a
/// `$dynamicRef` below its `then` reads.
fn dynamic(t: &mut Tally) {
    let f = r##"{"$id":"https://e/f","$dynamicAnchor":"n","required":["z"],"properties":{"o":{"$dynamicRef":"#n"}}}"##;
    let ent = |k: &str, id: &str| {
        format!(
            r##"{{"$id":"https://e/{id}","$dynamicAnchor":"n","if":{{"properties":{{"t":{{"const":{k}}}}}}},"then":{{"$ref":"https://e/f"}}}}"##
        )
    };
    let i: Vec<String> = [
        "{}",
        "{\"t\":\"a\"}",
        "{\"t\":\"a\",\"z\":1}",
        "{\"t\":\"a\",\"z\":1,\"o\":{\"t\":\"b\"}}",
        "{\"t\":\"a\",\"z\":1,\"o\":{\"t\":\"a\"}}",
        "{\"t\":\"a\",\"z\":1,\"o\":{\"t\":\"a\",\"z\":2}}",
        "{\"t\":\"b\",\"o\":{\"t\":\"c\"}}",
        "{\"t\":\"a\",\"z\":1,\"o\":{\"t\":\"b\",\"z\":1,\"o\":{}}}",
        "{\"t\":\"a\",\"z\":1,\"o\":{\"o\":{\"t\":\"a\"}}}",
        "1",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    for root in [
        format!(
            r#"{{"$id":"https://e/root","allOf":[{},{}],"$defs":{{"f":{f}}}}}"#,
            ent("\"a\"", "ea"),
            ent("\"b\"", "eb")
        ),
        format!(
            r#"{{"$id":"https://e/root","$dynamicAnchor":"n","allOf":[{},{}],"$defs":{{"f":{f}}}}}"#,
            ent("\"a\"", "ea"),
            ent("\"b\"", "eb")
        ),
        format!(
            r#"{{"$id":"https://e/root","properties":{{"w":{{"allOf":[{},{}]}}}},"$defs":{{"f":{f}}}}}"#,
            ent("\"a\"", "ea"),
            ent("\"b\"", "eb")
        ),
    ] {
        let mut ii = i.clone();
        for x in &i {
            ii.push(format!(r#"{{"w":{x}}}"#));
        }
        check(t, &[("https://jsc.invalid/s.json", &root)], &ii);
    }
    // The entries' `then` a resource of its own (added during the round:
    // control 4, the entries decided in a dynamic program, went uncaught,
    // since a `then` within the entry's resource puts that resource in the
    // dynamic scope itself; one of its own leaves the entry's out).
    let ent_r = |k: &str, id: &str| {
        format!(
            r##"{{"$id":"https://e/{id}","$dynamicAnchor":"n","if":{{"properties":{{"t":{{"const":{k}}}}}}},"then":{{"$id":"https://e/{id}-then","$ref":"https://e/f"}}}}"##
        )
    };
    for root in [
        format!(
            r#"{{"$id":"https://e/root","allOf":[{},{}],"$defs":{{"f":{f}}}}}"#,
            ent_r("\"a\"", "ea"),
            ent_r("\"b\"", "eb")
        ),
        format!(
            r#"{{"$id":"https://e/root","$dynamicAnchor":"n","allOf":[{},{}],"$defs":{{"f":{f}}}}}"#,
            ent_r("\"a\"", "ea"),
            ent_r("\"b\"", "eb")
        ),
        format!(
            r#"{{"$id":"https://e/root","properties":{{"w":{{"allOf":[{},{}]}}}},"$defs":{{"f":{f}}}}}"#,
            ent_r("\"a\"", "ea"),
            ent_r("\"b\"", "eb")
        ),
    ] {
        let mut ii = i.clone();
        for x in &i {
            ii.push(format!(r#"{{"w":{x}}}"#));
        }
        check(t, &[("https://jsc.invalid/s.json", &root)], &ii);
    }
    // 2019-09: `$recursiveAnchor` on the entries.
    let f19 = r##"{"$id":"https://e/f","$recursiveAnchor":true,"required":["z"],"properties":{"o":{"$recursiveRef":"#"}}}"##;
    let ent19 = |k: &str, id: &str| {
        format!(
            r##"{{"$id":"https://e/{id}","$recursiveAnchor":true,"if":{{"properties":{{"t":{{"const":{k}}}}}}},"then":{{"$ref":"https://e/f"}}}}"##
        )
    };
    let root = format!(
        r#"{{"$schema":"https://json-schema.org/draft/2019-09/schema","$id":"https://e/root","allOf":[{},{}],"$defs":{{"f":{f19}}}}}"#,
        ent19("\"a\"", "ea"),
        ent19("\"b\"", "eb")
    );
    check(t, &[("https://jsc.invalid/s.json", &root)], &i);
    let ent19r = |k: &str, id: &str| {
        format!(
            r##"{{"$id":"https://e/{id}","$recursiveAnchor":true,"if":{{"properties":{{"t":{{"const":{k}}}}}}},"then":{{"$id":"https://e/{id}-then","$ref":"https://e/f"}}}}"##
        )
    };
    let root = format!(
        r#"{{"$schema":"https://json-schema.org/draft/2019-09/schema","$id":"https://e/root","allOf":[{},{}],"$defs":{{"f":{f19}}}}}"#,
        ent19r("\"a\"", "ea"),
        ent19r("\"b\"", "eb")
    );
    check(t, &[("https://jsc.invalid/s.json", &root)], &i);
}

use super::Tally;

pub fn cases54(t: &mut Tally) {
    group(
        t,
        "r54 allOf of ifs (types, no then, mixed, parents)",
        all_ofs,
    );
    group(
        t,
        "r54 entries that are resources in a dynamic program",
        dynamic,
    );
}

//! Open question 27's hand-written cases: what the
//! prototype of smalti-json's document access changes. Every member pass
//! (`object_quick`, `object_required`, `object_in_order`, `uneval_props`)
//! iterates `Member`s and looks a key up by its bytes, making its `&str`
//! only for patterns and a kept path; every type is read by
//! `Value::type_index` into tables (`TYPE_BIT`, `SECTION`). These cover
//! keys from the input and from the escape pool (an escaped key equal to a
//! schema's name), multi-byte, empty and long keys (over 16 bytes, equal
//! heads with a different middle: the word compare), keys that a JSON
//! Pointer escapes, more containers than the deferred buffer holds, and
//! values of every type, raw numbers and integral floats among them,
//! against `type`s of every combination, in every member keyword.

use super::{Tally, check};

/// Member names, as a schema writes them (JSON string contents).
const NAMES: &[&str] = &[
    "a",
    "ab",
    "",
    "caf\\u00e9",
    "\\u65e5\\u672c",
    "a/b~c",
    "aaaaaaaaXbbbbbbbbb",
    "aaaaaaaaYbbbbbbbbb",
    "a_very_long_property_name_0",
];

/// The same names as an instance may spell them: as written, or escaped
/// (into smalti-json's pool).
fn spellings() -> Vec<&'static str> {
    vec![
        "a",
        "\\u0061",
        "ab",
        "a\\u0062",
        "",
        "caf\\u00e9",
        "café",
        "日本",
        "a/b~c",
        "a\\/b~c",
        "aaaaaaaaXbbbbbbbbb",
        "aaaaaaaaXbbbbbbbb\\u0062",
        "aaaaaaaaYbbbbbbbbb",
        "aaaaaaaaZbbbbbbbbb",
        "a_very_long_property_name_0",
        "a_very_long_property_name_1",
        "zz",
    ]
}

/// Values of every type: raw numbers (past 64 bits, past `f64`'s range),
/// integral and fractional floats, `-0`, and containers.
const VALUES: &[&str] = &[
    "null",
    "true",
    "false",
    "0",
    "-0",
    "1",
    "1.0",
    "2.5",
    "-7",
    "1e400",
    "123456789012345678901234567890",
    "1e-400",
    "\"s\"",
    "\"\\u00e9\"",
    "[]",
    "[1,\"a\"]",
    "{}",
    "{\"a\":1}",
];

/// Objects: each spelling with values of every type, several members, and
/// more container members than the verdict's buffer of four.
fn objects() -> Vec<String> {
    let sp = spellings();
    let mut v = Vec::new();
    for (i, k) in sp.iter().enumerate() {
        let val = VALUES[i % VALUES.len()];
        v.push(format!("{{\"{k}\":{val}}}"));
        let val2 = VALUES[(i * 7 + 3) % VALUES.len()];
        v.push(format!("{{\"{k}\":{val2},\"zz\":{val}}}"));
    }
    for val in VALUES {
        v.push(format!("{{\"a\":{val},\"ab\":{val}}}"));
    }
    // Every spelling at once, values cycling.
    let all: Vec<String> = sp
        .iter()
        .enumerate()
        .map(|(i, k)| format!("\"{k}\":{}", VALUES[(i * 5) % VALUES.len()]))
        .collect();
    // Duplicate keys are a parse error (the registry's options): the
    // spellings of one name are kept to one object each.
    let distinct: Vec<String> = [
        "a",
        "ab",
        "",
        "café",
        "日本",
        "a/b~c",
        "aaaaaaaaXbbbbbbbbb",
        "a_very_long_property_name_0",
        "zz",
    ]
    .iter()
    .enumerate()
    .map(|(i, k)| format!("\"{k}\":{}", VALUES[(i * 5 + 1) % VALUES.len()]))
    .collect();
    v.push(format!("{{{}}}", distinct.join(",")));
    let _ = all;
    // Containers past the buffer, before and after the required names.
    for n in [3, 4, 5, 6, 9] {
        let mut m: Vec<String> = (0..n).map(|i| format!("\"c{i}\":{{\"x\":{i}}}")).collect();
        m.insert(n / 2, "\"a\":1".to_string());
        m.push("\"ab\":[1,2]".to_string());
        v.push(format!("{{{}}}", m.join(",")));
        let mut m2: Vec<String> = (0..n).map(|i| format!("\"c{i}\":[{i}]")).collect();
        m2.insert(0, "\"a\\u0062\":\"s\"".to_string());
        v.push(format!("{{{}}}", m2.join(",")));
    }
    v.push("{}".to_string());
    for val in VALUES {
        if !val.starts_with('{') {
            v.push(val.to_string());
        }
    }
    v
}

/// Every name's subschema, of one kind.
fn props(sub: &str) -> String {
    let p: Vec<String> = NAMES.iter().map(|n| format!("\"{n}\":{sub}")).collect();
    format!("{{{}}}", p.join(","))
}

fn schemas() -> Vec<String> {
    let types = [
        r#"{"type":"integer"}"#,
        r#"{"type":"number"}"#,
        r#"{"type":["integer","string"]}"#,
        r#"{"type":["null","boolean"]}"#,
        r#"{"type":["array","object"]}"#,
        r#"{"type":"string","minLength":1}"#,
        r#"{"type":"object","required":["a"]}"#,
        r#"{"not":{"type":"integer"}}"#,
        r#"false"#,
        r#"{"minimum":1,"maxLength":1,"minItems":1,"minProperties":1}"#,
    ];
    let mut v = Vec::new();
    for t in types {
        v.push(format!(r#"{{"properties":{}}}"#, props(t)));
        v.push(format!(
            r#"{{"properties":{},"additionalProperties":false}}"#,
            props(t)
        ));
        v.push(format!(
            r#"{{"properties":{},"additionalProperties":{t}}}"#,
            props("true")
        ));
        v.push(format!(
            r#"{{"required":["a","ab"],"properties":{}}}"#,
            props(t)
        ));
        v.push(format!(
            r#"{{"required":["a"],"properties":{},"additionalProperties":{t}}}"#,
            props(r#"{"type":["object","array"]}"#)
        ));
        v.push(format!(
            r#"{{"patternProperties":{{"^a":{t},"b$":true}},"additionalProperties":false}}"#
        ));
        v.push(format!(
            r#"{{"properties":{{"a":{t}}},"patternProperties":{{"^c\\d":{t}}},"required":["ab"]}}"#
        ));
        v.push(format!(
            r#"{{"allOf":[{{"properties":{{"a":{t}}}}}],"unevaluatedProperties":{t}}}"#
        ));
        v.push(format!(r#"{{"properties":{{"ab":true}},"unevaluatedProperties":false,"anyOf":[{{"properties":{{"a":{t}}}}},{{"required":["zz"]}}]}}"#));
        v.push(format!(r#"{{"dependentRequired":{{"a":["ab"]}},"dependentSchemas":{{"zz":{t}}},"properties":{{"a":{t}}}}}"#));
        v.push(format!(
            r#"{{"propertyNames":{{"maxLength":3}},"properties":{}}}"#,
            props(t)
        ));
        v.push(format!(r#"{{"type":"object","properties":{{"a":{t},"c0":{t},"c4":{t}}},"required":["ab"],"minProperties":2}}"#));
        v.push(format!(r#"{{"items":{t},"properties":{{"a":{{"items":{t}}}}},"anyOf":[{t},{{"type":"object"}}]}}"#));
        v.push(format!(
            r#"{{"$schema":"http://json-schema.org/draft-07/schema#","properties":{},"dependencies":{{"a":["ab"],"zz":{t}}},"additionalProperties":{t}}}"#,
            props(t)
        ));
        v.push(format!(
            r#"{{"$schema":"https://json-schema.org/draft/2019-09/schema","properties":{{"a":{t}}},"unevaluatedProperties":{t}}}"#
        ));
    }
    // Nested: members' values entered as frames with and without a leading
    // `type`, below objects reached through every member keyword.
    v.push(format!(
        r#"{{"properties":{{"c0":{{"properties":{}}},"c1":{{"type":"object","required":["x"],"properties":{{"x":{{"type":"integer"}}}}}}}},"additionalProperties":{{"type":["object","array","integer"],"properties":{{"x":{{"minimum":2}}}}}}}}"#,
        props(r#"{"type":"integer"}"#)
    ));
    v
}

pub fn cases27(t: &mut Tally) {
    let insts = objects();
    let save = std::mem::replace(&mut t.label, "q27 members and types".to_string());
    let g = &mut *t;
    for s in schemas() {
        check(g, &[("https://jsc.invalid/s.json", &s)], &insts);
        // The same schema below a member and an item, and under a `$ref`.
        let wrapped =
            format!(r##"{{"properties":{{"o":{s}}},"items":{{"$ref":"#/properties/o"}}}}"##);
        let wi: Vec<String> = insts.iter().map(|i| format!("{{\"o\":{i}}}")).collect();
        check(g, &[("https://jsc.invalid/s.json", &wrapped)], &wi);
        let wa: Vec<String> = insts
            .iter()
            .take(12)
            .map(|i| format!("[{i},{i}]"))
            .collect();
        check(g, &[("https://jsc.invalid/s.json", &wrapped)], &wa);
    }
    t.label = save;
}

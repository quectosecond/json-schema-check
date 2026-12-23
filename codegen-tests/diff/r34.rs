//! Round 34's hand-written cases: what the forms
//! change. Form a: the reporting evaluator's frame below the root decides a
//! leading `type` and the section of ops for the instance's type by one
//! match, and runs master's path (the `type` as an op) where it does not
//! hold or is `integer` alone on a number. Form b: `scalar_kept` (a
//! subschema of assertions alone while errors are reported) checks its ops
//! first, nothing reported, and from the first that fails `scalar_report`
//! keeps the path, runs that op where it reports and goes on as before.
//! Round 32's groups (frames x types x placements, scalars x placements)
//! run these paths too; these add failures of several ops in both
//! sections, dear ops (`pattern`, `uniqueItems`) failing before and after
//! others, and `integer` alone on every kind of number.

use super::{Tally, check};

/// Instances of every JSON type, numbers in every form the reader keeps,
/// strings and arrays of several lengths.
const INSTS: &[&str] = &[
    "null",
    "true",
    "false",
    "0",
    "1",
    "-1",
    "2",
    "3",
    "7",
    "10",
    "1.0",
    "1.5",
    "2.5",
    "-0",
    "-0.0",
    "0.5",
    "1e400",
    "-1e400",
    "1e-400",
    "9007199254740993",
    "1.0e2",
    "1e2",
    "2e-1",
    "12345678901234567890123456789",
    "\"\"",
    "\"a\"",
    "\"ab\"",
    "\"abc\"",
    "\"ba\"",
    "\"abcd\"",
    "\"\\u00e9\\u00e9\\u00e9\"",
    "[]",
    "[1]",
    "[1,1]",
    "[1,2]",
    "[1,\"a\",1]",
    "[[1],[1]]",
    "[{\"a\":1},{\"a\":1.0}]",
    "{}",
    "{\"a\":1}",
    "{\"a\":1,\"b\":2}",
    "{\"a\":\"x\",\"b\":2,\"c\":3}",
];

/// Subschemas of assertions alone whose ops fail several at once, in both
/// sections, dear ones before and after the others.
const SCALARS: &[&str] = &[
    r#"{"type":"string","maxLength":1,"pattern":"^b","enum":["a","bb","abc",1]}"#,
    r#"{"type":"string","pattern":"^b","maxLength":1,"const":"b"}"#,
    r#"{"pattern":"^a","minLength":3,"maxLength":3,"enum":["abc","ab",1]}"#,
    r#"{"type":["string","array"],"pattern":"c$","uniqueItems":true,"maxItems":1,"minLength":2}"#,
    r#"{"uniqueItems":true,"minItems":3,"maxItems":1,"const":[1,1]}"#,
    r#"{"type":"array","uniqueItems":true,"contains":false}"#,
    r#"{"type":"integer","minimum":3,"maximum":2,"multipleOf":2,"exclusiveMaximum":1}"#,
    r#"{"type":"integer","multipleOf":0.5,"enum":[1,2,3,1.5]}"#,
    r#"{"type":["integer","string"],"minimum":5,"maxLength":0,"const":1}"#,
    r#"{"type":"number","maximum":1,"minimum":2,"enum":[1.5,"a"],"const":1.5}"#,
    r#"{"type":["integer"],"exclusiveMinimum":0,"multipleOf":3}"#,
    r#"{"type":["null","integer"],"enum":[null,3,1.0]}"#,
    r#"{"type":"object","minProperties":3,"maxProperties":0,"const":{"a":1}}"#,
    r#"{"type":"boolean","enum":[false],"const":true}"#,
    r#"{"enum":[1,"a"],"const":"a","minimum":2,"maxLength":0,"maxItems":0}"#,
    r#"{"minimum":2,"maximum":1,"minLength":5,"pattern":"z","minItems":5,"uniqueItems":true,"minProperties":5}"#,
    r#"{"type":"string","format":"date","pattern":"^2","maxLength":3}"#,
    r#"{"type":"integer"}"#,
    r#"{"type":["integer","null"],"minimum":2}"#,
];

/// Frames (schema objects) with a leading `type` and ops in every section
/// that report several errors where the `type` fails and where it holds.
const FRAMES: &[&str] = &[
    r#"{"type":"integer","minimum":3,"maxLength":1,"minItems":2,"required":["a"],"properties":{"a":{"type":"string"}},"not":{"const":7}}"#,
    r#"{"type":"integer","multipleOf":2,"items":{"type":"string","pattern":"^a"},"properties":{"a":{"minimum":5}}}"#,
    r#"{"type":["integer","string"],"enum":[1,"a",[1],{"a":1}],"minLength":2,"pattern":"b","maximum":1,"properties":{"a":false}}"#,
    r#"{"type":"string","const":"ab","maxLength":1,"minLength":3,"items":false,"properties":{"a":{"type":"integer"}}}"#,
    r#"{"type":"object","required":["a","b"],"minProperties":3,"properties":{"a":{"type":"integer","minimum":2},"b":{"enum":[1]}},"additionalProperties":{"type":"string"}}"#,
    r#"{"type":"array","minItems":3,"uniqueItems":true,"items":{"type":"integer","maximum":1},"contains":{"const":2}}"#,
    r##"{"type":"integer","$ref":"#/$defs/s","minimum":2,"anyOf":[{"maximum":0},{"maxLength":0}]}"##,
    r##"{"type":["integer","null"],"$ref":"#/$defs/s","enum":[null,1,2.5,"a"],"maxLength":0}"##,
    r#"{"type":"number","exclusiveMaximum":2,"oneOf":[{"type":"integer"},{"minimum":1}],"properties":{"a":true}}"#,
    r#"{"type":"integer","format":"date","minimum":2,"items":true}"#,
    r#"{"type":["integer"],"maximum":1,"if":{"minimum":0},"then":{"multipleOf":2},"else":{"const":-1}}"#,
    r#"{"type":"integer","unevaluatedProperties":false,"properties":{"a":true},"minimum":2}"#,
];

fn strs(xs: &[&str]) -> Vec<String> {
    xs.iter().map(|s| s.to_string()).collect()
}

/// Each instance wrapped by each of `wraps` (`{}` where it goes).
fn wrapped(wraps: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    for w in wraps {
        for i in INSTS {
            out.push(w.replace("{}", i));
        }
    }
    out
}

/// A group of cases, labelled `label`.
fn group(t: &mut Tally, label: &str, f: impl FnOnce(&mut Tally)) {
    let save = std::mem::replace(&mut t.label, label.to_string());
    f(t);
    t.label = save;
}

fn one(t: &mut Tally, schema: &str, instances: &[String]) {
    check(t, &[("https://jsc.invalid/s.json", schema)], instances);
}

/// The placements of round 32's scalars, for subschema `sc`, and of round
/// 32's frames, for frame `f` (the same shapes: members, items, `$ref`
/// chains, applicators muted and not, `unevaluated*`, 2019-09, draft 7).
fn placements(sc: &str) -> Vec<(String, Vec<String>)> {
    let bare = strs(INSTS);
    let xi = wrapped(&[r#"{"x":{}}"#, "[{}]"]);
    let pq = wrapped(&[r#"{"q":{}}"#, r#"{"p":{}}"#, r#"{"p":{},"q":{}}"#]);
    let items2 = wrapped(&["[{}]", "[{},{}]"]);
    let xy = wrapped(&[r#"{"x":{}}"#, r#"{"y":{}}"#]);
    let names = strs(&[
        "{}",
        r#"{"a":1}"#,
        r#"{"ab":1,"abc":2}"#,
        r#"{"ba":1}"#,
        r#"{"abcd":1}"#,
        r#"{"aa":1,"ab":2,"b":3}"#,
        r#"{"":0}"#,
        "1",
        "[\"a\"]",
    ]);
    let uneval = wrapped(&[r#"{"x":{}}"#, r#"{"a":1,"x":{}}"#, "[1,{}]"]);
    let dep = wrapped(&[r#"{"d":1,"x":{}}"#, r#"{"x":{}}"#]);
    let under = wrapped(&[r#"{"x":{"v":{}}}"#, r#"{"x":[{}]}"#]);
    let i2x = wrapped(&["[{},{}]", r#"{"x":{}}"#]);
    let sc7 = sc.replace("#/$defs/s", "#/definitions/s");
    vec![
        (sc.to_string(), bare.clone()),
        (
            format!(r#"{{"properties":{{"x":{sc}}},"items":{sc}}}"#),
            xi.clone(),
        ),
        (
            format!(r#"{{"additionalProperties":{sc},"patternProperties":{{"^p":{sc}}}}}"#),
            pq,
        ),
        (
            format!(r##"{{"allOf":[{sc},{{"$ref":"#/$defs/t"}}],"$defs":{{"t":{sc}}}}}"##),
            bare.clone(),
        ),
        (
            format!(r#"{{"anyOf":[{sc},{{"const":"zz"}}]}}"#),
            bare.clone(),
        ),
        (format!(r#"{{"oneOf":[{sc},{{"const":1}}]}}"#), bare.clone()),
        (format!(r#"{{"not":{sc}}}"#), bare.clone()),
        (
            format!(r#"{{"if":{sc},"then":true,"else":false}}"#),
            bare.clone(),
        ),
        (
            format!(r#"{{"if":{{"type":"string"}},"then":{sc},"else":{{"allOf":[{sc}]}}}}"#),
            bare.clone(),
        ),
        (format!(r#"{{"contains":{sc}}}"#), items2.clone()),
        (
            format!(
                r##"{{"$ref":"#/$defs/r1","$defs":{{"r1":{{"$ref":"#/$defs/r2"}},"r2":{{"$ref":"#/$defs/t"}},"t":{sc}}}}}"##
            ),
            bare.clone(),
        ),
        (
            format!(
                r##"{{"properties":{{"x":{{"$ref":"#/$defs/t"}},"y":{{"$ref":"#/$defs/t","minimum":-100}}}},"$defs":{{"t":{sc}}}}}"##
            ),
            xy,
        ),
        (format!(r#"{{"propertyNames":{sc}}}"#), names),
        (
            format!(
                r#"{{"unevaluatedProperties":{sc},"properties":{{"a":true}},"unevaluatedItems":{sc},"prefixItems":[true]}}"#
            ),
            uneval,
        ),
        (format!(r#"{{"prefixItems":[{sc}],"items":{sc}}}"#), items2),
        (
            format!(r#"{{"dependentSchemas":{{"d":{{"properties":{{"x":{sc}}}}}}}}}"#),
            dep,
        ),
        (
            format!(
                r#"{{"properties":{{"x":{{"type":["object","array"],"properties":{{"v":{sc}}},"items":{sc}}}}}}}"#
            ),
            under,
        ),
        (
            format!(
                r#"{{"$schema":"https://json-schema.org/draft/2019-09/schema","items":[{sc}],"additionalItems":{sc},"properties":{{"x":{sc}}}}}"#
            ),
            i2x,
        ),
        (
            format!(
                r##"{{"$schema":"http://json-schema.org/draft-07/schema#","items":{sc7},"properties":{{"x":{{"$ref":"#/definitions/t"}}}},"definitions":{{"t":{sc7}}}}}"##
            ),
            xi.clone(),
        ),
        (
            format!(
                r##"{{"anyOf":[{{"$ref":"#/$defs/r"}},{{"const":"zz"}}],"$defs":{{"r":{{"$ref":"#/$defs/t"}},"t":{sc}}}}}"##
            ),
            bare.clone(),
        ),
        (
            format!(
                r#"{{"oneOf":[{{"properties":{{"x":{sc}}},"items":{sc}}},{{"type":"null"}}]}}"#
            ),
            xi,
        ),
        (format!(r#"{{"not":{{"not":{sc}}}}}"#), bare),
    ]
}

/// A schema's `$defs` for the frames' `$ref`s, merged into a placement.
fn with_defs(schema: &str) -> String {
    let defs = r#""s":{"type":["integer","string"],"minimum":5,"pattern":"z"}"#;
    if let Some(i) = schema.find(r#""$defs":{"#) {
        let at = i + r#""$defs":{"#.len();
        format!("{}{defs},{}", &schema[..at], &schema[at..])
    } else if let Some(i) = schema.find(r#""definitions":{"#) {
        let at = i + r#""definitions":{"#.len();
        format!("{}{defs},{}", &schema[..at], &schema[at..])
    } else if schema.ends_with('}') && schema.starts_with('{') {
        let inner = &schema[1..schema.len() - 1];
        if inner.is_empty() {
            format!(r#"{{"$defs":{{{defs}}}}}"#)
        } else {
            format!(r#"{{{inner},"$defs":{{{defs}}}}}"#)
        }
    } else {
        schema.to_string()
    }
}

fn scalars(t: &mut Tally) {
    for sc in SCALARS {
        for (s, i) in placements(sc) {
            one(t, &s, &i);
        }
    }
}

fn frames(t: &mut Tally) {
    for f in FRAMES {
        for (s, i) in placements(f) {
            // A frame of its own: the `$defs` its `$ref`s name, merged in
            // (draft 7's `definitions` where it reads them).
            let s = if s.contains("draft-07") {
                s.replace("#/$defs/s", "#/definitions/s")
            } else {
                s
            };
            one(t, &with_defs(&s), &i);
        }
    }
}

pub fn cases34(t: &mut Tally) {
    group(t, "r34 scalars (failing ops x placement)", scalars);
    group(t, "r34 frames (failing leads x placement)", frames);
}

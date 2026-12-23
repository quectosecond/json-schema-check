//! Round 55's hand-written cases: what form c
//! changes. A subschema of one `const` or `enum`, a `type` before it at
//! most, and no op for any one type (`LONE_CE`), is decided by `ce_lone`:
//! from the verdict's `small`, from the reporting evaluator's `small`
//! while nothing is reported, and from `scalar_kept` through `ce_kept`,
//! which reports a failure from the op that fails (the `type` from the
//! first op, the `const` or `enum` as the last). A string instance is
//! decided by the enum's strings alone once the `type` admits a string.
//! These cases give such subschemas with and without a `type` (every
//! type, type lists, `integer` against integers written as floats), sets
//! of every size (linear and hashed), long strings that share their head
//! and tail, escaped and non-ASCII strings, mixed sets and every kind of
//! `const`, near-lone subschemas that must not be decided so, in every
//! position (the root, members, items, every applicator, `$ref`,
//! `propertyNames`, `unevaluated*`), in drafts 2020-12, 2019-09 and 7.

use super::Tally;
use super::check;
use super::r53::group;

fn base() -> Vec<String> {
    [
        "null",
        "true",
        "false",
        "0",
        "-0",
        "1",
        "1.0",
        "1.5",
        "2",
        "-3",
        "1e400",
        "-1e400",
        "12345678901234567890",
        "1e-400",
        "\"\"",
        "\"a\"",
        "\"b\"",
        "\"ab\"",
        "\"a\\u0062\"",
        "\"\\u00e9\"",
        "\"\u{e9}\"",
        "\"1\"",
        "\"null\"",
        "\"abcdefghijklmnopqrstuvwxyz\"",
        "\"abcdefghijXlmnopqrstuvwxyz\"",
        "\"abcdefghijklmnopqrstuvwxyZ\"",
        "\"abcdefghijklmnop\"",
        "\"abcdefghijklmnopq\"",
        "\"k9\"",
        "\"k10\"",
        "[]",
        "[1]",
        "[1.0]",
        "[\"a\"]",
        "{}",
        "{\"a\":1}",
        "{\"a\":1.0}",
        "{\"a\":[1,2]}",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect()
}

/// The lone subschemas, and near-lone ones that must take `scalar`.
fn lones() -> Vec<String> {
    let longs = r#""abcdefghijklmnopqrstuvwxyz","abcdefghijXlmnopqrstuvwxyz","abcdefghijklmnopq""#;
    let ten = r#""k0","k1","k2","k3","k4","k5","k6","k7","k8","k9""#;
    let mut v: Vec<String> = [
        r#"{"enum":["a","b"]}"#,
        r#"{"enum":["a"]}"#,
        r#"{"enum":[]}"#,
        r#"{"enum":[""]}"#,
        r#"{"enum":["ab","\u00e9"]}"#,
        r#"{"enum":[1,"a",null,true,{"a":1},[1]]}"#,
        r#"{"enum":[1.0,2,-0]}"#,
        r#"{"enum":[1e400,12345678901234567890]}"#,
        r#"{"enum":[false]}"#,
        r#"{"enum":[[1,2],{"a":[1,2]}]}"#,
        r#"{"type":"string","enum":["a","b"]}"#,
        r#"{"type":"string","enum":["a",1]}"#,
        r#"{"type":"integer","enum":[1,"a",1.5]}"#,
        r#"{"type":"number","enum":["a"]}"#,
        r#"{"type":["string","null"],"enum":["a",null,1]}"#,
        r#"{"type":["integer","string"],"enum":[1.0,"b"]}"#,
        r#"{"type":"object","enum":[{"a":1},"a"]}"#,
        r#"{"type":"array","enum":[[1],"a"]}"#,
        r#"{"type":"boolean","enum":[true,"a"]}"#,
        r#"{"type":"null","enum":[null,"null"]}"#,
        r#"{"const":"a"}"#,
        r#"{"const":""}"#,
        r#"{"const":1}"#,
        r#"{"const":1.0}"#,
        r#"{"const":null}"#,
        r#"{"const":false}"#,
        r#"{"const":{"a":[1,2]}}"#,
        r#"{"const":[1]}"#,
        r#"{"const":"abcdefghijklmnopqrstuvwxyz"}"#,
        r#"{"type":"string","const":"a"}"#,
        r#"{"type":"integer","const":1.0}"#,
        r#"{"type":"integer","const":"a"}"#,
        r#"{"type":"boolean","const":false}"#,
        r#"{"type":["array","object"],"const":[1]}"#,
        r#"{"type":"null","const":null}"#,
        r#"{"enum":["a","b"],"title":"t","description":"d","$comment":"c"}"#,
        r#"{"enum":["a","b"],"format":"email"}"#,
        r#"{"type":"string","const":"a","format":"date"}"#,
        // Near-lone: an op for one type, two value tests, other ops.
        r#"{"type":"string","enum":["a","ab"],"minLength":2}"#,
        r#"{"enum":["a","ab"],"maxLength":1}"#,
        r#"{"const":1,"minimum":2}"#,
        r#"{"enum":["a","b"],"const":"a"}"#,
        r#"{"type":"string","enum":["a"],"pattern":"^a$"}"#,
        r#"{"enum":[1,2],"multipleOf":2}"#,
        r#"{"enum":[[1],[1,1]],"uniqueItems":true}"#,
        r#"{"enum":[{"a":1}],"required":["a"]}"#,
        r#"{"type":"string"}"#,
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    v.push(format!(r#"{{"enum":[{longs}]}}"#));
    v.push(format!(r#"{{"type":"string","enum":[{longs},"a"]}}"#));
    v.push(format!(r#"{{"enum":[{ten}]}}"#));
    v.push(format!(
        r#"{{"type":"string","enum":[{ten},{longs},"a","b","ab"]}}"#
    ));
    v.push(format!(r#"{{"enum":[{ten},1,null,{{"a":1}}]}}"#));
    v
}

/// Every position a subschema `x` can take.
fn parents(x: &str) -> Vec<String> {
    vec![
        x.to_string(),
        format!(r#"{{"properties":{{"p":{x},"q":{x}}}}}"#),
        format!(r#"{{"type":"object","properties":{{"p":{x}}},"required":["p"]}}"#),
        format!(r#"{{"items":{x}}}"#),
        format!(r#"{{"prefixItems":[{x}],"items":{x}}}"#),
        format!(r#"{{"additionalProperties":{x}}}"#),
        format!(r#"{{"patternProperties":{{"^p":{x}}}}}"#),
        format!(r#"{{"anyOf":[{x},{{"type":"object"}}]}}"#),
        format!(r#"{{"oneOf":[{x},{{"enum":["b",2]}}]}}"#),
        format!(r#"{{"not":{x}}}"#),
        format!(r#"{{"if":{x},"then":{{"minLength":2}},"else":{{"type":"object"}}}}"#),
        format!(r#"{{"allOf":[{x},true]}}"#),
        format!(r#"{{"contains":{x}}}"#),
        format!(r#"{{"propertyNames":{x}}}"#),
        format!(r##"{{"$ref":"#/$defs/x","$defs":{{"x":{x}}}}}"##),
        format!(r##"{{"properties":{{"p":{{"$ref":"#/$defs/x"}}}},"$defs":{{"x":{x}}}}}"##),
        format!(r#"{{"dependentSchemas":{{"a":{{"properties":{{"p":{x}}}}}}}}}"#),
        format!(r#"{{"properties":{{"a":true}},"unevaluatedProperties":{x}}}"#),
        format!(r#"{{"prefixItems":[true],"unevaluatedItems":{x}}}"#),
        format!(
            r#"{{"properties":{{"o":{{"properties":{{"p":{x}}},"additionalProperties":{x}}}}}}}"#
        ),
        format!(r#"{{"anyOf":[{{"properties":{{"p":{x}}}}},{{"required":["zz"]}}]}}"#),
        format!(r#"{{"not":{{"items":{x}}}}}"#),
    ]
}

fn wrapped(b: &[String]) -> Vec<String> {
    let mut v = b.to_vec();
    for x in b {
        v.push(format!(r#"{{"p":{x}}}"#));
        v.push(format!(r#"{{"p":{x},"q":{x},"a":{x}}}"#));
        v.push(format!("[{x}]"));
        v.push(format!(r#"[{x},"a",{x}]"#));
        v.push(format!(r#"{{"o":{{"p":{x},"x":{x}}}}}"#));
    }
    for k in [
        "a",
        "b",
        "ab",
        "k9",
        "abcdefghijklmnopqrstuvwxyz",
        "abcdefghijXlmnopqrstuvwxyz",
        "z",
    ] {
        v.push(format!(r#"{{"{k}":1}}"#));
        v.push(format!(r#"{{"{k}":1,"p":"a"}}"#));
    }
    v
}

fn positions(t: &mut Tally) {
    let ii = wrapped(&base());
    for x in lones() {
        for s in parents(&x) {
            check(t, &[("https://jsc.invalid/s.json", &s)], &ii);
        }
    }
}

/// Drafts 2019-09 and 7: the same subschemas where those drafts have
/// their positions (draft 7: `definitions`, `dependencies`, an array
/// `items` with `additionalItems`).
fn drafts(t: &mut Tally) {
    let ii = wrapped(&base());
    for x in lones() {
        for (d, extra) in [
            (
                "https://json-schema.org/draft/2019-09/schema",
                r#""unevaluatedProperties":false"#,
            ),
            (
                "http://json-schema.org/draft-07/schema#",
                r#""additionalItems":true"#,
            ),
        ] {
            for s in [
                format!(
                    r#"{{"$schema":"{d}","properties":{{"p":{x}}},"items":[{x}],"additionalItems":{x}}}"#
                ),
                format!(
                    r##"{{"$schema":"{d}","properties":{{"p":{{"$ref":"#/definitions/x"}}}},"definitions":{{"x":{x}}}}}"##
                ),
                format!(
                    r#"{{"$schema":"{d}","dependencies":{{"a":{{"properties":{{"p":{x}}}}}}},"anyOf":[{x},{{"type":"object"}}]}}"#
                ),
                format!(r#"{{"$schema":"{d}","properties":{{"p":{x},"q":true}},{extra}}}"#),
            ] {
                check(t, &[("https://jsc.invalid/s.json", &s)], &ii);
            }
        }
    }
}

pub fn cases55(t: &mut Tally) {
    group(t, "r55 lone const/enum in every position", positions);
    group(t, "r55 lone const/enum, drafts 2019-09 and 7", drafts);
}

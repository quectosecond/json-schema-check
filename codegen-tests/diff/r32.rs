//! Round 32's hand-written cases: what the forms
//! change. Form a: the verdict's frame below the root decides a leading
//! `type` and the section of ops for the instance's type by one match
//! (`lead_typed`), and keeps no dynamic scope but in `framed_scoped` (a
//! program with `$dynamicRef` or `$recursiveRef`). Form as: `scalar` (the
//! verdict's code for a subschema of assertions alone, run by the reporting
//! evaluator too while muted) decides a leading `type` the same way.

use super::{Tally, check};

/// Instances of every JSON type, numbers in every form the reader keeps
/// (integers, floats, `-0`, past an `f64`, below one, past `u64`).
const INSTS: &[&str] = &[
    "null",
    "true",
    "false",
    "0",
    "1",
    "-1",
    "3",
    "4",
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
    "1E1",
    "2e-1",
    "12345678901234567890123456789",
    "-98765432109876543210",
    "\"\"",
    "\"a\"",
    "\"ab\"",
    "\"abc\"",
    "\"xa\"",
    "\"2020-01-01\"",
    "\"\\u00e9\\u00e9\"",
    "[]",
    "[1]",
    "[1,1]",
    "[1,\"a\"]",
    "[\"a\",\"b\",\"c\"]",
    "{}",
    "{\"a\":1}",
    "{\"a\":\"x\",\"b\":2}",
    "{\"a\":null,\"b\":[],\"c\":{}}",
];

/// `type` values: none, each type alone, unions, all seven, an empty list.
const TYPES: &[&str] = &[
    "",
    "\"null\"",
    "\"boolean\"",
    "\"integer\"",
    "\"number\"",
    "\"string\"",
    "\"array\"",
    "\"object\"",
    "[\"integer\",\"string\"]",
    "[\"number\",\"null\"]",
    "[\"boolean\",\"object\"]",
    "[\"array\",\"object\"]",
    "[\"integer\",\"number\"]",
    "[\"null\",\"boolean\",\"integer\"]",
    "[\"string\",\"array\",\"object\",\"number\"]",
    "[\"null\",\"boolean\",\"integer\",\"number\",\"string\",\"array\",\"object\"]",
    "[\"integer\"]",
    "[]",
];

/// Keywords beside the `type` that make a schema object a frame, with ops
/// in each typed section (number, string, array, object) and in none.
const BODIES: &[&str] = &[
    r#""properties":{"a":{"type":"integer"}}"#,
    r#""items":{"type":"string"}"#,
    r#""anyOf":[{"minimum":2},{"maxLength":1}]"#,
    r#""minimum":2,"properties":{"a":false}"#,
    r#""minLength":2,"items":false"#,
    r#""not":{"const":1}"#,
    r#""allOf":[{"multipleOf":0.5}],"required":["a"]"#,
    r#""enum":[1,1.5,"a",null,true,[1],{"a":1},1e400],"properties":{"a":true}"#,
    r#""const":1,"items":true"#,
    r#""if":{"type":"integer"},"then":{"minimum":3},"else":{"maxLength":2}"#,
    r##""uniqueItems":true,"minItems":2,"maxProperties":1,"additionalProperties":{"$ref":"#/$defs/s"}"##,
    r##""$ref":"#/$defs/s""##,
    r#""oneOf":[{"type":"integer"},{"minimum":1}],"maxLength":3,"format":"date""#,
    r#""prefixItems":[{"type":"integer"}],"contains":{"const":"a"},"exclusiveMaximum":5"#,
    r#""propertyNames":{"maxLength":1},"dependentRequired":{"a":["b"]},"maxLength":2"#,
    r#""unevaluatedProperties":false,"properties":{"a":true}"#,
];

/// The subschema the bodies' `$ref`s name: assertions alone with a
/// leading `type`.
const S: &str = r#"{"type":["integer","string"],"minimum":2,"minLength":2}"#;

/// Subschemas of assertions alone, with and without a leading `type`
/// (holding, failing, with ops for types it does not allow).
const SCALARS: &[&str] = &[
    r#"{"type":"integer"}"#,
    r#"{"type":"number"}"#,
    r#"{"type":"integer","minimum":3}"#,
    r#"{"minimum":3,"type":"integer"}"#,
    r#"{"type":"number","multipleOf":0.5,"maximum":10}"#,
    r#"{"type":["string","number"],"minLength":2,"minimum":3}"#,
    r#"{"type":["integer","string"],"maxLength":2,"exclusiveMaximum":5}"#,
    r#"{"type":"string","pattern":"^a","minLength":1}"#,
    r#"{"type":"string","maxLength":2,"enum":["a","ab","abc",1]}"#,
    r#"{"type":"array","minItems":1,"maxItems":2,"uniqueItems":true}"#,
    r#"{"type":"object","minProperties":1,"maxProperties":2}"#,
    r#"{"type":"null","enum":[null,1]}"#,
    r#"{"type":"boolean","const":true}"#,
    r#"{"type":["null","boolean"],"minimum":1,"minLength":1}"#,
    r#"{"enum":[1,"a",null,1.5],"type":"integer"}"#,
    r#"{"const":1,"type":"number"}"#,
    r#"{"type":["null","boolean","integer","number","string","array","object"],"minimum":2,"maxLength":1}"#,
    r#"{"type":["integer","array"],"minimum":2,"minItems":2,"maxLength":0}"#,
    r#"{"type":["object","string"],"maxProperties":0,"pattern":"b"}"#,
    r#"{"type":"integer","format":"date"}"#,
    r#"{"type":"string","format":"email","minLength":3}"#,
    r#"{"type":["integer"],"maximum":1e400}"#,
    r#"{"minimum":3}"#,
    r#"{"minLength":2,"minimum":3,"minItems":1,"minProperties":1}"#,
    r#"{"enum":[1,"a",[1],{"a":1}]}"#,
    r#"{"const":1.0}"#,
    r#"{"multipleOf":2}"#,
    r#"{"pattern":"a$","maxLength":2}"#,
    r#"{"uniqueItems":true}"#,
    r#"{"maxProperties":0,"maxItems":0,"maxLength":0,"maximum":0}"#,
    r#"{"exclusiveMinimum":0,"exclusiveMaximum":1e400}"#,
    r#"{"format":"ipv4"}"#,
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

/// A frame: `type` (if any) first or last, then the body.
fn frame(ty: &str, body: &str, last: bool) -> String {
    if ty.is_empty() {
        format!("{{{body}}}")
    } else if last {
        format!("{{{body},\"type\":{ty}}}")
    } else {
        format!("{{\"type\":{ty},{body}}}")
    }
}

fn frames(t: &mut Tally) {
    // Root-level, member, item and nested placements of every frame; the
    // root's own frame (`LEAD` false) is met by the bare instances.
    let p0 = {
        let mut v = strs(INSTS);
        v.extend(wrapped(&[r#"{"x":{}}"#, "[{}]"]));
        v
    };
    let bare = strs(INSTS);
    let item2 = wrapped(&["[{}]", "[{},{}]"]);
    let pq = wrapped(&[r#"{"q":{}}"#, r#"{"p":{}}"#]);
    let nested = wrapped(&["[[{}]]", r#"{"x":{}}"#]);
    let x_item = wrapped(&[r#"{"x":{}}"#, "[{},{}]"]);
    let x_item1 = wrapped(&[r#"{"x":{}}"#, "[{}]"]);
    let mut n = 0;
    for ty in TYPES {
        for body in BODIES {
            let f = frame(ty, body, false);
            let fl = frame(ty, body, true);
            let f7 = f.replace("#/$defs/s", "#/definitions/s");
            let cases: Vec<(String, &Vec<String>)> = vec![
                (
                    format!(r#"{{"properties":{{"x":{f}}},"items":{f},"$defs":{{"s":{S}}}}}"#),
                    &p0,
                ),
                (
                    format!(r##"{{"$ref":"#/$defs/f","$defs":{{"f":{f},"s":{S}}}}}"##),
                    &bare,
                ),
                (
                    format!(r#"{{"anyOf":[{f},{{"const":"zz"}}],"$defs":{{"s":{S}}}}}"#),
                    &bare,
                ),
                (
                    format!(r#"{{"oneOf":[{f},{{"type":"integer"}}],"$defs":{{"s":{S}}}}}"#),
                    &bare,
                ),
                (format!(r#"{{"not":{f},"$defs":{{"s":{S}}}}}"#), &bare),
                (
                    format!(r#"{{"if":{f},"then":true,"else":false,"$defs":{{"s":{S}}}}}"#),
                    &bare,
                ),
                (format!(r#"{{"contains":{f},"$defs":{{"s":{S}}}}}"#), &item2),
                (
                    format!(
                        r#"{{"additionalProperties":{f},"patternProperties":{{"^p":{f}}},"$defs":{{"s":{S}}}}}"#
                    ),
                    &pq,
                ),
                (
                    format!(
                        r#"{{"allOf":[{f}],"unevaluatedProperties":false,"unevaluatedItems":false,"$defs":{{"s":{S}}}}}"#
                    ),
                    &bare,
                ),
                (
                    format!(
                        r##"{{"items":{{"items":{f}}},"properties":{{"x":{{"$ref":"#/$defs/f"}}}},"$defs":{{"f":{f},"s":{S}}}}}"##
                    ),
                    &nested,
                ),
                (
                    format!(
                        r#"{{"$schema":"https://json-schema.org/draft/2019-09/schema","properties":{{"x":{f}}},"items":[{f}],"additionalItems":{f},"$defs":{{"s":{S}}}}}"#
                    ),
                    &x_item,
                ),
                (
                    format!(
                        r#"{{"$schema":"http://json-schema.org/draft-07/schema#","properties":{{"x":{f7}}},"items":{f7},"definitions":{{"s":{S}}}}}"#
                    ),
                    &x_item1,
                ),
                (
                    format!(r#"{{"properties":{{"x":{fl}}},"items":{fl},"$defs":{{"s":{S}}}}}"#),
                    &x_item1,
                ),
                (
                    format!(
                        r#"{{"anyOf":[{{"properties":{{"x":{f}}},"items":{f}}},{{"const":"zz"}}],"$defs":{{"s":{S}}}}}"#
                    ),
                    &x_item1,
                ),
            ];
            for (s, i) in cases {
                one(t, &s, i);
                n += 1;
            }
        }
    }
    let _ = n;
}

fn scalars(t: &mut Tally) {
    let bare = strs(INSTS);
    let xi = wrapped(&[r#"{"x":{}}"#, "[{}]"]);
    let pq = wrapped(&[r#"{"q":{}}"#, r#"{"p":{}}"#, r#"{"p":{},"q":{}}"#]);
    let items2 = wrapped(&["[{}]", "[{},{}]"]);
    let xy = wrapped(&[r#"{"x":{}}"#, r#"{"y":{}}"#]);
    let names = strs(&[
        "{}",
        r#"{"a":1}"#,
        r#"{"ab":1,"abc":2}"#,
        r#"{"xa":1}"#,
        r#"{"2020-01-01":1}"#,
        r#"{"aa":1,"ab":2,"b":3}"#,
        r#"{"":0}"#,
        "1",
        "[\"a\"]",
    ]);
    let uneval = wrapped(&[r#"{"x":{}}"#, r#"{"a":1,"x":{}}"#, "[1,{}]"]);
    let dep = wrapped(&[r#"{"d":1,"x":{}}"#, r#"{"x":{}}"#]);
    let under = wrapped(&[r#"{"x":{"v":{}}}"#, r#"{"x":[{}]}"#]);
    let i2x = wrapped(&["[{},{}]", r#"{"x":{}}"#]);
    for sc in SCALARS {
        let cases: Vec<(String, &Vec<String>)> = vec![
            (
                format!(r#"{{"properties":{{"x":{sc}}},"items":{sc}}}"#),
                &xi,
            ),
            (
                format!(r#"{{"additionalProperties":{sc},"patternProperties":{{"^p":{sc}}}}}"#),
                &pq,
            ),
            (
                format!(r##"{{"allOf":[{sc},{{"$ref":"#/$defs/s"}}],"$defs":{{"s":{sc}}}}}"##),
                &bare,
            ),
            (format!(r#"{{"anyOf":[{sc},{{"const":"zz"}}]}}"#), &bare),
            (format!(r#"{{"oneOf":[{sc},{{"const":1}}]}}"#), &bare),
            (format!(r#"{{"not":{sc}}}"#), &bare),
            (format!(r#"{{"if":{sc},"then":true,"else":false}}"#), &bare),
            (
                format!(r#"{{"if":{{"type":"string"}},"then":{sc},"else":{{"allOf":[{sc}]}}}}"#),
                &bare,
            ),
            (format!(r#"{{"contains":{sc}}}"#), &items2),
            (
                format!(
                    r##"{{"$ref":"#/$defs/r1","$defs":{{"r1":{{"$ref":"#/$defs/r2"}},"r2":{{"$ref":"#/$defs/s"}},"s":{sc}}}}}"##
                ),
                &bare,
            ),
            (
                format!(
                    r##"{{"properties":{{"x":{{"$ref":"#/$defs/s"}},"y":{{"$ref":"#/$defs/s","minimum":-100}}}},"$defs":{{"s":{sc}}}}}"##
                ),
                &xy,
            ),
            (format!(r#"{{"propertyNames":{sc}}}"#), &names),
            (
                format!(
                    r#"{{"unevaluatedProperties":{sc},"properties":{{"a":true}},"unevaluatedItems":{sc},"prefixItems":[true]}}"#
                ),
                &uneval,
            ),
            (format!(r#"{{"prefixItems":[{sc}],"items":{sc}}}"#), &items2),
            (
                format!(r#"{{"dependentSchemas":{{"d":{{"properties":{{"x":{sc}}}}}}}}}"#),
                &dep,
            ),
            (
                format!(
                    r#"{{"properties":{{"x":{{"type":["object","array"],"properties":{{"v":{sc}}},"items":{sc}}}}}}}"#
                ),
                &under,
            ),
            (
                format!(
                    r#"{{"$schema":"https://json-schema.org/draft/2019-09/schema","items":[{sc}],"additionalItems":{sc},"properties":{{"x":{sc}}}}}"#
                ),
                &i2x,
            ),
            (
                format!(
                    r##"{{"$schema":"http://json-schema.org/draft-07/schema#","items":{sc},"properties":{{"x":{{"$ref":"#/definitions/s"}}}},"definitions":{{"s":{sc}}}}}"##
                ),
                &xi,
            ),
            (
                format!(
                    r##"{{"anyOf":[{{"$ref":"#/$defs/r"}},{{"const":"zz"}}],"$defs":{{"r":{{"$ref":"#/$defs/s"}},"s":{sc}}}}}"##
                ),
                &bare,
            ),
            (
                format!(
                    r#"{{"oneOf":[{{"properties":{{"x":{sc}}},"items":{sc}}},{{"type":"null"}}]}}"#
                ),
                &xi,
            ),
            (format!(r#"{{"not":{{"not":{sc}}}}}"#), &bare),
        ];
        for (s, i) in cases {
            one(t, &s, i);
        }
    }
}

/// `{"<key>":` `n` times around `leaf`, closed.
fn nest(pre: &str, post: &str, n: usize, leaf: &str) -> String {
    let mut s = String::with_capacity((pre.len() + post.len()) * n + leaf.len());
    for _ in 0..n {
        s.push_str(pre);
    }
    s.push_str(leaf);
    for _ in 0..n {
        s.push_str(post);
    }
    s
}

/// The dynamic programs (shallow instances, each level's leaf checked by
/// the resource the dynamic scope picks).
const DY1: &str = r##"{"$id":"https://e/r","$dynamicAnchor":"node","type":["object","integer"],"properties":{"n":{"$ref":"https://e/a"}},"minimum":0,"$defs":{"a":{"$id":"https://e/a","$dynamicAnchor":"node","type":["object","integer"],"properties":{"n":{"$ref":"https://e/b"}},"maximum":8},"b":{"$id":"https://e/b","$dynamicAnchor":"node","type":["object","integer"],"properties":{"n":{"$dynamicRef":"#node"}},"multipleOf":2}}}"##;
const DY2: &str = r##"{"$id":"https://e/w","$dynamicAnchor":"node","$ref":"https://e/t","maximum":5,"$defs":{"t":{"$id":"https://e/t","$dynamicAnchor":"node","type":["object","integer"],"properties":{"n":{"$dynamicRef":"#node"}},"minimum":0}}}"##;
const DY2B: &str = r##"{"$id":"https://e/t","$dynamicAnchor":"node","type":["object","integer"],"properties":{"n":{"$dynamicRef":"#node"}},"minimum":0}"##;
const DY3: &str = r##"{"$schema":"https://json-schema.org/draft/2019-09/schema","$id":"https://e/r","$recursiveAnchor":true,"type":["object","integer"],"properties":{"n":{"$ref":"https://e/a"}},"minimum":0,"$defs":{"a":{"$id":"https://e/a","$recursiveAnchor":true,"type":["object","integer"],"properties":{"n":{"$recursiveRef":"#"}},"maximum":8}}}"##;
const DY4: &str = r##"{"$schema":"https://json-schema.org/draft/2019-09/schema","$id":"https://e/w","$recursiveAnchor":true,"$ref":"https://e/t","maximum":5,"$defs":{"t":{"$id":"https://e/t","$recursiveAnchor":true,"type":["object","integer"],"properties":{"n":{"$recursiveRef":"#"}},"minimum":0}}}"##;
const DY5: &str = r##"{"$id":"https://e/strict","$dynamicAnchor":"node","$ref":"https://e/tree","unevaluatedProperties":false,"$defs":{"tree":{"$id":"https://e/tree","$dynamicAnchor":"node","type":"object","properties":{"d":true,"c":{"type":"array","items":{"$dynamicRef":"#node"}}}}}}"##;
const DY6: &str = r##"{"$id":"https://e/s","$dynamicAnchor":"node","$ref":"https://e/l","unevaluatedItems":false,"$defs":{"l":{"$id":"https://e/l","$dynamicAnchor":"node","type":"array","prefixItems":[{"type":"integer"},{"$dynamicRef":"#node"}]}}}"##;
const DY7: &str = r##"{"$schema":"https://json-schema.org/draft/2019-09/schema","$id":"https://e/strict","$recursiveAnchor":true,"$ref":"https://e/tree","unevaluatedProperties":false,"$defs":{"tree":{"$id":"https://e/tree","$recursiveAnchor":true,"type":"object","properties":{"d":true,"c":{"type":"array","items":{"$recursiveRef":"#"}}}}}}"##;
const DY8: &str = r##"{"$id":"https://e/root","type":"object","properties":{"p":{"$ref":"https://e/a"}},"$defs":{"a":{"$id":"https://e/a","$dynamicAnchor":"node","type":["object","integer"],"properties":{"n":{"$ref":"https://e/b"}},"minimum":0},"b":{"$id":"https://e/b","$dynamicAnchor":"node","type":["object","integer"],"properties":{"n":{"$dynamicRef":"#node"}},"maximum":8}}}"##;
const DY9: &str = r##"{"$id":"https://e/r","$dynamicAnchor":"node","anyOf":[{"$ref":"https://e/a"},{"type":"string"}],"not":{"const":99},"$defs":{"a":{"$id":"https://e/a","$dynamicAnchor":"node","type":["object","integer"],"properties":{"n":{"$dynamicRef":"#node"}},"maximum":5,"minimum":0}}}"##;
const DY10: &str = r##"{"$id":"https://e/r","$dynamicAnchor":"node","oneOf":[{"$ref":"https://e/a"},{"type":"string","minLength":2}],"if":{"$ref":"https://e/a"},"then":{"not":{"$ref":"https://e/b"}},"$defs":{"a":{"$id":"https://e/a","$dynamicAnchor":"node","type":["object","integer","string"],"properties":{"n":{"$dynamicRef":"#node"}},"maximum":5},"b":{"$id":"https://e/b","$dynamicAnchor":"node","type":"object","properties":{"n":{"$dynamicRef":"#node"}},"required":["z"]}}}"##;
const DY11: &str = r##"{"$id":"https://e/r","$dynamicAnchor":"node","type":["object","integer","array"],"minimum":1,"properties":{"n":{"type":["object","integer"],"$dynamicRef":"#node","maximum":6}},"items":{"$ref":"https://e/x"},"$defs":{"x":{"$id":"https://e/x","$dynamicAnchor":"node","type":"object","properties":{"n":{"$dynamicRef":"#node"}},"maxProperties":1}}}"##;
/// Muted from the root: the whole dynamic program inside `anyOf`, `not`
/// and `if`, so that every error runs it in the verdict's evaluator.
const DY12: &str = r##"{"$id":"https://e/m","$dynamicAnchor":"node","anyOf":[{"$ref":"https://e/r"},{"const":"zz"}],"not":{"$ref":"https://e/b"},"if":{"$ref":"https://e/r"},"then":{"minProperties":0},"else":{"type":"integer"},"$defs":{"r":{"$id":"https://e/r","$dynamicAnchor":"node","type":["object","integer"],"properties":{"n":{"$ref":"https://e/a"}},"minimum":0},"a":{"$id":"https://e/a","$dynamicAnchor":"node","type":["object","integer"],"properties":{"n":{"$ref":"https://e/b"}},"maximum":8},"b":{"$id":"https://e/b","$dynamicAnchor":"node","type":["object","integer"],"properties":{"n":{"$dynamicRef":"#node"}},"multipleOf":2,"required":["n"]}}}"##;
/// 2019-09, `$recursiveRef` muted, with `unevaluatedItems`.
const DY13: &str = r##"{"$schema":"https://json-schema.org/draft/2019-09/schema","$id":"https://e/r","$recursiveAnchor":true,"oneOf":[{"$ref":"https://e/l"},{"type":"integer","minimum":0}],"$defs":{"l":{"$id":"https://e/l","$recursiveAnchor":true,"type":"array","items":[{"type":"integer"},{"$recursiveRef":"#"}],"unevaluatedItems":false}}}"##;

fn dynamic(t: &mut Tally) {
    let leaves = [
        "-2",
        "-1",
        "0",
        "1",
        "2",
        "3",
        "6",
        "7",
        "9",
        "10",
        "1.5",
        "\"s\"",
        "\"ss\"",
        "null",
        "{}",
        "{\"z\":1}",
        "[]",
        "99",
    ];
    let chain = |pre: &str, post: &str, outer: (&str, &str)| -> Vec<String> {
        let mut v = Vec::new();
        for k in 0..8 {
            for leaf in leaves {
                v.push(format!(
                    "{}{}{}",
                    outer.0,
                    nest(pre, post, k, leaf),
                    outer.1
                ));
            }
        }
        v
    };
    let n = chain(r#"{"n":"#, "}", ("", ""));
    for s in [DY1, DY2, DY2B, DY3, DY4, DY9, DY10, DY11, DY12] {
        one(t, s, &n);
    }
    let p = chain(r#"{"n":"#, "}", (r#"{"p":"#, "}"));
    one(t, DY8, &p);
    // Trees: `d` and `c` (children), `x` unevaluated.
    let trees = strs(&[
        "{}",
        r#"{"d":1}"#,
        r#"{"d":1,"x":1}"#,
        r#"{"c":[]}"#,
        r#"{"c":[{"d":1}]}"#,
        r#"{"c":[{"d":1,"x":1}]}"#,
        r#"{"c":[{"c":[{"x":1}]}]}"#,
        r#"{"c":[{"c":[{"d":2}]}]}"#,
        r#"{"c":[1]}"#,
        r#"{"c":[{"d":1},{"c":[]}]}"#,
        r#"{"c":[{"d":1},{"c":[{"y":0}]}],"d":0}"#,
        "1",
        "[]",
        "\"s\"",
        r#"{"c":{"d":1}}"#,
        r#"{"c":[{"c":[{"c":[{"c":[{"d":1,"q":2}]}]}]}]}"#,
    ]);
    one(t, DY5, &trees);
    one(t, DY7, &trees);
    let lists = strs(&[
        "[]",
        "[1]",
        "[1,[2]]",
        "[1,[2,[3]]]",
        "[1,[2],3]",
        "[1,[2,3]]",
        "[1,[2,[3],4]]",
        "[\"a\"]",
        "[1,\"a\"]",
        "[1,[]]",
        "[1,[2,[3,[4,[5,6]]]]]",
        "1",
        "-1",
        "{}",
        "[1,[2,[3,[4,[5]]]]]",
    ]);
    one(t, DY6, &lists);
    one(t, DY13, &lists);
    // Round 30's dynamic cases once more on every-type instances.
    let every = strs(INSTS);
    for s in [DY1, DY2, DY3, DY5, DY6, DY8, DY9, DY12, DY13] {
        one(t, s, &every);
    }
}

/// A schema whose evaluation nests with its instance, and the instance
/// shape: `pre` and `post` around a leaf, `n` times, inside `outer`.
pub(crate) struct Deep {
    pub(crate) label: &'static str,
    pub(crate) schema: &'static str,
    pub(crate) pre: &'static str,
    pub(crate) post: &'static str,
    pub(crate) outer: (&'static str, &'static str),
    /// A leaf every level holds (the search for the bound uses it).
    pub(crate) valid: &'static str,
    pub(crate) others: &'static [&'static str],
}

const DEEP: &[Deep] = &[
    Deep {
        label: "N1 object, $ref alone",
        schema: r##"{"type":"object","properties":{"a":{"$ref":"#"}}}"##,
        pre: r#"{"a":"#,
        post: "}",
        outer: ("", ""),
        valid: "{}",
        others: &["1", "null", "{\"a\":1}"],
    },
    Deep {
        label: "N2 types, $ref with type, required",
        schema: r##"{"type":["object","null"],"properties":{"a":{"$ref":"#","type":["object","null","integer"]}},"required":["a"]}"##,
        pre: r#"{"a":"#,
        post: "}",
        outer: ("", ""),
        valid: "null",
        others: &["1", "{}", "\"s\""],
    },
    Deep {
        label: "N3 array items",
        schema: r##"{"type":"array","items":{"$ref":"#"}}"##,
        pre: "[",
        post: "]",
        outer: ("", ""),
        valid: "[]",
        others: &["1", "[1]", "{}"],
    },
    Deep {
        label: "N4 defs, required, scalar member",
        schema: r##"{"$defs":{"n":{"type":"object","properties":{"a":{"$ref":"#/$defs/n"},"v":{"type":"integer","minimum":0}},"required":["v"]}},"$ref":"#/$defs/n"}"##,
        pre: r#"{"v":1,"a":"#,
        post: "}",
        outer: ("", ""),
        valid: r#"{"v":1}"#,
        others: &[r#"{"v":-1}"#, r#"{"v":"s"}"#, "{}", "1"],
    },
    Deep {
        label: "N5 typed allOf frame",
        schema: r##"{"type":"object","properties":{"a":{"allOf":[{"$ref":"#"}],"type":"object"}}}"##,
        pre: r#"{"a":"#,
        post: "}",
        outer: ("", ""),
        valid: "{}",
        others: &["1", "\"s\""],
    },
    Deep {
        label: "N6 anyOf (muted)",
        schema: r##"{"anyOf":[{"type":"object","properties":{"a":{"$ref":"#"}}},{"type":"integer","minimum":0}]}"##,
        pre: r#"{"a":"#,
        post: "}",
        outer: ("", ""),
        valid: "{}",
        others: &["1", "-1", "\"s\""],
    },
    Deep {
        label: "N7 unevaluatedProperties",
        schema: r##"{"type":"object","properties":{"a":{"$ref":"#"}},"unevaluatedProperties":false}"##,
        pre: r#"{"a":"#,
        post: "}",
        outer: ("", ""),
        valid: "{}",
        others: &[r#"{"b":1}"#, "1"],
    },
    Deep {
        label: "N8 2019-09",
        schema: r##"{"$schema":"https://json-schema.org/draft/2019-09/schema","type":"object","properties":{"a":{"$ref":"#"}}}"##,
        pre: r#"{"a":"#,
        post: "}",
        outer: ("", ""),
        valid: "{}",
        others: &["1"],
    },
    Deep {
        label: "N9 draft 7",
        schema: r##"{"$schema":"http://json-schema.org/draft-07/schema#","type":"object","properties":{"a":{"$ref":"#"}}}"##,
        pre: r#"{"a":"#,
        post: "}",
        outer: ("", ""),
        valid: "{}",
        others: &["1"],
    },
    Deep {
        label: "N10 scalar members",
        schema: r##"{"type":["object","integer"],"properties":{"a":{"$ref":"#"},"s":{"type":["string","number"],"minLength":2,"minimum":3}},"minimum":0}"##,
        pre: r#"{"s":"ab","a":"#,
        post: "}",
        outer: ("", ""),
        valid: "1",
        others: &["-1", r#"{"s":1}"#, r#"{"s":"a"}"#, "\"x\""],
    },
    Deep {
        label: "N11 not not",
        schema: r##"{"type":"object","properties":{"a":{"not":{"not":{"$ref":"#"}}}}}"##,
        pre: r#"{"a":"#,
        post: "}",
        outer: ("", ""),
        valid: "{}",
        others: &["1"],
    },
    Deep {
        label: "N12 object, no type",
        schema: r##"{"properties":{"a":{"$ref":"#"}},"minProperties":1}"##,
        pre: r#"{"a":"#,
        post: "}",
        outer: ("", ""),
        valid: "1",
        others: &["{}", "\"s\""],
    },
    Deep {
        label: "DY1 alternating r a b",
        schema: DY1,
        pre: r#"{"n":"#,
        post: "}",
        outer: ("", ""),
        valid: "2",
        others: &["-2", "9", "3", "\"s\""],
    },
    Deep {
        label: "DY2 one resource, wrapper",
        schema: DY2,
        pre: r#"{"n":"#,
        post: "}",
        outer: ("", ""),
        valid: "1",
        others: &["7", "-1"],
    },
    Deep {
        label: "DY2B one resource",
        schema: DY2B,
        pre: r#"{"n":"#,
        post: "}",
        outer: ("", ""),
        valid: "1",
        others: &["-1", "\"s\""],
    },
    Deep {
        label: "DY3 2019-09 alternating",
        schema: DY3,
        pre: r#"{"n":"#,
        post: "}",
        outer: ("", ""),
        valid: "1",
        others: &["-1", "9"],
    },
    Deep {
        label: "DY4 2019-09 one resource",
        schema: DY4,
        pre: r#"{"n":"#,
        post: "}",
        outer: ("", ""),
        valid: "1",
        others: &["7", "-1"],
    },
    Deep {
        label: "DY5 strict tree",
        schema: DY5,
        pre: r#"{"d":1,"c":["#,
        post: "]}",
        outer: ("", ""),
        valid: r#"{"d":1}"#,
        others: &[r#"{"d":1,"x":1}"#, "1"],
    },
    Deep {
        label: "DY7 2019-09 strict tree",
        schema: DY7,
        pre: r#"{"d":1,"c":["#,
        post: "]}",
        outer: ("", ""),
        valid: r#"{"d":1}"#,
        others: &[r#"{"d":1,"x":1}"#, "1"],
    },
    Deep {
        label: "DY8 outermost not the root",
        schema: DY8,
        pre: r#"{"n":"#,
        post: "}",
        outer: (r#"{"p":"#, "}"),
        valid: "2",
        others: &["-1", "9"],
    },
    Deep {
        label: "DY9 muted anyOf",
        schema: DY9,
        pre: r#"{"n":"#,
        post: "}",
        outer: ("", ""),
        valid: "1",
        others: &["\"s\"", "7"],
    },
];

/// The base's verdict on `d`'s valid leaf at nestings 0 to 2600 (each
/// level of these schemas adds two depths or more, so the bound lies
/// below), every 16th, then every nesting in each 16 where the verdict
/// changes: the first nesting found invalid, the last found valid, and
/// how many times the verdict changes on the coarse grid. The last valid
/// nesting is where the depth bound begins to fail the instance.
fn scan(d: &Deep) -> Option<(usize, usize, usize)> {
    let mut reg = json_schema_check::Registry::new();
    let root = reg
        .add("https://jsc.invalid/s.json", d.schema.as_bytes())
        .ok()?;
    let s = json_schema_check::Schema::compile(&reg, root).ok()?;
    let opts = json_schema_check::registry::parse_options().depth_limit(20_000);
    let valid = |n: usize| -> bool {
        let text = format!(
            "{}{}{}",
            d.outer.0,
            nest(d.pre, d.post, n, d.valid),
            d.outer.1
        );
        let doc = json_schema_check::registry::parse_with(text.as_bytes(), &opts).unwrap();
        s.is_valid(doc.root())
    };
    let grid: Vec<(usize, bool)> = (0..=2608).step_by(16).map(|n| (n, valid(n))).collect();
    let (mut first_invalid, mut last_valid, mut changes) = (None, None, 0);
    for w in grid.windows(2) {
        let ((a, va), (b, vb)) = (w[0], w[1]);
        if va == vb {
            continue;
        }
        changes += 1;
        // The verdict changes within (a, b]: find where, nesting by nesting.
        let mut prev = va;
        for n in a + 1..=b {
            let v = valid(n);
            if prev && !v && first_invalid.is_none() {
                first_invalid = Some(n);
            }
            if prev && !v {
                last_valid = Some(n - 1);
            }
            prev = v;
        }
    }
    Some((first_invalid.unwrap_or(0), last_valid.unwrap_or(0), changes))
}

fn deep(t: &mut Tally) {
    deep_on(t, DEEP);
}

pub(crate) fn deep_on(t: &mut Tally, all: &[Deep]) {
    for d in all {
        let mut ns: Vec<usize> = vec![0, 1, 2, 3];
        if let Some((fi, lv, _)) = scan(d) {
            ns.extend(fi.saturating_sub(3)..=fi + 3);
            ns.extend(lv.saturating_sub(4)..=lv + 4);
        }
        ns.extend([
            2040, 2044, 2047, 2048, 2049, 2052, 4090, 4093, 4095, 4096, 4097, 4100,
        ]);
        ns.sort_unstable();
        ns.dedup();
        let mut insts = Vec::new();
        for &n in &ns {
            for leaf in std::iter::once(&d.valid).chain(d.others.iter()) {
                insts.push(format!(
                    "{}{}{}",
                    d.outer.0,
                    nest(d.pre, d.post, n, leaf),
                    d.outer.1
                ));
            }
        }
        let save = std::mem::replace(&mut t.label, format!("deep/{}", d.label));
        one(t, d.schema, &insts);
        t.label = save;
    }
}

pub fn cases32(t: &mut Tally) {
    group(t, "r32 frames (type x body x placement)", frames);
    group(t, "r32 scalars (subschema x placement)", scalars);
    group(t, "r32 dynamic", dynamic);
    group(t, "r32 depth bound", deep);
}

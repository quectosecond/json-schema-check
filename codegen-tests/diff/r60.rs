//! Round 60's hand-written cases: what form j
//! changes. The reporting evaluator's pass over an object's members looks
//! a member up as the verdict's passes do (`find_quick`): a name over 16
//! bytes whose head and tail words agree with a schema name's is compared
//! by words inline (`KeyHead::same_long`) where it was compared as a
//! `str`. And the pass finds a member's index, which the record of
//! evaluated members reads, from what is left of the iterator. These
//! cases give names of 16, 17, 26 and 40 bytes that share their head and
//! tail words and differ inside (at the first byte past the head, the
//! middle, the last byte before the tail), or differ in the head or the
//! tail alone, or in length alone, multi-byte names among them; schema
//! objects of few names and of many (the hashed lookup), with
//! `additionalProperties`, `required`, `patternProperties`,
//! `unevaluatedProperties`, `dependentRequired` and `dependentSchemas`, in
//! every position, in drafts 2020-12, 2019-09 and 7; and instances that
//! hold those names in every order, with values each subschema accepts or
//! refuses.

use super::Tally;
use super::check;
use super::r53::group;

/// The names: pairs that agree in head (first 8 bytes) and tail (last 8)
/// and differ inside, and their near relations.
const LONGS: &[&str] = &[
    "abcdefghijklmnop",                                             // 16: heads alone
    "abcdefghijklmnoX",                                             // 16
    "abcdefghijklmnopq",                                            // 17
    "abcdefghXjklmnopq",           // 17: the byte between head and tail
    "abcdefghijklmnopqrstuvwxyz",  // 26
    "abcdefghijXlmnopqrstuvwxyz",  // 26: middle
    "abcdefghXjklmnopqrstuvwxyz",  // 26: first byte past the head
    "abcdefghijklmnopqXstuvwxyz",  // 26: last byte before the tail
    "abcdefghijklmnopqrstuvwxyZ",  // 26: tail
    "Abcdefghijklmnopqrstuvwxyz",  // 26: head
    "abcdefghijklmnopqrstuvwxyzz", // 27: length
    "0123456789abcdefghijklmnopqrstuvwxyz0123", // 40
    "0123456789abcdefghijKlmnopqrstuvwxyz0123", // 40: middle
    "01234567X9abcdefghijklmnopqrstuvwxyz0123", // 40: past the head
    "0123456789abcdefghijklmnopqrstuvwxX0123", // 39
    "\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}", // 20 bytes
    "\u{e9}\u{e9}\u{e9}\u{e9}\u{e8}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}", // 20: middle
];

/// The names a schema object names (every other name of `LONGS` is not
/// one of its properties).
fn named() -> Vec<Vec<&'static str>> {
    vec![
        vec![LONGS[4]],
        vec![LONGS[4], LONGS[0], LONGS[2]],
        vec![LONGS[4], LONGS[5]],
        vec![LONGS[5], LONGS[8], LONGS[11]],
        vec![LONGS[0], LONGS[2], LONGS[11], LONGS[15]],
        vec![
            LONGS[6], LONGS[7], LONGS[9], LONGS[10], LONGS[12], LONGS[13],
        ],
        LONGS.iter().step_by(2).copied().collect(),
    ]
}

/// A subschema for the i-th name: each refuses something another accepts.
fn sub(i: usize) -> &'static str {
    [
        "{\"type\":\"integer\"}",
        "{\"type\":\"string\"}",
        "{\"const\":1}",
        "{\"type\":\"boolean\"}",
        "{\"minimum\":2}",
    ][i % 5]
}

fn props(names: &[&str], many: bool) -> String {
    let mut v: Vec<String> = names
        .iter()
        .enumerate()
        .map(|(i, n)| format!("\"{n}\":{}", sub(i)))
        .collect();
    if many {
        // Enough names that the lookup is hashed.
        for k in 0..14 {
            v.push(format!("\"k{k}\":{}", sub(k + 1)));
        }
    }
    format!("{{{}}}", v.join(","))
}

/// Schema objects over `names` with the member keywords around them.
fn objects(names: &[&str], many: bool) -> Vec<String> {
    let p = props(names, many);
    let req: Vec<String> = names.iter().take(2).map(|n| format!("\"{n}\"")).collect();
    let req = req.join(",");
    let first = names[0];
    vec![
        format!(r#"{{"properties":{p}}}"#),
        format!(r#"{{"properties":{p},"additionalProperties":false}}"#),
        format!(r#"{{"type":"object","properties":{p},"additionalProperties":{{"type":"null"}}}}"#),
        format!(r#"{{"properties":{p},"required":[{req}]}}"#),
        format!(
            r#"{{"type":"object","properties":{p},"required":[{req}],"additionalProperties":false}}"#
        ),
        format!(
            r#"{{"properties":{p},"patternProperties":{{"^abc":{{"type":"integer"}},"Z$":{{"const":1}}}}}}"#
        ),
        format!(
            r#"{{"properties":{p},"patternProperties":{{"^0":true}},"additionalProperties":false}}"#
        ),
        format!(r#"{{"properties":{p},"unevaluatedProperties":false}}"#),
        format!(
            r#"{{"allOf":[{{"properties":{p}}}],"unevaluatedProperties":{{"type":"string"}}}}"#
        ),
        format!(
            r#"{{"properties":{p},"dependentRequired":{{"{first}":["{}"]}}}}"#,
            LONGS[5]
        ),
        format!(
            r#"{{"properties":{p},"dependentSchemas":{{"{first}":{{"required":["{}"]}}}}}}"#,
            LONGS[8]
        ),
        format!(r#"{{"properties":{p},"propertyNames":{{"maxLength":26}}}}"#),
    ]
}

/// Every position a schema object `x` can take.
fn parents(x: &str) -> Vec<String> {
    vec![
        x.to_string(),
        format!(r#"{{"properties":{{"o":{x}}}}}"#),
        format!(r#"{{"items":{x}}}"#),
        format!(r#"{{"anyOf":[{x},{{"type":"array"}}]}}"#),
        format!(r#"{{"oneOf":[{x},{{"required":["zz"]}}]}}"#),
        format!(r#"{{"not":{x}}}"#),
        format!(r#"{{"if":{x},"then":{{"minProperties":2}},"else":{{"maxProperties":1}}}}"#),
        format!(r##"{{"$ref":"#/$defs/x","$defs":{{"x":{x}}}}}"##),
        format!(r#"{{"additionalProperties":{x}}}"#),
        format!(r#"{{"properties":{{"a":true}},"unevaluatedProperties":{x}}}"#),
    ]
}

fn values() -> [&'static str; 6] {
    ["1", "\"s\"", "true", "null", "3", "{}"]
}

/// Instances: each name alone with each value; pairs in both orders; all
/// the names at once (several value mixes); short names beside long
/// ones; wrapped as a member, an item and nested.
fn instances() -> Vec<String> {
    let mut objs: Vec<String> = vec!["{}".to_string()];
    for n in LONGS {
        for v in values() {
            objs.push(format!(r#"{{"{n}":{v}}}"#));
        }
    }
    for (i, a) in LONGS.iter().enumerate() {
        for b in LONGS.iter().skip(i + 1).step_by(3) {
            objs.push(format!(r#"{{"{a}":1,"{b}":"s"}}"#));
            objs.push(format!(r#"{{"{b}":1,"{a}":"s"}}"#));
        }
    }
    for (k, v) in values().iter().enumerate() {
        let all: Vec<String> = LONGS.iter().map(|n| format!("\"{n}\":{v}")).collect();
        objs.push(format!("{{{}}}", all.join(",")));
        let mixed: Vec<String> = LONGS
            .iter()
            .enumerate()
            .map(|(i, n)| format!("\"{n}\":{}", values()[(i + k) % 6]))
            .collect();
        objs.push(format!("{{{}}}", mixed.join(",")));
        let rev: Vec<String> = LONGS.iter().rev().map(|n| format!("\"{n}\":{v}")).collect();
        objs.push(format!("{{{}}}", rev.join(",")));
    }
    for n in LONGS.iter().step_by(4) {
        objs.push(format!(r#"{{"a":1,"{n}":1,"k3":"s","zz":null}}"#));
        objs.push(format!(r#"{{"k0":1,"k1":"s","{n}":true,"k13":3}}"#));
    }
    let mut v = objs.clone();
    for x in objs.iter().step_by(5) {
        v.push(format!(r#"{{"o":{x}}}"#));
        v.push(format!("[{x},{x}]"));
        v.push(format!(r#"{{"a":1,"o":{x},"{}":{x}}}"#, LONGS[4]));
    }
    v.push("1".to_string());
    v.push("[]".to_string());
    v
}

fn positions(t: &mut Tally) {
    let ii = instances();
    for names in named() {
        for many in [false, true] {
            for x in objects(&names, many) {
                for s in parents(&x) {
                    check(t, &[("https://jsc.invalid/s.json", &s)], &ii);
                }
            }
        }
    }
}

/// Drafts 2019-09 and 7, where they have the positions.
fn drafts(t: &mut Tally) {
    let ii = instances();
    for names in named() {
        for many in [false, true] {
            let p = props(&names, many);
            let first = names[0];
            for s in [
                format!(
                    r#"{{"$schema":"https://json-schema.org/draft/2019-09/schema","properties":{p},"additionalProperties":false}}"#
                ),
                format!(
                    r#"{{"$schema":"https://json-schema.org/draft/2019-09/schema","properties":{p},"unevaluatedProperties":false}}"#
                ),
                format!(
                    r#"{{"$schema":"https://json-schema.org/draft/2019-09/schema","properties":{{"o":{{"properties":{p},"required":["{first}"]}}}}}}"#
                ),
                format!(
                    r#"{{"$schema":"http://json-schema.org/draft-07/schema#","properties":{p},"additionalProperties":false}}"#
                ),
                format!(
                    r#"{{"$schema":"http://json-schema.org/draft-07/schema#","properties":{p},"dependencies":{{"{first}":["{}"]}}}}"#,
                    LONGS[5]
                ),
                format!(
                    r##"{{"$schema":"http://json-schema.org/draft-07/schema#","properties":{{"o":{{"$ref":"#/definitions/x"}}}},"definitions":{{"x":{{"properties":{p},"required":["{first}"]}}}}}}"##
                ),
            ] {
                check(t, &[("https://jsc.invalid/s.json", &s)], &ii);
            }
        }
    }
}

pub fn cases60(t: &mut Tally) {
    group(t, "r60 long names in every position", positions);
    group(t, "r60 long names, drafts 2019-09 and 7", drafts);
}

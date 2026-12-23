//! The depth bound (`validate::MAX_DEPTH`): no instance is valid whose
//! evaluation cut a subschema off there, whatever keyword it was cut off
//! under, and every way to validate gives the same verdict.

use json_schema_check::validate::MAX_DEPTH;
use json_schema_check::{Format, Options, Registry, Schema};
use smalti_json::Value;

#[path = "shared/bound.rs"]
mod shared;
use shared::{defs, instance, nested, parse, reference, wrapped, Known, Rng};

const DEEP: &str = "evaluation nested deeper than 4096 (a reference loop?)";

/// `f` on a thread with the stack an evaluation to the bound needs.
fn deep(f: impl FnOnce() + Send + 'static) {
    let thread = std::thread::Builder::new().stack_size(512 << 20);
    thread.spawn(f).unwrap().join().unwrap();
}

/// [`verdict`] of `instance` under `schema`.
fn decide(schema: &str, instance: &str) -> (bool, bool) {
    let mut reg = Registry::new();
    let doc = reg.add("file:///s.json", schema.as_bytes()).unwrap();
    let s = Schema::compile(&reg, doc).unwrap();
    verdict(&s, parse(instance).root())
}

/// The verdict, once every way to validate has given the same: the verdict
/// alone, every error, the annotations with and without errors, and the
/// output formats; and whether an error says that the bound was met.
fn verdict(s: &Schema<'_>, v: Value<'_>) -> (bool, bool) {
    let valid = s.is_valid(v);
    let mut depth = false;
    for (all_errors, formats) in [(true, false), (true, true), (false, true), (false, false)] {
        let opts = Options {
            all_errors,
            formats,
        };
        let out = s.validate_with(v, opts);
        assert_eq!(
            out.valid, valid,
            "all_errors {all_errors}, formats {formats}"
        );
        assert_eq!(out.errors.is_empty(), valid);
        assert!(valid || out.formats.is_empty());
        if all_errors {
            depth |= out.errors.iter().any(|e| e.message().contains(DEEP));
        }
        for format in [Format::Flag, Format::Basic] {
            let mut text = Vec::new();
            out.write_standard(format, &mut text);
            let text = String::from_utf8(text).unwrap();
            assert_eq!(parse(&text).root().get("valid").as_bool(), Some(valid));
        }
    }
    assert!(!(valid && depth));
    (valid, depth)
}

/// Random schemas and instances against the reference, entered at each of
/// the last depths before the bound and far from it. Valid only what is
/// valid whatever a subschema cut off would have come to; exactly what is
/// valid where nothing is cut off; and an instance refused for the bound
/// says so.
#[test]
fn random_schemas_against_the_reference() {
    let count = |name: &str, or: usize| std::env::var(name).map_or(or, |n| n.parse().unwrap());
    let schemas = count("JSC_BOUND_SCHEMAS", 300);
    let seed = count("JSC_BOUND_SEED", 1) as u64;
    std::thread::scope(|s| {
        for seed in seed..seed + 4 {
            let thread = std::thread::Builder::new().stack_size(512 << 20);
            thread
                .spawn_scoped(s, move || random(schemas, seed))
                .unwrap();
        }
    });
}

fn random(schemas: usize, seed: u64) {
    // Runs, those that met the bound, those of them that are valid, those
    // refused although the reference knows them valid, and those decided by
    // a test made before the subschema was cut off.
    let (mut runs, mut met, mut held, mut coarse, mut early) = (0, 0, 0, 0, 0);
    let mut r = Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
    for _ in 0..schemas {
        let defs = defs(&mut r);
        let texts = [false, true].map(|odd| wrapped(&defs, odd));
        let mut reg = Registry::new();
        let docs = [0, 1].map(|i| {
            let uri = format!("file:///{i}.json");
            reg.add(&uri, texts[i].as_bytes()).unwrap()
        });
        let compiled = docs.map(|doc| Schema::compile(&reg, doc).unwrap());
        let schema = parse(&texts[0]);
        for _ in 0..4 {
            let inner = instance(&mut r, 3);
            for depth in (MAX_DEPTH - 9..MAX_DEPTH).chain([3]) {
                let Some((known, cut, further)) = reference(&schema, &inner, depth) else {
                    continue;
                };
                let (text, odd) = nested(&inner, depth);
                let doc = parse(&text);
                let s = &compiled[usize::from(odd)];
                let at = || format!("{inner} at {depth}: {known:?}, {further:?}\n{defs}");
                let run = std::panic::AssertUnwindSafe(|| verdict(s, doc.root()));
                let got = std::panic::catch_unwind(run);
                let (valid, says) = got.unwrap_or_else(|_| panic!("{}", at()));
                runs += 1;
                if !cut {
                    assert_eq!(valid, known == Known::True, "{}", at());
                    assert!(!says, "{}", at());
                    continue;
                }
                met += 1;
                held += usize::from(valid);
                if valid && known != Known::True {
                    assert_eq!(further, Known::True, "{}", at());
                    early += 1;
                }
                coarse += usize::from(!valid && known == Known::True);
                if !valid && known == Known::Unknown {
                    assert!(says || further == Known::False, "{}", at());
                }
            }
        }
    }
    println!(
        "{schemas} schemas, seed {seed}: {runs} runs, {met} met the bound: {held} valid, {coarse} refused though known to be valid, {early} valid by a test made earlier"
    );
    assert!(
        met > runs / 20 && held > 0 && coarse > 0,
        "too few of a kind"
    );
}

/// `n`: an object whose member `a` is `n` again, six levels of evaluation
/// deeper: every nesting of `a` satisfies it, and past 682 levels, well
/// inside the parser's own limit, the bound cuts it off.
const N: &str = r##""n":{"allOf":[{"allOf":[{"allOf":[{"allOf":[{"properties":{"a":{"$ref":"#/$defs/n"}}}]}]}]}]}"##;

/// A subschema cut off under each keyword that inverts or counts results,
/// on both sides of the bound: `n` holds, so none of these does, and it must
/// not begin to where `n` is cut off. `@` is `n`, and the instance (`^`) is
/// nested below what each keyword needs.
#[test]
fn a_cut_off_subschema_satisfies_no_keyword() {
    const INVERTED: &[(&str, &str)] = &[
        (r#""not":@"#, "^"),
        (r#""if":@,"then":false"#, "^"),
        (r#""if":{"not":@},"else":false"#, "^"),
        (r#""if":{"not":@},"then":true,"else":{"not":@}"#, "^"),
        (r#""oneOf":[@,true]"#, "^"),
        (r#""oneOf":[true,@]"#, "^"),
        (r#""contains":@,"minContains":0,"maxContains":0"#, "[^]"),
        (r#""contains":@,"maxContains":1"#, "[^,^]"),
        (r#""contains":{"not":@}"#, "[^]"),
        (r#""not":{"allOf":[true,@]}"#, "^"),
        (r#""not":{"anyOf":[false,@]}"#, "^"),
        (r#""not":{"oneOf":[false,@]}"#, "^"),
        (r#""not":{"if":true,"then":@}"#, "^"),
        (r#""not":{"properties":{"b":@}}"#, r#"{"b":^}"#),
        (
            r#""not":{"required":["b"],"properties":{"b":@}}"#,
            r#"{"b":^}"#,
        ),
        (r#""not":{"patternProperties":{"^b":@}}"#, r#"{"b":^}"#),
        (r#""not":{"additionalProperties":@}"#, r#"{"b":^}"#),
        (r#""not":{"dependentSchemas":{"a":@}}"#, "^"),
        (r#""not":{"items":@}"#, "[^]"),
        (r#""not":{"prefixItems":[@]}"#, "[^]"),
        (r#""not":{"contains":@}"#, "[^]"),
        (r#""not":{"unevaluatedItems":@}"#, "[^]"),
        (r#""not":{"unevaluatedProperties":@}"#, r#"{"b":^}"#),
        (r##""not":{"$dynamicRef":"#n"}"##, "^"),
        (r#""not":{"not":{"not":@}}"#, "^"),
        (r#""oneOf":[{"not":{"oneOf":[@,true]}},true]"#, "^"),
        (r#""not":{"if":{"not":@},"then":false}"#, "^"),
    ];
    deep(|| {
        // `n` alone and inverted twice, which find the bound.
        let bound = |schema: &str| {
            let at = |k: usize| decide(schema, &chain(k));
            let first = (600..800).find(|&k| !at(k).0).expect("the bound");
            assert_eq!(at(first), (false, true));
            assert_eq!((at(1), at(first + 100)), ((true, false), (false, true)));
            first
        };
        let n = r##"{"$ref":"#/$defs/n"}"##;
        assert_eq!(
            bound(&format!("{{\"$ref\":\"#/$defs/n\",\"$defs\":{{{N}}}}}")),
            682
        );
        assert_eq!(
            bound(&format!("{{\"not\":{{\"not\":{n}}},\"$defs\":{{{N}}}}}")),
            682
        );
        let dynamic = N.replacen('{', r#"{"$dynamicAnchor":"n","#, 1);
        for (schema, instance) in INVERTED {
            let schema = format!("{{{},\"$defs\":{{{dynamic}}}}}", schema.replace('@', n));
            for k in [
                0, 1, 2, 100, 600, 678, 679, 680, 681, 682, 683, 684, 700, 1000,
            ] {
                let (valid, says) = decide(&schema, &instance.replace('^', &chain(k)));
                assert!(!valid, "{k} levels: {schema}");
                // The report names the bound where it was met, and only there.
                assert!(k > 677 || !says, "{k} levels: {schema}");
                assert!(k < 684 || says, "{k} levels: {schema}");
            }
        }
    });
}

/// `n`'s instance: `k` objects in one another's member `a`.
fn chain(k: usize) -> String {
    format!("{}1{}", r#"{"a":"#.repeat(k), "}".repeat(k))
}

/// A schema of an ordinary shape, a tree's node behind a few `$ref`s, under
/// `not`: the trees that satisfy it are refused whatever their depth, and
/// one that does not is let through while the bound is not met.
#[test]
fn a_tree_under_not() {
    let schema = r##"{"not":{"$ref":"#/$defs/tree"},"$defs":{
        "tree":{"type":"object","properties":{"child":{"$ref":"#/$defs/opt"}}},
        "opt":{"anyOf":[{"type":"null"},{"$ref":"#/$defs/wrap"}]},
        "wrap":{"allOf":[{"$ref":"#/$defs/tree"}]}}}"##;
    let tree =
        |k: usize, leaf: &str| format!("{}{leaf}{}", r#"{"child":"#.repeat(k), "}".repeat(k));
    deep(move || {
        for (k, bad, says) in [(1, true, false), (500, true, false), (700, false, true)] {
            assert_eq!(
                decide(schema, &tree(k, "null")),
                (false, says),
                "{k} levels"
            );
            assert_eq!(decide(schema, &tree(k, "1")).0, bad, "{k} levels");
        }
    });
}

/// References that consume nothing of the instance meet the bound whatever
/// the instance is: they are refused under every keyword.
#[test]
fn a_reference_loop_satisfies_no_keyword() {
    const LOOPS: &[&str] = &[
        r##"{"$ref":"#"}"##,
        r##"{"not":{"$ref":"#"}}"##,
        r##"{"not":{"not":{"$ref":"#"}}}"##,
        r##"{"not":{"$ref":"#/$defs/l"},"$defs":{"l":{"allOf":[{"$ref":"#/$defs/l"},{"$ref":"#/$defs/l"}]}}}"##,
        r##"{"not":{"$ref":"#/$defs/l"},"$defs":{"l":{"$ref":"#/$defs/l"}}}"##,
        r##"{"not":{"$ref":"#/$defs/l"},"$defs":{"l":{"$ref":"#/$defs/m"},"m":{"$ref":"#/$defs/l"}}}"##,
        r##"{"if":{"$ref":"#"},"else":true}"##,
        r##"{"if":{"$ref":"#"},"then":false}"##,
        r##"{"oneOf":[{"$ref":"#"},true]}"##,
        r##"{"not":{"oneOf":[true,{"$ref":"#"}]}}"##,
        r##"{"$dynamicAnchor":"n","not":{"$dynamicRef":"#n"}}"##,
        r##"{"$schema":"https://json-schema.org/draft/2019-09/schema","not":{"$recursiveRef":"#"}}"##,
        r##"{"$schema":"http://json-schema.org/draft-07/schema#","not":{"$ref":"#"}}"##,
        // The bound's price: one branch holds, and the instance is refused,
        // because the verdict meets the other first.
        r##"{"anyOf":[{"$ref":"#"},true]}"##,
        // On an object with a member `a`, or an array with an item.
        r##"{"$ref":"#/$defs/o","$defs":{"o":{"not":{"dependentSchemas":{"a":{"$ref":"#/$defs/o"}}}}}}"##,
        r##"{"not":{"propertyNames":{"$ref":"#/$defs/l"}},"$defs":{"l":{"not":{"$ref":"#/$defs/l"}}}}"##,
        r##"{"not":{"contains":{"$ref":"#/$defs/l"}},"$defs":{"l":{"not":{"$ref":"#/$defs/l"}}}}"##,
        r##"{"contains":{"$ref":"#/$defs/l"},"minContains":0,"maxContains":0,"$defs":{"l":{"$ref":"#/$defs/l"}}}"##,
    ];
    deep(|| {
        for (i, schema) in LOOPS.iter().enumerate() {
            let instances: &[&str] = match i {
                14 | 15 => &[r#"{"a":1}"#],
                16 | 17 => &["[1]", "[1,2]"],
                _ => &["1", "\"x\"", "[1]", r#"{"a":1}"#],
            };
            for v in instances {
                assert_eq!(decide(schema, v), (false, true), "{v}: {schema}");
            }
        }
        // The loop never entered by the verdict, and entered by the run that
        // collects annotations: they agree.
        let schema = r##"{"anyOf":[true,{"$ref":"#"}]}"##;
        assert_eq!(decide(schema, "1"), (true, false));
    });
}

/// Loops that meet the bound twice at every level: the verdict stops at the
/// first time. (A report goes on, for every error, and is not asked for.)
#[test]
fn a_branching_loop_ends() {
    const LOOPS: &[&str] = &[
        r##"{"anyOf":[{"$ref":"#"},{"$ref":"#"}]}"##,
        r##"{"oneOf":[{"$ref":"#"},{"$ref":"#"}]}"##,
        r##"{"not":{"allOf":[{"$ref":"#"},{"$ref":"#"}]}}"##,
        r##"{"if":{"$ref":"#"},"then":{"$ref":"#"},"else":{"$ref":"#"}}"##,
    ];
    deep(|| {
        for schema in LOOPS {
            let mut reg = Registry::new();
            let doc = reg.add("file:///s.json", schema.as_bytes()).unwrap();
            let s = Schema::compile(&reg, doc).unwrap();
            assert!(!s.is_valid(parse("1").root()), "{schema}");
        }
    });
}

//! Where generated code and the runtime differ (`apart_list.rs`): generated
//! code calls the instance valid, which it is, and the runtime refuses it,
//! its report of every error naming the depth bound; never the other way
//! round, and nowhere before the level the list gives. In one module `is_valid` and
//! `validate` then say valid, and `validate_with` with `format` annotations,
//! which is the runtime's, does not. Everywhere else in these tests the two
//! must agree (`tests/diff.rs`, `tests/near.rs`).
//!
//! A runtime that passes over a branch that can give no annotation, as the
//! generator does, would agree here too, and empty the list's last column.

use jsc_codegen_tests::apart::APART as GENERATED;
use jsc_codegen_tests::report::{ALL_OPTIONS, differs, render};
use json_schema_check::registry::{parse_options, parse_with};
use json_schema_check::{Output, Registry, Schema};

include!("../apart_list.rs");

/// The report names the depth bound.
fn names_the_bound(o: &Output<'_, '_>) -> bool {
    let deep = "evaluation nested deeper than";
    o.errors.iter().any(|e| e.message().contains(deep))
}

fn run() {
    let opts = parse_options().depth_limit(20_000);
    assert_eq!(APART.len(), GENERATED.len(), "the build script's list");
    for ((name, schema, first), g) in APART.iter().zip(GENERATED) {
        let mut reg = Registry::new();
        let uri = format!("https://example.invalid/apart/{name}.json");
        let root = reg.add(&uri, schema.as_bytes()).unwrap();
        let s = Schema::compile(&reg, root).unwrap();
        let at = first.unwrap_or(700);
        for n in [0, 1, 2, 500, at.saturating_sub(1), at, at + 1, 1400] {
            let text = format!("{}1{}", r#"{"a":"#.repeat(n), "}".repeat(n));
            let doc = parse_with(text.as_bytes(), &opts).unwrap();
            let v = doc.root();
            assert!((g.is_valid)(v), "{name} at {n}: every instance is valid");
            let parts = first.is_some_and(|first| n >= first);
            assert_eq!(!s.is_valid(v), parts, "{name} at {n}: the runtime refuses");
            if !parts {
                assert_eq!(differs(g, &s, v, false), None, "{name} at {n}");
                continue;
            }
            assert!((g.validate)(v).valid, "{name} at {n}: validate");
            for o in ALL_OPTIONS {
                let (own, runtime) = ((g.validate_with)(v, o), s.validate_with(v, o));
                let at = format!("{name} at {n}, {o:?}");
                // Stopped at the first failure, a report says only that the
                // instance is not valid.
                assert!(!runtime.valid, "{at}");
                assert_eq!(names_the_bound(&runtime), o.all_errors, "{at}");
                assert_eq!(own.valid, !o.formats, "{at}");
                if o.formats {
                    assert_eq!(render(&own), render(&runtime), "{at}");
                }
            }
        }
    }
}

#[test]
fn generated_code_is_right_where_the_runtime_met_the_bound() {
    std::thread::Builder::new()
        .stack_size(1 << 30)
        .spawn(run)
        .unwrap()
        .join()
        .unwrap();
}

//! The JSON-Schema-Test-Suite through generated code (`CODEGEN.md`, "10.3
//! and 10.4"): every group's generated verdict and reports, under every
//! `Options`, against the runtime's, on every test's instance as
//! smalti-json's defaults parse it and with its literals, and the count that
//! agrees with the suite. The runtime's own
//! agreement with the suite, and its skip lists, are the root's
//! `tests/suite.rs`; generated code agreeing with the runtime everywhere
//! inherits it.

use jsc_codegen_tests::report::differs;
use jsc_codegen_tests::suite::SUITE;
use json_schema_check::Schema;

include!("../suite_list.rs");

#[test]
fn suite_through_generated_code() {
    std::thread::Builder::new()
        .stack_size(512 << 20)
        .spawn(run)
        .unwrap()
        .join()
        .unwrap();
}

fn run() {
    let docs = suite_documents();
    if docs.is_empty() {
        eprintln!("data/suite is absent (tools/fetch_suite.sh): the suite is not run");
        return;
    }
    let (mut groups, mut generated, mut cases, mut as_suite) = (0, 0, 0, 0);
    let mut differ = Vec::new();
    for (k, file, doc) in &docs {
        let (draft, dialect, _) = SUITE_DRAFTS[*k];
        for group in doc.root().array_iter() {
            let gdesc = group.get("description").as_str().unwrap();
            let (reg, root) = suite_registry(group);
            let runtime = Schema::compile_as(&reg, root, dialect);
            let verdict = SUITE[groups];
            groups += 1;
            let (s, f) = match (&runtime, verdict) {
                (Ok(s), Some(f)) => (s, f),
                (Err(_), None) => continue,
                (r, _) => panic!(
                    "{draft}/{file}: {gdesc}: the runtime {} the schema, the generator {}",
                    if r.is_ok() { "compiles" } else { "refuses" },
                    if verdict.is_some() {
                        "writes it"
                    } else {
                        "refuses it"
                    }
                ),
            };
            generated += 1;
            for test in group.get("tests").array_iter() {
                let tdesc = test.get("description").as_str().unwrap();
                let data = test.get("data");
                let plain = json_schema_check::registry::parse(&data.to_json_bytes()).unwrap();
                cases += 1;
                for (form, v) in [("parsed", plain.root()), ("with literals", data)] {
                    if let Some(how) = differs(&f, s, v, false) {
                        differ.push(format!("{draft}/{file}: {gdesc}: {tdesc} ({form}): {how}"));
                    }
                }
                if (f.is_valid)(plain.root()) == test.get("valid").as_bool().unwrap() {
                    as_suite += 1;
                }
            }
        }
    }
    assert_eq!(groups, SUITE.len(), "the build script's groups");
    println!(
        "suite through generated code: {groups} groups, {generated} generated, {cases} cases, \
         {as_suite} as the suite expects, {} differing from the runtime",
        differ.len()
    );
    assert!(differ.is_empty(), "{}", differ.join("\n"));
}

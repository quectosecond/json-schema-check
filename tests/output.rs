//! JSON Schema 2020-12's standard output formats (`Output::write_standard`),
//! checked against the JSON-Schema-Test-Suite's output tests
//! (`output-tests/draft2020-12/`):
//! - every case of `content/` (but those listed in `SKIP`, with the
//!   reason): the "basic" output of its instance must validate against the
//!   case's output schema;
//! - the output, "basic" and "flag", of every case of the validation suite
//!   (`tests/draft2020-12/`, the files `tests/suite.rs` runs) must validate
//!   against the specification's output schema (`output-schema.json`), so
//!   that every kind of error the validator reports is written in a form
//!   other tools can read.
//!
//! The test is in `shared/output.rs`, because generated code's output is put
//! to it too (`codegen-tests/tests/reports.rs`).
//!
//! Skipped with a message when `data/suite` is absent (`tools/fetch_suite.sh`).

use std::path::Path;

#[path = "shared/output.rs"]
mod shared;
#[path = "shared/side.rs"]
#[allow(dead_code)]
mod side;

#[test]
fn standard_output() {
    std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(|| {
            let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/suite");
            shared::run(&dir, &side::Runtime);
        })
        .unwrap()
        .join()
        .unwrap();
}

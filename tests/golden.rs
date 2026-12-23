//! The validator's output, pinned by two hashes: every error with its four
//! fields, the first-failure mode, and the `format` annotations, in the
//! order they are reported. A change to the evaluator must leave it as it
//! is, or change the hash on purpose and say why in its commit. The dump and
//! the hashes are in `shared/golden.rs`, because generated code must give the
//! same ones (`codegen-tests/tests/reports.rs`).
//!
//! What is run (each instance in all four combinations of `Options`, and
//! through `is_valid`), for the first hash:
//! - every case of the JSON-Schema-Test-Suite's draft 2020-12 that
//!   `tests/suite.rs` runs but `optional/cross-draft.json`, against its own
//!   schema;
//! - every test schema, and every test instance, against the draft 2020-12
//!   metaschema (the instances are mostly not schemas, which gives many
//!   errors through `$dynamicRef` and `unevaluatedProperties`);
//! - the cases of `shared/golden.rs`, written for what the suite's single-error cases
//!   leave out: several errors from one subschema, in-place subschemas that
//!   fail beside `unevaluated*`, `format` annotations under every
//!   applicator, and the evaluation depth's bound.
//!
//! and for the second, the same for every case of drafts 2019-09 and 7
//! that `tests/suite.rs` runs, against their own metaschemas, and for
//! 2020-12's `optional/cross-draft.json`.
//!
//! Skipped with a message when `data/suite` is absent (`tools/fetch_suite.sh`).
//! `JSC_GOLDEN_DUMP=<file>` also writes the texts that are hashed (the
//! second to `<file>.drafts`), to compare two builds line by line.

use std::path::Path;

#[path = "shared/golden.rs"]
mod shared;
#[path = "shared/side.rs"]
#[allow(dead_code)]
mod side;

fn run() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/suite");
    if !dir.join("tests/draft2020-12").is_dir() {
        eprintln!("golden: data/suite is missing; run tools/fetch_suite.sh first. Skipped.");
        return;
    }
    let out = shared::dump(&dir, &side::Runtime);
    shared::check(&out, "", shared::EXPECTED);
    let out = shared::dump_drafts(&dir, &side::Runtime);
    shared::check(&out, ".drafts", shared::EXPECTED_DRAFTS);
}

#[test]
fn output_is_unchanged() {
    // Deep evaluation recursion; the default test thread stack is small.
    std::thread::Builder::new()
        .stack_size(512 << 20)
        .spawn(run)
        .unwrap()
        .join()
        .unwrap();
}

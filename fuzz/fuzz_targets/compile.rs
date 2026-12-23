//! `compile`: any bytes as a schema (with documents beside it, `src/case.rs`),
//! or a generated one: parsed, compiled as each of the three drafts and
//! checked against its metaschema, as the command line does, on the stack
//! libFuzzer's own thread has (8 MiB): a schema or an error that says
//! something, never a panic, an overflow, a hang or a gigabyte. The schema's
//! own `$schema` decides over the dialect named; what compiles gives a few
//! small instances one verdict both ways; and a schema its metaschema takes
//! is refused only for what no metaschema sees (a reference, a pattern).
#![no_main]

use json_schema_check_fuzz::{case::Case, check};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Some(case) = Case::decode(data) {
        check::compile(&case);
    }
});

//! `codegen`: a schema and a few instances (`src/case.rs`), the design by the
//! mode byte's upper bits. The generator writes a module exactly where the
//! runtime compiles the schema, the same text twice, and its own reading back
//! of the text finds the tree it printed (`src/codegen/read.rs`; an error
//! otherwise). The tree, evaluated on each instance as
//! `codegen-tests/tests/trees.rs` does, gives the runtime's verdict, or
//! leaves it to the runtime. No module is compiled: what rustc makes of the
//! text is `codegen-tests`' to check.
#![no_main]

use json_schema_check_fuzz::case::Case;
use json_schema_check_fuzz::{check, on_big_stack};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Some(case) = Case::decode(data) {
        on_big_stack(move || check::codegen(&case));
    }
});

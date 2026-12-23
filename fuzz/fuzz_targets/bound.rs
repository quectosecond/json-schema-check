//! `bound`: schemas and instances that meet the depth bound
//! (`validate::MAX_DEPTH`): recursive schemas on instances nested up to 3,000
//! levels, and references that come back without consuming the instance
//! (`src/generate.rs`, `deep`; a written input as `src/case.rs` reads it).
//! `is_valid`, `validate_with` under every `Options` and the generator's tree
//! give one verdict there too. And against a slow validator that has no bound
//! (`src/reference.rs`): the same verdict where evaluation stays within the
//! bound; past it, never valid where the reference says invalid.
#![no_main]

use json_schema_check_fuzz::case::Case;
use json_schema_check_fuzz::{check, on_big_stack};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Some(case) = Case::decode_deep(data) {
        on_big_stack(move || check::bound(&case));
    }
});

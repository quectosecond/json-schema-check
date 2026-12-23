//! `validate`: a schema and a few instances, written in the input or generated
//! from it (`src/case.rs`). No panic, no overflow, no hang; `is_valid`,
//! `validate` and `validate_with` under every `Options` give one verdict, an
//! invalid instance has errors and a valid one none, every error's texts can
//! be read, its locations are in the instance, and both standard output
//! forms are JSON that says the same. And the same question asked in other
//! ways gets the same answer, the same errors at the same places included:
//! the instance with its number literals kept, the members of the
//! schema's and of the instance's objects the other way round, the schema
//! through a `$ref`, through a `$ref` beside `unevaluatedProperties` and
//! `unevaluatedItems` that hold for everything (so that what is evaluated is
//! recorded), and through `not`, the other verdict. A schema that asks for
//! more work than a bound by its construction is only compiled
//! (`src/cost.rs`).
#![no_main]

use json_schema_check_fuzz::case::Case;
use json_schema_check_fuzz::{check, on_big_stack};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Some(case) = Case::decode(data) {
        on_big_stack(move || check::validate(&case));
    }
});

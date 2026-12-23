//! The proof trial of stage 10's generator (`CODEGEN-PROOF.md`): for a
//! subset of the lowered program, the compile step proved once for every
//! program and every value. Not part of json-schema-check's build.
mod sem;
mod tree;
mod compile;
mod table;
mod walk;

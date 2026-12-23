//! A JSON Schema validator for drafts 2020-12, 2019-09 and 7, built on
//! smalti-json, with no `unsafe` code in the default build, its dependencies
//! included.
//!
//! It implements every validation keyword of the three drafts (`format` as an
//! annotation, never asserted), each draft read at compile time into one
//! compiled form, and is checked against the official
//! JSON-Schema-Test-Suite. A schema's `$schema` picks its draft;
//! [`Schema::compile`] reads a schema without one as 2020-12,
//! [`Schema::compile_as`] as the draft it is given. A `$ref` finds only
//! documents the [`Registry`] holds: nothing is ever fetched.
//!
//! A schema is compiled once and validates many instances:
//!
//! ```
//! use json_schema_check::{Registry, Schema};
//!
//! let mut reg = Registry::new(); // holds the metaschemas
//! let root = reg.add("file:///schema.json", br#"{"type":"integer","minimum":1}"#).unwrap();
//! let schema = Schema::compile(&reg, root).unwrap(); // once
//! for text in ["3", "1.0", "0", "\"x\""] {
//!     let doc = json_schema_check::registry::parse(text.as_bytes()).unwrap();
//!     let out = schema.validate(doc.root()); // many times
//!     println!("{text}: {}", out.valid);
//! }
//! ```
//!
//! [`Output::write_standard`] writes a result in draft 2020-12's standard
//! output format, "basic" or "flag" ([`Format`]).
//!
//! [`Registry`] and [`Schema`] are `Send` and `Sync`, a property the crate
//! promises (asserted when it is compiled): a compiled schema may be kept
//! in a `static` and shared between threads, as the modules
//! [`codegen`] writes keep theirs.
//!
//! [`codegen`] writes a schema known when a program is built as a Rust
//! module that validates it; the repository's `docs/GENERATED-CODE.md` is
//! the guide.
//!
//! Validation runs on the caller's thread. A schema that refers to itself
//! takes more stack the deeper an instance is nested, up to a bound
//! ([`validate::MAX_DEPTH`]); the same guide says how much a thread needs.
#![forbid(unsafe_code)]

pub mod codegen;
pub mod ecma;
pub mod equal;
pub mod num;
mod output;
pub mod pointer;
mod program;
pub mod registry;
pub mod schema;
pub mod uri;
pub mod validate;

pub use output::Format;
pub use registry::Registry;
pub use schema::{CompileError, Schema};
pub use validate::{FormatAnnotation, Options, Output, ValidationError};

// The promise above: `Registry` and `Schema` are `Send` and `Sync`
// (`PLAN.md`, open question 40). A field that breaks it fails the build here.
const _: () = {
    const fn send_sync<T: Send + Sync>() {}
    send_sync::<Registry>();
    send_sync::<Schema<'static>>();
};

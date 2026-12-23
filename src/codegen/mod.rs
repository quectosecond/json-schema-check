//! Code generation: a schema known when a program is built, written as a
//! Rust module that validates instances against it. `docs/GENERATED-CODE.md`
//! in the repository is the user's guide, `CODEGEN.md` the design.
//!
//! [`Generator`] reads a schema exactly as [`Schema::compile`] reads it
//! (the same registry and root, or [`Schema::compile_as`]'s dialect),
//! refuses what the runtime refuses with the runtime's [`CompileError`],
//! fetches nothing, and writes one Rust source file, deterministically: the
//! same documents and options give the same bytes on any machine. The
//! module it writes holds a `Validator` with `new`, `is_valid`, `validate`
//! and `validate_with`, the runtime's [`Schema`] in small, returning the
//! runtime's [`Output`](crate::Output) and errors. It carries the schema's
//! documents and compiles the runtime's `Schema` from them on first need,
//! once per process, into two statics; generated code depends on
//! json-schema-check at run time, through a support module that only
//! generated code uses (`codegen::rt`, unstable) and whose fingerprint it
//! checks when it is compiled.
//!
//! **What it generates:** the module, its documents and its checks; and
//! `is_valid`'s own code, which gives the runtime's verdict, or hands the
//! instance to the runtime where evaluating it would come near the depth bound
//! (there the runtime refuses a few valid instances that this code, which need
//! not go so deep, calls valid: `codegen-tests/tests/apart.rs`). `validate` and
//! `validate_with` follow that verdict for a valid instance, and return the
//! runtime's report for an invalid one and wherever `format` annotations are
//! asked for. A schema that reads its dynamic scope (`$dynamicRef` or
//! `$recursiveRef` resolved at run time) or holds a loop of `$ref`s alone has no
//! verdict code: its `is_valid` is the runtime's, and the module's header says so.
//!
//! **How:** `decide.rs` makes a tree of what the code says
//! (`tree.rs`) from the lowered program, `plan.rs` shares and lays out its
//! functions, `print.rs` writes it as Rust, deciding nothing, and `read.rs`
//! reads every name, number and string in the text again against the tree.
//!
//! From the command line:
//!
//! ```text
//! json-schema-check --emit-rust=order --base-uri https://example.invalid/order.json \
//!     schema/order.json > src/order_schema.rs
//! ```
//!
//! or from a build script, with json-schema-check as a build dependency:
//!
//! ```
//! use json_schema_check::{codegen::Generator, Registry};
//!
//! let mut reg = Registry::new();
//! let root = reg.add("https://example.invalid/order.json", br#"{"required":["id"]}"#).unwrap();
//! let rust = Generator::new(&reg, root).module("order").emit().unwrap();
//! assert!(rust.contains("pub mod order {"));
//! // std::fs::write(out_dir.join("order_schema.rs"), rust)
//! ```
//!
//! and in the program `mod order_schema { include!(...); }`, then
//! `order_schema::order::Validator::new().is_valid(doc.root())`.
//!
//! **No machine's paths in generated code.** A document under a `file:`
//! URI is refused: its URI would be written into the module (the documents
//! it carries, the locations its errors name), so that the file would
//! differ from machine to machine. The command line loads the schema under
//! `--base-uri`, or its own absolute `$id`.
//!
//! Generated code needs Rust 1.80 (`LazyLock`) and the 2018 edition or
//! later, and is `#![forbid(unsafe_code)]`; json-schema-check itself, which
//! it calls, needs a later one (the manifest's `rust-version`).
//!
//! **Terms.** Generated code carries no licence of this project's. A module
//! made from one of JSON Schema's own metaschemas needs their BSD-3-Clause
//! notice (`THIRD-PARTY-NOTICES.md`).
//!
//! **Every function here is `#[inline]`,** the support module's too, and
//! no trait is derived but `Clone` (whose derive is `#[inline]`): so a
//! build that never calls the generator compiles none of its code. A
//! function compiled with the library, even one no program calls, goes
//! into a fat-LTO build's link before dead code is dropped, and it moved
//! the runtime's functions in the harness's binaries, though it was
//! dropped (`METRICS.md`, round 69; Decision 2026-12-17, the
//! byte-identical gate). A new function in this module is `#[inline]` too.

use std::fmt::{self, Write as _};

use crate::registry::{DocId, Registry};
use crate::schema::{CompileError, Schema};

mod decide;
mod graph;
mod plan;
mod print;
mod read;
#[doc(hidden)]
pub mod rt;
mod trace;
mod tree;

use self::print::{literal, put, Hex, Lit, Page, Put};
use self::trace::{Atom, Trace};

/// The module name a generator writes when none is given.
pub const DEFAULT_MODULE: &str = "schema";

/// Writes the Rust module for one schema; see the module's documentation.
#[derive(Clone)]
pub struct Generator<'r> {
    reg: &'r Registry,
    root: DocId,
    module: String,
    dialect: Option<String>,
}

/// Why a module was not written.
///
/// More reasons may be added, so a `match` on it needs a `_` arm.
#[non_exhaustive]
pub enum Error {
    /// The module's name is not a Rust identifier (or is a keyword).
    ModuleName(String),
    /// The root is not a document of the registry.
    NoRoot(DocId),
    /// A document is under a `file:` URI, which would put a path of the
    /// machine that generated the code into it.
    FileUri(String),
    /// A document, or the module of the root at `uri`, did not read back as
    /// the generator wrote it (a bug).
    Reread {
        /// The document's URI.
        uri: String,
        /// How it differs.
        message: String,
    },
    /// The runtime refuses the schema.
    Compile(CompileError),
}

impl fmt::Display for Error {
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::ModuleName(n) => write!(
                f,
                "{n:?} cannot name a module: a Rust identifier is needed (letters, digits and _, \
                 not starting with a digit, not a keyword)"
            ),
            Error::NoRoot(id) => write!(f, "document {id} is not in the registry"),
            Error::FileUri(u) => write!(
                f,
                "{u}: a document under a file: URI would put this machine's path into the \
                 generated code; load it under another URI (the command line: --base-uri)"
            ),
            Error::Reread { uri, message } => {
                write!(f, "{uri}: what was written does not read back: {message}")
            }
            Error::Compile(e) => e.fmt(f),
        }
    }
}

impl fmt::Debug for Error {
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::ModuleName(n) => f.debug_tuple("ModuleName").field(n).finish(),
            Error::NoRoot(id) => f.debug_tuple("NoRoot").field(id).finish(),
            Error::FileUri(u) => f.debug_tuple("FileUri").field(u).finish(),
            Error::Reread { uri, message } => f
                .debug_struct("Reread")
                .field("uri", uri)
                .field("message", message)
                .finish(),
            Error::Compile(e) => f.debug_tuple("Compile").field(e).finish(),
        }
    }
}

impl std::error::Error for Error {}

impl From<CompileError> for Error {
    #[inline]
    fn from(e: CompileError) -> Error {
        Error::Compile(e)
    }
}

impl<'r> Generator<'r> {
    /// A generator for the schema at the root of registry document `root`,
    /// read as [`Schema::compile`] reads it, into a module named
    /// [`DEFAULT_MODULE`].
    #[inline]
    pub fn new(reg: &'r Registry, root: DocId) -> Generator<'r> {
        Generator {
            reg,
            root,
            module: DEFAULT_MODULE.to_string(),
            dialect: None,
        }
    }

    /// The name of the module written (a Rust identifier).
    #[inline]
    pub fn module(mut self, name: &str) -> Generator<'r> {
        self.module = name.to_string();
        self
    }

    /// Reads a document without `$schema` as the dialect `uri` names, as
    /// [`Schema::compile_as`] does.
    #[inline]
    pub fn dialect(mut self, uri: &str) -> Generator<'r> {
        self.dialect = Some(uri.to_string());
        self
    }

    /// Writes the module's source.
    ///
    /// The documents carried are the registry's own (not the bundled
    /// metaschemas), each as smalti-json writes it; the schema is compiled
    /// from those texts read back, the registry the module's runtime will
    /// build, so that what is generated and what the runtime runs come from
    /// the same documents.
    #[inline]
    pub fn emit(&self) -> Result<String, Error> {
        self.emit_design(decide::Design::DEFAULT)
    }

    /// [`Self::emit`] under `design` (`rt::emit_with`).
    #[inline]
    fn emit_design(&self, design: decide::Design) -> Result<String, Error> {
        self.compiled(|schema, bundled, docs| self.write(schema, bundled, docs, design))
    }

    /// The verdict's code decided and not printed (`rt::tree_with`).
    #[inline]
    fn tree_design(&self, design: decide::Design) -> Result<rt::Decided, Error> {
        self.compiled(|schema, _, _| Ok(decide::verdict(&schema.program, design)))
    }

    /// What `then` makes of the schema, compiled from the texts carried;
    /// `then` is also given whether the bundled metaschemas come before
    /// them, and each one's URI and text.
    #[inline]
    fn compiled<T>(
        &self,
        then: impl FnOnce(&Schema<'_>, bool, &[(String, String)]) -> Result<T, Error>,
    ) -> Result<T, Error> {
        if !is_identifier(&self.module) {
            return Err(Error::ModuleName(self.module.clone()));
        }
        if self.root >= self.reg.len() {
            return Err(Error::NoRoot(self.root));
        }
        // The bundled metaschemas, if the registry holds them: the documents
        // of a new registry, shared by every registry that holds them, so the
        // same objects. (Through public functions only: see the module's
        // documentation on what is compiled with the library.)
        let all = Registry::new();
        let bundled = if self.reg.len() >= all.len()
            && (0..all.len()).all(|i| std::ptr::eq(self.reg.document(i), all.document(i)))
        {
            all.len()
        } else {
            0
        };
        let mut docs = Vec::with_capacity(self.reg.len() - bundled);
        for id in bundled..self.reg.len() {
            let uri = self.reg.uri(id);
            if uri
                .get(..5)
                .is_some_and(|s| s.eq_ignore_ascii_case("file:"))
            {
                return Err(Error::FileUri(uri.to_string()));
            }
            docs.push((uri.to_string(), self.reg.document(id).to_json()));
        }
        let pairs: Vec<(&str, &str)> = docs.iter().map(|(u, t)| (u.as_str(), t.as_str())).collect();
        let reg = rt::registry(bundled > 0, &pairs).map_err(|(i, e)| Error::Reread {
            uri: docs[i].0.clone(),
            message: e.to_string(),
        })?;
        let schema = rt::compile(&reg, self.root, self.dialect.as_deref())?;
        then(&schema, bundled > 0, &docs)
    }

    /// The module's text.
    #[inline]
    fn write(
        &self,
        schema: &Schema<'_>,
        bundled: bool,
        docs: &[(String, String)],
        design: decide::Design,
    ) -> Result<String, Error> {
        let module = decide::verdict(&schema.program, design);
        let verdict = module.as_ref().map(print::print);
        let root_uri = self.reg.uri(self.root);
        let mut page = Page::new(0);
        let w = &mut page.text;
        // The header: what wrote it, from what.
        let _ = writeln!(
            w,
            "// Generated by json-schema-check {} (codegen fingerprint {:#018x}); do not edit.",
            env!("CARGO_PKG_VERSION"),
            rt::FINGERPRINT
        );
        let _ = writeln!(w, "// Generate it again from these documents to change it.");
        let _ = writeln!(w, "//");
        let _ = writeln!(w, "// schema: {}", comment(root_uri));
        match &self.dialect {
            None => {
                let _ = writeln!(
                    w,
                    "// dialect: its own `$schema`, else draft 2020-12 (Schema::compile)"
                );
            }
            Some(d) => {
                let _ = writeln!(w, "// dialect: {} (Schema::compile_as)", comment(d));
            }
        }
        let _ = writeln!(
            w,
            "// documents ({}; FNV-1a 64 of each as carried):",
            if bundled {
                "after the bundled metaschemas"
            } else {
                "no bundled metaschemas"
            }
        );
        for (uri, text) in docs {
            let _ = writeln!(w, "//   {:016x} {}", fnv1a(text.as_bytes()), comment(uri));
        }
        match &verdict {
            Ok(v) => {
                let _ = writeln!(w, "// verdict: {}", v.summary);
            }
            Err(why) => {
                let _ = writeln!(w, "// verdict: {why}");
            }
        }
        let _ = writeln!(w);
        // The module. What is put into it from here on is read again below.
        let _ = writeln!(
            w,
            "/// The validator generated for `{}`.",
            comment(root_uri)
        );
        let _ = writeln!(w, "pub mod {} {{", self.module);
        let start = w.len();
        let w = &mut page;
        put!(w; "    #![forbid(unsafe_code)]\n");
        put!(w; "    #![allow(clippy::all, clippy::pedantic, dead_code, unreachable_code, unused_assignments, unused_braces, unused_imports, unused_mut, unused_parens, unused_variables)]\n\n");
        put!(w; "    use ::json_schema_check::codegen::rt;\n\n");
        put!(w; "    // Fails the build against any other json-schema-check than the one that wrote it.\n");
        put!(w; "    const _: () = rt::check(", Hex(rt::FINGERPRINT, 18), ");\n\n");
        put!(w; "    /// The registry's documents after the bundled metaschemas, each under its URI.\n");
        put!(w; "    static DOCS: &[(&str, &str)] = &[\n");
        let mut atoms = vec![Atom::Int(rt::FINGERPRINT.into())];
        for (uri, text) in docs {
            put!(w; "        (", Lit(uri), ", ", Lit(text), "),\n");
            atoms.extend([uri, text].map(|s| Atom::Str(s.into())));
        }
        put!(w; "    ];\n    const BUNDLED: bool = ", bundled, ";\n");
        put!(w; "    const ROOT: rt::DocId = ", self.root, ";\n");
        atoms.push(Atom::Int(self.root as i128));
        match &self.dialect {
            None => put!(w; "    const DIALECT: Option<&str> = None;\n\n"),
            Some(d) => {
                put!(w; "    const DIALECT: Option<&str> = Some(", Lit(d), ");\n\n");
                atoms.push(Atom::Str(d.into()));
            }
        }
        put!(w; "    /// Whether the verdict is this module's own code; if not, it is the runtime's.\n");
        put!(w; "    const OWN: bool = ", verdict.is_ok(), ";\n\n");
        put!(w; SCAFFOLD, "\n");
        match &verdict {
            Ok(v) => {
                put!(w; "    /// Builds the constants generated code reads.\n    fn force() {\n");
                for f in &v.force {
                    put!(w; "        rt::LazyLock::force(&", *f, ");\n");
                }
                put!(w; "    }\n\n    /// The verdict.\n    #[inline(never)]\n");
                put!(w; "    fn verdict(v: rt::Value<'_>) -> bool {\n");
                w.append(&v.entry);
                put!(w; "    }\n\n");
                w.append(&v.items);
            }
            Err(_) => {
                put!(w; "    fn force() {}\n\n    /// The verdict: the runtime's.\n");
                put!(w; "    fn verdict(v: rt::Value<'_>) -> bool {\n        runtime().is_valid(v)\n    }\n");
            }
        }
        put!(w; "}\n");
        if let Ok(m) = &module {
            atoms.extend(Trace::of_module(m).atoms);
        }
        read::check(&page.text, start, &page.marks, &atoms).map_err(|message| Error::Reread {
            uri: root_uri.to_string(),
            message,
        })?;
        Ok(page.text)
    }
}

/// The part of every module that is the same for every schema.
const SCAFFOLD: &str = r#"    /// Validates instances against the schema; made once, used many times.
    #[derive(Clone, Copy, Debug)]
    pub struct Validator {
        _private: (),
    }

    impl Default for Validator {
        fn default() -> Validator {
            Validator::new()
        }
    }

    impl Validator {
        /// The validator.
        pub fn new() -> Validator {
            force();
            Validator { _private: () }
        }

        /// True if `instance` is valid.
        pub fn is_valid(&self, instance: rt::Value<'_>) -> bool {
            verdict(instance)
        }

        /// Validates `instance`, collecting every error.
        pub fn validate<'i>(&self, instance: rt::Value<'i>) -> rt::Output<'static, 'i> {
            self.validate_with(instance, rt::Options::default())
        }

        /// Validates `instance` as `opts` say. The result is the runtime's `Schema::validate_with`'s,
        /// which is asked only where the verdict is not all there is to report.
        pub fn validate_with<'i>(&self, instance: rt::Value<'i>, opts: rt::Options) -> rt::Output<'static, 'i> {
            if OWN && !opts.formats && verdict(instance) {
                return rt::Output { valid: true, errors: Vec::new(), formats: Vec::new() };
            }
            runtime().validate_with(instance, opts)
        }
    }

    /// The runtime's schema, compiled from `DOCS` on first need, once per process.
    #[cold]
    #[inline(never)]
    fn runtime() -> &'static rt::Schema<'static> {
        static REGISTRY: ::std::sync::OnceLock<rt::Registry> = ::std::sync::OnceLock::new();
        static SCHEMA: ::std::sync::OnceLock<rt::Schema<'static>> = ::std::sync::OnceLock::new();
        SCHEMA.get_or_init(|| {
            rt::runtime(REGISTRY.get_or_init(|| rt::runtime_registry(BUNDLED, DOCS)), ROOT, DIALECT)
        })
    }
"#;

/// FNV-1a, 64 bits, as `tests/golden.rs` hashes.
#[inline]
fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// `s` for a `//` comment: one line, escaped as [`literal`] escapes.
#[inline]
fn comment(s: &str) -> String {
    let l = literal(s);
    l[1..l.len() - 1].to_string()
}

/// A Rust identifier that is no keyword of any edition, the reserved ones
/// included.
#[inline]
fn is_identifier(s: &str) -> bool {
    const KEYWORDS: &[&str] = &[
        "Self", "abstract", "as", "async", "await", "become", "box", "break", "const", "continue",
        "crate", "do", "dyn", "else", "enum", "extern", "false", "final", "fn", "for", "gen", "if",
        "impl", "in", "let", "loop", "macro", "match", "mod", "move", "mut", "override", "priv",
        "pub", "ref", "return", "self", "static", "struct", "super", "trait", "true", "try",
        "type", "typeof", "unsafe", "unsized", "use", "virtual", "where", "while", "yield", "_",
    ];
    let mut b = s.bytes();
    match b.next() {
        Some(c) if c == b'_' || c.is_ascii_alphabetic() => {}
        _ => return false,
    }
    b.all(|c| c == b'_' || c.is_ascii_alphanumeric()) && !KEYWORDS.contains(&s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiers() {
        for ok in ["order", "Order_2", "_x", "schema"] {
            assert!(is_identifier(ok), "{ok}");
        }
        for bad in ["", "2x", "a-b", "a b", "type", "gen", "_", "é", "r#type"] {
            assert!(!is_identifier(bad), "{bad}");
        }
    }

    #[test]
    fn literals() {
        assert_eq!(literal(r#"a"b\c"#), r#""a\"b\\c""#);
        assert_eq!(
            literal("\n\t\u{0}\u{7f}é\u{301}"),
            "\"\\n\\t\\u{0}\\u{7f}é\u{301}\""
        );
        assert_eq!(literal("\"#"), "\"\\\"#\"");
        // The bidirectional controls, which rustc refuses: never raw, in a literal
        // or a comment.
        for c in ('\u{202a}'..='\u{202e}').chain('\u{2066}'..='\u{2069}') {
            let s = format!("a{c}b");
            assert_eq!(literal(&s), format!("\"a\\u{{{:x}}}b\"", c as u32));
            assert!(!comment(&s).contains(c));
        }
    }
}

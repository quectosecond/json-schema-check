// What the golden output (`golden.rs`) and the standard output's test
// (`output.rs`) ask of a validator, so that each is run twice on the same
// schemas and instances: through the runtime (`tests/golden.rs`,
// `tests/output.rs`) and through generated code
// (`codegen-tests/tests/reports.rs`; `CODEGEN.md`, step 10.4). And the
// suite's files, which both walk. Included, so with no `//!`.

use std::fs;
use std::path::{Path, PathBuf};

use json_schema_check::codegen::rt::{DocId, Value};
use json_schema_check::{Options, Output, Registry, Schema};

/// The retrieval URI the suite's schemas are loaded under.
pub const SCHEMA_URI: &str = "https://json-schema-check.invalid/schema.json";

/// A validator: the runtime's `Schema`, or a generated module's.
pub trait Side {
    fn is_valid(&self, v: Value<'_>) -> bool;
    fn validate<'a>(&'a self, v: Value<'a>) -> Output<'a, 'a>;
    fn validate_with<'a>(&'a self, v: Value<'a>, opts: Options) -> Output<'a, 'a>;
}

impl Side for Schema<'_> {
    fn is_valid(&self, v: Value<'_>) -> bool {
        Schema::is_valid(self, v)
    }
    fn validate<'a>(&'a self, v: Value<'a>) -> Output<'a, 'a> {
        Schema::validate(self, v)
    }
    fn validate_with<'a>(&'a self, v: Value<'a>, opts: Options) -> Output<'a, 'a> {
        Schema::validate_with(self, v, opts)
    }
}

/// Which schema a validator is asked for: what a generated module is found
/// by, having been written before the test runs.
#[derive(Clone, Copy, Debug)]
pub enum Which<'k> {
    /// The metaschema of this dialect.
    Meta(&'k str),
    /// A group of the validation suite: its draft's directory, its file, its
    /// place in the file.
    Group(&'k str, &'k str, usize),
    /// One of `golden.rs`'s own cases, by the schema's text.
    Case(&'k str),
    /// A group of the suite's output tests: its file, its place in the file.
    Content(&'k str, usize),
}

/// Makes the validator for the schema at `root` of `reg`, read as
/// `Schema::compile` reads it, or `Schema::compile_as` with a dialect; or
/// says why the schema is refused.
pub trait Sides {
    fn side<'r>(
        &self,
        which: Which<'_>,
        reg: &'r Registry,
        root: DocId,
        dialect: Option<&str>,
    ) -> Result<Box<dyn Side + 'r>, String>;
}

/// The runtime.
pub struct Runtime;

impl Sides for Runtime {
    fn side<'r>(
        &self,
        _: Which<'_>,
        reg: &'r Registry,
        root: DocId,
        dialect: Option<&str>,
    ) -> Result<Box<dyn Side + 'r>, String> {
        let s = match dialect {
            None => Schema::compile(reg, root),
            Some(d) => Schema::compile_as(reg, root, d),
        };
        match s {
            Ok(s) => Ok(Box::new(s)),
            Err(e) => Err(e.to_string()),
        }
    }
}

/// The document of the bundled metaschema `dialect`.
pub fn metaschema(reg: &Registry, dialect: &str) -> DocId {
    (0..reg.len()).find(|&i| reg.uri(i) == dialect).unwrap()
}

/// The `.json` files of a directory, in order.
pub fn json_files(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut v: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|e| e == "json"))
        .map(|p| (p.file_name().unwrap().to_str().unwrap().to_string(), p))
        .collect();
    v.sort();
    v
}

/// The files of one draft that are run, in order: its own, then
/// `optional/`'s.
pub fn suite_files(dir: &Path, draft: &str, out_of_scope: &[&str]) -> Vec<(String, PathBuf)> {
    let t = dir.join("tests").join(draft);
    let mut files = json_files(&t);
    files.extend(
        json_files(&t.join("optional"))
            .into_iter()
            .filter(|(name, _)| !out_of_scope.contains(&name.as_str()))
            .map(|(name, p)| (format!("optional/{name}"), p)),
    );
    files
}

fn load_remotes(reg: &mut Registry, dir: &Path, rel: &str) {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for p in entries {
        let name = p.file_name().unwrap().to_str().unwrap().to_string();
        let rel = if rel.is_empty() {
            name
        } else {
            format!("{rel}/{name}")
        };
        if p.is_dir() {
            load_remotes(reg, &p, &rel);
        } else if rel.ends_with(".json") {
            reg.add(
                &format!("http://localhost:1234/{rel}"),
                &fs::read(&p).unwrap(),
            )
            .unwrap();
        }
    }
}

/// The suite's registry: the bundled metaschemas and `remotes/`.
pub fn suite_registry(dir: &Path) -> Registry {
    let mut base = Registry::new();
    load_remotes(&mut base, &dir.join("remotes"), "");
    base
}

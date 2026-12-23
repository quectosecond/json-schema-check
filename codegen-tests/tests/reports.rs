//! The runtime's reports through generated code (`CODEGEN.md`, step 10.4):
//! the two hashes of the root's `tests/golden.rs` and the standard output's
//! test, `tests/output.rs`, both from `../tests/shared/`, with a generated
//! module in the place of every schema the runtime compiles there. What the
//! hashes are over (the dump) is the root's, so that one text pins both.

use jsc_codegen_tests::report::Generated;
use jsc_codegen_tests::reports::{CASES, CONTENT, META, PLAIN};
use jsc_codegen_tests::suite::SUITE;
use json_schema_check::codegen::Generator;

include!("../suite_list.rs");

mod side {
    include!("../../tests/shared/side.rs");
}
mod golden {
    include!("../../tests/shared/golden.rs");
}
mod output {
    include!("../../tests/shared/output.rs");
}
use side::{Side, Sides, Which};

impl Side for Generated {
    fn is_valid(&self, v: Value<'_>) -> bool {
        (self.is_valid)(v)
    }
    fn validate<'a>(&'a self, v: Value<'a>) -> json_schema_check::Output<'a, 'a> {
        (self.validate)(v)
    }
    fn validate_with<'a>(
        &'a self,
        v: Value<'a>,
        opts: json_schema_check::Options,
    ) -> json_schema_check::Output<'a, 'a> {
        (self.validate_with)(v, opts)
    }
}

/// The generated modules, the suite's by the draft, file and place of their
/// group.
struct Modules {
    groups: Vec<(&'static str, String, usize)>,
}

impl Modules {
    fn new() -> Modules {
        let mut groups = Vec::new();
        for (k, file, doc) in suite_documents() {
            for i in 0..doc.root().len() {
                groups.push((SUITE_DRAFTS[k].0, file.clone(), i));
            }
        }
        assert_eq!(groups.len(), SUITE.len(), "the build script's groups");
        Modules { groups }
    }
}

impl Sides for Modules {
    /// The module written for `which`. Nothing of `reg` is read but where no
    /// module was written: then the refusal is the generator's.
    fn side<'r>(
        &self,
        which: Which<'_>,
        reg: &'r Registry,
        root: DocId,
        dialect: Option<&str>,
    ) -> Result<Box<dyn Side + 'r>, String> {
        let found = match which {
            Which::Meta(d) => META.iter().find(|m| m.0 == d).map(|m| m.1),
            Which::Case(schema) => CASES.iter().find(|c| c.0 == schema).map(|c| c.1),
            Which::Content(file, i) => CONTENT
                .iter()
                .find(|c| (c.0, c.1) == (file, i))
                .map(|c| c.2),
            Which::Group(draft, file, i) => {
                let at = |g: &(&str, String, usize)| (g.0, g.1.as_str(), g.2) == (draft, file, i);
                match PLAIN.iter().find(|p| (p.0, p.1, p.2) == (draft, file, i)) {
                    Some(p) => Some(p.3),
                    None => SUITE[self.groups.iter().position(at).unwrap()],
                }
            }
        };
        match found {
            Some(g) => Ok(Box::new(g)),
            None => {
                let g = Generator::new(reg, root);
                let refused = dialect.map_or(g.clone(), |d| g.dialect(d)).emit();
                Err(refused.expect_err("a module was not written").to_string())
            }
        }
    }
}

/// `f` on a thread with a large stack (instances and schemas to the depth
/// bound), if the suite is there.
fn with_suite(f: fn(&Path, &Modules)) {
    let dir = suite_dir();
    if !dir.join("output-tests").is_dir() {
        eprintln!("data/suite is absent (tools/fetch_suite.sh): not run");
        return;
    }
    std::thread::Builder::new()
        .stack_size(512 << 20)
        .spawn(move || f(&dir, &Modules::new()))
        .unwrap()
        .join()
        .unwrap();
}

/// Fails at the first line where the dump is not the runtime's; the hash, if
/// there is none.
fn check(ours: &str, runtime: impl Fn() -> String, suffix: &str, want: u64) {
    // The cases' modules come from documents under another URI (`CASE_URI`).
    let ours = ours.replace(golden::GENERATED_CASE_URI, golden::CASE_URI);
    if golden::fnv(ours.as_bytes()) != want {
        let theirs = runtime();
        let mut group = "";
        for (a, b) in ours.lines().zip(theirs.lines()) {
            assert_eq!(
                a, b,
                "golden{suffix}, generated (left) and runtime: {group}"
            );
            if a.starts_with("group ") || a.starts_with("case ") {
                group = a;
            }
        }
    }
    golden::check(&ours, suffix, want);
}

#[test]
fn golden_output() {
    with_suite(|dir, modules| {
        let runtime = &side::Runtime;
        check(
            &golden::dump(dir, modules),
            || golden::dump(dir, runtime),
            "",
            golden::EXPECTED,
        );
        check(
            &golden::dump_drafts(dir, modules),
            || golden::dump_drafts(dir, runtime),
            ".drafts",
            golden::EXPECTED_DRAFTS,
        );
    });
}

#[test]
fn standard_output() {
    with_suite(|dir, modules| output::run(dir, modules));
}

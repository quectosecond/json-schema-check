//! Generated validators in a timed binary (stage 10, `CODEGEN.md`, "How it
//! is measured"): the `jscg` side's code, shared by the harness built with
//! `--features codegen` (`jscg.rs`) and the crate built as a user builds
//! one (`bench/user/`).
//!
//! `cg-sets harness` (`src/bin/cg-sets.rs`) writes the module of every
//! distinct schema of the set lists with `json_schema_check::codegen`'s
//! default design into `out/jscg/`, and `cases.rs` there, which includes
//! them and says which module is which case's (`dispatch`). Each module is
//! called as a user calls it: one `Validator`, made once, and its
//! `is_valid` and `validate`.

use crate::cases::{Case, CaseDraft};
use crate::timing::{self, Stats};
use json_schema_check::codegen::rt::Value;
use json_schema_check::registry::{self, DocId};
use json_schema_check::{Options, Output, Registry, Schema};
use std::collections::HashMap;
use std::hint::black_box;
use std::time::Instant;

/// What the scored rows call: a generated `Validator`, or the runtime's
/// `Schema` beside it.
pub trait Checker {
    fn verdict(&self, v: Value<'_>) -> bool;
    fn errors(&self, v: Value<'_>) -> usize;
}

impl Checker for Schema<'_> {
    #[inline(always)]
    fn verdict(&self, v: Value<'_>) -> bool {
        self.is_valid(v)
    }
    #[inline(always)]
    fn errors(&self, v: Value<'_>) -> usize {
        self.validate(v).errors.len()
    }
}

/// A generated module's `Validator`.
pub trait Gen: Checker {
    /// The module's number, `m<SCHEMA>`: cases of one schema share it.
    const SCHEMA: usize;
    fn make() -> Self;
    fn all<'i>(&self, v: Value<'i>) -> Output<'static, 'i>;
    fn with<'i>(&self, v: Value<'i>, o: Options) -> Output<'static, 'i>;
}

/// What to do with a case's module: generic, so that each use is
/// monomorphised and the timed loops call the generated code directly.
pub trait Visit {
    type Out;
    fn visit<G: Gen>(self) -> Self::Out;
}

/// Implements the traits for the module `$m`, the `$n`th.
macro_rules! module {
    ($m:ident, $n:expr) => {
        impl Checker for $m::Validator {
            #[inline(always)]
            fn verdict(&self, v: Value<'_>) -> bool {
                self.is_valid(v)
            }
            #[inline(always)]
            fn errors(&self, v: Value<'_>) -> usize {
                self.validate(v).errors.len()
            }
        }
        impl Gen for $m::Validator {
            const SCHEMA: usize = $n;
            #[inline(always)]
            fn make() -> Self {
                Self::new()
            }
            #[inline(always)]
            fn all<'i>(&self, v: Value<'i>) -> Output<'static, 'i> {
                self.validate(v)
            }
            #[inline(always)]
            fn with<'i>(&self, v: Value<'i>, o: Options) -> Output<'static, 'i> {
                self.validate_with(v, o)
            }
        }
    };
}

include!("../out/jscg/cases.rs");

/// The registry a case's schema is compiled in, as the harness's `jsc` side
/// loads it (`main.rs`, `jsc_registry`), and the dialect it is read as.
fn registry_of(case: &Case) -> Result<(Registry, DocId, &'static str), String> {
    let mut reg = Registry::new();
    for (uri, bytes) in &case.resources {
        reg.add(uri, bytes).map_err(|e| format!("{uri}: {e}"))?;
    }
    let root = reg
        .add(&case.uri, &case.schema)
        .map_err(|e| e.to_string())?;
    let dialect = match case.draft {
        CaseDraft::D7 => registry::DRAFT_7,
        CaseDraft::D2019 => registry::DRAFT_2019_09,
        CaseDraft::D2020 => registry::DRAFT_2020_12,
    };
    Ok((reg, root, dialect))
}

/// `then` on the case's schema compiled by the runtime.
pub fn with_schema<T>(case: &Case, then: impl FnOnce(&Schema<'_>) -> T) -> Result<T, String> {
    let (reg, root, dialect) = registry_of(case)?;
    let schema = Schema::compile_as(&reg, root, dialect).map_err(|e| e.to_string())?;
    Ok(then(&schema))
}

/// Every `Options` there is, as (all_errors, formats).
const OPTIONS: [(bool, bool); 4] = [(true, false), (false, false), (true, true), (false, true)];

/// Where a result of the generated module is not the runtime's, if
/// anywhere: the verdict, the number of errors, every error's locations and
/// message, every annotation.
fn differ(got: &Output<'_, '_>, want: &Output<'_, '_>) -> Option<String> {
    if got.valid != want.valid || got.errors.len() != want.errors.len() {
        return Some(format!(
            "jsc valid={} errors={}, jscg valid={} errors={}",
            want.valid,
            want.errors.len(),
            got.valid,
            got.errors.len()
        ));
    }
    for (i, (g, w)) in got.errors.iter().zip(&want.errors).enumerate() {
        let text = |e: &json_schema_check::ValidationError<'_, '_>| {
            [
                e.instance_location(),
                e.keyword_location(),
                e.absolute_keyword_location(),
                e.message(),
            ]
        };
        let (g, w) = (text(g), text(w));
        if g != w {
            return Some(format!("error {i}: jsc {w:?}, jscg {g:?}"));
        }
    }
    let (g, w) = (format!("{:?}", got.formats), format!("{:?}", want.formats));
    (g != w).then(|| format!("annotations: jsc {w}, jscg {g}"))
}

/// What a case's comparison found.
#[derive(Default)]
pub struct Compared {
    pub valid: usize,
    /// The errors of the runtime's `validate`.
    pub errors: usize,
    /// The results compared: `is_valid`, `validate`, and `validate_with`
    /// under every `Options`, for each instance.
    pub results: usize,
    pub differ: Vec<String>,
}

/// The case's generated module against the runtime on every instance: the
/// verdict of `is_valid`, and the whole of what `validate` and
/// `validate_with` return. An error if the case has no module or does not
/// load.
pub fn compare(case: &Case) -> Result<Compared, String> {
    struct V<'a, 'r>(&'a Case, &'a Schema<'r>);
    impl Visit for V<'_, '_> {
        type Out = Result<Compared, String>;
        fn visit<G: Gen>(self) -> Self::Out {
            let g = G::make();
            let mut c = Compared::default();
            for (i, (_, b)) in self.0.instances.iter().enumerate() {
                let doc = registry::parse(b).map_err(|e| format!("instance {i}: {e}"))?;
                let v = doc.root();
                let (got, want) = (g.verdict(v), self.1.is_valid(v));
                c.valid += usize::from(want);
                c.results += 2 + OPTIONS.len();
                if got != want {
                    c.differ
                        .push(format!("instance {i}: is_valid: jsc {want}, jscg {got}"));
                }
                let all = self.1.validate(v);
                c.errors += all.errors.len();
                if let Some(d) = differ(&g.all(v), &all) {
                    c.differ.push(format!("instance {i}: validate: {d}"));
                }
                for (all_errors, formats) in OPTIONS {
                    let o = Options {
                        all_errors,
                        formats,
                    };
                    if let Some(d) = differ(&g.with(v, o), &self.1.validate_with(v, o)) {
                        c.differ.push(format!("instance {i}: {o:?}: {d}"));
                    }
                }
            }
            Ok(c)
        }
    }
    with_schema(case, |s| dispatch(&case.id, V(case, s)))?
        .unwrap_or_else(|| Err("no generated module".to_string()))
}

/// `check` of the `jscg` side: every case compared, a line each; whether
/// all agree.
pub fn check(all: &[(String, Case)]) -> bool {
    let (mut instances, mut results, mut errors, mut bad) = (0, 0, 0, 0);
    for (set, case) in all {
        let n = case.instances.len();
        instances += n;
        let status = match compare(case) {
            Ok(c) => {
                results += c.results;
                errors += c.errors;
                let st = if c.differ.is_empty() {
                    "ok".to_string()
                } else {
                    bad += 1;
                    format!("DIFFER {}", c.differ.join(" | "))
                };
                format!("valid={}/{n} errors={} {st}", c.valid, c.errors)
            }
            Err(e) => {
                bad += 1;
                format!("FAILED {e}")
            }
        };
        println!("jscg {set} {} n={n} {status}", case.id);
    }
    println!(
        "# jscg: {} cases, {instances} instances, {results} results compared with jsc's \
         ({errors} errors of validate), {bad} cases differ or fail",
        all.len()
    );
    bad == 0
}

/// Prints a row as `main.rs`'s `row` does.
pub fn row(set: &str, case: &Case, phase: &str, mode: &str, side: &str, st: &Stats) {
    let (line, dist) = st.summary();
    println!(
        "row {set} {} {phase} {mode} {side} inst={} bytes={} {line} dist={dist}",
        case.id,
        case.instances.len(),
        case.bytes()
    );
}

/// Times the scored rows of one case, `validate` and `total` in both modes,
/// with the loops of the `jsc` side (`main.rs`, `run_jsc`).
pub fn time<C: Checker>(set: &str, case: &Case, side: &str, c: &C) {
    let n = case.instances.len();
    let docs: Vec<_> = case
        .instances
        .iter()
        .map(|(_, b)| registry::parse(b).expect("parses"))
        .collect();
    let st = timing::time(|| {
        docs.iter()
            .filter(|d| c.verdict(black_box(*d).root()))
            .count() as u64
    });
    row(set, case, "validate", "verdict", side, &st);
    let st = timing::time(|| {
        docs.iter()
            .map(|d| c.errors(black_box(d).root()) as u64)
            .sum()
    });
    row(set, case, "validate", "errors", side, &st);
    let st = timing::time_keep(n, |keep| {
        let mut ok = 0;
        for (_, b) in &case.instances {
            let d = registry::parse(black_box(b)).expect("parses");
            ok += c.verdict(d.root()) as u64;
            keep.push(d);
        }
        ok
    });
    row(set, case, "total", "verdict", side, &st);
    let st = timing::time_keep(n, |keep| {
        let mut errs = 0;
        for (_, b) in &case.instances {
            let d = registry::parse(black_box(b)).expect("parses");
            errs += c.errors(d.root()) as u64;
            keep.push(d);
        }
        errs
    });
    row(set, case, "total", "errors", side, &st);
}

/// [`time`] on the case's generated module; `false` if it has none.
pub fn time_case(set: &str, case: &Case) -> bool {
    struct T<'a>(&'a str, &'a Case);
    impl Visit for T<'_> {
        type Out = ();
        fn visit<G: Gen>(self) {
            time(self.0, self.1, "jscg", &G::make())
        }
    }
    dispatch(&case.id, T(set, case)).is_some()
}

/// The first use of each module in this process, in ns: its first
/// `Validator::new()`, which builds the constants the verdict reads, and the
/// first report that asks the runtime, which compiles the runtime's schema
/// (`validate_with` on `null` with annotations asked for, so that every
/// module goes to the runtime). Both fill statics, once a process: one
/// sample each, taken before anything else touches the module, code and
/// data cold as at a program's start, where the other sides' compile rows
/// are medians of many. Cases of one schema share the sample.
#[derive(Default)]
pub struct FirstUse(HashMap<usize, (f64, f64)>);

impl FirstUse {
    pub fn take(&mut self, case: &Case) -> Option<(Stats, Stats)> {
        struct F<'a>(&'a mut HashMap<usize, (f64, f64)>);
        impl Visit for F<'_> {
            type Out = (f64, f64);
            fn visit<G: Gen>(self) -> (f64, f64) {
                *self.0.entry(G::SCHEMA).or_insert_with(|| {
                    let doc = registry::parse(b"null").expect("parses");
                    let t = Instant::now();
                    let g = black_box(G::make());
                    let new = t.elapsed();
                    let o = Options {
                        all_errors: true,
                        formats: true,
                    };
                    let t = Instant::now();
                    black_box(g.with(black_box(&doc).root(), o).valid);
                    let runtime = t.elapsed();
                    (new.as_nanos() as f64, runtime.as_nanos() as f64)
                })
            }
        }
        let one = |ns| Stats {
            reps: 1,
            times: vec![ns],
        };
        dispatch(&case.id, F(&mut self.0)).map(|(new, runtime)| (one(new), one(runtime)))
    }
}

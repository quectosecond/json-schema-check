//! The differential of generated code against the interpreter (step 10.5,
//! `CODEGEN.md`): for every case of every part the build script was given
//! (`build.rs`, `diff/`), the generated module's `is_valid` against the
//! runtime's `Schema::is_valid` on each instance, parsed as the validator
//! parses it, with its number literals kept, and, where it writes a member
//! twice, with duplicate keys allowed (smalti-json's default, which a
//! caller may use). A generated verdict that differs, or panics, is a
//! failure; so is a schema that one side refuses and the other does not.
//! A schema the runtime refuses is counted, not run. Where the verdicts
//! agree, the reports must too: `validate` and `validate_with` under every
//! `Options` (step 10.4), for all of a schema's instances but those past
//! `LONG`'s.
//!
//! The third side is the tree the generator printed the module from
//! (`../tree.rs` evaluates it): where generated code or the tree differs
//! from the runtime, the disagreement says which half of the generator is at
//! fault, *deciding* if the tree differs, *printing* (or the support module)
//! if the tree gives the runtime's verdict and the code does not.
//!
//! The merge's checks run the parts `build.rs` names (`DIFF_PARTS`); the
//! long run gives others through `JSC_CG_DIFF` (`tools/cg_diff.sh`). One
//! line a part: the design and part, its schemas, those with verdict code,
//! those refused, the instance runs, those the runtime finds invalid, and
//! the disagreements, each half's (a panic of the runtime is neither's) and
//! those of the reports alone; then the disagreements themselves.

use std::panic::{AssertUnwindSafe, catch_unwind};

use jsc_codegen_tests::diff::DIFF;
use jsc_codegen_tests::report::compare;
use json_schema_check::codegen::{Generator, rt};
use json_schema_check::registry::{parse_options, parse_with};
use json_schema_check::{Registry, Schema};

#[path = "../diff/mod.rs"]
mod diff;
#[path = "../tree.rs"]
mod tree;
include!("../design.rs");

/// A report is long past so many errors, and a schema's reports are compared
/// until so many were: an instance nested thousands of levels can fail at each,
/// and 116 such runs of one schema took 58 of the test's 60 s.
const LONG: (usize, usize) = (64, 4);

#[test]
fn generated_against_the_runtime() {
    std::thread::Builder::new()
        .stack_size(1 << 30)
        .spawn(run)
        .unwrap()
        .join()
        .unwrap();
}

/// At most `n` characters of `s` (deep instances).
fn clip(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        return s.to_string();
    }
    let head: String = s.chars().take(n).collect();
    format!("{head}... ({} chars)", s.chars().count())
}

fn run() {
    // Instances nested past the reader's default limit (1,024), for the
    // depth bound; the reader does not recurse.
    let plain = parse_options().depth_limit(20_000);
    let forms = [
        ("parsed", plain),
        ("with literals", plain.keep_number_text(true)),
    ];
    let dups = plain.reject_duplicate_keys(false);
    let dup_forms = [
        ("duplicate keys", dups),
        ("duplicate keys, with literals", dups.keep_number_text(true)),
    ];
    let mut differ: Vec<String> = Vec::new();
    let mut total = [0usize; 9];
    for &(design, name, fns) in DIFF {
        let cases = diff::part(name);
        assert_eq!(
            cases.len(),
            fns.len(),
            "{design}@{name}: the build script's cases"
        );
        // schemas, with verdict code, refused, instance runs, invalid,
        // disagreements, deciding's, printing's, the reports' alone
        let mut n = [0usize; 9];
        for (case, &(f, own)) in cases.iter().zip(fns) {
            n[0] += 1;
            let mut reg = Registry::new();
            let mut root = None;
            let mut parsed = true;
            for (uri, text) in &case.docs {
                match reg.add(uri, text.as_bytes()) {
                    Ok(id) => {
                        root.get_or_insert(id);
                    }
                    Err(_) => parsed = false,
                }
            }
            let schema = root
                .filter(|_| parsed)
                .and_then(|root| Schema::compile(&reg, root).ok());
            let (s, f) = match (schema, f) {
                (Some(s), Some(f)) => (s, f),
                (None, None) => {
                    n[2] += 1;
                    continue;
                }
                (s, f) => {
                    n[5] += 1;
                    differ.push(format!(
                        "{design}@{name} [{}]: the runtime {} the schema, the generator {} it\n  schema: {}",
                        case.label,
                        if s.is_some() { "compiles" } else { "refuses" },
                        if f.is_some() { "writes" } else { "refuses" },
                        clip(&case.docs[0].1, 1500)
                    ));
                    continue;
                }
            };
            if own {
                n[1] += 1;
            }
            let decided = rt::tree_with(&Generator::new(&reg, root.unwrap()), self::design(design));
            let tree = decided.unwrap().ok().map(tree::Tree::new);
            assert_eq!(
                tree.is_some(),
                own,
                "{design}@{name}: a tree where there is code"
            );
            let mut long = 0;
            for inst in &case.instances {
                let twice = parse_with(inst.as_bytes(), &plain).is_err();
                let with = if twice { &dup_forms } else { &forms };
                for &(form, opts) in with {
                    let Ok(doc) = parse_with(inst.as_bytes(), &opts) else {
                        continue;
                    };
                    n[3] += 1;
                    let r = catch_unwind(AssertUnwindSafe(|| s.is_valid(doc.root()))).ok();
                    let g = catch_unwind(AssertUnwindSafe(|| (f.is_valid)(doc.root()))).ok();
                    if r == Some(false) {
                        n[4] += 1;
                    }
                    // The tree's verdict; the runtime's where it is left to it.
                    let t = match &tree {
                        Some(t) => catch_unwind(AssertUnwindSafe(|| t.is_valid(doc.root())))
                            .ok()
                            .and_then(|held| held.or(r)),
                        None => r,
                    };
                    let report = if r.is_some() && r == g && long < LONG.1 {
                        let c =
                            catch_unwind(AssertUnwindSafe(|| compare(&f, &s, doc.root(), twice)))
                                .unwrap_or(Err("a panic".to_string()));
                        long += usize::from(c.as_ref().is_ok_and(|&errors| errors > LONG.0));
                        c.err()
                    } else {
                        None
                    };
                    if r.is_none() || r != g || r != t || report.is_some() {
                        n[5] += 1;
                        let fault = if r.is_none() {
                            "the runtime"
                        } else if r == t && r == g {
                            n[8] += 1;
                            "the report"
                        } else if r != t {
                            n[6] += 1;
                            "deciding"
                        } else {
                            n[7] += 1;
                            "printing"
                        };
                        let show = |x: &Option<bool>| match x {
                            Some(b) => b.to_string(),
                            None => "a panic".to_string(),
                        };
                        let mut docs = String::new();
                        for (uri, text) in &case.docs {
                            docs.push_str(&format!("\n  schema {uri}: {}", clip(text, 1500)));
                        }
                        differ.push(format!(
                            "{design}@{name} [{}]: {fault} is at fault: generated {}, the tree {}, runtime {} ({form}){docs}\n  instance: {}{}",
                            case.label,
                            show(&g),
                            show(&t),
                            show(&r),
                            clip(inst, 600),
                            report.map_or(String::new(), |how| format!("\n  {}", clip(&how, 1500)))
                        ));
                    }
                }
            }
        }
        println!(
            "diff {design}@{name}: schemas {} (verdict code {}, refused {}), instance runs {} (invalid {}), disagreements {} (deciding {}, printing {}, reports {})",
            n[0], n[1], n[2], n[3], n[4], n[5], n[6], n[7], n[8]
        );
        for (t, x) in total.iter_mut().zip(n) {
            *t += x;
        }
    }
    println!(
        "diff total: schemas {} (verdict code {}, refused {}), instance runs {} (invalid {}), disagreements {} (deciding {}, printing {}, reports {})",
        total[0], total[1], total[2], total[3], total[4], total[5], total[6], total[7], total[8]
    );
    let shown: Vec<&String> = differ.iter().take(20).collect();
    assert!(
        differ.is_empty(),
        "{} disagreements; the first {}:\n{}",
        differ.len(),
        shown.len(),
        shown
            .iter()
            .map(|s| s.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    );
}

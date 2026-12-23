//! The deciding half of the generator against the interpreter, without a
//! module built (step 10.5b; `CODEGEN.md`, "Deciding and printing"): the
//! trees the generator would print (`../tree.rs` evaluates them), under the
//! six designs, on the differential's inputs (`../diff/`). No rustc runs
//! for a schema, so the whole corpus and tens of thousands of random schemas
//! fit in the merge's checks; what printing gets wrong is `diff.rs`'s to
//! find.
//!
//! A verdict other than the runtime's is a failure, and so is a panic, and a
//! part whose trees decided nothing (at the limit a pattern's may all hand
//! over). One line a part: its schemas (those the runtime compiles), their
//! trees, the instance runs, those the runtime finds invalid, those handed
//! over to the runtime near the depth bound, and the disagreements.
//!
//! And the same trees near the depth bound against an evaluator in three
//! values (`../../tests/shared/bound.rs`), which knows what a subschema cut
//! off leaves open: a tree's own verdict is right, whatever the runtime,
//! which refuses all that met the bound, says there.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use json_schema_check::codegen::{Generator, rt};
use json_schema_check::registry::{parse_options, parse_with};
use json_schema_check::validate::MAX_DEPTH;
use json_schema_check::{Registry, Schema};

#[path = "../../tests/shared/bound.rs"]
mod bound;
#[path = "../diff/mod.rs"]
mod diff;
#[path = "../tree.rs"]
mod tree;
include!("../design.rs");

/// The parts run under all six designs.
const PARTS: [&str; 10] = [
    "corpus:1:0",
    "random:71001:0:18000",
    "wide:71005:0:2000",
    "patterns:71002:0:3000",
    "objects:71003:0:3000",
    "marked:71004:0:3000",
    "dups",
    "edges",
    "marks",
    "names",
];
const DESIGNS: [&str; 6] = ["b2", "ba", "bt", "pt", "pa", "p2"];

/// The differential's chains, each `far` from the depth bound and at the
/// `limit` where generated code hands over, under the default design (the
/// design changes no depth, which `near.rs` checks).
const CHAINS: [&str; 32] = [
    "A", "ALM", "AN", "B", "F", "FA", "FG", "G", "GK", "H", "HF", "I", "IA", "IJ", "IR", "J", "K",
    "KL", "KR", "L", "LA", "LF", "LG", "LM", "M", "N", "P", "R", "RA", "S", "T", "U",
];

/// How many disagreements a part describes; it counts the rest.
const SHOWN: usize = 5;

#[test]
fn trees_against_the_runtime() {
    let (mut count, mut differ) = (0, Vec::new());
    for p in PARTS {
        count += part(p, &DESIGNS, &mut differ);
    }
    // The chains only where the rest agrees: a wrong tree can take for ever on
    // one (a dispatch that rules nothing out evaluates every branch at every
    // link).
    let chains = if count == 0 { &CHAINS[..] } else { &[] };
    for c in chains {
        for at in ["far", "limit"] {
            count += part(&format!("chains:{c}:{at}"), &DESIGNS[..1], &mut differ);
        }
    }
    assert!(
        count == 0,
        "{count} disagreements, deciding is at fault:\n{}",
        differ.join("\n")
    );
}

/// Runs one part's cases, on every processor; gives the number of
/// disagreements and describes the first few in `differ`.
fn part(name: &str, designs: &[&str], differ: &mut Vec<String>) -> usize {
    let cases = diff::part(name);
    let next = AtomicUsize::new(0);
    // schemas, trees, instance runs, invalid, handed over, disagreements
    let n: [AtomicUsize; 6] = std::array::from_fn(|_| AtomicUsize::new(0));
    let found = Mutex::new(Vec::new());
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    std::thread::scope(|s| {
        for _ in 0..threads {
            // A large stack: instances nested to the depth bound.
            std::thread::Builder::new()
                .stack_size(1 << 30)
                .spawn_scoped(s, || {
                    while let Some(c) = cases.get(next.fetch_add(1, Ordering::Relaxed)) {
                        case(name, designs, c, &n, &found);
                    }
                })
                .unwrap();
        }
    });
    let [schemas, trees, runs, invalid, over, count] = n.map(AtomicUsize::into_inner);
    println!(
        "trees {name}: schemas {schemas}, trees {trees}, instance runs {runs} (invalid {invalid}, handed over {over}), disagreements {count}"
    );
    let decided = over < runs || name.ends_with(":limit") && runs > 0;
    assert!(decided, "{name}: no tree decided anything");
    differ.extend(found.into_inner().unwrap());
    count
}

fn case(
    part: &str,
    designs: &[&str],
    case: &diff::Case,
    n: &[AtomicUsize; 6],
    found: &Mutex<Vec<String>>,
) {
    let add = |k: usize, x: usize| n[k].fetch_add(x, Ordering::Relaxed);
    let mut reg = Registry::new();
    let mut ids = case.docs.iter().map(|(u, t)| reg.add(u, t.as_bytes()));
    let Some(Ok(root)) = ids.next() else { return };
    if ids.any(|id| id.is_err()) {
        return;
    }
    let Ok(schema) = Schema::compile(&reg, root) else {
        return; // Refused by the runtime: `diff.rs` checks that both refuse it.
    };
    let trees: Vec<(&str, tree::Tree)> = designs
        .iter()
        .filter_map(|&d| {
            let decided = rt::tree_with(&Generator::new(&reg, root), design(d));
            Some((d, tree::Tree::new(decided.unwrap().ok()?)))
        })
        .collect();
    add(0, 1);
    add(1, trees.len());
    let plain = parse_options().depth_limit(20_000);
    for inst in &case.instances {
        // A duplicate key is refused by the validator's own options.
        let o = match parse_with(inst.as_bytes(), &plain) {
            Ok(_) => plain,
            Err(_) => plain.reject_duplicate_keys(false),
        };
        for (form, o) in [("parsed", o), ("with literals", o.keep_number_text(true))] {
            let Ok(doc) = parse_with(inst.as_bytes(), &o) else {
                continue;
            };
            let runtime = schema.is_valid(doc.root());
            for (d, t) in &trees {
                let got = catch_unwind(AssertUnwindSafe(|| t.is_valid(doc.root())));
                add(2, 1);
                add(3, usize::from(!runtime));
                add(4, usize::from(matches!(got, Ok(None))));
                let says = match got {
                    Ok(None) => continue,
                    Ok(Some(held)) if held == runtime => continue,
                    Ok(Some(held)) => held.to_string(),
                    Err(_) => "a panic".to_string(),
                };
                if add(5, 1) >= SHOWN {
                    continue;
                }
                let clip = |s: &str, n: usize| s.chars().take(n).collect::<String>();
                let docs: Vec<String> = case.docs.iter().map(|(_, t)| clip(t, 1500)).collect();
                let text = format!(
                    "{d}@{part} [{}]: the tree {says}, runtime {runtime} ({form})\n  schema: {}\n  instance: {}",
                    case.label,
                    docs.join("\n  with: "),
                    clip(inst, 600)
                );
                found.lock().unwrap().push(text);
            }
        }
    }
}

/// References that lead to themselves and consume nothing: the verdict is
/// the runtime's, which refuses the instance, whatever the keyword does with
/// the result. A loop of `$ref`s alone (`true`) is known when the code is
/// generated and gets no verdict code; one through another keyword hands
/// over when it runs.
#[test]
fn a_reference_loop_is_the_runtimes() {
    const LOOPS: &[(bool, &str)] = &[
        (true, r##""$ref":"#/$defs/l""##),
        (true, r##""not":{"$ref":"#/$defs/l"}"##),
        (true, r##""not":{"$ref":"#/$defs/m"}"##),
        (true, r##""oneOf":[{"$ref":"#/$defs/l"},true]"##),
        (true, r##""anyOf":[{"$ref":"#/$defs/l"},true]"##),
        (true, r##""if":{"$ref":"#/$defs/l"},"then":false"##),
        (
            true,
            r##""contains":{"$ref":"#/$defs/l"},"minContains":0,"maxContains":0"##,
        ),
        (true, r##""not":{"items":{"$ref":"#/$defs/l"}}"##),
        (true, r##""not":{"unevaluatedItems":{"$ref":"#/$defs/l"}}"##),
        (false, r##""not":{"$ref":"#/$defs/n"}"##),
        (false, r##""oneOf":[{"$ref":"#/$defs/n"},true]"##),
        (false, r##""if":{"$ref":"#/$defs/n"},"then":false"##),
    ];
    let run = || {
        for (alone, keywords) in LOOPS {
            let schema = format!(
                r##"{{{keywords},"$defs":{{"l":{{"$ref":"#/$defs/l"}},"m":{{"$ref":"#/$defs/o"}},"o":{{"$ref":"#/$defs/m"}},"n":{{"allOf":[{{"$ref":"#/$defs/n"}}]}}}}}}"##
            );
            let mut reg = Registry::new();
            let uri = "https://example.invalid/loop.json";
            let root = reg.add(uri, schema.as_bytes()).unwrap();
            let runtime = Schema::compile(&reg, root).unwrap();
            let doc = bound::parse("[1]");
            assert!(!runtime.is_valid(doc.root()), "{schema}");
            for d in DESIGNS {
                match rt::tree_with(&Generator::new(&reg, root), design(d)).unwrap() {
                    Ok(m) => {
                        assert!(!alone, "{d}: verdict code for {schema}");
                        assert_eq!(tree::Tree::new(m).is_valid(doc.root()), None, "{schema}");
                    }
                    Err(why) => assert!(*alone, "{d}: {why}: {schema}"),
                }
            }
        }
    };
    let thread = std::thread::Builder::new().stack_size(1 << 30);
    std::thread::scope(|s| thread.spawn_scoped(s, run).unwrap().join().unwrap());
}

/// Random schemas that lead to themselves, invert and count, entered far
/// from the depth bound, about where generated code hands over (32 levels
/// before it, less the longest path below), and at it. A tree that decides
/// is right by the reference, and differs from the runtime only where that
/// met the bound and refuses what is valid. One line a seed: the runs, those
/// handed over, the tree's own verdicts where the reference met the bound,
/// and those of them the runtime refuses.
#[test]
fn trees_near_the_bound_against_the_reference() {
    let count = |name: &str, or: usize| std::env::var(name).map_or(or, |n| n.parse().unwrap());
    let schemas = count("JSC_BOUND_SCHEMAS", 150);
    let seed = count("JSC_BOUND_SEED", 101) as u64;
    std::thread::scope(|s| {
        for seed in seed..seed + 4 {
            std::thread::Builder::new()
                .stack_size(1 << 30)
                .spawn_scoped(s, move || near_the_bound(schemas, seed))
                .unwrap();
        }
    });
}

fn near_the_bound(schemas: usize, seed: u64) {
    use bound::Known;
    let (mut runs, mut over, mut met, mut apart) = (0, 0, 0, 0);
    let mut r = bound::Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
    for _ in 0..schemas {
        let defs = bound::defs(&mut r);
        let texts = [false, true].map(|odd| bound::wrapped(&defs, odd));
        let mut reg = Registry::new();
        let docs = [0, 1].map(|i| {
            let uri = format!("https://example.invalid/{i}.json");
            reg.add(&uri, texts[i].as_bytes()).unwrap()
        });
        let compiled = docs.map(|root| {
            let trees = DESIGNS.map(|d| {
                let decided = rt::tree_with(&Generator::new(&reg, root), design(d));
                decided.unwrap().ok().map(tree::Tree::new)
            });
            (Schema::compile(&reg, root).unwrap(), trees)
        });
        let schema = bound::parse(&texts[0]);
        for _ in 0..3 {
            let inner = bound::instance(&mut r, 3);
            let hand_over = (MAX_DEPTH - 52..MAX_DEPTH - 28).step_by(3);
            for depth in hand_over.chain([3, MAX_DEPTH - 9, MAX_DEPTH - 1]) {
                let Some((known, cut, further)) = bound::reference(&schema, &inner, depth) else {
                    continue;
                };
                let (text, odd) = bound::nested(&inner, depth);
                let doc = bound::parse(&text);
                let (schema, trees) = &compiled[usize::from(odd)];
                let runtime = schema.is_valid(doc.root());
                for (d, t) in DESIGNS.iter().zip(trees) {
                    let Some(t) = t else { continue };
                    runs += 1;
                    let Some(held) = t.is_valid(doc.root()) else {
                        over += 1;
                        continue;
                    };
                    let at = || {
                        format!(
                            "{d}: the tree {held}, the runtime {runtime}, the reference {known:?} and {further:?}, {inner} at {depth}\n{defs}"
                        )
                    };
                    let right = if held { Known::True } else { Known::False };
                    assert!(known == right || further == right, "{}", at());
                    met += usize::from(cut);
                    if held != runtime {
                        // Never the other way round, and never but at the
                        // bound (`apart_list.rs`).
                        assert!(held && cut, "{}", at());
                        let report = schema.validate(doc.root());
                        let deep = "evaluation nested deeper than";
                        let deep = report.errors.iter().any(|e| e.message().contains(deep));
                        assert!(deep, "{}", at());
                        apart += 1;
                    }
                }
            }
        }
    }
    println!(
        "trees near the bound, seed {seed}: schemas {schemas}, runs {runs} (handed over {over}), decided where the reference met the bound {met}, of them refused by the runtime {apart}"
    );
    assert!(over > 0 && over < runs && met > 0, "too few of a kind");
}

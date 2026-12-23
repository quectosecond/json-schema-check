//! The near-bound tests (`CODEGEN.md`, "The depth bound, the runtime's
//! near it"): on cyclic schemas through every kind of link
//! (`near_list.rs`), instances nested deeper and deeper, the generated
//! verdict against the runtime's at every depth from where generated code
//! hands over to the runtime to past where the runtime meets `MAX_DEPTH`,
//! and at the shallow depths, under the default design, whose reports are
//! compared at the first depths and on both sides of the hand-over and of the
//! bound (step 10.4), and under each of the six designs counting its
//! hand-overs (step 10.5); and the hand-over
//! itself, counted, which must come no deeper than the runtime's bound.

use jsc_codegen_tests::near::{NEAR as GENERATED, NEAR_DESIGNS};
use jsc_codegen_tests::report::differs;
use json_schema_check::registry::{parse_options, parse_with};
use json_schema_check::{Registry, Schema};

include!("../near_list.rs");

/// Where generated code first hands over to the runtime, in levels of the
/// template, for each schema of `near_list.rs`, under every design: pinned
/// (step 10.5), because no verdict can see a hand-over that moves within
/// the margin (an `h` one short moves it by a depth, `CODEGEN-LESSONS.md`,
/// G46), while the design fixes it to the level: the first at which the
/// depth there plus the longest path below reaches `MAX_DEPTH` less the
/// margin. A change of the depth's count, the margin or `h` moves one of
/// them; one made on purpose updates this table.
const HANDOVER: &[(&str, usize)] = &[
    ("stack0", 0),
    ("stack1", 0),
    ("stack2", 1),
    ("stack3", 2031),
    ("stack4", 0),
    ("stack5", 0),
    ("stack8", 2031),
    ("stack9", 2031),
    ("stack10", 2031),
    ("stack11", 2031),
    ("stack12", 2031),
    ("stack13", 2031),
    ("stack14", 2031),
    ("items", 2032),
    ("prefix", 2032),
    ("additional", 2032),
    ("pattern", 2032),
    ("dependent", 1355),
    ("contains", 2032),
    ("anyof", 1355),
    ("oneof", 1355),
    ("kinds", 1355),
    ("not", 1016),
    ("ifthen", 1355),
    ("uneval_items", 2032),
    ("uneval_props", 2032),
    ("ref_hops", 1015),
    ("exact_if", 2031),
    ("allof_ifs", 2031),
    ("table", 2032),
    ("deferred", 2032),
    ("two_depths", 1016),
    ("inv_not", 2031),
    ("inv_if", 2031),
    ("inv_oneof", 2031),
    ("inv_contains", 2031),
    ("inv_uneval", 2030),
    ("inv_twice", 2030),
];

/// The instance: `tpl` nested `k` times around `leaf`.
fn nest(tpl: &str, leaf: &str, k: usize) -> String {
    let (pre, post) = tpl.split_once('@').unwrap();
    let mut s = String::with_capacity((pre.len() + post.len()) * k + leaf.len());
    for _ in 0..k {
        s.push_str(pre);
    }
    s.push_str(leaf);
    for _ in 0..k {
        s.push_str(post);
    }
    s
}

#[test]
fn near_the_bound() {
    std::thread::Builder::new()
        .stack_size(1 << 30)
        .spawn(run)
        .unwrap()
        .join()
        .unwrap();
}

fn run() {
    assert_eq!(NEAR.len(), GENERATED.len());
    assert_eq!(NEAR.len(), HANDOVER.len());
    let opts = parse_options().depth_limit(1 << 16);
    let mut differ = Vec::new();
    for (&(name, schema, tpl, ok, bad), &(generated, counting)) in NEAR.iter().zip(GENERATED) {
        assert_eq!(counting.len(), NEAR_DESIGNS.len());
        let mut reg = Registry::new();
        let root = reg
            .add(
                &format!("https://example.invalid/near/{name}.json"),
                schema.as_bytes(),
            )
            .unwrap();
        let s = Schema::compile(&reg, root).unwrap();
        let pinned = HANDOVER.iter().find(|(n, _)| *n == name).map(|&(_, k)| k);
        let mut check = |k: usize, reports: bool| {
            for leaf in [ok, bad] {
                let doc = parse_with(nest(tpl, leaf, k).as_bytes(), &opts).unwrap();
                let r = s.is_valid(doc.root());
                // The bound turns no failure into a success (the `inv_*`
                // schemas, whose bad leaf is invalid at every depth).
                assert!(
                    leaf == ok || !r || !name.starts_with("inv_"),
                    "{name}: depth {k}, leaf {leaf} is valid"
                );
                let g = (generated.is_valid)(doc.root());
                if g != r {
                    differ.push(format!(
                        "{name}: depth {k}, leaf {leaf}, default: runtime {r}"
                    ));
                }
                if let Some(how) = (reports && g == r)
                    .then(|| differs(&generated, &s, doc.root(), false))
                    .flatten()
                {
                    let how: String = how.chars().take(600).collect();
                    differ.push(format!("{name}: depth {k}, leaf {leaf}, the report: {how}"));
                }
                for (d, (f, _)) in NEAR_DESIGNS.iter().zip(counting) {
                    if f(doc.root()) != r {
                        differ.push(format!(
                            "{name}: depth {k}, leaf {leaf}, {d} counting: runtime {r}"
                        ));
                    }
                }
            }
        };
        // Where the runtime first fails the valid leaf: the bound.
        let at = |k: usize| {
            s.is_valid(
                parse_with(nest(tpl, ok, k).as_bytes(), &opts)
                    .unwrap()
                    .root(),
            )
        };
        let mut bound = 0;
        while bound <= 5000 && at(bound) {
            bound += 16;
        }
        assert!(
            bound <= 5000,
            "{name}: the runtime's bound past 5,000 levels"
        );
        while bound > 0 && !at(bound - 1) {
            bound -= 1;
        }
        let shallow = if tpl == "@" { 0..1 } else { 0..48 };
        for k in shallow.clone() {
            check(k, k < 3 || k == 10);
        }
        let mut firsts = Vec::new();
        for (d, &(count_fn, hits)) in NEAR_DESIGNS.iter().zip(counting) {
            let before = hits();
            let near_first = (shallow.start..bound + 8)
                .filter(|&k| k >= bound.saturating_sub(64))
                .find(|&k| {
                    let doc = parse_with(nest(tpl, ok, k).as_bytes(), &opts).unwrap();
                    let h = hits();
                    count_fn(doc.root());
                    hits() > h
                });
            // The hand-over comes before the runtime's bound, and is taken.
            let first = near_first
                .unwrap_or_else(|| panic!("{name}, {d}: generated code never handed over"));
            assert!(
                first <= bound,
                "{name}, {d}: handed over at {first}, past the bound at {bound}"
            );
            // And about the margin before it (step 10.5): generated code
            // hands over `MARGIN` (32) depths short of `MAX_DEPTH`, which is
            // `32 * bound / MAX_DEPTH` levels of these schemas, each level
            // the same number of depths; one level is allowed for rounding.
            // A margin removed, or cut below the interpreter's
            // `EXACT_DEPTH` (20), hands over later than this.
            let levels = (32 * bound / json_schema_check::validate::MAX_DEPTH).saturating_sub(1);
            assert!(
                bound <= 1 || bound - first >= levels,
                "{name}, {d}: handed over at {first}, {} levels before the bound at {bound}, not {levels}",
                bound - first
            );
            assert!(hits() > before);
            assert_eq!(
                Some(first),
                pinned,
                "{name}, {d}: handed over at {first}, pinned at {pinned:?}"
            );
            firsts.push(first);
        }
        for k in bound.saturating_sub(64)..bound + 8 {
            // The reports are long here, an error a level in some: compared
            // where the runtime takes over, and where its bound is.
            let edge = |at: usize| k.abs_diff(at) <= 1;
            check(k, edge(bound) || pinned.is_some_and(edge));
        }
        println!(
            "{name}: the runtime's bound at {bound} levels, generated code hands over from {firsts:?} ({NEAR_DESIGNS:?})"
        );
    }
    assert!(differ.is_empty(), "{}", differ.join("\n"));
}

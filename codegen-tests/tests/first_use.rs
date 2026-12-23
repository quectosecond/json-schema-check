//! A module's first use by several threads at once (`CODEGEN.md`, step
//! 10.4): its constants, its registry and its runtime's schema are statics
//! built on first need, so for every module of the suite, none used before
//! in this process, all threads start together and each must get the
//! runtime's results; and the same where `is_valid` itself is what first
//! needs the runtime, near the depth bound.

use std::sync::Barrier;

use jsc_codegen_tests::near::NEAR as NEAR_MODULES;
use jsc_codegen_tests::report::{ALL_OPTIONS, differs, render};
use jsc_codegen_tests::suite::SUITE;
use json_schema_check::Schema;
use json_schema_check::registry::{parse_options, parse_with};

include!("../suite_list.rs");
include!("../near_list.rs");

const THREADS: usize = 8;

/// `f(i, thread)` for each `i` below `n` on every thread, all threads
/// starting each `i` together. A thread whose `f` fails goes on to the next
/// `i`, so that the others are not left waiting, and fails at the end.
fn together(n: usize, f: impl Fn(usize, usize) + Sync) {
    let barrier = Barrier::new(THREADS);
    std::thread::scope(|s| {
        for t in 0..THREADS {
            let (barrier, f) = (&barrier, &f);
            std::thread::Builder::new()
                .stack_size(256 << 20)
                .spawn_scoped(s, move || {
                    let mut failed = 0;
                    for i in 0..n {
                        barrier.wait();
                        let run = std::panic::AssertUnwindSafe(|| f(i, t));
                        failed += usize::from(std::panic::catch_unwind(run).is_err());
                    }
                    assert_eq!(failed, 0, "modules that failed on thread {t}");
                })
                .unwrap();
        }
    });
}

#[test]
fn every_thread_gets_the_runtimes_reports() {
    let docs = suite_documents();
    let groups: Vec<(usize, Value<'_>)> = docs
        .iter()
        .flat_map(|(k, _, doc)| doc.root().array_iter().map(|g| (*k, g)))
        .collect();
    together(groups.len(), |i, t| {
        let (k, group) = groups[i];
        let Some(g) = SUITE[i] else { return };
        // The first call, each thread's another: the verdict, then a report of
        // each kind; what it says is checked after.
        let v = group
            .get("tests")
            .at(t % group.get("tests").len())
            .get("data");
        let first = match t % 5 {
            0 => Err((g.is_valid)(v)),
            o => Ok((g.validate_with)(v, ALL_OPTIONS[o - 1])),
        };
        let (reg, root) = suite_registry(group);
        let s = Schema::compile_as(&reg, root, SUITE_DRAFTS[k].1).unwrap();
        match first {
            Err(valid) => assert_eq!(valid, s.is_valid(v)),
            Ok(o) => assert_eq!(
                render(&o),
                render(&s.validate_with(v, ALL_OPTIONS[t % 5 - 1]))
            ),
        }
        assert_eq!(differs(&g, &s, v, false), None);
    });
}

#[test]
fn the_first_need_is_near_the_depth_bound() {
    let deep: Vec<_> = NEAR
        .iter()
        .map(|&(_, _, tpl, ok, _)| {
            // Past every schema's bound: the runtime is asked, and says no.
            let (pre, post) = tpl.split_once('@').unwrap();
            let k = if tpl == "@" { 0 } else { 4200 };
            let text = [&pre.repeat(k), ok, &post.repeat(k)].concat();
            parse_with(text.as_bytes(), &parse_options().depth_limit(1 << 16)).unwrap()
        })
        .collect();
    together(NEAR_MODULES.len(), |i, _| {
        assert!(
            !(NEAR_MODULES[i].0.is_valid)(deep[i].root()),
            "{}",
            NEAR[i].0
        );
    });
}

//! The `jscg` side: json-schema-check's generated validators (stage 10,
//! `CODEGEN.md`; bench/README.md, "The generated validators"), in a harness
//! built with `--features codegen` (`build.sh <machine> codegen`). The other
//! builds compile none of it: `main.rs` names this module after its last
//! line of code and calls [`main`] in place of two lines of comment, so that
//! no line number moves that a panic's location writes into their binaries.
//!
//! - `jsc-bench check` then also compares every generated module with the
//!   runtime ([`generated::check`]), and exits 1 if they differ.
//! - `jsc-bench run jscg` and `ab jscg` time them. Every other command, the
//!   control's `run jsc` among them, is `main.rs`'s own.

use crate::{cases::Case, check_case, cmd_check, generated, load_sets, timing};
use json_schema_check::registry;
use std::hint::black_box;
use std::path::Path;

/// Runs the process's command if it is this side's, and returns if not.
pub fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let command = match args.first().map(String::as_str) {
        Some("check") if args.len() >= 3 => run_check,
        Some("run" | "ab") if args.len() >= 4 && args[1] == "jscg" => run,
        _ => return,
    };
    // The stack the other sides run on (`main.rs`).
    let child = std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(move || command(&args))
        .expect("spawns");
    std::process::exit(match child.join() {
        Ok(true) => 0,
        _ => 1,
    });
}

fn run_check(args: &[String]) -> bool {
    let (data, sets) = (Path::new(&args[1]), &args[2..]);
    cmd_check(data, sets);
    generated::check(&load_sets(data, sets))
}

/// Times the side as `main.rs`'s `cmd_run` times the others: the cases that
/// `jsc`, `js` and `jsfast` agree on, and whose module agrees with `jsc`.
fn run(args: &[String]) -> bool {
    let all_rows = args[0] == "run";
    let only = std::env::var("JSC_BENCH_ONLY").ok();
    println!(
        "# jsc-bench {} side=jscg samples={} warmup={} target={:?}",
        args[0],
        timing::SAMPLES,
        timing::WARMUP,
        timing::TARGET
    );
    let mut first = generated::FirstUse::default();
    for (set, case) in &load_sets(Path::new(&args[2]), &args[3..]) {
        if only.as_ref().is_some_and(|o| !case.id.contains(o)) {
            continue;
        }
        // Before anything else touches the module.
        let used = if all_rows { first.take(case) } else { None };
        if let Some(why) = check_case(case).skip {
            println!("skip {set} {} {why}", case.id);
            continue;
        }
        match generated::compare(case) {
            Ok(c) if c.differ.is_empty() => {}
            Ok(c) => {
                println!("skip {set} {} jscg: {}", case.id, c.differ.join(" | "));
                continue;
            }
            Err(e) => {
                println!("skip {set} {} jscg: {e}", case.id);
                continue;
            }
        }
        if let Some((new, runtime)) = &used {
            generated::row(set, case, "compile", "-", "jscg", new);
            generated::row(set, case, "runtime", "-", "jscg", runtime);
        }
        if all_rows {
            parse(set, case);
        }
        generated::time_case(set, case);
    }
    true
}

/// The parse row: the `jsc` side's loop.
fn parse(set: &str, case: &Case) {
    let n = case.instances.len();
    let st = timing::time_keep(n, |keep| {
        for (_, b) in &case.instances {
            keep.push(registry::parse(black_box(b)).expect("parses"));
        }
        n as u64
    });
    generated::row(set, case, "parse", "-", "jscg", &st);
}

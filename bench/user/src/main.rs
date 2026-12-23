//! The user-build column (`CODEGEN.md`, "As a user builds it"): the
//! generated modules the harness's `jscg` side runs, and the interpreter
//! beside them, in a crate built by Cargo's default release profile.
//!
//!   jsc-user check <data-dir> <set>...           every module against the runtime
//!   jsc-user ab <jscg|jsc> <data-dir> <set>...   the scored rows of one side
//!
//! Its arguments, loops and rows are the harness's (`bench/src/main.rs`),
//! so that `bench/run.sh` runs it and `tables` reads it. There is no
//! `jsonschema` here to agree with: a case it refuses has rows here and
//! none elsewhere, and `tables` takes ratios over the cases both have.

#[path = "../../src/cases.rs"]
mod cases;
#[allow(dead_code)] // the harness's first-use rows
#[path = "../../src/generated.rs"]
mod generated;
#[path = "../../src/timing.rs"]
mod timing;

use cases::Case;
use std::path::Path;

fn load(data: &str, sets: &[String]) -> Vec<(String, Case)> {
    let mut out = Vec::new();
    for s in sets {
        let name = Path::new(s)
            .file_stem()
            .and_then(|x| x.to_str())
            .unwrap_or("set");
        for c in cases::load(Path::new(s), Path::new(data)) {
            out.push((name.to_string(), c));
        }
    }
    out
}

/// Times one side on every case whose module agrees with the interpreter.
fn ab(side: &str, all: &[(String, Case)]) {
    println!(
        "# jsc-user ab side={side} samples={} warmup={} target={:?}",
        timing::SAMPLES,
        timing::WARMUP,
        timing::TARGET
    );
    for (set, case) in all {
        let why = match generated::compare(case) {
            Ok(c) if c.differ.is_empty() => None,
            Ok(c) => Some(c.differ.join(" | ")),
            Err(e) => Some(e),
        };
        if let Some(why) = why {
            println!("skip {set} {} jscg: {why}", case.id);
        } else if side == "jscg" {
            generated::time_case(set, case);
        } else {
            generated::with_schema(case, |s| generated::time(set, case, side, s))
                .expect("compiled above");
        }
    }
}

fn run(args: &[String]) -> bool {
    match args.first().map(String::as_str) {
        Some("check") if args.len() >= 3 => generated::check(&load(&args[1], &args[2..])),
        Some("ab") if args.len() >= 4 && matches!(args[1].as_str(), "jscg" | "jsc") => {
            ab(&args[1], &load(&args[2], &args[3..]));
            true
        }
        _ => {
            eprintln!(
                "usage: jsc-user check <data-dir> <set>...\n       \
                 jsc-user ab <jscg|jsc> <data-dir> <set>...   (the scored rows)"
            );
            false
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // The stack every side of the harness runs on.
    let child = std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(move || run(&args))
        .expect("spawns");
    if !child.join().unwrap_or(false) {
        std::process::exit(1);
    }
}

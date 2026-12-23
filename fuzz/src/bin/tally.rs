//! Not a fuzz target: runs a check over random inputs for the generator, or
//! over a folder's files, without libFuzzer, and says what became of them and
//! how long they took (`fuzz/README.md`, "What the generator writes"). A
//! property nothing reaches is no property checked.
//!
//! `tally <validate|compile|codegen|bound> <count or folder>`; with `TALLY_SHOW` set it
//! writes the slowest case.

use std::time::Instant;
use std::{env, fs};

use json_schema_check_fuzz::case::Case;
use json_schema_check_fuzz::check::{self, TALLY};
use json_schema_check_fuzz::on_big_stack;

fn main() {
    let args: Vec<String> = env::args().collect();
    let [_, target, from] = &args[..] else {
        panic!("tally <validate|compile|codegen|bound> <count or folder>");
    };
    let run = match target.as_str() {
        "codegen" => check::codegen,
        "bound" => check::bound,
        "compile" => check::compile,
        _ => check::validate,
    };
    let decode = match target.as_str() {
        "bound" => Case::decode_deep,
        _ => Case::decode,
    };
    let inputs: Vec<Vec<u8>> = match from.parse::<usize>() {
        Ok(n) => {
            let mut x = 0x9E37_79B9_7F4A_7C15u64;
            let mut byte = || {
                x ^= x >> 12;
                x ^= x << 25;
                x ^= x >> 27;
                (x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 56) as u8
            };
            let mut input = |i: usize| -> Vec<u8> {
                let mut v: Vec<u8> = (0..60 + i % 1500).map(|_| byte()).collect();
                v[0] |= 1;
                v
            };
            (0..n).map(&mut input).collect()
        }
        Err(_) => {
            let files = fs::read_dir(from).expect("a folder");
            files
                .map(|f| fs::read(f.unwrap().path()).unwrap())
                .collect()
        }
    };
    let (n, start) = (inputs.len(), Instant::now());
    let mut slowest = (0.0, Vec::new());
    for input in inputs {
        let t = Instant::now();
        let kept = input.clone();
        if let Some(case) = decode(&input) {
            on_big_stack(move || run(&case));
        }
        let t = t.elapsed().as_secs_f64();
        if t > slowest.0 {
            slowest = (t, kept);
        }
    }
    let of = |n: &std::sync::atomic::AtomicU64| n.load(std::sync::atomic::Ordering::Relaxed);
    println!(
        "{target}: {n} inputs in {:.1} s (the slowest {:.0} ms): {} unparsed, {} refused, {} too costly, {} run ({} not in the other ways); instances: {} valid, {} invalid; trees: {} decided, {} left to the runtime, {} valid where the runtime refuses for depth; the reference answered {}, {} at the depth bound",
        start.elapsed().as_secs_f64(),
        slowest.0 * 1e3,
        of(&TALLY.unparsed),
        of(&TALLY.refused),
        of(&TALLY.costly),
        of(&TALLY.run),
        of(&TALLY.alone),
        of(&TALLY.valid),
        of(&TALLY.invalid),
        of(&TALLY.decided),
        of(&TALLY.left),
        of(&TALLY.shallower),
        of(&TALLY.referred),
        of(&TALLY.bound),
    );
    if env::var_os("TALLY_SHOW").is_some()
        && let Some(case) = decode(&slowest.1)
    {
        for t in case.docs.iter().map(|(_, t)| t).chain(&case.instances) {
            println!("{}", String::from_utf8_lossy(t));
        }
    }
}

//! Timing: smalti-json's method (its `benches/throughput.rs`), adapted to
//! work units far shorter than a file parse.
//!
//! A row times one unit of work (an instance set parsed, validated, or
//! both; a schema compiled) many times. One *sample* runs the unit `reps`
//! times back to back between two `Instant` reads, `reps` chosen so that a
//! sample lasts about `TARGET`; the unit's time in that sample is the
//! sample's time over `reps`. A row reports the median of its samples, with
//! p10, p90, best and mean, and a `dist` line: smalti-json's histogram of
//! each sample's time over the best, in the bins [1,1.02) [1.02,1.05)
//! [1.05,1.1) [1.1,1.2) [1.2,1.5) [1.5,inf).
//!
//! Work the unit keeps (parsed documents) is held in a vector reserved
//! before the clock starts and dropped after it stops, on both sides, as
//! smalti-json's JSONL rows do; errors a unit produces are dropped inside
//! it, since producing them is the work.

use std::hint::black_box;
use std::time::{Duration, Instant};

/// About how long one sample runs.
pub const TARGET: Duration = Duration::from_millis(1);
/// Samples per row, after `WARMUP` discarded ones.
pub const SAMPLES: usize = 31;
pub const WARMUP: usize = 3;
/// The most units a sample holds alive, so that rows keeping documents
/// stay within memory on a large instance set.
const MAX_KEPT: usize = 1 << 16;

pub struct Stats {
    pub reps: usize,
    pub times: Vec<f64>, // ns per unit, one per sample, in run order
}

const DIST_BIN_EDGES: [f64; 5] = [1.02, 1.05, 1.10, 1.20, 1.50];

impl Stats {
    fn sorted(&self) -> Vec<f64> {
        let mut s = self.times.clone();
        s.sort_by(f64::total_cmp);
        s
    }

    /// `med=... p10=... p90=... best=... mean=...` in ns, then the dist line.
    /// Two decimals: many verdict rows take under 15 ns, where one decimal
    /// rounded both binaries of an A/A pair to the same value (METRICS.md,
    /// round 1).
    pub fn summary(&self) -> (String, String) {
        let s = self.sorted();
        let n = s.len();
        let at = |q: f64| s[((q * (n - 1) as f64).floor() as usize).min(n - 1)];
        let best = s[0];
        let mean = s.iter().sum::<f64>() / n as f64;
        let mut counts = [0u32; 6];
        for &t in &s {
            let r = t / best;
            let bin = DIST_BIN_EDGES
                .iter()
                .position(|&e| r < e)
                .unwrap_or(DIST_BIN_EDGES.len());
            counts[bin] += 1;
        }
        let line = format!(
            "reps={} n={} med={:.2} p10={:.2} p90={:.2} best={:.2} mean={:.2}",
            self.reps,
            n,
            s[n / 2],
            at(0.10),
            at(0.90),
            best,
            mean
        );
        let dist = format!(
            "{}/{}/{}/{}/{}/{}",
            counts[0], counts[1], counts[2], counts[3], counts[4], counts[5]
        );
        (line, dist)
    }
}

/// How many units fill about `TARGET`, from timing one and then a few.
fn calibrate(mut one: impl FnMut()) -> usize {
    let t = Instant::now();
    one();
    let first = t.elapsed().max(Duration::from_nanos(1));
    let guess = (TARGET.as_nanos() / first.as_nanos()).clamp(1, 1 << 24) as usize;
    let probe = guess.clamp(1, 1 << 12);
    let t = Instant::now();
    for _ in 0..probe {
        one();
    }
    let per = (t.elapsed().as_nanos() / probe as u128).max(1);
    (TARGET.as_nanos() / per).clamp(1, 1 << 26) as usize
}

/// Times `unit`, which returns a value folded into a checksum so that
/// nothing it computes can be dropped by the optimiser.
pub fn time(mut unit: impl FnMut() -> u64) -> Stats {
    let reps = calibrate(|| {
        black_box(unit());
    });
    let mut times = Vec::with_capacity(SAMPLES);
    let mut sum = 0u64;
    for s in 0..WARMUP + SAMPLES {
        let t = Instant::now();
        for _ in 0..reps {
            sum = sum.wrapping_add(unit());
        }
        let dt = t.elapsed();
        if s >= WARMUP {
            times.push(dt.as_nanos() as f64 / reps as f64);
        }
    }
    black_box(sum);
    Stats { reps, times }
}

/// Times `unit`, which pushes what it keeps (`per_unit` items) into the
/// vector; the vector is emptied, outside the clock, after every sample.
pub fn time_keep<T>(per_unit: usize, mut unit: impl FnMut(&mut Vec<T>) -> u64) -> Stats {
    let mut keep: Vec<T> = Vec::new();
    let mut reps = calibrate(|| {
        black_box(unit(&mut keep));
        keep.clear();
    });
    reps = reps.min((MAX_KEPT / per_unit.max(1)).max(1));
    keep.reserve(reps * per_unit);
    let mut times = Vec::with_capacity(SAMPLES);
    let mut sum = 0u64;
    for s in 0..WARMUP + SAMPLES {
        let t = Instant::now();
        for _ in 0..reps {
            sum = sum.wrapping_add(unit(&mut keep));
        }
        let dt = t.elapsed();
        black_box(&keep);
        keep.clear();
        if s >= WARMUP {
            times.push(dt.as_nanos() as f64 / reps as f64);
        }
    }
    black_box(sum);
    Stats { reps, times }
}

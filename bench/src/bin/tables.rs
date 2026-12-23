//! Reads timed sessions (bench/run.sh) and prints the tables, the cells,
//! the A/A noise and the score (AGENTS.md, "How a change is judged").
//!
//!   tables table <session-dir>                 the comparison, every build in the session
//!   tables cells [--jscg] <session-dir> [<binary>]   one line per cell: set/case/phase/mode r
//!   tables aa [--jscg] <session-dir> <binary> <copy>   A/A; writes <session-dir>/aa-cells.<binary>.txt
//!   tables score [--equal | --with-a53] <before> <after> <noise> [<before> <after> <noise>]...
//!   tables parity <cells>...                   distance to parity under both scores
//!   tables guard [--equal | --with-a53] <before> <after> <noise>   the held-out guard
//!   tables judge [--jscg [--cell-guard]] [--equal | --with-a53] [--pads <before-pad> <after-pad>]
//!                <before-binary> <after-binary> <session-dir> <noise> [<session-dir> <noise>]...
//!                                              an A/B over its sessions: weighted scores, flags,
//!                                              losses, the merge test
//!   tables compare <session-dir> <side:binary> <side:binary>   geometric means of a over b
//!   tables goal <session-dir>...               a goal table of the generated code, a session each
//!   tables placement <before> <after> [<before> <after>]...   each cell's largest loss over
//!                                              placement A/As: a noise/placement-<core>.txt
//!
//! `<before>` and `<after>` are cells files (`tables cells`); `<noise>` is
//! `noise/<core>-<layout>.txt`, whose name says which core and layout the
//! cells are of. `score`, `guard` and `judge` take a cell's noise as the
//! larger of its A/A spread (that file) and its placement noise, the
//! cell's largest loss in the placement A/As (`placement-<core>.txt`
//! beside the spread file, if there is one), the latter capped at
//! [`PLACEMENT_BOUND`] (Decision 2026-11-09, PLAN.md). A cell the
//! placement A/As did not measure keeps its spread alone.
//!
//! A session's files are `<side>.<binary>.<run>.txt`. Pooling is
//! smalti-json's: a row's time is the median, over the session's runs, of
//! each run's median (ns per instance set, or per compile).
//!
//! A cell is one benchmark case (a schema, an instance set, a mode) x one
//! scored phase (validate, total) on one core; its ratio r is
//! json-schema-check's time (`jsc`) over jsonschema's defaults (`js`), both
//! from the same binary, so from one build with one set of flags (below 1:
//! faster). The binaries are bench/build.sh's: `jsco-a` the opt-in build,
//! which counts, `jscb-a` the default build, `jscm-a` the one with the
//! compile-time validators (`jsm`, a column, compared with `js` from
//! `jscb-a`).
//!
//! `--jscg`: the generated validators (stage 10). A change to the
//! generator is judged on `jscg` against its yardstick `jsm` (CODEGEN.md),
//! whose binary the generator does not reach, so that a judged session
//! times `jscg` alone, in the binaries of both sides. A cell is then
//! `jscg`'s own time in ns, its yardstick left out as the same number
//! before and after: log r before minus after is the same without it, and a
//! cell's change is its row's change of own time. Nothing in the session
//! takes a drift of the machine out of the ratio, as `js` does for `jsc`;
//! that is the interleaving's and the noise files', which are `jscg`'s own
//! (`noise/jscg/`). `parity` says nothing on such cells.
//!
//! The score (Decision 2026-11-04, PLAN.md): over a core's cells, the sum
//! of log r, except that the micro cases (`jsonschema`'s keyword cases,
//! ids `kw/...`) count as one cell per phase, the mean of their log r over
//! both modes. A change scores log r before minus after per cell; a cell
//! (or the micro cell) that moved by less than its noise counts as zero;
//! any single cell, each micro case included, that is worse by more than
//! its core's bound beyond its noise breaks the floor. Only the tuning set
//! is scored; parse and compile are reported beside it.
//!
//! Weighted cores (Decision 2026-11-18, PLAN.md; AGENTS.md, "Weighted
//! cores"): a layout's score is the sum of each core's score times the
//! core's weight, and a change passes the merge test if that weighted
//! score is positive in every scored layout (d16, f64, l64). A loss
//! blocks a merge only beyond the core's bound: the floor flags a tuning
//! cell worse by more than the bound beyond its noise, the guard a
//! held-out cell worse by more than the larger of the bound and its noise,
//! and a flagged cell is a loss only if json-schema-check's own time on
//! its row is more than the bound slower in two or more of the core's
//! scored layouts (the rule of 2026-11-11 with the core's bound for its
//! 5%). [`CORES`] holds the weights and bounds.
//!
//! The A53 dropped from rounds (Decision 2026-11-19, PLAN.md): from round
//! 29 on it has weight 0 and no bound in [`CORES`], and `score`, `guard`
//! and `judge` ignore a session of it, saying so in an `# ignored:` line,
//! so that a round's scripts may still list it. Two flags read otherwise:
//! `--with-a53` by the weights and bounds of 2026-11-18
//! ([`CORES_2026_11_18`], the A53 at 0.1 and 20%), which judged rounds 26
//! to 28; `--equal` by the rules before 2026-11-18 ([`EQUAL`] on every
//! core, the A53 included: every core weighing 1, the floor's 5%, the
//! guard's 3%, own time's 5%).
//!
//! The cells `score` lists as breaking the floor and `guard` as losses are
//! flags. `score` and `guard` read one session, so they flag and do not
//! decide; `judge` reads every session of an A/B (one per core and
//! layout) and decides which flagged cells are losses, and, given the
//! pads (`--pads`: a build of the before's source and one of the after's,
//! each placed otherwise, timed in the same sessions), reads each loss as
//! the rounds since 21 have: it follows the change if the after's pad is
//! slower than the before by more than the bound in every scored layout
//! where the cell lost and the before's pad within it in all of them,
//! and else follows the build.
//!
//! The held-out guard for the generator (Decision 2026-12-22, PLAN.md;
//! AGENTS.md, "The held-out guard for the generator"): `judge --jscg`
//! asks two things of the held-out set in place of the guard on every
//! cell. Its weighted score, taken as the tuning set's is (a change within
//! noise zero), is positive in every scored layout (the `HELD-OUT` lines);
//! and no held-out cell's own time is past the cap, the larger of
//! [`HELD_OUT_CAP`] and the cell's noise in that layout, in two or more of
//! its core's scored layouts, following the change by the pads. The pads
//! are read at the core's bound, as everywhere, in the layouts where the
//! cell is past the cap. A held-out cell that loses by the core's bound and
//! not by the cap is listed as `UNDER-CAP` with its own times and its pads'
//! reading, and blocks nothing. The floor, on the tuning set, is as it was.
//! `--cell-guard` keeps the guard on every cell, by which rounds 78 to 82
//! were judged; `--equal` and `--with-a53` are older rules and keep it too.
//!
//! `goal` reads a session of `bench/goal.sh`: the generated validators
//! (`jscg`, `jscg-a`) against `jsm`, their yardstick (`jscm-a`), and `js` and
//! `jsc` of the counted binary (`jsco-a`), the control (`jsc` in `jscg-a`)
//! and the user-build column (`jscu-a`), as CODEGEN.md lays the table out.
//! It reports and judges nothing. A mean is over the cases both sides of
//! its ratio have, the micro cases as one cell.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::process::exit;

const SIDES: [&str; 5] = ["jsc", "js", "jsfast", "jsm", "jscg"];
const SCORED: [(&str, &str); 4] = [
    ("validate", "verdict"),
    ("validate", "errors"),
    ("total", "verdict"),
    ("total", "errors"),
];
/// The A/A spread a cell without one is given, in percent.
const DEFAULT_NOISE: f64 = 1.0;
/// The most of a cell's loss in the placement A/As (two builds of the same
/// behaviour, placed differently) that counts as its noise, in percent;
/// past it a loss is real (Decision 2026-11-09, PLAN.md).
const PLACEMENT_BOUND: f64 = 10.0;
/// How far a held-out cell's own time may lose under a change to the
/// generator before it blocks, in percent, on every core (Decision
/// 2026-12-22, PLAN.md); a cell whose noise is larger has that for its cap.
const HELD_OUT_CAP: f64 = 15.0;
/// The scored layouts; every other (n23, n23f) is the next compiler's,
/// read but unscored.
const SCORED_LAYOUTS: [&str; 3] = ["d16", "f64", "l64"];

/// The cores a change is judged on: (name, weight, bound in percent), the
/// one place the weights and bounds in force are set (Decisions 2026-11-18
/// and 2026-11-19, PLAN.md; AGENTS.md, "Weighted cores"). The weight
/// multiplies the core's score in a layout's weighted score; the bound is
/// how far a loss must go before it blocks a merge: the floor's bound
/// beyond noise, the guard's least limit, and own time's bound in the
/// reading of flagged cells. A core with no bound is not judged (the A53
/// since 2026-11-19, weight 0): its sessions are ignored. The names are
/// those of the noise files, `<core>-<layout>.txt`.
const CORES: [(&str, f64, Option<f64>); 3] = [
    ("zen3", 1.0, Some(5.0)),
    ("a73", 0.25, Some(10.0)),
    ("a53", 0.0, None),
];

/// The weights and bounds of the decision of 2026-11-18, before the A53
/// left the rounds, for `--with-a53`: rounds 26 to 28 were judged by them.
/// Kept as they were, whatever [`CORES`] becomes.
const CORES_2026_11_18: [(&str, f64, f64); 3] =
    [("zen3", 1.0, 5.0), ("a73", 0.25, 10.0), ("a53", 0.1, 20.0)];

/// Which rules `score`, `guard` and `judge` read by.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Reading {
    /// [`CORES`], the rules in force.
    Weighted,
    /// `--with-a53`: [`CORES_2026_11_18`].
    WithA53,
    /// `--equal`: [`EQUAL`] on every core, the rules before 2026-11-18.
    Equal,
}

/// How a core's cells are judged: its weight in the score and its bounds,
/// in percent.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Rule {
    weight: f64,
    /// The floor: no tuning cell more than this much worse beyond its noise.
    floor: f64,
    /// The held-out guard: no held-out cell worse by more than this, or
    /// than its noise if that is wider.
    guard: f64,
    /// A flagged cell is a loss if json-schema-check's own time on its
    /// row is more than this much slower in two or more scored layouts.
    own: f64,
}

/// The rules before 2026-11-18, for `--equal`: every core weighing the
/// same, the floor 5% beyond noise (Decision 2026-11-04), the guard
/// smalti-json's 3% (AGENTS.md, "Held-out guard"), own time 5% (Decision
/// 2026-11-11).
const EQUAL: Rule = Rule {
    weight: 1.0,
    floor: 5.0,
    guard: 3.0,
    own: 5.0,
};

impl Rule {
    /// A weighted core's rule: its weight, and its bound in each place.
    const fn of(weight: f64, bound: f64) -> Rule {
        Rule {
            weight,
            floor: bound,
            guard: bound,
            own: bound,
        }
    }
}

/// A core's rule under a reading: its weight and bound from [`CORES`] or
/// [`CORES_2026_11_18`], or [`EQUAL`] (for any core, as before
/// 2026-11-18); `None` for a core the reading does not judge.
fn rule(core: &str, reading: Reading) -> Option<Rule> {
    let found = match reading {
        Reading::Equal => return Some(EQUAL),
        Reading::Weighted => CORES
            .iter()
            .find(|c| c.0 == core)
            .map(|&(_, weight, bound)| bound.map(|b| Rule::of(weight, b))),
        Reading::WithA53 => CORES_2026_11_18
            .iter()
            .find(|c| c.0 == core)
            .map(|&(_, weight, bound)| Some(Rule::of(weight, bound))),
    };
    found.unwrap_or_else(|| {
        die(&format!(
            "core {core:?}: no weight or bound in CORES (a noise file is named <core>-<layout>.txt)"
        ))
    })
}

/// The sessions a reading judges, given by their noise files: each one's
/// index and its core's rule; and the indices of those it ignores (a core
/// with no bound, the A53 since 2026-11-19).
fn judged(noises: &[&str], reading: Reading) -> (Vec<(usize, Rule)>, Vec<usize>) {
    let (mut keep, mut ignored) = (Vec::new(), Vec::new());
    for (i, n) in noises.iter().enumerate() {
        match rule(&core_layout(n).0, reading) {
            Some(r) => keep.push((i, r)),
            None => ignored.push(i),
        }
    }
    (keep, ignored)
}

/// The line that says a session was ignored: `what` names it.
fn ignored_note(what: &str, noise: &str) -> String {
    let (core, layout) = core_layout(noise);
    format!(
        "# ignored: {what} ({core} {layout}): the {core} is not judged in rounds since 2026-11-19 \
         (weight 0, no bound); --with-a53 reads it by the rules of 2026-11-18"
    )
}

/// What a command prints when every session given was ignored.
const NOTHING_JUDGED: &str =
    "NOTHING JUDGED: every session given is of a core not judged (--with-a53 reads the A53's)";

/// The floor's flag: a tuning cell `change`% slower (its ratio r) than
/// before, beyond the rule's floor past its noise.
fn floor_flag(change: f64, noise: f64, r: Rule) -> bool {
    change > r.floor + noise
}

/// The guard's limit for a held-out cell: the larger of the rule's guard
/// and the cell's noise; a change beyond it is flagged.
fn guard_limit(noise: f64, r: Rule) -> f64 {
    noise.max(r.guard)
}

/// Whether own time, after over before, is a loss in one layout.
fn own_lost(own: f64, r: Rule) -> bool {
    own > 1.0 + r.own / 100.0
}

/// Whether a held-out cell's own time, after over before, is past the cap
/// of the generator's guard in one layout, where the cell's noise is
/// `noise` percent.
fn past_cap(own: f64, noise: f64) -> bool {
    own > 1.0 + HELD_OUT_CAP.max(noise) / 100.0
}

/// The reading of flagged cells by own time (Decision 2026-11-11 with the
/// core's bound, Decision 2026-11-18): a loss if own time lost in two or
/// more of the core's scored layouts.
fn is_loss(own_in_scored_layouts: &[f64], r: Rule) -> bool {
    own_in_scored_layouts
        .iter()
        .filter(|x| own_lost(**x, r))
        .count()
        >= 2
}

/// The core and layout a noise file is for, from its name,
/// `<core>-<layout>.txt`.
fn core_layout(path: &str) -> (String, String) {
    let name = std::path::Path::new(path)
        .file_name()
        .and_then(|f| f.to_str())
        .unwrap_or("");
    let stem = name.strip_suffix(".txt").unwrap_or(name);
    match stem.split_once('-') {
        Some((c, l)) => (c.to_string(), l.to_string()),
        None => (stem.to_string(), String::new()),
    }
}

/// What a cell is a time of.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Judged {
    /// `jsc` over `js` in the same binary.
    Runtime,
    /// `jscg`, its yardstick the same before and after (`--jscg`).
    Generated,
}

impl Judged {
    /// The side whose own time is read.
    fn side(self) -> &'static str {
        match self {
            Judged::Runtime => "jsc",
            Judged::Generated => "jscg",
        }
    }

    /// A binary's cells.
    fn cells(self, p: &Pooled, bin: &str) -> Cells {
        match self {
            Judged::Runtime => cells(p, bin, "js", bin),
            Judged::Generated => times(p, (self.side(), bin)),
        }
    }
}

/// Leading options: `--equal` or `--with-a53`, `--pads <before-pad>
/// <after-pad>`, `--jscg`, and with it `--cell-guard`.
struct Opts {
    reading: Reading,
    pads: Option<(String, String)>,
    what: Judged,
    /// `--cell-guard`: the generator's held-out guard as before 2026-12-22.
    cell_guard: bool,
}

impl Opts {
    /// Whether the held-out set is judged by its gain and the cap (Decision
    /// 2026-12-22): a change to the generator, by the rules in force.
    fn by_gain(&self) -> bool {
        self.what == Judged::Generated && self.reading == Reading::Weighted && !self.cell_guard
    }
}

fn opts(args: &[String]) -> (Opts, &[String]) {
    let mut o = Opts {
        reading: Reading::Weighted,
        pads: None,
        what: Judged::Runtime,
        cell_guard: false,
    };
    let mut a = args;
    fn set(o: &mut Opts, r: Reading) {
        if o.reading != Reading::Weighted && o.reading != r {
            die("--equal and --with-a53 are two readings: give one");
        }
        o.reading = r;
    }
    loop {
        match a.first().map(String::as_str) {
            Some("--equal") => {
                set(&mut o, Reading::Equal);
                a = &a[1..];
            }
            Some("--with-a53") => {
                set(&mut o, Reading::WithA53);
                a = &a[1..];
            }
            Some("--jscg") => {
                o.what = Judged::Generated;
                a = &a[1..];
            }
            Some("--cell-guard") => {
                o.cell_guard = true;
                a = &a[1..];
            }
            Some("--pads") if a.len() >= 3 => {
                o.pads = Some((a[1].clone(), a[2].clone()));
                a = &a[3..];
            }
            _ => return (o, a),
        }
    }
}

/// A line saying which reading is in force.
fn rule_note(reading: Reading) -> String {
    const HOW: &str =
        "the floor the bound beyond noise, the guard the bound or the noise, own time the bound";
    match reading {
        Reading::Equal => format!(
            "# rule: equal weights (--equal, the rules before 2026-11-18): every core weight {}, \
             floor {}% beyond noise, guard {}% or the noise, own time {}%",
            EQUAL.weight, EQUAL.floor, EQUAL.guard, EQUAL.own
        ),
        Reading::Weighted => {
            let cores: Vec<String> = CORES
                .iter()
                .map(|(c, w, b)| match b {
                    Some(b) => format!("{c} weight {w} bound {b}%"),
                    None => format!("{c} not judged (weight {w}, no bound: its sessions ignored)"),
                })
                .collect();
            format!(
                "# rule: weighted cores (Decisions 2026-11-18 and 2026-11-19): {}; {HOW}",
                cores.join(", ")
            )
        }
        Reading::WithA53 => {
            let cores: Vec<String> = CORES_2026_11_18
                .iter()
                .map(|(c, w, b)| format!("{c} weight {w} bound {b}%"))
                .collect();
            format!(
                "# rule: weighted cores of 2026-11-18 (--with-a53, as rounds 26 to 28 were \
                 judged): {}; {HOW}",
                cores.join(", ")
            )
        }
    }
}

/// A line saying how a change to the generator's held-out set is read.
fn held_out_note(by_gain: bool) -> String {
    if by_gain {
        format!(
            "# rule: the held-out guard for the generator (Decision 2026-12-22): the held-out set's \
             weighted score positive in every scored layout, and no cell's own time past \
             {HELD_OUT_CAP}% (or its noise) in two or more of its core's scored layouts, following \
             the change by the pads (read at the core's bound)"
        )
    } else {
        "# rule: the held-out guard on every cell, as rounds 78 to 82 were judged".to_string()
    }
}

/// (set, case, phase, mode, side, binary)
type RowKey = (String, String, String, String, String, String);

struct Session {
    rows: BTreeMap<RowKey, Vec<f64>>,
    sizes: BTreeMap<(String, String), (u64, u64)>,
    skips: BTreeMap<(String, String, String), String>,
    runs: BTreeSet<u32>,
}

fn load(dir: &str) -> Session {
    let mut s = Session {
        rows: BTreeMap::new(),
        sizes: BTreeMap::new(),
        skips: BTreeMap::new(),
        runs: BTreeSet::new(),
    };
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap_or_else(|e| die(&format!("{dir}: {e}")))
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .collect();
    names.sort();
    for name in names {
        let p: Vec<&str> = name.split('.').collect();
        if p.len() != 4 || p[3] != "txt" || !SIDES.contains(&p[0]) {
            continue;
        }
        let Ok(run) = p[2].parse::<u32>() else {
            continue;
        };
        let (side, binary) = (p[0], p[1]);
        s.runs.insert(run);
        let text = fs::read_to_string(format!("{dir}/{name}"))
            .unwrap_or_else(|e| die(&format!("{name}: {e}")));
        for line in text.lines() {
            let t: Vec<&str> = line.split_whitespace().collect();
            if t.first() == Some(&"row") && t.len() > 8 {
                let med = t.iter().find_map(|x| x.strip_prefix("med="));
                let num = |k: &str| {
                    t.iter()
                        .find_map(|x| x.strip_prefix(k)?.parse::<u64>().ok())
                };
                let (Some(med), Some(inst), Some(bytes)) = (med, num("inst="), num("bytes="))
                else {
                    continue;
                };
                let key = (t[1], t[2], t[3], t[4], t[5], binary);
                let key = (
                    key.0.into(),
                    key.1.into(),
                    key.2.into(),
                    key.3.into(),
                    key.4.into(),
                    key.5.into(),
                );
                s.rows
                    .entry(key)
                    .or_default()
                    .push(med.parse().unwrap_or(f64::NAN));
                let size = (inst, bytes);
                let old = s.sizes.insert((t[1].into(), t[2].into()), size);
                if old.is_some_and(|o| o != size) {
                    die(&format!(
                        "{name}: {} has other instances than in another file",
                        t[2]
                    ));
                }
            } else if t.first() == Some(&"skip") && t.len() >= 3 {
                let why = line.splitn(4, ' ').nth(3).unwrap_or("").trim().to_string();
                s.skips
                    .insert((t[1].into(), t[2].into(), format!("{side}.{binary}")), why);
            }
        }
    }
    s
}

fn median(xs: &[f64]) -> f64 {
    let mut s = xs.to_vec();
    s.sort_by(f64::total_cmp);
    let n = s.len();
    if n % 2 == 1 {
        s[n / 2]
    } else {
        (s[n / 2 - 1] + s[n / 2]) / 2.0
    }
}

type Pooled = HashMap<RowKey, f64>;

fn pooled(s: &Session) -> Pooled {
    s.rows.iter().map(|(k, v)| (k.clone(), median(v))).collect()
}

fn get(
    p: &Pooled,
    set: &str,
    case: &str,
    phase: &str,
    mode: &str,
    side: &str,
    bin: &str,
) -> Option<f64> {
    p.get(&(
        set.into(),
        case.into(),
        phase.into(),
        mode.into(),
        side.into(),
        bin.into(),
    ))
    .copied()
}

/// "set/case/phase/mode" -> r: `jsc` on `bin` over `yard_side` on `yard_bin`.
type Cells = BTreeMap<String, f64>;

fn cells(p: &Pooled, bin: &str, yard_side: &str, yard_bin: &str) -> Cells {
    ratios(p, ("jsc", bin), (yard_side, yard_bin))
}

/// "set/case/phase/mode" -> the time of one side on one binary, ns, every
/// scored row it has.
fn times(p: &Pooled, of: (&str, &str)) -> Cells {
    p.iter()
        .filter(|((_, _, phase, mode, side, b), _)| {
            (side.as_str(), b.as_str()) == of && SCORED.contains(&(phase.as_str(), mode.as_str()))
        })
        .map(|((st, case, phase, mode, ..), t)| (format!("{st}/{case}/{phase}/{mode}"), *t))
        .collect()
}

/// "set/case/phase/mode" -> the time of one side on one binary over
/// another's, every scored row both have.
fn ratios(p: &Pooled, over: (&str, &str), under: (&str, &str)) -> Cells {
    let mut out = Cells::new();
    for ((st, case, phase, mode, side, b), t) in p {
        if side != over.0 || b != over.1 || !SCORED.contains(&(phase.as_str(), mode.as_str())) {
            continue;
        }
        if let Some(y) = get(p, st, case, phase, mode, under.0, under.1) {
            out.insert(format!("{st}/{case}/{phase}/{mode}"), t / y);
        }
    }
    out
}

/// A cell key's parts: (set, case, phase, mode).
fn parts(key: &str) -> (&str, &str, &str, &str) {
    let (set, rest) = key.split_once('/').unwrap_or((key, ""));
    let (rest, mode) = rest.rsplit_once('/').unwrap_or((rest, ""));
    let (case, phase) = rest.rsplit_once('/').unwrap_or((rest, ""));
    (set, case, phase, mode)
}

fn group(case: &str) -> &str {
    case.split('/').next().unwrap_or(case)
}

fn is_micro(case: &str) -> bool {
    group(case) == "kw"
}

fn micro_key(set: &str, phase: &str) -> String {
    format!("{set}/micro/{phase}")
}

fn geo(xs: &[f64]) -> f64 {
    if xs.is_empty() {
        return f64::NAN;
    }
    (xs.iter().map(|x| x.ln()).sum::<f64>() / xs.len() as f64).exp()
}

fn mean(xs: &[f64]) -> f64 {
    xs.iter().sum::<f64>() / xs.len() as f64
}

/// The distance to parity of one set's cells, in the score's units: the
/// score as it was until 2026-11-04 (every cell alone) and as it is now
/// (the micro cases one cell per phase). Returns (old, cells, new, cells).
fn parity(c: &Cells, set: &str) -> (f64, usize, f64, usize) {
    let (mut old, mut n_old, mut new, mut n_new) = (0.0, 0, 0.0, 0);
    let mut micro: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
    for (k, r) in c {
        let (st, case, phase, _) = parts(k);
        if st != set {
            continue;
        }
        old += r.ln();
        n_old += 1;
        if is_micro(case) {
            micro.entry(phase).or_default().push(r.ln());
        } else {
            new += r.ln();
            n_new += 1;
        }
    }
    for v in micro.values() {
        new += mean(v);
        n_new += 1;
    }
    (old, n_old, new, n_new)
}

fn fmt_ns(ns: f64) -> String {
    if ns >= 1e6 {
        format!("{:.2} ms", ns / 1e6)
    } else if ns >= 1e3 {
        format!("{:.2} us", ns / 1e3)
    } else {
        format!("{ns:.1} ns")
    }
}

fn opt_ns(x: Option<f64>) -> String {
    x.map_or("--".into(), fmt_ns)
}

fn opt_r(a: Option<f64>, b: Option<f64>) -> String {
    match (a, b) {
        (Some(a), Some(b)) => format!("{:.2}", a / b),
        _ => "--".into(),
    }
}

/// The jsc binaries of a session that have `js` from the same binary, the
/// counted build first.
fn builds(p: &Pooled) -> Vec<String> {
    let mut bins: BTreeSet<String> = BTreeSet::new();
    for (_, _, _, _, side, b) in p.keys() {
        if side == "jsc" {
            bins.insert(b.clone());
        }
    }
    let mut v: Vec<String> = bins
        .into_iter()
        .filter(|b| p.keys().any(|k| k.4 == "js" && &k.5 == b))
        .collect();
    let rank = |b: &str| match b {
        "jsco-a" => 0,
        "jscb-a" => 1,
        _ => 2,
    };
    v.sort_by_key(|b| (rank(b), b.clone()));
    v
}

fn label(bin: &str) -> &'static str {
    match bin {
        "jsco-a" => "the opt-in build (counted)",
        "jscb-a" => "the default build",
        "jscm-a" => "the default build with jsonschema's `macros` feature",
        _ => "another build",
    }
}

fn summary(c: &Cells, set: &str) {
    println!("| cases | cells | phase | mode | geometric mean r | cells r<1 | min r | max r | sum log r |");
    println!("|---|---:|---|---|---:|---:|---:|---:|---:|");
    let groups: BTreeSet<&str> = c
        .keys()
        .map(|k| parts(k))
        .filter(|p| p.0 == set)
        .map(|p| group(p.1))
        .collect();
    for g in groups.iter().copied().chain(["all"]) {
        for (phase, mode) in SCORED {
            let v: Vec<f64> = c
                .iter()
                .filter(|(k, _)| {
                    let (st, case, ph, md) = parts(k);
                    st == set && ph == phase && md == mode && (g == "all" || group(case) == g)
                })
                .map(|(_, r)| *r)
                .collect();
            if v.is_empty() {
                continue;
            }
            let min = v.iter().copied().fold(f64::INFINITY, f64::min);
            let max = v.iter().copied().fold(0.0, f64::max);
            println!(
                "| {g} | {} | {phase} | {mode} | {:.2} | {} | {min:.2} | {max:.2} | {:+.2} |",
                v.len(),
                geo(&v),
                v.iter().filter(|r| **r < 1.0).count(),
                v.iter().map(|r| r.ln()).sum::<f64>()
            );
        }
    }
}

/// Geometric mean, per case group, phase and mode, of side a on bin_a over
/// side b on bin_b.
fn compare(p: &Pooled, set: &str, a: (&str, &str), b: (&str, &str), phases: &[(&str, &str)]) {
    println!("| cases | phase | mode | rows | geometric mean | min | max |");
    println!("|---|---|---|---:|---:|---:|---:|");
    let cases: BTreeSet<&String> = p.keys().filter(|k| k.0 == set).map(|k| &k.1).collect();
    let groups: BTreeSet<&str> = cases.iter().map(|c| group(c)).collect();
    for g in groups.iter().copied().chain(["all"]) {
        for (phase, mode) in phases {
            let v: Vec<f64> = cases
                .iter()
                .filter(|c| g == "all" || group(c) == g)
                .filter_map(|c| {
                    Some(
                        get(p, set, c, phase, mode, a.0, a.1)?
                            / get(p, set, c, phase, mode, b.0, b.1)?,
                    )
                })
                .collect();
            if v.is_empty() {
                continue;
            }
            let min = v.iter().copied().fold(f64::INFINITY, f64::min);
            let max = v.iter().copied().fold(0.0, f64::max);
            println!(
                "| {g} | {phase} | {mode} | {} | {:.3} | {min:.2} | {max:.2} |",
                v.len(),
                geo(&v)
            );
        }
    }
}

fn cmd_table(dir: &str) {
    let s = load(dir);
    let p = pooled(&s);
    let runs: Vec<String> = s.runs.iter().map(|r| r.to_string()).collect();
    println!(
        "session {dir}: {} runs ({}); time per instance set (compile: per schema), median of the runs' medians\n",
        runs.len(),
        runs.join(" ")
    );
    let bs = builds(&p);
    let sets = ["tuning", "heldout"];
    for b in &bs {
        let c = cells(&p, b, "js", b);
        for set in sets {
            if !c.keys().any(|k| parts(k).0 == set) {
                continue;
            }
            println!("## {set} set, {} (`jsc` and `js` from {b})\n", label(b));
            summary(&c, set);
            let (old, n_old, new, n_new) = parity(&c, set);
            println!(
                "\n{set}, {b}: distance to parity (sum of log r) {old:+.2} over {n_old} cells, \
                 each alone (the score until 2026-11-04); {new:+.2} over {n_new} cells, \
                 the micro cases one cell per phase (the score since)\n"
            );
        }
    }
    let all_scored: Vec<(&str, &str)> = SCORED.to_vec();
    if bs.len() >= 2 {
        let (a, b) = (&bs[0], &bs[1]);
        for set in sets {
            println!("## {set} set: the two builds compared, time on {a} over time on {b}\n");
            println!("`jsc` (json-schema-check):\n");
            compare(
                &p,
                set,
                ("jsc", a),
                ("jsc", b),
                &[&[("compile", "-"), ("parse", "-")][..], &all_scored[..]].concat(),
            );
            println!("\n`js` (jsonschema, the same code in both: a check on the yardstick):\n");
            compare(
                &p,
                set,
                ("js", a),
                ("js", b),
                &[&[("compile", "-"), ("parse", "-")][..], &all_scored[..]].concat(),
            );
            println!();
        }
    }
    if p.keys().any(|k| k.4 == "jsm") {
        let counted = bs.first().cloned().unwrap_or_default();
        for set in sets {
            println!("## {set} set: jsonschema's compile-time validators (`jsm`, a column)\n");
            println!("`jsm` (jscm-a) over `js` (jscb-a): below 1, the compile-time validator is faster\n");
            compare(
                &p,
                set,
                ("jsm", "jscm-a"),
                ("js", "jscb-a"),
                &[&[("parse", "-")][..], &all_scored[..]].concat(),
            );
            println!("\n`jsc` ({counted}) over `jsm` (jscm-a): the ratio r against the column\n");
            compare(
                &p,
                set,
                ("jsc", counted.as_str()),
                ("jsm", "jscm-a"),
                &all_scored,
            );
            let c = cells(&p, &counted, "jsm", "jscm-a");
            let (old, n_old, new, n_new) = parity(&c, set);
            if n_old > 0 {
                println!(
                    "\n{set}: against `jsm`, distance to parity {old:+.2} over {n_old} cells each alone, \
                     {new:+.2} over {n_new} cells with the micro cases pooled (not scored)"
                );
            }
            println!();
        }
    }
    println!("## parse and compile (unscored): geometric mean of `jsc`'s time over `js`'s, the same binary\n");
    println!("| build | set | cases | parse r | compile r |");
    println!("|---|---|---|---:|---:|");
    for b in &bs {
        for set in sets {
            let cases: BTreeSet<&String> = p.keys().filter(|k| k.0 == set).map(|k| &k.1).collect();
            let groups: BTreeSet<&str> = cases.iter().map(|c| group(c)).collect();
            for g in groups.iter().copied().chain(["all"]) {
                let ratio = |phase: &str| {
                    let v: Vec<f64> = cases
                        .iter()
                        .filter(|c| g == "all" || group(c) == g)
                        .filter_map(|c| {
                            Some(
                                get(&p, set, c, phase, "-", "jsc", b)?
                                    / get(&p, set, c, phase, "-", "js", b)?,
                            )
                        })
                        .collect();
                    (geo(&v), v.len())
                };
                let (pr, n) = ratio("parse");
                if n == 0 {
                    continue;
                }
                println!(
                    "| {b} | {set} | {g} ({n}) | {pr:.2} | {:.2} |",
                    ratio("compile").0
                );
            }
        }
    }
    println!("\n## every case: ns per instance set (compile: per schema); r is `jsc` over `js` from the same binary\n");
    let (o, d) = ("jsco-a", "jscb-a");
    println!("| set | case | inst | bytes | phase | mode | jsc {o} | jsc {d} | js {o} | js {d} | jsm | r {o} | r {d} | jsc {o} / jsm |");
    println!("|---|---|---:|---:|---|---|---:|---:|---:|---:|---:|---:|---:|---:|");
    let mut keys: Vec<&(String, String)> = s.sizes.keys().collect();
    keys.sort_by_key(|k| (k.0 != "tuning", k.1.clone()));
    for k in keys {
        let (set, case) = (k.0.as_str(), k.1.as_str());
        let (n, bytes) = s.sizes[k];
        for (phase, mode) in [("compile", "-"), ("parse", "-")].into_iter().chain(SCORED) {
            let g = |side: &str, bin: &str| get(&p, set, case, phase, mode, side, bin);
            let (to, td, jo, jd, m) = (
                g("jsc", o),
                g("jsc", d),
                g("js", o),
                g("js", d),
                g("jsm", "jscm-a"),
            );
            if to.is_none() && td.is_none() {
                continue;
            }
            println!(
                "| {set} | {case} | {n} | {bytes} | {phase} | {mode} | {} | {} | {} | {} | {} | {} | {} | {} |",
                opt_ns(to),
                opt_ns(td),
                opt_ns(jo),
                opt_ns(jd),
                opt_ns(m),
                opt_r(to, jo),
                opt_r(td, jd),
                opt_r(to, m)
            );
        }
    }
    if !s.skips.is_empty() {
        println!("\nnot timed:");
        for ((set, case, who), why) in &s.skips {
            println!("  {set} {case} {who}: {why}");
        }
    }
}

/// `cells` and `aa` take `--jscg` alone of the options.
fn what(args: &[String]) -> (Judged, &[String]) {
    let (o, rest) = opts(args);
    if o.reading != Reading::Weighted || o.pads.is_some() || o.cell_guard {
        usage();
    }
    (o.what, rest)
}

fn cmd_cells(args: &[String]) {
    let (what, args) = what(args);
    let default = match what {
        Judged::Runtime => "jsco-a",
        Judged::Generated => "jscg-a",
    };
    let (dir, bin) = match args {
        [dir] => (dir, default),
        [dir, bin] => (dir, bin.as_str()),
        _ => usage(),
    };
    let p = pooled(&load(dir));
    for (k, r) in what.cells(&p, bin) {
        println!("{k} {r:.5}");
    }
}

fn pct(xs: &mut [f64], q: f64) -> f64 {
    xs.sort_by(f64::total_cmp);
    xs[((q * (xs.len() - 1) as f64).floor() as usize).min(xs.len() - 1)]
}

/// The micro cell of each set and phase: the mean of log r.
fn micro_means(c: &Cells) -> BTreeMap<String, f64> {
    let mut m: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    for (k, r) in c {
        let (set, case, phase, _) = parts(k);
        if is_micro(case) {
            m.entry(micro_key(set, phase)).or_default().push(r.ln());
        }
    }
    m.into_iter().map(|(k, v)| (k, mean(&v))).collect()
}

fn cmd_aa(args: &[String]) {
    let (what, args) = what(args);
    let [dir, a, b] = args else { usage() };
    let s = load(dir);
    let p = pooled(&s);
    println!(
        "A/A session {dir}: {} runs; {b} (a byte-identical copy) against {a}\n",
        s.runs.len()
    );
    let mut by: BTreeMap<(String, String, String, String), Vec<f64>> = BTreeMap::new();
    for ((st, case, phase, mode, side, bin), t) in &p {
        if bin != a {
            continue;
        }
        if let Some(u) = get(&p, st, case, phase, mode, side, b) {
            by.entry((side.clone(), phase.clone(), mode.clone(), st.clone()))
                .or_default()
                .push(100.0 * (u / t - 1.0));
        }
    }
    println!("| side | phase | mode | set | rows | median abs | p90 abs | max abs |");
    println!("|---|---|---|---|---:|---:|---:|---:|");
    for ((side, phase, mode, st), v) in &by {
        let mut v: Vec<f64> = v.iter().map(|x| x.abs()).collect();
        let (m, p90, max) = (median(&v), pct(&mut v, 0.9), pct(&mut v, 1.0));
        println!(
            "| {side} | {phase} | {mode} | {st} | {} | {m:.2}% | {p90:.2}% | {max:.2}% |",
            v.len()
        );
    }
    let (ca, cb) = (what.cells(&p, a), what.cells(&p, b));
    let is = match what {
        Judged::Runtime => "ratio r (jsc/js)",
        Judged::Generated => "own time (jscg)",
    };
    let mut spread: Cells = ca
        .iter()
        .filter_map(|(k, ra)| Some((k.clone(), 100.0 * (cb.get(k)? / ra - 1.0))))
        .collect();
    for set in ["tuning", "heldout"] {
        let mut v: Vec<f64> = spread
            .iter()
            .filter(|(k, _)| parts(k).0 == set)
            .map(|(_, x)| x.abs())
            .collect();
        if v.is_empty() {
            continue;
        }
        let within = |l: f64| v.iter().filter(|x| **x <= l).count();
        let (w1, w2, w3) = (within(1.0), within(2.0), within(3.0));
        println!(
            "\ncells' {is}, {set} set: {} cells, |change| median {:.2}%, p90 {:.2}%, max {:.2}%; \
             within 1%: {w1}, within 2%: {w2}, within 3%: {w3}",
            v.len(),
            median(&v),
            pct(&mut v, 0.9),
            pct(&mut v, 1.0)
        );
    }
    let (ma, mb) = (micro_means(&ca), micro_means(&cb));
    println!();
    for (k, x) in &ma {
        if let Some(y) = mb.get(k) {
            let d = 100.0 * ((y - x).exp() - 1.0);
            println!(
                "micro cell {k}: geometric mean r {:.3} -> {:.3}, {d:+.2}%",
                x.exp(),
                y.exp()
            );
            spread.insert(k.clone(), d);
        }
    }
    let mut worst: Vec<(&String, &f64)> = spread.iter().collect();
    worst.sort_by(|x, y| y.1.abs().total_cmp(&x.1.abs()));
    println!("\nlargest A/A changes of a cell's ratio:");
    for (k, x) in worst.iter().take(12) {
        println!("  {k:<60} {x:+.2}%");
    }
    let out = format!("{dir}/aa-cells.{a}.txt");
    let text: String = spread
        .iter()
        .map(|(k, x)| format!("{k} {:.3}\n", x.abs()))
        .collect();
    fs::write(&out, text).unwrap_or_else(|e| die(&format!("{out}: {e}")));
    println!("\nper-cell A/A spread (%, absolute), the micro cells included, written to {out}");
}

fn read_cells(path: &str) -> Cells {
    let text = fs::read_to_string(path).unwrap_or_else(|e| die(&format!("{path}: {e}")));
    text.lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .filter_map(|l| {
            let (k, v) = l.split_once(' ')?;
            Some((k.to_string(), v.trim().parse().ok()?))
        })
        .collect()
}

/// A noise file's cells, each the larger of its A/A spread and its
/// placement noise capped at [`PLACEMENT_BOUND`], the latter read from
/// `placement-<core>.txt` beside `<core>-<layout>.txt` if it exists; and a
/// line saying what was combined.
fn read_noise(path: &str) -> (Cells, String) {
    let mut n = read_cells(path);
    let (core, layout) = core_layout(path);
    if layout.is_empty() {
        return (n, format!("# noise: {path}, A/A spread alone"));
    }
    let place = std::path::Path::new(path).with_file_name(format!("placement-{core}.txt"));
    if !place.exists() {
        return (n, format!("# noise: {path}, A/A spread alone"));
    }
    let place = place.to_string_lossy().into_owned();
    let (mut measured, mut raised) = (0, 0);
    for (k, loss) in read_cells(&place) {
        measured += 1;
        let capped = loss.min(PLACEMENT_BOUND);
        let spread = n.get(&k).copied().unwrap_or(DEFAULT_NOISE);
        if capped > spread {
            raised += 1;
            n.insert(k, capped);
        }
    }
    let note = format!(
        "# noise: {path} with {place}, capped at {PLACEMENT_BOUND}%: \
         {measured} cells measured, {raised} raised above their spread"
    );
    (n, note)
}

/// Each cell's largest loss (%, `r` up; 0 if it never lost) over pairs of
/// cells files, each a placement A/A (before, after), the micro cell of
/// each set and phase included as the score pools it.
fn cmd_placement(args: &[String]) {
    if args.is_empty() || !args.len().is_multiple_of(2) {
        usage();
    }
    let mut worst: BTreeMap<String, f64> = BTreeMap::new();
    let mut note = |k: &str, change: f64| {
        let w = worst.entry(k.to_string()).or_insert(0.0);
        *w = w.max(change);
    };
    for t in args.chunks(2) {
        let (b, a) = (read_cells(&t[0]), read_cells(&t[1]));
        for (k, rb) in &b {
            if let Some(ra) = a.get(k) {
                note(k, 100.0 * (ra / rb - 1.0));
            }
        }
        let (mb, ma) = (micro_means(&b), micro_means(&a));
        for (k, lb) in &mb {
            if let Some(la) = ma.get(k) {
                note(k, 100.0 * ((la - lb).exp() - 1.0));
            }
        }
    }
    println!(
        "# each cell's largest loss, %, over {} placement A/A sessions: {}",
        args.len() / 2,
        args.chunks(2)
            .map(|t| format!("{} -> {}", t[0], t[1]))
            .collect::<Vec<_>>()
            .join(", ")
    );
    for (k, w) in worst {
        println!("{k} {w:.3}");
    }
}

/// One core's score of a change in one layout, by its rule.
struct CoreScore {
    /// The sum of log r before minus after over the cells beyond their
    /// noise, unweighted.
    score: f64,
    /// Cells within their noise, counted as zero.
    quiet: usize,
    /// Cells without an A/A spread, given [`DEFAULT_NOISE`].
    missing_noise: usize,
    /// Tuning cells the floor flags, each micro case's cells one by one.
    floor: Vec<String>,
    /// One line per cell that scored, and per micro cell.
    lines: Vec<String>,
}

/// One core's score of a change on the tuning set, with its lines; the
/// floor's flags.
fn score_core(b: &Cells, a: &Cells, n: &Cells, r: Rule) -> CoreScore {
    score_set("tuning", b, a, n, r)
}

/// [`score_core`]'s score and flags over one set's cells.
fn score_set(of: &str, b: &Cells, a: &Cells, n: &Cells, r: Rule) -> CoreScore {
    let mut s = CoreScore {
        score: 0.0,
        quiet: 0,
        missing_noise: 0,
        floor: Vec::new(),
        lines: Vec::new(),
    };
    let noise = |k: &str, missing: &mut usize| {
        n.get(k).copied().unwrap_or_else(|| {
            *missing += 1;
            DEFAULT_NOISE
        })
    };
    let mut micro_b: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    let mut micro_a: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    for (k, rb) in b {
        let (set, case, phase, _) = parts(k);
        if set != of {
            continue;
        }
        let Some(ra) = a.get(k) else {
            s.lines.push(format!("missing after: {k}"));
            continue;
        };
        let change = 100.0 * (ra / rb - 1.0); // + is slower
        let nz = noise(k, &mut s.missing_noise);
        if floor_flag(change, nz, r) {
            s.floor.push(k.clone());
        }
        if is_micro(case) {
            micro_b
                .entry(micro_key(set, phase))
                .or_default()
                .push(rb.ln());
            micro_a
                .entry(micro_key(set, phase))
                .or_default()
                .push(ra.ln());
            continue;
        }
        if change.abs() <= nz {
            s.quiet += 1;
            continue;
        }
        let d = rb.ln() - ra.ln();
        s.score += d;
        s.lines.push(format!(
            "{k:<64} {:+6.1}%  r {rb:.3} -> {ra:.3}  score {d:+.4}",
            -change
        ));
    }
    for (k, vb) in &micro_b {
        let (mb, ma) = (mean(vb), mean(&micro_a[k]));
        let change = 100.0 * ((ma - mb).exp() - 1.0);
        let nz = noise(k, &mut s.missing_noise);
        if change.abs() <= nz {
            s.quiet += 1;
            s.lines.push(format!(
                "{k:<64} {:+6.1}%  within its noise ({nz:.2}%): zero",
                -change
            ));
            continue;
        }
        let d = mb - ma;
        s.score += d;
        s.lines.push(format!(
            "{k:<64} {:+6.1}%  geometric mean r {:.3} -> {:.3} over {} cells  score {d:+.4}",
            -change,
            mb.exp(),
            ma.exp(),
            vb.len()
        ));
    }
    s
}

/// The weighted score of each layout: the sum over its cores of the core's
/// score times its weight, with the terms. (layout, core, score, weight)
/// in; layout -> (weighted score, "core +s x w" terms) out.
fn weighted(scores: &[(String, String, f64, f64)]) -> BTreeMap<String, (f64, Vec<String>)> {
    let mut by: BTreeMap<String, (f64, Vec<String>)> = BTreeMap::new();
    for (layout, core, s, w) in scores {
        let e = by.entry(layout.clone()).or_insert((0.0, Vec::new()));
        e.0 += w * s;
        e.1.push(format!("{core} {s:+.4} x {w}"));
    }
    by
}

/// The merge test (Decision 2026-11-18): the weighted score positive in
/// every scored layout present; the layouts that fail it.
fn merge_test(by: &BTreeMap<String, (f64, Vec<String>)>) -> Vec<String> {
    by.iter()
        .filter(|(l, (s, _))| SCORED_LAYOUTS.contains(&l.as_str()) && *s <= 0.0)
        .map(|(l, _)| l.clone())
        .collect()
}

fn cmd_score(args: &[String]) {
    let (o, args) = opts(args);
    let alone = o.pads.is_none() && o.what == Judged::Runtime && !o.cell_guard;
    if args.is_empty() || !args.len().is_multiple_of(3) || !alone {
        usage();
    }
    println!("{}", rule_note(o.reading));
    let triples: Vec<&[String]> = args.chunks(3).collect();
    let noises: Vec<&str> = triples.iter().map(|t| t[2].as_str()).collect();
    let (keep, ignored) = judged(&noises, o.reading);
    for i in ignored {
        let t = triples[i];
        println!("{}", ignored_note(&format!("{} -> {}", t[0], t[1]), &t[2]));
    }
    if keep.is_empty() {
        println!("{NOTHING_JUDGED}");
        return;
    }
    let (mut total, mut quiet, mut floor) = (0.0, 0, Vec::new());
    let mut scores = Vec::new();
    for (i, r) in keep {
        let t = triples[i];
        println!("# {} -> {} (noise {})", t[0], t[1], t[2]);
        let (noise, note) = read_noise(&t[2]);
        println!("{note}");
        let (core, layout) = core_layout(&t[2]);
        let s = score_core(&read_cells(&t[0]), &read_cells(&t[1]), &noise, r);
        for l in &s.lines {
            println!("{l}");
        }
        if s.missing_noise > 0 {
            println!(
                "# {} cells had no A/A spread and were given {DEFAULT_NOISE}%",
                s.missing_noise
            );
        }
        println!(
            "# this core: {:+.4} ({core} {layout}, weight {}: {:+.4})",
            s.score,
            r.weight,
            r.weight * s.score
        );
        total += r.weight * s.score;
        quiet += s.quiet;
        floor.extend(s.floor);
        scores.push((layout, core, s.score, r.weight));
    }
    println!("within noise (zero): {quiet} cells");
    // The rules before 2026-11-18 summed whatever was given; weighted, a
    // change is kept only if each layout's weighted score is positive
    // (the total is then their sum, read by layout).
    let keep = if o.reading == Reading::Equal {
        total > 0.0
    } else {
        let by = weighted(&scores);
        if by.len() > 1 {
            for (l, (s, terms)) in &by {
                println!("SCORE {l} {s:+.4} ({})", terms.join(", "));
            }
        }
        by.values().all(|(s, _)| *s > 0.0)
    };
    println!(
        "SCORE {total:+.4} ({})",
        if keep { "keep" } else { "reject" }
    );
    if !floor.is_empty() {
        println!("FLOOR BROKEN (needs the maintainer): {}", floor.join(" "));
    }
}

fn cmd_parity(paths: &[String]) {
    for path in paths {
        let c = read_cells(path);
        for set in ["tuning", "heldout"] {
            let (old, n_old, new, n_new) = parity(&c, set);
            if n_old > 0 {
                println!(
                    "{path} {set}: {old:+.2} over {n_old} cells each alone; \
                     {new:+.2} over {n_new} cells, the micro cases one cell per phase"
                );
            }
        }
    }
}

fn die(msg: &str) -> ! {
    eprintln!("{msg}");
    exit(1);
}

fn usage() -> ! {
    let doc = include_str!("tables.rs");
    let text: Vec<&str> = doc
        .lines()
        .skip_while(|l| !l.starts_with("//!   "))
        .take_while(|l| l.starts_with("//!   "))
        .map(|l| &l[4..])
        .collect();
    eprintln!("usage:\n{}", text.join("\n"));
    exit(2);
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match (a.first().map(String::as_str), a.len()) {
        (Some("table"), 2) => cmd_table(&a[1]),
        (Some("cells"), _) => cmd_cells(&a[1..]),
        (Some("aa"), _) => cmd_aa(&a[1..]),
        (Some("score"), _) => cmd_score(&a[1..]),
        (Some("parity"), n) if n >= 2 => cmd_parity(&a[1..]),
        (Some("guard"), _) => cmd_guard(&a[1..]),
        (Some("judge"), _) => cmd_judge(&a[1..]),
        (Some("compare"), 4) => cmd_compare(&a[1], &a[2], &a[3]),
        (Some("goal"), n) if n >= 2 => a[1..].iter().for_each(|d| cmd_goal(d)),
        (Some("placement"), _) => cmd_placement(&a[1..]),
        _ => usage(),
    }
}

/// One core's held-out guard in one layout: a line per held-out cell, and
/// the cells flagged (a change beyond [`guard_limit`]).
fn guard_core(b: &Cells, a: &Cells, n: &Cells, r: Rule) -> (Vec<String>, Vec<String>) {
    let (mut lines, mut flagged) = (Vec::new(), Vec::new());
    for (k, rb) in b {
        if parts(k).0 != "heldout" {
            continue;
        }
        let Some(ra) = a.get(k) else {
            lines.push(format!("missing after: {k}"));
            continue;
        };
        let change = 100.0 * (ra / rb - 1.0);
        let limit = guard_limit(n.get(k).copied().unwrap_or(DEFAULT_NOISE), r);
        let flag = if change > limit { "  LOSS" } else { "" };
        lines.push(format!("{k:<64} {change:+6.1}%  (limit {limit:.1}%){flag}"));
        if change > limit {
            flagged.push(k.clone());
        }
    }
    (lines, flagged)
}

/// The held-out guard: every held-out cell's change from `before` to
/// `after` (+ is slower), a change beyond the core's guard or the cell's
/// noise, whichever is wider, flagged. The held-out set is not scored.
fn cmd_guard(args: &[String]) {
    let (o, args) = opts(args);
    if args.len() != 3 || o.pads.is_some() || o.what != Judged::Runtime || o.cell_guard {
        usage();
    }
    println!("{}", rule_note(o.reading));
    let (keep, _) = judged(&[args[2].as_str()], o.reading);
    let Some(&(_, r)) = keep.first() else {
        let what = format!("{} -> {}", args[0], args[1]);
        println!("{}", ignored_note(&what, &args[2]));
        println!("{NOTHING_JUDGED}");
        return;
    };
    let (b, a) = (read_cells(&args[0]), read_cells(&args[1]));
    let (n, note) = read_noise(&args[2]);
    let (core, layout) = core_layout(&args[2]);
    println!("{note}");
    println!(
        "# guard: {core} {layout}, a change beyond the larger of {}% and the cell's noise",
        r.guard
    );
    let (lines, losses) = guard_core(&b, &a, &n, r);
    for l in lines {
        println!("{l}");
    }
    if losses.is_empty() {
        println!("GUARD clean");
    } else {
        println!("GUARD LOSS: {}", losses.join(" "));
    }
}

/// One session of an A/B, as `judge` reads it.
struct Look {
    dir: String,
    core: String,
    layout: String,
    rule: Rule,
    score: CoreScore,
    /// The held-out set's score, taken as `score` is.
    held_out: f64,
    guard: Vec<String>,
    /// Each cell's noise in this layout, in percent.
    noise: Cells,
    /// json-schema-check's own time on each cell's row, after over
    /// before; with `--pads`, the after's pad's and the before's pad's
    /// over the before.
    own: HashMap<String, (f64, Option<f64>, Option<f64>)>,
}

fn look(dir: &str, noise: &str, r: Rule, before: &str, after: &str, o: &Opts) -> Look {
    let (core, layout) = core_layout(noise);
    let p = pooled(&load(dir));
    // Each r as a cells file holds it (`tables cells`), so that `judge`
    // scores and flags a session exactly as `score` and `guard` do from
    // the session's cells files. Own time is read unrounded.
    let as_written = |c: Cells| -> Cells {
        c.into_iter()
            .map(|(k, r)| {
                let r = format!("{r:.5}").parse().unwrap_or(r);
                (k, r)
            })
            .collect()
    };
    let (b, a) = (
        as_written(o.what.cells(&p, before)),
        as_written(o.what.cells(&p, after)),
    );
    if b.is_empty() || a.is_empty() {
        die(&format!("{dir}: no cells of {before} or of {after}"));
    }
    let (n, _) = read_noise(noise);
    let score = score_core(&b, &a, &n, r);
    let held_out = score_set("heldout", &b, &a, &n, r).score;
    let (_, guard) = guard_core(&b, &a, &n, r);
    let own_of = |k: &str, bin: &str| {
        let (set, case, phase, mode) = parts(k);
        let time = |bin: &str| get(&p, set, case, phase, mode, o.what.side(), bin);
        Some(time(bin)? / time(before)?)
    };
    let own = b
        .keys()
        .filter_map(|k| {
            let pads = o.pads.as_ref();
            Some((
                k.clone(),
                (
                    own_of(k, after)?,
                    pads.and_then(|(_, ap)| own_of(k, ap)),
                    pads.and_then(|(bp, _)| own_of(k, bp)),
                ),
            ))
        })
        .collect();
    Look {
        dir: dir.to_string(),
        core,
        layout,
        rule: r,
        score,
        held_out,
        guard,
        noise: n,
        own,
    }
}

/// How a loss reads by the pads, in the scored layouts where it lost:
/// (after's pad, before's pad) own times there, over the before.
fn pads_reading(pads: &[(Option<f64>, Option<f64>)], r: Rule) -> &'static str {
    let mut change = true;
    for p in pads {
        let (Some(ap), Some(bp)) = *p else {
            return "UNDECIDED";
        };
        change &= own_lost(ap, r) && !own_lost(bp, r);
    }
    if pads.is_empty() {
        "UNDECIDED"
    } else if change {
        "FOLLOWS THE CHANGE"
    } else {
        "FOLLOWS THE BUILD"
    }
}

/// The class of a cell flagged in a scored layout, and the scored layouts
/// (as indices into `scored`) its pads are read in. `scored` is its own time
/// and its noise in each of its core's scored layouts. `by_gain`: a held-out
/// cell under the generator's guard ([`Opts::by_gain`]).
fn class_of(scored: &[(f64, f64)], r: Rule, by_gain: bool) -> (&'static str, Vec<usize>) {
    let where_ = |lost: &dyn Fn(f64, f64) -> bool| -> Vec<usize> {
        let hit = scored.iter().enumerate().filter(|(_, x)| lost(x.0, x.1));
        hit.map(|(i, _)| i).collect()
    };
    let past = where_(&past_cap);
    if by_gain && past.len() >= 2 {
        return ("LOSS", past);
    }
    let owns: Vec<f64> = scored.iter().map(|x| x.0).collect();
    if is_loss(&owns, r) {
        let class = if by_gain { "UNDER-CAP" } else { "LOSS" };
        return (class, where_(&|own, _| own_lost(own, r)));
    }
    ("PLACEMENT", Vec::new())
}

/// Whether a cell blocks a merge, by its class and its pads' reading, and
/// what is said beside it. A held-out loss that follows the change, or is
/// undecided, means reject or rework; a tuning loss that follows the change
/// breaks the floor (the maintainer's approval); an undecided tuning loss
/// is read on tuning evidence. A held-out loss under the cap is recorded
/// and blocks nothing.
fn blocks(class: &str, reading: &str, held_out: bool) -> Option<&'static str> {
    match (class, reading) {
        ("LOSS", "FOLLOWS THE CHANGE") => Some(""),
        ("LOSS", "UNDECIDED") if held_out => Some(""),
        ("LOSS", "UNDECIDED") => Some(" (undecided, tuning)"),
        _ => None,
    }
}

/// A layout's kind, as the score lines name it.
fn kind_of(layout: &str) -> &'static str {
    if SCORED_LAYOUTS.contains(&layout) {
        "scored"
    } else {
        "the next compiler"
    }
}

/// An A/B judged over its sessions (one per core and layout): each core's
/// score and the weighted score of each layout, the merge test, the cells
/// the floor and the guard flag, which of them are losses by own time,
/// and with `--pads` how each loss reads by the pads. A change to the
/// generator: the held-out set's weighted score too, and its cells read
/// against the cap ([`Opts::by_gain`]).
fn cmd_judge(args: &[String]) {
    let (o, args) = opts(args);
    if args.len() < 4 || !args.len().is_multiple_of(2) {
        usage();
    }
    let (before, after) = (&args[0], &args[1]);
    let pairs: Vec<&[String]> = args[2..].chunks(2).collect();
    let noises: Vec<&str> = pairs.iter().map(|t| t[1].as_str()).collect();
    let (keep, ignored) = judged(&noises, o.reading);
    println!("{}", rule_note(o.reading));
    if o.what == Judged::Generated {
        println!("{}", held_out_note(o.by_gain()));
    }
    for i in ignored {
        println!("{}", ignored_note(&pairs[i][0], &pairs[i][1]));
    }
    if keep.is_empty() {
        println!("{NOTHING_JUDGED}");
        return;
    }
    let looks: Vec<Look> = keep
        .iter()
        .map(|&(i, r)| look(&pairs[i][0], &pairs[i][1], r, before, after, &o))
        .collect();
    let mut seen = BTreeSet::new();
    for l in &looks {
        if !seen.insert((&l.core, &l.layout)) {
            die(&format!("two sessions of {} {}", l.core, l.layout));
        }
    }
    println!("# {after} against {before}");
    for l in &looks {
        println!(
            "{} ({} {}): score {:+.4}, weight {}: {:+.4}; floor flags {}, guard flags {}",
            l.dir,
            l.core,
            l.layout,
            l.score.score,
            l.rule.weight,
            l.rule.weight * l.score.score,
            l.score.floor.len(),
            l.guard.len()
        );
    }
    let scores: Vec<(String, String, f64, f64)> = looks
        .iter()
        .map(|l| {
            (
                l.layout.clone(),
                l.core.clone(),
                l.score.score,
                l.rule.weight,
            )
        })
        .collect();
    let by = weighted(&scores);
    for (layout, (s, terms)) in &by {
        println!(
            "SCORE {layout} {s:+.4} ({}: {})",
            kind_of(layout),
            terms.join(" + ")
        );
    }
    // The held-out set's, by the same weights: its half of the generator's guard.
    let held_out = weighted(
        &looks
            .iter()
            .map(|l| (l.layout.clone(), l.core.clone(), l.held_out, l.rule.weight))
            .collect::<Vec<_>>(),
    );
    let no_gain = if o.by_gain() {
        for (layout, (s, terms)) in &held_out {
            println!(
                "HELD-OUT {layout} {s:+.4} ({}: {})",
                kind_of(layout),
                terms.join(" + ")
            );
        }
        merge_test(&held_out)
    } else {
        Vec::new()
    };
    // Every flagged cell, by core: flagged in which layouts, its own times.
    let mut flagged: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    for l in &looks {
        for k in l.score.floor.iter().chain(&l.guard) {
            flagged
                .entry((l.core.clone(), k.clone()))
                .or_default()
                .push(l.layout.clone());
        }
    }
    let (mut out, mut blocking) = (Vec::new(), Vec::new());
    let mut counts: BTreeMap<(String, &str), usize> = BTreeMap::new();
    for ((core, k), lays) in &flagged {
        let mine: Vec<&Look> = looks.iter().filter(|l| &l.core == core).collect();
        let r = mine[0].rule;
        let own_text: String = mine
            .iter()
            .map(|l| match l.own.get(k) {
                Some((x, _, _)) => format!(" {} {x:.3}", l.layout),
                None => format!(" {} --", l.layout),
            })
            .collect();
        let in_scored = lays.iter().any(|x| SCORED_LAYOUTS.contains(&x.as_str()));
        let scored: Vec<&Look> = mine
            .iter()
            .copied()
            .filter(|l| SCORED_LAYOUTS.contains(&l.layout.as_str()) && l.own.contains_key(k))
            .collect();
        let times: Vec<(f64, f64)> = scored
            .iter()
            .map(|l| (l.own[k].0, l.noise.get(k).copied().unwrap_or(DEFAULT_NOISE)))
            .collect();
        let held_out = parts(k).0 == "heldout";
        let (class, lost) = if in_scored {
            class_of(&times, r, held_out && o.by_gain())
        } else {
            ("NEXT", Vec::new())
        };
        *counts.entry((core.clone(), class)).or_default() += 1;
        let mut line = format!(
            "{class} {core} {k:<70} flagged: {} | own:{own_text}",
            lays.join(" ")
        );
        if class == "UNDER-CAP" {
            let past = scored
                .iter()
                .zip(&times)
                .filter(|(_, t)| past_cap(t.0, t.1));
            let past: Vec<&str> = past.map(|(l, _)| l.layout.as_str()).collect();
            line.push_str(" | past the cap in: ");
            line.push_str(&if past.is_empty() {
                "none".into()
            } else {
                past.join(" ")
            });
        }
        if class == "LOSS" || class == "UNDER-CAP" {
            let lost: Vec<&Look> = lost.iter().map(|&i| scored[i]).collect();
            let reading = if o.pads.is_some() {
                let pads: Vec<(Option<f64>, Option<f64>)> = lost
                    .iter()
                    .map(|l| l.own.get(k).map_or((None, None), |x| (x.1, x.2)))
                    .collect();
                let text: String = lost
                    .iter()
                    .zip(&pads)
                    .map(|(l, (ap, bp))| {
                        let f = |x: &Option<f64>| x.map_or("--".into(), |v| format!("{v:.3}"));
                        format!(" {} {} {}", l.layout, f(ap), f(bp))
                    })
                    .collect();
                let reading = pads_reading(&pads, r);
                line.push_str(&format!(
                    " | pads (after's, before's) where it lost:{text} | {reading}"
                ));
                reading
            } else {
                "UNDECIDED"
            };
            if let Some(note) = blocks(class, reading, held_out) {
                blocking.push(format!("{core}:{k}{note}"));
            }
        }
        out.push((class, line));
    }
    let rank = |c: &str| match c {
        "LOSS" => 0,
        "UNDER-CAP" => 1,
        "PLACEMENT" => 2,
        _ => 3,
    };
    out.sort_by_key(|(c, _)| rank(c));
    for (_, line) in &out {
        println!("{line}");
    }
    let cores: BTreeSet<&String> = looks.iter().map(|l| &l.core).collect();
    for core in cores {
        let c = |class: &str| counts.get(&(core.clone(), class)).copied().unwrap_or(0);
        let under = if o.by_gain() {
            format!("held-out UNDER-CAP {}, ", c("UNDER-CAP"))
        } else {
            String::new()
        };
        println!(
            "{core}: flagged in a scored layout {}: LOSS {}, {under}PLACEMENT {}; under the next compiler only {}",
            c("LOSS") + c("UNDER-CAP") + c("PLACEMENT"),
            c("LOSS"),
            c("PLACEMENT"),
            c("NEXT")
        );
    }
    // Before 2026-11-18 a change had to score above zero in every scored
    // layout of every core; since, the weighted score in every scored
    // layout.
    let (test, fails) = if o.reading == Reading::Equal {
        let fails: Vec<String> = looks
            .iter()
            .filter(|l| SCORED_LAYOUTS.contains(&l.layout.as_str()) && l.score.score <= 0.0)
            .map(|l| format!("{} {}", l.core, l.layout))
            .collect();
        (
            "the score positive in every scored layout of every core",
            fails,
        )
    } else {
        (
            "the weighted score positive in every scored layout",
            merge_test(&by),
        )
    };
    let present: Vec<&str> = by
        .keys()
        .map(String::as_str)
        .filter(|l| SCORED_LAYOUTS.contains(l))
        .collect();
    println!(
        "MERGE TEST ({test}: {}): {}",
        present.join(" "),
        if fails.is_empty() {
            "pass".to_string()
        } else {
            format!("FAIL in {}", fails.join(" "))
        }
    );
    if o.pads.is_none() && counts.keys().any(|(_, c)| *c == "LOSS") {
        println!("LOSSES to be read by the pads (--pads): every LOSS line above");
    }
    if o.by_gain() {
        let cells: Vec<&str> = blocking
            .iter()
            .filter(|b| b.contains(":heldout/"))
            .map(String::as_str)
            .collect();
        let says = |fails: &str| match fails {
            "" => "pass".to_string(),
            _ => format!("FAIL: {fails}"),
        };
        println!(
            "HELD-OUT GAIN (the held-out set's weighted score positive in every scored layout: {}): {}",
            present.join(" "),
            says(&no_gain.join(" "))
        );
        println!(
            "HELD-OUT CAP (no held-out cell past it in two or more of its core's scored layouts, \
             following the change): {}",
            says(&cells.join(" "))
        );
        blocking.extend(no_gain.iter().map(|l| format!("held-out score in {l}")));
    }
    println!(
        "BLOCKING: {}",
        if blocking.is_empty() {
            "none".to_string()
        } else {
            blocking.join(" ")
        }
    );
}

/// Geometric means, per set, case group, phase and mode, of side a on its
/// binary over side b on its binary, from one session (`jsc:jsco-a`,
/// `jsm:jscm-a`, ...).
fn cmd_compare(dir: &str, a: &str, b: &str) {
    let p = pooled(&load(dir));
    let side = |s: &str| -> (String, String) {
        match s.split_once(':') {
            Some((x, y)) => (x.to_string(), y.to_string()),
            None => usage(),
        }
    };
    let ((sa, ba), (sb, bb)) = (side(a), side(b));
    let phases: Vec<(&str, &str)> = [("compile", "-"), ("parse", "-")]
        .into_iter()
        .chain(SCORED)
        .collect();
    for set in ["tuning", "heldout"] {
        println!("## {set}: {a} over {b}\n");
        compare(&p, set, (&sa, &ba), (&sb, &bb), &phases);
        println!();
    }
}

/// A side of a goal table's session: (side, binary).
type Timed = (&'static str, &'static str);
const GEN: Timed = ("jscg", "jscg-a");
const CONTROL: Timed = ("jsc", "jscg-a");
const JSC: Timed = ("jsc", "jsco-a");
const JS: Timed = ("js", "jsco-a");
const JSM: Timed = ("jsm", "jscm-a");
const USER_GEN: Timed = ("jscg", "jscu-a");
const USER_JSC: Timed = ("jsc", "jscu-a");

/// A goal table's rows: what is read, over what, and whether its distance
/// to parity means something.
const GOAL: [(&str, Timed, Timed, bool); 9] = [
    ("`jscg` over `jsm`, the yardstick", GEN, JSM, true),
    ("`jscg` over `js`", GEN, JS, true),
    ("`jsm` over `js`", JSM, JS, true),
    ("`jsc` over `js`", JSC, JS, true),
    ("`jscg` over `jsc`, own time", GEN, JSC, false),
    (
        "the control, `jsc` in jscg-a over jsco-a",
        CONTROL,
        JSC,
        false,
    ),
    (
        "user's build: `jscg` over its `jsc`",
        USER_GEN,
        USER_JSC,
        false,
    ),
    ("user's `jscg` over the counted `jsc`", USER_GEN, JSC, false),
    ("user's `jsc` over the counted `jsc`", USER_JSC, JSC, false),
];

/// The geometric mean of one set's cells of a phase and mode, the micro
/// cases as one cell (their mean log r), and the cases it is over.
fn goal_mean(c: &Cells, set: &str, phase: &str, mode: &str) -> (f64, usize) {
    let (mut micro, mut logs) = (Vec::new(), Vec::new());
    for (k, r) in c {
        let (st, case, ph, md) = parts(k);
        if (st, ph, md) != (set, phase, mode) {
            continue;
        }
        if is_micro(case) {
            micro.push(r.ln());
        } else {
            logs.push(r.ln());
        }
    }
    let n = micro.len() + logs.len();
    if !micro.is_empty() {
        logs.push(mean(&micro));
    }
    (mean(&logs).exp(), n)
}

/// A case's group in a goal table: the source, SchemaStore's valid and
/// invalid instances apart.
fn goal_group(case: &str) -> String {
    match (group(case), case.rsplit('/').next()) {
        ("ss", Some(x)) => format!("ss, {x}"),
        (g, _) => g.to_string(),
    }
}

/// The value at quantile `q` by the nearest rank.
fn rank(xs: &mut [f64], q: f64) -> f64 {
    xs.sort_by(f64::total_cmp);
    xs[((q * xs.len() as f64).ceil() as usize).clamp(1, xs.len()) - 1]
}

fn cmd_goal(dir: &str) {
    let s = load(dir);
    let p = pooled(&s);
    println!(
        "# {dir}: {} runs; a row's time is the median of its runs' medians\n",
        s.runs.len()
    );
    let has = |t: Timed| p.keys().any(|k| (k.4.as_str(), k.5.as_str()) == t);
    let rows: Vec<(&str, Cells, bool)> = GOAL
        .iter()
        .filter(|(_, a, b, _)| has(*a) && has(*b))
        .map(|&(what, a, b, d)| (what, ratios(&p, a, b), d))
        .collect();
    let num = |x: f64, n: usize| match n {
        0 => "--".to_string(),
        _ => format!("{x:.3}"),
    };
    println!("## The table: geometric means, the keyword cases as one cell\n");
    println!("| set | | cases | validate, verdict | validate, errors | total, verdict | total, errors | distance to parity |");
    println!("|---|---|---:|---:|---:|---:|---:|---:|");
    for set in ["tuning", "heldout"] {
        for (what, c, distance) in &rows {
            let means: Vec<(f64, usize)> = SCORED
                .iter()
                .map(|(ph, md)| goal_mean(c, set, ph, md))
                .collect();
            let shown: Vec<String> = means.iter().map(|&(x, n)| num(x, n)).collect();
            let cases = means.iter().map(|m| m.1).max().unwrap_or(0);
            if cases == 0 {
                continue;
            }
            let (_, _, d, _) = parity(c, set);
            println!(
                "| {set} | {what} | {cases} | {} | {} |",
                shown.join(" | "),
                if *distance {
                    format!("{d:+.2}")
                } else {
                    String::new()
                }
            );
        }
    }
    println!("\n## By group: geometric means, every case alone\n");
    for (set, phase) in [
        ("tuning", "validate"),
        ("tuning", "total"),
        ("heldout", "validate"),
        ("heldout", "total"),
    ] {
        println!("{set}, {phase}:\n");
        println!(
            "| group | mode | cases | {} |",
            rows.iter().map(|r| r.0).collect::<Vec<_>>().join(" | ")
        );
        println!("|---|---|---:|{}", "---:|".repeat(rows.len()));
        let groups: BTreeSet<String> = s
            .sizes
            .keys()
            .filter(|k| k.0 == set)
            .map(|k| goal_group(&k.1))
            .collect();
        for g in &groups {
            for mode in ["verdict", "errors"] {
                let v: Vec<Vec<f64>> = rows
                    .iter()
                    .map(|(_, c, _)| {
                        c.iter()
                            .filter(|(k, _)| {
                                let (st, case, ph, md) = parts(k);
                                (st, ph, md) == (set, phase, mode) && goal_group(case) == *g
                            })
                            .map(|(_, r)| *r)
                            .collect()
                    })
                    .collect();
                let shown: Vec<String> = v.iter().map(|v| num(geo(v), v.len())).collect();
                println!(
                    "| {g} | {mode} | {} | {} |",
                    v.iter().map(Vec::len).max().unwrap_or(0),
                    shown.join(" | ")
                );
            }
        }
        println!();
    }
    println!("## Cases where the first is faster, of those both have\n");
    println!("| set | | validate, verdict | validate, errors | total, verdict | total, errors |");
    println!("|---|---|---:|---:|---:|---:|");
    for set in ["tuning", "heldout"] {
        for (what, c, _) in &rows {
            let shown: Vec<String> = SCORED
                .iter()
                .map(|(phase, mode)| {
                    let v: Vec<f64> = c
                        .iter()
                        .filter(|(k, _)| {
                            let (st, _, ph, md) = parts(k);
                            (st, ph, md) == (set, *phase, *mode)
                        })
                        .map(|(_, r)| *r)
                        .collect();
                    format!("{} of {}", v.iter().filter(|r| **r < 1.0).count(), v.len())
                })
                .collect();
            println!("| {set} | {what} | {} |", shown.join(" | "));
        }
    }
    println!("\n## The largest ratios of the tuning set's validate rows\n");
    for (what, c, _) in rows
        .iter()
        .filter(|r| r.0.starts_with("`jscg`") || r.0.starts_with("the control"))
    {
        let mut v: Vec<(&String, &f64)> = c
            .iter()
            .filter(|(k, _)| parts(k).0 == "tuning" && parts(k).2 == "validate")
            .collect();
        v.sort_by(|a, b| b.1.total_cmp(a.1));
        println!("{what}:");
        for (k, r) in v.iter().take(8) {
            println!("  {r:.3} {k}");
        }
    }
    let unscored: [(&str, &str, &[Timed]); 3] = [
        ("parse", "parse", &[GEN, CONTROL, JSC, JS, JSM]),
        ("compile", "compile", &[GEN, CONTROL, JSC, JS]),
        ("runtime", "runtime", &[GEN]),
    ];
    println!("\n## Parse and compile (unscored): over the cases\n");
    println!(
        "compile: `jsc` and `js` the median of many; `jscg` the first `Validator::new()` of the \
         process, one cold sample a run. runtime: in `jscg`, the runtime schema's first build \
         and the first report on it, one cold sample a run. parse: a case's instances.\n"
    );
    println!("| phase | set | side | cases | median | 90th percentile | largest |");
    println!("|---|---|---|---:|---:|---:|---:|");
    for (what, phase, sides) in unscored {
        for set in ["tuning", "heldout"] {
            for t in sides {
                let mut v: Vec<f64> = p
                    .iter()
                    .filter(|(k, _)| {
                        (k.0.as_str(), k.2.as_str(), k.4.as_str(), k.5.as_str())
                            == (set, phase, t.0, t.1)
                    })
                    .map(|(_, x)| *x)
                    .collect();
                if v.is_empty() {
                    continue;
                }
                println!(
                    "| {what} | {set} | `{}` in {} | {} | {} | {} | {} |",
                    t.0,
                    t.1,
                    v.len(),
                    fmt_ns(rank(&mut v, 0.5)),
                    fmt_ns(rank(&mut v, 0.9)),
                    fmt_ns(rank(&mut v, 1.0))
                );
            }
        }
    }
    println!("\n## Cases a side has no rows for\n");
    for ((set, case, who), why) in &s.skips {
        println!("- {set} {case}, {who}: {why}");
    }
    // A case timed on some side whose rows another lacks without saying why.
    for t in [GEN, CONTROL, JSC, JS, JSM, USER_GEN, USER_JSC] {
        for (set, case) in s.sizes.keys().filter(|_| has(t)) {
            let who = format!("{}.{}", t.0, t.1);
            if get(&p, set, case, "validate", "verdict", t.0, t.1).is_none()
                && !s
                    .skips
                    .contains_key(&(set.clone(), case.clone(), who.clone()))
            {
                println!("- {set} {case}, {who}: NO ROW AND NO REASON");
            }
        }
    }
    println!();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cells_of(xs: &[(&str, f64)]) -> Cells {
        xs.iter().map(|(k, v)| (k.to_string(), *v)).collect()
    }

    /// A core's rule under the reading of 2026-11-18 (`--with-a53`), which
    /// judged rounds 23 and 25 as re-read and rounds 26 to 28.
    fn of_11_18(core: &str) -> Rule {
        rule(core, Reading::WithA53).unwrap()
    }

    #[test]
    fn goal_means() {
        let c = cells_of(&[
            ("tuning/kw/a/valid/validate/verdict", 0.5),
            ("tuning/kw/b/valid/validate/verdict", 2.0),
            ("tuning/ss/x/valid/validate/verdict", 4.0),
            ("tuning/ss/y/invalid/validate/verdict", 4.0),
            ("tuning/ss/y/invalid/validate/errors", 9.0),
            ("heldout/ss/z/valid/validate/verdict", 3.0),
        ]);
        // The two keyword cases are one cell, at 1.
        let (m, n) = goal_mean(&c, "tuning", "validate", "verdict");
        assert!((m - 16.0f64.powf(1.0 / 3.0)).abs() < 1e-12 && n == 4);
        assert_eq!(goal_mean(&c, "tuning", "total", "verdict").1, 0);
        assert_eq!(goal_group("ss/y/invalid"), "ss, invalid");
        assert_eq!(goal_group("kw/a/valid"), "kw");
        let mut xs = [5.0, 1.0, 4.0, 2.0, 3.0];
        assert_eq!(
            [rank(&mut xs, 0.5), rank(&mut xs, 0.9), rank(&mut xs, 1.0)],
            [3.0, 5.0, 5.0]
        );
    }

    #[test]
    fn ratios_of_two_binaries() {
        let mut p = Pooled::new();
        let mut put = |case: &str, side: &str, bin: &str, t: f64| {
            let k = ["tuning", case, "validate", "verdict", side, bin].map(String::from);
            let [a, b, c, d, e, f] = k;
            p.insert((a, b, c, d, e, f), t);
        };
        put("ss/x/valid", "jscg", "jscg-a", 10.0);
        put("ss/x/valid", "jsc", "jscg-a", 21.0);
        put("ss/x/valid", "jsc", "jsco-a", 20.0);
        put("ss/x/valid", "js", "jsco-a", 40.0);
        put("ss/y/valid", "jscg", "jscg-a", 1.0);
        let key = "tuning/ss/x/valid/validate/verdict".to_string();
        // Only what both have, each side from its own binary.
        assert_eq!(ratios(&p, GEN, JSC), Cells::from([(key.clone(), 0.5)]));
        assert_eq!(ratios(&p, CONTROL, JSC), Cells::from([(key.clone(), 1.05)]));
        assert_eq!(
            cells(&p, "jsco-a", "js", "jsco-a"),
            Cells::from([(key, 0.5)])
        );
    }

    #[test]
    fn weights_and_bounds() {
        // In force (Decisions 2026-11-18 and 2026-11-19): the A53 not judged.
        let w = |c: &str| rule(c, Reading::Weighted);
        let z = w("zen3").unwrap();
        let a73 = w("a73").unwrap();
        assert_eq!((z.weight, z.floor, z.guard, z.own), (1.0, 5.0, 5.0, 5.0));
        assert_eq!(
            (a73.weight, a73.floor, a73.guard, a73.own),
            (0.25, 10.0, 10.0, 10.0)
        );
        assert_eq!(w("a53"), None);
        assert_eq!(CORES[2], ("a53", 0.0, None));
        // --with-a53: 2026-11-18's, Zen 3 and the A73 as in force.
        assert_eq!(of_11_18("zen3"), z);
        assert_eq!(of_11_18("a73"), a73);
        let a53 = of_11_18("a53");
        assert_eq!(
            (a53.weight, a53.floor, a53.guard, a53.own),
            (0.1, 20.0, 20.0, 20.0)
        );
        // --equal: the rules before 2026-11-18 on every core, the A53's too.
        for core in ["zen3", "a73", "a53", "anything"] {
            assert_eq!(rule(core, Reading::Equal), Some(EQUAL));
        }
        assert_eq!(
            (EQUAL.weight, EQUAL.floor, EQUAL.guard, EQUAL.own),
            (1.0, 5.0, 3.0, 5.0)
        );
    }

    #[test]
    fn a53_sessions_ignored() {
        let noises = [
            "noise/zen3-d16.txt",
            "noise/a53-d16.txt",
            "noise/a73-f64.txt",
            "/x/a53-f64.txt",
        ];
        let (keep, ignored) = judged(&noises, Reading::Weighted);
        let kept: Vec<usize> = keep.iter().map(|k| k.0).collect();
        assert_eq!((kept, ignored), (vec![0, 2], vec![1, 3]));
        assert_eq!(keep[1].1, rule("a73", Reading::Weighted).unwrap());
        let (keep, ignored) = judged(&noises, Reading::WithA53);
        assert_eq!((keep.len(), ignored.len()), (4, 0));
        assert_eq!(keep[3].1, Rule::of(0.1, 20.0));
        let (keep, ignored) = judged(&noises, Reading::Equal);
        assert!(ignored.is_empty() && keep.iter().all(|k| k.1 == EQUAL));
        let note = ignored_note("out/n2r29-d16/a53-j1", noises[1]);
        assert!(note.starts_with("# ignored: out/n2r29-d16/a53-j1 (a53 d16): "));
        assert!(note.contains("--with-a53"));
    }

    #[test]
    fn readings_parsed() {
        let v = |xs: &[&str]| xs.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let a = v(&["a", "b", "n"]);
        let (o, rest) = opts(&a);
        assert_eq!((o.reading, rest.len()), (Reading::Weighted, 3));
        let a = v(&["--with-a53", "--pads", "p", "q", "a", "b"]);
        let (o, rest) = opts(&a);
        assert_eq!(o.reading, Reading::WithA53);
        assert_eq!(o.pads, Some(("p".to_string(), "q".to_string())));
        assert_eq!(rest, &a[4..]);
        let a = v(&["--pads", "p", "q", "--equal", "--equal", "a"]);
        let (o, rest) = opts(&a);
        assert_eq!((o.reading, rest), (Reading::Equal, &a[5..]));
        assert_eq!(o.what, Judged::Runtime);
        let a = v(&["--jscg", "--pads", "p", "q", "a", "b"]);
        let (o, rest) = opts(&a);
        assert_eq!((o.what, rest), (Judged::Generated, &a[4..]));
        assert!(o.pads.is_some());
    }

    /// A session of `jscg` alone in two binaries and their pads, judged
    /// (`--jscg`): the score is what it is against any one yardstick, and a
    /// cell's change is its own time's.
    #[test]
    fn generated_judged_without_its_yardstick() {
        let dir = std::env::temp_dir().join(format!("tables-jscg-{}", std::process::id()));
        let session = dir.join("s");
        fs::create_dir_all(&session).unwrap();
        let cases = [
            ("tuning", "ss/x/valid", [100.0, 80.0, 81.0, 100.0]),
            ("tuning", "ss/y/valid", [50.0, 58.0, 57.0, 50.5]),
            ("tuning", "kw/a/valid", [10.0, 9.0, 9.0, 10.0]),
            ("tuning", "kw/b/valid", [10.0, 10.0, 10.0, 10.0]),
            ("heldout", "ss/z/valid", [40.0, 44.0, 40.0, 40.0]),
        ];
        for (i, bin) in ["jscg-n", "jscg-c", "jscg-pc", "jscg-pn"]
            .iter()
            .enumerate()
        {
            for run in 1..=3 {
                let rows: String = cases
                    .iter()
                    .flat_map(|(set, case, t)| {
                        // The middle run is the median; a parse row is no cell.
                        let t = t[i] * (0.9 + 0.05 * f64::from(run));
                        [("validate", "verdict"), ("parse", "-")].map(|(phase, mode)| {
                            format!("row {set} {case} {phase} {mode} jscg inst=1 bytes=2 med={t}\n")
                        })
                    })
                    .collect();
                fs::write(session.join(format!("jscg.{bin}.{run}.txt")), rows).unwrap();
            }
        }
        let noise = dir.join("zen3-d16.txt");
        fs::write(&noise, "# A/A\ntuning/ss/y/valid/validate/verdict 2\n").unwrap();
        fs::write(
            dir.join("placement-zen3.txt"),
            "tuning/ss/y/valid/validate/verdict 4\n",
        )
        .unwrap();
        let args = ["--jscg", "--pads", "jscg-pn", "jscg-pc"].map(String::from);
        let (o, _) = opts(&args);
        let (session, noise) = (session.to_str().unwrap(), noise.to_str().unwrap());
        let r = rule("zen3", Reading::Weighted).unwrap();
        let l = look(session, noise, r, "jscg-n", "jscg-c", &o);
        assert_eq!((l.core.as_str(), l.layout.as_str()), ("zen3", "d16"));
        // x gains log(100/80), y loses log(58/50), the micro cell the mean.
        let gain = (100.0f64 / 80.0).ln() - (58.0f64 / 50.0).ln() - 0.9f64.ln() / 2.0;
        assert!((l.score.score - gain).abs() < 1e-5, "{}", l.score.score);
        // Against a yardstick (7 ns on x, 3 ns on y) it is the same.
        let p = pooled(&load(session));
        let over = |bin: &str| -> Cells {
            let yard = |k: &str| if k.contains("/x/") { 7.0 } else { 3.0 };
            let c = Judged::Generated.cells(&p, bin);
            c.into_iter()
                .map(|(k, t)| (k.clone(), t / yard(&k)))
                .collect()
        };
        let (n, _) = read_noise(noise);
        let s = score_core(&over("jscg-n"), &over("jscg-c"), &n, r);
        assert!((s.score - l.score.score).abs() < 1e-5);
        // y is 16% worse, its noise 4% (the placement's); z 10%, its noise 1%.
        let y = "tuning/ss/y/valid/validate/verdict".to_string();
        let z = "heldout/ss/z/valid/validate/verdict".to_string();
        assert_eq!((&l.score.floor, &l.guard), (&vec![y.clone()], &vec![z]));
        // The held-out set's own score is z's; y's noise is the look's.
        assert!((l.held_out + 1.1f64.ln()).abs() < 1e-5, "{}", l.held_out);
        assert_eq!(l.noise.get(&y), Some(&4.0));
        let (own, pc, pn) = l.own[&y];
        for (x, is) in [(own, 1.16), (pc.unwrap(), 1.14), (pn.unwrap(), 1.01)] {
            assert!((x - is).abs() < 1e-9, "{x}");
        }
        assert_eq!(l.own.len(), 5);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn who_reads_the_held_out_set_by_its_gain() {
        let by_gain = |xs: &[&str]| {
            let a: Vec<String> = xs.iter().map(|x| x.to_string()).collect();
            opts(&a).0.by_gain()
        };
        assert!(by_gain(&["--jscg", "--pads", "p", "q", "a", "b"]));
        // Without --jscg nothing changes; the older rules keep their guard.
        assert!(!by_gain(&["--pads", "p", "q", "a", "b"]));
        assert!(!by_gain(&["--cell-guard", "a", "b"]));
        assert!(!by_gain(&["--jscg", "--cell-guard", "a", "b"]));
        assert!(!by_gain(&[
            "--cell-guard",
            "--pads",
            "p",
            "q",
            "--jscg",
            "a"
        ]));
        assert!(!by_gain(&["--jscg", "--equal", "a"]));
        assert!(!by_gain(&["--with-a53", "--jscg", "a"]));
    }

    /// The first half of the generator's guard: the held-out set's weighted
    /// score, as the tuning set's is taken.
    #[test]
    fn held_out_gain() {
        let z = rule("zen3", Reading::Weighted).unwrap();
        let a73 = rule("a73", Reading::Weighted).unwrap();
        let key = |set: &str, case: &str| format!("{set}/ss/{case}/valid/validate/verdict");
        let of = |xs: &[(&str, &str, f64)]| -> Cells {
            xs.iter().map(|(s, c, v)| (key(s, c), *v)).collect()
        };
        let b = of(&[
            ("tuning", "t", 10.0),
            ("heldout", "x", 10.0),
            ("heldout", "y", 10.0),
            ("heldout", "z", 10.0),
        ]);
        // x gains 20%; y loses 3%, its noise 4%, so nothing; z loses 12%.
        let a = of(&[
            ("tuning", "t", 20.0),
            ("heldout", "x", 8.0),
            ("heldout", "y", 10.3),
            ("heldout", "z", 11.2),
        ]);
        let n = of(&[("heldout", "y", 4.0)]);
        let s = score_set("heldout", &b, &a, &n, z);
        let gain = (10.0f64 / 8.0).ln() - (11.2f64 / 10.0).ln();
        assert!((s.score - gain).abs() < 1e-12, "{}", s.score);
        assert_eq!(s.quiet, 1);
        // The tuning set's score sees none of it, and the other way round.
        assert!((score_core(&b, &a, &n, z).score + 2.0f64.ln()).abs() < 1e-12);
        // The weights: a loss on the A73 alone counts a quarter; a layout
        // whose sum is not above zero fails, the next compiler's not asked.
        let of = |layout: &str, core: &str, x: f64, r: Rule| {
            (layout.to_string(), core.to_string(), x, r.weight)
        };
        let by = weighted(&[
            of("d16", "zen3", 1.0, z),
            of("d16", "a73", -3.9, a73),
            of("f64", "zen3", 1.0, z),
            of("f64", "a73", -4.0, a73),
            of("l64", "zen3", 0.1, z),
            of("n23", "zen3", -9.0, z),
        ]);
        assert_eq!(merge_test(&by), vec!["f64".to_string()]);
    }

    /// The second half: the cap, on both sides of it, and the pads.
    #[test]
    fn held_out_cap() {
        let z = rule("zen3", Reading::Weighted).unwrap();
        let a73 = rule("a73", Reading::Weighted).unwrap();
        // 15%, or the cell's noise if that is larger, layout by layout.
        assert!(!past_cap(1.15, 2.0) && past_cap(1.1501, 2.0));
        assert!(!past_cap(1.21, 21.5) && past_cap(1.22, 21.5));
        let class = |xs: &[(f64, f64)], r| class_of(xs, r, true);
        // Past it in two layouts: a loss, its pads read in those two alone.
        assert_eq!(
            class(&[(1.16, 1.0), (1.07, 1.0), (1.17, 1.0)], z),
            ("LOSS", vec![0, 2])
        );
        assert_eq!(class(&[(1.16, 1.0), (1.2, 1.0)], a73), ("LOSS", vec![0, 1]));
        // Past it in one layout, or in none: under the cap, past the bound.
        let one = [(1.4, 1.0), (1.15, 1.0), (1.0, 1.0)];
        assert_eq!(class(&one, z), ("UNDER-CAP", vec![0, 1]));
        assert_eq!(
            class(&[(1.148, 1.0), (1.147, 1.0)], a73),
            ("UNDER-CAP", vec![0, 1])
        );
        // Its noise lifts the cap in one of the two layouts.
        assert_eq!(
            class(&[(1.16, 16.0), (1.16, 1.0)], z),
            ("UNDER-CAP", vec![0, 1])
        );
        // Within the core's bound in all but one layout: placement.
        assert_eq!(class(&[(1.09, 1.0), (1.3, 1.0)], a73).0, "PLACEMENT");
        assert_eq!(class(&[(1.05, 1.0), (1.3, 1.0)], z).0, "PLACEMENT");
        // The guard on every cell, a tuning cell's floor with it: the bound.
        assert_eq!(class_of(&one, z, false), ("LOSS", vec![0, 1]));

        // The pads are read at the core's bound, not at the cap: 6% on both
        // is the change's on Zen 3, the build's on the A73.
        let pads = [(Some(1.06), Some(1.0)), (Some(1.17), Some(1.04))];
        assert_eq!(pads_reading(&pads, z), "FOLLOWS THE CHANGE");
        assert_eq!(pads_reading(&pads, a73), "FOLLOWS THE BUILD");
        // What blocks: a loss past the cap that follows the change, or has
        // no pads; nothing under the cap; the floor as it was.
        assert_eq!(blocks("LOSS", "FOLLOWS THE CHANGE", true), Some(""));
        assert_eq!(blocks("LOSS", "UNDECIDED", true), Some(""));
        assert_eq!(blocks("LOSS", "FOLLOWS THE BUILD", true), None);
        for reading in ["FOLLOWS THE CHANGE", "FOLLOWS THE BUILD", "UNDECIDED"] {
            assert_eq!(blocks("UNDER-CAP", reading, true), None);
            assert_eq!(blocks("PLACEMENT", reading, false), None);
        }
        assert_eq!(blocks("LOSS", "FOLLOWS THE CHANGE", false), Some(""));
        assert_eq!(
            blocks("LOSS", "UNDECIDED", false),
            Some(" (undecided, tuning)")
        );
    }

    #[test]
    fn round_26_read_three_ways() {
        // Round 26's kf, each core's score (METRICS.md, round 26), weighted
        // as `judge` weights the sessions it judges.
        let cores = [
            ("zen3", "d16", 8.5008),
            ("zen3", "f64", 1.9473),
            ("zen3", "l64", 9.4009),
            ("a73", "d16", 10.5939),
            ("a73", "f64", 9.1466),
            ("a53", "d16", 3.3465),
            ("a53", "f64", 12.7458),
        ];
        let noises: Vec<String> = cores
            .iter()
            .map(|(c, l, _)| format!("noise/{c}-{l}.txt"))
            .collect();
        let noises: Vec<&str> = noises.iter().map(String::as_str).collect();
        let by = |reading| {
            let (keep, _) = judged(&noises, reading);
            let scores: Vec<(String, String, f64, f64)> = keep
                .iter()
                .map(|&(i, r)| (cores[i].1.into(), cores[i].0.into(), cores[i].2, r.weight))
                .collect();
            weighted(&scores)
        };
        let close = |x: f64, y: f64| (x - y).abs() < 1e-9;
        // As recorded (2026-11-18's weights): +11.4839, +5.5085, +9.4009.
        let w = by(Reading::WithA53);
        assert!(close(w["d16"].0, 11.483925) && close(w["f64"].0, 5.50853));
        // In force, without the A53: the same signs.
        let w = by(Reading::Weighted);
        assert!(close(w["d16"].0, 11.149275) && close(w["f64"].0, 4.23395));
        assert!(close(w["l64"].0, 9.4009) && merge_test(&w).is_empty());
        assert_eq!(w["f64"].1.len(), 2);
    }

    #[test]
    fn noise_file_names() {
        assert_eq!(
            core_layout("noise/a53-f64.txt"),
            ("a53".into(), "f64".into())
        );
        assert_eq!(
            core_layout("/x/zen3-n23f.txt"),
            ("zen3".into(), "n23f".into())
        );
        assert_eq!(core_layout("aa-cells.txt"), ("aa".into(), "cells".into()));
    }

    #[test]
    fn floor_and_guard_bounds() {
        let (z, a53) = (of_11_18("zen3"), of_11_18("a53"));
        // The floor: the bound beyond the noise.
        assert!(!floor_flag(7.0, 2.0, z) && floor_flag(7.1, 2.0, z));
        assert!(!floor_flag(22.0, 2.0, a53) && floor_flag(22.1, 2.0, a53));
        assert!(floor_flag(7.1, 2.0, EQUAL));
        // The guard: the larger of the bound and the noise.
        assert_eq!(guard_limit(2.0, z), 5.0);
        assert_eq!(guard_limit(8.0, z), 8.0);
        assert_eq!(guard_limit(2.0, a53), 20.0);
        assert_eq!(guard_limit(2.0, EQUAL), 3.0);
    }

    #[test]
    fn losses_by_own_time() {
        let (z, a73, a53) = (of_11_18("zen3"), of_11_18("a73"), of_11_18("a53"));
        assert!(is_loss(&[1.06, 1.051, 0.9], z));
        assert!(!is_loss(&[1.06, 1.05, 0.98], z));
        assert!(!is_loss(&[1.09, 1.07], a73) && is_loss(&[1.11, 1.101], a73));
        // Round 25's form e on the A53: losses at 5%, none at 20%.
        let omletrc = [1.055, 1.071];
        assert!(is_loss(&omletrc, EQUAL) && !is_loss(&omletrc, a53));
        assert!(is_loss(&[1.21, 1.25], a53));
    }

    #[test]
    fn pads() {
        let z = of_11_18("zen3");
        // The form's pad as slow and master's pad at master's level.
        assert_eq!(
            pads_reading(&[(Some(1.065), Some(1.028)), (Some(1.086), Some(1.003))], z),
            "FOLLOWS THE CHANGE"
        );
        // Master's pad over the bound in one layout, or the form's within it.
        assert_eq!(
            pads_reading(&[(Some(1.065), Some(1.075)), (Some(1.091), Some(1.005))], z),
            "FOLLOWS THE BUILD"
        );
        assert_eq!(
            pads_reading(&[(Some(1.04), Some(1.0)), (Some(1.09), Some(1.0))], z),
            "FOLLOWS THE BUILD"
        );
        assert_eq!(pads_reading(&[(None, Some(1.0))], z), "UNDECIDED");
        // On the A53 the same reading at 20%.
        let a53 = of_11_18("a53");
        assert_eq!(
            pads_reading(
                &[(Some(1.189), Some(1.015)), (Some(1.057), Some(1.04))],
                a53
            ),
            "FOLLOWS THE BUILD"
        );
    }

    #[test]
    fn weighted_merge_test() {
        // Round 25's form e (METRICS.md): Zen 3, the A73, the A53.
        let s = |l: &str, c: &str, x: f64| (l.to_string(), c.to_string(), x, of_11_18(c).weight);
        let scores = [
            s("d16", "zen3", 5.26),
            s("f64", "zen3", 10.48),
            s("l64", "zen3", 13.08),
            s("d16", "a73", 12.52),
            s("f64", "a73", 8.85),
            s("d16", "a53", 9.23),
            s("f64", "a53", -10.20),
            s("n23", "a53", -50.0),
        ];
        let by = weighted(&scores);
        assert!((by["d16"].0 - 9.313).abs() < 1e-9);
        assert!((by["f64"].0 - 11.6725).abs() < 1e-9);
        assert!((by["l64"].0 - 13.08).abs() < 1e-9);
        // The next compiler's layouts are not part of the merge test.
        assert!(merge_test(&by).is_empty());
        let by = weighted(&[
            s("d16", "zen3", 1.0),
            s("d16", "a73", -4.5),
            s("f64", "zen3", 2.0),
        ]);
        assert_eq!(merge_test(&by), vec!["d16".to_string()]);
    }

    #[test]
    fn score_and_floor() {
        let r = rule("a73", Reading::Weighted).unwrap();
        let b = cells_of(&[
            ("tuning/ss/x/valid/validate/verdict", 2.0),
            ("tuning/ss/y/valid/validate/verdict", 2.0),
            ("tuning/kw/a/valid/total/verdict", 1.0),
            ("tuning/kw/b/valid/total/verdict", 1.0),
            ("heldout/ss/z/valid/validate/verdict", 1.0),
        ]);
        let a = cells_of(&[
            ("tuning/ss/x/valid/validate/verdict", 1.8),
            ("tuning/ss/y/valid/validate/verdict", 2.01),
            ("tuning/kw/a/valid/total/verdict", 1.12),
            ("tuning/kw/b/valid/total/verdict", 0.9),
            ("heldout/ss/z/valid/validate/verdict", 1.5),
        ]);
        let n = cells_of(&[("tuning/micro/total", 0.1)]);
        let s = score_core(&b, &a, &n, r);
        // x scores, y is within its default noise, the micro cell pools a and b.
        let micro = -((1.12f64.ln() + 0.9f64.ln()) / 2.0);
        assert!((s.score - ((2.0f64 / 1.8).ln() + micro)).abs() < 1e-12);
        assert_eq!(s.quiet, 1);
        // kw/a is 12% worse: past the A73's 10% beyond its 1% noise.
        assert_eq!(s.floor, vec!["tuning/kw/a/valid/total/verdict".to_string()]);
        assert!(score_core(&b, &a, &n, of_11_18("a53")).floor.is_empty());
        let (_, g) = guard_core(&b, &a, &n, of_11_18("a53"));
        assert_eq!(g, vec!["heldout/ss/z/valid/validate/verdict".to_string()]);
    }
}

//! json-schema-check against the Rust `jsonschema` crate, on the test
//! suite, on generated schemas and instances, and on changed schemas and
//! instances of the tuning set (`PLAN.md`, stage 7; `CONFORMANCE.md` says
//! what it found).
//!
//!   cargo build --release --locked --example differential    (in bench/)
//!   (bench/build.sh does not build it: it is no part of what is timed)
//!
//!   differential run OUT JOBS BATCH...   run the batches, each in a process
//!                                        of its own; what OUT already holds
//!                                        is not run again, and a file
//!                                        OUT/STOP stops it between batches
//!   differential report OUT              add up what OUT holds
//!   differential theirs FILE             `jsonschema` alone on one case
//!   differential malformed               every keyword with values of the
//!                                        wrong kinds: who refuses which
//!   differential one FILE                both sides on one case, in words:
//!                                        FILE holds what a finding prints
//!
//! A batch: `suite`; `gen:SEED:N` (or `gen:SEED:FROM..TO`: that many
//! batches), generated here (`gen.rs`); `patterns:SEED:N`, patterns by
//! themselves against strings; `deep:SEED:N`, schemas that refer to
//! themselves on instances nested up to 1,000 levels; `scopes:SEED:N`, chains
//! of resources with dynamic anchors; `tuning:SEED:N` (0 to 27), a
//! 28th of the tuning set changed; `old/PART`, a part of the
//! differential of generated code (`codegen-tests/diff/`), with `:` in the
//! part written `,`.
//!
//! Both sides are configured as the benchmark harness configures them
//! (`src/main.rs`): the draft set, `format` and draft 7's content keywords not
//! asserted, nothing retrieved. For each schema: whether each side takes it
//! (json-schema-check as its command line does: compiled, and valid against its
//! metaschema). For each instance: json-schema-check's `is_valid`, its `validate`,
//! and `is_valid` with every number's literal kept; `jsonschema`'s
//! `is_valid`, and on the suite and on patterns by themselves its `validate`
//! and `iter_errors`. Any two that differ are a
//! finding, which is shrunk, by whole keywords and values, to the smallest
//! case that still shows it.
//!
//! Left out, each by a rule as narrow as it could be made, and counted:
//! - a schema that may be applied to an instance again before anything of
//!   the instance is consumed (`refs.rs`): the specification leaves it
//!   undefined;
//! - two schemas with one URI, or one anchor of one resource (no answer is
//!   defined);
//! - a `$recursiveRef` other than `"#"`, the value 2019-09 defines;
//! - an object with a member twice: json-schema-check refuses it by design;
//! - a number past `f64`'s range, which `serde_json` refuses to read;
//! - a verdict that differs because `serde_json` read a number to its
//!   nearest `f64`: only if json-schema-check, given the documents with those
//!   `f64`s in them (as the shortest decimal or in full), says what
//!   `jsonschema` said;
//! - an instance json-schema-check calls invalid with an error that names its depth
//!   bound (4,096 subschemas within each other), which it documents.

mod gen;
mod json;
mod refs;

#[allow(dead_code)]
#[path = "../../src/cases.rs"]
mod cases;
// Formatted in its own crate, by another edition's rules.
#[rustfmt::skip]
#[path = "../../../codegen-tests/diff/mod.rs"]
mod old;

use json::{Rng, J};
use json_schema_check::registry::{self, parse_options, parse_with};
use json_schema_check::{Registry, Schema};
use jsonschema::{Draft, Validator};
use refs::Refs;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dr {
    D7,
    D2019,
    D2020,
}

impl Dr {
    pub fn uri(self) -> &'static str {
        match self {
            Dr::D7 => "http://json-schema.org/draft-07/schema#",
            Dr::D2019 => "https://json-schema.org/draft/2019-09/schema",
            Dr::D2020 => "https://json-schema.org/draft/2020-12/schema",
        }
    }
    fn dialect(self) -> &'static str {
        match self {
            Dr::D7 => registry::DRAFT_7,
            Dr::D2019 => registry::DRAFT_2019_09,
            Dr::D2020 => registry::DRAFT_2020_12,
        }
    }
    fn name(self) -> &'static str {
        match self {
            Dr::D7 => "7",
            Dr::D2019 => "2019-09",
            Dr::D2020 => "2020-12",
        }
    }
    fn named(s: &str) -> Dr {
        match s {
            "7" => Dr::D7,
            "2019-09" => Dr::D2019,
            _ => Dr::D2020,
        }
    }
    /// The draft of a document that says none.
    fn of(doc: &str) -> Dr {
        let v = json::read(doc);
        let s = v.as_ref().and_then(|v| v.get("$schema")).and_then(J::str);
        match s.map(|s| s.trim_end_matches('#')) {
            Some(s) if s.contains("draft-07") => Dr::D7,
            Some(s) if s.contains("2019-09") => Dr::D2019,
            _ => Dr::D2020,
        }
    }
}

/// A schema's documents as text, the first the root.
type Docs = Vec<(String, String)>;

// ------------------------------------------------------------- both sides

/// What differs, and how.
#[derive(Clone, Debug, PartialEq)]
enum Kind {
    /// One side refuses the schema (with its reason, its values taken out).
    Accept { ours: bool, why: String },
    /// `is_valid` differs.
    Verdict { ours: bool },
    /// json-schema-check's own answers differ from each other.
    Ours,
    /// `jsonschema`'s own answers differ from each other.
    Theirs,
    /// A side panicked.
    Panic { ours: bool },
}

impl Kind {
    fn words(&self) -> String {
        match self {
            Kind::Accept { ours: true, why } => format!("only jsonschema refuses it: {why}"),
            Kind::Accept { ours: false, why } => {
                format!("only json-schema-check refuses it: {why}")
            }
            Kind::Verdict { ours: true } => "valid here, invalid in jsonschema".into(),
            Kind::Verdict { ours: false } => "invalid here, valid in jsonschema".into(),
            Kind::Ours => "json-schema-check differs from itself".into(),
            Kind::Theirs => "jsonschema differs from itself".into(),
            Kind::Panic { ours: true } => "json-schema-check panics".into(),
            Kind::Panic { ours: false } => "jsonschema panics".into(),
        }
    }
}

fn js_build(docs: &[(String, Value)], draft: Dr) -> Result<Validator, String> {
    let d = match draft {
        Dr::D7 => Draft::Draft7,
        Dr::D2019 => Draft::Draft201909,
        Dr::D2020 => Draft::Draft202012,
    };
    let reg = match docs.len() {
        1 => None,
        _ => Some(
            jsonschema::Registry::new()
                // Each in the draft it names, or else the case's; the root
                // too, which the others may refer to.
                .extend(docs.iter().map(|(u, v)| {
                    let own = v.get("$schema").and_then(Value::as_str);
                    let own = match own.map(|s| s.trim_end_matches('#')) {
                        Some(registry::DRAFT_7) => Draft::Draft7,
                        Some(registry::DRAFT_2019_09) => Draft::Draft201909,
                        Some(registry::DRAFT_2020_12) => Draft::Draft202012,
                        _ => d,
                    };
                    (u.as_str(), own.create_resource_ref(v))
                }))
                .map_err(|e| e.to_string())?
                .prepare()
                .map_err(|e| e.to_string())?,
        ),
    };
    let mut o = jsonschema::options()
        .with_draft(d)
        .should_validate_formats(false)
        .offline()
        .with_base_uri(docs[0].0.clone());
    if draft == Dr::D7 {
        o = o.without_content_media_type_support("application/json");
        for e in ["base64", "base64url", "base32", "base32hex", "base16"] {
            o = o.without_content_encoding_support(e);
        }
    }
    if let Some(r) = &reg {
        o = o.with_registry(r);
    }
    o.build(&docs[0].1).map_err(|e| e.to_string())
}

/// An error's text without the values it names.
fn plain(e: &str) -> String {
    let mut o = String::new();
    let (mut quoted, mut last) = (None, ' ');
    for c in e.chars() {
        match (quoted, c) {
            (None, '"' | '`' | '\'') => {
                quoted = Some(c);
                o.push('_');
            }
            (Some(q), c) if q == c && last != '\\' => quoted = None,
            (Some(_), _) => {}
            (None, '0'..='9') => {}
            (None, c) => o.push(c),
        }
        last = c;
    }
    o.chars().take(70).collect()
}

/// What one side or the other makes of a schema and its instances.
struct Seen {
    /// Whether each side takes the schema, or its reason not to.
    ours: Result<(), String>,
    theirs: Result<(), String>,
    each: Vec<One>,
}

struct One {
    /// The instance, by its number.
    at: usize,
    ours: bool,
    kind: Option<Kind>,
    /// The keywords json-schema-check's errors name.
    by: Vec<String>,
}

/// Why a case is not compared.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Left {
    Twice,
    PastF64,
    NotJson,
    Loop,
    /// Two schemas with one URI.
    Uris,
    /// One resource names two schemas with one anchor.
    Anchors,
    /// A `$recursiveRef` other than "#", the one value 2019-09 gives it.
    Recursive,
}

fn odd_recursion(s: &J) -> bool {
    s.get("$recursiveRef").is_some_and(|v| v.str() != Some("#"))
        || refs::subs(s).into_iter().any(|x| odd_recursion(x.0))
}

/// What an error of json-schema-check's names where evaluation met its bound
/// (`validate::MAX_DEPTH`), in place of a keyword.
const BOUND: &str = "the depth bound";

fn to_value(t: &str) -> Result<Value, Left> {
    serde_json::from_str(t.strip_prefix('\u{feff}').unwrap_or(t)).or_else(|e| {
        let e = e.to_string();
        if e.contains("recursion limit") {
            // `serde_json` reads 128 levels: deeper ones are built by hand,
            // each number read by it.
            return json::read(t).as_ref().and_then(built).ok_or(Left::NotJson);
        }
        Err(match e.contains("number out of range") {
            true => Left::PastF64,
            false => Left::NotJson,
        })
    })
}

fn built(j: &J) -> Option<Value> {
    Some(match j {
        J::Null => Value::Null,
        J::Bool(b) => Value::Bool(*b),
        J::Num(n) => serde_json::from_str(n).ok()?,
        J::Str(s) => Value::String(s.clone()),
        J::Arr(v) => Value::Array(v.iter().map(built).collect::<Option<_>>()?),
        J::Obj(m) => Value::Object(
            m.iter()
                .map(|(k, x)| Some((k.clone(), built(x)?)))
                .collect::<Option<_>>()?,
        ),
    })
}

struct Sides {
    base: Registry,
    /// Documents every case may refer to (the suite's `remotes/`).
    shared: Vec<(String, Value)>,
    metas: Registry,
    /// Ask `jsonschema` for the verdict alone.
    verdict_only: bool,
}

impl Sides {
    fn new() -> Sides {
        Sides {
            base: Registry::new(),
            shared: Vec::new(),
            metas: Registry::new(),
            verdict_only: false,
        }
    }

    /// Runs json-schema-check alone: whether it takes the schema, and its verdicts.
    fn ours(
        &self,
        docs: &[(String, String)],
        draft: Dr,
        instances: &[&str],
    ) -> Result<(Result<(), String>, Vec<Answer>), Left> {
        let mut reg = self.base.clone();
        let mut ids = Vec::new();
        for (u, t) in docs {
            match reg.add(u, t.as_bytes()) {
                Ok(i) => ids.push(i),
                Err(e) if e.to_string().to_lowercase().contains("duplicate") => {
                    return Err(Left::Twice)
                }
                Err(_) => return Err(Left::NotJson),
            }
        }
        // The command line's order: the metaschema, then the compiler.
        let meta = Schema::compile_uri(&self.metas, draft.dialect()).map_err(|_| Left::NotJson)?;
        let compiled = Schema::compile_as(&reg, ids[0], draft.dialect());
        let own = reg.document(ids[0]).root();
        // A document of another dialect is that dialect's metaschema's to
        // check; those of the suite alone name one.
        let checks = own
            .get("$schema")
            .as_str()
            .is_none_or(|s| s.trim_end_matches('#') == draft.dialect());
        let s = match compiled {
            // Without the place, which the smallest case shows.
            Err(e) => {
                let e = e.to_string();
                let why = e.split_once(": ").map_or(e.as_str(), |x| x.1);
                return Ok((Err(why.to_string()), Vec::new()));
            }
            Ok(s) => s,
        };
        if checks {
            let out = meta.validate(own);
            if let Some(e) = out.errors.first() {
                return Ok((Err(format!("metaschema: {}", e.message())), Vec::new()));
            }
        }
        let mut v = Vec::new();
        for t in instances {
            let doc = match registry::parse(t.as_bytes()) {
                Ok(d) => d,
                Err(e) => {
                    let twice = e.to_string().to_lowercase().contains("duplicate");
                    v.push(Answer::Left(if twice {
                        Left::Twice
                    } else {
                        Left::NotJson
                    }));
                    continue;
                }
            };
            let kept = parse_with(t.as_bytes(), &parse_options().keep_number_text(true))
                .map_err(|_| Left::NotJson)?;
            let out = s.validate(doc.root());
            v.push(Answer::Is {
                valid: s.is_valid(doc.root()),
                same: s.is_valid(doc.root()) == out.valid
                    && s.is_valid(kept.root()) == out.valid
                    && out.valid == out.errors.is_empty(),
                by: out
                    .errors
                    .iter()
                    .map(|e| match e.keyword() {
                        "" if e.message().contains("nested deeper than") => BOUND.to_string(),
                        k => k.to_string(),
                    })
                    .collect(),
            });
        }
        Ok((Ok(()), v))
    }

    /// Both sides on one schema.
    fn see(&self, docs: &[(String, String)], draft: Dr, instances: &[&str]) -> Result<Seen, Left> {
        let mut vals = Vec::new();
        for (u, t) in docs {
            vals.push((u.clone(), to_value(t)?));
        }
        let trees: Vec<(String, J)> = docs
            .iter()
            .filter_map(|(u, t)| json::read(t).map(|j| (u.clone(), j)))
            .collect();
        if trees.iter().any(|(_, j)| j.duplicate()) {
            return Err(Left::Twice);
        }
        if draft == Dr::D2019 && trees.iter().any(|(_, j)| odd_recursion(j)) {
            return Err(Left::Recursive);
        }
        let mut refs = Refs::new(&trees, draft);
        if refs.same_uri {
            return Err(Left::Uris);
        }
        if refs.twice {
            return Err(Left::Anchors);
        }
        if refs.loops(&trees) {
            return Err(Left::Loop);
        }
        let ours = catch_unwind(AssertUnwindSafe(|| self.ours(docs, draft, instances)));
        let Ok(ours) = ours else {
            return Ok(Seen {
                ours: Ok(()),
                theirs: Ok(()),
                each: vec![One {
                    at: 0,
                    ours: false,
                    kind: Some(Kind::Panic { ours: true }),
                    by: Vec::new(),
                }],
            });
        };
        let (ours, answers) = ours?;
        vals.extend(self.shared.iter().cloned());
        let js = catch_unwind(AssertUnwindSafe(|| js_build(&vals, draft)))
            .unwrap_or_else(|_| Err("a panic".into()));
        let js = match (&ours, js) {
            (Ok(()), Ok(js)) => js,
            (_, js) => {
                return Ok(Seen {
                    ours,
                    theirs: js.map(|_| ()),
                    each: Vec::new(),
                })
            }
        };
        let mut each = Vec::new();
        for (at, (t, a)) in instances.iter().zip(answers).enumerate() {
            let Answer::Is { valid, same, by } = a else {
                continue;
            };
            let Ok(v) = to_value(t) else { continue };
            let theirs = catch_unwind(AssertUnwindSafe(|| {
                let is = js.is_valid(&v);
                if self.verdict_only {
                    return (is, is, is);
                }
                (
                    is,
                    js.validate(&v).is_ok(),
                    js.iter_errors(&v).next().is_none(),
                )
            }));
            let kind = match theirs {
                Err(_) => Some(Kind::Panic { ours: false }),
                _ if !same => Some(Kind::Ours),
                Ok((a, b, c)) if a != b || a != c => Some(Kind::Theirs),
                Ok((a, _, _)) if a != valid => Some(Kind::Verdict { ours: valid }),
                _ => None,
            };
            each.push(One {
                at,
                ours: valid,
                kind,
                by,
            });
        }
        Ok(Seen {
            ours,
            theirs: Ok(()),
            each,
        })
    }

    /// Whether a verdict differs only by how `serde_json` read a number:
    /// json-schema-check, given what it read, agrees with `jsonschema`.
    fn by_reading(&self, docs: &[(String, String)], draft: Dr, instance: &str, ours: bool) -> bool {
        self.read_as(
            &[As::Short, As::Exact, As::ExactButSteps],
            docs,
            draft,
            instance,
            ours,
        )
    }

    /// Whether json-schema-check's verdict is another on the numbers read one of
    /// these ways.
    fn read_as(
        &self,
        ways: &[As],
        docs: &[(String, String)],
        draft: Dr,
        instance: &str,
        ours: bool,
    ) -> bool {
        ways.iter().any(|&to| {
            let back = |t: &str| json::read(t).map(|j| as_read(&j, to).text());
            let Some(i) = back(instance) else {
                return false;
            };
            let mut d = Vec::new();
            for (u, t) in docs {
                match back(t) {
                    Some(t) => d.push((u.clone(), t)),
                    None => return false,
                }
            }
            match self.ours(&d, draft, &[&i]) {
                Ok((Ok(()), v)) => matches!(v[0], Answer::Is { valid, .. } if valid != ours),
                _ => false,
            }
        })
    }

    /// The difference one schema shows, with one instance or none.
    fn differs(
        &self,
        docs: &[(String, String)],
        draft: Dr,
        instance: Option<&str>,
    ) -> Option<Kind> {
        let list: Vec<&str> = instance.into_iter().collect();
        let seen = self.see(docs, draft, &list).ok()?;
        if instance.is_none() {
            return accept(&seen);
        }
        let one = seen.each.into_iter().next()?;
        match one.kind {
            Some(Kind::Verdict { ours }) if self.by_reading(docs, draft, instance?, ours) => None,
            k => k,
        }
    }
}

/// How an `f64` is written back: as its shortest decimal, with every digit
/// of its value, or so but for `multipleOf`'s number, which both sides take as
/// the shortest decimal; or as the shortest decimal with the integers of 64
/// bits rounded to `f64` too.
#[derive(Clone, Copy, PartialEq)]
enum As {
    /// `Exact`, and `multipleOf`'s number rounded to `f64` whatever it is.
    Rounded,
    RoundedSteps,
    RoundedStep,
    Short,
    Exact,
    ExactButSteps,
}

/// A document with each number as `serde_json` reads it: an integer of 64
/// bits as it is, any other number as its nearest `f64`, written as `to` says.
fn as_read(j: &J, to: As) -> J {
    match j {
        J::Num(n)
            if [As::Rounded, As::RoundedStep].contains(&to)
                || (n.parse::<u64>().is_err() && n.parse::<i64>().is_err()) =>
        {
            match n.parse::<f64>() {
                Ok(f) if f.is_finite() => J::Num(match to {
                    As::Short | As::Rounded => format!("{f:?}"),
                    _ => format!("{f:.1074}")
                        .trim_end_matches('0')
                        .trim_end_matches('.')
                        .to_string(),
                }),
                _ => j.clone(),
            }
        }
        J::Arr(v) => J::Arr(v.iter().map(|x| as_read(x, to)).collect()),
        J::Obj(m) => J::Obj(
            m.iter()
                .map(|(k, x)| {
                    let to = match k.as_str() {
                        "multipleOf" if to == As::ExactButSteps => As::Short,
                        "multipleOf" if to == As::RoundedSteps => As::RoundedStep,
                        _ => to,
                    };
                    (k.clone(), as_read(x, to))
                })
                .collect(),
        ),
        _ => j.clone(),
    }
}

enum Answer {
    Is {
        valid: bool,
        same: bool,
        by: Vec<String>,
    },
    Left(#[allow(dead_code)] Left),
}

fn accept(s: &Seen) -> Option<Kind> {
    match (&s.ours, &s.theirs) {
        (Ok(()), Err(e)) => Some(Kind::Accept {
            ours: true,
            why: plain(e),
        }),
        (Err(e), Ok(())) => Some(Kind::Accept {
            ours: false,
            why: plain(e),
        }),
        _ => None,
    }
}

// ---------------------------------------------------------------- shrinking

/// The smallest case found that shows the same difference, by dropping
/// members and items, putting a value's own parts or a plain value in its
/// place, for at most `limit`.
fn shrink(
    sides: &Sides,
    docs: &[(String, String)],
    draft: Dr,
    instance: Option<&str>,
    kind: &Kind,
    limit: Duration,
) -> (Docs, Option<String>) {
    let start = Instant::now();
    let mut trees: Vec<(String, J)> = Vec::new();
    for (u, t) in docs {
        match json::read(t) {
            Some(j) => trees.push((u.clone(), j)),
            None => return (docs.to_vec(), instance.map(str::to_string)),
        }
    }
    let mut inst = instance.and_then(json::read);
    let text =
        |t: &[(String, J)]| -> Docs { t.iter().map(|(u, j)| (u.clone(), j.text())).collect() };
    let holds = |t: &[(String, J)], i: &Option<J>| {
        let i = i.as_ref().map(J::text);
        sides.differs(&text(t), draft, i.as_deref()).as_ref() == Some(kind)
    };
    if limit.is_zero() || !holds(&trees, &inst) {
        return (docs.to_vec(), instance.map(str::to_string));
    }
    // References replaced by what they name, so that no definition is needed.
    let mut k = 0;
    while k < trees[0].1.count() && start.elapsed() < limit / 4 {
        if let Some(t) = inlined(&trees, draft, k) {
            if holds(&t, &inst) {
                trees = t;
                continue;
            }
        }
        k += 1;
    }
    loop {
        let mut changed = false;
        // A name for a plain one, in the schema and the instance alike.
        for (from, to) in names(&trees) {
            let t: Vec<(String, J)> = trees
                .iter()
                .map(|(u, j)| (u.clone(), renamed(j, &from, to)))
                .collect();
            let i = inst.as_ref().map(|i| renamed(i, &from, to));
            if holds(&t, &i) {
                trees = t;
                inst = i;
            }
        }
        // Whole documents first.
        let mut d = 1;
        while d < trees.len() {
            let mut t = trees.clone();
            t.remove(d);
            if holds(&t, &inst) {
                trees = t;
                changed = true;
            } else {
                d += 1;
            }
        }
        for which in 0..trees.len() + inst.is_some() as usize {
            let mut k = 0;
            loop {
                let whole = match which < trees.len() {
                    true => &trees[which].1,
                    false => inst.as_ref().unwrap(),
                };
                if k >= whole.count() || start.elapsed() > limit {
                    break;
                }
                let node = whole.at(&mut k.clone()).unwrap().clone();
                let size = node.text().len();
                let mut took = false;
                for c in smaller(&node) {
                    if c.text().len() >= size && !simpler(&c, &node) {
                        continue;
                    }
                    let mut t = trees.clone();
                    let mut i = inst.clone();
                    let at = match which < t.len() {
                        true => &mut t[which].1,
                        false => i.as_mut().unwrap(),
                    };
                    *at.at_mut(&mut k.clone()).unwrap() = c;
                    if holds(&t, &i) {
                        trees = t;
                        inst = i;
                        changed = true;
                        took = true;
                        break;
                    }
                }
                if !took {
                    k += 1;
                }
            }
        }
        if !changed || start.elapsed() > limit {
            return (text(&trees), inst.map(|i| i.text()));
        }
    }
}

/// The documents with the reference at the root's `k`th node replaced by a
/// copy of what it names, if that holds no reference of its own.
fn inlined(trees: &[(String, J)], draft: Dr, k: usize) -> Option<Vec<(String, J)>> {
    let node = trees[0].1.at(&mut k.clone())?;
    let kw = ["$ref", "$dynamicRef"]
        .into_iter()
        .find(|k| node.get(k).and_then(J::str).is_some())?;
    let to = Refs::new(trees, draft).find(node, node.get(kw)?.str()?)?;
    let text = to.text();
    if text.contains("Ref\"") || text.contains("$ref\"") || text.len() > 5000 {
        return None;
    }
    let new = match (draft, node) {
        (Dr::D7, _) => to.clone(),
        (_, J::Obj(m)) if m.len() == 1 => to.clone(),
        (_, J::Obj(m)) => {
            let mut m = m.clone();
            m.retain(|x| x.0 != kw);
            let mut o = J::Obj(m);
            let mut all = vec![to.clone()];
            if let Some(J::Arr(a)) = o.get("allOf") {
                all.extend(a.iter().cloned());
            }
            o.set("allOf", J::Arr(all));
            o
        }
        _ => return None,
    };
    let mut t = trees.to_vec();
    *t[0].1.at_mut(&mut k.clone())? = new;
    Some(t)
}

/// The members named in the schema's maps that could be plainer.
fn names(trees: &[(String, J)]) -> Vec<(String, &'static str)> {
    fn walk(s: &J, out: &mut BTreeSet<String>) {
        for k in [
            "properties",
            "dependentSchemas",
            "dependentRequired",
            "dependencies",
        ] {
            if let Some(J::Obj(m)) = s.get(k) {
                out.extend(m.iter().map(|x| x.0.clone()));
            }
        }
        if let Some(J::Arr(a)) = s.get("required") {
            out.extend(a.iter().filter_map(|x| x.str().map(str::to_string)));
        }
        refs::subs(s).into_iter().for_each(|x| walk(x.0, out));
    }
    let mut out = BTreeSet::new();
    trees.iter().for_each(|x| walk(&x.1, &mut out));
    let plain = ["a", "b", "c", "d"];
    let free: Vec<&str> = plain.into_iter().filter(|p| !out.contains(*p)).collect();
    out.iter()
        .filter(|n| !plain.contains(&n.as_str()) && n.len() < 100 && !n.starts_with('$'))
        .take(free.len())
        .zip(free.iter())
        .map(|(n, p)| (n.clone(), *p))
        .collect()
}

/// `j` with the name `from` written `to`, as a member's name or a string.
fn renamed(j: &J, from: &str, to: &str) -> J {
    match j {
        J::Str(s) if s == from => J::s(to),
        J::Arr(v) => J::Arr(v.iter().map(|x| renamed(x, from, to)).collect()),
        J::Obj(m) => J::Obj(
            m.iter()
                .map(|(k, x)| {
                    (
                        if k == from { to.to_string() } else { k.clone() },
                        renamed(x, from, to),
                    )
                })
                .collect(),
        ),
        _ => j.clone(),
    }
}

/// Of the same length, but plainer: a chain of these ends.
fn simpler(a: &J, b: &J) -> bool {
    match (a, b) {
        (J::Num(x), J::Num(y)) => x.len() == y.len() && x == "1" && y != "0",
        (J::Str(x), J::Str(y)) => x == "a" && y.chars().count() == 1 && y != "a",
        _ => false,
    }
}

fn smaller(n: &J) -> Vec<J> {
    let mut v = vec![J::Bool(true), J::Bool(false), J::Obj(Vec::new())];
    match n {
        J::Arr(a) => {
            v.push(J::Arr(Vec::new()));
            v.extend(a.iter().cloned());
            if a.len() > 3 {
                v.push(J::Arr(a[..a.len() / 2].to_vec()));
                v.push(J::Arr(a[a.len() / 2..].to_vec()));
            }
            for i in 0..a.len() {
                let mut b = a.clone();
                b.remove(i);
                v.push(J::Arr(b));
            }
        }
        J::Obj(m) => {
            v.extend(m.iter().map(|x| x.1.clone()));
            // What lies one level further down: an applicator's schemas.
            for (_, x) in m.iter().filter(|_| m.len() < 12) {
                match x {
                    J::Arr(a) if a.len() < 12 => v.extend(a.iter().cloned()),
                    J::Obj(o) if o.len() < 12 => v.extend(o.iter().map(|x| x.1.clone())),
                    _ => {}
                }
            }
            if m.len() > 3 {
                v.push(J::Obj(m[..m.len() / 2].to_vec()));
                v.push(J::Obj(m[m.len() / 2..].to_vec()));
            }
            for i in 0..m.len() {
                let mut b = m.clone();
                b.remove(i);
                v.push(J::Obj(b));
            }
            // A member's name made plain.
            for i in 0..m.len() {
                if !m.iter().any(|x| x.0 == "a") {
                    let mut b = m.clone();
                    b[i].0 = "a".into();
                    v.push(J::Obj(b));
                }
            }
        }
        J::Num(_) => v.extend([J::n(0), J::n(1)]),
        J::Str(s) => {
            v.extend([J::s(""), J::s("a"), J::n(0)]);
            let c: Vec<char> = s.chars().collect();
            let mut n = c.len() / 2;
            while n > 1 {
                for i in (0..c.len()).step_by(n) {
                    let mut d = c.clone();
                    d.drain(i..(i + n).min(c.len()));
                    v.push(J::Str(d.into_iter().collect()));
                }
                n /= 2;
            }
            if c.len() < 40 {
                for i in 0..c.len() {
                    let mut d = c.clone();
                    d.remove(i);
                    v.push(J::Str(d.into_iter().collect()));
                }
            }
        }
        _ => v.push(J::n(0)),
    }
    v
}

/// What a finding is counted under: how the sides differ, and the
/// keywords the smallest schema still needs (a pattern with its text).
fn class(docs: &Docs, kind: &Kind) -> String {
    let mut keys = BTreeSet::new();
    fn walk(s: &J, keys: &mut BTreeSet<String>) {
        if let J::Obj(m) = s {
            for (k, v) in m {
                match (k.as_str(), v) {
                    ("pattern", J::Str(p)) => keys.insert(format!("pattern {p}")),
                    ("patternProperties", J::Obj(p)) if p.len() == 1 => {
                        keys.insert(format!("patternProperties {}", p[0].0))
                    }
                    _ => keys.insert(k.clone()),
                };
            }
        }
        refs::subs(s).into_iter().for_each(|x| walk(x.0, keys));
    }
    for (_, t) in docs {
        if let Some(j) = json::read(t) {
            walk(&j, &mut keys);
        }
    }
    let keys: Vec<String> = keys.into_iter().collect();
    format!("{} | {}", kind.words(), keys.join(", "))
}

/// json-schema-check's verdict on a 2019-09 schema read as 2020-12, whose `contains`
/// does evaluate items; `None` with a recursive reference, which has no
/// plain counterpart there.
fn as_2020(sides: &Sides, trees: &[(String, J)], instance: &str) -> Option<bool> {
    fn later(j: &J) -> Option<J> {
        Some(match j {
            J::Arr(v) => J::Arr(v.iter().map(later).collect::<Option<_>>()?),
            J::Obj(m) => {
                let array = matches!(j.get("items"), Some(J::Arr(_)));
                let mut o = Vec::new();
                for (k, v) in m {
                    let k = match k.as_str() {
                        "$recursiveRef" | "$recursiveAnchor" => return None,
                        "$schema" => continue,
                        "items" if array => "prefixItems",
                        "additionalItems" if array => "items",
                        "additionalItems" => continue,
                        k => k,
                    };
                    o.push((k.to_string(), later(v)?));
                }
                J::Obj(o)
            }
            _ => j.clone(),
        })
    }
    let docs = trees
        .iter()
        .map(|(u, j)| Some((u.clone(), later(j)?.text())))
        .collect::<Option<Docs>>()?;
    match sides.ours(&docs, Dr::D2020, &[instance]).ok()? {
        (Ok(()), v) => match v.first()? {
            Answer::Is { valid, .. } => Some(*valid),
            _ => None,
        },
        _ => None,
    }
}

/// Takes the dynamic references out of the resource `s`, but not out of the
/// resources within it.
fn still(s: &mut J) {
    match s {
        J::Obj(m) => {
            m.retain(|x| x.0 != "$dynamicRef" && x.0 != "$recursiveRef");
            for (_, x) in m {
                if x.get("$id").is_none() {
                    still(x);
                }
            }
        }
        J::Arr(v) => v
            .iter_mut()
            .filter(|x| x.get("$id").is_none())
            .for_each(still),
        _ => {}
    }
}

/// Whether the sides differ, json-schema-check saying `ours`, with the resources
/// `change` picks as they are, and agree on `ours` once it has changed them.
/// The dynamic references those resources hold are taken out first: the
/// references left start elsewhere and pass through what is changed on
/// their way outward. Otherwise a fault of json-schema-check's about where a
/// reference starts would be put down to `jsonschema`.
fn passed(
    sides: &Sides,
    trees: &[(String, J)],
    draft: Dr,
    instance: &str,
    ours: bool,
    change: fn(&mut J) -> bool,
) -> bool {
    let see = |t: &[(String, J)], same: bool| {
        let docs: Docs = t.iter().map(|(u, j)| (u.clone(), j.text())).collect();
        sides.see(&docs, draft, &[instance]).is_ok_and(|s| {
            s.each
                .iter()
                .any(|o| o.kind.is_none() == same && o.ours == ours)
        })
    };
    let n = trees[0].1.count();
    // One of them, or all.
    (1..=n).any(|k| {
        let (mut before, mut after) = (trees.to_vec(), trees.to_vec());
        let mut some = false;
        // From the last to the first, so that a place keeps its number while
        // references behind it are taken out.
        for k in (if k == n { 1..n } else { k..k + 1 }).rev() {
            let Some(s) = after[0].1.at_mut(&mut k.clone()) else {
                continue;
            };
            if change(s) {
                some = true;
                still(s);
                if let Some(s) = before[0].1.at_mut(&mut k.clone()) {
                    still(s);
                }
            }
        }
        some && see(&before, false) && see(&after, true)
    })
}

/// A subschema that is no resource of its own any more: with its `$id` it
/// stood between the dynamic reference and the resource outside that defines
/// the anchor.
fn scope(s: &mut J) -> bool {
    let J::Obj(m) = s else {
        return false;
    };
    let n = m.len();
    m.retain(|x| x.0 != "$id");
    m.len() < n
}

/// A resource without `"$recursiveAnchor": true` that has it now:
/// `jsonschema`'s way outward ended there.
fn gap(s: &mut J) -> bool {
    if s.get("$id").is_none() || matches!(s.get("$recursiveAnchor"), Some(J::Bool(true))) {
        return false;
    }
    s.set("$recursiveAnchor", J::Bool(true));
    true
}

/// Why a shrunk case differs, where that is known and judged
/// (`CONFORMANCE.md`): each by what the smallest case still holds, so a case
/// with a second difference is shrunk to one of them and counted once.
fn cause(
    sides: &Sides,
    docs: &Docs,
    draft: Dr,
    instance: Option<&str>,
    kind: &Kind,
) -> Option<String> {
    let trees: Vec<(String, J)> = docs
        .iter()
        .filter_map(|(u, t)| json::read(t).map(|j| (u.clone(), j)))
        .collect();
    let mut has: BTreeSet<String> = BTreeSet::new();
    let mut patterns: Vec<String> = Vec::new();
    let mut lost = false;
    let mut hidden = false;
    let mut empty = false;
    let mut odd = false;
    let mut refs = Refs::new(&trees, draft);
    let mut left: Vec<&J> = trees.iter().map(|x| &x.1).collect();
    while let Some(s) = left.pop() {
        if let J::Obj(m) = s {
            has.extend(m.iter().map(|x| x.0.clone()));
            patterns.extend(s.get("pattern").and_then(J::str).map(str::to_string));
            if let Some(J::Obj(p)) = s.get("patternProperties") {
                patterns.extend(p.iter().map(|x| x.0.clone()));
            }
            for k in ["$ref", "$dynamicRef"] {
                if let Some(t) = s.get(k).and_then(J::str) {
                    empty |= t.is_empty();
                    lost |= refs.find(s, t).is_none();
                }
            }
            odd |= ["$id", "$ref", "$schema"].iter().any(|k| {
                s.get(k).and_then(J::str).is_some_and(|u| {
                    u.chars()
                        .any(|c| !c.is_ascii_graphic() || "\"<>\\^`{|}".contains(c))
                })
            });
            hidden |= draft == Dr::D7
                && s.get("$ref").is_some()
                && s.get("$id")
                    .and_then(J::str)
                    .is_some_and(|i| i.starts_with('#'));
        }
        left.extend(refs::subs(s).into_iter().map(|x| x.0));
    }
    odd |= docs.iter().any(|d| !d.0.is_ascii());
    match kind {
        Kind::Verdict { ours } => {
            let instance = instance?;
            if draft == Dr::D2019
                && has.contains("$recursiveRef")
                && passed(sides, &trees, draft, instance, *ours, gap)
            {
                return Some(
                    "jsonschema looks no further out than a resource without $recursiveAnchor"
                        .into(),
                );
            }
            if (has.contains("$dynamicRef") || has.contains("$recursiveRef"))
                && passed(sides, &trees, draft, instance, *ours, scope)
            {
                return Some("jsonschema loses the outer resources of the dynamic scope".into());
            }
            let words: Vec<char> = json::read(instance)?.strings().chars().collect();
            let any = |f: &dyn Fn(char) -> bool| words.iter().any(|&c| f(c));
            // Patterns that have a construct outside a class.
            let with = |what: &[&str]| {
                patterns
                    .iter()
                    .any(|p| what.iter().any(|w| outside(p).contains(w)))
            };
            let classes = ["\\d", "\\D", "\\w", "\\W", "\\s", "\\S"];
            let looks = patterns.iter().any(|p| {
                ["(?=", "(?!", "(?<=", "(?<!"].iter().any(|w| outside(p).contains(w))
                    && classes.iter().any(|w| p.contains(w))
            });
            if with(&["."]) && any(&|c| "\r\u{2028}\u{2029}".contains(c)) {
                return Some("jsonschema's `.` matches \\r, U+2028 and U+2029".into());
            }
            if with(&["\\b", "\\B"]) && any(&|c| !c.is_ascii()) {
                return Some("jsonschema's `\\b` and `\\B` take characters past ASCII for word characters".into());
            }
            if looks && any(&|c| !c.is_ascii()) {
                return Some("jsonschema's `\\d`, `\\w` and `\\s` are Unicode's in a pattern with a lookaround".into());
            }
            if draft == Dr::D2019
                && has.contains("contains")
                && has.contains("unevaluatedItems")
                && as_2020(sides, &trees, instance) == Some(!ours)
            {
                return Some("jsonschema lets 2019-09's `contains` evaluate items".into());
            }
            if draft != Dr::D7 && *ours && has.contains("dependencies") {
                return Some("jsonschema asserts draft 7's `dependencies` in later drafts".into());
            }
            if empty {
                return Some("jsonschema takes `\"$ref\": \"\"` for no reference".into());
            }
            let numbers = |t: &str| {
                fn walk(j: &J, v: &mut Vec<f64>) {
                    match j {
                        J::Num(n) => v.extend(n.parse::<f64>().ok()),
                        J::Arr(a) => a.iter().for_each(|x| walk(x, v)),
                        J::Obj(m) => m.iter().for_each(|x| walk(&x.1, v)),
                        _ => {}
                    }
                }
                let mut v = Vec::new();
                if let Some(j) = json::read(t) {
                    walk(&j, &mut v);
                }
                v
            };
            let least = docs.iter().flat_map(|d| numbers(&d.1)).fold(f64::MAX, |a, b| {
                if b > 0.0 { a.min(b) } else { a }
            });
            let most = numbers(instance).into_iter().fold(0.0, |a: f64, b| a.max(b.abs()));
            if has.contains("multipleOf") && most / least >= 9007199254740992.0 {
                return Some("jsonschema computes `multipleOf` on `f64`s: a quotient past 2^53".into());
            }
            if has.contains("multipleOf")
                && sides.read_as(&[As::Rounded, As::RoundedSteps], docs, draft, instance, *ours)
            {
                return Some("jsonschema computes `multipleOf` on `f64`s".into());
            }
            None
        }
        Kind::Accept { ours: false, why } if why.starts_with("pattern") => {
            Some(format!("json-schema-check refuses {why}"))
        }
        Kind::Accept { ours: false, why } if why.starts_with("unknown $schema") => {
            Some("json-schema-check refuses a `$schema` it does not know".into())
        }
        Kind::Accept { ours: true, why }
            if has.contains("multipleOf") && why.contains("equal to the minimum of") =>
        {
            Some("jsonschema reads a `multipleOf` below `f64`'s range as 0".into())
        }
        Kind::Accept { ours: true, .. } if odd => {
            Some("jsonschema refuses a URI reference with characters a URI may not hold".into())
        }
        Kind::Accept { ours: true, .. }
            if patterns.iter().any(|p| {
                let s = [("s:".to_string(), J::Obj(vec![("pattern".into(), J::s(p))]).text())];
                matches!(sides.ours(&s, draft, &[]), Ok((Err(_), _)))
            }) =>
        {
            Some("only jsonschema refuses it: an invalid pattern, not reached".into())
        }
        Kind::Accept { ours: false, why }
            if draft == Dr::D7 && why.starts_with("metaschema") && has.contains("enum") =>
        {
            Some("json-schema-check's draft 7 metaschema wants `enum`'s values distinct, and one at least".into())
        }
        // `jsonschema` refuses that document as well where it is the root.
        Kind::Accept { ours: false, why }
            if why.contains("must be")
                && docs[1..].iter().any(|d| {
                    sides
                        .see(std::slice::from_ref(d), draft, &[])
                        .is_ok_and(|s| s.ours.is_err() && s.theirs.is_err())
                }) =>
        {
            Some("jsonschema checks no document but the root for malformed keywords".into())
        }
        Kind::Accept { ours: false, why } if why.contains("resolve") && hidden => {
            Some("jsonschema reads an `$id` beside a `$ref` in draft 7".into())
        }
        Kind::Accept { ours: true, why } if why.starts_with("_ is not a _") || why == "_regex_" => {
            let o: String = patterns.iter().map(|p| outside(p)).collect();
            let all = patterns.concat();
            let what = [
                ("an empty class, `[]` or `[^]`", o.contains("[]")),
                ("`[\\b]`", all.contains("\\b") && !o.contains("\\b")),
                ("`\\0`", o.contains("\\0")),
                ("half a surrogate pair", all.contains("\\ud") || all.contains("\\uD")),
                ("a repeated empty group", all.contains("(?:)")),
                ("a named backreference", o.contains("\\k<")),
            ];
            // Another form only if nothing but the pattern is left.
            let (w, _) = what
                .into_iter()
                .chain([("another form", has.len() == 1)])
                .find(|x| x.1)?;
            Some(format!("jsonschema refuses the pattern: {w}"))
        }
        Kind::Accept { why, .. } if (why.contains("not present") || why.contains("resolve")) && lost => {
            Some(format!("{}: a reference to nothing, not reached", match kind {
                Kind::Accept { ours: true, .. } => "only jsonschema refuses it",
                _ => "only json-schema-check refuses it",
            }))
        }
        _ => None,
    }
}

/// A pattern with what its classes hold left out.
fn outside(p: &str) -> String {
    let mut o = String::new();
    let mut c = p.chars();
    let mut inside = false;
    while let Some(x) = c.next() {
        let y = if x == '\\' { c.next() } else { None };
        match (x, inside) {
            ('[', false) => {
                inside = true;
                o.push('[');
            }
            (']', true) => {
                inside = false;
                o.push(']');
            }
            ('^', true) if o.ends_with('[') => {}
            (_, true) => {
                if o.ends_with('[') {
                    o.push('_');
                }
            }
            ('\\', false) if y == Some('.') => {}
            _ => {
                o.push(x);
                o.extend(y);
            }
        }
    }
    o
}

// ------------------------------------------------------------------ batches

#[derive(Default)]
struct Tally {
    n: BTreeMap<String, usize>,
    /// Each class: how often, and its smallest case.
    found: BTreeMap<String, (usize, Value)>,
    /// Every difference over a pattern by itself, for another engine to
    /// judge: json-schema-check's answer (null: refused), jsonschema's.
    patterns: Vec<Value>,
}

impl Tally {
    fn add(&mut self, k: &str, n: usize) {
        *self.n.entry(k.to_string()).or_default() += n;
    }
    fn find(&mut self, class: String, case: Value) {
        let e = self.found.entry(class).or_insert((0, case.clone()));
        e.0 += 1;
        if case.to_string().len() < e.1.to_string().len() {
            e.1 = case;
        }
    }
    fn json(&self) -> Value {
        serde_json::json!({
            "n": self.n,
            "patterns": self.patterns,
            "found": self.found.iter().map(|(c, (n, v))| {
                serde_json::json!({"class": c, "count": n, "case": v})
            }).collect::<Vec<_>>(),
        })
    }
}

fn case_json(docs: &Docs, draft: Dr, instance: Option<&str>) -> Value {
    serde_json::json!({"draft": draft.name(), "docs": docs, "instance": instance})
}

struct Batch<'t> {
    sides: Sides,
    tally: Tally,
    /// Holds the schema in hand, for the parent to read after a crash.
    trace: &'t Path,
    skip: Vec<usize>,
    k: usize,
    /// Findings are shrunk (not the suite's, which are small).
    shrink: bool,
}

impl Batch<'_> {
    /// One schema with its instances; `from[i]`: the instance the `i`th was
    /// changed from. Gives json-schema-check's verdicts.
    fn case(&mut self, docs: Docs, draft: Dr, instances: &[String], from: &[Option<usize>]) {
        self.k += 1;
        if self.skip.contains(&self.k) {
            return;
        }
        let mut t = case_json(&docs, draft, None);
        t["at"] = self.k.into();
        t["instances"] = instances.into();
        std::fs::write(self.trace, t.to_string()).expect("the trace is written");
        let d = draft.name();
        let list: Vec<&str> = instances.iter().map(String::as_str).collect();
        let seen = match self.sides.see(&docs, draft, &list) {
            Ok(s) => s,
            Err(l) => {
                self.tally.add(&format!("{d} schemas left out: {l:?}"), 1);
                return;
            }
        };
        self.tally.add(&format!("{d} schemas"), 1);
        if let Some(kind) = accept(&seen) {
            self.finding(&docs, draft, None, kind);
            return;
        }
        if seen.ours.is_err() {
            self.tally.add(&format!("{d} schemas both refuse"), 1);
            return;
        }
        let mut valid: BTreeMap<usize, bool> = BTreeMap::new();
        for one in &seen.each {
            valid.insert(one.at, one.ours);
            if let Some(kind) = &one.kind {
                let t = &instances[one.at];
                if matches!(kind, Kind::Verdict { .. })
                    && self.sides.by_reading(&docs, draft, t, one.ours)
                {
                    self.tally
                        .add(&format!("{d} verdicts apart by reading a number"), 1);
                    continue;
                }
                // Only what json-schema-check calls invalid, its report naming the
                // bound: a wrong `valid` there is a finding.
                if *kind == (Kind::Verdict { ours: false }) && one.by.iter().any(|b| b == BOUND) {
                    self.tally.add(
                        &format!("{d} verdicts apart: json-schema-check names {BOUND}"),
                        1,
                    );
                    continue;
                }
                self.finding(&docs, draft, Some(t), kind.clone());
                continue;
            }
            self.tally.add(
                &format!("{d} {}", if one.ours { "valid" } else { "invalid" }),
                1,
            );
            for k in one.by.iter().collect::<BTreeSet<_>>() {
                self.tally.add(&format!("error by {k}"), 1);
            }
        }
        self.tally.add(
            &format!("{d} instances not read"),
            instances.len() - seen.each.len(),
        );
        for (i, f) in from.iter().enumerate() {
            let Some(f) = f else { continue };
            let (Some(a), Some(b)) = (valid.get(&i), valid.get(f)) else {
                continue;
            };
            if a != b {
                self.tally
                    .add(&format!("{d} pairs one change apart, verdicts differ"), 1);
                let bad = if *a { *f } else { i };
                for one in seen.each.iter().filter(|o| o.at == bad) {
                    for k in one.by.iter().collect::<BTreeSet<_>>() {
                        self.tally.add(&format!("pair by {k}"), 1);
                    }
                }
            }
        }
    }

    /// A difference, shrunk and put into its class. Past the first 5,000 of a
    /// batch they are counted alone (a broken validator has thousands).
    fn finding(&mut self, docs: &Docs, draft: Dr, instance: Option<&str>, kind: Kind) {
        if self.tally.n.get("differences").is_some_and(|&n| n >= 5000) {
            self.tally.add("differences", 1);
            self.tally.add("differences not looked at", 1);
            return;
        }
        let limit = Duration::from_secs(if self.shrink { 10 } else { 0 });
        let (d, i) = shrink(&self.sides, docs, draft, instance, &kind, limit);
        let c = match cause(&self.sides, &d, draft, i.as_deref(), &kind) {
            Some(c) => format!("known: {c}"),
            None => class(&d, &kind),
        };
        self.tally.add("differences", 1);
        if let Some(J::Obj(m)) = json::read(&d[0].1) {
            if let [(k, J::Str(p))] = m.as_slice() {
                let answers = match &kind {
                    Kind::Verdict { ours } => Some((Value::Bool(*ours), Value::Bool(!ours))),
                    Kind::Accept { ours: true, .. } => Some((Value::Bool(true), Value::Null)),
                    Kind::Accept { .. } => Some((Value::Null, Value::Bool(true))),
                    _ => None,
                };
                if let (Some((a, b)), "pattern") = (answers, k.as_str()) {
                    self.tally.patterns.push(serde_json::json!([p, i, a, b]));
                }
            }
        }
        self.tally.find(c, case_json(&d, draft, i.as_deref()));
    }
}

const DRAFTS: [Dr; 3] = [Dr::D7, Dr::D2019, Dr::D2020];

/// Schemas in one generated batch.
const SCHEMAS: usize = 3000;

fn made(b: &mut Batch, seed: u64, part: u64) {
    let mut r = Rng::new(seed, part);
    for k in 0..SCHEMAS {
        let draft = DRAFTS[k % 3];
        let mut docs = gen::Gen::case(&mut r, draft);
        for _ in 0..20 {
            if !Refs::new(&docs, draft).loops(&docs) {
                break;
            }
            docs = gen::Gen::case(&mut r, draft);
        }
        let (inst, from) = instances(&docs, draft, &mut r, 12, 24);
        let docs: Docs = docs.into_iter().map(|(u, j)| (u, j.text())).collect();
        b.case(docs, draft, &inst, &from);
    }
}

/// Instances made to fit a schema, and each changed in a place or two.
fn instances(
    docs: &[(String, J)],
    draft: Dr,
    r: &mut Rng,
    fitted: usize,
    changed: usize,
) -> (Vec<String>, Vec<Option<usize>>) {
    let w = gen::Words::of(docs);
    let mut refs = Refs::new(docs, draft);
    let mut v: Vec<J> = Vec::new();
    let mut from = Vec::new();
    for _ in 0..fitted {
        v.push(gen::fit(&mut refs, &docs[0].1, &w, r, 0));
        from.push(None);
    }
    for _ in 0..changed {
        let k = r.below(v.len());
        v.push(gen::edit(&v[k], &w, r));
        from.push(Some(k));
    }
    (v.iter().map(J::text).collect(), from)
}

/// Patterns by themselves: the listed ones, and ones made of pieces, each
/// against strings made for it.
fn patterns(b: &mut Batch, seed: u64, part: u64) {
    let mut r = Rng::new(seed ^ 0x70, part);
    for k in 0..SCHEMAS / 2 {
        let (p, strings) = gen::pattern(&mut r);
        let draft = DRAFTS[k % 3];
        let mut s = J::Obj(Vec::new());
        s.set("pattern", J::Str(p));
        let inst: Vec<String> = strings.iter().map(|s| J::s(s).text()).collect();
        b.case(vec![(gen::BASE.to_string(), s.text())], draft, &inst, &[]);
    }
}

/// Schemas that refer to themselves, on instances nested 20 to 1,000 levels:
/// a chain of links to a member, item or value a level further down, under
/// each keyword that turns a verdict round.
fn deep(b: &mut Batch, seed: u64, part: u64) {
    let mut r = Rng::new(seed ^ 0xdee9, part);
    for k in 0..SCHEMAS / 20 {
        let draft = DRAFTS[k % 3];
        let (docs, inst) = gen::deep(&mut r, draft);
        let docs = docs.into_iter().map(|(u, j)| (u, j.text())).collect();
        let inst: Vec<String> = inst.iter().map(J::text).collect();
        b.case(docs, draft, &inst, &[]);
    }
}

fn scopes(b: &mut Batch, seed: u64, part: u64) {
    let mut r = Rng::new(seed ^ 0x5c09e, part);
    for k in 0..SCHEMAS / 3 {
        let draft = [Dr::D2019, Dr::D2020][k % 2];
        let (docs, inst) = gen::scopes(&mut r, draft);
        let docs = docs.into_iter().map(|(u, j)| (u, j.text())).collect();
        let inst: Vec<String> = inst.iter().map(J::text).collect();
        b.case(docs, draft, &inst, &[]);
    }
}

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// How many batches the tuning set is cut into.
const TUNING: usize = 28;

fn tuning(b: &mut Batch, seed: u64, part: u64) {
    let all = cases::load(
        &repo().join("bench/sets/tuning.txt"),
        &repo().join("data/bench"),
    );
    for (n, c) in all.iter().enumerate() {
        if n % TUNING != part as usize % TUNING {
            continue;
        }
        let draft = match c.draft {
            cases::CaseDraft::D7 => Dr::D7,
            cases::CaseDraft::D2019 => Dr::D2019,
            cases::CaseDraft::D2020 => Dr::D2020,
        };
        let text = |b: &[u8]| String::from_utf8(b.to_vec()).ok();
        let Some(schema) = text(&c.schema) else {
            continue;
        };
        let mut docs = vec![(c.uri.clone(), schema)];
        for (u, t) in &c.resources {
            docs.extend(text(t).map(|t| (u.clone(), t)));
        }
        let trees: Vec<(String, J)> = docs
            .iter()
            .filter_map(|(u, t)| json::read(t).map(|j| (u.clone(), j)))
            .collect();
        if trees.len() != docs.len() {
            continue;
        }
        let mut r = Rng::new(seed, n as u64);
        let own: Vec<J> = c
            .instances
            .iter()
            .filter_map(|(_, t)| json::read(&text(t)?))
            .collect();
        let w = gen::Words::of(&trees);
        let mut inst: Vec<J> = own.clone();
        let mut from: Vec<Option<usize>> = vec![None; own.len()];
        for _ in 0..60 {
            if own.is_empty() {
                break;
            }
            let k = r.below(inst.len());
            inst.push(gen::edit(&inst[k], &w, &mut r));
            from.push(Some(k));
        }
        let (more, mf) = instances(&trees, draft, &mut r, 6, 12);
        let n0 = inst.len();
        let mut texts: Vec<String> = inst.iter().map(J::text).collect();
        texts.extend(more);
        from.extend(mf.into_iter().map(|f| f.map(|k| k + n0)));
        let size = docs[0].1.len();
        b.case(docs, draft, &texts, &from);
        // The schema changed: fewer times if it is large.
        for _ in 0..(400_000 / size.max(1)).clamp(3, 24) {
            let mut t = trees.clone();
            for _ in 0..1 + r.below(3) {
                t[0].1 = gen::edit_schema(&t[0].1, draft, &w, &mut r);
            }
            let mut texts: Vec<String> = Vec::new();
            for _ in 0..14 {
                if let Some(x) = (!inst.is_empty()).then(|| r.pick(&inst)) {
                    texts.push(x.text());
                }
            }
            texts.extend(own.iter().map(J::text));
            let (more, _) = instances(&t, draft, &mut r, 4, 6);
            texts.extend(more);
            let docs = t.into_iter().map(|(u, j)| (u, j.text())).collect();
            b.case(docs, draft, &texts, &[]);
        }
    }
}

/// The suite's cases, both sides against each other and against what the
/// suite expects.
fn suite(b: &mut Batch) {
    let dir = repo().join("data/suite");
    let mut remotes: Vec<(String, String, Vec<u8>)> = Vec::new();
    let mut left = vec![(dir.join("remotes"), String::new())];
    while let Some((d, rel)) = left.pop() {
        for e in std::fs::read_dir(d).expect("the suite's remotes") {
            let p = e.unwrap().path();
            let name = format!("{rel}{}", p.file_name().unwrap().to_str().unwrap());
            if p.is_dir() {
                left.push((p, format!("{name}/")));
            } else if name.ends_with(".json") {
                let (u, t) = (
                    format!("http://localhost:1234/{name}"),
                    std::fs::read(&p).unwrap(),
                );
                remotes.push((name, u, t));
            }
        }
    }
    for (name, draft) in [
        ("draft7", Dr::D7),
        ("draft2019-09", Dr::D2019),
        ("draft2020-12", Dr::D2020),
    ] {
        // The remotes of the draft and of no draft, and of the others those
        // that name their draft: the rest would be read in the wrong one.
        b.sides.base = Registry::new();
        b.sides.shared.clear();
        for (rel, u, t) in &remotes {
            let v: Value = serde_json::from_slice(t).unwrap();
            let of = rel.split('/').next().unwrap_or("");
            let ours = ["draft7", "draft2019-09", "draft2020-12"].contains(&of);
            let other = of.starts_with("draft") || of == "v1";
            if of == name || !other || (ours && v.get("$schema").is_some()) {
                b.sides.base.add(u, t).expect("a remote is JSON");
                b.sides.shared.push((u.clone(), v));
            }
        }
        for sub in ["", "optional"] {
            let mut files: Vec<PathBuf> = std::fs::read_dir(dir.join("tests").join(name).join(sub))
                .expect("the suite's tests")
                .map(|e| e.unwrap().path())
                .filter(|p| p.extension().is_some_and(|x| x == "json"))
                .collect();
            files.sort();
            for f in files {
                let file = f.file_name().unwrap().to_str().unwrap().to_string();
                if sub == "optional" && ["format-assertion.json", "content.json"].contains(&&*file)
                {
                    continue;
                }
                let j = json::read(&std::fs::read_to_string(&f).unwrap()).unwrap();
                let J::Arr(groups) = j else { continue };
                for g in groups {
                    let docs = vec![(
                        "https://json-schema-check.invalid/schema.json".to_string(),
                        g.get("schema").unwrap().text(),
                    )];
                    let Some(J::Arr(tests)) = g.get("tests") else {
                        continue;
                    };
                    let inst: Vec<String> = tests
                        .iter()
                        .map(|t| t.get("data").unwrap().text())
                        .collect();
                    // Against the suite first.
                    let list: Vec<&str> = inst.iter().map(String::as_str).collect();
                    if let Ok(s) = b.sides.see(&docs, draft, &list) {
                        for one in &s.each {
                            let want = tests[one.at].get("valid") == Some(&J::Bool(true));
                            let theirs = one.ours ^ matches!(one.kind, Some(Kind::Verdict { .. }));
                            for (who, is) in
                                [("json-schema-check", one.ours), ("jsonschema", theirs)]
                            {
                                b.tally.add(
                                    &format!(
                                        "suite {name}: {who} {}",
                                        if is == want {
                                            "as expected"
                                        } else {
                                            "NOT as expected"
                                        }
                                    ),
                                    1,
                                );
                                if is != want {
                                    b.tally.add(
                                        &format!(
                                            "suite {name}/{sub}/{file}: {who}: {} / {}",
                                            g.get("description").and_then(J::str).unwrap_or(""),
                                            tests[one.at]
                                                .get("description")
                                                .and_then(J::str)
                                                .unwrap_or("")
                                        ),
                                        1,
                                    );
                                }
                            }
                        }
                        if let Some(k) = accept(&s) {
                            b.tally.add(
                                &format!(
                                    "suite {name}/{sub}/{file}: {}: {}",
                                    g.get("description").and_then(J::str).unwrap_or(""),
                                    k.words()
                                ),
                                1,
                            );
                        }
                    }
                    b.case(docs, draft, &inst, &[]);
                }
            }
        }
    }
}

fn run_batch(name: &str, b: &mut Batch) {
    let f: Vec<&str> = name.split(':').collect();
    let num = |i: usize| f[i].parse::<u64>().expect("a number");
    match f[0] {
        "suite" => suite(b),
        "gen" => made(b, num(1), num(2)),
        "deep" => deep(b, num(1), num(2)),
        "scopes" => scopes(b, num(1), num(2)),
        "patterns" => patterns(b, num(1), num(2)),
        "tuning" => tuning(b, num(1), num(2)),
        x if x.starts_with("old/") => {
            for c in old::part(&x[4..].replace(',', ":")) {
                let draft = Dr::of(&c.docs[0].1);
                b.case(c.docs, draft, &c.instances, &[]);
            }
        }
        _ => panic!("no such batch: {name}"),
    }
}

/// `batch NAME FILE TRACE SKIP...`: one batch, in this process.
fn batch(a: &[String]) {
    let mut b = Batch {
        sides: Sides::new(),
        tally: Tally::default(),
        trace: Path::new(&a[2]),
        skip: a[3..].iter().map(|s| s.parse().unwrap()).collect(),
        k: 0,
        shrink: a[0] != "suite",
    };
    b.sides.verdict_only = a[0] != "suite" && !a[0].starts_with("patterns");
    std::panic::set_hook(Box::new(|_| {}));
    let start = Instant::now();
    run_batch(&a[0], &mut b);
    b.tally.add("ms", start.elapsed().as_millis() as usize);
    std::fs::write(&a[1], b.tally.json().to_string()).expect("the batch's file is written");
}

fn run(a: &[String]) {
    let out = PathBuf::from(&a[0]);
    let jobs: usize = a[1].parse().expect("JOBS");
    std::fs::create_dir_all(&out).unwrap();
    let mut names = Vec::new();
    for n in &a[2..] {
        match n
            .rsplit_once(':')
            .and_then(|(h, r)| Some((h, r.split_once("..")?)))
        {
            Some((h, (x, y))) => {
                let (x, y): (u64, u64) = (x.parse().unwrap(), y.parse().unwrap());
                names.extend((x..y).map(|i| format!("{h}:{i}")));
            }
            None => names.push(n.clone()),
        }
    }
    let next = AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..jobs {
            s.spawn(|| loop {
                let Some(name) = names.get(next.fetch_add(1, Ordering::Relaxed)) else {
                    return;
                };
                if out.join("STOP").exists() {
                    return;
                }
                let file = out.join(format!("{}.json", name.replace(['/', ':'], "_")));
                if !file.exists() {
                    child(name, &file);
                }
            });
        }
    });
}

/// The address space a batch may take, in KiB: 3 GiB, 1 of them the stack of
/// the thread that runs it.
const MEMORY_KB: u64 = 3 << 20;

/// Runs a batch in a process of its own, again without the schema that
/// ended it if one did, which is written down.
fn child(name: &str, file: &Path) {
    let tmp = file.with_extension("tmp");
    let trace = file.with_extension("trace");
    let lock = std::env::var("DIFF_LOCK").ok();
    let mut skip: Vec<String> = Vec::new();
    let mut ended: Vec<Value> = Vec::new();
    loop {
        let exe = std::env::current_exe().unwrap();
        // `exec` and `-F`, so that the process killed below is the batch's.
        let mut c = Command::new("bash");
        c.arg("-c")
            .arg(format!("ulimit -v {MEMORY_KB} && exec \"$@\""))
            .arg("batch");
        if let Some(l) = &lock {
            c.args(["flock", "-F", "-s"]).arg(l);
        }
        c.arg(exe);
        let mut p = c
            .arg("batch")
            .arg(name)
            .arg(&tmp)
            .arg(&trace)
            .args(&skip)
            .stderr(Stdio::null())
            .spawn()
            .expect("a batch starts");
        let _ = std::fs::remove_file(&trace);
        let mut seen = (std::time::SystemTime::UNIX_EPOCH, Instant::now());
        let status = loop {
            if let Some(s) = p.try_wait().unwrap() {
                break Some(s);
            }
            std::thread::sleep(Duration::from_millis(200));
            // A schema that takes ten minutes ends the batch; the wait for
            // the lock does not (there is no trace yet).
            let at = std::fs::metadata(&trace).and_then(|m| m.modified());
            match at {
                Ok(m) if m != seen.0 => seen = (m, Instant::now()),
                Ok(_) if seen.1.elapsed() > Duration::from_secs(600) => {
                    let _ = p.kill();
                    let _ = p.wait();
                    break None;
                }
                Ok(_) => {}
                Err(_) => seen.1 = Instant::now(),
            }
        };
        if status.is_some_and(|s| s.success()) {
            break;
        }
        let t: Option<Value> = std::fs::read_to_string(&trace)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok());
        let Some(mut t) = t else {
            eprintln!("{name}: ended before its first schema: {status:?}");
            return;
        };
        skip.push(t["at"].to_string());
        t["ended"] = format!("{status:?}").into();
        ended.push(t);
        if ended.len() > 20 {
            eprintln!("{name}: more than 20 schemas end it");
            break;
        }
    }
    let mut v: Value = std::fs::read_to_string(&tmp)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_else(|| serde_json::json!({"n": {}, "found": []}));
    v["ended"] = ended.into();
    std::fs::write(&tmp, v.to_string()).unwrap();
    std::fs::rename(&tmp, file).unwrap();
    let _ = std::fs::remove_file(&trace);
    let n = |k: &str| v["n"][k].as_u64().unwrap_or(0);
    println!("{name}: {} differences, {} ms", n("differences"), n("ms"));
}

fn report(a: &[String]) {
    let mut n: BTreeMap<String, u64> = BTreeMap::new();
    let mut found: BTreeMap<String, (u64, Value)> = BTreeMap::new();
    let (mut files, mut ended) = (0, Vec::new());
    for d in a {
        let mut p: Vec<PathBuf> = std::fs::read_dir(d)
            .expect("OUT")
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|x| x == "json"))
            .collect();
        p.sort();
        for p in p {
            files += 1;
            let v: Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
            for (k, x) in v["n"].as_object().unwrap() {
                *n.entry(k.clone()).or_default() += x.as_u64().unwrap();
            }
            for f in v["found"].as_array().unwrap() {
                let c = f["class"].as_str().unwrap().to_string();
                let e = found.entry(c).or_insert((0, f["case"].clone()));
                e.0 += f["count"].as_u64().unwrap();
                if f["case"].to_string().len() < e.1.to_string().len() {
                    e.1 = f["case"].clone();
                }
            }
            ended.extend(v["ended"].as_array().into_iter().flatten().cloned());
        }
    }
    println!("{files} batches");
    for (k, x) in &n {
        println!("{x:>12}  {k}");
    }
    let mut f: Vec<_> = found.into_iter().collect();
    f.sort_by_key(|(_, (n, _))| std::cmp::Reverse(*n));
    println!("\n{} classes of difference", f.len());
    for (c, (n, v)) in f {
        println!("\n{n}x {c}\n    {v}");
    }
    println!("\n{} schemas that ended a batch", ended.len());
    for e in ended {
        println!("    {e}");
    }
}

/// Every keyword with values of every wrong kind: where json-schema-check's
/// compiler alone takes what the draft's metaschema refuses, and where
/// `jsonschema` and the command line differ.
fn malformed() {
    const KEYWORDS: &str = "type enum const required minimum maximum exclusiveMinimum \
        exclusiveMaximum multipleOf minLength maxLength minItems maxItems uniqueItems \
        minProperties maxProperties pattern allOf anyOf oneOf not if then else properties \
        patternProperties additionalProperties propertyNames items prefixItems \
        additionalItems contains minContains maxContains dependentRequired \
        dependentSchemas dependencies unevaluatedItems unevaluatedProperties $ref \
        $dynamicRef $recursiveRef $recursiveAnchor $anchor $dynamicAnchor $id $defs \
        definitions $schema $vocabulary format title $comment";
    const VALUES: &[&str] = &[
        "null",
        "1",
        "-1",
        "0",
        "1.5",
        "\"x!\"",
        "\"\"",
        "true",
        "[]",
        "{}",
        "[1]",
        "{\"a\":1}",
        "[\"a\",\"a\"]",
        "[null]",
        "{\"a\":[1]}",
        "[[]]",
        "{\"a\":[\"b\",\"b\"]}",
    ];
    let sides = Sides::new();
    for d in DRAFTS {
        for k in KEYWORDS.split_whitespace() {
            let (mut lax, mut only_js, mut only_ours) = (Vec::new(), Vec::new(), Vec::new());
            for v in VALUES {
                let docs = [(gen::BASE.to_string(), format!("{{\"{k}\":{v}}}"))];
                let mut reg = Registry::new();
                let Ok(id) = reg.add(&docs[0].0, docs[0].1.as_bytes()) else {
                    continue;
                };
                let compiled = Schema::compile_as(&reg, id, d.dialect()).is_ok();
                let Ok(s) = sides.see(&docs, d, &[]) else {
                    continue;
                };
                if compiled && s.ours.is_err() {
                    lax.push(*v);
                }
                match accept(&s) {
                    Some(Kind::Accept { ours: true, .. }) => only_js.push(*v),
                    Some(Kind::Accept { ours: false, .. }) => only_ours.push(*v),
                    _ => {}
                }
            }
            for (what, v) in [
                ("compiles, the metaschema refuses", lax),
                ("only jsonschema refuses", only_js),
                ("only json-schema-check refuses", only_ours),
            ] {
                if !v.is_empty() {
                    println!("{} {k}: {what}: {}", d.name(), v.join("  "));
                }
            }
        }
    }
}

/// Both sides on one case, in words.
fn one(a: &[String]) {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(&a[0]).unwrap()).unwrap();
    let draft = Dr::named(v["draft"].as_str().unwrap());
    let docs: Docs = serde_json::from_value(v["docs"].clone()).unwrap();
    let mut list: Vec<String> = Vec::new();
    list.extend(v["instance"].as_str().map(str::to_string));
    list.extend(
        v["instances"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|x| x.as_str().unwrap().to_string()),
    );
    let sides = Sides::new();
    for (u, t) in &docs {
        println!("{u}\n    {t}");
    }
    let refs: Vec<&str> = list.iter().map(String::as_str).collect();
    match sides.see(&docs, draft, &refs) {
        Err(l) => println!("left out: {l:?}"),
        Ok(s) => {
            println!(
                "json-schema-check: {:?}\njsonschema: {:?}",
                s.ours, s.theirs
            );
            for o in s.each {
                println!(
                    "{}\n    json-schema-check {} by {:?}; {}{}",
                    list[o.at],
                    o.ours,
                    o.by,
                    o.kind.as_ref().map_or("the same".into(), Kind::words),
                    match o.kind {
                        Some(Kind::Verdict { ours })
                            if sides.by_reading(&docs, draft, &list[o.at], ours) =>
                            " (by reading a number)",
                        _ => "",
                    }
                );
            }
        }
    }
}

/// `jsonschema` alone on one case, by each entry point.
fn theirs(a: &[String]) {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(&a[0]).unwrap()).unwrap();
    let draft = Dr::named(v["draft"].as_str().unwrap());
    let docs: Docs = serde_json::from_value(v["docs"].clone()).unwrap();
    let peak = || {
        let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
        s.lines()
            .find_map(|l| l.strip_prefix("VmHWM:"))
            .map_or(String::new(), |x| x.trim().to_string())
    };
    let mut vals: Vec<(String, Value)> = Vec::new();
    for (u, t) in &docs {
        vals.push((u.clone(), serde_json::from_str(t).unwrap()));
    }
    vals.extend(Sides::new().shared.iter().cloned());
    let js = match js_build(&vals, draft) {
        Ok(js) => js,
        Err(e) => return println!("refused: {e}"),
    };
    println!("built, {}", peak());
    for (i, t) in v["instances"].as_array().into_iter().flatten().enumerate() {
        let x = to_value(t.as_str().unwrap()).expect("an instance");
        type Call<'a> = &'a dyn Fn() -> bool;
        let calls: [(&str, Call); 3] = [
            ("is_valid", &|| js.is_valid(&x)),
            ("validate", &|| js.validate(&x).is_ok()),
            ("iter_errors", &|| js.iter_errors(&x).next().is_none()),
        ];
        for (name, f) in calls {
            println!("{i} {name} ...");
            let t = Instant::now();
            let r = f();
            println!("{i} {name} {r} {:?}, {}", t.elapsed(), peak());
        }
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let go = move || match a.first().map(String::as_str) {
        Some("run") => run(&a[1..]),
        Some("batch") => batch(&a[1..]),
        Some("report") => report(&a[1..]),
        Some("one") => one(&a[1..]),
        Some("theirs") => theirs(&a[1..]),
        Some("malformed") => malformed(),
        _ => {
            eprintln!("differential run OUT JOBS BATCH... | report OUT... | one FILE");
            std::process::exit(2);
        }
    };
    // Both sides recurse as deep as an instance is nested.
    let t = std::thread::Builder::new()
        .stack_size(1 << 30)
        .spawn(go)
        .unwrap();
    if t.join().is_err() {
        std::process::exit(101);
    }
}

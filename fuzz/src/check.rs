//! The properties the targets check. Each panics where one fails.

use std::sync::LazyLock;
use std::sync::atomic::{AtomicU64, Ordering};

use json_schema_check::codegen::{Error, Generator, rt};
use json_schema_check::registry::{DocId, parse_options, parse_with};
use json_schema_check::validate::MAX_DEPTH;
use json_schema_check::{Format, Options, Output, Registry, Schema, pointer};
use smalti_json::{Document, Value};

use crate::case::{BASE, Case};
use crate::cost::{self, Cost};
use crate::reference::Reference;
use crate::tree::Tree;

/// The evaluations a case may take ([`cost`]) to be run, and to have every
/// error collected and the same asked in other ways.
const RUN: f64 = 60_000.0;
/// Those a case with a cycle that stays at the instance may take: every
/// error of one holds a path as long as the cycle was walked.
const CYCLE: f64 = 10_000.0;

/// The wrappers' retrieval URIs.
const REF: &str = "https://jsc.invalid/wrapped/ref.json";
const NOT: &str = "https://jsc.invalid/wrapped/not.json";
const UNEVALUATED: &str = "https://jsc.invalid/wrapped/unevaluated.json";

const OPTIONS: [Options; 4] = [
    Options {
        all_errors: true,
        formats: false,
    },
    Options {
        all_errors: true,
        formats: true,
    },
    Options {
        all_errors: false,
        formats: true,
    },
    Options {
        all_errors: false,
        formats: false,
    },
];

/// `v` written again: its number literals as they are, every object's
/// members the other way round if `reverse`.
pub fn write(v: Value<'_>, reverse: bool, out: &mut String) {
    if v.is_array() {
        out.push('[');
        for (i, x) in v.array_iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            write(x, reverse, out);
        }
        out.push(']');
    } else if v.is_object() {
        let mut ms: Vec<_> = v.object_iter().collect();
        if reverse {
            ms.reverse();
        }
        out.push('{');
        for (i, (k, x)) in ms.into_iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&crate::generate::quote(k));
            out.push(':');
            write(x, reverse, out);
        }
        out.push('}');
    } else {
        v.write_json_into(out);
    }
}

fn text(b: &[u8]) -> String {
    let s = String::from_utf8_lossy(b);
    if s.len() <= 3000 {
        return s.into_owned();
    }
    let head: String = s.chars().take(3000).collect();
    format!("{head}... ({} bytes)", s.len())
}

/// The case, for a failure's message.
fn show(case: &Case, instance: &[u8]) -> String {
    let docs: Vec<String> = case
        .docs
        .iter()
        .map(|(u, t)| format!("{u}: {}", text(t)))
        .collect();
    format!(
        "\n  dialect: {}\n  {}\n  instance: {}\n",
        case.dialect,
        docs.join("\n  "),
        text(instance)
    )
}

/// The documents of `case`, the schema's first; `None` if the schema does not
/// parse. A document beside it that does not parse is left out.
fn load(case: &Case) -> Option<(Registry, DocId, DocId)> {
    let mut reg = Registry::new();
    let first = reg.len();
    let root = reg.add(BASE, &case.docs[0].1).ok()?;
    for (uri, t) in &case.docs[1..] {
        let _ = reg.add(uri, t);
    }
    Some((reg, first, root))
}

/// An instance parsed as the validator parses it; or, where that refuses it
/// for a name written twice, as a caller may (the flag).
fn parse(instance: &[u8], literals: bool) -> Option<(Document, bool)> {
    let o = parse_options().keep_number_text(literals);
    match parse_with(instance, &o) {
        Ok(d) => Some((d, false)),
        Err(_) => {
            let d = parse_with(instance, &o.reject_duplicate_keys(false)).ok()?;
            Some((d, true))
        }
    }
}

/// The estimate for the case's instances ([`cost::of`]).
fn estimate(reg: &Registry, first: DocId, root: DocId, docs: &[Document]) -> Cost {
    let mut most: Vec<usize> = Vec::new();
    for d in docs {
        let mut levels = Vec::new();
        cost::levels(d.root(), 0, &mut levels);
        for (k, n) in levels.into_iter().enumerate() {
            match most.get_mut(k) {
                Some(m) => *m = n.max(*m),
                None => most.push(n),
            }
        }
    }
    cost::of(reg, first, root, &most)
}

/// Where each error is, in the schema and in the instance, sorted.
fn places(out: &Output<'_, '_>) -> Vec<(String, String)> {
    let mut v: Vec<_> = out
        .errors
        .iter()
        .map(|e| (e.absolute_keyword_location(), e.instance_location()))
        .collect();
    v.sort_unstable();
    v
}

/// One result: errors where it is invalid and only there, every text of it
/// readable, every location where it says it is, both standard forms JSON
/// that says the same.
fn report(
    out: &Output<'_, '_>,
    v: Value<'_>,
    twice: bool,
    opts: Options,
    say: &dyn Fn() -> String,
) {
    assert_eq!(out.valid, out.errors.is_empty(), "errors{}", say());
    if !opts.all_errors {
        assert!(out.errors.len() <= 1, "one error at most{}", say());
    }
    assert!(
        out.formats.is_empty() || opts.formats && out.valid,
        "annotations{}",
        say()
    );
    // A loop fails at each of its 4,096 levels, each error with the path to
    // it: gigabytes of text in all, which the first hundreds stand for.
    for e in out.errors.iter().take(300) {
        assert!(!e.message().is_empty());
        let _ = format!("{e:?}");
        for p in [e.keyword_location(), e.instance_location()] {
            assert!(pointer::parse(&p).is_some(), "{p:?} is no pointer{}", say());
        }
        assert!(e.absolute_keyword_location().contains('#'));
        let at = pointer::parse(&e.instance_location()).unwrap();
        assert!(
            twice || pointer::follow(v, &at).exists(),
            "no value at {:?}{}",
            e.instance_location(),
            say()
        );
    }
    for f in &out.formats {
        let at = pointer::parse(&f.instance_location).expect("a pointer");
        assert!(twice || pointer::follow(v, &at).exists(), "{f:?}{}", say());
    }
    if out.errors.len() > 1_000 {
        return;
    }
    for format in [Format::Basic, Format::Flag] {
        let mut w = Vec::new();
        out.write_standard(format, &mut w);
        let d = parse_with(&w, &parse_options())
            .unwrap_or_else(|e| panic!("the output is not JSON: {e}: {}{}", text(&w), say()));
        assert_eq!(d.root().get("valid").as_bool(), Some(out.valid));
        if format == Format::Basic {
            assert_eq!(d.root().get("errors").len(), out.errors.len());
            assert_eq!(d.root().get("annotations").len(), out.formats.len());
        }
    }
}

/// `validate`: see the target.
pub fn validate(case: &Case) {
    let Some((mut reg, first, root)) = load(case) else {
        count(&TALLY.unparsed);
        return;
    };
    let instances: Vec<(Document, Document, bool)> = case
        .instances
        .iter()
        .filter_map(|i| {
            let (d, twice) = parse(i, false)?;
            Some((
                d,
                parse(i, true).expect("literals change no error").0,
                twice,
            ))
        })
        .collect();
    let docs: Vec<Document> = instances.iter().map(|(d, _, _)| d.clone()).collect();
    let cost = estimate(&reg, first, root, &docs);
    // The same schema with every object's members the other way round.
    let mut again = Registry::new();
    for id in root..reg.len() {
        let mut t = String::new();
        write(reg.document(id).root(), true, &mut t);
        let uri = reg.uri(id).to_string();
        again
            .add(&uri, t.as_bytes())
            .expect("written again it parses");
    }
    // And what refers to it, its answer kept, turned round, and with the
    // members it evaluates recorded.
    let s = "\"$schema\":\"https://json-schema.org/draft/2020-12/schema\"";
    let to = format!("{{\"$ref\":\"{BASE}\"}}");
    let wrapped = [
        (REF, format!("{{{s},\"$ref\":\"{BASE}\"}}")),
        (NOT, format!("{{{s},\"not\":{to}}}")),
        (
            UNEVALUATED,
            format!(
                "{{{s},\"$ref\":\"{BASE}\",\"unevaluatedProperties\":true,\"unevaluatedItems\":{{}}}}"
            ),
        ),
    ]
    .map(|(uri, t)| reg.add(uri, t.as_bytes()).expect("a wrapper parses"));
    let compiled = Schema::compile_as(&reg, root, case.dialect);
    let reversed = Schema::compile_as(&again, root, case.dialect);
    if !cost.ambiguous {
        assert_eq!(
            compiled.is_ok(),
            reversed.is_ok(),
            "the order of members decides whether it compiles: {:?} {:?}{}",
            compiled.err(),
            reversed.err(),
            show(case, b"")
        );
    }
    let reference = Reference::read(reg.document(root).root(), case.dialect);
    let schema = match compiled {
        Ok(s) => s,
        Err(e) => {
            assert!(!e.to_string().is_empty());
            count(&TALLY.refused);
            return;
        }
    };
    if cost.total > if cost.cyclic { CYCLE } else { RUN } {
        count(&TALLY.costly);
        return;
    }
    count(&TALLY.run);
    if cost.ambiguous || cost.cyclic {
        count(&TALLY.alone);
    }
    let others = (!cost.ambiguous && !cost.cyclic).then(|| {
        let compile = |id| {
            Schema::compile_as(&reg, id, case.dialect)
                .unwrap_or_else(|e| panic!("what refers to it is refused: {e}{}", show(case, b"")))
        };
        // One of the three, by the input.
        let k = (case.roll % 3) as usize;
        (reversed.expect("both compile"), k, compile(wrapped[k]))
    });
    for ((doc, literal, twice), instance) in instances
        .iter()
        .zip(case.instances.iter().filter(|i| parse(i, false).is_some()))
    {
        let v = doc.root();
        let say = || show(case, instance);
        let valid = schema.is_valid(v);
        let all = schema.validate(v);
        count(if valid { &TALLY.valid } else { &TALLY.invalid });
        assert_eq!(valid, all.valid, "is_valid and validate differ{}", say());
        report(&all, v, *twice, OPTIONS[0], &say);
        if cost.cyclic {
            continue;
        }
        let at = places(&all);
        for opts in OPTIONS {
            let out = schema.validate_with(v, opts);
            assert_eq!(valid, out.valid, "is_valid and {opts:?} differ{}", say());
            report(&out, v, *twice, opts, &say);
            if opts.all_errors {
                assert_eq!(at, places(&out), "{opts:?}: other errors{}", say());
            }
        }
        // With the literals kept, the numbers are the same numbers.
        let v = literal.root();
        assert_eq!(valid, schema.is_valid(v), "with literals{}", say());
        assert_eq!(at, places(&schema.validate(v)), "with literals{}", say());
        if let (Some(r), false) = (&reference, *twice) {
            against(r, v, valid, &say);
        }
        let Some((reversed, k, wrapped)) = &others else {
            continue;
        };
        assert_eq!(
            valid,
            reversed.is_valid(v),
            "the schema's members reversed{}",
            say()
        );
        assert_eq!(
            at,
            places(&reversed.validate(v)),
            "the schema's members reversed: other errors{}",
            say()
        );
        let what = ["$ref", "not", "unevaluated"][*k];
        let want = valid == (what != "not");
        assert_eq!(want, wrapped.is_valid(v), "through {what}{}", say());
        let out = wrapped.validate(v);
        assert_eq!(want, out.valid, "through {what}, validate{}", say());
        if what != "not" {
            assert_eq!(at, places(&out), "through {what}: other errors{}", say());
        }
        // The instance's members the other way round: the same object,
        // where no name is written twice.
        if !*twice {
            let mut t = String::new();
            write(v, true, &mut t);
            let (d, _) = parse(t.as_bytes(), false).expect("written again it parses");
            assert_eq!(
                valid,
                schema.is_valid(d.root()),
                "the instance's members reversed{}",
                say()
            );
            assert_eq!(
                at,
                places(&schema.validate(d.root())),
                "the instance's members reversed: other errors{}",
                say()
            );
        }
    }
}

/// The parse depth `bound` allows, past the reader's default of 1,024 as a
/// caller may ask.
const DEEP: usize = 20_000;
/// How far the reference's count of nested evaluations may stand from the
/// validator's near the bound: a few forms are evaluated without a level of
/// their own.
const SLACK: usize = 16;

/// The validator's verdict against the reference's: one verdict away from the
/// bound; past it never valid where the reference says invalid. (Refusing
/// what is valid is what the bound does.)
fn against(reference: &Reference, literal: Value<'_>, valid: bool, say: &dyn Fn() -> String) {
    let Some(a) = reference.ask(literal) else {
        return;
    };
    count(&TALLY.referred);
    if a.height.saturating_add(SLACK) < MAX_DEPTH {
        assert_eq!(Some(valid), a.valid, "the reference says {a:?}{}", say());
        return;
    }
    count(&TALLY.bound);
    assert!(
        !(valid && a.valid == Some(false)),
        "valid past the depth bound, the reference says {a:?}{}",
        say()
    );
}

/// Whether the validator refuses `v` for the depth bound where generated code
/// may call it valid, having decided it without going as deep
/// (`docs/GENERATED-CODE.md`, "The stack a thread needs"). Known for one form
/// alone, and taken for no other: beside `unevaluated*` the runtime asks every
/// branch of an `anyOf`, the tree only those that evaluate something.
fn shallower(case: &Case, schema: &Schema, v: Value<'_>) -> bool {
    let word = b"\"unevaluated";
    let mut docs = case.docs.iter();
    docs.any(|(_, d)| d.windows(word.len()).any(|w| w == word))
        && schema.validate(v).errors.iter().any(|e| {
            let text = e.to_string();
            text.contains("nested deeper than")
        })
}

/// `bound`: see the target.
pub fn bound(case: &Case) {
    let Some((reg, first, root)) = load(case) else {
        return count(&TALLY.unparsed);
    };
    let Ok(schema) = Schema::compile_as(&reg, root, case.dialect) else {
        return count(&TALLY.refused);
    };
    let o = parse_options().depth_limit(DEEP);
    let docs: Vec<(&Vec<u8>, Document, Document)> = case
        .instances
        .iter()
        .filter_map(|i| {
            let d = parse_with(i, &o).ok()?;
            Some((i, d, parse_with(i, &o.keep_number_text(true)).ok()?))
        })
        .collect();
    let only: Vec<Document> = docs.iter().map(|(_, d, _)| d.clone()).collect();
    let cost = estimate(&reg, first, root, &only);
    if cost.total > RUN {
        return count(&TALLY.costly);
    }
    count(&TALLY.run);
    let reference = Reference::read(reg.document(root).root(), case.dialect);
    let g = Generator::new(&reg, root).dialect(case.dialect);
    let design = design::of(DESIGNS[usize::from(case.knobs) % DESIGNS.len()]);
    let decided = rt::tree_with(&g, design).ok().and_then(Result::ok);
    let tree = decided.map(Tree::new);
    for (i, d, literal) in &docs {
        let say = || show(case, i);
        let v = d.root();
        let valid = schema.is_valid(v);
        count(if valid { &TALLY.valid } else { &TALLY.invalid });
        // Every error holds its whole path: only where that is not gigabytes.
        for opts in OPTIONS {
            let small = cost.total <= 3_000.0;
            let some = cost.total <= CYCLE && case.roll.is_multiple_of(16);
            if !opts.all_errors || small || some {
                let out = schema.validate_with(v, opts);
                assert_eq!(valid, out.valid, "is_valid and {opts:?} differ{}", say());
                assert_eq!(out.valid, out.errors.is_empty(), "errors{}", say());
            }
        }
        if let Some(held) = tree.as_ref().and_then(|t| {
            let held = t.is_valid(v);
            count(match held {
                Some(_) => &TALLY.decided,
                None => &TALLY.left,
            });
            held
        }) && held != valid
        {
            assert!(
                held && shallower(case, &schema, v),
                "the tree and the runtime differ{}",
                say()
            );
            count(&TALLY.shallower);
            // The answer is then the tree's alone: it has to be right.
            if let Some(r) = &reference {
                against(r, literal.root(), true, &say);
            }
        }
        if let Some(r) = &reference {
            against(r, literal.root(), valid, &say);
        }
    }
}

/// What became of the cases a process ran, for `tally` (`src/bin/tally.rs`),
/// which says how much of what the generator writes is put to the test.
#[derive(Default)]
pub struct Tally {
    /// Schemas that did not parse, were refused, or asked for too much work.
    pub unparsed: AtomicU64,
    pub refused: AtomicU64,
    pub costly: AtomicU64,
    /// Schemas run, those of them with a cycle at the instance or a name
    /// given twice (not asked in the other ways).
    pub run: AtomicU64,
    pub alone: AtomicU64,
    pub valid: AtomicU64,
    pub invalid: AtomicU64,
    /// Instances the generator's tree decided, and left to the runtime.
    pub decided: AtomicU64,
    pub left: AtomicU64,
    /// Instances the tree calls valid and the runtime refuses for the bound.
    pub shallower: AtomicU64,
    /// Instances the reference answered, and those of them at the depth bound.
    pub referred: AtomicU64,
    pub bound: AtomicU64,
}

pub static TALLY: LazyLock<Tally> = LazyLock::new(Tally::default);

fn count(n: &AtomicU64) {
    n.fetch_add(1, Ordering::Relaxed);
}

const SMALL: [&str; 6] = [
    "null",
    "1",
    "1.5",
    "\"a\"",
    "[1,\"a\",[],1.0]",
    "{\"a\":1,\"b\":{\"a\":null},\"\":[]}",
];

/// `uri::percent_decode` on any text, against RFC 3986's grammar read off
/// directly: "%" and two hexadecimal digits, and UTF-8 at the end.
fn escapes(t: &str) {
    let mut parts = t.split('%');
    let mut want = parts.next().map(|p| p.as_bytes().to_vec());
    for p in parts {
        let digit = |i: usize| p.as_bytes().get(i).and_then(|&b| (b as char).to_digit(16));
        want = match (want, digit(0), digit(1)) {
            (Some(mut w), Some(a), Some(b)) => {
                w.push((a * 16 + b) as u8);
                w.extend(&p.as_bytes()[2..]);
                Some(w)
            }
            _ => None,
        };
    }
    let want = want.and_then(|w| String::from_utf8(w).ok());
    assert_eq!(json_schema_check::uri::percent_decode(t), want, "{t:?}");
}

/// `compile`: see the target.
pub fn compile(case: &Case) {
    for (_, text) in &case.docs {
        if let Ok(t) = str::from_utf8(text) {
            escapes(t);
            // Any two characters of it as an escape's digits, too: a URI of
            // the schema that has a wrong escape is rare.
            let next = t.chars().skip(1);
            for (a, b) in t.chars().zip(next).take(1_000) {
                escapes(&format!("%{a}{b}"));
            }
        }
    }
    let Some((reg, first, root)) = load(case) else {
        return;
    };
    let own = case
        .roll
        .is_multiple_of(4)
        .then(|| Schema::compile(&reg, root));
    let results = [
        json_schema_check::registry::DRAFT_2020_12,
        json_schema_check::registry::DRAFT_2019_09,
        json_schema_check::registry::DRAFT_7,
    ]
    .map(|d| Schema::compile_as(&reg, root, d));
    // The schema's own `$schema` decides, whatever dialect is named.
    if reg.document(root).root().get("$schema").as_str().is_some() {
        for r in &results[1..] {
            let same = match (&results[0], r) {
                (Ok(a), Ok(b)) => a.node_count() == b.node_count(),
                (Err(a), Err(b)) => a.to_string() == b.to_string(),
                _ => false,
            };
            // A document beside it without `$schema` is read as the dialect.
            assert!(
                same || case.docs.len() > 1,
                "the dialect named decides{}",
                show(case, b"")
            );
        }
    }
    let docs: Vec<Document> = SMALL
        .iter()
        .map(|t| parse(t.as_bytes(), false).expect("JSON").0)
        .collect();
    let cost = estimate(&reg, first, root, &docs);
    let runs = cost.total <= if cost.cyclic { CYCLE } else { RUN };
    for r in own.iter().chain(&results) {
        match r {
            Ok(s) => {
                assert!(s.node_count() > 0);
                for d in docs.iter().filter(|_| runs) {
                    let valid = s.is_valid(d.root());
                    assert_eq!(valid, s.validate(d.root()).valid, "{}", show(case, b""));
                }
            }
            Err(e) => assert!(!e.to_string().is_empty() && !format!("{e:?}").is_empty()),
        }
    }
    // The metaschema check, as the command line makes it.
    let v = reg.document(root).root();
    let named = v.get("$schema").as_str().unwrap_or(case.dialect);
    let meta = match named.trim_end_matches('#') {
        "https://json-schema.org/draft-07/schema" => json_schema_check::registry::DRAFT_7,
        _ => named,
    };
    if !(0..first).any(|id| reg.uri(id) == meta.trim_end_matches('#')) {
        return;
    }
    let meta = metaschema(meta.trim_end_matches('#'));
    let out = meta.validate(v);
    assert_eq!(out.valid, meta.is_valid(v), "{}", show(case, b""));
    for e in &out.errors {
        assert!(!e.message().is_empty());
        let at = pointer::parse(&e.instance_location()).expect("a pointer");
        assert!(pointer::follow(v, &at).exists());
    }
    // A schema its metaschema takes is refused only for what no metaschema
    // sees. A reference can lead to what is no schema, or to another
    // document's, so only a schema without one is asked.
    let mut t = String::new();
    write(v, false, &mut t);
    if t.contains("ef\":") {
        return;
    }
    if let (true, Err(e)) = (out.valid, &results[dialect(case)]) {
        let seen = ["$schema", "pattern"];
        assert!(
            seen.iter().any(|s| e.message.contains(s)),
            "valid by its metaschema, refused: {e}{}",
            show(case, b"")
        );
    }
}

/// The bundled metaschemas' compiled forms, made once: that they compile again
/// is no news, and takes longer than all the rest.
fn metaschema(uri: &str) -> &'static Schema<'static> {
    static REGISTRY: LazyLock<Registry> = LazyLock::new(Registry::new);
    static COMPILED: LazyLock<Vec<(&str, Schema<'static>)>> = LazyLock::new(|| {
        let compile = |id| {
            let uri = REGISTRY.uri(id);
            let s = Schema::compile_uri(&REGISTRY, uri).expect("a bundled metaschema compiles");
            (uri, s)
        };
        (0..REGISTRY.len()).map(compile).collect()
    });
    let found = COMPILED.iter().find(|(u, _)| *u == uri);
    &found.expect("a bundled metaschema").1
}

/// The place of the case's dialect in `compile`'s results.
fn dialect(case: &Case) -> usize {
    match case.dialect {
        json_schema_check::registry::DRAFT_2019_09 => 1,
        json_schema_check::registry::DRAFT_7 => 2,
        _ => 0,
    }
}

/// The six designs (`codegen-tests/design.rs`), the default first.
const DESIGNS: [&str; 6] = ["b2", "ba", "bt", "pt", "pa", "p2"];

mod design {
    include!("../../codegen-tests/design.rs");
    pub fn of(name: &str) -> json_schema_check::codegen::rt::Design {
        design(name)
    }
}

/// `codegen`: see the target.
pub fn codegen(case: &Case) {
    let Some((reg, first, root)) = load(case) else {
        return;
    };
    let compiled = Schema::compile_as(&reg, root, case.dialect);
    let g = Generator::new(&reg, root).dialect(case.dialect);
    let design = design::of(DESIGNS[usize::from(case.knobs) % DESIGNS.len()]);
    let decided = rt::tree_with(&g, design);
    let emitted = rt::emit_with(&g, design);
    match (&compiled, &emitted) {
        (Ok(_), Ok(text)) => {
            assert!(text.contains("pub mod schema {"));
            if case.roll.is_multiple_of(8) {
                let twice = rt::emit_with(&g, design).expect("written once, written twice");
                assert!(*text == twice, "two texts of one schema{}", show(case, b""));
            }
        }
        (_, Err(Error::FileUri(_))) => return,
        (Err(_), Err(Error::Compile(_))) => return,
        (c, e) => panic!(
            "the runtime {:?}, the generator {:?}{}",
            c.as_ref().err().map(ToString::to_string),
            e.as_ref().err(),
            show(case, b"")
        ),
    }
    let schema = compiled.expect("checked above");
    let Ok(module) = decided.expect("what is written was decided") else {
        return; // The verdict is the runtime's.
    };
    let tree = Tree::new(module);
    let docs: Vec<(&Vec<u8>, Document)> = case
        .instances
        .iter()
        .filter_map(|i| Some((i, parse(i, case.knobs & 1 != 0)?.0)))
        .collect();
    let only: Vec<Document> = docs.iter().map(|(_, d)| d.clone()).collect();
    let cost = estimate(&reg, first, root, &only);
    if cost.total > if cost.cyclic { CYCLE } else { RUN } {
        return;
    }
    for (i, d) in &docs {
        let runtime = schema.is_valid(d.root());
        let held = tree.is_valid(d.root());
        count(if held.is_some() {
            &TALLY.decided
        } else {
            &TALLY.left
        });
        let v = d.root();
        assert!(
            held.is_none_or(|h| h == runtime || h && shallower(case, &schema, v)),
            "the tree {held:?}, the runtime {runtime}{}",
            show(case, i)
        );
    }
}

//! `pattern`: a pattern and a few strings, NUL between them. Patterns of a few
//! simple shapes are matched by string operations of the validator's own
//! (`src/ecma.rs`); here each is matched by es-regex too, which must accept
//! the same patterns and match the same strings. es-regex itself is fuzzed
//! in its own repository.
#![no_main]

use json_schema_check::ecma::Pattern;
use libfuzzer_sys::fuzz_target;

/// Strings close to matching the pattern, made of it: itself, its plain
/// characters, and its literals (what lies between its operators) alone and
/// joined: in order, the other way round, on two lines, and overlapping as
/// far as they do (`ab.*bc` must not match "abc"). And fixed ones.
fn derived(p: &str) -> Vec<String> {
    let operator = |c: char| "\\^$*+?()[]{}|.".contains(c);
    let literals: Vec<&str> = p.split(operator).filter(|l| !l.is_empty()).collect();
    let literals = &literals[..literals.len().min(4)];
    let mut close = String::new();
    for l in literals {
        let shared = (0..=l.len())
            .rev()
            .find(|&n| l.is_char_boundary(n) && close.ends_with(&l[..n]))
            .unwrap_or(0);
        close.push_str(&l[shared..]);
    }
    let reversed: Vec<&str> = literals.iter().rev().copied().collect();
    let plain = p.replace(|c| operator(c) && c != '.', "");
    let mut all = vec![
        p.to_string(),
        plain.repeat(2),
        plain,
        close,
        literals.concat(),
        literals.join("\n"),
        reversed.concat(),
        String::new(),
        "a1 _-\n\u{e9}\u{2028}\u{10400}".to_string(),
    ];
    all.extend(literals.iter().map(|l| l.to_string()));
    all
}

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let mut parts = text.split('\0');
    let p = parts.next().unwrap_or_default();
    let (ours, engine) = (Pattern::compile(p), es_regex::Regex::new(p));
    let ours = match (ours, engine) {
        (Ok(o), Ok(e)) => (o, e),
        (Err(o), Err(_)) => {
            assert!(!o.to_string().is_empty());
            return;
        }
        (o, e) => panic!("{p:?}: the validator {:?}, es-regex {:?}", o.err(), e.err()),
    };
    let own = parts.take(8).map(str::to_string);
    for s in own.chain(derived(p)) {
        assert_eq!(
            ours.0.is_match(&s),
            ours.1.is_match(&s),
            "{p:?} on {s:?}: the validator's answer, es-regex's"
        );
    }
});

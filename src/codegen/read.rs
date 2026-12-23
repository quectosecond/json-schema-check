//! The check of what was printed (`CODEGEN.md`, "Deciding and printing"):
//! every name, number and string in a module's text is read there again and
//! compared, in order, with the tree's (`trace.rs`), before the text is
//! given to anyone. Where they differ there is an error and no module.
//!
//! It knows what a name, a number and a string literal look like and
//! nothing else of Rust. `print.rs` says where it put the tree's; this
//! decides by itself where each ends, and refuses one that stands anywhere
//! else, the forms' own few numbers aside ([`OWN`]). What it cannot see is a
//! wrong form (`<` for `<=`): that is the differential's, whose third side
//! evaluates the tree (`codegen-tests/tests/diff.rs`).
//!
//! Every function here is `#[inline]` (`super`, "Every function here is
//! `#[inline]`").

use std::borrow::Cow;

use super::trace::Atom;
use super::tree::Name;

/// The numbers the forms themselves hold.
const OWN: [i128; 3] = [0, 1, 4];

/// Reads `text` from `start` on, in which the tree's names, numbers and
/// strings start at `marks`, against `atoms`.
#[inline]
pub(crate) fn check(
    text: &str,
    start: usize,
    marks: &[usize],
    atoms: &[Atom<'_>],
) -> Result<(), String> {
    let say = |a: Option<&Atom<'_>>| a.map_or("nothing".to_string(), Atom::to_string);
    let (mut marks, mut atoms) = (marks.iter().peekable(), atoms.iter());
    let mut at = start;
    while at < text.len() {
        let marked = marks.next_if_eq(&&at).is_some();
        let (len, found) = token(&text[at..], marked);
        let wanted = if marked { atoms.next() } else { None };
        let own = !marked
            && match &found {
                Some(Atom::Int(i)) => OWN.contains(i),
                Some(Atom::Str(s)) => s.is_empty(),
                _ => false,
            };
        if !own && (found.as_ref() != wanted || marked && found.is_none()) {
            let line = text[..at].matches('\n').count() + 1;
            let (found, wanted) = (say(found.as_ref()), say(wanted));
            return Err(format!("line {line}: {found} where the tree has {wanted}"));
        }
        at += len;
    }
    match atoms.next() {
        None => Ok(()),
        left => Err(format!("the text ends before {}", say(left))),
    }
}

/// The length of what `s` starts with, and the name, number or string it
/// is, if it is one. A sign, and the least integers and the infinities by
/// name, are read where the tree's number is `marked`.
#[inline]
fn token(s: &str, marked: bool) -> (usize, Option<Atom<'static>>) {
    if s.starts_with("//") {
        return (s.find('\n').unwrap_or(s.len()), None);
    }
    if s.starts_with('"') {
        return string(s).map_or((s.len(), None), |(n, s)| {
            (n, Some(Atom::Str(Cow::Owned(s))))
        });
    }
    // Where a word that goes on from `from` ends.
    let word = |from: usize, also: char| {
        let more = |c: char| c == '_' || c == also || c.is_ascii_alphanumeric();
        s[from..].find(|c| !more(c)).map_or(s.len(), |n| from + n)
    };
    let by_name = match &s[..word(0, ':')] {
        "i64::MIN" => Some(Atom::Int(i64::MIN.into())),
        "i128::MIN" => Some(Atom::Int(i128::MIN)),
        "f64::INFINITY" => Some(Atom::Float(f64::INFINITY.to_bits())),
        "f64::NEG_INFINITY" => Some(Atom::Float(f64::NEG_INFINITY.to_bits())),
        _ => None,
    };
    if marked && by_name.is_some() {
        return (word(0, ':'), by_name);
    }
    let sign = usize::from(marked && s.starts_with('-'));
    if !s[sign..].starts_with(|c: char| c.is_ascii_digit()) {
        let end = word(0, '_');
        let one = s.chars().next().map_or(1, char::len_utf8);
        return (end.max(one), name(&s[..end]).map(Atom::Name));
    }
    // A number, its point and its exponent's sign in it, a type at its end.
    let mut end = word(sign, '.');
    if s[..end].ends_with('e') && s[end..].starts_with('-') {
        end = word(end + 1, '_');
    }
    let types = ["u32", "u64", "usize"];
    let digits = types.iter().find_map(|t| s[..end].strip_suffix(t));
    let digits = digits.unwrap_or(&s[..end]);
    let int = match digits.strip_prefix("0x") {
        Some(hex) => i128::from_str_radix(hex, 16),
        None => digits.parse(),
    };
    let float = || digits.parse::<f64>().unwrap_or(f64::NAN).to_bits();
    (
        end,
        Some(int.map_or_else(|_| Atom::Float(float()), Atom::Int)),
    )
}

/// The name a word is, if it is one of the generator's.
#[inline]
fn name(word: &str) -> Option<Name> {
    let rest = word.get(1..)?;
    let (k, end) = rest.split_at(
        rest.find(|c: char| !c.is_ascii_digit())
            .unwrap_or(rest.len()),
    );
    let k = k.parse().ok()?;
    Some(match (&word[..1], end) {
        ("f", "") => Name::Sub(k, false),
        ("f", "_a") => Name::Sub(k, true),
        ("f", "_own") => Name::Own(k, false),
        ("f", "_a_own") => Name::Own(k, true),
        ("m", "") => Name::Member(k),
        ("N", "") => Name::Number(k),
        ("n", "") => Name::Exact(k),
        ("s", "") => Name::Switch(k),
        ("T", "") => Name::Table(k),
        ("M", "") => Name::Walked(k),
        ("p", "") => Name::Part(k),
        _ => return None,
    })
}

/// The literal `s` starts with, its length and the string it is.
#[inline]
fn string(s: &str) -> Option<(usize, String)> {
    let mut out = String::new();
    let mut chars = s.char_indices().skip(1);
    loop {
        let (i, c) = chars.next()?;
        out.push(match c {
            '"' => return Some((i + 1, out)),
            '\\' => match chars.next()?.1 {
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                'u' => {
                    let hex = chars.by_ref().map(|(_, c)| c).take_while(|&c| c != '}');
                    let hex: String = hex.collect();
                    char::from_u32(u32::from_str_radix(hex.strip_prefix('{')?, 16).ok()?)?
                }
                c @ ('\\' | '"') => c,
                _ => return None,
            },
            c => c,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::super::print::{print, Page};
    use super::super::trace::{Atom, Trace};
    use super::super::{decide, tree::Module};
    use super::check;
    use crate::{Registry, Schema};

    /// A schema with a name, number or string in every kind of place.
    const SCHEMA: &str = r##"{
        "type": ["object", "string"], "minLength": 3, "pattern": "^a\\d",
        "required": ["a", "i"], "maxProperties": 40, "unevaluatedProperties": false,
        "properties": {
            "a": {"$ref": "#"}, "b": {"type": ["null", "array"], "prefixItems": [{"const": -7}], "contains": {"enum": ["x", 2, 1.5, [1]]}, "minContains": 2},
            "c": {"minimum": -9223372036854775808, "multipleOf": 0.01, "exclusiveMaximum": 1e300},
            "d": {"const": "\"\\\u0001\u202e//\n"}, "e": {"const": 1e400}, "f": {"const": {"k": "N1"}},
            "g": {"enum": ["1", "2", "3", "4", "5", "6", "7", "8", "f9"]}, "h": {"const": -170141183460469231731687303715884105728},
            "i": true, "k": {"const": -9223372036854775808}, "j": {"minimum": 3, "maximum": 12},
            "l": {"properties": {"p1": {}, "p2": {"type": "null"}, "p3": {}, "q": {}, "r": {}, "s0": {}, "t10": {}, "u": {}, "vv": {}}}
        },
        "oneOf": [{"properties": {"t": {"const": "u"}}, "required": ["t"]}, {"properties": {"t": {"const": "w"}}, "required": ["t"]}]
    }"##;

    /// `then` given the tree under each form, printed, and whether it is the
    /// table form.
    fn printed(then: impl Fn(&Page, &[Atom<'_>], bool)) {
        let mut reg = Registry::new();
        let root = reg
            .add("https://example.invalid/s.json", SCHEMA.as_bytes())
            .unwrap();
        let schema = Schema::compile(&reg, root).unwrap();
        for form in [
            decide::Form::TwoStage,
            decide::Form::Arms,
            decide::Form::Table,
        ] {
            let design = decide::Design {
                form,
                part_lines: 100,
                ..decide::Design::DEFAULT
            };
            let m: Module = decide::verdict(&schema.program, design).ok().unwrap();
            let p = print(&m);
            let mut page = Page::new(0);
            page.append(&p.entry);
            page.append(&p.items);
            let table = form == decide::Form::Table;
            then(&page, &Trace::of_module(&m).atoms, table);
        }
    }

    #[test]
    fn what_was_printed_reads_back() {
        printed(|p, atoms, table| {
            assert_eq!(check(&p.text, 0, &p.marks, atoms), Ok(()));
            let there = |of| p.marks.iter().any(|&m| p.text[m..].starts_with(of));
            assert_eq!((there("T"), there("M")), (table, table));
            for of in [
                "f0",
                "N1",
                "-7",
                "0x",
                "\"\\\"",
                "1.5",
                "i64::MIN",
                "i128::MIN",
                "f64::INFINITY",
                "s",
                "p1",
            ] {
                assert!(there(of), "{of}");
            }
        });
    }

    /// Every name, number and string, changed where it stands, is refused;
    /// so is one put where the tree has none, and one left out.
    #[test]
    fn a_wrong_name_number_or_string_is_refused() {
        printed(|p, atoms, _| {
            for (i, &at) in p.marks.iter().enumerate() {
                let (before, rest) = p.text.split_at(at);
                // Its last character changed: a digit, or what a string holds.
                let len = super::token(rest, true).0;
                let (kept, last) = rest[..len].split_at(len - 1);
                let changed = match last {
                    "\"" => format!("{kept}~\""),
                    "9" => format!("{kept}8"),
                    d if d.as_bytes()[0].is_ascii_digit() => format!("{kept}9"),
                    _ => format!("{kept}{last}0"),
                };
                let text = format!("{before}{changed}{}", &rest[len..]);
                let marks: Vec<usize> = p.marks[..i + 1]
                    .iter()
                    .copied()
                    .chain(p.marks[i + 1..].iter().map(|m| m + changed.len() - len))
                    .collect();
                let e = check(&text, 0, &marks, atoms).expect_err(&changed);
                let line = before.matches('\n').count() + 1;
                assert!(e.starts_with(&format!("line {line}: ")), "{e}");
                // Printed without being marked.
                let mut marks = p.marks.clone();
                marks.remove(i);
                assert!(check(&p.text, 0, &marks, atoms).is_err(), "{i}");
            }
            for stray in ["f3(v);", "N0;", "7;", "0x10;", "\"a\";", "2.5;", "m1;"] {
                let text = format!("{}{stray}\n", p.text);
                assert!(check(&text, 0, &p.marks, atoms).is_err(), "{stray}");
            }
            assert!(check(&p.text, 0, &p.marks, &atoms[..atoms.len() - 1]).is_err());
            let end = *p.marks.last().unwrap();
            assert!(check(&p.text[..end], 0, &p.marks, atoms).is_err());
        });
    }
}

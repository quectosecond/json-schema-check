//! ECMA-262 regular expressions, as JSON Schema specifies for `pattern` and
//! `patternProperties`, matched by es-regex.
//!
//! JSON Schema asks for ECMA-262's dialect read with the `u` flag (draft
//! 2020-12's core, "Regular Expressions"), and es-regex implements that
//! dialect directly: the pattern is parsed by ECMA-262's `u`-mode grammar
//! and matched by its semantics over code points (as the suite's non-BMP
//! tests expect), anywhere in the string, with no other flag. Nothing is
//! translated into another engine's syntax.
//!
//! - **What a pattern may hold:** everything `u` mode has. Lookahead and
//!   lookbehind, Unicode property escapes (`\p{Letter}`, `\P{Script=Greek}`;
//!   Unicode 17.0.0), named groups, modifiers (`(?i:...)`), and
//!   backreferences in the class es-regex matches within its bound.
//! - **What is refused, with the reason** ([`Unsupported`]): a pattern that
//!   is not valid in `u` mode, the syntax ECMA-262 keeps for patterns
//!   without the flag among it (Annex B: a lone `{`, `}` or `]`, `\-`
//!   outside a class, an identity escape of a character that is no syntax
//!   character, `[\d-z]`); a backreference outside the bounded class; and a
//!   pattern over one of es-regex's limits.
//! - **A lone surrogate escape** (`\uD800` without its pair) is valid and
//!   matches nothing: an instance's string holds Unicode scalar values.
//!
//! Every pattern is compiled by es-regex first, which decides whether it
//! is accepted. **Simple shapes are then matched here** (`Matcher`), by
//! string operations: a literal anchored
//! at either end, both or neither (`^x-`, `^lit$`); a fixed run of literal
//! characters and classes (`^[Bb][Ee][Aa][Rr][Ee][Rr]$`, `A[0-9]{2}Z`,
//! `^.{2}$`); an alternation of literals (`^(a|b|c)$`); one class
//! repeated, anchored at both ends, either or neither (`^[a-z0-9._-]+$`,
//! `[^/#?]+$`, `^.*$`, `.+`, and `.*`, which always matches); a fixed run
//! then a run of a class (`^[A-Za-z_][A-Za-z0-9_]*$`); a class run, a
//! character and a class run (`[^/]+/.+`); two literals on one line
//! (`f.*o`); and the empty pattern. A class is ASCII members, with `\s`'s
//! or `.`'s non-ASCII ones (`[^+#\s.]`). An alternation at the top
//! (`^a$|^b$`), or one group of alternatives in an otherwise simple
//! pattern (`^\d{4}-(0[1-9]|1[0-2])-01$`), is decided by its
//! alternatives, each of them simple: `X(A|B)Y` matches where `XAY` or
//! `XBY` does. Each is decided exactly as es-regex decides it (the tests
//! compare them); any other pattern is matched by es-regex, which chooses
//! its own matcher when the pattern is compiled (string operations, a DFA
//! built within a budget, or an NFA simulation; it never backtracks).

/// Why a pattern is refused: es-regex's error, as text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unsupported(pub String);

impl core::fmt::Display for Unsupported {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(&self.0)
    }
}

/// A compiled ECMA-262 pattern: the only regex type the rest of the crate sees.
/// The engine behind it, es-regex, is private to this module.
#[derive(Clone, Debug)]
pub struct Pattern(Matcher);

/// How a pattern is matched: patterns of a few simple shapes are decided by
/// string operations, as `jsonschema` and Blaze decide them
/// (`ARCHITECTURE.md`, C7); the rest go to the engine.
#[derive(Clone, Debug)]
enum Matcher {
    /// `^lit$`: the whole string.
    Exact(Box<str>),
    /// `^lit`: a prefix.
    Prefix(Box<str>),
    /// `lit$`: a suffix.
    Suffix(Box<str>),
    /// `lit`: anywhere.
    Contains(Box<str>),
    /// A fixed run of single-character atoms (literal characters, ASCII
    /// classes), anchored at the start, the end, both or neither: `^lit$`,
    /// `^lit`, `lit$`, `lit`, `^[Bb][Ee]$`, `A[0-9]{2}Z`.
    Fixed {
        atoms: Box<[Unit]>,
        start: bool,
        end: bool,
    },
    /// `^(a|b|c)$` or `^(?:a|b|c)$`: one of the literals, whole.
    OneOf(Box<[Box<str>]>),
    /// One class repeated: `^[c]+$`, `^[c]*$` (every character in it, at
    /// least `min`), or `[c]+$` (the last character in it).
    Run {
        class: Class,
        min: usize,
        start: bool,
    },
    /// `^atoms[c]*$`, `^atoms[c]+$`: the atoms, then every other character
    /// in the class, at least `min` of them.
    FixedRun {
        atoms: Box<[Unit]>,
        class: Class,
        min: usize,
    },
    /// `[a]+c[b]+`, unanchored: `c` with a character of `a` before it and
    /// one of `b` after it.
    Pair {
        a: Class,
        c: char,
        b: Class,
    },
    /// `a.*b`, unanchored: `a`, then `b` later on the same line (ECMA-262's
    /// `.` matches no line terminator).
    Gap(Box<str>, Box<str>),
    /// Every string: the empty pattern, `.*`, `^[c]*`.
    Always,
    /// Any of the alternatives matches: an alternation at the top, or one
    /// group of alternatives spelled out.
    Any(Box<[Matcher]>),
    Regex(Box<es_regex::Regex>),
}

/// One character of a fixed run.
#[derive(Clone, Debug)]
enum Unit {
    Char(char),
    Class(Class),
}

/// A set of characters: ASCII ones by a bitmap, and every non-ASCII one or
/// none but those of `except` (non-ASCII code points held the other way:
/// `\s`'s, or `.`'s line terminators). The classes recognised list ASCII
/// members and `\s` only, so a negated one holds every non-ASCII
/// character but `\s`'s.
#[derive(Clone, Copy, Debug)]
struct Class {
    ascii: u128,
    non_ascii: bool,
    except: Except,
}

/// The non-ASCII code points a [`Class`] holds the other way: a tag, not
/// the ranges, so that a class keeps its size and a fixed run of them its
/// footprint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Except {
    None,
    /// `\s`'s ([`WS_NON_ASCII`]).
    Space,
    /// The line terminators, which `.` does not match ([`LT_NON_ASCII`]).
    Lines,
}

/// The non-ASCII code points of ECMA-262's `\s` (WhiteSpace and
/// LineTerminator), past ASCII.
const WS_NON_ASCII: &[(u32, u32)] = &[
    (0xA0, 0xA0),
    (0x1680, 0x1680),
    (0x2000, 0x200A),
    (0x2028, 0x2029),
    (0x202F, 0x202F),
    (0x205F, 0x205F),
    (0x3000, 0x3000),
    (0xFEFF, 0xFEFF),
];

/// The non-ASCII line terminators, which `.` does not match.
const LT_NON_ASCII: &[(u32, u32)] = &[(0x2028, 0x2029)];

impl Except {
    fn ranges(self) -> &'static [(u32, u32)] {
        match self {
            Except::None => &[],
            Except::Space => WS_NON_ASCII,
            Except::Lines => LT_NON_ASCII,
        }
    }
}

impl Class {
    #[inline]
    fn has(&self, c: char) -> bool {
        if c.is_ascii() {
            self.ascii >> (c as u32) & 1 != 0
        } else {
            let c = c as u32;
            let held = self
                .except
                .ranges()
                .iter()
                .any(|&(lo, hi)| lo <= c && c <= hi);
            self.non_ascii != held
        }
    }

    /// The class of ASCII members `ascii` alone.
    fn of(ascii: u128) -> Class {
        Class {
            ascii,
            non_ascii: false,
            except: Except::None,
        }
    }

    /// Every character this class does not hold.
    fn negated(self) -> Class {
        Class {
            ascii: !self.ascii,
            non_ascii: !self.non_ascii,
            except: self.except,
        }
    }

    /// `\s`: ECMA-262's WhiteSpace and LineTerminator.
    fn space() -> Class {
        Class {
            ascii: Class::range(0x09, 0x0D) | 1 << 0x20,
            non_ascii: false,
            except: Except::Space,
        }
    }

    /// `.`: every character but the line terminators.
    fn dot() -> Class {
        Class {
            ascii: !(1u128 << b'\n' | 1 << b'\r'),
            non_ascii: true,
            except: Except::Lines,
        }
    }

    fn range(lo: u8, hi: u8) -> u128 {
        let mut m = 0u128;
        for b in lo..=hi {
            m |= 1 << b;
        }
        m
    }

    /// `\d` and `\w`, which are ASCII under ECMA-262's `u` flag too.
    fn digit() -> Class {
        Class::of(Class::range(b'0', b'9'))
    }

    fn word() -> Class {
        Class::of(
            Class::range(b'0', b'9')
                | Class::range(b'A', b'Z')
                | Class::range(b'a', b'z')
                | 1 << b'_',
        )
    }
}

impl Unit {
    #[inline]
    fn has(&self, c: char) -> bool {
        match self {
            Unit::Char(x) => *x == c,
            Unit::Class(k) => k.has(c),
        }
    }
}

/// ECMA-262's syntax characters, and `/`: what an identity escape may name
/// under the `u` flag.
const SYNTAX: &str = "^$\\.*+?()[]{}|/";

/// A literal character: printable ASCII (a space included) that is not one
/// of ECMA-262's syntax characters, of which `/` is not one.
fn plain(c: char) -> bool {
    (c.is_ascii_graphic() || c == ' ') && (c == '/' || !SYNTAX.contains(c))
}

/// Reads one atom at the start of `s`: a literal character, an escaped
/// syntax character, `\d`, `\w`, `\s` and their negations, `.`, or a
/// bracketed class of ASCII members and `\s`. The rest of `s` after it.
fn atom(s: &str) -> Option<(Unit, &str)> {
    let mut it = s.chars();
    let c = it.next()?;
    match c {
        '\\' => {
            let e = it.next()?;
            let a = match e {
                'd' => Unit::Class(Class::digit()),
                'w' => Unit::Class(Class::word()),
                's' => Unit::Class(Class::space()),
                'D' => Unit::Class(Class::digit().negated()),
                'W' => Unit::Class(Class::word().negated()),
                'S' => Unit::Class(Class::space().negated()),
                e if SYNTAX.contains(e) => Unit::Char(e),
                _ => return None,
            };
            Some((a, it.as_str()))
        }
        '[' => {
            let (k, rest) = class(it.as_str())?;
            Some((Unit::Class(k), rest))
        }
        '.' => Some((Unit::Class(Class::dot()), it.as_str())),
        c if plain(c) => Some((Unit::Char(c), it.as_str())),
        _ => None,
    }
}

/// An atom as a class: a literal (ASCII) character is the class of it.
fn as_class(a: &Unit) -> Class {
    match a {
        Unit::Char(c) => Class::of(1 << (*c as u32)),
        Unit::Class(k) => *k,
    }
}

/// A bracketed class's members, after the `[`: ASCII characters and
/// ranges, escaped syntax characters and `-`, `\d`, `\w`, `\s`; `^` first
/// negates. The rest after the `]`.
fn class(s: &str) -> Option<(Class, &str)> {
    let (negated, mut s) = match s.strip_prefix('^') {
        Some(r) => (true, r),
        None => (false, s),
    };
    let mut ascii = 0u128;
    let mut space = false;
    let mut first = true;
    loop {
        let mut it = s.chars();
        let c = it.next()?;
        if c == ']' && !first {
            s = it.as_str();
            break;
        }
        first = false;
        // One member, as a character, or a whole escape class.
        let lo = match c {
            '\\' => match it.next()? {
                'd' => {
                    ascii |= Class::digit().ascii;
                    s = it.as_str();
                    continue;
                }
                'w' => {
                    ascii |= Class::word().ascii;
                    s = it.as_str();
                    continue;
                }
                's' => {
                    ascii |= Class::space().ascii;
                    space = true;
                    s = it.as_str();
                    continue;
                }
                e if SYNTAX.contains(e) || e == '-' => e,
                _ => return None,
            },
            '[' | ']' => return None,
            c if c.is_ascii_graphic() || c == ' ' => c,
            _ => return None,
        };
        let rest = it.as_str();
        // A range `lo-hi`, unless the `-` is last.
        match rest.strip_prefix('-') {
            Some(r) if !r.starts_with(']') => {
                let mut it2 = r.chars();
                let hi = it2.next()?;
                if hi == '\\' || hi == '[' || !(hi.is_ascii_graphic() || hi == ' ') || hi < lo {
                    return None;
                }
                ascii |= Class::range(lo as u8, hi as u8);
                s = it2.as_str();
            }
            _ => {
                ascii |= 1 << (lo as u32);
                s = rest;
            }
        }
    }
    let k = Class {
        ascii,
        non_ascii: false,
        except: if space { Except::Space } else { Except::None },
    };
    Some((if negated { k.negated() } else { k }, s))
}

/// A `{n}` count after an atom (1 to 64), and the rest.
fn count(s: &str) -> Option<(usize, &str)> {
    let Some(r) = s.strip_prefix('{') else {
        return Some((1, s));
    };
    let end = r.find('}')?;
    let n: usize = r[..end].parse().ok()?;
    (1..=64).contains(&n).then(|| (n, &r[end + 1..]))
}

/// The literal `s` is, if it is one (escaped syntax characters allowed).
fn literal_text(s: &str) -> Option<String> {
    let mut out = String::new();
    let mut rest = s;
    while !rest.is_empty() {
        match atom(rest)? {
            (Unit::Char(c), r) => {
                out.push(c);
                rest = r;
            }
            (Unit::Class(_), _) => return None,
        }
    }
    (!out.is_empty()).then_some(out)
}

/// The places of `s`'s alternation bars outside brackets and escapes at
/// paren depth zero, or `None` if its brackets or parentheses do not
/// close.
fn bars(s: &str) -> Option<Vec<usize>> {
    let b = s.as_bytes();
    let (mut i, mut depth, mut at) = (0, 0usize, Vec::new());
    while i < b.len() {
        match b[i] {
            b'\\' => i += 1,
            b'[' => {
                // `[]` and `[^]` close at once, as in ECMA-262.
                i += 1;
                if b.get(i) == Some(&b'^') {
                    i += 1;
                }
                while i < b.len() && b[i] != b']' {
                    if b[i] == b'\\' {
                        i += 1;
                    }
                    i += 1;
                }
                if i >= b.len() {
                    return None;
                }
            }
            b'(' => depth += 1,
            b')' => depth = depth.checked_sub(1)?,
            b'|' if depth == 0 => at.push(i),
            _ => {}
        }
        i += 1;
    }
    (depth == 0).then_some(at)
}

/// `s` split at its alternation bars at depth zero ([`bars`]).
fn alternatives(s: &str) -> Option<Vec<&str>> {
    let mut parts = Vec::new();
    let mut from = 0;
    for i in bars(s)? {
        parts.push(&s[from..i]);
        from = i + 1;
    }
    parts.push(&s[from..]);
    Some(parts)
}

/// At most this many alternatives are spelled out.
const MAX_ALTERNATIVES: usize = 64;

/// Matches where any of `alts` does, each a simple shape (one alone is
/// itself).
fn any_simple(alts: impl Iterator<Item = String>) -> Option<Matcher> {
    let mut ms: Vec<Matcher> = alts.map(|a| simple(&a)).collect::<Option<_>>()?;
    match ms.len() {
        1 => ms.pop(),
        n if n <= MAX_ALTERNATIVES => Some(Matcher::Any(ms.into())),
        _ => None,
    }
}

/// One group in `body`, outside brackets, not nested, without a
/// quantifier, and the only one: the text before it, its alternatives
/// (one if it has none) and the text after it.
fn one_group(body: &str) -> Option<(&str, Vec<&str>, &str)> {
    let b = body.as_bytes();
    let (mut i, mut open) = (0, None);
    while i < b.len() {
        match b[i] {
            b'\\' => i += 1,
            b'[' => {
                i += 1;
                if b.get(i) == Some(&b'^') {
                    i += 1;
                }
                while i < b.len() && b[i] != b']' {
                    if b[i] == b'\\' {
                        i += 1;
                    }
                    i += 1;
                }
            }
            b'(' if open.is_none() => open = Some(i),
            b'(' => return None,
            b')' => {
                let o = open?;
                let (pre, inner, post) = (&body[..o], &body[o + 1..i], &body[i + 1..]);
                // A quantifier on the group, or a second group.
                if post.starts_with(['*', '+', '?', '{']) || post.contains(['(', ')']) {
                    return None;
                }
                // `(?:...)` and `(?<name>...)`; any other `(?` is a
                // lookaround, which is refused before this.
                let inner = match inner.strip_prefix("?:") {
                    Some(r) => r,
                    None => match inner.strip_prefix("?<") {
                        Some(r) => {
                            let close = r.find('>')?;
                            let name = &r[..close];
                            if name.is_empty()
                                || !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
                            {
                                return None;
                            }
                            &r[close + 1..]
                        }
                        None if inner.starts_with('?') => return None,
                        None => inner,
                    },
                };
                return Some((pre, alternatives(inner)?, post));
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// The shape of a pattern, if it has one of [`Matcher`]'s simple ones.
fn simple(src: &str) -> Option<Matcher> {
    // An alternation at the top: `^a$|^b$`, each alternative as written.
    // Brackets or parentheses that do not close leave the shapes below to
    // refuse the pattern.
    if let Some(top) = alternatives(src).filter(|t| t.len() > 1) {
        return any_simple(top.into_iter().map(String::from));
    }
    // A `$` that ends the pattern is an anchor unless it is escaped (an odd
    // number of backslashes before it).
    let (start, body) = match src.strip_prefix('^') {
        Some(r) => (true, r),
        None => (false, src),
    };
    let (end, body) = match body.strip_suffix('$') {
        Some(b) if b.chars().rev().take_while(|&c| c == '\\').count() % 2 == 0 => (true, b),
        _ => (false, body),
    };
    // The empty pattern, `^`, `$`: every string; `^$`: the empty one.
    if body.is_empty() {
        return Some(match start && end {
            true => Matcher::Exact("".into()),
            false => Matcher::Always,
        });
    }
    // `^(a|b|c)$`, `^(?:a|b|c)$`.
    if start && end {
        let inner = body
            .strip_prefix("(?:")
            .or_else(|| body.strip_prefix('('))
            .and_then(|b| b.strip_suffix(')'));
        if let Some(inner) = inner.filter(|i| !i.contains(['(', ')'])) {
            let alts: Option<Vec<Box<str>>> = inner
                .split('|')
                .map(|a| literal_text(a).map(String::into_boxed_str))
                .collect();
            if let Some(alts) = alts {
                return Some(Matcher::OneOf(alts.into()));
            }
        }
    }
    // One group: `X(A|B)Y` matches where `XAY` or `XBY` does; a group
    // without alternatives is its contents (`^(.*)$`). A `(` that opens no
    // such group (one in a class, `[\(]`, or a group the shapes do not
    // take) leaves the shapes below to decide, as before groups were
    // spelled out: a class run with a parenthesis in its class is one.
    if let Some((pre, alts, post)) = one_group(body) {
        let (a, z) = (if start { "^" } else { "" }, if end { "$" } else { "" });
        return any_simple(
            alts.into_iter()
                .map(|alt| format!("{a}{pre}{alt}{post}{z}")),
        );
    }
    // `a.*b`.
    if !start && !end {
        if let Some((a, b)) = body.split_once(".*") {
            if let (Some(a), Some(b)) = (literal_text(a), literal_text(b)) {
                return Some(Matcher::Gap(a.into(), b.into()));
            }
        }
    }
    // One atom repeated: `[c]+`, `[c]*`, `\d+`, `.*`.
    if let Some((a, rest)) = atom(body) {
        let min = match rest {
            "+" => Some(1),
            "*" => Some(0),
            _ => None,
        };
        if let Some(min) = min {
            let class = as_class(&a);
            let first = || Box::from([Unit::Class(class)]);
            return Some(match (start, end, min) {
                (true, true, _) => Matcher::Run {
                    class,
                    min,
                    start: true,
                },
                // A run that may be empty, not anchored at both ends.
                (_, _, 0) => Matcher::Always,
                // `[c]+$`: the last character in the class.
                (false, true, _) => Matcher::Run {
                    class,
                    min,
                    start: false,
                },
                // `^[c]+`: the first; `[c]+`: any.
                (start, _, _) => Matcher::Fixed {
                    atoms: first(),
                    start,
                    end: false,
                },
            });
        }
    }
    // `[a]+c[b]+`.
    if !start && !end {
        let pair = atom(body).and_then(|(a, r)| {
            let (c, r) = atom(r.strip_prefix('+')?)?;
            let (b, r) = atom(r)?;
            match (c, r) {
                (Unit::Char(c), "+") => Some(Matcher::Pair {
                    a: as_class(&a),
                    c,
                    b: as_class(&b),
                }),
                _ => None,
            }
        });
        if pair.is_some() {
            return pair;
        }
    }
    // A fixed run of atoms, perhaps then a run of a class.
    let mut atoms = Vec::new();
    let mut rest = body;
    while !rest.is_empty() {
        let (a, r) = atom(rest)?;
        if !atoms.is_empty() && start && (r == "*" || r == "+") {
            let min = usize::from(r == "+");
            return Some(match end {
                true => Matcher::FixedRun {
                    atoms: atoms.into(),
                    class: as_class(&a),
                    min,
                },
                // `^atoms[c]*` is `^atoms`, `^atoms[c]+` is `^atoms[c]`.
                false => {
                    if min == 1 {
                        atoms.push(Unit::Class(as_class(&a)));
                    }
                    Matcher::Fixed {
                        atoms: atoms.into(),
                        start,
                        end,
                    }
                }
            });
        }
        let (n, r) = count(r)?;
        for _ in 0..n {
            atoms.push(a.clone());
        }
        rest = r;
    }
    // Literal characters only: string operations.
    if atoms.iter().all(|a| matches!(a, Unit::Char(_))) {
        let lit: Box<str> = atoms
            .iter()
            .map(|a| match a {
                Unit::Char(c) => *c,
                Unit::Class(_) => unreachable!("checked above"),
            })
            .collect::<String>()
            .into();
        return Some(match (start, end) {
            (true, true) => Matcher::Exact(lit),
            (true, false) => Matcher::Prefix(lit),
            (false, true) => Matcher::Suffix(lit),
            (false, false) => Matcher::Contains(lit),
        });
    }
    Some(Matcher::Fixed {
        atoms: atoms.into(),
        start,
        end,
    })
}

/// Whether `atoms` match the characters at the start of `s`.
#[inline]
fn fixed_at(atoms: &[Unit], s: &str) -> bool {
    let mut it = s.chars();
    atoms.iter().all(|a| it.next().is_some_and(|c| a.has(c)))
}

/// ECMA-262's line terminators.
fn line_terminator(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

impl Matcher {
    fn is_match(&self, s: &str) -> bool {
        match self {
            Matcher::Exact(l) => s == &**l,
            Matcher::Prefix(l) => s.starts_with(&**l),
            Matcher::Suffix(l) => s.ends_with(&**l),
            Matcher::Contains(l) => s.contains(&**l),
            Matcher::Fixed { atoms, start, end } => match (start, end) {
                (true, true) => {
                    let mut it = s.chars();
                    atoms.iter().all(|a| it.next().is_some_and(|c| a.has(c))) && it.next().is_none()
                }
                (true, false) => fixed_at(atoms, s),
                (false, true) => {
                    let n = atoms.len();
                    let mut it = s.char_indices().rev();
                    // The start of the last `n` characters.
                    match (0..n).map(|_| it.next()).last() {
                        Some(Some((i, _))) => fixed_at(atoms, &s[i..]),
                        Some(None) => false,
                        None => true,
                    }
                }
                (false, false) => s.char_indices().any(|(i, _)| fixed_at(atoms, &s[i..])),
            },
            Matcher::OneOf(alts) => alts.iter().any(|a| **a == *s),
            Matcher::Run { class, min, start } => {
                if *start {
                    let mut n = 0;
                    for c in s.chars() {
                        if !class.has(c) {
                            return false;
                        }
                        n += 1;
                    }
                    n >= *min
                } else {
                    s.chars().next_back().is_some_and(|c| class.has(c))
                }
            }
            Matcher::FixedRun { atoms, class, min } => {
                let mut it = s.chars();
                if !atoms.iter().all(|a| it.next().is_some_and(|c| a.has(c))) {
                    return false;
                }
                let mut n = 0;
                for c in it {
                    if !class.has(c) {
                        return false;
                    }
                    n += 1;
                }
                n >= *min
            }
            // `c` is ASCII, so every place it is found at is a character
            // boundary.
            Matcher::Pair { a, c, b } => s.match_indices(*c).any(|(i, _)| {
                s[..i].chars().next_back().is_some_and(|p| a.has(p))
                    && s[i + 1..].chars().next().is_some_and(|n| b.has(n))
            }),
            Matcher::Gap(a, b) => s.split(line_terminator).any(|line| {
                line.find(&**a)
                    .is_some_and(|i| line[i + a.len()..].contains(&**b))
            }),
            Matcher::Always => true,
            Matcher::Any(ms) => ms.iter().any(|m| m.is_match(s)),
            Matcher::Regex(r) => r.is_match(s),
        }
    }
}

/// es-regex's limits for `pattern`: its defaults, but for the budget of
/// the DFA it builds when the pattern is compiled, which grows with a
/// pattern longer than the default budget is for. The default is 2,048
/// states and 128 bytes of tables for each; a pattern of more bytes than
/// that may have a state, and those 128 bytes, for each of its bytes.
///
/// A long alternation of literals needs about a state for each of its
/// characters. Over the budget it is matched by the NFA simulation, whose
/// time on a string grows with the pattern, so the fixed budget left the
/// longest patterns with the slowest matcher. A budget that follows the
/// pattern's length keeps the automaton, and the work of building it,
/// proportional to the schema's own size.
fn limits(pattern: &str) -> es_regex::Options {
    let mut limits = es_regex::Options::default();
    let len = u32::try_from(pattern.len()).unwrap_or(u32::MAX);
    let per_state = limits.max_dfa_bytes / limits.max_dfa_states.max(1);
    limits.max_dfa_states = limits.max_dfa_states.max(len);
    limits.max_dfa_bytes = limits.max_dfa_bytes.max(len.saturating_mul(per_state));
    limits
}

impl Pattern {
    /// Compiles an ECMA-262 pattern, read with the `u` flag. es-regex
    /// decides whether the pattern is accepted; one of a simple shape is
    /// then matched by string operations.
    pub fn compile(ecma_source: &str) -> Result<Pattern, Unsupported> {
        count_compile();
        let regex = es_regex::Regex::with_options(ecma_source, &limits(ecma_source))
            .map_err(|e| Unsupported(e.to_string()))?;
        Ok(Pattern(match simple(ecma_source) {
            Some(m) => m,
            None => Matcher::Regex(Box::new(regex)),
        }))
    }

    /// Whether the pattern matches anywhere in `s` (unanchored).
    pub fn is_match(&self, s: &str) -> bool {
        self.0.is_match(s)
    }
}

/// A compile is counted in the tests alone (below).
#[cfg(not(test))]
fn count_compile() {}

// The test-only items sit here, at the end with the tests, so that
// `tools/sloc.sh`, which stops at a file's first `#[cfg(test)]`, counts
// the code above.
#[cfg(test)]
thread_local! {
    /// How many patterns this thread has compiled ([`Pattern::compile`]),
    /// for the tests that count a schema's compiles.
    pub(crate) static COMPILES: core::cell::Cell<usize> = const { core::cell::Cell::new(0) };
}

/// Counts a compile on this thread ([`COMPILES`]).
#[cfg(test)]
fn count_compile() {
    COMPILES.with(|n| n.set(n.get() + 1));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(p: &str, s: &str) -> bool {
        Pattern::compile(p).unwrap().is_match(s)
    }

    /// Every shape decided without the engine decides as the engine does.
    #[test]
    fn simple_shapes_agree_with_the_engine() {
        let engine = |p: &str, s: &str| {
            es_regex::Regex::new(p)
                .unwrap_or_else(|e| panic!("{p:?}: {e}"))
                .is_match(s)
        };
        let recognised = [
            // Literals, anchored or not.
            "^x-",
            "^/",
            "^abc$",
            "^a\\$",
            "^a\\.b$",
            "^a b",
            "^ab\\/c",
            "abc",
            "c$",
            "^a\\\\$",
            // Fixed runs with classes.
            "^[Bb][Ee][Aa][Rr][Ee][Rr]$",
            "A[0-9]{2}Z",
            "^\\d",
            "\\d{3}$",
            "^[^a-z]{2}",
            "^[a\\-z]$",
            "^[\\w.]{2}$",
            // Alternatives.
            "^(schemas|responses|links)$",
            "^(?:a|bc)$",
            // Runs of one class.
            "^[a-zA-Z0-9._-]+$",
            "^[a-z]*$",
            "[^/#?]+$",
            "^\\d+$",
            "^[^\\]]+$",
            // A gap on one line.
            "f.*o",
            "f.*a",
            "ab.*\\.c",
            // Every string, or none but the empty one.
            "",
            "^",
            "$",
            "^$",
            ".*",
            "^.*",
            ".*$",
            "[a-z]*$",
            "^a*",
            // `.` and its runs, which stop at line terminators.
            "^.*$",
            "^.+$",
            "^(.*)$",
            "^(?<all>.+)$",
            ".+",
            "^.+",
            ".+$",
            "^a.b",
            "^.{2}$",
            "^[a-z]+",
            "\\d+",
            // `\s` and the negated escapes.
            "^[^+#$\\s.]+$",
            "^\\s*$",
            "^\\S+$",
            "^[\\s,]+$",
            "\\s",
            "^\\D",
            "\\W$",
            "^\\s$",
            "^[\\s]$",
            // A class run, a character, a class run.
            "[^/]+/.+",
            "[a-z]+-\\d+",
            // A fixed run, then a run of a class.
            "^[A-Za-z_][A-Za-z0-9_]*$",
            "^[_a-zA-Z]{1}[_a-zA-Z0-9.-]*$",
            "^[a-z]\\w+$",
            "^x-[a-z]*",
            "^x-[a-z]+",
            "^(?<name>[a-zA-Z_]\\w*)$",
            // Alternations at the top, and one group spelled out.
            "^mqtt:connect$|^mqtt:subscribe$",
            "^[Ee][Ss]5|[Ee][Ss]6|[Ee][Ss]7$",
            "a|",
            "a|b",
            "^\\d{4}-(0[1-9]|1[0-2])-01$",
            "^(createoptions|createOptions)[0-9]*$",
            "^(a|)$",
            "^(a|b)c$",
            "x(?:a|b)",
            // A parenthesis in a class opens no group: still a class run
            // (master decided these without the engine).
            "^[a-z\\(\\)]+$",
            "^[0-9\\(, \\)]*$",
            "[\\(]+$",
            "^[\\(\\)][a-z]*$",
        ];
        let strings = [
            "",
            "a",
            "f",
            "fo",
            "foo",
            "of",
            "f\no",
            "f\u{2028}o",
            "f\ro",
            "fxo",
            "f\u{e9}o",
            "x-a",
            "x",
            "/p",
            "abc",
            "abcd",
            "xabc",
            "a$",
            "a$b",
            "a.b",
            "axb",
            "a b",
            "ab/c",
            "a\\",
            "c",
            "bearer",
            "BeArEr",
            "BEARER",
            "bearers",
            "bearer\n",
            "A12Z",
            "xA12Zx",
            "A1Z",
            "A123Z",
            "a12z",
            "7",
            "x7",
            "123",
            "12",
            "x123",
            "ab",
            "AB",
            "a-",
            "-",
            "z",
            "a.",
            "_.",
            "schemas",
            "responses",
            "links",
            "schemas2",
            "a",
            "bc",
            "abc_def.1-2",
            "abc def",
            "\u{e9}",
            "ab/",
            "ab?",
            "a#",
            "#",
            "/",
            "\u{65e5}\u{672c}",
            "3.1.0",
            "\r",
            "aaa",
            "]",
            "a]",
            "ab.c",
            "abx.c",
            "ab\n.c",
            "\u{1F600}",
            "a\u{1F600}",
            "\u{1F600}\u{1F600}",
            "x-",
            "x-ab",
            "x-A",
            "x-a1",
            " ",
            "\u{a0}",
            "\u{feff}",
            "\u{3000}x",
            "\u{2028}",
            "a\u{2029}",
            "\n",
            "a\nb",
            "a/b",
            "/b",
            "a//b",
            "a/\n",
            "a/\u{2028}",
            "\n/b",
            "\u{e9}/\u{e9}",
            "ab-12",
            "-1",
            "a-1x",
            "mqtt:connect",
            "mqtt:subscribe",
            "mqtt:publish",
            "Es5",
            "xeS6x",
            "es7",
            "es7 ",
            "2024-01-01",
            "2024-13-01",
            "2024-10-01",
            "2024-00-01",
            "2024-12-011",
            "createoptions12",
            "createOptions",
            "createoptionsx",
            "_a.b-c",
            "1a",
            "a,b",
            " , ",
            "\t",
            "a+b",
            "ac",
            "bc",
            "xa",
            "xb",
            "a b\u{a0}",
            "f(a)",
            "(1, 2)",
            "()",
            "(x",
            "a(",
        ];
        for p in recognised {
            let m = simple(p);
            assert!(m.is_some(), "{p} is not recognised");
            let m = m.unwrap();
            for s in strings {
                assert_eq!(m.is_match(s), engine(p, s), "{p} on {s:?}");
            }
        }
        for p in [
            "^a{2,3}$",
            "[]",
            "[^]",
            "f.*o.*x",
            "^[!-\\]]$",
            "^(a|(b))$",
            "^(a)(b)$",
            "^(a|b)+$",
            "^(?:\\w*:)?\\w+$",
            "(?=a)",
            "\\bx",
            "x?",
            "^[\\S]$",
            "[a-z]+$x",
        ] {
            assert!(simple(p).is_none(), "{p} should go to the engine");
            assert!(
                matches!(Pattern::compile(p), Ok(Pattern(Matcher::Regex(_)))),
                "{p}"
            );
        }
    }

    #[test]
    fn basics() {
        assert!(m("^a*$", "aaa"));
        assert!(!m("^a*$", "aab"));
        assert!(m("a{2}", "xaa"));
        assert!(m("^\\d+$", "123"));
        assert!(!m("^\\d+$", "\u{0660}"));
        assert!(m("^\\s$", "\u{00a0}"));
        assert!(m("^\\S$", "a"));
        assert!(!m("^.$", "\u{2028}"));
        assert!(m("^.$", "\u{1F432}"));
        assert!(m("^\\cJ$", "\n"));
        assert!(m("^\\uD83D\\uDE00$", "\u{1F600}"));
        assert!(m("^[\\s]$", "\u{feff}"));
        assert!(m("^[^\\S]$", " "));
        assert!(m("^[a-c-]+$", "a-c"));
        assert!(m("^[\\w-]+$", "a-b"));
        assert!(!m("[]", "a"));
        assert!(m("^[^]$", "\n"));
        assert!(m("^\\/$", "/"));
        assert!(m("^(?<x>a)$", "a"));
    }

    /// What ECMA-262's `u` mode has and the translation to another engine
    /// had to refuse.
    #[test]
    fn unicode_mode_in_full() {
        // Unicode property escapes (the suite's two, and a script).
        assert!(m("^\\p{Letter}+$", "\u{e9}lan") && !m("^\\p{Letter}+$", "a1"));
        assert!(m("^\\p{digit}+$", "\u{0664}\u{0662}") && !m("^\\p{digit}+$", "4a"));
        assert!(m("\\p{Script=Greek}", "abc \u{3b2}") && !m("\\P{L}", "abc"));
        // Lookahead and lookbehind.
        assert!(m("^(?!x-)[a-z-]+$", "y-a") && !m("^(?!x-)[a-z-]+$", "x-a"));
        assert!(m("(?<=\\$)\\d+", "cost $42") && !m("(?<=\\$)\\d+", "cost 42"));
        assert!(m("^(?=.*\\d)(?=.*[a-z]).{4,}$", "ab12") && !m("^(?=.*\\d).{4,}$", "abcd"));
        // Backreferences in the bounded class.
        assert!(m("^(['\"])[a-z]*\\1$", "'abc'") && !m("^(['\"])[a-z]*\\1$", "'abc\""));
        assert!(m("^(?<q>a|b)-\\k<q>$", "b-b") && !m("^(?<q>a|b)-\\k<q>$", "a-b"));
        // Modifiers (ES2025).
        assert!(m("^(?i:yes|no)$", "YES") && !m("^(?i:yes)x$", "yesX"));
        // A lone surrogate escape is valid and matches no Rust string.
        assert!(!m("\\uD800", "a") && !m("^[\\uD800]$", "\u{FFFD}"));
        assert!(m("^[\\uD800a]$", "a"));
    }

    /// Refused with es-regex's reason, the shapes above included: syntax
    /// that is not `u` mode's, a backreference outside the bounded class,
    /// a limit.
    #[test]
    fn refuses() {
        let why = |p: &str| Pattern::compile(p).err().map(|e| e.to_string());
        // Annex B: valid only without the `u` flag.
        for p in [
            "a{", "a}", "a]", "^\\p$", "a\\-b", "^a\\-b", "\\_", "[\\d-z]", "\\1", "(?=a)*",
        ] {
            let e = why(p).unwrap_or_else(|| panic!("{p:?} compiled"));
            assert!(e.contains("pattern bytes"), "{p:?}: {e}");
        }
        // Not ECMA-262 at all.
        for p in ["(", "a**", "[b-a]", "(?i)a", "(?<n>a)(?<n>b)", "\\p{Nope}"] {
            assert!(why(p).is_some(), "{p:?} compiled");
        }
        // Patterns of a simple shape's spelling that `u` mode refuses are
        // refused before the shapes are tried.
        for p in ["^[\\d-z]+$", "^(?<1a>x)$"] {
            assert!(simple(p).is_some(), "{p:?}");
            assert!(why(p).is_some(), "{p:?} compiled");
        }
        // A valid backreference that no bounded matcher follows.
        let e = why("(a*)\\1").unwrap();
        assert!(e.contains("infinitely many strings"), "{e}");
        // A limit: the expanded size.
        let e = why("(?:a{1000}){1000}").unwrap();
        assert!(e.contains("max_expanded_size"), "{e}");
    }

    /// A pattern longer than es-regex's default DFA budget is for gets a
    /// budget of its own length, and so a DFA where the default leaves the
    /// NFA simulation.
    #[test]
    fn long_patterns_get_a_dfa() {
        // 3,375 words of a class and four characters, sharing prefixes: a
        // state for each prefix, 3,600 and more.
        let words: Vec<String> = (0..3375)
            .map(|i| format!("[Kk]{:x}{:x}{:x}x", i / 225, i / 15 % 15, i % 15))
            .collect();
        let p = format!("^(?:{})$", words.join("|"));
        let by_default = format!("{:?}", es_regex::Regex::new(&p).unwrap());
        assert!(by_default.contains("L3, L1 refused"), "{by_default}");
        let ours = Pattern::compile(&p).unwrap();
        assert!(format!("{ours:?}").contains("matcher: L1, "), "{ours:?}");
        assert!(ours.is_match("k000x") && ours.is_match("Keeex"));
        assert!(!ours.is_match("kfffx") && !ours.is_match("k000") && !ours.is_match("xk001x"));
        // A short pattern keeps the default budget.
        let l = limits("^a+$");
        let d = es_regex::Options::default();
        assert_eq!(
            (l.max_dfa_states, l.max_dfa_bytes),
            (d.max_dfa_states, d.max_dfa_bytes)
        );
        assert_eq!(limits(&p).max_dfa_states, u32::try_from(p.len()).unwrap());
    }
}

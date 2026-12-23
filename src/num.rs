//! Numbers as JSON Schema sees them: mathematical values, whatever their
//! spelling. `1`, `1.0` and `1e0` are the same number; a number is an
//! integer when its fractional part is zero; `0.1000000000000000000001` is
//! above `0.1`, and `1e-400` is not an integer.
//!
//! smalti-json (from its round 182) gives a number in one of three forms,
//! which [`Num`] mirrors, and each is exact:
//! - an **integer** (`as_i64`/`as_u64`, or `as_i128` for a wider one);
//! - a number known by its **literal** (`as_number_text`): a raw number
//!   (an integer wider than 64 bits, a float past `f64`'s range); a float
//!   of sixteen significant digits or more, or whose `f64` is subnormal or
//!   zero though its value is not, or whose explicit exponent is 65,536 or
//!   more; or any number of a document parsed with `keep_number_text`;
//! - any **other float**, known by its correctly rounded `f64` alone: a
//!   decimal of at most fifteen significant digits whose `f64` is normal,
//!   or zero. Its value is its `f64`'s shortest spelling (below).
//!
//! **Short decimals.** A decimal `D` of at most 15 significant digits whose
//! correctly rounded `f64` `x` is normal is `x`'s shortest spelling `S`
//! (the shortest decimal that reads as `x`, which Rust's float formatting
//! writes). `S` reads as `x` and is shortest, so it has at most as many
//! significant digits as `D`, at most 15. And two distinct decimals of at
//! most 15 significant digits never read as one normal `f64`: they are at
//! least `10^(e-14)` apart near `10^e`, more than `10^-15` of their
//! magnitude, while every real that reads as `x` lies within one `f64`
//! step of every other, and a step is at most `2^-52` (about
//! `2.2 * 10^-16`) of `x`. So `D` and `S`, both reading as `x`, are one
//! decimal. A zero literal is zero, as is its `f64`'s spelling. (15 is
//! `floor(52 log10 2)`; sixteen-digit decimals can share an `f64`.)
//!
//! **Deciding.** smalti-json rounds a literal to the nearest `f64` (ties to
//! even), and rounding is monotone: `x <= y` gives `f64(x) <= f64(y)`. So
//! numbers whose floats differ are ordered by them, and only ties, integral
//! floats (`type: integer`) and `multipleOf` need the exact values: a
//! literal's, an integer's, or a float's shortest spelling. Two numbers
//! that are each exactly their `f64`'s value or shortest spelling, with one
//! `f64`, are one number; the rest is decimal arithmetic ([`Decimal`]).
//! Every decision is exact, on a document parsed with smalti-json's
//! defaults.

use core::cmp::Ordering;
use std::borrow::Cow;
use std::iter::repeat_n;

use smalti_json::Value;

/// 2^53: below it in magnitude every integer is an `f64`.
const TWO_53: f64 = 9007199254740992.0;

/// A number from a document, in the form smalti-json gives it.
#[derive(Clone, Debug)]
pub enum Num<'a> {
    /// An integer that fits 128 bits (64-bit integers, and raw integers
    /// that `as_i128` reads).
    Int(i128),
    /// A float known by its correctly rounded `f64` alone: a decimal of at
    /// most 15 significant digits whose `f64` is normal, or zero, so
    /// exactly its `f64`'s shortest spelling (module documentation).
    Float(f64),
    /// A number known by its literal, with the literal's correctly rounded
    /// `f64` (infinite past `f64`'s range).
    Lit(f64, Cow<'a, str>),
}

impl<'a> Num<'a> {
    /// The number `v` holds, if it is a number.
    pub fn of(v: Value<'a>) -> Option<Num<'a>> {
        if let Some(i) = v.as_i64() {
            return Some(Num::Int(i as i128));
        }
        if let Some(u) = v.as_u64() {
            return Some(Num::Int(u as i128));
        }
        if !v.is_number() {
            return None;
        }
        if let Some(text) = v.as_number_text() {
            if let Some(i) = v.as_i128() {
                return Some(Num::Int(i));
            }
            return Some(Num::Lit(literal_f64(v, text)?, Cow::Borrowed(text)));
        }
        v.as_f64().map(Num::Float)
    }

    /// An owned copy, for a schema keyword's value.
    pub fn into_owned(self) -> Num<'static> {
        match self {
            Num::Int(i) => Num::Int(i),
            Num::Float(f) => Num::Float(f),
            Num::Lit(f, t) => Num::Lit(f, Cow::Owned(t.into_owned())),
        }
    }

    /// The correctly rounded `f64` of the number.
    #[inline]
    pub(crate) fn approx(&self) -> f64 {
        match self {
            Num::Int(i) => *i as f64,
            Num::Float(f) | Num::Lit(f, _) => *f,
        }
    }

    /// The number is exactly its `f64`'s value or shortest spelling, so
    /// that two such numbers with one `f64` are one number: an integer
    /// below 2^53 (its `f64` is itself), a float without its literal, or a
    /// short literal (both their `f64`'s shortest spelling, module
    /// documentation). An integer `i` below 2^53 and a short decimal `S`
    /// with one `f64` are equal: if `i` has at most 15 significant digits,
    /// both are short decimals reading as that `f64`; otherwise `|i| >=
    /// 10^15`, so `S`, within half a step (at most 1/2) of it, is at least
    /// 10^15 in magnitude, an integer (15 significant digits at most), and
    /// below 2^53 two integers are two `f64`s.
    #[inline]
    pub(crate) fn spelled_by_f64(&self) -> bool {
        match self {
            Num::Int(i) => (*i as f64).abs() < TWO_53,
            Num::Float(_) => true,
            Num::Lit(f, t) => short_literal(t, *f),
        }
    }

    /// True if the value is an integer (`1.0` and `1e400` are, `1e-400`
    /// is not).
    pub fn is_integer(&self) -> bool {
        match self {
            Num::Int(_) => true,
            // Its value `S`, the f64's shortest spelling, is an integer
            // exactly when the f64 is. An integer `S` below 2^53 is an f64,
            // so the f64 is `S`; from 2^53 (above 10^15) a decimal of at
            // most 15 significant digits is an integer, as every f64 is. A
            // non-integer `S` has a fraction digit, so it is below 10^14,
            // and it is at least 10^-15 of its magnitude from every integer
            // (or nonzero, with a normal f64, below 1), farther than the
            // half step (at most 2^-53 of it) to its f64.
            Num::Float(f) => f.fract() == 0.0,
            // A non-integral f64 is below 2^52 in magnitude, where every
            // integer is an f64, so the number it rounds is no integer.
            Num::Lit(f, _) if f.is_finite() && f.fract() != 0.0 => false,
            Num::Lit(_, t) => literal_is_integer(t),
        }
    }

    /// The exact decimal: an integer's, a literal's, or a float's shortest
    /// spelling.
    pub fn to_decimal(&self) -> Decimal {
        match self {
            Num::Int(i) => Decimal::parse(&i.to_string()).expect("integer text"),
            Num::Float(f) => Decimal::of_f64(*f),
            Num::Lit(_, t) => Decimal::parse(t).unwrap_or_else(Decimal::zero),
        }
    }

    /// The value as a `u64` if it is a non-negative integer, saturating at
    /// `u64::MAX`; for keywords such as `maxLength` (`2.0` is allowed).
    pub fn as_count(&self) -> Option<u64> {
        if !self.is_integer() {
            return None;
        }
        match self {
            Num::Int(i) => (*i >= 0).then(|| u64::try_from(*i).unwrap_or(u64::MAX)),
            // An integral float's or literal's f64 is the integer below
            // 2^53; past it, the count is beyond any length (`as`
            // saturates past 2^64).
            Num::Float(f) | Num::Lit(f, _) => (*f >= 0.0).then_some(*f as u64),
        }
    }
}

/// Exact comparison of two numbers (module documentation).
pub fn cmp(a: &Num<'_>, b: &Num<'_>) -> Ordering {
    if let (Num::Int(x), Num::Int(y)) = (a, b) {
        return x.cmp(y);
    }
    match a.approx().partial_cmp(&b.approx()) {
        Some(Ordering::Less) => Ordering::Less,
        Some(Ordering::Greater) => Ordering::Greater,
        _ => cmp_tied(a, b),
    }
}

/// [`cmp`] when the floats are equal.
#[cold]
fn cmp_tied(a: &Num<'_>, b: &Num<'_>) -> Ordering {
    // Two numbers the f64 spells exactly, with one f64: one number.
    if a.spelled_by_f64() && b.spelled_by_f64() {
        return Ordering::Equal;
    }
    a.to_decimal().cmp(&b.to_decimal())
}

/// True if `a` is an integer multiple of `d` (`d` > 0), exactly.
pub fn is_multiple_of(a: &Num<'_>, d: &Num<'_>) -> bool {
    if let (Num::Int(x), Num::Int(y)) = (a, d) {
        return *y != 0 && x % y == 0;
    }
    a.to_decimal().is_multiple_of(&d.to_decimal())
}

/// A kept literal's correctly rounded `f64`: smalti-json's, unless the
/// literal's exponent is past the reader's cut ([`long_exponent`]). Cold
/// and out of line, so that neither the number checks `Num::of` is inlined
/// into nor the code laid out after them move: either way the A53's
/// every-error path ran slower (`METRICS.md`, round 10).
#[cold]
#[inline(never)]
fn literal_f64(v: Value<'_>, text: &str) -> Option<f64> {
    if long_exponent(text) {
        return Some(Decimal::parse(text)?.to_f64());
    }
    v.as_f64().or_else(|| text.parse().ok())
}

/// The literal's explicit exponent is 65,536 or more. smalti-json's reader
/// (as core's `str::parse`) stops reading such an exponent, so that a
/// literal whose leading zeros bring it back into range has an `f64` that
/// is not its value (`0.`, 65,535 zeros and `1e655360` is 10^589824 and
/// reads as 1.0: smalti-json's docs/CONFORMANCE.md, and its round 182,
/// which keeps such a literal). Its `f64` is taken from its exact decimal
/// instead ([`Decimal::to_f64`]).
fn long_exponent(text: &str) -> bool {
    let b = text.as_bytes();
    let mut i = b.len();
    while i > 0 && b[i - 1].is_ascii_digit() {
        i -= 1;
    }
    let digits = &b[i..];
    if i > 0 && matches!(b[i - 1], b'+' | b'-') {
        i -= 1;
    }
    if i == 0 || !matches!(b[i - 1], b'e' | b'E') {
        return false;
    }
    let e = digits.iter().fold(0u32, |e, &c| {
        e.saturating_mul(10).saturating_add(u32::from(c - b'0'))
    });
    e >= 65_536
}

/// A literal of at most 15 significant digits whose `f64` is normal, or
/// whose value is zero: its `f64`'s shortest spelling is its exact value
/// (module documentation).
pub(crate) fn short_literal(text: &str, f: f64) -> bool {
    let (mut sig, mut started, mut zeros, mut nonzero) = (0u32, false, 0u32, false);
    for &c in text.as_bytes() {
        match c {
            b'0' if started => zeros += 1,
            b'1'..=b'9' => {
                sig += zeros + 1;
                zeros = 0;
                started = true;
                nonzero = true;
            }
            b'e' | b'E' => break,
            _ => {}
        }
    }
    if !nonzero {
        return true;
    }
    sig <= 15 && f.is_normal()
}

/// Whether a JSON number literal is an integer, without allocating: its
/// significant digits after the point, less its exponent, are none.
pub(crate) fn literal_is_integer(text: &str) -> bool {
    let b = text.as_bytes();
    let mut i = usize::from(b.first() == Some(&b'-'));
    // Digits after the point up to the last non-zero digit.
    let (mut frac, mut seen_point, mut pending, mut nonzero) = (0i64, false, 0i64, false);
    while i < b.len() && !matches!(b[i], b'e' | b'E') {
        match b[i] {
            b'.' => seen_point = true,
            b'0' => {
                if seen_point {
                    pending += 1;
                }
            }
            _ => {
                nonzero = true;
                if seen_point {
                    frac += pending + 1;
                    pending = 0;
                }
            }
        }
        i += 1;
    }
    if !nonzero {
        return true;
    }
    let mut exp: i64 = 0;
    if i < b.len() {
        i += 1;
        let neg = b.get(i) == Some(&b'-');
        if matches!(b.get(i), Some(b'-' | b'+')) {
            i += 1;
        }
        for &c in &b[i..] {
            exp = exp
                .saturating_mul(10)
                .saturating_add(i64::from(c - b'0'))
                .min(1 << 60);
        }
        if neg {
            exp = -exp;
        }
    }
    // With trailing zeros of the integer part ignored, the literal is an
    // integer when the exponent covers every significant fraction digit;
    // a negative exponent needs that many trailing zeros before the point.
    if exp >= 0 {
        return frac <= exp;
    }
    if frac > 0 {
        return false;
    }
    trailing_int_zeros(b) >= -exp
}

/// Trailing zeros of a literal's integer part (before the point or the
/// exponent), when its fraction is all zeros.
fn trailing_int_zeros(b: &[u8]) -> i64 {
    let start = usize::from(b.first() == Some(&b'-'));
    let end = b[start..]
        .iter()
        .position(|&c| matches!(c, b'.' | b'e' | b'E'))
        .map_or(b.len(), |p| start + p);
    b[start..end]
        .iter()
        .rev()
        .take_while(|&&c| c == b'0')
        .count() as i64
}

/// An exact decimal: `digits` x 10^`exp`, with no leading or trailing zero
/// digits (zero has no digits and is never negative). Normalised, so two
/// equal values have equal fields.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decimal {
    neg: bool,
    digits: Vec<u8>,
    exp: i128,
}

/// Exponents are clamped to this magnitude (10^36), so that adding digit
/// counts never overflows: a literal whose exponent has more than 36 digits
/// is read as if it were 10^36 (the one known limit on exact numbers;
/// `PLAN.md`, stage 1).
const EXP_CLAMP: i128 = 1_000_000_000_000_000_000_000_000_000_000_000_000;

impl Decimal {
    /// Zero.
    pub fn zero() -> Decimal {
        Decimal {
            neg: false,
            digits: Vec::new(),
            exp: 0,
        }
    }

    /// Parses JSON number text (RFC 8259's grammar; `None` otherwise).
    pub fn parse(text: &str) -> Option<Decimal> {
        let b = text.as_bytes();
        let mut i = 0;
        let neg = b.first() == Some(&b'-');
        if neg {
            i += 1;
        }
        let mut digits = Vec::new();
        let start = i;
        while i < b.len() && b[i].is_ascii_digit() {
            digits.push(b[i] - b'0');
            i += 1;
        }
        if i == start || (b[start] == b'0' && i - start > 1) {
            return None;
        }
        let mut exp: i128 = 0;
        if i < b.len() && b[i] == b'.' {
            i += 1;
            let fs = i;
            while i < b.len() && b[i].is_ascii_digit() {
                digits.push(b[i] - b'0');
                exp -= 1;
                i += 1;
            }
            if i == fs {
                return None;
            }
        }
        if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
            i += 1;
            let mut eneg = false;
            if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
                eneg = b[i] == b'-';
                i += 1;
            }
            let es = i;
            let mut e: i128 = 0;
            while i < b.len() && b[i].is_ascii_digit() {
                e = (e * 10 + i128::from(b[i] - b'0')).min(EXP_CLAMP);
                i += 1;
            }
            if i == es {
                return None;
            }
            exp = (exp + if eneg { -e } else { e }).clamp(-EXP_CLAMP, EXP_CLAMP);
        }
        if i != b.len() {
            return None;
        }
        Some(Decimal::normalise(neg, digits, exp))
    }

    fn normalise(neg: bool, mut digits: Vec<u8>, mut exp: i128) -> Decimal {
        let lead = digits.iter().take_while(|&&d| d == 0).count();
        digits.drain(..lead);
        while digits.last() == Some(&0) {
            digits.pop();
            exp += 1;
        }
        if digits.is_empty() {
            return Decimal::zero();
        }
        Decimal {
            neg,
            digits,
            exp: exp.clamp(-EXP_CLAMP, EXP_CLAMP),
        }
    }

    /// The value's correctly rounded `f64` (infinite past `f64`'s range),
    /// read from its digits with an exponent small enough that no reader
    /// cuts it short ([`long_exponent`]). Cold, as its caller.
    #[cold]
    pub(crate) fn to_f64(&self) -> f64 {
        // The value lies in [10^(order - 1), 10^order).
        let order = self.digits.len() as i128 + self.exp;
        let mag = if self.digits.is_empty() || order < -400 {
            0.0
        } else if order > 400 {
            f64::INFINITY
        } else {
            let digits: String = self.digits.iter().map(|&d| char::from(b'0' + d)).collect();
            format!("0.{digits}e{order}")
                .parse()
                .expect("a decimal literal")
        };
        if self.neg {
            -mag
        } else {
            mag
        }
    }

    /// A finite float's shortest round-trip spelling: the exact value of a
    /// float known by its `f64` alone, a decimal of at most 15 significant
    /// digits (module documentation). It is not the `f64`'s binary value:
    /// `0.1` is `0.1`, and `1e23` is `10^23`, not the `f64`'s
    /// 99999999999999991611392.
    pub fn of_f64(f: f64) -> Decimal {
        // Rust writes the shortest decimal that reads back as `f`, as
        // `1.5e-7` / `1e23` / `-0e0`; the parser takes those (an exponent
        // without sign, a leading `-`).
        let text = format!("{f:e}");
        Decimal::parse(&text).expect("Rust's float text is a JSON number")
    }

    /// True if the value is an integer.
    pub fn is_integer(&self) -> bool {
        self.exp >= 0 || self.digits.is_empty()
    }

    /// The value as its sign, a mantissa and an exponent of ten, if the
    /// mantissa fits 128 bits (a prepared `multipleOf` divisor).
    pub(crate) fn small(&self) -> Option<(bool, u128, i128)> {
        let mut m: u128 = 0;
        for &d in &self.digits {
            m = m.checked_mul(10)?.checked_add(u128::from(d))?;
        }
        Some((self.neg, m, self.exp))
    }

    /// Position of the leading digit: the value's order of magnitude + 1.
    fn magnitude(&self) -> i128 {
        self.digits.len() as i128 + self.exp
    }

    fn cmp_abs(&self, other: &Decimal) -> Ordering {
        match (self.digits.is_empty(), other.digits.is_empty()) {
            (true, true) => return Ordering::Equal,
            (true, false) => return Ordering::Less,
            (false, true) => return Ordering::Greater,
            _ => {}
        }
        self.magnitude()
            .cmp(&other.magnitude())
            // Same leading position: normalised digit strings compare
            // lexicographically (a prefix is the smaller value).
            .then_with(|| self.digits.cmp(&other.digits))
    }

    /// True if `self` is an integer multiple of `d` (`d` non-zero).
    ///
    /// With self = m x 10^e and d = n x 10^f, that is: n x 10^(f-e) divides
    /// m, or, where e >= f, n divides m x 10^(e-f). In the first case it
    /// never does, as 10 does not divide m, whose last digit is not zero.
    /// In the second the digits of m and then e - f zeros are divided by n
    /// from the left, as by hand, keeping only the remainder. As many zeros
    /// as n has bits do: 10 to that power holds every factor 2 and 5 of n,
    /// and more zeros change nothing for its other factors. So the time is
    /// in proportion to m's digits, whatever the exponents: an instance may
    /// hold a number of any length.
    pub fn is_multiple_of(&self, d: &Decimal) -> bool {
        if self.digits.is_empty() {
            return true;
        }
        if d.digits.is_empty() || self.exp < d.exp {
            return false;
        }
        let n = Big::from_digits(&d.digits);
        let zeros = (self.exp - d.exp).min(n.0.len() as i128 * 32) as usize;
        let mut r = Big(Vec::new());
        for digit in self.digits.iter().copied().chain(repeat_n(0, zeros)) {
            r.mul_add_small(10, u32::from(digit));
            // Nine times at most, as `r` was less than `n`.
            while r.cmp(&n) != Ordering::Less {
                r.sub_assign(&n);
            }
        }
        r.is_zero()
    }
}

impl Ord for Decimal {
    fn cmp(&self, other: &Decimal) -> Ordering {
        match (self.neg, other.neg) {
            (false, true) => Ordering::Greater,
            (true, false) => Ordering::Less,
            (false, false) => self.cmp_abs(other),
            (true, true) => other.cmp_abs(self),
        }
    }
}

impl PartialOrd for Decimal {
    fn partial_cmp(&self, other: &Decimal) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl core::fmt::Display for Decimal {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        if self.digits.is_empty() {
            return f.write_str("0");
        }
        if self.neg {
            f.write_str("-")?;
        }
        for d in &self.digits {
            write!(f, "{d}")?;
        }
        if self.exp != 0 {
            write!(f, "e{}", self.exp)?;
        }
        Ok(())
    }
}

/// A minimal unsigned big integer (little-endian base-2^32 limbs, no
/// trailing zero limbs), enough for `multipleOf`.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Big(Vec<u32>);

impl Big {
    fn from_digits(digits: &[u8]) -> Big {
        let mut b = Big(Vec::new());
        for &d in digits {
            b.mul_add_small(10, d as u32);
        }
        b
    }

    fn is_zero(&self) -> bool {
        self.0.is_empty()
    }

    fn mul_add_small(&mut self, mul: u32, add: u32) {
        let mut carry = add as u64;
        for limb in &mut self.0 {
            let v = *limb as u64 * mul as u64 + carry;
            *limb = v as u32;
            carry = v >> 32;
        }
        if carry != 0 {
            self.0.push(carry as u32);
        }
    }

    fn cmp(&self, other: &Big) -> Ordering {
        self.0
            .len()
            .cmp(&other.0.len())
            .then_with(|| self.0.iter().rev().cmp(other.0.iter().rev()))
    }

    fn sub_assign(&mut self, other: &Big) {
        let mut borrow = 0i64;
        for i in 0..self.0.len() {
            let o = *other.0.get(i).unwrap_or(&0) as i64;
            let mut v = self.0[i] as i64 - o - borrow;
            borrow = 0;
            if v < 0 {
                v += 1 << 32;
                borrow = 1;
            }
            self.0[i] = v as u32;
        }
        while self.0.last() == Some(&0) {
            self.0.pop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(text: &str) -> Num<'static> {
        let doc = smalti_json::parse_str(text).unwrap();
        let v = Num::of(doc.root()).unwrap().into_owned();
        v
    }

    #[test]
    fn decimal_parse_normalises() {
        assert_eq!(
            Decimal::parse("1.50").unwrap(),
            Decimal::parse("15e-1").unwrap()
        );
        assert_eq!(Decimal::parse("-0.0").unwrap(), Decimal::zero());
        assert_eq!(Decimal::parse("100").unwrap().to_string(), "1e2");
        assert!(Decimal::parse("01").is_none());
        assert!(Decimal::parse("1.").is_none());
    }

    #[test]
    fn comparisons_are_exact() {
        assert_eq!(cmp(&n("1"), &n("1.0")), Ordering::Equal);
        assert_eq!(
            cmp(&n("9007199254740993"), &n("9007199254740992.0")),
            Ordering::Greater
        );
        // A float of sixteen significant digits or more keeps its literal
        // (smalti-json's round 182): 1.8446744073709552e19 is
        // 18446744073709552000, above 2^64, though its f64 is 2^64.
        assert_eq!(
            cmp(&n("18446744073709551616"), &n("1.8446744073709552e19")),
            Ordering::Less
        );
        assert_eq!(
            cmp(&n("18446744073709551616"), &n("1.8446744073709551616e19")),
            Ordering::Equal
        );
        assert_eq!(
            cmp(&n("1e400"), &n("1.7976931348623157e308")),
            Ordering::Greater
        );
        assert_eq!(cmp(&n("-1e400"), &n("-5")), Ordering::Less);
        assert_eq!(
            cmp(
                &n("123456789012345678901234567890123456789012"),
                &n("1.2345678901234568e41")
            ),
            Ordering::Less
        );
        assert_eq!(cmp(&n("0.1"), &n("0.1")), Ordering::Equal);
        assert_eq!(cmp(&n("-0.0"), &n("0")), Ordering::Equal);
    }

    #[test]
    fn integers() {
        assert!(n("1.0").is_integer());
        assert!(n("1e400").is_integer());
        assert!(!n("1.5").is_integer());
        assert!(n("123456789012345678901234567890123456789012").is_integer());
        // A float whose f64 is zero though it is not keeps its literal
        // (smalti-json's round 182): 1.5e-400 is no integer; 0e-400 is zero.
        assert!(!n("1.5e-400").is_integer());
        assert!(n("0e-400").is_integer());
    }

    #[test]
    fn multiples() {
        assert!(is_multiple_of(&n("0.0075"), &n("0.0001")));
        assert!(!is_multiple_of(&n("0.00751"), &n("0.0001")));
        assert!(is_multiple_of(&n("4.5"), &n("1.5")));
        assert!(!is_multiple_of(&n("35"), &n("1.5")));
        assert!(!is_multiple_of(&n("1e308"), &n("0.123456789")));
        assert!(is_multiple_of(&n("1e308"), &n("0.5")));
        assert!(is_multiple_of(&n("1e400"), &n("8")));
        assert!(!is_multiple_of(&n("1e400"), &n("3")));
        assert!(is_multiple_of(&n("12391239123"), &n("1e-8")));
        assert!(is_multiple_of(
            &n("123456789012345678901234567890"),
            &n("10")
        ));
        assert!(!is_multiple_of(
            &n("123456789012345678901234567891"),
            &n("10")
        ));
        assert!(is_multiple_of(&n("0"), &n("7")));
        // 1e-400 keeps its literal (smalti-json's round 182): not zero, and
        // no multiple of 1.
        assert!(!is_multiple_of(&n("1e-400"), &n("1")));
        assert!(is_multiple_of(&n("0e-400"), &n("1")));
    }

    /// Quotients known by how the numbers are made: n x k is a multiple of n,
    /// n x k + 1 of n only where n divides the power of ten beside it, and
    /// n x k at a lower power of ten than n's only where k makes up for it.
    #[test]
    fn multiples_by_construction() {
        // The digits of `a` x `b` + `add`, as by hand.
        fn product(a: &[u8], b: &[u8], add: u32) -> Vec<u8> {
            let mut out = vec![0u32; a.len() + b.len() + 1];
            for (i, x) in a.iter().rev().enumerate() {
                for (j, y) in b.iter().rev().enumerate() {
                    out[i + j] += u32::from(x * y);
                }
            }
            out[0] += add;
            for i in 0..out.len() - 1 {
                out[i + 1] += out[i] / 10;
                out[i] %= 10;
            }
            out.iter().rev().map(|&d| d as u8).collect()
        }
        let mut state = 7u64;
        let mut below = |n: u64| {
            state ^= state >> 12;
            state ^= state << 25;
            state ^= state >> 27;
            (state.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 16) % n
        };
        let (mut yes, mut no) = (0, 0);
        for round in 0..20_000 {
            // `n`: long, or a few factors 2, 3 and 5.
            let n: Vec<u8> = if round % 2 == 0 {
                let len = below(45);
                let mut n: Vec<u8> = (0..len).map(|_| below(10) as u8).collect();
                n.push(1 + below(9) as u8);
                n
            } else {
                let n = (1u128 << below(20)) * 5u128.pow(below(12) as u32);
                let n = n * [1, 1, 1, 3][below(4) as usize];
                n.to_string().bytes().map(|b| b - b'0').collect()
            };
            let len = 1 + below(60);
            let mut k: Vec<u8> = (0..len).map(|_| below(10) as u8).collect();
            k.push(1 + below(9) as u8);
            let zeros = below(4) as usize;
            k.extend(repeat_n(0, zeros));
            let e = below(200) as i128 - 100;
            let of = |digits: Vec<u8>, exp| Decimal::normalise(round % 3 == 0, digits, exp);
            let d = of(n.clone(), e);
            // At n's own power of ten, and `q` above and below it.
            let q = below(30) as i128;
            let nk = product(&n, &k, 0);
            assert!(of(nk.clone(), e).is_multiple_of(&d));
            assert!(of(nk.clone(), e + q).is_multiple_of(&d));
            let below_it = of(nk, e - q).is_multiple_of(&d);
            assert_eq!(below_it, zeros as i128 >= q, "{n:?} {k:?} {q}");
            // n x k + 1 has no factor of n.
            let divides = {
                let small = n
                    .iter()
                    .try_fold(0u128, |v, &x| v.checked_mul(10)?.checked_add(u128::from(x)));
                small.is_some_and(|n| {
                    let (mut twos, mut rest) = (0, n);
                    while rest % 2 == 0 {
                        (twos, rest) = (twos + 1, rest / 2);
                    }
                    let mut fives = 0;
                    while rest % 5 == 0 {
                        (fives, rest) = (fives + 1, rest / 5);
                    }
                    rest == 1 && twos <= q && fives <= q
                })
            };
            let more = of(product(&n, &k, 1), e + q).is_multiple_of(&d);
            assert_eq!(more, divides, "{n:?} {k:?} {q}");
            *(if more { &mut yes } else { &mut no }) += 1;
        }
        assert!(yes > 1_000 && no > 1_000, "{yes}, {no}");
        // A power of ten far past any factor of the divisor.
        for (d, whole) in [("1024", true), ("48828125", true), ("7", false)] {
            assert_eq!(is_multiple_of(&n("1e70000"), &n(d)), whole);
        }
    }

    /// The time is in proportion to the number's length. When it grew with
    /// the square, one number of this length took 23 s.
    #[test]
    fn a_long_number_is_divided_in_one_pass() {
        let long = format!("{}.25", "7".repeat(1_000_000));
        assert!(is_multiple_of(&n(&long), &n("0.05")));
        assert!(!is_multiple_of(&n(&long), &n("0.1")));
        assert!(!is_multiple_of(&n(&long), &n("0.07")));
        let whole = "7".repeat(1_000_000);
        assert!(is_multiple_of(&n(&whole), &n("0.07")));
    }

    #[test]
    fn long_exponents_read_from_the_decimal() {
        assert!(!long_exponent("1e65535"));
        assert!(long_exponent("1e65536"));
        assert!(long_exponent("1E+0065536"));
        assert!(long_exponent("-2.5e-100000"));
        assert!(!long_exponent("123456789012345678"));
        assert!(!long_exponent("1.5"));
        // 1, which smalti-json's reader takes for 0.0.
        let one = format!("0.{}1e700000", "0".repeat(699_999));
        assert!(matches!(n(&one), Num::Lit(f, _) if f == 1.0));
        for t in [
            "0.1",
            "1e23",
            "-2.5e-308",
            "4.9e-324",
            "1.7976931348623157e308",
            "1e309",
            "1e-400",
            "123456789012345678901234567890",
        ] {
            let want: f64 = t.parse().unwrap();
            assert_eq!(Decimal::parse(t).unwrap().to_f64(), want, "{t}");
        }
    }
}

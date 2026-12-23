//! The slow, simple reference for numbers and equality.
//!
//! A number is what its literal says, nothing else: a sign, digits and a
//! power of ten, read here digit by digit, with no `f64` and no form of
//! smalti-json's in it. Two numbers are compared digit by digit, `multipleOf`
//! divides by schoolbook long division, digit by digit. A value is its
//! literals and strings, an object a sorted map. It shares no code with
//! `src/num.rs`, `src/equal.rs` or the generated code's support module.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use smalti_json::{Value, ValueType};

/// The most zeros a division writes out: past them a question is answered
/// another way or not at all.
const ALIGN: i128 = 3_000;

/// digits x 10^exp, no zero at either end; no digits is zero.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exact {
    pub neg: bool,
    pub digits: Vec<u8>,
    pub exp: i128,
}

impl Exact {
    /// A JSON number's literal; `None` if its exponent has more than 30
    /// digits (`num.rs` clamps past 36, its one documented limit).
    pub fn read(text: &str) -> Option<Exact> {
        let (neg, text) = match text.strip_prefix('-') {
            Some(t) => (true, t),
            None => (false, text),
        };
        let (mantissa, exp) = match text.find(['e', 'E']) {
            Some(i) => (&text[..i], text[i + 1..].trim_start_matches('+')),
            None => (text, "0"),
        };
        if exp.len() > 31 {
            return None;
        }
        let mut exp: i128 = exp.parse().expect("an exponent");
        let (int, frac) = mantissa.split_once('.').unwrap_or((mantissa, ""));
        exp -= frac.len() as i128;
        let mut digits: Vec<u8> = int.bytes().chain(frac.bytes()).map(|b| b - b'0').collect();
        while digits.last() == Some(&0) {
            digits.pop();
            exp += 1;
        }
        let lead = digits.iter().take_while(|&&d| d == 0).count();
        digits.drain(..lead);
        if digits.is_empty() {
            return Some(Exact {
                neg: false,
                digits,
                exp: 0,
            });
        }
        Some(Exact { neg, digits, exp })
    }

    pub fn is_integer(&self) -> bool {
        self.digits.is_empty() || self.exp >= 0
    }

    pub fn is_positive(&self) -> bool {
        !self.neg && !self.digits.is_empty()
    }

    fn sign(&self) -> i32 {
        match (self.digits.is_empty(), self.neg) {
            (true, _) => 0,
            (_, true) => -1,
            _ => 1,
        }
    }

    pub fn order(&self, o: &Exact) -> Ordering {
        if self.sign() != o.sign() || self.sign() == 0 {
            return self.sign().cmp(&o.sign());
        }
        // Digits before the point: more of them is the larger magnitude.
        let (a, b) = (
            self.digits.len() as i128 + self.exp,
            o.digits.len() as i128 + o.exp,
        );
        let magnitude = a.cmp(&b).then_with(|| {
            let n = self.digits.len().max(o.digits.len());
            let at = |x: &Exact, i: usize| x.digits.get(i).copied().unwrap_or(0);
            (0..n)
                .map(|i| at(self, i).cmp(&at(o, i)))
                .find(|c| c.is_ne())
                .unwrap_or(Ordering::Equal)
        });
        if self.neg {
            magnitude.reverse()
        } else {
            magnitude
        }
    }

    /// Whether the number is an integer times `d` (positive); `None` where
    /// the answer would take too long here.
    pub fn is_multiple_of(&self, d: &Exact) -> Option<bool> {
        if self.digits.is_empty() {
            return Some(true);
        }
        // Both times 10^-min(exps): two integers.
        let gap = self.exp - d.exp;
        if gap < 0 {
            // d's integer ends in a zero, and self's last digit is not 0.
            return Some(false);
        }
        if gap > ALIGN {
            // Every 10 past the divisor's length in bits brings no new
            // factor: 10^k covers the 2s and 5s of a divisor below 2^k.
            let enough = d.digits.len() as i128 * 4;
            return (enough <= ALIGN).then(|| rest(&self.digits, enough as usize, &d.digits));
        }
        Some(rest(&self.digits, gap as usize, &d.digits))
    }
}

/// Whether `n` divides `m` followed by `zeros` zeros: long division.
fn rest(m: &[u8], zeros: usize, n: &[u8]) -> bool {
    // The remainder, most significant digit first, without leading zeros.
    let mut r: Vec<u8> = Vec::with_capacity(n.len() + 1);
    for d in m.iter().copied().chain(std::iter::repeat_n(0, zeros)) {
        if !(r.is_empty() && d == 0) {
            r.push(d);
        }
        while r.len() > n.len() || r.len() == n.len() && r.as_slice() >= n {
            // r -= n
            let (mut borrow, off) = (0, r.len() - n.len());
            for i in (0..r.len()).rev() {
                let take = borrow + if i >= off { n[i - off] as i8 } else { 0 };
                let x = r[i] as i8 - take;
                borrow = i8::from(x < 0);
                r[i] = (x + 10 * borrow) as u8;
            }
            assert_eq!(borrow, 0);
            let lead = r.iter().take_while(|&&d| d == 0).count();
            r.drain(..lead);
        }
    }
    r.is_empty()
}

/// A value by JSON Schema's equality (its core specification, "Instance
/// Equality"): derived equality is that relation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Plain {
    Null,
    Bool(bool),
    Number(Exact),
    String(String),
    Array(Vec<Plain>),
    Object(BTreeMap<String, Plain>),
}

impl Plain {
    /// `v`, of a document that kept its number literals; `None` for an
    /// exponent [`Exact::read`] does not take.
    pub fn read(v: Value<'_>) -> Option<Plain> {
        Some(match v.value_type() {
            ValueType::Null => Plain::Null,
            ValueType::Bool => Plain::Bool(v.as_bool()?),
            ValueType::Number => {
                Plain::Number(Exact::read(v.as_number_text().expect("a kept literal"))?)
            }
            ValueType::String => Plain::String(v.as_str()?.to_string()),
            ValueType::Array => {
                Plain::Array(v.array_iter().map(Plain::read).collect::<Option<_>>()?)
            }
            ValueType::Object => {
                let read = |(k, x): (&str, Value<'_>)| Some((k.to_string(), Plain::read(x)?));
                Plain::Object(v.object_iter().map(read).collect::<Option<_>>()?)
            }
            _ => unreachable!("a parsed value"),
        })
    }
}

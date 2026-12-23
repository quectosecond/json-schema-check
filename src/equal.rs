//! JSON Schema's equality (`const`, `enum`, `uniqueItems`): same type, and
//! numbers equal as mathematical values (`1` equals `1.0`), strings equal
//! by code points, arrays item by item, objects member by member whatever
//! their order. smalti-json has no equality on values (FINDINGS.md,
//! "Equality").

use std::fmt::Write as _;

use smalti_json::{Value, ValueType};

use crate::num::{self, Decimal, Num};

/// Deep equality of two values (of any documents).
pub fn equal(a: Value<'_>, b: Value<'_>) -> bool {
    let (ta, tb) = (a.value_type(), b.value_type());
    if ta != tb {
        return false;
    }
    match ta {
        ValueType::Null => true,
        ValueType::Bool => a.as_bool() == b.as_bool(),
        ValueType::String => a.as_str() == b.as_str(),
        ValueType::Number => match (Num::of(a), Num::of(b)) {
            (Some(x), Some(y)) => num::cmp(&x, &y).is_eq(),
            _ => false,
        },
        ValueType::Array => {
            a.len() == b.len() && a.array_iter().zip(b.array_iter()).all(|(x, y)| equal(x, y))
        }
        ValueType::Object => {
            // Member lookup is a linear scan (`get`), so a large object
            // pair compares through a sorted copy of one side.
            if a.len() != b.len() {
                return false;
            }
            if a.len() <= 8 {
                return a.object_iter().all(|(k, v)| {
                    let w = b.get(k);
                    w.exists() && equal(v, w)
                });
            }
            let mut bs: Vec<(&str, Value<'_>)> = b.object_iter().collect();
            bs.sort_unstable_by(|x, y| x.0.cmp(y.0));
            a.object_iter()
                .all(|(k, v)| match bs.binary_search_by(|x| x.0.cmp(k)) {
                    Ok(i) => equal(v, bs[i].1),
                    Err(_) => false,
                })
        }
        _ => false,
    }
}

/// A key for hashing a value: equal values (by [`equal`]) give equal keys;
/// unequal values may share one, so a match is confirmed with [`equal`].
/// Object members sorted by key; a number as its correctly rounded `f64`,
/// which equal numbers share whatever their form (an integer, a float
/// without its literal, a literal).
pub fn canonical(v: Value<'_>) -> String {
    let mut out = String::new();
    write_canonical(v, &mut out);
    out
}

fn write_canonical(v: Value<'_>, out: &mut String) {
    match v.value_type() {
        ValueType::Number => {
            let f = Num::of(v).map_or(0.0, |n| n.approx());
            // -0 and 0 are one number.
            let _ = write!(out, "{:e}", if f == 0.0 { 0.0 } else { f });
        }
        ValueType::Array => {
            out.push('[');
            for (i, x) in v.array_iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_canonical(x, out);
            }
            out.push(']');
        }
        ValueType::Object => {
            let mut members: Vec<(&str, Value<'_>)> = v.object_iter().collect();
            members.sort_unstable_by(|x, y| x.0.cmp(y.0));
            out.push('{');
            for (i, (k, x)) in members.into_iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                let mut key = Vec::new();
                smalti_json::write_str(k, &mut key);
                out.push_str(core::str::from_utf8(&key).expect("the writers write UTF-8"));
                out.push(':');
                write_canonical(x, out);
            }
            out.push('}');
        }
        // null, booleans and strings: the writer's text is canonical.
        _ => v.write_json_into(out),
    }
}

/// The first two equal items of the array `v`, if any: of all pairs the one
/// whose later item comes first, and the first item equal to that one.
///
/// By sorting, for the arrays the hash passes give up on (`validate.rs`,
/// `first_duplicate`; `codegen/rt.rs`, `duplicate_large`). They compare an
/// item with the earlier ones that share its key, so an instance whose
/// items all share one and are all different takes them n^2 comparisons:
/// integers past 2^53 that round to one `f64`, or strings made for generated
/// code's hash, which has no secret. Here n items take n log n comparisons
/// whatever they are, and none reads more than the shorter of its two items.
#[cold]
#[inline(never)]
pub(crate) fn sorted_duplicate(v: Value<'_>) -> Option<(usize, usize)> {
    #[cfg(test)]
    tests::SORTED.with(|n| n.set(n.get() + 1));
    let items: Vec<Value<'_>> = v.array_iter().collect();
    let keys: Vec<Ordered<'_>> = items.iter().map(|&x| Ordered::of(x)).collect();
    // A stable sort, which leaves equal items in the array's order.
    let mut order: Vec<usize> = (0..items.len()).collect();
    order.sort_by(|&i, &j| keys[i].cmp(&keys[j]));
    let mut first: Option<(usize, usize)> = None;
    for run in order.chunk_by(|&i, &j| keys[i] == keys[j]) {
        if let [i, j, ..] = *run {
            // Items of one key are equal, but where an object has a name
            // twice, for which `equal` has rules of its own.
            if first.is_none_or(|(_, k)| j < k) && equal(items[i], items[j]) {
                first = Some((i, j));
            }
        }
    }
    first
}

/// A value put in a form with a total order, in which two values come out
/// equal exactly if [`equal`] says so (without a name written twice in an
/// object): a number as its exact decimal, an object's members sorted by
/// name. Made once for an item, so that comparing two allocates nothing and
/// ends with the shorter one, however long a number's literal.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Ordered<'a> {
    Null,
    Bool(bool),
    Number(Decimal),
    String(&'a str),
    Array(Vec<Ordered<'a>>),
    Object(Vec<(&'a str, Ordered<'a>)>),
}

impl<'a> Ordered<'a> {
    fn of(v: Value<'a>) -> Ordered<'a> {
        match v.value_type() {
            ValueType::Bool => Ordered::Bool(v.as_bool() == Some(true)),
            ValueType::Number => {
                Ordered::Number(Num::of(v).map_or_else(Decimal::zero, |n| n.to_decimal()))
            }
            ValueType::String => Ordered::String(v.as_str().unwrap_or("")),
            ValueType::Array => Ordered::Array(v.array_iter().map(Ordered::of).collect()),
            ValueType::Object => {
                let mut members: Vec<(&str, Ordered<'_>)> =
                    v.object_iter().map(|(k, x)| (k, Ordered::of(x))).collect();
                members.sort_by(|x, y| x.0.cmp(y.0));
                Ordered::Object(members)
            }
            _ => Ordered::Null,
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::cell::Cell;

    thread_local! {
        /// How often [`sorted_duplicate`] ran on this thread.
        pub(crate) static SORTED: Cell<usize> = const { Cell::new(0) };
    }

    /// Random values that are often equal, and written differently when they
    /// are (xorshift64*, so that a failure comes back).
    pub(crate) struct Random(pub u64);

    /// A value, apart from how it is written.
    #[derive(Clone)]
    pub(crate) enum Plain {
        /// A literal, written as it is.
        Text(&'static str),
        /// An integer times a power of ten.
        Number(i128, i32),
        String(String),
        Array(Vec<Plain>),
        Object(Vec<(String, Plain)>),
    }

    /// Numbers at the edges of smalti-json's forms and of `f64`, and past
    /// the exponents that [`Decimal`] holds (10^36).
    const EDGES: &[&str] = &[
        "0",
        "-0",
        "-0.0",
        "0e5",
        "1",
        "10e-1",
        "1.00000000000000000000000",
        "9007199254740991",
        "9007199254740992",
        "9007199254740993",
        "9007199254740992.0",
        "9007199254740993.0",
        "9.007199254740993e15",
        "9223372036854775807",
        "9223372036854775808",
        "18446744073709551615",
        "18446744073709551616",
        "1.8446744073709551616e19",
        "170141183460469231731687303715884105727",
        "170141183460469231731687303715884105728",
        "170141183460469231731687303715884105728.0",
        "1e25",
        "10000000000000000000000001",
        "1.0000000000000000000000001e25",
        "0.1",
        "0.1000000000000000000001",
        "0.30000000000000004",
        "1.7976931348623157e308",
        "1.7976931348623159e308",
        "1e400",
        "10e399",
        "1e401",
        "-1e400",
        "1e-400",
        "10e-401",
        "5e-324",
        "4.9e-324",
        "1e70000",
        "10e69999",
        "1e1000000000000000000000000000000000000",
        "0.1e1000000000000000000000000000000000001",
        "1e10000000000000000000000000000000000000",
        "2e10000000000000000000000000000000000000",
        "-1e10000000000000000000000000000000000000",
        "1e-1000000000000000000000000000000000000",
        "10e-1000000000000000000000000000000000000",
    ];

    impl Random {
        pub(crate) fn below(&mut self, n: usize) -> usize {
            self.0 ^= self.0 >> 12;
            self.0 ^= self.0 << 25;
            self.0 ^= self.0 >> 27;
            (self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 33) as usize % n
        }

        pub(crate) fn value(&mut self, depth: usize) -> Plain {
            let kinds = if depth == 0 { 7 } else { 9 };
            match self.below(kinds) {
                0 => Plain::Text(["null", "true", "false"][self.below(3)]),
                1 | 2 => Plain::Text(EDGES[self.below(EDGES.len())]),
                3 | 4 => {
                    let near = [0, 1 << 53, 10i128.pow(25)][self.below(3)];
                    let m = near + self.below(30) as i128 - 10;
                    Plain::Number(m, self.below(5) as i32 - 2)
                }
                5 | 6 => Plain::String(
                    (0..self.below(4))
                        .map(|_| ['a', 'b', '\u{e9}', '"', '\u{1f600}'][self.below(5)])
                        .collect(),
                ),
                7 => Plain::Array((0..self.below(4)).map(|_| self.value(depth - 1)).collect()),
                _ => Plain::Object(
                    // Past eight members `equal` takes another way.
                    (0..[self.below(4), 10][usize::from(self.below(8) == 0)])
                        .map(|i| (format!("k{i}"), self.value(depth - 1)))
                        .collect(),
                ),
            }
        }

        /// `v` changed in one place, or not.
        fn near(&mut self, v: &Plain, depth: usize) -> Plain {
            let mut v = v.clone();
            match &mut v {
                Plain::Array(items) if !items.is_empty() && self.below(4) > 0 => {
                    let i = self.below(items.len());
                    items[i] = self.near(&items[i], depth - 1);
                }
                Plain::Object(members) if !members.is_empty() && self.below(4) > 0 => {
                    let i = self.below(members.len());
                    if self.below(4) == 0 {
                        members[i].0.push('x');
                    } else {
                        members[i].1 = self.near(&members[i].1, depth - 1);
                    }
                }
                _ => v = self.value(depth),
            }
            v
        }

        /// `v` as JSON: a number in one of its spellings, a string with some
        /// characters escaped, an object's members in any order.
        pub(crate) fn write(&mut self, v: &Plain) -> String {
            match v {
                Plain::Text(t) => (*t).into(),
                Plain::Number(m, e) => {
                    let (sign, digits) = (if *m < 0 { "-" } else { "" }, m.abs().to_string());
                    let zeros = self.below(20);
                    match self.below(4) {
                        0 => format!("{sign}{digits}e{e}"),
                        1 if *m != 0 => {
                            let e = e - zeros as i32;
                            format!("{sign}{digits}{}e{e}", "0".repeat(zeros))
                        }
                        1 | 2 => format!("{sign}{digits}.{}e{e}", "0".repeat(zeros + 1)),
                        _ => {
                            let e = e + (zeros + digits.len()) as i32;
                            format!("{sign}0.{}{digits}E+{e}", "0".repeat(zeros)).replace("+-", "-")
                        }
                    }
                }
                Plain::String(s) => {
                    let mut text = String::from("\"");
                    for c in s.chars() {
                        if c == '"' || self.below(3) == 0 {
                            for u in c.encode_utf16(&mut [0; 2]) {
                                let _ = write!(text, "\\u{u:04x}");
                            }
                        } else {
                            text.push(c);
                        }
                    }
                    text + "\""
                }
                Plain::Array(items) => {
                    let items: Vec<String> = items.iter().map(|x| self.write(x)).collect();
                    format!("[{}]", items.join(","))
                }
                Plain::Object(members) => {
                    let mut texts: Vec<String> = Vec::new();
                    for (k, x) in members {
                        let member = format!("\"{k}\": {}", self.write(x));
                        texts.insert(self.below(texts.len() + 1), member);
                    }
                    format!("{{{}}}", texts.join(", "))
                }
            }
        }
    }

    /// Whichever way the documents keep their numbers.
    fn parse(text: &str, kept: bool) -> smalti_json::Document {
        let o = crate::registry::parse_options().keep_number_text(kept);
        crate::registry::parse_with(text.as_bytes(), &o).unwrap_or_else(|e| panic!("{text}: {e}"))
    }

    /// Two values have one place in [`Ordered`]'s order exactly if they are
    /// [`equal`], and two numbers have [`num::cmp`]'s order.
    #[test]
    fn the_order_agrees_with_equality() {
        for (a, b) in EDGES.iter().flat_map(|a| EDGES.iter().map(move |b| (a, b))) {
            for kept in [0, 1, 2, 3] {
                let (x, y) = (parse(a, kept & 1 != 0), parse(b, kept & 2 != 0));
                let (m, n) = (Num::of(x.root()).unwrap(), Num::of(y.root()).unwrap());
                let order = Ordered::of(x.root()).cmp(&Ordered::of(y.root()));
                assert_eq!(order, num::cmp(&m, &n), "{a} and {b}");
            }
        }
        let mut r = Random(1);
        let (mut same, mut alike) = (0, 0);
        for round in 0..60_000 {
            let a = r.value(3);
            let b = match round % 3 {
                0 => a.clone(),
                1 => r.near(&a, 3),
                _ => r.value(1),
            };
            let (s, t) = (r.write(&a), r.write(&b));
            let (x, y) = (parse(&s, r.below(2) == 0), parse(&t, r.below(2) == 0));
            let e = equal(x.root(), y.root());
            assert!(e || round % 3 != 0, "{s} and {t} are one value");
            let (o, p) = (Ordered::of(x.root()), Ordered::of(y.root()));
            assert_eq!(o.cmp(&p).is_eq(), e, "{s} and {t}");
            assert_eq!(o == p, e, "{s} and {t}");
            assert_eq!(o.cmp(&p), p.cmp(&o).reverse(), "{s} and {t}");
            same += usize::from(e && round % 3 != 0);
            alike += usize::from(!e && canonical(x.root()) == canonical(y.root()));
        }
        // Both hard cases came up: equal by chance, and one key though unequal.
        assert!(same > 400 && alike > 100, "{same}, {alike}");
    }

    /// The order is total: whatever two values of a sorted list, the earlier
    /// is not the greater.
    #[test]
    fn the_order_is_total() {
        let mut r = Random(2);
        for _ in 0..40 {
            let texts: Vec<String> = (0..80)
                .map(|_| {
                    let v = r.value(2);
                    r.write(&v)
                })
                .collect();
            let docs: Vec<_> = texts.iter().map(|t| parse(t, false)).collect();
            let mut keys: Vec<_> = docs.iter().map(|d| Ordered::of(d.root())).collect();
            keys.sort();
            for (i, a) in keys.iter().enumerate() {
                assert!(keys[i..].iter().all(|b| a.cmp(b).is_le()));
            }
        }
    }

    fn eq(a: &str, b: &str) -> bool {
        let (x, y) = (
            smalti_json::parse_str(a).unwrap(),
            smalti_json::parse_str(b).unwrap(),
        );
        let e = equal(x.root(), y.root());
        if e {
            assert_eq!(canonical(x.root()), canonical(y.root()), "{a} vs {b}");
        }
        e
    }

    #[test]
    fn equality() {
        assert!(eq("1", "1.0"));
        assert!(eq("[1,{\"a\":2.0}]", "[1.0,{\"a\":2}]"));
        assert!(eq("{\"a\":1,\"b\":2}", "{\"b\":2,\"a\":1}"));
        assert!(!eq("0", "false"));
        assert!(!eq("[]", "{}"));
        assert!(eq("1e400", "10e399"));
        assert!(eq("18446744073709551616", "18446744073709551616.0"));
        assert!(!eq("\"a\"", "\"b\""));
        assert!(eq("-0.0", "0"));
        let big_a = format!(
            "{{{}}}",
            (0..20)
                .map(|i| format!("\"k{i}\":{i}"))
                .collect::<Vec<_>>()
                .join(",")
        );
        let big_b = format!(
            "{{{}}}",
            (0..20)
                .rev()
                .map(|i| format!("\"k{i}\":{i}.0"))
                .collect::<Vec<_>>()
                .join(",")
        );
        assert!(eq(&big_a, &big_b));
    }
}

//! `number`: exact numbers and equality against the slow, simple reference of
//! `src/number.rs`, which reads the literals alone. The first byte modulo 3:
//!
//! - 0, two numbers: their order, whether each is an integer, a count, a
//!   multiple of the other, asked of `num.rs` in each form smalti-json gives
//!   a number, of the generated code's support module with the divisor as the
//!   generator prepares it, and of compiled schemas (`minimum` to
//!   `multipleOf`, `const`, `enum`, `type`);
//! - 1, two values, the second mostly the first written another way or changed
//!   a little: `equal`, `canonical`, `const` and `enum`;
//! - 2, an array of up to 24 values, many of them written twice in two ways,
//!   and in some up to 300 more that share one `f64`, so that their hashes
//!   are one: `uniqueItems`, by the runtime and by the support module.
//!
//! In mode 0 a second byte that is a space begins two literals as text.
#![no_main]

use json_schema_check::codegen::rt;
use json_schema_check::equal::{canonical, equal};
use json_schema_check::num::{self, Num};
use json_schema_check::registry::{parse_options, parse_with};
use json_schema_check::{Registry, Schema};
use json_schema_check_fuzz::generate::{Choices, any_value, quote};
use json_schema_check_fuzz::number::{Exact, Plain};
use libfuzzer_sys::arbitrary::Unstructured;
use libfuzzer_sys::fuzz_target;
use smalti_json::{Document, Value};

fuzz_target!(|data: &[u8]| {
    let Some((&mode, rest)) = data.split_first() else {
        return;
    };
    let text = rest
        .strip_prefix(b" ")
        .and_then(|t| std::str::from_utf8(t).ok());
    let mut u = Unstructured::new(rest);
    let mut c = Choices(&mut u);
    match (mode % 3, text) {
        (0, Some(t)) => {
            let mut parts = t.split(' ');
            let (a, b) = (parts.next().unwrap_or("0"), parts.next().unwrap_or("1"));
            if [a, b].iter().all(|t| smalti_json::is_number(t)) {
                numbers(a, b);
            }
        }
        (0, None) => {
            let a = c.number();
            let b = match c.below(3) {
                0 => c.number(),
                1 => respell(&mut c, &a),
                _ => near(&mut c, &a),
            };
            numbers(&a, &b);
        }
        (1, _) => {
            let a = any_value(&mut c);
            let Some(d) = parse(&a, true) else { return };
            let mut b = String::new();
            let percent = c.pick(&[0, 0, 3, 100]);
            rewrite(&mut c, d.root(), percent, &mut b);
            values(&a, &b);
        }
        _ => {
            let n = 2 + c.below(23);
            let mut items: Vec<String> = Vec::new();
            for _ in 0..n {
                let again = !items.is_empty() && c.pct(4);
                let item = if again {
                    let i = c.below(items.len());
                    let Some(d) = parse(&items[i], true) else {
                        return;
                    };
                    let mut b = String::new();
                    let percent = c.pick(&[0, 10]);
                    rewrite(&mut c, d.root(), percent, &mut b);
                    b
                } else {
                    any_value(&mut c)
                };
                items.push(item);
            }
            if c.pct(30) {
                crowd(&mut c, &mut items);
            }
            unique(&items);
        }
    }
});

/// Parsed as the validator parses instances, or, `literals`, schemas.
fn parse(text: &str, literals: bool) -> Option<Document> {
    parse_with(text.as_bytes(), &parse_options().keep_number_text(literals)).ok()
}

/// Adds numbers that round to one `f64`, alone or in containers, some of them
/// written another way, and mostly one of them a second time.
fn crowd(c: &mut Choices<'_, '_>, items: &mut Vec<String>) {
    let (open, close) = c.pick(&[("", ""), ("[", "]"), ("{\"a\":", "}"), ("[0,", ",\"x\"]")]);
    let head = 1 + c.below(9);
    let decimal = c.pct(50);
    let of = |i: usize| {
        if decimal {
            format!("0.{head}{i:026}1")
        } else {
            format!("{head}{i:025}")
        }
    };
    let n = c.pick(&[5, 20, 60, 300]);
    for i in 0..n {
        let t = if c.pct(10) { respell(c, &of(i)) } else { of(i) };
        items.push(format!("{open}{t}{close}"));
    }
    if c.pct(60) {
        let i = c.below(n);
        let t = respell(c, &of(i));
        let at = c.below(items.len() + 1);
        items.insert(at, format!("{open}{t}{close}"));
    }
}

/// The number written another way.
fn respell(c: &mut Choices<'_, '_>, text: &str) -> String {
    let Some(x) = Exact::read(text) else {
        return text.to_string();
    };
    let sign = if x.neg { "-" } else { "" };
    let digits: String = x.digits.iter().map(|d| char::from(b'0' + d)).collect();
    if digits.is_empty() {
        return c.pick(&["0", "-0", "0.0", "0e5", "-0.00E-7"]).to_string();
    }
    let n = digits.len() as i128;
    match c.below(4) {
        0 if (0..400).contains(&x.exp) => {
            format!("{sign}{digits}{}", "0".repeat(x.exp as usize))
        }
        1 if (-400..=-n).contains(&x.exp) => {
            format!("{sign}0.{}{digits}", "0".repeat((-x.exp - n) as usize))
        }
        2 => format!("{sign}0.{digits}e{}", x.exp + n),
        3 => format!("{sign}{digits}000E{}", x.exp - 3),
        _ => format!("{sign}{digits}e{}", x.exp),
    }
}

/// A number close to this one: a digit changed or added.
fn near(c: &mut Choices<'_, '_>, text: &str) -> String {
    let mut b = text.as_bytes().to_vec();
    let end = b
        .iter()
        .position(|c| matches!(c, b'e' | b'E'))
        .unwrap_or(b.len());
    if c.pct(50) {
        if !b[..end].contains(&b'.') {
            b.insert(end, b'.');
            b.insert(end + 1, b'0' + c.below(10) as u8);
        } else {
            b.insert(end, b'0' + c.below(10) as u8);
        }
    } else {
        let i = c.below(b.len());
        if b[i].is_ascii_digit() {
            b[i] = b'0' + c.below(10) as u8;
        }
    }
    let t = String::from_utf8(b).expect("ASCII");
    if smalti_json::is_number(&t) {
        t
    } else {
        text.to_string()
    }
}

/// `v` written with its objects' members in another order and its numbers
/// another way, a scalar in a hundred `changed` into another.
fn rewrite(c: &mut Choices<'_, '_>, v: Value<'_>, changed: usize, out: &mut String) {
    if v.is_array() {
        out.push('[');
        for (i, x) in v.array_iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            rewrite(c, x, changed, out);
        }
        out.push(']');
    } else if v.is_object() {
        let mut ms: Vec<_> = v.object_iter().collect();
        if !ms.is_empty() {
            let k = c.below(ms.len());
            ms.rotate_left(k);
        }
        out.push('{');
        for (i, (k, x)) in ms.into_iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&quote(k));
            out.push(':');
            rewrite(c, x, changed, out);
        }
        out.push('}');
    } else if changed > 0 && c.pct(changed) {
        match v.as_number_text() {
            Some(t) => out.push_str(&near(c, t)),
            None => out.push_str(&any_value(c)),
        }
    } else if let Some(t) = v.as_number_text() {
        out.push_str(&respell(c, t));
    } else {
        v.write_json_into(out);
    }
}

/// The schema's answer on `v`.
fn holds(schema: &str, v: Value<'_>) -> bool {
    let mut reg = Registry::empty();
    let root = reg.add("s", schema.as_bytes()).expect("a schema parses");
    let s = Schema::compile(&reg, root).unwrap_or_else(|e| panic!("{schema}: {e}"));
    let valid = s.is_valid(v);
    assert_eq!(valid, s.validate(v).valid, "{schema}");
    valid
}

fn numbers(a: &str, b: &str) {
    let (Some(x), Some(y)) = (Exact::read(a), Exact::read(b)) else {
        return;
    };
    // Each in the forms the validator meets it in: an instance's number, a
    // schema's with its literal kept.
    let docs = |t: &str| {
        [false, true].map(|literals| parse(t, literals).unwrap_or_else(|| panic!("{t} parses")))
    };
    let (da, db) = (docs(a), docs(b));
    let of = |d: &'_ [Document; 2]| -> [Num<'static>; 2] {
        [0, 1].map(|i| Num::of(d[i].root()).expect("a number").into_owned())
    };
    let (na, nb) = (of(&da), of(&db));
    let order = x.order(&y);
    let multiple = y.is_positive().then(|| x.is_multiple_of(&y)).flatten();
    for m in &na {
        assert_eq!(m.is_integer(), x.is_integer(), "{a} as {m:?}: an integer?");
        let count = m.as_count();
        assert_eq!(
            count.is_some(),
            x.is_integer() && x.order(&zero()).is_ge(),
            "{a}: a count?"
        );
        if let Some(n) = count {
            // Past 2^53 a count is past every length, and its value open.
            let limit = Exact::read("9007199254740992").expect("a literal");
            if x.order(&limit).is_lt() {
                assert_eq!(
                    Exact::read(&n.to_string()),
                    Some(x.clone()),
                    "{a}: its count"
                );
            } else {
                assert!(n >= 1 << 53, "{a}: its count {n}");
            }
        }
        for n in &nb {
            assert_eq!(num::cmp(m, n), order, "{a} as {m:?} to {b} as {n:?}");
            assert_eq!(
                num::cmp(n, m),
                order.reverse(),
                "{b} as {n:?} to {a} as {m:?}"
            );
            assert_eq!(rt::cmp(m, n), order);
            let Some(multiple) = multiple else { continue };
            let what = format!("{a} as {m:?}, a multiple of {b} as {n:?}?");
            assert_eq!(num::is_multiple_of(m, n), multiple, "{what}");
            assert_eq!(rt::multiple_of(m, n), multiple, "{what}");
            // The divisor as the generator prepares it.
            let digits = y
                .digits
                .iter()
                .try_fold(0u128, |d, &x| d.checked_mul(10)?.checked_add(u128::from(x)));
            if let Num::Int(d) = n {
                assert_eq!(rt::multiple_int(m, *d, n), multiple, "{what} (prepared)");
            }
            if let (Some(d), Ok(e @ ..0)) = (digits, i32::try_from(y.exp)) {
                assert_eq!(rt::multiple_dec(m, d, e, n), multiple, "{what} (prepared)");
            }
        }
    }
    for d in &da {
        let v = d.root();
        for (schema, want) in [
            (format!("{{\"maximum\":{b}}}"), order.is_le()),
            (format!("{{\"exclusiveMaximum\":{b}}}"), order.is_lt()),
            (format!("{{\"minimum\":{b}}}"), order.is_ge()),
            (format!("{{\"exclusiveMinimum\":{b}}}"), order.is_gt()),
            (format!("{{\"const\":{b}}}"), order.is_eq()),
            (format!("{{\"enum\":[null,{b},\"a\"]}}"), order.is_eq()),
            (
                format!("{{\"type\":\"integer\",\"minimum\":{b}}}"),
                x.is_integer() && order.is_ge(),
            ),
        ] {
            assert_eq!(holds(&schema, v), want, "{schema} on {a}");
        }
        if let Some(want) = multiple {
            for (schema, want) in [
                (format!("{{\"multipleOf\":{b}}}"), want),
                (
                    format!("{{\"multipleOf\":{b},\"maximum\":{b}}}"),
                    want && order.is_le(),
                ),
            ] {
                assert_eq!(holds(&schema, v), want, "{schema} on {a}");
            }
        }
    }
}

fn zero() -> Exact {
    Exact::read("0").expect("a literal")
}

fn values(a: &str, b: &str) {
    let Some(kept) = [a, b]
        .iter()
        .map(|t| parse(t, true))
        .collect::<Option<Vec<_>>>()
    else {
        return;
    };
    let (Some(x), Some(y)) = (Plain::read(kept[0].root()), Plain::read(kept[1].root())) else {
        return;
    };
    let want = x == y;
    let plain = [a, b].map(|t| parse(t, false).expect("literals change no error"));
    for da in [&kept[0], &plain[0]] {
        for db in [&kept[1], &plain[1]] {
            let (v, w) = (da.root(), db.root());
            assert_eq!(equal(v, w), want, "{a} equal to {b}?");
            assert_eq!(equal(w, v), want, "{b} equal to {a}?");
            if want {
                assert_eq!(canonical(v), canonical(w), "{a} and {b} are equal");
            }
        }
        for schema in [
            format!("{{\"const\":{b}}}"),
            format!("{{\"enum\":[{b}]}}"),
            format!("{{\"enum\":[\"no such\",{b},[[[[0]]]]]}}"),
        ] {
            assert_eq!(holds(&schema, da.root()), want, "{schema} on {a}");
        }
    }
}

fn unique(items: &[String]) {
    let text = format!("[{}]", items.join(","));
    let Some(kept) = parse(&text, true) else {
        return;
    };
    let Some(xs) = kept
        .root()
        .array_iter()
        .map(Plain::read)
        .collect::<Option<Vec<_>>>()
    else {
        return;
    };
    let want = (0..xs.len()).all(|i| !xs[..i].contains(&xs[i]));
    let plain = parse(&text, false).expect("literals change no error");
    for d in [&kept, &plain] {
        let v = d.root();
        assert_eq!(!rt::has_duplicate(v), want, "the support module on {text}");
        assert_eq!(
            holds("{\"uniqueItems\":true}", v),
            want,
            "uniqueItems on {text}"
        );
    }
}

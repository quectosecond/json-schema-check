//! The support module's helpers that decide a keyword by themselves
//! (`json_schema_check::codegen::rt`), held against the runtime directly
//! rather than through a generated module (step 10.8, round 2; `METRICS.md`,
//! round 79).
//!
//! - **`uniqueItems` by hash** (`rt::has_duplicate`): an item is compared
//!   only with the items that share a 64-bit key of it, so numbers equal as
//!   numbers must give one key in each of smalti-json's three forms (a
//!   64-bit integer, a float, a literal), and wider integers too, in the
//!   path up to 16 items and in the one past them, alone and inside arrays
//!   and objects. That is the one thing the hash can get wrong which the
//!   runtime cannot: every pair below is held against `Schema::is_valid`.
//! - **`multipleOf` by a prepared divisor** (`rt::multiple_int`,
//!   `rt::multiple_dec`): the interpreter's integer arithmetic, copied;
//!   held against the exact rule and the runtime on numbers of every form.

use json_schema_check::codegen::rt::{self, Document};
use json_schema_check::registry::{parse_options, parse_with};
use json_schema_check::{Registry, Schema};

/// Numbers in groups of equal ones, each written in several forms: as
/// smalti-json reads them by default, an integer of 64 bits, a wider one, a
/// float of at most fifteen digits, or a literal (sixteen digits or more, a
/// value past `f64`'s range or below its least, a long exponent).
const EQUAL: &[&[&str]] = &[
    &["0", "-0", "0.0", "-0.0", "0e5", "0.000e-3"],
    &[
        "1",
        "1.0",
        "1e0",
        "10e-1",
        "0.1e1",
        "1.00000000000000000000000",
        "100000000000000000000e-20",
    ],
    &["-7", "-7.0", "-0.7e1", "-70e-1", "-7.0000000000000000000"],
    &["2.5", "25e-1", "2.50", "0.25e1", "2.500000000000000000000"],
    &["0.1", "1e-1", "0.10", "10e-2", "0.1000000000000000000000"],
    &[
        "9007199254740993",
        "9007199254740993.0",
        "9.007199254740993e15",
    ],
    &[
        "9223372036854775807",
        "9223372036854775807.0",
        "9.223372036854775807e18",
    ],
    &[
        "18446744073709551615",
        "18446744073709551615.0",
        "1.8446744073709551615e19",
    ],
    &[
        "18446744073709551616",
        "18446744073709551616.0",
        "1.8446744073709551616e19",
    ],
    &["-9223372036854775809", "-9223372036854775809.0"],
    &[
        "123456789012345678901234567890",
        "1.2345678901234567890123456789e29",
    ],
    &["1e400", "10e399", "1E+400", "0.1e401"],
    &["-1e400", "-10e399"],
    &["1e-400", "10e-401", "0.1e-399"],
    &["0.30000000000000004", "3.0000000000000004e-1"],
    &["1e70000", "10e69999"],
];

/// Numbers next to the groups' that are none of them: each group's value
/// is only equal to its own.
const NEAR: &[&str] = &[
    "2",
    "-1",
    "1.0000000000000002",
    "1.00000000000000000000001",
    "9007199254740992",
    "9007199254740994",
    "9223372036854775806",
    "18446744073709551617",
    "2e-400",
    "1e401",
    "0.3",
    "2.4999999999999999999",
];

fn doc(text: &str, kept: bool) -> Document {
    let o = parse_options().keep_number_text(kept);
    parse_with(text.as_bytes(), &o).unwrap_or_else(|e| panic!("{text}: {e}"))
}

/// The runtime's `uniqueItems`.
struct Runtime {
    schema: Schema<'static>,
}

impl Runtime {
    fn new() -> Runtime {
        let reg: &'static mut Registry = Box::leak(Box::new(Registry::new()));
        let root = reg
            .add(
                "https://json-schema-check.invalid/unique.json",
                br#"{"uniqueItems": true}"#,
            )
            .unwrap();
        let reg: &'static Registry = reg;
        Runtime {
            schema: Schema::compile(reg, root).unwrap(),
        }
    }

    /// The array `text` has two equal items, by the support module; and the
    /// runtime says the same.
    fn duplicate(&self, text: &str, kept: bool) -> bool {
        let schema = &self.schema;
        let d = doc(text, kept);
        let ours = rt::has_duplicate(d.root());
        assert_eq!(
            ours,
            !schema.is_valid(d.root()),
            "the support module and the runtime differ on {text} (literals kept: {kept})"
        );
        ours
    }
}

/// Distinct items, none equal to any number above, to take an array past
/// 16 items.
fn fillers(n: usize) -> String {
    (0..n)
        .map(|k| match k % 4 {
            0 => format!("\"s{k}\""),
            1 => format!("{}.25", 5000 + k),
            2 => format!("[\"a{k}\"]"),
            _ => format!("{{\"f{k}\": {k}}}"),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Two numbers in arrays of each shape that puts them in each path: alone,
/// among other items, inside arrays and objects (members in another order).
fn arrays(a: &str, b: &str) -> Vec<String> {
    let few = fillers(5);
    let many = fillers(20);
    vec![
        format!("[{a}, {b}]"),
        format!("[\"x\", {a}, true, null, {b}]"),
        format!("[{a}, {few}, {b}]"),
        format!("[[{a}], [{b}]]"),
        format!("[{{\"k\": {a}, \"j\": [1, {a}]}}, {{\"j\": [1, {b}], \"k\": {b}}}]"),
        format!("[{a}, {many}, {b}]"),
        format!("[{many}, {a}, {b}]"),
        format!("[[{a}], {many}, [{b}]]"),
        format!("[[\"x\", [{a}]], {many}, [\"x\", [{b}]]]"),
        format!("[{{\"k\": {a}, \"j\": [1, {a}]}}, {many}, {{\"j\": [1, {b}], \"k\": {b}}}]"),
    ]
}

#[test]
fn equal_numbers_hash_alike_in_every_form() {
    let r = Runtime::new();
    // The premise: each group's numbers are equal, the groups' are not, and
    // none is equal to a near number.
    let all: Vec<&str> = EQUAL.iter().flat_map(|g| g.iter().copied()).collect();
    for kept in [false, true] {
        for (gi, g) in EQUAL.iter().enumerate() {
            for (hi, h) in EQUAL.iter().enumerate() {
                for a in g.iter() {
                    for b in h.iter() {
                        let (x, y) = (doc(a, kept), doc(b, kept));
                        assert_eq!(rt::equal(x.root(), y.root()), gi == hi, "{a} and {b}");
                    }
                }
            }
            for a in g.iter() {
                for n in NEAR {
                    let (x, y) = (doc(a, kept), doc(n, kept));
                    assert!(!rt::equal(x.root(), y.root()), "{a} and {n}");
                }
            }
        }
    }
    let mut checked = 0;
    for kept in [false, true] {
        for g in EQUAL {
            for a in g.iter() {
                for b in g.iter() {
                    for text in arrays(a, b) {
                        assert!(r.duplicate(&text, kept), "{text} (literals kept: {kept})");
                        checked += 1;
                    }
                }
            }
        }
        // Unequal pairs: no duplicate, in either path.
        for (i, a) in all.iter().enumerate() {
            for b in all[i + 1..].iter().chain(NEAR) {
                let x = doc(a, kept);
                let y = doc(b, kept);
                if rt::equal(x.root(), y.root()) {
                    continue;
                }
                for text in arrays(a, b) {
                    assert!(!r.duplicate(&text, kept), "{text} (literals kept: {kept})");
                    checked += 1;
                }
            }
        }
    }
    eprintln!("uniqueItems: {checked} arrays, the support module and the runtime agree");
}

#[test]
fn duplicates_of_every_kind_and_place() {
    let r = Runtime::new();
    let values = [
        "null",
        "true",
        "false",
        "\"\"",
        "\"a\"",
        "\"ab\"",
        "\"abcdefghijklmnopq\"",
        "\"abcdefghijklmnopr\"",
        "\"abcdefgh_abcdefghijklmnopq\"",
        "[]",
        "{}",
        "[1, 2]",
        "[2, 1]",
        "{\"a\": 1, \"b\": 2}",
        "{\"b\": 2, \"a\": 1}",
        "{\"a\": 2, \"b\": 1}",
        "{\"a\": {\"c\": [1, {\"d\": null}]}}",
        "{\"a\": {\"c\": [1.0, {\"d\": null}]}}",
    ];
    let mut checked = 0;
    for len in [2, 3, 16, 17, 40] {
        for (i, a) in values.iter().enumerate() {
            for b in &values[i..] {
                for at in [0, len / 2, len - 2] {
                    let mut items: Vec<String> =
                        (0..len - 1).map(|k| format!("\"p{k}\"")).collect();
                    items.insert(at, (*a).to_string());
                    items.push((*b).to_string());
                    let text = format!("[{}]", items.join(", "));
                    r.duplicate(&text, false);
                    checked += 1;
                }
            }
        }
    }
    eprintln!(
        "uniqueItems: {checked} arrays of every kind, the support module and the runtime agree"
    );
}

/// Objects that write a name twice (a document parsed with duplicate keys
/// allowed): `equal` can hold between items whose canonical forms differ,
/// and the runtime then finds a duplicate up to 16 items but not past them.
#[test]
fn names_written_twice() {
    let schema = Runtime::new().schema;
    let o = parse_options().reject_duplicate_keys(false);
    let pairs = [
        (r#"{"a": 1, "a": 1}"#, r#"{"a": 1, "b": 2}"#),
        (r#"{"a": 1, "b": 2}"#, r#"{"a": 1, "a": 1}"#),
        (r#"{"a": 1, "a": 1, "b": 2}"#, r#"{"a": 1, "b": 2, "b": 2}"#),
        (r#"{"a": 1, "a": 2}"#, r#"{"a": 2, "a": 1}"#),
        (r#"{"a": 1, "a": 1}"#, r#"{"a": 1.0, "a": 1}"#),
        (r#"[{"a": 1, "a": 1}]"#, r#"[{"a": 1, "c": 2}]"#),
    ];
    for (a, b) in pairs {
        for n in [0, 3, 30] {
            let text = format!("[{a}, {}{}{b}]", fillers(n), if n > 0 { ", " } else { "" });
            let d = parse_with(text.as_bytes(), &o).unwrap();
            assert_eq!(
                rt::has_duplicate(d.root()),
                !schema.is_valid(d.root()),
                "{text}"
            );
        }
    }
}

/// Divisors of `multipleOf` as written, with the decimal `m` x 10^`e` the
/// interpreter prepares for each (`program.rs`, `Mult::Dec`; any
/// spelling of the value will do), and integer divisors with their
/// integer (`Mult::Int`).
const DECIMALS: &[(&str, u128, i32)] = &[
    ("2.5", 25, -1),
    ("2.50", 250, -2),
    ("0.1", 1, -1),
    ("0.3", 3, -1),
    ("0.01", 1, -2),
    ("0.0001", 1, -4),
    ("123.456", 123456, -3),
    ("1.5e-300", 15, -301),
    ("1e-30", 1, -30),
    ("0.000000000000000000000000000000000001", 1, -36),
    ("12345678901234567890.5", 123456789012345678905, -1),
    ("1e-2147483648", 1, i32::MIN),
];
const INTEGERS: &[(&str, i128)] = &[
    ("1", 1),
    ("5", 5),
    ("7", 7),
    ("4.0", 4),
    ("1e3", 1000),
    ("9223372036854775808", 9223372036854775808),
    ("170141183460469231731687303715884105727", i128::MAX),
];

/// Numbers to divide, in every form smalti-json reads.
const DIVIDENDS: &[&str] = &[
    "0",
    "-0",
    "-0.0",
    "1",
    "5",
    "-5",
    "10",
    "12.5",
    "125",
    "127.5",
    "112.2",
    "-2.5",
    "7.5",
    "0.3",
    "0.6",
    "0.30000000000000004",
    "246.912",
    "0.0001",
    "1e-5",
    "1e23",
    "1e300",
    "1e400",
    "-1e400",
    "1e-300",
    "3e-301",
    "1.5e-300",
    "4.5e-300",
    "9007199254740992",
    "9007199254740993",
    "9007199254740992.0",
    "9007199254740994.0",
    "18446744073709551616",
    "123456789012345678901234567890",
    "2.5000000000000000001",
    "12345678901234567890.5",
    "24691357802469135781",
    "37037036703703703671.5",
    "1e-36",
    "3e-36",
    "1000",
    "4000.0",
    "9223372036854775808",
    "-9223372036854775808",
    "18446744073709551616000",
    "340282366920938463463374607431768211454",
];

/// The runtime's `multipleOf` of `d`, as a schema writes it.
fn multiple_schema(d: &str) -> Schema<'static> {
    let reg: &'static mut Registry = Box::leak(Box::new(Registry::new()));
    let text = format!("{{\"multipleOf\": {d}}}");
    let root = reg
        .add(
            "https://json-schema-check.invalid/multiple.json",
            text.as_bytes(),
        )
        .unwrap();
    let reg: &'static Registry = reg;
    Schema::compile(reg, root).unwrap()
}

#[test]
fn multiple_of_prepared_divisors() {
    let mut checked = 0;
    let dividends: Vec<String> = DIVIDENDS
        .iter()
        .map(|s| s.to_string())
        .chain((0..60).map(|k| format!("{}", k * 5 - 40)))
        .chain((0..60).map(|k| format!("{}.{}", k * 3 - 90, k % 10)))
        .collect();
    let divisors = DECIMALS
        .iter()
        .map(|&(t, m, e)| (t, Some((m, e)), None))
        .chain(INTEGERS.iter().map(|&(t, d)| (t, None, Some(d))));
    for (text, dec, int) in divisors {
        let schema = multiple_schema(text);
        let written = doc(text, true);
        let orig = rt::num(written.root()).unwrap();
        for n in &dividends {
            for kept in [false, true] {
                let d = doc(n, kept);
                let x = rt::num(d.root()).unwrap();
                let exact = json_schema_check::num::is_multiple_of(&x, &orig);
                assert_eq!(
                    exact,
                    schema.is_valid(d.root()),
                    "{n} by {text}: the premise"
                );
                let ours = match (dec, int) {
                    (Some((m, e)), _) => rt::multiple_dec(&x, m, e, &orig),
                    (_, Some(i)) => rt::multiple_int(&x, i, &orig),
                    _ => unreachable!(),
                };
                assert_eq!(ours, exact, "{n} (literals kept: {kept}) by {text}");
                checked += 1;
            }
        }
    }
    eprintln!("multipleOf: {checked} numbers by prepared divisors, as the runtime decides");
}

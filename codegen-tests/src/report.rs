//! A generated module's validator as its three functions, and its reports
//! against the runtime's (`CODEGEN.md`, step 10.4): `validate` and
//! `validate_with` return what the runtime's `Schema` returns, whichever of
//! the two decided.

use std::fmt::Write as _;

use json_schema_check::codegen::rt::Value;
use json_schema_check::{Options, Output, Schema};

/// A generated module's `Validator`: `is_valid`, `validate` and
/// `validate_with`, each on a validator made for the call.
#[derive(Clone, Copy)]
pub struct Generated {
    pub is_valid: for<'a> fn(Value<'a>) -> bool,
    pub validate: for<'a> fn(Value<'a>) -> Output<'static, 'a>,
    pub validate_with: for<'a> fn(Value<'a>, Options) -> Output<'static, 'a>,
}

/// Every `Options` there is.
pub const ALL_OPTIONS: [Options; 4] = [
    Options {
        all_errors: true,
        formats: false,
    },
    Options {
        all_errors: false,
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
];

/// All a result says: the verdict, every error's four fields, every
/// annotation's. Of more than 64 errors, their number and some 32 spread over
/// them: an instance nested to the depth bound can fail at every level, each
/// error's path as long as its level (2,049 errors, 44 MB, in one of the
/// differential's cases).
pub fn render(o: &Output<'_, '_>) -> String {
    let mut s = format!("valid {}, errors {}\n", o.valid, o.errors.len());
    let step = if o.errors.len() > 64 {
        o.errors.len() / 32
    } else {
        1
    };
    for e in o.errors.iter().step_by(step).chain(o.errors.last()) {
        let _ = writeln!(
            s,
            "{} | {} | {} | {}",
            e.instance_location(),
            e.keyword_location(),
            e.absolute_keyword_location(),
            e.message()
        );
    }
    for f in &o.formats {
        let _ = writeln!(s, "{f:?}");
    }
    s
}

/// Where the module's results for `v` are not the runtime's, if anywhere:
/// `is_valid`, `validate`, and `validate_with` under every `Options`; or
/// where its `is_valid` and a result of its own disagree. With `twice`, `v`
/// may write a key twice, which no document the validator parses does
/// (`registry::parse`): there the runtime's own `is_valid` and its
/// `validate_with` with annotations can disagree (an `if` decided by a tag
/// reads the first member, one evaluated for its annotations every member),
/// and generated code is asked to be the runtime's, no more.
pub fn differs(g: &Generated, s: &Schema<'_>, v: Value<'_>, twice: bool) -> Option<String> {
    compare(g, s, v, twice).err()
}

/// [`differs`], or the number of errors `v` has, so that a caller with many
/// instances that fail at thousands of levels can tell when it has compared
/// enough of them.
pub fn compare(g: &Generated, s: &Schema<'_>, v: Value<'_>, twice: bool) -> Result<usize, String> {
    let verdict = (g.is_valid)(v);
    if verdict != s.is_valid(v) {
        return Err(format!("is_valid: generated {verdict}"));
    }
    let with = ALL_OPTIONS.map(|o| (Some(o), (g.validate_with)(v, o), s.validate_with(v, o)));
    let results = std::iter::once((None, (g.validate)(v), s.validate(v))).chain(with);
    let mut errors = 0;
    for (opts, got, want) in results {
        errors = errors.max(want.errors.len());
        let what = || opts.map_or("validate".into(), |o| format!("validate_with {o:?}"));
        if got.valid != verdict && !(twice && opts.is_some_and(|o| o.formats)) {
            return Err(format!(
                "{}: valid {}, is_valid {verdict}",
                what(),
                got.valid
            ));
        }
        // Nothing to say on either side, as of most valid instances.
        if [&got, &want].map(|o| o.valid && o.errors.is_empty() && o.formats.is_empty())
            == [true; 2]
        {
            continue;
        }
        let (got, want) = (render(&got), render(&want));
        if got != want {
            return Err(format!("{}:\n{got}not the runtime's:\n{want}", what()));
        }
    }
    Ok(errors)
}

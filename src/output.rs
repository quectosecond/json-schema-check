//! What validation reports: each failed assertion as a lightweight record
//! whose texts are built only when they are read, `format` annotations, and
//! JSON Schema 2020-12's standard output formats (Decision 2026-11-04,
//! `PLAN.md`, "Errors in every-error mode").
//!
//! An error holds where it failed (the keyword path through the schema as
//! evaluated, the instance path, the subschema whose keyword failed), which
//! rule failed, and the values its message needs. Its message and its three
//! locations are made from those when asked for, and are the texts the
//! validator has always reported (`tests/golden.rs` pins them).

use core::fmt;

use smalti_json::{ObjectWriter, Value};

use crate::num::Num;
use crate::pointer;
use crate::program::{Program, SubId};
use crate::schema::types;
use crate::validate::{Output, MAX_DEPTH};

/// A segment of an error's path, which holds the keyword path's segments
/// (`Keyword`, `KeywordIndex`) and the instance path's (`Key`, `Index`) in
/// the order evaluation entered them; each location takes its own.
#[derive(Clone, Copy, Debug)]
pub(crate) enum PathSeg<'s, 'i> {
    Keyword(&'s str),
    KeywordIndex(u32),
    Key(&'i str),
    Index(u32),
}

/// Which rule failed, with what its message needs.
#[derive(Clone, Debug)]
pub(crate) enum Rule<'s, 'i> {
    /// The schema `false`.
    False,
    /// [`MAX_DEPTH`] reached.
    Depth,
    /// Validation stopped at the first failure without reporting it.
    NotValid,
    Type {
        expected: u8,
        got: &'static str,
    },
    /// In [`Program::consts`].
    Const(u32),
    /// In [`Program::enums`].
    Enum(u32),
    Not,
    /// A numeric bound of [`Program::nums`]' entry `spec`: 0 `maximum`, 1
    /// `exclusiveMaximum`, 2 `minimum`, 3 `exclusiveMinimum`.
    Bound {
        spec: u32,
        which: u8,
        n: Num<'static>,
    },
    MultipleOf {
        spec: u32,
        n: Num<'static>,
    },
    MaxLength {
        len: u64,
        max: u64,
    },
    MinLength {
        len: u64,
        min: u64,
    },
    /// In [`Program::pats`].
    Pattern(u32),
    MaxItems {
        len: u64,
        max: u64,
    },
    MinItems {
        len: u64,
        min: u64,
    },
    Unique(usize, usize),
    /// `contains` without `minContains`: no item matched.
    Contains,
    MinContains {
        count: u64,
        min: u64,
    },
    MaxContains {
        count: u64,
        max: u64,
    },
    MaxProperties {
        len: u64,
        max: u64,
    },
    MinProperties {
        len: u64,
        min: u64,
    },
    /// Slots of [`Program::objs`]' entry `spec`.
    Required {
        spec: u32,
        missing: Box<[u32]>,
    },
    DependentRequired {
        spec: u32,
        name: u32,
        missing: Box<[u32]>,
    },
    /// `anyOf` or `oneOf` with no match: the number of subschemas, and the
    /// first error of each that reported one; of none where such errors
    /// nest too deep or are too many (`validate.rs`, `MAX_REASONS`).
    NoneMatch {
        n: usize,
        why: Vec<(usize, ValidationError<'s, 'i>)>,
    },
    /// `oneOf` with more than one match.
    ManyMatch(Box<[usize]>),
}

/// One failed assertion. Its message and locations are built when read:
/// [`message`](Self::message), [`instance_location`](Self::instance_location),
/// [`keyword_location`](Self::keyword_location),
/// [`absolute_keyword_location`](Self::absolute_keyword_location). It
/// borrows the compiled schema (`'s`) and the instance (`'i`).
#[derive(Clone)]
pub struct ValidationError<'s, 'i> {
    pub(crate) program: &'s Program<'s>,
    /// The subschema whose keyword failed.
    pub(crate) at: SubId,
    /// The keyword that failed; empty for the subschema itself (`false`,
    /// the depth bound, the stop at the first failure).
    pub(crate) keyword: &'static str,
    /// The keyword path's and the instance path's segments, in the order
    /// evaluation entered them, as the evaluator kept them: an error is made
    /// with one copy, and its locations tell the two apart when read.
    pub(crate) path: Box<[PathSeg<'s, 'i>]>,
    /// The property name a `propertyNames` error is about: its instance
    /// location is the object's, and its message names it.
    pub(crate) name: Option<&'i str>,
    pub(crate) rule: Rule<'s, 'i>,
}

impl<'s, 'i> ValidationError<'s, 'i> {
    /// The failed keyword (`type`, `required`, ...); empty when the
    /// subschema itself fails (the schema `false`, the depth bound).
    pub fn keyword(&self) -> &str {
        self.keyword
    }

    /// A JSON Pointer to the failing value in the instance.
    pub fn instance_location(&self) -> String {
        let mut s = String::new();
        for seg in &self.path {
            match seg {
                PathSeg::Key(k) => pointer::push_token(&mut s, k),
                PathSeg::Index(i) => pointer::push_token(&mut s, &i.to_string()),
                PathSeg::Keyword(_) | PathSeg::KeywordIndex(_) => {}
            }
        }
        s
    }

    /// The failed keyword's path through the schema as evaluated (`$ref`
    /// included), as a JSON Pointer.
    pub fn keyword_location(&self) -> String {
        let mut s = String::new();
        for seg in &self.path {
            match seg {
                PathSeg::Keyword(k) => pointer::push_token(&mut s, k),
                PathSeg::KeywordIndex(i) => pointer::push_token(&mut s, &i.to_string()),
                PathSeg::Key(_) | PathSeg::Index(_) => {}
            }
        }
        if !self.keyword.is_empty() {
            pointer::push_token(&mut s, self.keyword);
        }
        s
    }

    /// The failed keyword's absolute location: its schema resource's URI
    /// and a JSON Pointer within it.
    pub fn absolute_keyword_location(&self) -> String {
        let mut s = self.program.abs[self.at as usize].clone();
        if !self.keyword.is_empty() {
            pointer::push_token(&mut s, self.keyword);
        }
        s
    }

    /// What failed, in words.
    pub fn message(&self) -> String {
        let m = self.rule_message();
        match self.name {
            Some(key) => format!("property name {key:?}: {m}"),
            None => m,
        }
    }

    /// It says that the depth bound was met, itself or in a first error it
    /// names (`anyOf`, `oneOf`), which a list and not recursion follows, as
    /// they nest as deep as the evaluation did.
    pub(crate) fn is_depth(&self) -> bool {
        let mut errors = vec![self];
        while let Some(e) = errors.pop() {
            match &e.rule {
                Rule::Depth => return true,
                Rule::NoneMatch { why, .. } => errors.extend(why.iter().map(|(_, e)| e)),
                _ => {}
            }
        }
        false
    }

    fn rule_message(&self) -> String {
        let p = self.program;
        match &self.rule {
            Rule::False => "no value is valid against the schema `false`".into(),
            Rule::Depth => {
                format!("evaluation nested deeper than {MAX_DEPTH} (a reference loop?)")
            }
            Rule::NotValid => "the instance is not valid".into(),
            Rule::Type { expected, got } => {
                format!("expected {}, got {got}", types::names(*expected))
            }
            Rule::Const(i) => format!("expected {}", show(p.consts[*i as usize].1)),
            Rule::Enum(i) => {
                let all = &p.enums[*i as usize].all;
                let list: Vec<String> = all.iter().take(5).map(|&x| show(x)).collect();
                let more = if all.len() > 5 { ", ..." } else { "" };
                format!("expected one of {}{more}", list.join(", "))
            }
            Rule::Not => "matches the subschema of `not`".into(),
            Rule::Bound { spec, which, n } => {
                let s = &p.nums[*spec as usize];
                let (b, what) = match which {
                    0 => (&s.max, "is greater than the maximum"),
                    1 => (&s.exmax, "is not less than"),
                    2 => (&s.min, "is less than the minimum"),
                    _ => (&s.exmin, "is not greater than"),
                };
                let b = b.as_ref().expect("a reported bound is present");
                format!("{} {what} {}", show_num(n), show_num(b))
            }
            Rule::MultipleOf { spec, n } => {
                let (_, d) = p.nums[*spec as usize]
                    .mult
                    .as_ref()
                    .expect("a reported multipleOf is present");
                format!("{} is not a multiple of {}", show_num(n), show_num(d))
            }
            Rule::MaxLength { len, max } => format!("is {len} characters long, more than {max}"),
            Rule::MinLength { len, min } => format!("is {len} characters long, fewer than {min}"),
            Rule::Pattern(i) => format!("does not match the pattern {:?}", p.pats[*i as usize].0),
            Rule::MaxItems { len, max } => format!("has {len} items, more than {max}"),
            Rule::MinItems { len, min } => format!("has {len} items, fewer than {min}"),
            Rule::Unique(i, j) => format!("items {i} and {j} are equal"),
            Rule::Contains => "no item matches the subschema of `contains`".into(),
            Rule::MinContains { count, min } => {
                format!("{count} items match `contains`, fewer than minContains {min}")
            }
            Rule::MaxContains { count, max } => {
                format!("{count} items match `contains`, more than {max}")
            }
            Rule::MaxProperties { len, max } => format!("has {len} properties, more than {max}"),
            Rule::MinProperties { len, min } => format!("has {len} properties, fewer than {min}"),
            Rule::Required { spec, missing } => format!(
                "missing required properties: {}",
                names(&p.objs[*spec as usize].names, missing)
            ),
            Rule::DependentRequired {
                spec,
                name,
                missing,
            } => {
                let names_ = &p.objs[*spec as usize].names;
                let name = &names_[*name as usize];
                format!(
                    "property {name:?} requires missing properties: {}",
                    names(names_, missing)
                )
            }
            Rule::NoneMatch { n, why } => {
                let parts: Vec<String> = why
                    .iter()
                    .map(|(i, e)| {
                        let loc = e.instance_location();
                        let at = if loc.is_empty() {
                            String::new()
                        } else {
                            format!(" at {loc}")
                        };
                        format!("[{i}] {}{at}", e.message())
                    })
                    .collect();
                let why = if parts.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", parts.join("; "))
                };
                format!("matches none of the {n} subschemas{why}")
            }
            Rule::ManyMatch(matched) => {
                format!(
                    "matches more than one subschema (indices {:?})",
                    &matched[..]
                )
            }
        }
    }

    /// The same error under another instance lifetime, its path below
    /// `above` (keyword segments). Only for an error whose path holds no
    /// instance segment and that names no property, which every error about
    /// a property name (a string, evaluated in a document of its own) is;
    /// nested errors are moved along, below `above` too.
    #[cold]
    pub(crate) fn rebase<'j>(self, above: &[PathSeg<'s, 'j>]) -> ValidationError<'s, 'j> {
        debug_assert!(self.name.is_none());
        let mut path: Vec<PathSeg<'s, 'j>> = Vec::with_capacity(above.len() + self.path.len());
        path.extend_from_slice(above);
        path.extend(self.path.iter().map(|s| match *s {
            PathSeg::Keyword(k) => PathSeg::Keyword(k),
            PathSeg::KeywordIndex(i) => PathSeg::KeywordIndex(i),
            // A string has no members: a name's path holds no instance
            // segment.
            PathSeg::Key(_) | PathSeg::Index(_) => {
                unreachable!("no instance path in a property name's error")
            }
        }));
        let path = path.into_boxed_slice();
        let rule = match self.rule {
            Rule::False => Rule::False,
            Rule::Depth => Rule::Depth,
            Rule::NotValid => Rule::NotValid,
            Rule::Type { expected, got } => Rule::Type { expected, got },
            Rule::Const(i) => Rule::Const(i),
            Rule::Enum(i) => Rule::Enum(i),
            Rule::Not => Rule::Not,
            Rule::Bound { spec, which, n } => Rule::Bound { spec, which, n },
            Rule::MultipleOf { spec, n } => Rule::MultipleOf { spec, n },
            Rule::MaxLength { len, max } => Rule::MaxLength { len, max },
            Rule::MinLength { len, min } => Rule::MinLength { len, min },
            Rule::Pattern(i) => Rule::Pattern(i),
            Rule::MaxItems { len, max } => Rule::MaxItems { len, max },
            Rule::MinItems { len, min } => Rule::MinItems { len, min },
            Rule::Unique(i, j) => Rule::Unique(i, j),
            Rule::Contains => Rule::Contains,
            Rule::MinContains { count, min } => Rule::MinContains { count, min },
            Rule::MaxContains { count, max } => Rule::MaxContains { count, max },
            Rule::MaxProperties { len, max } => Rule::MaxProperties { len, max },
            Rule::MinProperties { len, min } => Rule::MinProperties { len, min },
            Rule::Required { spec, missing } => Rule::Required { spec, missing },
            Rule::DependentRequired {
                spec,
                name,
                missing,
            } => Rule::DependentRequired {
                spec,
                name,
                missing,
            },
            Rule::NoneMatch { n, why } => Rule::NoneMatch {
                n,
                why: why.into_iter().map(|(i, e)| (i, e.rebase(above))).collect(),
            },
            Rule::ManyMatch(m) => Rule::ManyMatch(m),
        };
        ValidationError {
            program: self.program,
            at: self.at,
            keyword: self.keyword,
            path,
            name: None,
            rule,
        }
    }
}

impl fmt::Display for ValidationError<'_, '_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message())
    }
}

impl fmt::Debug for ValidationError<'_, '_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ValidationError")
            .field("instance_location", &self.instance_location())
            .field("keyword_location", &self.keyword_location())
            .field(
                "absolute_keyword_location",
                &self.absolute_keyword_location(),
            )
            .field("message", &self.message())
            .finish()
    }
}

/// Equal when everything they report is equal.
impl PartialEq for ValidationError<'_, '_> {
    fn eq(&self, other: &Self) -> bool {
        self.instance_location() == other.instance_location()
            && self.keyword_location() == other.keyword_location()
            && self.absolute_keyword_location() == other.absolute_keyword_location()
            && self.message() == other.message()
    }
}

impl Eq for ValidationError<'_, '_> {}

fn names(names: &[Box<str>], slots: &[u32]) -> String {
    let v: Vec<&str> = slots.iter().map(|&s| &*names[s as usize]).collect();
    v.join(", ")
}

/// Short display of a value for messages.
fn show(v: Value<'_>) -> String {
    let s = v.to_json();
    if s.chars().count() > 60 {
        let cut: String = s.chars().take(57).collect();
        format!("{cut}...")
    } else {
        s
    }
}

/// A number for a message: an integer as itself, a float as its `f64`'s
/// shortest spelling when that is its value (or no literal is known), any
/// other literal as written.
fn show_num(n: &Num<'_>) -> String {
    match n {
        Num::Int(i) => i.to_string(),
        Num::Lit(f, t) if !crate::num::short_literal(t, *f) => t.to_string(),
        Num::Float(f) | Num::Lit(f, _) => {
            let mut out = Vec::new();
            smalti_json::write_f64(*f, &mut out);
            String::from_utf8(out).expect("the writers write UTF-8")
        }
    }
}

/// JSON Schema 2020-12's standard output formats (its core
/// specification, "Output Formatting"; the JSON-Schema-Test-Suite's
/// `output-tests/draft2020-12/output-schema.json` describes them). Of the
/// four, the specification asks for at least one of "flag", "basic" and
/// "detailed"; these two are implemented (Decision 2026-11-05,
/// `PLAN.md`), and another may be added, so a `match` on it needs a `_` arm.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Format {
    /// `{"valid": ...}` and nothing else.
    Flag,
    /// One output unit for the instance, holding a flat list of units: one
    /// per error, or, for a valid instance, one per `format` annotation
    /// collected.
    Basic,
}

impl Output<'_, '_> {
    /// Writes the result in a standard output format, as one JSON object.
    pub fn write_standard(&self, format: Format, out: &mut Vec<u8>) {
        let mut o = ObjectWriter::new(out);
        o.bool("valid", self.valid);
        if format == Format::Flag {
            return;
        }
        o.str("keywordLocation", "").str("instanceLocation", "");
        if !self.valid {
            let mut errs = o.array("errors");
            for e in &self.errors {
                errs.object()
                    .bool("valid", false)
                    .str("keywordLocation", &e.keyword_location())
                    .str("absoluteKeywordLocation", &e.absolute_keyword_location())
                    .str("instanceLocation", &e.instance_location())
                    .str("error", &e.message());
            }
        } else if !self.formats.is_empty() {
            let mut anns = o.array("annotations");
            for f in &self.formats {
                anns.object()
                    .bool("valid", true)
                    .str("keywordLocation", &f.keyword_location)
                    .str("absoluteKeywordLocation", &f.absolute_keyword_location)
                    .str("instanceLocation", &f.instance_location)
                    .str("annotation", &f.format);
            }
        }
    }
}

impl Default for Format {
    /// "basic": the form that lists every error.
    fn default() -> Format {
        Format::Basic
    }
}

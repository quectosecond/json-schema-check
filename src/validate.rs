//! Validating an instance against a compiled [`Schema`]: the evaluator
//! that runs its `Program` (`program.rs`).
//!
//! Errors carry three locations, as JSON Schema's output formats name
//! them: the instance location (a JSON Pointer into the instance), the
//! keyword location (the path through the schema as evaluated, `$ref`
//! included), and the absolute keyword location (`uri#pointer`).
//!
//! **One evaluator, compiled twice** (`Cx<E>`): for the verdict
//! ([`Schema::is_valid`]), which keeps no location, builds no message and
//! stops at the first failure, and for reports ([`Schema::validate`],
//! [`Schema::validate_with`]), which build an error only when one is
//! reported. Inside `anyOf`, `oneOf`, `not`, `if` and `contains` nothing
//! is reported (the evaluation is muted). There the reporting evaluator
//! decides a small subschema itself, as the verdict does, and hands a
//! schema object or a `$ref` alone to the verdict's evaluator, which
//! shares its depth and its dynamic scope (`Cx::eval_muted`); while
//! `format` annotations are collected it evaluates every muted subschema
//! itself, as annotations need.
//!
//! **Annotations** drive `unevaluatedItems` and `unevaluatedProperties`
//! only: a subschema with one of them records which members or items its
//! keywords and its in-place subschemas evaluated, and a failed
//! subschema's record is dropped, as the specification says. Elsewhere
//! nothing is recorded, and `anyOf` and `contains` stop at the first match.
//! `format` is reported as an annotation only (draft 2020-12's
//! format-annotation vocabulary), when asked for; then every applicator
//! is evaluated in full, as annotations need.
//!
//! **What is reported is the tree's evaluator's output, unchanged**
//! (`tests/golden.rs` pins it): the same errors with the same messages and
//! locations, in the same order, and the same annotations. Where the
//! program evaluates in another order than the tree did (cheap assertions
//! before `$ref`; an object's members before `required`), the report puts
//! the errors and annotations back in the tree's order. Within a
//! subschema the ops run in the order of their errors but for a `$ref`
//! or `$dynamicRef` beside a `type`, `const` or `enum`
//! (`program::REORDER`): only such a subschema's reporting run marks
//! where each op's errors start, to put them back.
//!
//! **Small subschemas take no frame** (`program::Kind`): `true`, `false`,
//! `{}`, assertions alone and a `$ref` alone are decided by `small`,
//! within the depth bound as a frame would be; `eval` reads the kind
//! before it saves a register, so that neither pays for the other's
//! entry, and its callers are compiled as they were. While errors are
//! reported, a subschema of assertions alone keeps its path only once
//! one of its ops fails (`scalar_kept`). The root, unless it is `true`
//! or `false`, which the entry points decide before an evaluator is
//! built, always takes a frame.
//!
//! **Two calls a schema object:** its frame, with the loop over its ops
//! in it (`framed`; the root's inlined in the entry points), and `op`
//! for each op (a frame below the root checks a leading `type` itself,
//! in both evaluators); with every error too, the reporting loop inlined in
//! the frame (`run_reporting`). In the reporting evaluator each caller
//! makes `child`'s first checks itself (`child_reporting`: a subschema
//! that is only `type`, an evaluation while nothing is reported), and
//! only a schema object or `$ref` alone whose path is kept takes a call
//! before its frame (`kept`).
//!
//! **An object's members are checked against one word each.** Where an
//! object's members and `required` alone decide it (`program::Plain`),
//! nothing is recorded for `unevaluatedProperties` and the depth bound is
//! far, a pass of its own reads beside each name, as it finds it, what the
//! member's value is checked against (`program::LEAVES`): its type, decided
//! there, or the subschema to evaluate and how (`object_quick_plain`,
//! `object_required_plain`, `object_in_order_plain`). Every other object
//! takes the passes that read each keyword as they meet it
//! (`object_quick_narrow` and so on), which decide the same.
//!
//! **A keyword's code is a function of its own.** `op` only chooses: it
//! leaves for the op's function by a jump, so that an op pays for what
//! its own keyword needs, not for the registers and the stack of the
//! largest. It names the kinds a validation runs most by their own
//! functions (`type`, the counts, `$ref`, the item and the member
//! keywords) and every other kind through a function that only passes
//! on (`pass_on!`), so that those kinds' functions lie apart. The kinds
//! of `program::Op` are declared in the order in which `op` refers to
//! those functions, which in a build linked as one module is the order
//! they lie in: what a validation runs most lies together, each
//! evaluator's in one piece, and the other kinds' functions after it.
//! `op`'s match names all the kinds one by one, which keeps it one
//! indirect jump on aarch64 too, where LLVM builds a jump table only
//! for 13 or more runs of cases (`METRICS.md`, round 17).

use core::cmp::Ordering;

use smalti_json::{Value, ValueType};

use crate::num::Num;
use crate::output::{PathSeg, Rule};
use crate::pointer;
use crate::program::{
    ArrSpec, Branch, Ints, Kind, NumSpec, ObjSpec, Op, Plain, Program, StrSpec, Sub, SubId,
    TagTest, ASSERTS, EXACT_DEPTH, HOP, ID, LEAVES, MAX_RUN, NONE, ONE_FAILS, ONE_HOLDS, ONE_WHOLE,
    PATTERNS, PLAIN_REPORT, PLAIN_VERDICT, WHOLE, WHOLE_FIRST, WINDOW,
};
use crate::schema::{types, Schema};

pub use crate::output::ValidationError;

/// A `format` that applied to a value of a valid instance. `format` is an
/// annotation: the value was not checked against it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormatAnnotation {
    /// A JSON Pointer to the value in the instance.
    pub instance_location: String,
    /// The `format` keyword's path through the schema as evaluated (`$ref`
    /// included), as a JSON Pointer.
    pub keyword_location: String,
    /// The `format` keyword's absolute location: its schema resource's URI
    /// and a JSON Pointer within it.
    pub absolute_keyword_location: String,
    /// The format's name (`date-time`, `email`, ...).
    pub format: String,
}

/// The result of validating one instance. Its errors borrow the compiled
/// schema (`'s`) and the instance (`'i`).
#[derive(Clone, Debug, Default)]
pub struct Output<'s, 'i> {
    /// The verdict.
    pub valid: bool,
    /// What failed; empty for a valid instance, never for an invalid one.
    pub errors: Vec<ValidationError<'s, 'i>>,
    /// The `format` annotations of a valid instance, if
    /// [`Options::formats`] asked for them.
    pub formats: Vec<FormatAnnotation>,
}

/// How validation reports.
#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// Collect every error (false: stop at the first failure, report one).
    pub all_errors: bool,
    /// Collect `format` annotations.
    pub formats: bool,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            all_errors: true,
            formats: false,
        }
    }
}

/// How deep evaluation may nest (subschemas within subschemas, through
/// `$ref`), so that a schema that refers to itself without consuming the
/// instance (`{"$ref": "#"}`) fails instead of overflowing the stack. The
/// command line runs validation on a thread with a large stack.
///
/// **Past the bound no instance is valid.** A schema object nested this
/// deep is cut off: it is not evaluated, and whether the instance satisfies
/// it is not known. It counts as failed where it stands, which `not`,
/// `oneOf`, `if` or `contains` could turn into success; so an instance
/// whose evaluation cut a subschema off anywhere is invalid, whatever the
/// evaluation came to, and [`Schema::validate`] reports the bound.
///
/// The evaluation meant is [`Schema::is_valid`]'s, which stops where a
/// keyword is decided. So the rule never calls an invalid instance valid,
/// but it refuses some that are valid whatever the subschema cut off would
/// have said: `{"anyOf": [A, true]}` where `A` is cut off, though not
/// `{"anyOf": [true, A]}`, where `A` is never evaluated. Every way to
/// validate gives this verdict ([`Schema::validate_with`]'s annotations and
/// errors, the output formats), but for a generated module's (`codegen`) in
/// one case: where generated code decides an instance without coming near
/// the bound, its answer stands, which is right, though the evaluation
/// here, in another order, may have met the bound and refused.
///
/// The bound limits the depth of an evaluation, not its time.
/// [`Schema::is_valid`] stops at the first subschema cut off, but
/// [`Schema::validate`] goes on, for every error: on a loop that branches,
/// `{"allOf": [{"$ref": "#"}, {"$ref": "#"}]}` or the same under `anyOf`
/// or `oneOf`, it had not ended after five seconds, when it was stopped.
/// A schema has to be trusted.
pub const MAX_DEPTH: usize = 4096;

impl<'r> Schema<'r> {
    /// Validates `instance`, collecting every error.
    pub fn validate<'s, 'i>(&'s self, instance: Value<'i>) -> Output<'s, 'i> {
        self.report(instance, Options::default())
    }

    /// True if `instance` is valid; stops at the first failure.
    ///
    /// A `true` or `false` root is decided before an evaluator is built:
    /// with the root's frame and its loop over the ops inlined here, a
    /// boolean root decided by the evaluator ran through the evaluator's
    /// cleanup, a dozen loads and tests for nothing (`METRICS.md`, round
    /// 15: `kw/boolean_false` 10% slower on the Cortex-A73).
    pub fn is_valid(&self, instance: Value<'_>) -> bool {
        let p = &self.program;
        let kind = p.subs[p.root as usize].kind;
        if !kind.is_object() {
            return kind == Kind::True;
        }
        let mut cx = Cx::<'_, 'r, '_, false>::new(p, 0, false);
        let valid = cx.root(instance);
        let cut = cx.cut;
        cx.end();
        // Nothing that rests on a subschema cut off is valid ([`MAX_DEPTH`]).
        valid && !cut
    }

    /// Validates `instance` as `opts` say: with errors or `format`
    /// annotations by the reporting evaluator, for the verdict alone as
    /// [`Self::is_valid`] does.
    ///
    /// With [`Options::all_errors`] off, validation stops at the first
    /// failure, and an invalid instance has one error, at the root, which
    /// says only that it is invalid.
    pub fn validate_with<'s, 'i>(&'s self, instance: Value<'i>, opts: Options) -> Output<'s, 'i> {
        // In a build linked as one module a function lies where it is first
        // referred to, and what the last-named of a function refers to is
        // placed first. This function names the reporting side first, through
        // a function that only passes on (`reports`), and `is_valid` last: so
        // `is_valid` is followed by the verdict's evaluator, and then
        // `report`, the reporting entry, by the reporting one, each entry
        // beside the evaluator it enters (`METRICS.md`, round 17).
        if opts.all_errors || opts.formats {
            self.reports(instance, opts)
        } else {
            let valid = self.is_valid(instance);
            let mut errors = Vec::new();
            if !valid {
                errors.push(self.whole(Rule::NotValid));
            }
            Output {
                valid,
                errors,
                formats: Vec::new(),
            }
        }
    }

    /// [`Self::report`], for [`Self::validate_with`] alone: a function
    /// that refers to nothing else, so that `report` lies where this one
    /// is laid out, after the verdict's evaluator, and not where
    /// `validate_with` names it.
    #[inline(never)]
    fn reports<'s, 'i>(&'s self, instance: Value<'i>, opts: Options) -> Output<'s, 'i> {
        self.report(instance, opts)
    }

    /// The reporting evaluator's entry: [`Self::validate`] and
    /// [`Self::validate_with`] leave for it by a jump. One function out of
    /// line, so that it has one place, right before the evaluator it
    /// enters.
    #[inline(never)]
    fn report<'s, 'i>(&'s self, instance: Value<'i>, opts: Options) -> Output<'s, 'i> {
        let p = &self.program;
        let kind = p.subs[p.root as usize].kind;
        if !kind.is_object() {
            // `true` or `false`, decided before an evaluator is built, as
            // in `is_valid`: `false` fails as a whole, reported as the
            // evaluator reports it, or, muted, as one failure.
            let valid = kind == Kind::True;
            let mut errors = Vec::new();
            if !valid {
                let rule = if opts.all_errors {
                    Rule::False
                } else {
                    Rule::NotValid
                };
                errors.push(self.whole(rule));
            }
            return Output {
                valid,
                errors,
                formats: Vec::new(),
            };
        }
        // Muted from the start when only the verdict is wanted.
        let mute = u32::from(!opts.all_errors);
        let mut cx = Cx::<'s, 'r, 'i, true>::new(p, mute, opts.formats);
        let mut valid = cx.root(instance);
        let cut = cx.cut;
        let (mut errors, formats) = (cx.errors, cx.formats);
        if cut {
            valid = self.cut_off(instance, opts, &mut errors);
        }
        if !valid && errors.is_empty() {
            // Stopped at the first failure without collecting: say so once.
            errors.push(self.whole(Rule::NotValid));
        }
        Output {
            valid,
            errors,
            formats: if valid { formats } else { Vec::new() },
        }
    }

    /// The verdict where the reporting evaluator cut a subschema off
    /// ([`MAX_DEPTH`]): [`Self::is_valid`]'s, whose evaluation stops earlier
    /// (at an `anyOf`'s first match, where one that collects annotations
    /// goes on) and may not have met the bound. If the instance is refused,
    /// the errors say that the bound was met, one of them already or one
    /// more, for the root.
    ///
    /// Where the reporting evaluator cut nothing off, nor does `is_valid`'s
    /// evaluation, so it need not be asked: of every subschema it evaluates
    /// all that the verdict's evaluator does, and more. While it reports, it
    /// evaluates everything; muted, it hands over to the verdict's evaluator
    /// ([`Cx::hand_over`]), but while `format` annotations are collected,
    /// where it runs the ops in the same order, stops no earlier, and takes
    /// every member of an object ([`Cx::in_order_pass`]).
    #[cold]
    #[inline(never)]
    fn cut_off<'s, 'i>(
        &'s self,
        instance: Value<'i>,
        opts: Options,
        errors: &mut Vec<ValidationError<'s, 'i>>,
    ) -> bool {
        if self.is_valid(instance) {
            errors.clear();
            return true;
        }
        if opts.all_errors && !errors.iter().any(ValidationError::is_depth) {
            errors.push(self.whole(Rule::Depth));
        }
        false
    }

    /// An error of the root as a whole: `rule` is [`Rule::NotValid`] for
    /// an instance that failed with no error collected, [`Rule::False`]
    /// for the schema `false`, [`Rule::Depth`] for an evaluation that met
    /// the depth bound where nothing is reported.
    fn whole<'s, 'i>(&'s self, rule: Rule<'s, 'i>) -> ValidationError<'s, 'i> {
        let p = &self.program;
        ValidationError {
            program: p,
            at: p.root,
            keyword: "",
            path: Box::new([]),
            name: None,
            rule,
        }
    }
}

fn type_name(v: Value<'_>) -> &'static str {
    match v.value_type() {
        ValueType::Null => "null",
        ValueType::Bool => "boolean",
        ValueType::Number => {
            if Num::of(v).is_some_and(|n| n.is_integer()) {
                "integer"
            } else {
                "number"
            }
        }
        ValueType::String => "string",
        ValueType::Array => "array",
        ValueType::Object => "object",
        _ => "missing",
    }
}

/// The type bits `v` has: `bits & type_bits(v) != 0` exactly where
/// [`type_matches`]`(bits, v)`. Out of line: it is read once an `allOf`
/// ([`Cx::next_held`]).
#[inline(never)]
fn type_bits(v: Value<'_>) -> u8 {
    match v.value_type() {
        ValueType::Null => types::NULL,
        ValueType::Bool => types::BOOLEAN,
        ValueType::Object => types::OBJECT,
        ValueType::Array => types::ARRAY,
        ValueType::String => types::STRING,
        ValueType::Number if is_whole(v) => types::NUMBER | types::INTEGER,
        ValueType::Number => types::NUMBER,
        _ => 0,
    }
}

/// [`type_matches`] with an integer told by its value alone, as it was
/// before the node was read first: [`Cx::child_verdict`]'s test of a lone
/// `type`, which with the node read first grew the frame of
/// `object_required_narrow`, on the recursion path, by 16 bytes
/// (`METRICS.md`, round 62); and a dispatch's test of a branch's types
/// ([`Cx::ruled_out`], [`Cx::next_kept`]), where with the node read first
/// the reporting evaluator's `any_of_dispatched` retired 24 to 48% more
/// instructions on two schema.org schemas (`METRICS.md`, round 63).
#[inline]
fn type_matches_by_value(bits: u8, v: Value<'_>) -> bool {
    match v.value_type() {
        ValueType::Null => bits & types::NULL != 0,
        ValueType::Bool => bits & types::BOOLEAN != 0,
        ValueType::Object => bits & types::OBJECT != 0,
        ValueType::Array => bits & types::ARRAY != 0,
        ValueType::String => bits & types::STRING != 0,
        ValueType::Number => {
            bits & types::NUMBER != 0
                || (bits & types::INTEGER != 0 && Num::of(v).is_some_and(|n| n.is_integer()))
        }
        _ => false,
    }
}

/// Whether `v` has one of the types `bits` names, an integer told by its
/// node first ([`is_whole`]).
#[inline]
fn type_matches(bits: u8, v: Value<'_>) -> bool {
    match v.value_type() {
        ValueType::Null => bits & types::NULL != 0,
        ValueType::Bool => bits & types::BOOLEAN != 0,
        ValueType::Object => bits & types::OBJECT != 0,
        ValueType::Array => bits & types::ARRAY != 0,
        ValueType::String => bits & types::STRING != 0,
        ValueType::Number => {
            bits & types::NUMBER != 0 || (bits & types::INTEGER != 0 && is_whole(v))
        }
        _ => false,
    }
}

/// Whether the value of a member holds by its type alone, for a code from
/// `LEAVES` up (`program.rs`): one bit for `v`'s type, a string's first, as
/// most members are strings, and for a number where only integers hold its
/// value.
#[inline(always)]
fn type_holds(code: u32, v: Value<'_>) -> bool {
    if v.is_str() {
        return code & (1 << ValueType::String as u32) != 0;
    }
    let t = v.value_type();
    if code.wrapping_shr(t as u32) & 1 != 0 {
        return true;
    }
    code & WHOLE != 0 && matches!(t, ValueType::Number) && is_whole(v)
}

/// Whether the number `v` is an integer: a 64-bit one is told by its node
/// alone; any other by its value, out of line. `type`'s `integer` asks it
/// too ([`type_matches`], [`Cx::lead_typed`]): by the value first, it made
/// and dropped a number at every integer.
#[inline(always)]
fn is_whole(v: Value<'_>) -> bool {
    v.as_i64().is_some() || whole_by_value(v)
}

/// Whether a number that is no 64-bit integer is whole, by its value, out
/// of line ([`is_whole`]).
#[cold]
#[inline(never)]
fn whole_by_value(v: Value<'_>) -> bool {
    Num::of(v).is_some_and(|n| n.is_integer())
}

/// Whether a string's `maxLength` and `minLength` hold, decided as
/// [`Cx::string`] decides them.
#[inline(always)]
fn lengths_hold(spec: &StrSpec, text: &str) -> bool {
    if spec.min.is_none() && spec.max.is_none() {
        return true;
    }
    let bytes = text.len() as u64;
    if spec.max.is_none_or(|m| bytes <= m) && spec.min.is_none_or(|m| bytes.div_ceil(4) >= m) {
        return true;
    }
    let len = text.chars().count() as u64;
    spec.max.is_none_or(|m| len <= m) && spec.min.is_none_or(|m| len >= m)
}

/// How many different items [`first_duplicate`] finds with one key before it
/// sorts the array instead. Ordinary items share a key only if they are
/// equal, but for numbers that round to one `f64`.
const SAME_KEY: usize = 8;

/// The first pair of equal items, if any. Small arrays compare pairwise;
/// larger ones hash a canonical form of each item.
fn first_duplicate(arr: Value<'_>) -> Option<(usize, usize)> {
    use crate::equal::{canonical, equal, sorted_duplicate};
    let items: Vec<Value<'_>> = arr.array_iter().collect();
    if items.len() <= 16 {
        for i in 0..items.len() {
            for j in i + 1..items.len() {
                if equal(items[i], items[j]) {
                    return Some((i, j));
                }
            }
        }
        return None;
    }
    // Items with one key may still differ (`canonical`): each is compared
    // with every earlier item of its key, up to [`SAME_KEY`] of them.
    let mut seen: std::collections::HashMap<String, Vec<usize>> = std::collections::HashMap::new();
    for (j, it) in items.iter().enumerate() {
        let same = seen.entry(canonical(*it)).or_default();
        if let Some(&i) = same.iter().find(|&&i| equal(items[i], *it)) {
            return Some((i, j));
        }
        if same.len() == SAME_KEY {
            return sorted_duplicate(arr);
        }
        same.push(j);
    }
    None
}

/// A set of member or item positions: one word inline, more on the heap.
#[derive(Default)]
struct Bits {
    w0: u64,
    rest: Vec<u64>,
}

impl Bits {
    #[inline]
    fn set(&mut self, i: usize) {
        if i < 64 {
            self.w0 |= 1 << i;
        } else {
            let j = i / 64 - 1;
            if self.rest.len() <= j {
                self.rest.resize(j + 1, 0);
            }
            self.rest[j] |= 1 << (i % 64);
        }
    }

    #[inline]
    fn get(&self, i: usize) -> bool {
        if i < 64 {
            self.w0 >> i & 1 != 0
        } else {
            self.rest
                .get(i / 64 - 1)
                .is_some_and(|w| w >> (i % 64) & 1 != 0)
        }
    }

    fn set_all(&mut self, n: usize) {
        self.w0 |= if n >= 64 { u64::MAX } else { (1 << n) - 1 };
        for i in 64..n {
            self.set(i);
        }
    }

    fn merge(&mut self, o: &Bits) {
        self.w0 |= o.w0;
        if self.rest.len() < o.rest.len() {
            self.rest.resize(o.rest.len(), 0);
        }
        for (d, s) in self.rest.iter_mut().zip(&o.rest) {
            *d |= s;
        }
    }
}

/// The slots of an object's names that a pass over its members saw
/// (`required`, `dependentRequired`, `dependentSchemas`): [`Bits`], or
/// [`Word`] for a spec whose slots all lie below 64, which is nearly every
/// spec.
trait Seen: Default {
    /// One word, every slot below 64: the passes record each slot they
    /// find, tracked or not (an `or`), where a test of whether the spec
    /// tracks its slots would cost each member more.
    const WORD: bool;
    fn set(&mut self, i: usize);
    fn get(&self, i: usize) -> bool;
    /// `required` holds.
    fn required(&self, spec: &ObjSpec) -> bool;
}

impl Seen for Bits {
    const WORD: bool = false;
    #[inline]
    fn set(&mut self, i: usize) {
        Bits::set(self, i);
    }
    #[inline]
    fn get(&self, i: usize) -> bool {
        Bits::get(self, i)
    }
    #[inline]
    fn required(&self, spec: &ObjSpec) -> bool {
        spec.required.iter().all(|&r| self.get(r as usize))
    }
}

/// [`Seen`] in one word, for a spec with at most 64 names, or one that
/// reads no slot seen (`Bits` holds a vector beside its word, which each
/// object built and dropped).
#[derive(Default)]
struct Word(u64);

impl Seen for Word {
    const WORD: bool = true;
    #[inline]
    fn set(&mut self, i: usize) {
        self.0 |= 1u64.wrapping_shl(i as u32);
    }
    #[inline]
    fn get(&self, i: usize) -> bool {
        self.0.wrapping_shr(i as u32) & 1 != 0
    }
    /// One comparison with the spec's mask of `required`'s slots.
    #[inline]
    fn required(&self, spec: &ObjSpec) -> bool {
        self.0 & spec.required_mask == spec.required_mask
    }
}

/// The members and items of the current instance that were evaluated.
#[derive(Default)]
struct Ann {
    props: Bits,
    items: Bits,
}

impl Ann {
    fn merge(&mut self, o: &Ann) {
        self.props.merge(&o.props);
        self.items.merge(&o.items);
    }
}

/// A keyword path segment.
#[derive(Clone, Copy)]
enum KwSeg<'p> {
    Name(&'p str),
    Index(u32),
}

/// An instance path segment.
#[derive(Clone, Copy)]
enum Seg<'i> {
    Key(&'i str),
    Index(u32),
}

impl<'p> KwSeg<'p> {
    /// The segment as the evaluator's path keeps it ([`Cx::path`]).
    #[inline(always)]
    fn step<'i>(self) -> PathSeg<'p, 'i> {
        match self {
            KwSeg::Name(n) => PathSeg::Keyword(n),
            KwSeg::Index(i) => PathSeg::KeywordIndex(i),
        }
    }
}

impl<'i> Seg<'i> {
    /// The segment as the evaluator's path keeps it ([`Cx::path`]).
    #[inline(always)]
    fn step<'p>(self) -> PathSeg<'p, 'i> {
        match self {
            Seg::Key(k) => PathSeg::Key(k),
            Seg::Index(i) => PathSeg::Index(i),
        }
    }
}

/// Whether a segment of the evaluator's path is the keyword path's (else
/// the instance path's).
#[inline(always)]
fn is_keyword(s: &PathSeg<'_, '_>) -> bool {
    matches!(s, PathSeg::Keyword(_) | PathSeg::KeywordIndex(_))
}

/// The room a path keeps once it holds anything ([`Cx::kept_grow`]): a
/// validation's path seldom grows past it, so the path is allocated once
/// a validation, not grown four segments at a time.
const PATH_ROOM: usize = 32;

/// Container-valued members the verdict holds in a buffer until an
/// object's `required` and `dependentRequired` hold (`jsonschema` holds
/// four); past this many, they are found again by a second pass.
const DEFER: usize = 4;

/// A bit of [`Cx::depth`] that no depth reaches ([`Cx::refuse`]).
const PAST_BOUND: usize = 1 << (usize::BITS - 2);

/// How many levels deep an error names the reasons of the failed `anyOf`s
/// and `oneOf`s in it ([`Cx::why_not`]). Four is the least that leaves every
/// text of the test suite's failures and the tuning set's as it was without
/// an end (at three, three texts of the suite's draft 2019-09 lose their
/// innermost reasons). Four levels alone are no small bound where the
/// alternatives are many (60 kinds of node, each of the others, are 13
/// million at the fourth), so [`REASONS_LEFT`] bounds their number too.
const MAX_REASONS: u16 = 4;

/// How many subschemas an error's nested reasons are looked for in, all
/// levels past the first together: with the alternatives of its own `anyOf`
/// or `oneOf`, an error costs at most this many evaluations, and holds at
/// most this many errors.
const REASONS_LEFT: u16 = 1_000;

/// A level in [`Cx::reasons`].
const REASONS_LEVEL: u16 = 1 << 13;

/// What [`Cx::next_kept`] and [`Cx::next_held`] give past an `allOf`'s last
/// entry to evaluate: no subschema is [`NONE`].
const PAST: u64 = u64::MAX;

/// In the word [`Cx::next_held`] takes and gives: the entries' exact
/// conditions may be decided (no annotation wanted, no dynamic scope, the
/// depth bound far enough); carried from call to call.
const DIRECT: u64 = 1 << 63;

/// In the word [`Cx::next_held`] gives: the subschema is the entry's
/// `then`, its condition decided, to be evaluated one level deeper, where
/// the entry's frame would have evaluated it.
const THEN: u64 = 1 << 62;

/// The entry's index in the word [`Cx::next_held`] takes and gives, from
/// bit 40 (`program.rs`, `all_dispatch`, keeps lists shorter); bits 32 to
/// 39 hold the instance's [`type_bits`], carried.
const INDEX: u64 = (1 << 22) - 1;

/// The callers of the evaluator's `number` and `string`, each of which
/// takes a copy of its own: `number_op` and `string_op` (a subschema in a
/// frame), `scalar` (`number` alone in the verdict's evaluator: its strings
/// go to `string_op`), `scalar_kept` (`number` alone: its strings are
/// checked by `Cx::check`) and `scalar_report`; the last two copies only
/// check, reporting nothing, as `scalar_check`'s does, a copy of its own so
/// that `scalar_kept`'s stays in `scalar_kept`.
const OP: u8 = 0;
const SCALAR: u8 = 1;
const KEPT: u8 = 2;
const AGAIN: u8 = 3;
const MEMBER: u8 = 4;

/// [`Cx::lead_typed`]'s leading `type` for a subschema without one: every
/// type's bit, and one no `type` has.
const NO_LEAD: u8 = 0xff;

/// What [`Cx::scalar_kept`]'s check found of an op: it holds, or it fails,
/// and where its check is dear, what [`Cx::scalar_report`] reports of it
/// without running it again: a `pattern` that fails while the string's
/// lengths hold (the string's one error), and the first pair of equal
/// items that fails `uniqueItems`.
#[derive(Clone, Copy, PartialEq)]
enum Found {
    Holds,
    Fails,
    Pattern(u32),
    Duplicate(usize, usize),
}

impl Found {
    /// An op that holds or fails, with nothing more to say.
    #[inline(always)]
    fn of(holds: bool) -> Found {
        if holds {
            Found::Holds
        } else {
            Found::Fails
        }
    }
}

/// What [`Cx::scalar_check`] found of a member, in one word, so that a check
/// that holds, as most do, returns a register and its caller makes nothing
/// ready for a report: zero holds; else the kind of failure, whether its op
/// is the subschema's last for the instance, the op's place among those run,
/// and the pattern or the pair of equal items found.
#[derive(Clone, Copy, PartialEq)]
struct Check(u64);

impl Check {
    const HOLDS: Check = Check(0);
    /// A `type` and nothing else that fails.
    const TYPE: Check = Check::fails(0, Found::Fails, true);

    #[inline(always)]
    const fn fails(from: usize, found: Found, last: bool) -> Check {
        let (kind, what) = match found {
            Found::Pattern(pi) => (2, pi as u64),
            Found::Duplicate(a, b) if a < 1 << 28 && b < 1 << 28 => (3, (a | b << 28) as u64),
            // Pairs past 2^28 items are found again where they are reported.
            _ => (1, 0),
        };
        Check(kind | (last as u64) << 2 | (from as u64) << 3 | what << 8)
    }

    fn found(self) -> Found {
        let what = self.0 >> 8;
        match self.0 & 3 {
            2 => Found::Pattern(what as u32),
            3 => Found::Duplicate((what & ((1 << 28) - 1)) as usize, (what >> 28) as usize),
            _ => Found::Fails,
        }
    }

    fn last(self) -> bool {
        self.0 & 4 != 0
    }

    /// Below 32: a subschema runs at most `MAX_RUN` ops.
    fn from(self) -> usize {
        (self.0 >> 3 & 31) as usize
    }
}

/// What a [`Dispatch`](crate::program::Dispatch) rules out for one instance:
/// its branches' tests and the instance's tag value (`None`: no
/// dispatch).
type Ruling<'p, 'i> = Option<(&'p [Branch], Option<Value<'i>>)>;

/// The evaluator; `E`: errors and annotations may be reported (else the
/// verdict only).
struct Cx<'p, 'r, 'i, const E: bool> {
    p: &'p Program<'r>,
    depth: usize,
    /// Above zero: inside an applicator whose subschemas' errors are not
    /// reported (or the whole evaluation, for a verdict with annotations).
    mute: u32,
    /// `format` annotations are collected.
    fmt: bool,
    /// A subschema was cut off at the depth bound, here or in an evaluator
    /// this one started: no result stands on it ([`MAX_DEPTH`]). Set where
    /// that happens ([`Self::refuse`]) and read by the entry points alone.
    cut: bool,
    /// While the reasons of a failed `anyOf` or `oneOf` are looked for
    /// ([`Self::why_not`], which alone changes it): in how many such this
    /// one lies, times [`REASONS_LEVEL`], and how many subschemas the
    /// nested ones have taken of [`REASONS_LEFT`]. One number, so that it
    /// lies in the padding beside the flags.
    reasons: u16,
    /// The resources entered, outermost first (kept only if
    /// `Program::dynamic`).
    scope: Vec<u32>,
    errors: Vec<ValidationError<'p, 'i>>,
    formats: Vec<FormatAnnotation>,
    /// The keyword and instance paths, kept only while they can be read:
    /// their segments in one vector, in the order they were entered, which
    /// [`Self::report`] copies into an error as they are. (Kept as two
    /// vectors, a validation with every error allocated, grew and freed
    /// each: two allocations and two frees for every validation that kept
    /// a path, and a reallocation more at each four segments, about 6% of
    /// SchemaStore's valid instances' time with every error on Zen 3:
    /// `METRICS.md`, round 47.)
    path: Vec<PathSeg<'p, 'i>>,
}

/// A method of the evaluator that only passes on to another of the same
/// arguments, by a jump. `op` names each rarely run kind through one: in
/// a build linked as one module a function lies where it is first
/// referred to, so it is the pass-on, a jump long, that lies beside `op`,
/// and the kind's own function lies where the pass-on is laid out in its
/// turn, after everything the kinds a validation runs most need
/// (`METRICS.md`, round 17).
macro_rules! pass_on {
    ($name:ident => $target:ident($($arg:ident: $ty:ty),*)) => {
        #[inline(never)]
        fn $name(&mut self, $($arg: $ty),*) -> bool {
            self.$target($($arg),*)
        }
    };
}

impl<'p, 'r, 'i, const E: bool> Cx<'p, 'r, 'i, E> {
    fn new(p: &'p Program<'r>, mute: u32, fmt: bool) -> Self {
        Cx {
            p,
            depth: 0,
            mute,
            fmt,
            cut: false,
            reasons: 0,
            scope: Vec::new(),
            errors: Vec::new(),
            formats: Vec::new(),
            path: Vec::new(),
        }
    }

    /// The end of a verdict's evaluator ([`Schema::is_valid`]): its scope is
    /// dropped, and its report vectors, which nothing fills while `E` is
    /// false (every push is behind `reporting`, `fmt` or `tracking`), are
    /// left without a drop, as [`Self::resume`] leaves a muted one's. They
    /// hold no allocation (the debug assertions say so) and nothing reads
    /// them, so that their drops (seven tests of their lengths and
    /// capacities) are not left in `is_valid`, while the stores that build
    /// them are (eight on x86-64; `METRICS.md`, round 33): the keyword
    /// cases' verdict is 5 to 7% faster for it on each core (round 26).
    #[inline(always)]
    fn end(self) {
        let Cx {
            scope,
            errors,
            formats,
            path,
            ..
        } = self;
        drop(scope);
        debug_assert!(!E);
        debug_assert!(errors.capacity() == 0 && formats.capacity() == 0);
        debug_assert!(path.capacity() == 0);
        core::mem::forget((errors, formats, path));
    }

    /// The name a keyword was written as (`name`), which only a kept path
    /// reads: the verdict's evaluator (`E` false) keeps none, so it takes
    /// the 2020-12 name, and its code is the same whatever the drafts.
    #[inline(always)]
    fn written(name: impl FnOnce() -> &'static str, verdict: &'static str) -> KwSeg<'p> {
        KwSeg::Name(if E { name() } else { verdict })
    }

    /// Errors are reported here.
    #[inline(always)]
    fn reporting(&self) -> bool {
        E && self.mute == 0
    }

    /// `format` annotations are collected.
    #[inline(always)]
    fn fmt(&self) -> bool {
        E && self.fmt
    }

    /// The paths are kept: an error or an annotation may need them.
    #[inline(always)]
    fn tracking(&self) -> bool {
        E && (self.mute == 0 || self.fmt)
    }

    /// The verdict's evaluator for a muted evaluation inside this one: it
    /// shares this one's depth and its dynamic scope (taken, and given
    /// back by [`Self::resume`]); it reports nothing, collects nothing and
    /// keeps no path.
    #[inline(always)]
    fn quiet<'j>(&mut self) -> Cx<'p, 'r, 'j, false> {
        Cx {
            p: self.p,
            depth: self.depth,
            mute: 0,
            fmt: false,
            cut: false,
            // Nothing is reported there.
            reasons: 0,
            scope: std::mem::take(&mut self.scope),
            errors: Vec::new(),
            formats: Vec::new(),
            path: Vec::new(),
        }
    }

    /// The end of [`Self::quiet`]'s evaluation: the scope given back, at
    /// the depth it was taken at, and whether it met the depth bound. The
    /// verdict's evaluator writes to none of its other vectors
    /// (`reporting`, `fmt` and `tracking` are false there), which hold no
    /// allocation and so are forgotten, not dropped.
    #[inline(always)]
    fn resume<'j>(&mut self, q: Cx<'p, 'r, 'j, false>) {
        let Cx {
            depth,
            cut,
            scope,
            errors,
            formats,
            path,
            ..
        } = q;
        debug_assert!(depth & !PAST_BOUND == self.depth);
        debug_assert!(errors.capacity() == 0 && formats.capacity() == 0);
        debug_assert!(path.capacity() == 0);
        self.cut |= cut;
        self.scope = scope;
        std::mem::forget((errors, formats, path));
    }

    fn instance_location(&self) -> String {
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

    fn keyword_location(&self) -> String {
        let mut s = String::new();
        for t in &self.path {
            match t {
                PathSeg::Keyword(n) => pointer::push_token(&mut s, n),
                PathSeg::KeywordIndex(i) => pointer::push_token(&mut s, &i.to_string()),
                PathSeg::Key(_) | PathSeg::Index(_) => {}
            }
        }
        s
    }

    /// [`Self::kept`] where the path has room for fewer than three more
    /// segments: at a path's first growth room for [`PATH_ROOM`] segments,
    /// then for twice the length, so that a validation allocates its path
    /// once, as a rule; then `kept` again, which now has room. Out of line and
    /// cold, so that `kept` only compares.
    #[cold]
    #[inline(never)]
    fn kept_grow(
        &mut self,
        id: SubId,
        k1: KwSeg<'p>,
        k2: Option<KwSeg<'p>>,
        seg: Option<Seg<'i>>,
        v: Value<'i>,
        ann: Option<&mut Ann>,
    ) -> bool {
        let len = self.path.len();
        self.path.reserve(PATH_ROOM.max(len));
        self.kept(id, k1, k2, seg, v, ann)
    }

    /// `n` segments `$ref` pushed on the path, for [`Self::through`]'s chain
    /// of `$ref`s alone, out of line and cold: chains are rare, and pushed
    /// there the segment, three words, cost `through` a frame 16 bytes
    /// larger on aarch64 than with the paths as two vectors (`METRICS.md`,
    /// round 47).
    #[cold]
    #[inline(never)]
    fn push_refs(&mut self, n: usize) {
        for _ in 0..n {
            self.path.push(PathSeg::Keyword("$ref"));
        }
    }

    /// Reports a failed assertion of subschema `at`'s keyword `kw` (empty:
    /// the subschema itself): a record of where and what, its texts built
    /// when read. The path is copied as it is, its keyword and instance
    /// segments in the order they were entered, and told apart when a
    /// location is read ([`ValidationError::instance_location`]). (Copied
    /// with the keyword segments first, by two filtered passes over the path,
    /// an instance with many errors over long paths ran 12% slower on the
    /// Cortex-A73 than with the two paths copied whole: `METRICS.md`, rounds
    /// 47 and 49.)
    #[cold]
    #[inline(never)]
    fn report(&mut self, at: SubId, keyword: &'static str, rule: Rule<'p, 'i>) {
        let error = ValidationError {
            program: self.p,
            at,
            keyword,
            path: self.path.as_slice().into(),
            name: None,
            rule,
        };
        self.errors.push(error);
    }

    /// A failed assertion: its record is made only if it is reported.
    #[inline(always)]
    fn fail(&mut self, at: SubId, keyword: &'static str, rule: impl FnOnce() -> Rule<'p, 'i>) {
        if self.reporting() {
            let r = rule();
            self.report(at, keyword, r);
        }
    }

    /// Errors are reported here by the copy `C` of [`Self::number`] and
    /// [`Self::string`]: never by [`KEPT`]'s and [`AGAIN`]'s, which only check
    /// (`scalar_report` reports an op that fails from what the check found,
    /// or runs it again where it reports).
    #[inline(always)]
    fn reports<const C: u8>(&self) -> bool {
        C != KEPT && C != AGAIN && C != MEMBER && self.reporting()
    }

    /// [`Self::fail`] in the copy `C` of [`Self::number`] and
    /// [`Self::string`] ([`Self::reports`]).
    #[inline(always)]
    fn fail_as<const C: u8>(
        &mut self,
        at: SubId,
        keyword: &'static str,
        rule: impl FnOnce() -> Rule<'p, 'i>,
    ) {
        if C != KEPT && C != AGAIN && C != MEMBER {
            self.fail(at, keyword, rule);
        }
    }

    #[cold]
    #[inline(never)]
    fn annotate(&mut self, at: SubId, format: u32) {
        let mut keyword_location = self.keyword_location();
        pointer::push_token(&mut keyword_location, "format");
        let mut absolute_keyword_location = self.p.abs[at as usize].clone();
        pointer::push_token(&mut absolute_keyword_location, "format");
        let instance_location = self.instance_location();
        self.formats.push(FormatAnnotation {
            instance_location,
            keyword_location,
            absolute_keyword_location,
            format: self.p.formats[format as usize].clone(),
        });
    }

    /// Evaluates subschema `id` under keyword path `k1`/`k2`, at instance
    /// segment `seg`, adding its annotations to `ann` if it is valid.
    ///
    /// Inlined in every caller: the reporting evaluator's checks
    /// ([`Self::child_reporting`]) are made in the caller itself, a call
    /// out of line only where the path is kept, and the verdict's are
    /// [`Self::child_verdict`], which LLVM inlines or not as it did
    /// `child`. (With `child` inlined as LLVM chose, `through` and
    /// `items_op` called it out of line, a call more before a `$ref`'s
    /// target: `METRICS.md`, round 21.)
    #[inline(always)]
    fn child(
        &mut self,
        id: SubId,
        k1: KwSeg<'p>,
        k2: Option<KwSeg<'p>>,
        seg: Option<Seg<'i>>,
        v: Value<'i>,
        ann: Option<&mut Ann>,
    ) -> bool {
        if E {
            return self.child_reporting(id, k1, k2, seg, v, ann);
        }
        self.child_verdict(id, k1, k2, seg, v, ann)
    }

    /// [`Self::child`] in the verdict's evaluator, `#[inline]` as `child`
    /// was, so that the verdict's callers are compiled as they were.
    /// Its last line, the call of [`Self::kept`], is never reached: nothing
    /// is tracked in the verdict's evaluator.
    #[inline]
    fn child_verdict(
        &mut self,
        id: SubId,
        k1: KwSeg<'p>,
        k2: Option<KwSeg<'p>>,
        seg: Option<Seg<'i>>,
        v: Value<'i>,
        ann: Option<&mut Ann>,
    ) -> bool {
        // A subschema that is only `type` is checked here, without a frame
        // of its own, within the depth bound as if it had one. A failure
        // that is reported, and an annotation, take the full path.
        let s = &self.p.subs[id as usize];
        let leaf = s.leaf;
        if leaf != 0 && !self.fmt() && self.depth < MAX_DEPTH {
            if type_matches_by_value(leaf, v) {
                return true;
            }
            if !self.reporting() {
                return false;
            }
        }
        if !self.tracking() {
            return self.eval(id, v, ann);
        }
        self.kept(id, k1, k2, seg, v, ann)
    }

    /// [`Self::eval`] for a subschema the reporting evaluator evaluates
    /// while nothing is reported and no `format` annotation is collected
    /// (inside `anyOf`, `oneOf`, `not`, `if` and `contains`;
    /// [`Self::child_reporting`] calls it once a type-only subschema is
    /// decided): a schema object or a `$ref` alone goes to the verdict's
    /// evaluator ([`Self::hand_over`]), any other subschema to `small`, as
    /// `eval` sends it. Like `eval`, it only chooses, each way out a call
    /// in tail position, and saves no register. (A verdict's evaluator
    /// built at every muted site, small subschemas and all, cost the
    /// smallest cases with one 1 to 2 ns on Zen 3; a choice made in each
    /// site before the type-only check cost an `anyOf` of two types 1 ns:
    /// `METRICS.md`, round 25.)
    #[inline(never)]
    fn eval_muted(&mut self, id: SubId, v: Value<'i>, ann: Option<&mut Ann>) -> bool {
        match self.p.subs.get(id as usize) {
            Some(s) if s.kind == Kind::Schema || s.kind == Kind::Ref => self.hand_over(id, v, ann),
            Some(s) => self.small(id, v, ann, s),
            None => Self::missing(id),
        }
    }

    /// A muted schema object or `$ref` alone, evaluated by the verdict's
    /// evaluator ([`Self::quiet`]), out of line. A muted evaluation
    /// reports nothing and keeps no path, and the verdict's evaluator
    /// records the same annotations for `unevaluated*`, so the outcome is
    /// the reporting evaluator's; the code is what the verdict runs, and
    /// the reporting evaluator keeps no copy of the object passes.
    #[inline(never)]
    fn hand_over(&mut self, id: SubId, v: Value<'i>, ann: Option<&mut Ann>) -> bool {
        let mut q = self.quiet();
        let ok = q.eval(id, v, ann);
        self.resume(q);
        ok
    }

    /// [`Self::child`] in the reporting evaluator, inlined in its callers:
    /// a subschema that is only `type` and holds, and a subschema evaluated
    /// while nothing is reported (on to [`Self::eval_muted`]), take no call
    /// of a function that saves registers; `true` and `{}` hold here and
    /// assertions alone go to [`Self::scalar_kept`] from here, and only a
    /// schema object or a `$ref` alone whose path is kept calls
    /// [`Self::kept`]. (Out of line,
    /// `child` saved six registers at every call, and a quarter of its
    /// calls were a `type` that held and a quarter muted ones, which only
    /// went on to `eval`. Where `kept` decided the small kinds and
    /// `through` called `child` out of line, a `$ref` to assertions alone
    /// took a call more than with `child` a function of its own:
    /// `METRICS.md`, round 21.)
    #[inline(always)]
    fn child_reporting(
        &mut self,
        id: SubId,
        k1: KwSeg<'p>,
        k2: Option<KwSeg<'p>>,
        seg: Option<Seg<'i>>,
        v: Value<'i>,
        ann: Option<&mut Ann>,
    ) -> bool {
        let s = &self.p.subs[id as usize];
        let leaf = s.leaf;
        if leaf != 0 && !self.fmt() && self.depth < MAX_DEPTH {
            if type_matches(leaf, v) {
                return true;
            }
            if !self.reporting() {
                return false;
            }
        }
        if !self.tracking() {
            // Muted, and no `format` annotation collected.
            return self.eval_muted(id, v, ann);
        }
        // While the path is kept, a subschema that evaluates none of its
        // own needs it only to report a failure: `true` and `{}` hold
        // without it, and assertions alone keep it once one fails
        // (`scalar_kept`, called from here). Not while `format`
        // annotations are collected, nor where the depth bound would fail
        // a frame. A schema object, the usual case, is told from these by
        // one comparison.
        if s.kind != Kind::Schema {
            match s.kind {
                Kind::True => return true,
                Kind::Empty | Kind::Scalar if !self.fmt() && self.depth < MAX_DEPTH => {
                    if s.kind == Kind::Empty {
                        return true;
                    }
                    return self.scalar_kept(id, s, k1, k2, seg, v);
                }
                _ => {}
            }
        }
        self.kept(id, k1, k2, seg, v, ann)
    }

    /// [`Self::child`] while the path is kept, for a schema object or a
    /// `$ref` alone ([`Self::child_reporting`] decides the other kinds),
    /// out of line: the path kept, the subschema evaluated, the path cut
    /// back. The path takes up to three segments here: where it has room
    /// for fewer, [`Self::kept_grow`] makes room and comes back. The room is
    /// tested as the pushes test it (the length equal to the capacity, one or
    /// two short of it), so that the pushes below need no test and no call
    /// of their own. (With the room tested as the capacity less the length,
    /// the pushes kept their tests and calls, and `kept`'s frame was 16
    /// bytes larger than with two vectors: `METRICS.md`, round 47.)
    #[inline(never)]
    fn kept(
        &mut self,
        id: SubId,
        k1: KwSeg<'p>,
        k2: Option<KwSeg<'p>>,
        seg: Option<Seg<'i>>,
        v: Value<'i>,
        ann: Option<&mut Ann>,
    ) -> bool {
        let (len, cap) = (self.path.len(), self.path.capacity());
        if len == cap || len + 1 == cap || len + 2 == cap {
            return self.kept_grow(id, k1, k2, seg, v, ann);
        }
        self.path.push(k1.step());
        if let Some(k) = k2 {
            self.path.push(k.step());
        }
        if let Some(s) = seg {
            self.path.push(s.step());
        }
        let ok = self.eval(id, v, ann);
        self.path.truncate(len);
        ok
    }

    /// Evaluates subschema `id` (its path already kept by the caller): in
    /// a frame of its own ([`Self::framed`]), or, for a small one
    /// ([`Kind`]), without one ([`Self::small`]). It only chooses: each
    /// way out is a call in tail position with this function's own
    /// arguments, a jump, so that it saves no register. (With the ops'
    /// loop inlined in the frame, a frame inlined here had its registers
    /// saved before the kind was read, and a small subschema paid for
    /// them, `METRICS.md`, round 15.) Out of line with the signature it
    /// had, so that every caller's code (`child`, and each keyword's
    /// function that evaluates a subschema) is what it was, instruction
    /// for instruction: a choice inlined in the callers changed the layout
    /// of `op` (then one function for every keyword), and the small object
    /// keyword cases, which ran the same instructions, were 5 to 30%
    /// slower for it.
    #[inline(never)]
    fn eval(&mut self, id: SubId, v: Value<'i>, ann: Option<&mut Ann>) -> bool {
        // An index out of range (there is none, by construction) panics out
        // of line, so that each way out is a jump.
        match self.p.subs.get(id as usize) {
            Some(s) if s.kind == Kind::Schema => self.framed(id, v, ann, s),
            Some(s) => self.small(id, v, ann, s),
            None => Self::missing(id),
        }
    }

    /// A schema object in a frame of its own ([`Self::frame`], with the
    /// loop over its ops in it): two calls evaluate a schema object and
    /// its ops, this one and `op` for each op, where a frame that called
    /// the loop took three. [`Self::eval`] leaves for it by a jump, and so
    /// does [`Self::small`] while `format` annotations are collected; `s`
    /// comes last, so that the reporting evaluator's `eval` enters it with
    /// its own arguments where they are.
    ///
    /// The verdict's frame keeps no dynamic scope: in a program with one
    /// (`$dynamicRef`, `$recursiveRef`) it leaves for
    /// [`Self::framed_scoped`], a copy of the frame that keeps it. A frame
    /// that kept the scope tested the program for it, kept whether it
    /// pushed across its ops' calls and tested that again at its end, in
    /// every frame of every program (`METRICS.md`, round 32).
    ///
    /// This function only chooses, in either evaluator, each way out a call
    /// in tail position, so that it saves no register: a schema object that
    /// runs one op at most for any instance ([`Sub::is_one`]) goes to
    /// [`Self::one`], which runs that op without the frame's loop, and every
    /// other to the frame ([`Self::framed_many`], or in the verdict's
    /// evaluator `framed_scoped`). Four in five of the verdict's frames on
    /// SchemaStore's valid instances run one op, and seven in ten of the
    /// reporting evaluator's frames with every error (`METRICS.md`, round
    /// 58).
    #[inline(never)]
    fn framed(&mut self, id: SubId, v: Value<'i>, ann: Option<&mut Ann>, s: &'p Sub) -> bool {
        if s.is_one() {
            return self.one(id, v, ann, s);
        }
        if !E && self.p.dynamic {
            return self.framed_scoped(id, v, ann, s);
        }
        self.framed_many(id, v, ann, s)
    }

    /// [`Self::framed`] for a schema object that runs more than one op for
    /// some instance (in the verdict's evaluator, in a program without a
    /// dynamic scope), and in the reporting evaluator for what [`Self::one`]
    /// leaves to the frame: the frame, with the loop over its ops.
    #[inline(never)]
    fn framed_many(&mut self, id: SubId, v: Value<'i>, ann: Option<&mut Ann>, s: &'p Sub) -> bool {
        if E {
            return self.frame::<true, true>(id, s, v, ann);
        }
        self.frame::<true, false>(id, s, v, ann)
    }

    /// [`Self::framed`] for a schema object that runs one op at most for
    /// an instance of any type ([`Sub::is_one`]): as its frame decides it,
    /// within the depth bound, its leading `type` and the op for `v`'s type
    /// from one lookup by `v`'s type ([`Sub::one`]), and that op called at
    /// the depth its frame would give it. It keeps only the evaluator across
    /// the call, where the frame's loop keeps its ops, the instance and the
    /// annotations' record (six saved registers and a stack frame).
    ///
    /// The reporting evaluator leaves to the frame ([`Self::framed_many`])
    /// what the frame reports or records: a leading `type` that does not
    /// hold (the frame then runs every op, the `type` among them, so that
    /// `type_op` reports it), a record of evaluated members and items for
    /// `unevaluated*` (`ann`), and `format` annotations. What is left, the
    /// op where the frame's loop would run it while errors are reported,
    /// holds or fails as in the frame, with the same errors (the path is
    /// the caller's, `kept`'s).
    #[inline(never)]
    fn one(&mut self, id: SubId, v: Value<'i>, ann: Option<&mut Ann>, s: &'p Sub) -> bool {
        if E && (ann.is_some() || self.fmt()) {
            return self.framed_many(id, v, ann, s);
        }
        if self.depth >= MAX_DEPTH {
            // As the frame fails it.
            return self.refuse(id, true);
        }
        let at = s.one[v.value_type() as usize];
        if usize::from(at) >= WINDOW {
            if E && at == ONE_FAILS {
                return self.framed_many(id, v, ann, s);
            }
            return at == ONE_HOLDS;
        }
        let op = &self.p.window(s)[usize::from(at)];
        self.depth += 1;
        let ok = self.choose::<true>(id, op, v, ann);
        self.depth -= 1;
        ok
    }

    /// [`Self::framed`] in the verdict's evaluator for a program with a
    /// dynamic scope: the frame with the scope kept, as it was.
    #[inline(never)]
    fn framed_scoped(
        &mut self,
        id: SubId,
        v: Value<'i>,
        ann: Option<&mut Ann>,
        s: &'p Sub,
    ) -> bool {
        self.frame::<true, true>(id, s, v, ann)
    }

    /// The root subschema, a schema object (the entry points decide
    /// `true` and `false` before an evaluator is built), in a frame of its
    /// own whatever its kind, as before: a frame taken once per instance
    /// costs nothing worth saving, and the smallest schemas (one keyword)
    /// are evaluated by the frame's code, as they were. The frame is
    /// inlined in the two entry points ([`Schema::is_valid`],
    /// [`Schema::report`]), which so call no function between
    /// themselves and the root's ops: whatever a root pays beyond that
    /// shows on the smallest cases (`METRICS.md`, round 15). The root of
    /// a schema with a dynamic scope (`$dynamicRef`, `$recursiveRef`)
    /// takes the frame's function ([`Self::framed`]) instead, so that the
    /// frame inlined here keeps no scope; and a function the entry point
    /// names lies, in a build linked as one module, right after it, so
    /// that `framed` lies with `op` at the start of the evaluator's piece.
    #[inline(always)]
    fn root(&mut self, v: Value<'i>) -> bool {
        let id = self.p.root;
        let s = &self.p.subs[id as usize];
        if self.p.dynamic {
            return self.framed(id, v, None, s);
        }
        self.frame::<false, true>(id, s, v, None)
    }

    /// A subschema that takes no frame ([`Kind`]), out of line: `true` and
    /// `{}` hold, `false` fails, assertions alone run their ops once
    /// ([`Self::scalar`]; while errors are reported, where their frame
    /// would run them, [`Self::scalar_reporting`]), and a `$ref` alone
    /// passes its target through ([`Self::through`]). Each is within the
    /// depth bound as if it had a frame: where a frame would fail, it
    /// fails the same way. A frame adds nothing else to these: they
    /// evaluate no subschema of their own and record no annotation, but
    /// a `format`, so while `format` annotations are collected every
    /// schema object takes its frame. Every way out is a value or a call
    /// in tail position, so that this function saves no register and the
    /// kinds decided here (`true`, `{}`) cost `eval`'s lookup, a jump and
    /// a few compares.
    ///
    /// The verdict's `{"type": "string"}` with one string op and nothing
    /// else ([`Sub::lone_string`]) is decided here, its type by the
    /// instance's node and its string op by [`Self::string_op`], called
    /// in tail position. Through `scalar` such a subschema took
    /// `scalar`'s saved registers, its leading `type`'s match and its
    /// loop before the call of `string_op`; arrays of strings and objects
    /// of string members are made of them (`METRICS.md`, round 39).
    ///
    /// Its caller gives it `s`, the subschema it looked up, last, as
    /// [`Self::framed`] is given it (looked up again here, it took a bounds
    /// check more a call: `METRICS.md`, round 57).
    #[inline(never)]
    fn small(&mut self, id: SubId, v: Value<'i>, ann: Option<&mut Ann>, s: &'p Sub) -> bool {
        if !s.kind.is_object() {
            return s.kind == Kind::True || self.refuse(id, false);
        }
        match s.kind {
            _ if self.depth >= MAX_DEPTH => self.refuse(id, true),
            _ if self.fmt() => self.framed(id, v, ann, s),
            Kind::Empty => true,
            Kind::Ref => self.through(id, v, ann, s),
            _ if self.reporting() => self.scalar_reporting(id, s, v),
            _ if !E && s.lone_string() => {
                if !v.is_str() {
                    return false;
                }
                match self.p.ops[s.at(2) as usize] {
                    Op::String(i) => self.string_op(id, i, v),
                    _ => self.scalar(id, s, v),
                }
            }
            _ if !E && s.is_one_scalar() => self.scalar_one(id, s, v),
            _ => self.scalar(id, s, v),
        }
    }

    /// A subschema index past the table: none is, by construction.
    #[cold]
    #[inline(never)]
    fn missing(id: SubId) -> bool {
        panic!("subschema {id} is past the table")
    }

    /// A subschema that fails as a whole: `false`, or (`deep`) any
    /// subschema past the depth bound, which is cut off ([`Self::cut`]).
    /// Every evaluation the bound stops ends here.
    ///
    /// The verdict's evaluation is decided once a subschema is cut off
    /// ([`MAX_DEPTH`]), so there the depth is left past the bound, where
    /// every subschema still to come fails at once. Without that, `{"anyOf":
    /// [{"$ref": "#"}, {"$ref": "#"}]}`, whose second branch meets the bound
    /// again at every level, had not ended after five seconds. The reporting
    /// evaluator goes on, for its errors.
    #[cold]
    #[inline(never)]
    fn refuse(&mut self, id: SubId, deep: bool) -> bool {
        if deep {
            self.cut = true;
            if !E {
                // Each frame left takes from it what it added.
                self.depth |= PAST_BOUND;
            }
        }
        self.fail(id, "", || if deep { Rule::Depth } else { Rule::False });
        false
    }

    /// Assertions alone, known to be so ([`ASSERTS`]) and the depth bound far
    /// enough, for the verdict: as [`Self::small`] decides them.
    #[inline(never)]
    fn asserts(&mut self, id: SubId, v: Value<'i>) -> bool {
        let s = &self.p.subs[id as usize];
        if s.lone_string() {
            if !v.is_str() {
                return false;
            }
            if let Op::String(i) = self.p.ops[s.at(2) as usize] {
                return self.string_op(id, i, v);
            }
        }
        if !E && s.is_one_scalar() {
            return self.scalar_one(id, s, v);
        }
        self.scalar(id, s, v)
    }

    /// A subschema of assertions alone that runs one op at most for any
    /// instance after its leading `type` ([`Sub::is_one_scalar`]), for the
    /// verdict: its `type` and the op for `v`'s type from one lookup by
    /// `v`'s type ([`Sub::one`]), and the op passed on to its function as
    /// [`Self::choose`] passes it ([`Self::scalar_op`]); a number by
    /// [`Self::scalar_number`]. Every way out is a value or a call in tail
    /// position, so that its callers save no register for it. Through
    /// [`Self::scalar`] such a subschema took its saved registers, its
    /// sections and its loop. Out of line: inlined in its callers (`small`,
    /// `asserts`), or through `choose` itself with the kinds that evaluate
    /// subschemas, it gave them a frame of 56 bytes.
    #[inline(never)]
    fn scalar_one(&mut self, id: SubId, s: &'p Sub, v: Value<'i>) -> bool {
        let vt = v.value_type();
        let at = s.one[vt as usize];
        if vt == ValueType::Number {
            return self.scalar_number(id, s, v, at);
        }
        if at < WHOLE_FIRST {
            return self.scalar_op(id, s, v, self.p.window(s)[usize::from(at)]);
        }
        // `ONE_WHOLE` and `WHOLE_FIRST` are a number's alone.
        at == ONE_HOLDS
    }

    /// [`Self::scalar_one`] for a number, whose entry is `at`: a 64-bit
    /// integer is whole, and holds a number op among whose integers it is
    /// ([`Ints`]) by its node alone; any other number is decided out of
    /// line ([`Self::scalar_float`]).
    #[inline(always)]
    fn scalar_number(&mut self, id: SubId, s: &'p Sub, v: Value<'i>, at: u8) -> bool {
        if at >= ONE_HOLDS {
            return at == ONE_HOLDS;
        }
        let Some(x) = v.as_i64() else {
            return self.scalar_float(id, s, v, at);
        };
        let w = self.p.window(s);
        if at == ONE_WHOLE {
            return true;
        }
        match w[usize::from(at & !WHOLE_FIRST)] {
            Op::Number(i, r) => {
                (i64::from(r.lo) <= x && x <= i64::from(r.hi)) || self.pass_number(id, i, r, v)
            }
            op => self.scalar_op(id, s, v, op),
        }
    }

    /// [`Self::scalar_number`] for a number that is no 64-bit integer, out
    /// of line, so that `scalar_one` saves no register for it: by its op,
    /// or by [`Self::scalar`] where the `type` holds `integer` and not
    /// `number`, which asks whether it is whole by its value.
    #[inline(never)]
    fn scalar_float(&mut self, id: SubId, s: &'p Sub, v: Value<'i>, at: u8) -> bool {
        if at < WHOLE_FIRST {
            return self.scalar_op(id, s, v, self.p.window(s)[usize::from(at)]);
        }
        self.scalar(id, s, v)
    }

    /// The op of [`Self::scalar_one`] passed on to its function, among the
    /// kinds a subschema of assertions alone has
    /// ([`program::asserts_only`](crate::program)), each a value or a call
    /// in tail position.
    #[inline(always)]
    fn scalar_op(&mut self, id: SubId, s: &'p Sub, v: Value<'i>, op: Op) -> bool {
        match op {
            Op::Number(i, r) => self.pass_number(id, i, r, v),
            Op::String(i) => self.pass_string(id, i, v),
            Op::Enum(i) => self.pass_enum(id, i, v),
            Op::Const(i) => self.pass_const(id, i, v),
            Op::Type(bits) => type_matches(bits, v),
            Op::MaxItems(max) | Op::MaxProps(max) => v.len() as u64 <= max,
            Op::MinItems(min) | Op::MinProps(min) => v.len() as u64 >= min,
            Op::Unique => self.pass_unique(id, v),
            // None other is in such a subschema.
            _ => self.scalar(id, s, v),
        }
    }

    /// A `$ref` alone ([`Kind::Ref`]), passed through: its target, after
    /// any further `$ref`s alone, evaluated under one `$ref` keyword each
    /// and at the depth their frames would have given it. A `$ref` whose
    /// frame the depth bound would fail is left to fail it. `s` is
    /// subschema `id`, as [`Self::small`] was given it; each subschema on
    /// the way is looked up once.
    #[inline(never)]
    fn through(&mut self, id: SubId, v: Value<'i>, ann: Option<&mut Ann>, s: &'p Sub) -> bool {
        let p = self.p;
        let (mut s, mut t, mut hops) = (s, id, 0);
        while s.kind == Kind::Ref && self.depth + hops < MAX_DEPTH {
            // Its one op names the target (`program::classify`).
            let Op::Ref(next) = p.ops[s.start as usize] else {
                unreachable!("a `$ref` alone is one `Op::Ref`")
            };
            t = next;
            s = &p.subs[t as usize];
            hops += 1;
        }
        let r = KwSeg::Name("$ref");
        self.depth += hops;
        let ok = if self.tracking() {
            // The last `$ref` is the target's own keyword (`child`'s `k1`); the
            // others are pushed out of line ([`Self::push_refs`]).
            let len = self.path.len();
            if hops > 1 {
                self.push_refs(hops - 1);
            }
            let ok = self.child(t, r, None, None, v, ann);
            self.path.truncate(len);
            ok
        } else {
            // As `child` decides it while no path is kept (nothing is
            // reported and no annotation collected), written out so that
            // the target is entered from here, not through a call of
            // `child`.
            let leaf = s.leaf;
            if leaf != 0 && self.depth < MAX_DEPTH {
                type_matches(leaf, v)
            } else {
                self.eval(t, v, ann)
            }
        };
        self.depth -= hops;
        ok
    }

    /// A subschema of assertions alone ([`Kind::Scalar`]) while nothing is
    /// reported: its ops for any instance, then those for `v`'s type, in
    /// one loop (one copy of each op's code), without a frame. A leading
    /// `type`, the first op of seven in ten of these, is decided with the
    /// section for `v`'s type by one match on `v`'s type, as the frame
    /// decides it ([`Self::lead_typed`]); the loop runs the rest. (Taken
    /// as an op, the `type` read the instance's node and matched its type
    /// a second time, and the loop chose its second section by a flag kept
    /// in memory: `METRICS.md`, round 32.)
    #[inline(never)]
    fn scalar(&mut self, id: SubId, s: &'p Sub, v: Value<'i>) -> bool {
        let p = self.p;
        let w = p.window(s);
        let any = s.section(w, 0);
        let (lead, any) = match any {
            [Op::Type(bits), rest @ ..] => (*bits, rest),
            _ => (NO_LEAD, any),
        };
        let Some(typed) = Self::lead_typed::<true>(lead, s, w, v) else {
            return false;
        };
        for op in any.iter().chain(typed) {
            if !self.assert::<SCALAR>(id, op, v) {
                return false;
            }
        }
        true
    }

    /// [`Self::scalar`] while errors are reported and the path is kept
    /// already (a property name's subschema): its ops where its frame
    /// would run them.
    #[inline(never)]
    fn scalar_reporting(&mut self, id: SubId, s: &'p Sub, v: Value<'i>) -> bool {
        let p = self.p;
        let w = p.window(s);
        let section = |i: usize| s.section(w, i);
        let typed = Self::typed(v);
        let typed: &'p [Op] = if typed == 0 { &[] } else { section(typed) };
        self.run_reporting(id, section(0), typed, v, None)
    }

    /// A subschema of assertions alone ([`Kind::Scalar`]) while errors are
    /// reported, called under keyword path `k1`/`k2` at instance segment
    /// `seg`, out of line: its ops are checked first as [`Self::scalar`]
    /// checks them, a leading `type` with the section for `v`'s type by one
    /// match ([`Self::lead_typed`]), nothing reported and no path kept, so
    /// that a subschema that holds, as most do, costs what it costs for the
    /// verdict. From the first op that fails, [`Self::scalar_report`] runs
    /// them where they report, from what the check found ([`Found`]): no
    /// dear check (a `pattern`, `uniqueItems`) runs twice, and a cheap one
    /// that fails runs again where it reports. (With the path's lengths,
    /// the mute count and the second section's flag kept through one loop
    /// that also reported, it took about ninety instructions before its
    /// first op, matched the instance's type twice for a leading `type`,
    /// and kept the path for a `pattern` that held; run again where it
    /// reports, a failing `pattern` was matched twice: `METRICS.md`, rounds
    /// 34 and 35.) A subschema that runs one op at most is checked by its
    /// table ([`Self::one_first`]) where that decides.
    #[inline(never)]
    fn scalar_kept(
        &mut self,
        id: SubId,
        s: &'p Sub,
        k1: KwSeg<'p>,
        k2: Option<KwSeg<'p>>,
        seg: Option<Seg<'i>>,
        v: Value<'i>,
    ) -> bool {
        let first = if s.is_one_scalar() {
            self.one_first(s, v)
        } else {
            None
        };
        let (from, op, found, last) = match first {
            Some(None) => return true,
            Some(Some(first)) => first,
            None => match self.scalar_kept_first(id, s, v) {
                None => return true,
                Some(first) => first,
            },
        };
        if last {
            return self.scalar_report_last(id, op, k1, k2, seg, v, found);
        }
        self.scalar_report(id, s, k1, k2, seg, v, from, found)
    }

    /// [`Self::scalar_kept`]'s check by the subschema's sections: the first
    /// op that fails, as [`Self::scalar_first`] finds it.
    #[inline(always)]
    fn scalar_kept_first(
        &mut self,
        id: SubId,
        s: &'p Sub,
        v: Value<'i>,
    ) -> Option<(usize, &'p Op, Found, bool)> {
        let p = self.p;
        // The window is taken where each section is read (the compiler
        // takes it once): bound to a local above them all, it grew this
        // frame by 16 bytes on aarch64 (`METRICS.md`, round 57).
        let any = s.section(p.window(s), 0);
        let (lead, rest) = match any {
            [Op::Type(bits), rest @ ..] => (*bits, rest),
            _ => (NO_LEAD, any),
        };
        let Some(typed) = Self::lead_typed::<true>(lead, s, p.window(s), v) else {
            // A `type` that does not hold: from the first op, where it
            // reports; the last if no other op is for `v`'s type.
            let t = Self::typed(v);
            let alone = rest.is_empty() && (t == 0 || s.section(p.window(s), t).is_empty());
            return Some((0, &any[0], Found::Fails, alone));
        };
        let n = any.len() + typed.len();
        let ops = rest.iter().chain(typed);
        for (j, op) in (any.len() - rest.len()..).zip(ops) {
            let found = self.check::<KEPT>(id, op, v);
            if found != Found::Holds {
                return Some((j, op, found, j + 1 == n));
            }
        }
        None
    }

    /// The check of [`Self::scalar_kept`] for a member, out of line: what it
    /// found in one word ([`Check`]), so that its caller makes no path ready.
    /// The check is written twice, here and in `scalar_kept`, so that
    /// `scalar_kept` is compiled as it was before the plain passes.
    ///
    /// A subschema that runs one op at most is checked by its table first
    /// ([`Self::one_check`]), and the rest out of line
    /// ([`Self::scalar_check_full`]), so that a subschema the table decides
    /// takes neither its frame nor its sections.
    #[inline(never)]
    fn scalar_check(&mut self, id: SubId, s: &'p Sub, v: Value<'i>) -> Check {
        if s.is_one_scalar() {
            if let Some(found) = self.one_check(s, v) {
                return found;
            }
        }
        self.scalar_check_full(id, s, v)
    }

    /// [`Self::scalar_check`] by the subschema's sections.
    #[inline(never)]
    fn scalar_check_full(&mut self, id: SubId, s: &'p Sub, v: Value<'i>) -> Check {
        match self.scalar_first(id, s, v) {
            None => Check::HOLDS,
            Some((from, _, found, last)) => Check::fails(from, found, last),
        }
    }

    /// What a subschema of assertions alone that runs one op at most for
    /// any instance ([`Sub::is_one_scalar`]) is found to do with `v`,
    /// nothing reported, where its table decides it at once, as the
    /// verdict's [`Self::scalar_one`] reads it: it holds, or what fails,
    /// as [`Self::scalar_first`] finds it: its leading `type`, or the one
    /// op it runs for `v`, then the last, with its `pattern` where that
    /// fails while the string's lengths hold. `None` where the sections
    /// decide: a number that is not one of its op's integers ([`Ints`]),
    /// and `uniqueItems`.
    #[inline(always)]
    fn one_check(&self, s: &'p Sub, v: Value<'i>) -> Option<Check> {
        self.one_first(s, v).map(|first| match first {
            None => Check::HOLDS,
            Some((from, _, found, last)) => Check::fails(from, found, last),
        })
    }

    /// [`Self::one_check`] as [`Self::scalar_first`] gives it: `None` where
    /// the sections decide, `Some(None)` where it holds, and else what
    /// fails: its place among the ops run, the op, what its check found,
    /// and whether it is the last op for `v`.
    #[allow(clippy::type_complexity)]
    #[inline(always)]
    fn one_first(&self, s: &'p Sub, v: Value<'i>) -> Option<Option<(usize, &'p Op, Found, bool)>> {
        let p = self.p;
        let at = s.one[v.value_type() as usize];
        let w = p.window(s);
        let at = if at < WHOLE_FIRST {
            at
        } else if at == ONE_HOLDS {
            return Some(None);
        } else if at == ONE_FAILS || !is_whole(v) {
            // The leading `type` fails (`integer` without `number`, for a
            // number that is not whole): from the first op, the last if no
            // other is for `v`'s type, as `scalar_first` finds it.
            let t = Self::typed(v);
            let any = s.section(w, 0);
            let alone = any.len() == 1 && (t == 0 || s.section(w, t).is_empty());
            return Some(Some((0, &any[0], Found::Fails, alone)));
        } else if at == ONE_WHOLE {
            return Some(None);
        } else {
            at & !WHOLE_FIRST
        };
        let op = &w[usize::from(at)];
        let found = match *op {
            Op::Number(_, r) => match v.as_i64() {
                Some(x) if i64::from(r.lo) <= x && x <= i64::from(r.hi) => return Some(None),
                _ => return None,
            },
            Op::Enum(i) => Found::of(p.enums[i as usize].contains(v)),
            Op::Const(i) => Found::of(p.consts[i as usize].0.matches(v)),
            Op::Type(bits) => Found::of(type_matches(bits, v)),
            Op::MaxItems(max) | Op::MaxProps(max) => Found::of(v.len() as u64 <= max),
            Op::MinItems(min) | Op::MinProps(min) => Found::of(v.len() as u64 >= min),
            Op::String(i) => {
                let spec = &p.strs[i as usize];
                let text = v.as_str().unwrap_or("");
                if !lengths_hold(spec, text) {
                    Found::Fails
                } else {
                    match spec.pattern {
                        Some(pi) if !p.pats[pi as usize].1.is_match(text) => Found::Pattern(pi),
                        _ => Found::Holds,
                    }
                }
            }
            // `uniqueItems`: its pair is found where `scalar_first` checks it.
            _ => return None,
        };
        if found == Found::Holds {
            return Some(None);
        }
        // Its place among the ops for any instance, then those for `v`'s
        // type ([`Check::from`]); the last op for `v`, the one it runs.
        let (at, any) = (usize::from(at), s.section(w, 0).len());
        let from = if at < any {
            at
        } else {
            any + at - (s.at(Self::typed(v)) - s.at(0)) as usize
        };
        Some(Some((from, op, found, true)))
    }

    /// The first op of a subschema of assertions alone that fails, nothing
    /// reported and no path kept: its place among the ops run, what the check
    /// found, and whether it is the last op for `v`.
    #[inline(always)]
    fn scalar_first(
        &mut self,
        id: SubId,
        s: &'p Sub,
        v: Value<'i>,
    ) -> Option<(usize, &'p Op, Found, bool)> {
        let p = self.p;
        // The window is taken where each section is read (the compiler
        // takes it once): bound to a local above them all, it grew this
        // frame by 16 bytes on aarch64 (`METRICS.md`, round 57).
        let any = s.section(p.window(s), 0);
        let (lead, rest) = match any {
            [Op::Type(bits), rest @ ..] => (*bits, rest),
            _ => (NO_LEAD, any),
        };
        let Some(typed) = Self::lead_typed::<true>(lead, s, p.window(s), v) else {
            // A `type` that does not hold: from the first op, where it
            // reports; the last if no other op is for `v`'s type.
            let t = Self::typed(v);
            let alone = rest.is_empty() && (t == 0 || s.section(p.window(s), t).is_empty());
            return Some((0, &any[0], Found::Fails, alone));
        };
        let n = any.len() + typed.len();
        let ops = rest.iter().chain(typed);
        for (j, op) in (any.len() - rest.len()..).zip(ops) {
            let found = self.check::<MEMBER>(id, op, v);
            if found != Found::Holds {
                return Some((j, op, found, j + 1 == n));
            }
        }
        None
    }

    /// [`Self::scalar_report`] where the op that failed the check, `op`, is
    /// the subschema's last for `v`, as it most often is (a `type` alone, a
    /// string's lengths after its `type`): the path kept, `op` reported
    /// from what the check found or run where it reports, the path cut
    /// back, with no loop after it and so a small frame. (Entered through
    /// `scalar_report`, whose loop's copies of `number` and `string` take
    /// six saved registers and a frame of 0xe8 bytes, a failing subschema
    /// of assertions alone cost about 130 instructions more than master's
    /// loop, and a keyword case that fails so, `patternProperties`'
    /// invalid instance with every error, 6 to 8% more time: `METRICS.md`,
    /// round 35.)
    #[allow(clippy::too_many_arguments)]
    #[cold]
    #[inline(never)]
    fn scalar_report_last(
        &mut self,
        id: SubId,
        op: &'p Op,
        k1: KwSeg<'p>,
        k2: Option<KwSeg<'p>>,
        seg: Option<Seg<'i>>,
        v: Value<'i>,
        found: Found,
    ) -> bool {
        let len = self.path.len();
        self.path.push(k1.step());
        if let Some(k) = k2 {
            self.path.push(k.step());
        }
        if let Some(s) = seg {
            self.path.push(s.step());
        }
        match found {
            // The string's lengths hold: the pattern is its one error.
            Found::Pattern(pi) => self.fail(id, "pattern", || Rule::Pattern(pi)),
            Found::Duplicate(a, b) => self.fail(id, "uniqueItems", || Rule::Unique(a, b)),
            _ => {
                self.op(id, op, v, None);
            }
        }
        self.path.truncate(len);
        false
    }

    /// One op of [`Self::scalar_kept`]'s check, nothing reported: a string's
    /// lengths, then its `pattern`, and `uniqueItems`, with what they found
    /// where they fail ([`Found`]); any other op as [`Self::assert`] checks
    /// it. `C` names the copy of [`Self::assert`] (`KEPT`'s, or
    /// `scalar_check`'s, `MEMBER`).
    #[inline(always)]
    fn check<const C: u8>(&mut self, id: SubId, op: &'p Op, v: Value<'i>) -> Found {
        let p = self.p;
        let holds = match *op {
            Op::String(i) => {
                let spec = &p.strs[i as usize];
                let text = v.as_str().unwrap_or("");
                if !lengths_hold(spec, text) {
                    return Found::Fails;
                }
                match spec.pattern {
                    Some(pi) if !p.pats[pi as usize].1.is_match(text) => {
                        return Found::Pattern(pi);
                    }
                    _ => true,
                }
            }
            Op::Unique => match first_duplicate(v) {
                None => true,
                Some((i, j)) => return Found::Duplicate(i, j),
            },
            _ => self.assert::<C>(id, op, v),
        };
        if holds {
            Found::Holds
        } else {
            Found::Fails
        }
    }

    /// What [`Self::scalar_check`] found to fail reported, as
    /// [`Self::scalar_kept`] does.
    #[cold]
    #[inline(never)]
    fn scalar_failed(
        &mut self,
        id: SubId,
        k1: KwSeg<'p>,
        k2: Option<KwSeg<'p>>,
        seg: Option<Seg<'i>>,
        v: Value<'i>,
        check: Check,
    ) -> bool {
        let s = &self.p.subs[id as usize];
        let (from, found) = (check.from(), check.found());
        if !check.last() {
            return self.scalar_report(id, s, k1, k2, seg, v, from, found);
        }
        let w = self.p.window(s);
        let any = s.section(w, 0);
        let op = match any.get(from) {
            Some(op) => op,
            None => &s.section(w, Self::typed(v))[from - any.len()],
        };
        self.scalar_report_last(id, op, k1, k2, seg, v, found)
    }

    /// [`Self::scalar_kept`] from its op `from` (counted along its ops for
    /// any instance, then those for `v`'s type), which failed its check,
    /// and what the check `found` of it: the path kept, `from` reported, by
    /// what the check found where its check is dear (a `pattern` that
    /// fails, a pair of equal items) and else run where it reports, and
    /// each op after it checked as there and run again where it reports if
    /// it fails. An op whose check is dear (`uniqueItems`, a `pattern`) is
    /// not checked twice here: it runs once, reporting. The errors come in
    /// the order of the ops, which for these is the order
    /// [`Self::run_reporting`] gives (`Op::rank` rises along a subschema of
    /// assertions alone, `program::classify`). Out of line, as a failure
    /// is: inlined, its loop and copies of `number` and `string` grew its
    /// caller by 2.6 KB.
    #[allow(clippy::too_many_arguments)]
    #[cold]
    #[inline(never)]
    fn scalar_report(
        &mut self,
        id: SubId,
        s: &'p Sub,
        k1: KwSeg<'p>,
        k2: Option<KwSeg<'p>>,
        seg: Option<Seg<'i>>,
        v: Value<'i>,
        from: usize,
        found: Found,
    ) -> bool {
        let p = self.p;
        let typed = Self::typed(v);
        let len = self.path.len();
        self.path.push(k1.step());
        if let Some(k) = k2 {
            self.path.push(k.step());
        }
        if let Some(s) = seg {
            self.path.push(s.step());
        }
        let w = p.window(s);
        let any = s.section(w, 0);
        let second: &'p [Op] = if typed == 0 { &[] } else { s.section(w, typed) };
        // Where `from` is: in the ops for any instance, or (only if `v`'s
        // type has ops of its own) in those for `v`'s type; and the ops
        // after it.
        let (op, rest, second) = if from < any.len() || typed == 0 {
            (&any[from], &any[from + 1..], second)
        } else {
            let i = from - any.len();
            (&second[i], &second[i + 1..], &[][..])
        };
        let mut valid = match found {
            // The string's lengths hold: the pattern is its one error.
            Found::Pattern(pi) => {
                self.fail(id, "pattern", || Rule::Pattern(pi));
                false
            }
            Found::Duplicate(a, b) => {
                self.fail(id, "uniqueItems", || Rule::Unique(a, b));
                false
            }
            _ => self.op(id, op, v, None),
        };
        // Most often `from` is the last op: then the loop is not entered.
        for op in rest.iter().chain(second) {
            let once = match *op {
                Op::Unique => true,
                Op::String(si) => p.strs[si as usize].pattern.is_some(),
                _ => false,
            };
            if once || !self.assert::<AGAIN>(id, op, v) {
                valid &= self.op(id, op, v, None);
            }
        }
        self.path.truncate(len);
        valid
    }

    /// The section of a subschema's ops for `v`'s type ([`Sub::at`]): 1 to
    /// 4, or 0 for a type with none.
    #[inline(always)]
    fn typed(v: Value<'i>) -> usize {
        match v.value_type() {
            ValueType::Number => 1,
            ValueType::String => 2,
            ValueType::Array => 3,
            ValueType::Object => 4,
            _ => 0,
        }
    }

    /// Whether `v` holds a leading `type` of bits `lead` ([`NO_LEAD`]: the
    /// subschema has none, and every instance holds), and if it does, the
    /// section of the subschema's ops for `v`'s type ([`Sub::at`]): one
    /// match on `v`'s type for both. (Matched apart, as [`type_matches`]
    /// and [`Self::typed`], the verdict's frame read the instance's node and
    /// matched its type twice: `METRICS.md`, round 32.)
    ///
    /// Without `INT` (the reporting evaluator's frame, [`Self::run`]) a
    /// number does not hold an `integer` that `number` is not beside, and
    /// the caller runs the `type` as an op, which decides it on the
    /// number's value: the frame then makes no call of `Num::of`, whose
    /// number takes a slot of the frame's stack.
    #[inline(always)]
    fn lead_typed<const INT: bool>(
        lead: u8,
        s: &'p Sub,
        w: &'p [Op; WINDOW],
        v: Value<'i>,
    ) -> Option<&'p [Op]> {
        let (holds, t) = match v.value_type() {
            ValueType::Null => (lead & types::NULL != 0, 0),
            ValueType::Bool => (lead & types::BOOLEAN != 0, 0),
            ValueType::Number => (
                lead & types::NUMBER != 0 || (INT && lead & types::INTEGER != 0 && is_whole(v)),
                1,
            ),
            ValueType::String => (lead & types::STRING != 0, 2),
            ValueType::Array => (lead & types::ARRAY != 0, 3),
            ValueType::Object => (lead & types::OBJECT != 0, 4),
            // A missing value holds no `type`, as `type_matches` says.
            _ => (lead == NO_LEAD, 0),
        };
        if !holds {
            return None;
        }
        Some(match t {
            0 => &[],
            t => s.section(w, t),
        })
    }

    /// One op of a [`Kind::Scalar`] subschema, checked, nothing reported:
    /// [`SCALAR`]'s copy while nothing is reported, [`KEPT`]'s and [`AGAIN`]'s by
    /// copies of [`Self::number`] and [`Self::string`] that report nothing
    /// ([`KEPT`]'s strings and `uniqueItems` are [`Self::check`]'s).
    #[inline(always)]
    fn assert<const C: u8>(&mut self, id: SubId, op: &'p Op, v: Value<'i>) -> bool {
        let p = self.p;
        match *op {
            Op::Type(bits) => type_matches(bits, v),
            Op::Const(i) => p.consts[i as usize].0.matches(v),
            Op::Enum(i) => p.enums[i as usize].contains(v),
            Op::MaxItems(max) | Op::MaxProps(max) => v.len() as u64 <= max,
            Op::MinItems(min) | Op::MinProps(min) => v.len() as u64 >= min,
            Op::Unique => first_duplicate(v).is_none(),
            Op::Number(i, r) => self.number::<C>(id, i, r, v),
            // The verdict's `scalar` leaves a string's keywords to
            // `string_op`, out of line, as the frame's `op` does. Inlined,
            // their code (the instance's text, its code points counted with
            // two vector constants) had `scalar` load and spill the
            // document's string fields and those constants before its loop
            // at every call, for any instance, and reload the constants
            // after each call in the loop; few of its calls have a string
            // op (`METRICS.md`, round 37).
            Op::String(i) if C == SCALAR && !E => self.string_op(id, i, v),
            Op::String(i) => self.string::<C>(id, &p.strs[i as usize], v),
            // No other op is in such a subschema (`program::classify`);
            // there `KEPT`'s and `AGAIN`'s leave it to `scalar_report`'s `op`.
            _ if C == KEPT || C == AGAIN || C == MEMBER => false,
            _ => self.op(id, op, v, None),
        }
    }

    /// Subschema `id` in a frame of its own: the depth bound, the dynamic
    /// scope (`SCOPE`: false only in the verdict's [`Self::framed_many`],
    /// for a program without one), its record of evaluated members and
    /// items, its `format` annotation, and its ops ([`Self::run`]; `LEAD`
    /// as there: true in the frame [`Self::framed`] gives a schema object,
    /// false in the root's frame).
    #[inline(always)]
    fn frame<const LEAD: bool, const SCOPE: bool>(
        &mut self,
        id: SubId,
        s: &'p Sub,
        v: Value<'i>,
        ann: Option<&mut Ann>,
    ) -> bool {
        let p = self.p;
        if self.depth >= MAX_DEPTH {
            return self.refuse(id, true);
        }
        self.depth += 1;
        let pushed = SCOPE && p.dynamic && self.scope.last() != Some(&s.resource);
        if pushed {
            self.scope.push(s.resource);
        }
        let formats = if E { self.formats.len() } else { 0 };
        // A subschema with unevaluated* reads what its own keywords and its
        // in-place subschemas evaluated, never its siblings'. While errors
        // are reported a failed subschema does not stop its parent, so its
        // record must not reach the parent's either.
        let ok = if s.uneval || (ann.is_some() && self.reporting()) {
            self.run_own(id, s, v, ann)
        } else {
            self.run::<LEAD, SCOPE>(id, s, v, ann)
        };
        if self.fmt() {
            if !ok {
                self.formats.truncate(formats);
            } else if s.format != NONE {
                self.annotate(id, s.format);
            }
        }
        if pushed {
            self.scope.pop();
        }
        self.depth -= 1;
        ok
    }

    /// [`Self::run`] with a record of evaluated members and items of its
    /// own, added to `ann` if the subschema holds; out of line, so that a
    /// frame inlines `run` once, not twice.
    #[inline(never)]
    fn run_own(&mut self, id: SubId, s: &'p Sub, v: Value<'i>, ann: Option<&mut Ann>) -> bool {
        let mut own = Ann::default();
        let ok = self.run::<false, true>(id, s, v, Some(&mut own));
        if ok {
            if let Some(a) = ann {
                a.merge(&own);
            }
        }
        ok
    }

    /// Runs subschema `id`'s ops for any instance and for `v`'s type;
    /// inlined in the frame, so that a schema object takes two calls
    /// ([`Self::framed`], then `op` for each op), not three. The verdict's
    /// frame without a dynamic scope (`LEAD`, not `SCOPE`) makes each op's
    /// choice in its loops ([`Self::choose`]), and calls the keyword's
    /// function without `op` between.
    ///
    /// With `LEAD`, each evaluator checks a leading `type` (the lowering
    /// puts `type` first; half the verdict's frames of a validation begin
    /// with one, three in four of the reporting evaluator's) here, without
    /// a call of `op` and its jump to `type_op`: in the frame
    /// [`Self::framed`] gives a schema object alone ([`Self::framed_many`],
    /// [`Self::framed_scoped`]). In the root's frame, inlined in
    /// [`Schema::is_valid`], it took two more pairs of saved registers on
    /// aarch64 before `is_valid` decides a `true` or `false` root
    /// (`kw/boolean_false` 22% slower on the Cortex-A73), and the root
    /// meets it once an instance; [`Self::run_own`] (`unevaluated*`)
    /// keeps its code as it was (`METRICS.md`, round 26). The leading
    /// `type` and the section for `v`'s type come from one match on `v`'s
    /// type ([`Self::lead_typed`]). The verdict fails at once where the
    /// `type` does not hold; the reporting evaluator then runs the ops as
    /// before, the `type` among them, so that `type_op` reports it where
    /// it did and every op after it runs. (Taken as an op while errors
    /// were reported, a `type` that held cost a call of `op`, its jump and
    /// `type_op`, which saves six registers at every call, and matched the
    /// instance's type a second time: `METRICS.md`, round 34.) A reporting
    /// frame without a leading `type` chooses its section as before, by
    /// the match that sends a null and a boolean past the jump on the
    /// type: through the match that decides a `type`, a jump with six
    /// ends taken in every frame, the indirect jumps of a validation were
    /// mispredicted about three times as often on Zen 3 (`METRICS.md`,
    /// round 35). The section's match is written once, as before: in a
    /// closure or a function of its own, LLVM laid it, or `section`, out
    /// of line in one evaluator or the other.
    #[inline(always)]
    fn run<const LEAD: bool, const SCOPE: bool>(
        &mut self,
        id: SubId,
        s: &'p Sub,
        v: Value<'i>,
        mut ann: Option<&mut Ann>,
    ) -> bool {
        let p = self.p;
        let w = p.window(s);
        let section = |i: usize| s.section(w, i);
        let mut any = section(0);
        // The reporting evaluator: a leading `type` that holds, with the
        // section for `v`'s type, from the match that decides it; only a
        // subschema with one takes that match.
        let held = match any {
            [Op::Type(bits), rest @ ..] if LEAD && E => {
                Self::lead_typed::<false>(*bits, s, w, v).map(|typed| (rest, typed))
            }
            _ => None,
        };
        let typed: &'p [Op] = if LEAD && !E {
            let lead = match any {
                [Op::Type(bits), rest @ ..] => {
                    any = rest;
                    *bits
                }
                _ => NO_LEAD,
            };
            match Self::lead_typed::<true>(lead, s, w, v) {
                Some(typed) => typed,
                None => return false,
            }
        } else if let Some((rest, typed)) = held {
            any = rest;
            typed
        } else {
            match v.value_type() {
                ValueType::Number => section(1),
                ValueType::String => section(2),
                ValueType::Array => section(3),
                ValueType::Object => section(4),
                _ => &[],
            }
        };
        if self.reporting() {
            if s.reorders() {
                return self.run_reordered(id, any, typed, v, ann);
            }
            return self.run_reporting(id, any, typed, v, ann);
        }
        if LEAD && !SCOPE && !E {
            // The verdict's frame ([`Self::framed_many`]) makes each op's choice
            // itself ([`Self::choose`]).
            for op in any {
                if !self.choose::<true>(id, op, v, ann.as_deref_mut()) {
                    return false;
                }
            }
            for op in typed {
                if !self.choose::<true>(id, op, v, ann.as_deref_mut()) {
                    return false;
                }
            }
            return true;
        }
        for op in any {
            if !self.op(id, op, v, ann.as_deref_mut()) {
                return false;
            }
        }
        for op in typed {
            if !self.op(id, op, v, ann.as_deref_mut()) {
                return false;
            }
        }
        true
    }

    /// [`Self::run`] while errors are reported, for a subschema whose ops
    /// run in the order of their errors ([`Op::rank`]), as the lowering
    /// writes them unless the subschema [`Sub::reorders`]: every op runs,
    /// and the errors come in order as they are reported, so nothing marks
    /// where each op's errors start ([`Self::run_reordered`] does). (Marks
    /// for every subschema took fifteen entries zeroed at each call,
    /// thirty stores, 5.3% of every error's samples on Zen 3: `METRICS.md`,
    /// round 19.) Inlined in the frame, as the verdict's loop is, so that
    /// a schema object takes two calls with every error too
    /// ([`Self::framed`], then `op` for each op), not three.
    #[inline(always)]
    fn run_reporting(
        &mut self,
        id: SubId,
        any: &'p [Op],
        typed: &'p [Op],
        v: Value<'i>,
        mut ann: Option<&mut Ann>,
    ) -> bool {
        let mut valid = true;
        for op in any {
            valid &= self.op(id, op, v, ann.as_deref_mut());
        }
        for op in typed {
            valid &= self.op(id, op, v, ann.as_deref_mut());
        }
        valid
    }

    /// [`Self::run`] while errors are reported, for a subschema whose ops
    /// do not run in the order of their errors ([`Sub::reorders`]: a
    /// `$ref` or `$dynamicRef` after a `type`, `const` or `enum`): every op
    /// runs, and the errors end in [`Op::rank`]'s order.
    #[inline(never)]
    fn run_reordered(
        &mut self,
        id: SubId,
        any: &'p [Op],
        typed: &'p [Op],
        v: Value<'i>,
        mut ann: Option<&mut Ann>,
    ) -> bool {
        let base = self.errors.len();
        // Each op that reported: its rank and where its errors start.
        let mut marks = [(0u8, 0usize); MAX_RUN];
        let (mut n, mut top, mut sorted) = (0, 0, true);
        let mut valid = true;
        for op in any.iter().chain(typed) {
            let before = self.errors.len();
            valid &= self.op(id, op, v, ann.as_deref_mut());
            if self.errors.len() > before {
                let r = op.rank();
                sorted &= r >= top;
                top = top.max(r);
                marks[n] = (r, before);
                n += 1;
            }
        }
        if !sorted {
            reorder(&mut self.errors, base, &marks[..n]);
        }
        valid
    }

    /// One op of subschema `id` on `v`: only a chooser. Each keyword's code
    /// is a function of its own, and this one leaves for it by a call in
    /// tail position whose arguments fit the registers, a jump: it saves no
    /// register and takes no frame, so an op pays for what its own keyword
    /// needs. (As one function with every keyword's code in it, each op
    /// paid at its entry for the registers and the stack the largest
    /// keywords use, `type` as `properties` did.) The verdict's counts are
    /// decided here, a comparison each.
    ///
    /// It is also the one place that refers to the functions a validation
    /// runs most, in the order they are to lie, which is the order of
    /// [`Op`]'s kinds (its documentation says why each is where it is):
    /// `type`, the counts, `$ref` beside other keywords, the item and the
    /// member keywords. Every other kind is named through a function that
    /// only passes on (`pass_on!`), the first seventeen arms: its pass-on, a
    /// jump long, lies here, and its own function after these and what
    /// these need. For that order to hold, every arm is one call, or a
    /// choice by `E`, which is decided when the evaluator is compiled: an
    /// arm that tests something first is compiled after the others, and
    /// its function then lies last, so no arm does. The verdict's `$ref`
    /// names [`Self::eval`] here: the
    /// check [`Self::child`] makes first for a subschema that is only
    /// `type` is `eval`'s to make then.
    ///
    /// Every kind has an arm of its own, although seventeen could share
    /// one: LLVM's AArch64 backend builds a jump table only for a match
    /// of 13 or more runs of cases, and lowers a shorter one to a tree
    /// of compares, whose branches depend on the kind of the op before.
    /// With the fifteen kinds sent to one second chooser the match had
    /// nine runs, and the Cortex-A73 mispredicted the tree: `whole/fast`
    /// invalid was 17 to 19% slower for the verdict there than with one
    /// indirect jump (`METRICS.md`, round 17).
    #[inline(never)]
    fn op(&mut self, id: SubId, op: &'p Op, v: Value<'i>, ann: Option<&mut Ann>) -> bool {
        self.choose::<false>(id, op, v, ann)
    }

    /// [`Self::op`]'s choice, inlined where it is made: in `op`, and in the
    /// loops of the verdict's frame (`LOOP`; [`Self::framed_many`],
    /// [`Self::run`]), which so call each keyword's function themselves.
    /// Through `op` every op of a frame took a call, `op`'s moves of its
    /// arguments and a jump on to the keyword's function (`METRICS.md`,
    /// round 37). The root's frame, [`Self::run_own`],
    /// [`Self::framed_scoped`] and `scalar` call `op`. In the frame's loop a
    /// count (`maxItems`, `minProperties`, ...) goes to `op`, which decides
    /// it: decided in the loop, or in a function of its own whose instance
    /// LLVM passed as the node's fields, its reads of the instance's node
    /// were hoisted before the loop into two more slots of the frame, which
    /// every nested subschema takes, and the verdict needed 32 to 64 KiB
    /// more stack at the depth bound (`METRICS.md`, round 37).
    #[inline(always)]
    fn choose<const LOOP: bool>(
        &mut self,
        id: SubId,
        op: &'p Op,
        v: Value<'i>,
        ann: Option<&mut Ann>,
    ) -> bool {
        match *op {
            Op::DynRef(i) => self.pass_dyn_ref(id, i, v, ann),
            Op::UnevalItems(u) => self.pass_uneval_items(u, v, ann),
            Op::UnevalProps(u) => self.pass_uneval_props(u, v, ann),
            Op::Not(t) => self.pass_not(id, t, v),
            Op::IfBy(..) => self.pass_if_dispatched(op, v, ann),
            Op::If(i) => self.pass_if(i, v, ann),
            Op::Unique => self.pass_unique(id, v),
            Op::Const(i) => self.pass_const(id, i, v),
            Op::Enum(i) => self.pass_enum(id, i, v),
            Op::OneOfBy(..) => self.pass_one_of_dispatched(id, op, v, ann),
            Op::OneOf(..) => self.pass_one_of_plain(id, op, v, ann),
            Op::AllOfBy(..) => self.pass_all_of_dispatched(op, v, ann),
            Op::AllOf(a, n) => self.pass_all_of(a, n, v, ann),
            Op::AnyOfBy(..) => self.pass_any_of_dispatched(id, op, v, ann),
            Op::AnyOf(..) => self.pass_any_of_plain(id, op, v, ann),
            Op::Number(i, r) => self.pass_number(id, i, r, v),
            Op::String(i) => self.pass_string(id, i, v),
            Op::Ref(t) => {
                if E {
                    self.ref_op(t, v, ann)
                } else {
                    self.eval(t, v, ann)
                }
            }
            Op::Type(bits) => self.type_op(id, bits, v),
            Op::MaxItems(max) | Op::MaxProps(max) => {
                if E {
                    self.count_op(id, op, v.len() as u64)
                } else if LOOP {
                    self.op(id, op, v, ann)
                } else {
                    v.len() as u64 <= max
                }
            }
            Op::MinItems(min) | Op::MinProps(min) => {
                if E {
                    self.count_op(id, op, v.len() as u64)
                } else if LOOP {
                    self.op(id, op, v, ann)
                } else {
                    v.len() as u64 >= min
                }
            }
            Op::Items(i) => self.items_op(id, i, v, ann),
            // The reporting evaluator meets an object only where the path
            // is kept (a muted schema object goes to the verdict's evaluator,
            // `eval_muted`, but while `format` annotations are collected,
            // which keep the path), so it takes the members in order and has
            // no copy of the verdict's passes.
            Op::Object(i) => {
                if E {
                    self.object_in_order(id, i, v, ann)
                } else {
                    self.object_quick(i, v, ann)
                }
            }
            Op::Required(i) => {
                if E {
                    self.object_in_order(id, i, v, ann)
                } else {
                    self.object_required(i, v, ann)
                }
            }
        }
    }

    // The rarely run kinds' pass-ons, in the order of the kinds: what `op`
    // names in their place, so that their own functions lie after the
    // piece (`pass_on!`).
    pass_on!(pass_dyn_ref => dyn_ref(id: SubId, i: u32, v: Value<'i>, ann: Option<&mut Ann>));
    pass_on!(pass_uneval_items => uneval_items(u: SubId, v: Value<'i>, ann: Option<&mut Ann>));
    pass_on!(pass_uneval_props => uneval_props(u: SubId, v: Value<'i>, ann: Option<&mut Ann>));
    pass_on!(pass_not => not_op(id: SubId, t: SubId, v: Value<'i>));
    pass_on!(pass_if_dispatched => if_dispatched(op: &'p Op, v: Value<'i>, ann: Option<&mut Ann>));
    pass_on!(pass_if => if_op(i: u32, v: Value<'i>, ann: Option<&mut Ann>));
    pass_on!(pass_unique => unique_op(id: SubId, v: Value<'i>));
    pass_on!(pass_const => const_op(id: SubId, i: u32, v: Value<'i>));
    pass_on!(pass_enum => enum_op(id: SubId, i: u32, v: Value<'i>));
    pass_on!(pass_one_of_dispatched => one_of_dispatched(id: SubId, op: &'p Op, v: Value<'i>, ann: Option<&mut Ann>));
    pass_on!(pass_one_of_plain => one_of_plain(id: SubId, op: &'p Op, v: Value<'i>, ann: Option<&mut Ann>));
    pass_on!(pass_all_of_dispatched => all_of_dispatched(op: &'p Op, v: Value<'i>, ann: Option<&mut Ann>));
    pass_on!(pass_all_of => all_of(a: u32, n: u32, v: Value<'i>, ann: Option<&mut Ann>));
    pass_on!(pass_any_of_dispatched => any_of_dispatched(id: SubId, op: &'p Op, v: Value<'i>, ann: Option<&mut Ann>));
    pass_on!(pass_any_of_plain => any_of_plain(id: SubId, op: &'p Op, v: Value<'i>, ann: Option<&mut Ann>));
    pass_on!(pass_number => number_op(id: SubId, i: u32, r: Ints, v: Value<'i>));
    pass_on!(pass_string => string_op(id: SubId, i: u32, v: Value<'i>));
    // The verdict's object passes for what their plain passes leave
    // (`program::Plain`): a spec with at most 64 names, and any other.
    pass_on!(pass_quick_narrow => object_quick_narrow(oi: u32, v: Value<'i>, ann: Option<&mut Ann>));
    pass_on!(pass_required_narrow => object_required_narrow(oi: u32, v: Value<'i>, ann: Option<&mut Ann>));
    pass_on!(pass_quick_wide => object_quick_wide(oi: u32, v: Value<'i>, ann: Option<&mut Ann>));
    pass_on!(pass_required_wide => object_required_wide(oi: u32, v: Value<'i>, ann: Option<&mut Ann>));
    // The reporting evaluator's, likewise.
    pass_on!(pass_in_order_narrow => object_in_order_narrow(id: SubId, oi: u32, v: Value<'i>, ann: Option<&mut Ann>));
    pass_on!(pass_in_order_wide => object_in_order_wide(id: SubId, oi: u32, v: Value<'i>, ann: Option<&mut Ann>));

    #[inline(never)]
    fn type_op(&mut self, id: SubId, bits: u8, v: Value<'i>) -> bool {
        if type_matches(bits, v) {
            return true;
        }
        self.fail(id, "type", || Rule::Type {
            expected: bits,
            got: type_name(v),
        });
        false
    }

    #[inline(never)]
    fn const_op(&mut self, id: SubId, i: u32, v: Value<'i>) -> bool {
        if self.p.consts[i as usize].0.matches(v) {
            return true;
        }
        self.fail(id, "const", || Rule::Const(i));
        false
    }

    #[inline(never)]
    fn enum_op(&mut self, id: SubId, i: u32, v: Value<'i>) -> bool {
        if self.p.enums[i as usize].contains(v) {
            return true;
        }
        self.fail(id, "enum", || Rule::Enum(i));
        false
    }

    #[inline(never)]
    fn ref_op(&mut self, t: SubId, v: Value<'i>, ann: Option<&mut Ann>) -> bool {
        self.child(t, KwSeg::Name("$ref"), None, None, v, ann)
    }

    #[inline(never)]
    fn dyn_ref(&mut self, id: SubId, i: u32, v: Value<'i>, ann: Option<&mut Ann>) -> bool {
        let p = self.p;
        let d = &p.dyns[i as usize];
        let mut target = d.target;
        if let Some(map) = &d.by_resource {
            // The outermost resource in the dynamic scope with a
            // matching $dynamicAnchor.
            for &r in &self.scope {
                let t = map[r as usize];
                if t != NONE {
                    target = t;
                    break;
                }
            }
        }
        self.child(
            target,
            Self::written(|| p.subs[id as usize].dynamic_name(), "$dynamicRef"),
            None,
            None,
            v,
            ann,
        )
    }

    #[inline(never)]
    fn all_of(&mut self, a: u32, n: u32, v: Value<'i>, ann: Option<&mut Ann>) -> bool {
        let p = self.p;
        let mut ann = ann;
        let mut valid = true;
        let list = &p.lists[a as usize..a as usize + n as usize];
        for (j, &c) in (0..).zip(list) {
            let k2 = Some(KwSeg::Index(j));
            if !self.child(c, KwSeg::Name("allOf"), k2, None, v, ann.as_deref_mut()) {
                valid = false;
                if !self.reporting() {
                    return false;
                }
            }
        }
        valid
    }

    /// An `allOf` with a [`Dispatch`] ([`Op::AllOfBy`]; `program.rs`,
    /// `all_dispatch`): an entry it rules out is an `if` and nothing else,
    /// without `else`, whose condition fails, so it holds and adds nothing;
    /// it is passed over. [`Self::next_kept`] (the verdict's evaluator:
    /// [`Self::next_held`]) gives the next entry it does not rule out and
    /// its subschema in one word, so that the loop keeps the op and that
    /// word where [`Self::all_of`] keeps the list's start, its length and
    /// the index: the recursion through an entry takes no more stack than
    /// through `all_of` (`METRICS.md`, rounds 53 and 54). At the depth
    /// bound every entry's frame fails, and each is evaluated, as `all_of`
    /// does.
    #[inline(never)]
    fn all_of_dispatched(&mut self, op: &'p Op, v: Value<'i>, ann: Option<&mut Ann>) -> bool {
        if self.depth >= MAX_DEPTH {
            let Op::AllOfBy(a, n, _) = *op else {
                unreachable!("called for an `allOf` with a dispatch")
            };
            return self.all_of(a, n, v, ann);
        }
        let mut ann = ann;
        if !E {
            // The verdict's evaluator reads the tag once (`tag_of`), and each
            // call of `next_held` decides the entries from there on with it.
            // Where nothing but the verdict is wanted, an entry whose condition
            // is exact and not ruled out holds or fails as its `then` does:
            // `next_held` gives that, to be evaluated one level deeper, where
            // the entry's frame would have evaluated it, and passes over an
            // entry without `then`. The conditions' tag was read three times
            // where such an entry was evaluated, once by `next_kept` and once
            // by `if_decided`, which an object that lacks the tag paid in full
            // (`METRICS.md`, round 54).
            let tag = self.tag_of(op, v);
            let direct =
                ann.is_none() && !self.p.dynamic && self.depth + 1 + EXACT_DEPTH < MAX_DEPTH;
            let from = (u64::from(type_bits(v)) << 32) | if direct { DIRECT } else { 0 };
            let mut next = self.next_held(op, tag, from);
            while next != PAST {
                let deeper = usize::from(next & THEN != 0);
                self.depth += deeper;
                let ok = self.eval(next as SubId, v, ann.as_deref_mut());
                self.depth -= deeper;
                if !ok {
                    return false;
                }
                next = self.next_held(op, tag, (next & !THEN) + (1 << 40));
            }
            return true;
        }
        // The reporting evaluator: each entry under its own path, its `if`
        // deciding its condition itself (`if_dispatched`).
        let mut valid = true;
        let mut next = self.next_kept(op, v, 0);
        while next != PAST {
            let (j, c) = ((next >> 32) as u32, next as SubId);
            let k2 = Some(KwSeg::Index(j));
            if !self.child(c, KwSeg::Name("allOf"), k2, None, v, ann.as_deref_mut()) {
                valid = false;
                if !self.reporting() {
                    return false;
                }
            }
            next = self.next_kept(op, v, j + 1);
        }
        valid
    }

    /// The tag of the dispatch of the `allOf` `op` ([`Op::AllOfBy`]) in `v`,
    /// for [`Self::next_held`]: `None` where `v` is no object. Out of line,
    /// so that [`Self::all_of_dispatched`] keeps its frame.
    #[inline(never)]
    fn tag_of(&self, op: &'p Op, v: Value<'i>) -> Option<Value<'i>> {
        let Op::AllOfBy(_, _, d) = *op else {
            unreachable!("called for an `allOf` with a dispatch")
        };
        let d = &self.p.dispatch[d as usize];
        (!d.name.is_empty() && v.is_object()).then(|| v.get(&d.name))
    }

    /// The verdict's [`Self::next_kept`], with the tag read already
    /// ([`Self::tag_of`]; `None`: the instance is no object) and the
    /// instance's [`type_bits`] in `from` (bits 32 to 39): from the entry
    /// whose index `from` holds (bits 40 on, [`INDEX`]), the next entry of
    /// the `allOf` `op` to be evaluated, in one word: its index, the type
    /// bits and [`DIRECT`] as `from` has them, and its subschema in the low
    /// half; [`PAST`] past the last. Where `from` has [`DIRECT`], an entry
    /// whose condition is exact (`program.rs`, `Program::exact`) and not
    /// ruled out is decided here: its `if` holds, so the entry holds or
    /// fails as its `then` does, which the word gives, with [`THEN`]; an
    /// entry without `then` holds and is passed over. (Its `else` is
    /// absent: `all_dispatch`.) Six words of arguments at most, all in
    /// registers on x86-64 as on aarch64.
    #[inline(never)]
    fn next_held(&self, op: &'p Op, tag: Option<Value<'i>>, from: u64) -> u64 {
        let Op::AllOfBy(a, _, d) = *op else {
            unreachable!("called for an `allOf` with a dispatch")
        };
        let p = self.p;
        let d = &p.dispatch[d as usize];
        let carried = from & (DIRECT | (0xff << 32));
        let bits = (from >> 32) as u8;
        let at = |j: usize, c: SubId| carried | ((j as u64) << 40) | u64::from(c);
        let skip = ((from >> 40) & INDEX) as usize;
        for (j, b) in d.branches.iter().enumerate().skip(skip) {
            if b.types != 0 && b.types & bits == 0 {
                continue;
            }
            let c = p.lists[a as usize + j];
            if matches!(b.tag, TagTest::None) && !b.required {
                return at(j, c);
            }
            // `ruled_out`, its type test made above.
            let out = match tag {
                None => false,
                Some(t) if !t.exists() => b.required,
                Some(t) => match b.tag {
                    TagTest::None => false,
                    TagTest::Const(k) => !p.consts[k as usize].0.matches(t),
                    TagTest::Enum(e) => !p.enums[e as usize].contains(t),
                },
            };
            if out {
                continue;
            }
            if carried & DIRECT == 0 || !b.exact {
                return at(j, c);
            }
            let Op::IfBy(k, _) = p.ops[p.subs[c as usize].at(0) as usize] else {
                unreachable!("an entry passed over is an `if` alone")
            };
            let t = p.ifs[k as usize].1;
            if t != NONE {
                return at(j, t) | THEN;
            }
        }
        PAST
    }

    /// The first entry from `from` on of the `allOf` `op` ([`Op::AllOfBy`])
    /// that `v` is to be evaluated against, its dispatch not ruling it out:
    /// its index in the high half, its subschema in the low half; [`PAST`]
    /// past the last. One word, returned in a register on every target (a
    /// pair was returned through the caller's frame on aarch64). The tag is
    /// read once a branch from `from` on tests it. Out of line, so that
    /// [`Self::all_of_dispatched`], on the recursion path, keeps its frame.
    /// The reporting evaluator's: the verdict's is [`Self::next_held`].
    #[inline(never)]
    fn next_kept(&self, op: &'p Op, v: Value<'i>, from: u32) -> u64 {
        let Op::AllOfBy(a, _, d) = *op else {
            unreachable!("called for an `allOf` with a dispatch")
        };
        let p = self.p;
        let d = &p.dispatch[d as usize];
        let at = |j: u32| (u64::from(j) << 32) | u64::from(p.lists[(a + j) as usize]);
        let mut tag = None;
        for (j, b) in d.branches.iter().enumerate().skip(from as usize) {
            let j = j as u32;
            if b.types != 0 && !type_matches_by_value(b.types, v) {
                continue;
            }
            if matches!(b.tag, TagTest::None) && !b.required {
                return at(j);
            }
            let t = *tag.get_or_insert_with(|| {
                (!d.name.is_empty() && v.is_object()).then(|| v.get(&d.name))
            });
            if !self.ruled_out(b, v, t) {
                return at(j);
            }
        }
        PAST
    }

    /// The subschemas of an `anyOf` or `oneOf` op, and its [`Dispatch`]
    /// ([`NONE`] for the kinds without one).
    #[inline(always)]
    fn branches(&self, op: &'p Op) -> (&'p [SubId], u32) {
        let (a, n, d) = match *op {
            Op::AnyOf(a, n) | Op::OneOf(a, n) => (a, n, NONE),
            Op::AnyOfBy(a, n, d) | Op::OneOfBy(a, n, d) => (a, n, d),
            _ => unreachable!("called for an `anyOf` or a `oneOf`"),
        };
        (&self.p.lists[a as usize..(a + n) as usize], d)
    }

    /// An `anyOf` without a [`Dispatch`].
    #[inline(never)]
    fn any_of_plain(&mut self, id: SubId, op: &'p Op, v: Value<'i>, ann: Option<&mut Ann>) -> bool {
        let (subs, _) = self.branches(op);
        self.any_of(id, subs, None, v, ann)
    }

    /// A `oneOf` without a [`Dispatch`].
    #[inline(never)]
    fn one_of_plain(&mut self, id: SubId, op: &'p Op, v: Value<'i>, ann: Option<&mut Ann>) -> bool {
        let (subs, _) = self.branches(op);
        self.one_of(id, subs, None, v, ann)
    }

    #[inline(never)]
    fn not_op(&mut self, id: SubId, t: SubId, v: Value<'i>) -> bool {
        self.mute += 1;
        let ok = self.child(t, KwSeg::Name("not"), None, None, v, None);
        self.mute -= 1;
        if !ok {
            return true;
        }
        self.fail(id, "not", || Rule::Not);
        false
    }

    #[inline(never)]
    fn if_op(&mut self, i: u32, v: Value<'i>, ann: Option<&mut Ann>) -> bool {
        let (c, t, e) = self.p.ifs[i as usize];
        let mut ann = ann;
        // `if` alone asserts nothing; it is evaluated only for the
        // annotations it may give.
        if ann.is_none() && !self.fmt() && t == NONE && e == NONE {
            return true;
        }
        self.mute += 1;
        let cond = match ann.as_deref_mut() {
            None => self.child(c, KwSeg::Name("if"), None, None, v, None),
            Some(a) => {
                let mut b = Ann::default();
                let ok = self.child(c, KwSeg::Name("if"), None, None, v, Some(&mut b));
                if ok {
                    a.merge(&b);
                }
                ok
            }
        };
        self.mute -= 1;
        if cond {
            t == NONE || self.child(t, KwSeg::Name("then"), None, None, v, ann)
        } else {
            e == NONE || self.child(e, KwSeg::Name("else"), None, None, v, ann)
        }
    }

    /// An `if` with a [`Dispatch`] of its condition ([`Op::IfBy`];
    /// `program.rs`, `add_dispatch`). Where nothing but the verdict is
    /// wanted (no annotation collected), a condition its dispatch decides
    /// ([`Self::if_decided`]) is not evaluated: one ruled out fails, as its
    /// evaluation would, and leaves no error behind; an exact one that is
    /// not ruled out holds. Where annotations are collected the `if` goes
    /// to [`Self::if_op`]: a condition that holds gives them, and the tag's
    /// lookup would only add to it (`gen/unevaluated_properties`:
    /// `METRICS.md`, round 53). A kind of its own, so that `if_op` stays as
    /// it is, on the recursion path too.
    #[inline(never)]
    fn if_dispatched(&mut self, op: &'p Op, v: Value<'i>, ann: Option<&mut Ann>) -> bool {
        let Op::IfBy(i, d) = *op else {
            unreachable!("called for an `if` with a dispatch")
        };
        if ann.is_some() || self.fmt() {
            return self.if_op(i, v, ann);
        }
        let (c, t, e) = self.p.ifs[i as usize];
        // `if` alone asserts nothing.
        if t == NONE && e == NONE {
            return true;
        }
        let cond = match self.if_decided(d, v) {
            Some(cond) => cond,
            None => {
                self.mute += 1;
                let cond = self.child(c, KwSeg::Name("if"), None, None, v, None);
                self.mute -= 1;
                cond
            }
        };
        if cond {
            t == NONE || self.child(t, KwSeg::Name("then"), None, None, v, None)
        } else {
            e == NONE || self.child(e, KwSeg::Name("else"), None, None, v, None)
        }
    }

    /// The condition of an `if` decided by its [`Dispatch`] (`program.rs`)
    /// for `v`, where nothing but its verdict is wanted: `Some(false)` where
    /// the dispatch rules it out (it would fail); `Some(true)` where it is
    /// exact (`Program::exact`), not ruled out, and the depth bound is
    /// further away than its evaluation would go ([`EXACT_DEPTH`]); else
    /// `None`: it is evaluated. Out of line, so that `if_dispatched`, on the
    /// recursion path, keeps its frame, and `rule_out` its two callers.
    #[inline(never)]
    fn if_decided(&self, d: u32, v: Value<'i>) -> Option<bool> {
        let d = &self.p.dispatch[d as usize];
        let tag = (!d.name.is_empty() && v.is_object()).then(|| v.get(&d.name));
        let b = d.branches.first()?;
        if self.ruled_out(b, v, tag) {
            return Some(false);
        }
        (b.exact && self.depth + EXACT_DEPTH < MAX_DEPTH).then_some(true)
    }

    /// The numeric keywords of a subschema in a frame ([`Self::number`]'s
    /// copy for `op`).
    #[inline(never)]
    fn number_op(&mut self, id: SubId, i: u32, r: Ints, v: Value<'i>) -> bool {
        self.number::<OP>(id, i, r, v)
    }

    /// The string keywords of a subschema in a frame ([`Self::string`]'s
    /// copy for `op`).
    #[inline(never)]
    fn string_op(&mut self, id: SubId, i: u32, v: Value<'i>) -> bool {
        let spec = &self.p.strs[i as usize];
        self.string::<OP>(id, spec, v)
    }

    /// A count while errors may be reported (`maxItems`, `minItems`,
    /// `maxProperties`, `minProperties`); the verdict's `op` decides
    /// these itself, a comparison each.
    #[inline(never)]
    fn count_op(&mut self, id: SubId, op: &'p Op, len: u64) -> bool {
        match *op {
            Op::MaxItems(max) if len > max => {
                self.fail(id, "maxItems", || Rule::MaxItems { len, max });
            }
            Op::MinItems(min) if len < min => {
                self.fail(id, "minItems", || Rule::MinItems { len, min });
            }
            Op::MaxProps(max) if len > max => {
                self.fail(id, "maxProperties", || Rule::MaxProperties { len, max });
            }
            Op::MinProps(min) if len < min => {
                self.fail(id, "minProperties", || Rule::MinProperties { len, min });
            }
            _ => return true,
        }
        false
    }

    #[inline(never)]
    fn unique_op(&mut self, id: SubId, v: Value<'i>) -> bool {
        match first_duplicate(v) {
            None => true,
            Some((i, j)) => {
                self.fail(id, "uniqueItems", || Rule::Unique(i, j));
                false
            }
        }
    }

    /// The item keywords. The verdict's evaluator only chooses here, each
    /// way out a call in tail position, as [`Self::eval`] does: an array
    /// whose subschema has `items` and no `prefixItems` or `contains`, and
    /// which records no annotation, goes to [`Self::items_all`], every
    /// other one to [`Self::items_general`]. The reporting evaluator
    /// evaluates them all here, as before. (In the general loop each item
    /// was looked up again, and an item under a `$ref` alone, 30% of the
    /// tuning set's items, went through `eval`, `small` and `through`
    /// before its target: `METRICS.md`, round 52.)
    #[inline(never)]
    fn items_op(&mut self, id: SubId, i: u32, v: Value<'i>, ann: Option<&mut Ann>) -> bool {
        let spec = &self.p.arrs[i as usize];
        if E {
            return self.items(id, spec, v, ann);
        }
        match spec.items {
            Some(it) if ann.is_none() && spec.prefix.1 == 0 && spec.contains.is_none() => {
                self.items_all(it, v)
            }
            _ => self.items_general(id, i, v, ann),
        }
    }

    /// [`Self::items`] in the verdict's evaluator, out of line, as
    /// `items_op` ran it before it chose: given what `items_op` is given, so
    /// that `items_op` leaves for it by a jump, and with the frame the loop
    /// had there. (Given the spec, with `items` inlined by force, the loop's
    /// frames grew by 16 bytes, this one on x86-64 and the reporting
    /// evaluator's `items_op` on aarch64: `METRICS.md`, round 52.)
    #[inline(never)]
    fn items_general(&mut self, id: SubId, i: u32, v: Value<'i>, ann: Option<&mut Ann>) -> bool {
        let spec = &self.p.arrs[i as usize];
        self.items(id, spec, v, ann)
    }

    /// `items` alone in the verdict's evaluator (no `prefixItems`, no
    /// `contains`, no annotation recorded): every item against subschema
    /// `it`, which is read once for the whole array and not once an item.
    /// A `$ref` alone is followed to its target here, as [`Self::through`]
    /// follows it, at the depth its frames would give; a target that is
    /// only `type` is checked inline, as [`Self::child`] checks it; a
    /// schema object goes to its frame ([`Self::framed`]) without
    /// [`Self::eval`]'s choice; any other kind to `eval`. The depth does
    /// not change from one item to the next, so each item is decided as
    /// `child` and `through` decide it.
    #[inline(never)]
    fn items_all(&mut self, it: SubId, v: Value<'i>) -> bool {
        let p = self.p;
        let (mut s, mut t, mut hops) = (&p.subs[it as usize], it, 0);
        while s.kind == Kind::Ref && self.depth + hops < MAX_DEPTH {
            // Its one op names the target (`program::classify`).
            let Op::Ref(next) = p.ops[s.start as usize] else {
                unreachable!("a `$ref` alone is one `Op::Ref`")
            };
            t = next;
            s = &p.subs[t as usize];
            hops += 1;
        }
        self.depth += hops;
        let leaf = s.leaf;
        let ok = if leaf != 0 && self.depth < MAX_DEPTH {
            v.array_iter().all(|item| type_matches(leaf, item))
        } else if s.kind == Kind::Schema {
            v.array_iter().all(|item| self.framed(t, item, None, s))
        } else {
            v.array_iter().all(|item| self.eval(t, item, None))
        };
        self.depth -= hops;
        ok
    }

    #[inline(never)]
    fn uneval_items(&mut self, u: SubId, v: Value<'i>, ann: Option<&mut Ann>) -> bool {
        let a = ann.expect("a subschema with unevaluatedItems records annotations");
        let mut valid = true;
        for (j, item) in v.array_iter().enumerate() {
            if !a.items.get(j) {
                let seg = Some(Seg::Index(j as u32));
                if !self.child(u, KwSeg::Name("unevaluatedItems"), None, seg, item, None) {
                    valid = false;
                    if !self.reporting() {
                        return false;
                    }
                }
            }
        }
        a.items.set_all(v.len());
        valid
    }

    #[inline(never)]
    fn uneval_props(&mut self, u: SubId, v: Value<'i>, ann: Option<&mut Ann>) -> bool {
        let a = ann.expect("a subschema with unevaluatedProperties records annotations");
        let mut valid = true;
        for (j, (key, val)) in v.object_iter().enumerate() {
            if !a.props.get(j) {
                let seg = Some(Seg::Key(key));
                let kw = KwSeg::Name("unevaluatedProperties");
                if !self.child(u, kw, None, seg, val, None) {
                    valid = false;
                    if !self.reporting() {
                        return false;
                    }
                }
            }
        }
        a.props.set_all(v.len());
        valid
    }

    /// The branches of an `anyOf` or `oneOf` that its [`Dispatch`]
    /// (`program.rs`) rules out for `v`, with the tag's value read once.
    fn rule_out(&self, d: u32, v: Value<'i>) -> Ruling<'p, 'i> {
        let d = &self.p.dispatch[d as usize];
        let tag = (!d.name.is_empty() && v.is_object()).then(|| v.get(&d.name));
        Some((&d.branches, tag))
    }

    /// An `anyOf` with a [`Dispatch`]: the branches the dispatch rules out
    /// are not evaluated.
    #[inline(never)]
    fn any_of_dispatched(
        &mut self,
        id: SubId,
        op: &'p Op,
        v: Value<'i>,
        ann: Option<&mut Ann>,
    ) -> bool {
        let (subs, d) = self.branches(op);
        let rule = self.rule_out(d, v);
        self.any_of(id, subs, rule, v, ann)
    }

    /// A `oneOf` with a [`Dispatch`], as `any_of_dispatched`.
    #[inline(never)]
    fn one_of_dispatched(
        &mut self,
        id: SubId,
        op: &'p Op,
        v: Value<'i>,
        ann: Option<&mut Ann>,
    ) -> bool {
        let (subs, d) = self.branches(op);
        let rule = self.rule_out(d, v);
        self.one_of(id, subs, rule, v, ann)
    }

    /// Branch `j` of an `anyOf` or `oneOf` is ruled out for `v` by the
    /// keyword's [`Dispatch`] (`rule`; `None`: there is none). Inlined in
    /// each loop that asks, with [`Self::ruled_out`]: without a dispatch
    /// it folds away, and with one the test is the loop's own code.
    #[inline(always)]
    fn out(&self, rule: Ruling<'p, 'i>, j: usize, v: Value<'i>) -> bool {
        match rule {
            Some((b, tag)) => self.ruled_out(&b[j], v, tag),
            None => false,
        }
    }

    /// Branch `b` is ruled out for `v`, whose tag is `tag` (`None`: not an
    /// object, or no tag): one of its own assertions fails.
    #[inline(always)]
    fn ruled_out(&self, b: &Branch, v: Value<'_>, tag: Option<Value<'_>>) -> bool {
        if b.types != 0 && !type_matches_by_value(b.types, v) {
            return true;
        }
        let Some(t) = tag else { return false };
        if !t.exists() {
            return b.required;
        }
        match b.tag {
            TagTest::None => false,
            TagTest::Const(c) => !self.p.consts[c as usize].0.matches(t),
            TagTest::Enum(e) => !self.p.enums[e as usize].contains(t),
        }
    }

    #[inline(always)]
    fn any_of(
        &mut self,
        id: SubId,
        subs: &'p [SubId],
        rule: Ruling<'p, 'i>,
        v: Value<'i>,
        ann: Option<&mut Ann>,
    ) -> bool {
        self.mute += 1;
        let mut any = false;
        let kw = KwSeg::Name("anyOf");
        match ann {
            // Nothing reads the annotations: the first match decides.
            None if !self.fmt() => {
                for (j, &c) in subs.iter().enumerate() {
                    if self.out(rule, j, v) {
                        continue;
                    }
                    if self.child(c, kw, Some(KwSeg::Index(j as u32)), None, v, None) {
                        any = true;
                        break;
                    }
                }
            }
            // Every match's `format` annotations.
            None => {
                for (j, &c) in subs.iter().enumerate() {
                    if self.out(rule, j, v) {
                        continue;
                    }
                    any |= self.child(c, kw, Some(KwSeg::Index(j as u32)), None, v, None);
                }
            }
            Some(a) => {
                for (j, &c) in subs.iter().enumerate() {
                    if self.out(rule, j, v) {
                        continue;
                    }
                    let mut b = Ann::default();
                    if self.child(c, kw, Some(KwSeg::Index(j as u32)), None, v, Some(&mut b)) {
                        any = true;
                        a.merge(&b);
                    }
                }
            }
        }
        self.mute -= 1;
        if any {
            return true;
        }
        if self.reporting() {
            let why = self.why_not(subs, "anyOf", v);
            let n = subs.len();
            self.report(id, "anyOf", Rule::NoneMatch { n, why });
        }
        false
    }

    #[inline(always)]
    fn one_of(
        &mut self,
        id: SubId,
        subs: &'p [SubId],
        rule: Ruling<'p, 'i>,
        v: Value<'i>,
        ann: Option<&mut Ann>,
    ) -> bool {
        let listing = self.reporting();
        let want = ann.is_some();
        self.mute += 1;
        let mut matched: Vec<usize> = Vec::new();
        let mut count = 0;
        // The first match's annotations, kept only when they are wanted.
        let mut first: Option<Ann> = None;
        for (j, &c) in subs.iter().enumerate() {
            if self.out(rule, j, v) {
                continue;
            }
            let k2 = Some(KwSeg::Index(j as u32));
            let ok = if want {
                let mut b = Ann::default();
                let ok = self.child(c, KwSeg::Name("oneOf"), k2, None, v, Some(&mut b));
                if ok && count == 0 {
                    first = Some(b);
                }
                ok
            } else {
                self.child(c, KwSeg::Name("oneOf"), k2, None, v, None)
            };
            if ok {
                count += 1;
                if listing {
                    matched.push(j);
                } else if count > 1 {
                    // Decided: more than one matches.
                    break;
                }
            }
        }
        self.mute -= 1;
        if count == 1 {
            if let (Some(a), Some(f)) = (ann, &first) {
                a.merge(f);
            }
            return true;
        }
        if self.reporting() {
            let rule = if count == 0 {
                let why = self.why_not(subs, "oneOf", v);
                Rule::NoneMatch { n: subs.len(), why }
            } else {
                Rule::ManyMatch(matched.into_boxed_slice())
            };
            self.report(id, "oneOf", rule);
        }
        false
    }

    /// For a failed `anyOf` or `oneOf` (when errors are reported): the
    /// first error of each subschema, so the message says what each wanted.
    ///
    /// Each subschema is evaluated again for it, and a failed `anyOf` or
    /// `oneOf` in one looks for its own reasons in the same way. So the
    /// reasons end [`MAX_REASONS`] levels deep, and where the nested ones
    /// would take more than [`REASONS_LEFT`] subschemas in all: the error
    /// there names none ("matches none of the N subschemas"), never a part
    /// of them. Without an end, a schema of which `k` alternatives refer
    /// back to it (a tree of nodes, one alternative a kind of node) takes
    /// `k` to the instance's depth steps: about 300 bytes, ten levels deep,
    /// took seconds and more than a gigabyte. With it, at most the
    /// alternatives and that number, times a verdict. The verdict is not
    /// concerned: it is known before the reasons are looked for.
    #[cold]
    fn why_not(
        &mut self,
        subs: &'p [SubId],
        kw: &'static str,
        v: Value<'i>,
    ) -> Vec<(usize, ValidationError<'p, 'i>)> {
        let mut why = Vec::new();
        let (level, taken) = (self.reasons / REASONS_LEVEL, self.reasons % REASONS_LEVEL);
        if level == 0 {
            self.reasons = REASONS_LEVEL;
        } else if level < MAX_REASONS && subs.len() <= usize::from(REASONS_LEFT - taken) {
            self.reasons += REASONS_LEVEL + subs.len() as u16;
        } else {
            return why;
        }
        for (i, &c) in subs.iter().enumerate() {
            let before = self.errors.len();
            let k2 = Some(KwSeg::Index(i as u32));
            self.child(c, KwSeg::Name(kw), k2, None, v, None);
            if self.errors.len() > before {
                why.push((i, self.errors.swap_remove(before)));
            }
            self.errors.truncate(before);
        }
        self.reasons -= REASONS_LEVEL;
        why
    }

    /// `C` names the caller ([`OP`], [`SCALAR`], [`KEPT`], [`AGAIN`]): each
    /// gets a copy of its own, with its comparisons inlined in it and it in
    /// its one caller ([`Self::number_op`], `scalar`, `scalar_kept`,
    /// `scalar_report`). Shared, or forced inline, the comparisons become
    /// calls, 28 instructions more on a bound.
    ///
    /// A 64-bit integer among `r`, the integers the spec holds for
    /// ([`Ints`]), holds by its node alone, before the spec is read: most
    /// numbers are such integers, and most hold. Any other 64-bit integer
    /// is made into its number from the value that test read, as
    /// [`Num::of`] makes it.
    fn number<const C: u8>(&mut self, id: SubId, i: u32, r: Ints, v: Value<'i>) -> bool {
        let n = match v.as_i64() {
            Some(x) if i64::from(r.lo) <= x && x <= i64::from(r.hi) => return true,
            Some(x) => Num::Int(i128::from(x)),
            None => match Num::of(v) {
                Some(n) => n,
                None => return true,
            },
        };
        let spec: &'p NumSpec<'r> = &self.p.nums[i as usize];
        let mut valid = true;
        // Straight-line, one comparison per bound present.
        macro_rules! bound {
            ($b:expr, $kw:expr, $bad:pat, $which:expr) => {
                if let Some(b) = &$b {
                    if matches!(crate::num::cmp(&n, b), $bad) {
                        valid = false;
                        if !self.reports::<C>() {
                            return false;
                        }
                        let n = n.clone().into_owned();
                        let rule = Rule::Bound {
                            spec: i,
                            which: $which,
                            n,
                        };
                        self.report(id, $kw, rule);
                    }
                }
            };
        }
        bound!(spec.max, "maximum", Ordering::Greater, 0);
        bound!(
            spec.exmax,
            "exclusiveMaximum",
            Ordering::Greater | Ordering::Equal,
            1
        );
        bound!(spec.min, "minimum", Ordering::Less, 2);
        bound!(
            spec.exmin,
            "exclusiveMinimum",
            Ordering::Less | Ordering::Equal,
            3
        );
        if let Some((m, orig)) = &spec.mult {
            if !m.holds(&n, orig) {
                self.fail_as::<C>(id, "multipleOf", || Rule::MultipleOf {
                    spec: i,
                    n: n.clone().into_owned(),
                });
                valid = false;
            }
        }
        valid
    }

    /// A copy per caller (`C`), as [`Self::number`].
    fn string<const C: u8>(&mut self, id: SubId, spec: &'p StrSpec, v: Value<'i>) -> bool {
        let text = v.as_str().unwrap_or("");
        let mut valid = true;
        if spec.min.is_some() || spec.max.is_some() {
            // A string has at most as many code points as bytes and at
            // least a quarter as many: the byte length often decides.
            let bytes = text.len() as u64;
            let max_ok = spec.max.is_none_or(|m| bytes <= m);
            let min_ok = spec.min.is_none_or(|m| bytes.div_ceil(4) >= m);
            if !(max_ok && min_ok) {
                let len = text.chars().count() as u64;
                if let Some(max) = spec.max.filter(|&m| len > m) {
                    valid = false;
                    if !self.reports::<C>() {
                        return false;
                    }
                    self.report(id, "maxLength", Rule::MaxLength { len, max });
                }
                if let Some(min) = spec.min.filter(|&m| len < m) {
                    valid = false;
                    if !self.reports::<C>() {
                        return false;
                    }
                    self.report(id, "minLength", Rule::MinLength { len, min });
                }
            }
        }
        if let Some(pi) = spec.pattern {
            if !self.p.pats[pi as usize].1.is_match(text) {
                self.fail_as::<C>(id, "pattern", || Rule::Pattern(pi));
                valid = false;
            }
        }
        valid
    }

    fn items(
        &mut self,
        id: SubId,
        spec: &'p ArrSpec,
        v: Value<'i>,
        mut ann: Option<&mut Ann>,
    ) -> bool {
        let p = self.p;
        let (pa, pn) = spec.prefix;
        let prefix = &p.lists[pa as usize..(pa + pn) as usize];
        // Every match is counted only if something reads the count or the
        // matched items; otherwise enough matches decide `contains`.
        let count_all = ann.is_some() || spec.max_contains.is_some() || self.fmt();
        let need = spec.min_contains.unwrap_or(1);
        let mut contained = 0u64;
        let mut valid = true;
        for (j, item) in v.array_iter().enumerate() {
            let seg = Some(Seg::Index(j as u32));
            let applied = if j < prefix.len() {
                let k2 = Some(KwSeg::Index(j as u32));
                Some(self.child(
                    prefix[j],
                    Self::written(|| p.subs[id as usize].items_names().0, "prefixItems"),
                    k2,
                    seg,
                    item,
                    None,
                ))
            } else {
                spec.items.map(|it| {
                    self.child(
                        it,
                        Self::written(|| p.subs[id as usize].items_names().1, "items"),
                        None,
                        seg,
                        item,
                        None,
                    )
                })
            };
            match applied {
                Some(ok) => {
                    if let Some(a) = ann.as_deref_mut() {
                        a.items.set(j);
                    }
                    if !ok {
                        valid = false;
                        if !self.reporting() {
                            return false;
                        }
                    }
                }
                // Nothing applies to the rest but `contains`.
                None if spec.contains.is_none() || (!count_all && contained >= need) => break,
                None => {}
            }
            if let Some((c, marks)) = spec.contains {
                if count_all || contained < need {
                    self.mute += 1;
                    let ok = self.child(c, KwSeg::Name("contains"), None, seg, item, None);
                    self.mute -= 1;
                    if ok {
                        contained += 1;
                        if let Some(a) = ann.as_deref_mut().filter(|_| marks) {
                            a.items.set(j);
                        }
                    }
                }
            }
        }
        if spec.contains.is_some() {
            if contained < need {
                valid = false;
                if !self.reporting() {
                    return false;
                }
                let (kw, rule) = match spec.min_contains {
                    None => ("contains", Rule::Contains),
                    Some(min) => (
                        "minContains",
                        Rule::MinContains {
                            count: contained,
                            min,
                        },
                    ),
                };
                self.report(id, kw, rule);
            }
            if let Some(max) = spec.max_contains.filter(|&m| contained > m) {
                valid = false;
                self.fail(id, "maxContains", || Rule::MaxContains {
                    count: contained,
                    max,
                });
            }
        }
        valid
    }

    /// One member's subschemas: its `properties` subschema (`slot`'s),
    /// every `patternProperties` subschema whose pattern matches its name,
    /// or else `additionalProperties`. Out of line: the passes over the
    /// members decide a member without patterns themselves
    /// ([`Self::member_here`]) and call this for an object with patterns
    /// (the verdict's `object_quick` and `object_required`, the reporting
    /// evaluator's `object_in_order`), and so does `object_required`'s
    /// second pass, over the containers past its buffer.
    #[inline(never)]
    fn member(
        &mut self,
        spec: &'p ObjSpec,
        j: usize,
        key: &'i str,
        val: Value<'i>,
        slot: Option<usize>,
        mut ann: Option<&mut Ann>,
    ) -> bool {
        let p = self.p;
        let seg = Some(Seg::Key(key));
        let mut matched = false;
        let mut valid = true;
        macro_rules! check {
            ($ok:expr) => {
                if !$ok {
                    valid = false;
                    if !self.reporting() {
                        return false;
                    }
                }
            };
        }
        if let Some(slot) = slot {
            let sub = spec.props[slot];
            if sub != NONE {
                matched = true;
                if let Some(a) = ann.as_deref_mut() {
                    a.props.set(j);
                }
                let k2 = Some(KwSeg::Name(&spec.names[slot]));
                check!(self.child(sub, KwSeg::Name("properties"), k2, seg, val, None));
            }
        }
        for &(pi, sub) in &spec.patterns {
            let (src, re) = &p.pats[pi as usize];
            if re.is_match(key) {
                matched = true;
                if let Some(a) = ann.as_deref_mut() {
                    a.props.set(j);
                }
                let k2 = Some(KwSeg::Name(src.as_str()));
                check!(self.child(sub, KwSeg::Name("patternProperties"), k2, seg, val, None));
            }
        }
        if !matched && spec.additional != NONE {
            if let Some(a) = ann {
                a.props.set(j);
            }
            let kw = KwSeg::Name("additionalProperties");
            check!(self.child(spec.additional, kw, None, seg, val, None));
        }
        valid
    }

    /// [`Self::member`], inlined in the passes over the members (the
    /// verdict's `object_quick` and `object_required`, the reporting
    /// evaluator's `object_in_order`) for an object without
    /// `patternProperties`: a member then has one subschema at most, its
    /// `properties` subschema or else
    /// `additionalProperties`, entered from the pass itself, and a member
    /// with none costs nothing past its lookup. An object with patterns
    /// calls `member`. (Called once a member, `member` saved its six
    /// registers and took ten arguments, four of them on the stack, for
    /// what is mostly one subschema's call: `METRICS.md`, rounds 20 and
    /// 23.)
    #[inline(always)]
    fn member_here(
        &mut self,
        spec: &'p ObjSpec,
        j: usize,
        key: &'i str,
        val: Value<'i>,
        slot: Option<usize>,
        ann: Option<&mut Ann>,
    ) -> bool {
        if !spec.patterns.is_empty() {
            return self.member(spec, j, key, val, slot, ann);
        }
        let (t, k1, k2) = match slot.map(|s| (s, spec.props[s])) {
            // The verdict reads no keyword path: it takes no name.
            Some((s, sub)) if sub != NONE => (
                sub,
                KwSeg::Name("properties"),
                E.then(|| KwSeg::Name(&spec.names[s])),
            ),
            _ => (spec.additional, KwSeg::Name("additionalProperties"), None),
        };
        if t == NONE {
            return true;
        }
        if let Some(a) = ann {
            a.props.set(j);
        }
        self.child(t, k1, k2, Some(Seg::Key(key)), val, None)
    }

    /// The member keywords for the verdict, for an object without
    /// `required` and `dependentRequired` ([`Op::Object`]): one pass over
    /// its members, each member without patterns decided in the pass
    /// ([`Self::member_here`]). An object with them is an
    /// [`Op::Required`], whose pass is [`Self::object_required`]: the
    /// choice is made when the schema is compiled. (With the inlined member
    /// in the one function that also defers containers, a pass that only
    /// defers them was 6 to 8% slower on Zen 3, with fewer instructions;
    /// with the choice made in a function of the evaluator, a jump at
    /// every object, the smallest objects with `required` were a
    /// nanosecond slower: `METRICS.md`, round 20.) Written into `op`, so
    /// that [`Self::object_quick_plain`], which it names, lies beside the
    /// verdict's `eval`: out of line, it named that pass after the
    /// evaluator's other functions, and the functions round 62's form
    /// added to the verdict put the pass in the sets of Zen 3's op cache
    /// that `one` and `eval` use, so that every error on two schema.org
    /// schemas, whose reports hand most members to the verdict, was 10 to
    /// 16% slower (`METRICS.md`, round 63).
    #[inline(always)]
    fn object_quick(&mut self, oi: u32, v: Value<'i>, ann: Option<&mut Ann>) -> bool {
        let spec: &'p ObjSpec = &self.p.objs[oi as usize];
        let plain = spec.plain();
        if plain & PLAIN_VERDICT == 0 || ann.is_some() || self.depth + 1 >= MAX_DEPTH {
            return if spec.names.len() > 64 {
                self.pass_quick_wide(oi, v, ann)
            } else {
                self.pass_quick_narrow(oi, v, ann)
            };
        }
        self.object_quick_plain(oi, v)
    }

    /// [`Self::object_quick`] for a spec whose members alone decide it
    /// (`program::Plain`), with no record of evaluated members and the
    /// depth bound two levels away or more, which is nearly every object:
    /// each member is checked against its name's code ([`Self::member_plain`];
    /// `program.rs`, `LEAVES`), one word that its lookup reads beside the
    /// name, where the member's subschema was found by the slot and then by
    /// its id. Out of line, so that `object_quick` only chooses the pass and
    /// leaves by a jump, saving no register. It looks its spec up itself:
    /// given the spec by reference, the compiler read ten of its fields
    /// before the loop, at every object (`METRICS.md`, round 61).
    #[inline(never)]
    fn object_quick_plain(&mut self, oi: u32, v: Value<'i>) -> bool {
        let spec: &'p ObjSpec = &self.p.objs[oi as usize];
        let pl: &'p Plain = &self.p.plains[oi as usize];
        for (key, val) in v.object_iter() {
            let (slot, to) = pl.member(&spec.names, key);
            if !self.member_plain(spec, key, val, slot, to) {
                return false;
            }
        }
        true
    }

    /// One member of a plain pass, checked against its code
    /// (`program.rs`, `LEAVES`): its value's type, its subschema, or, for an
    /// object with `patternProperties`, [`Self::member`].
    #[inline(always)]
    fn member_plain(
        &mut self,
        spec: &'p ObjSpec,
        key: &'i str,
        val: Value<'i>,
        slot: Option<usize>,
        to: u32,
    ) -> bool {
        if to >= LEAVES {
            return type_holds(to, val);
        }
        if to == PATTERNS {
            return self.member(spec, 0, key, val, slot, None);
        }
        self.member_eval(to, val)
    }

    /// The subschema a member's code names (`program.rs`, `LEAVES`)
    /// evaluated: itself, or, for a `$ref` alone, its target one level
    /// deeper, where [`Self::through`] evaluates it.
    #[inline(always)]
    fn member_eval(&mut self, to: u32, val: Value<'i>) -> bool {
        if to & ASSERTS != 0 {
            return self.asserts(to & ID, val);
        }
        if to & HOP == 0 {
            return self.eval(to, val, None);
        }
        self.depth += 1;
        let ok = self.eval(to & ID, val, None);
        self.depth -= 1;
        ok
    }

    /// [`Self::object_quick`] for any spec with at most 64 names, whatever
    /// its keywords and the evaluator's state, its seen slots in one
    /// [`Word`] (reached through a pass-on, so that it lies after the
    /// piece).
    #[inline(never)]
    fn object_quick_narrow(&mut self, oi: u32, v: Value<'i>, ann: Option<&mut Ann>) -> bool {
        let spec: &'p ObjSpec = &self.p.objs[oi as usize];
        self.quick_pass::<Word>(spec, v, ann)
    }

    /// [`Self::object_quick_narrow`] for a spec with more than 64 names, its
    /// seen slots in [`Bits`].
    #[inline(never)]
    fn object_quick_wide(&mut self, oi: u32, v: Value<'i>, ann: Option<&mut Ann>) -> bool {
        let spec: &'p ObjSpec = &self.p.objs[oi as usize];
        self.quick_pass::<Bits>(spec, v, ann)
    }

    /// The pass of [`Self::object_quick`] where the plain one does not do.
    /// In one word ([`Word`]) each slot found is recorded and each member
    /// decided whatever the spec holds: a spec without member keywords has
    /// no subschema for any member, so that [`Self::member_here`] returns at
    /// once, and an untracked slot is read by nothing; the two flags were
    /// tested at every member.
    #[inline(always)]
    fn quick_pass<S: Seen>(
        &mut self,
        spec: &'p ObjSpec,
        v: Value<'i>,
        mut ann: Option<&mut Ann>,
    ) -> bool {
        let mut seen = S::default();
        if spec.pass() {
            for (j, (key, val)) in v.object_iter().enumerate() {
                let slot = spec.find_quick(key);
                if S::WORD || spec.track_seen {
                    if let Some(s) = slot {
                        seen.set(s);
                    }
                }
                if !S::WORD && !spec.members {
                    continue;
                }
                if !self.member_here(spec, j, key, val, slot, ann.as_deref_mut()) {
                    return false;
                }
            }
        }
        self.object_after(spec, &seen, v, ann)
    }

    /// The member keywords for the verdict, for an object with `required`
    /// or `dependentRequired` ([`Op::Required`]): scalar members are
    /// evaluated as the pass meets them, container-valued ones only once
    /// those hold (`jsonschema`'s order), so that a missing name is found
    /// before deep values are evaluated. The first [`DEFER`] containers
    /// wait in a buffer, so a valid object with few of them costs no
    /// second pass; the rest are found again by a pass over the members
    /// from where the buffer filled, which evaluates each by
    /// [`Self::member`]. The pass and the buffer's members decide a member
    /// without patterns themselves ([`Self::member_here`]). (Inlined in a
    /// pass that defers, the member cost an object whose members all wait
    /// 6 to 10% on Zen 3 while the lookup's loop held a call of `bcmp`;
    /// with the verdict's lookup holding none, [`ObjSpec::find_quick`], it
    /// costs that pass nothing: `METRICS.md`, rounds 20 and 23.)
    ///
    /// Before the pass, an object with fewer members than `required` has
    /// distinct names fails ([`ObjSpec::min_len`]): one comparison, where
    /// the pass would look up every member and evaluate the scalar ones
    /// before it found a name missing. `jsonschema` checks `required`
    /// before the members by looking each name up; most of SchemaStore's
    /// invalid instances that lack a name lack it so (`METRICS.md`,
    /// round 28).
    #[inline(never)]
    fn object_required(&mut self, oi: u32, v: Value<'i>, ann: Option<&mut Ann>) -> bool {
        let spec: &'p ObjSpec = &self.p.objs[oi as usize];
        if v.len() < spec.min_len() {
            return false;
        }
        let plain = spec.plain();
        if plain & PLAIN_VERDICT == 0 || ann.is_some() || self.depth + 1 >= MAX_DEPTH {
            return if spec.names.len() > 64 {
                self.pass_required_wide(oi, v, ann)
            } else {
                self.pass_required_narrow(oi, v, ann)
            };
        }
        self.object_required_plain(oi, v)
    }

    /// [`Self::object_required`] after `min_len` for a spec that `required`
    /// and its members alone decide (`program::Plain`; no
    /// `patternProperties`), with no record of evaluated members and within
    /// the depth bound. Out of line as [`Self::object_quick_plain`] is. A
    /// container whose member's code is a type is decided where it is met; a
    /// deferred one waits as its value and its code.
    #[inline(never)]
    fn object_required_plain(&mut self, oi: u32, v: Value<'i>) -> bool {
        let spec: &'p ObjSpec = &self.p.objs[oi as usize];
        let pl: &'p Plain = &self.p.plains[oi as usize];
        let mut seen = Word::default();
        let mut deferred: [Option<(Value<'i>, u32)>; DEFER] = [None; DEFER];
        let mut n = 0;
        let mut it = v.object_iter();
        // The members left where the first container past the buffer is.
        let mut rest = None;
        while let Some((key, val)) = it.next() {
            let (slot, to) = pl.member(&spec.names, key);
            if let Some(s) = slot {
                seen.set(s);
            }
            if to >= LEAVES {
                if !type_holds(to, val) {
                    return false;
                }
                continue;
            }
            if matches!(val.value_type(), ValueType::Array | ValueType::Object) {
                if n < DEFER {
                    deferred[n] = Some((val, to));
                    n += 1;
                } else if rest.is_none() {
                    rest = Some(it.len() + 1);
                }
                continue;
            }
            if !self.member_eval(to, val) {
                return false;
            }
        }
        if !seen.required(spec) {
            return false;
        }
        for d in &deferred {
            let &Some((val, to)) = d else { break };
            if !self.member_eval(to, val) {
                return false;
            }
        }
        match rest {
            Some(left) => self.containers_left(oi, v, left),
            None => true,
        }
    }

    /// The containers past [`Self::object_required_plain`]'s buffer, among
    /// the last `left` members: rare, out of line, called in tail position.
    #[inline(never)]
    fn containers_left(&mut self, oi: u32, v: Value<'i>, left: usize) -> bool {
        let (spec, pl) = (&self.p.objs[oi as usize], &self.p.plains[oi as usize]);
        for (key, val) in v.object_iter().skip(v.len() - left) {
            if matches!(val.value_type(), ValueType::Array | ValueType::Object) {
                let (_, to) = pl.member(&spec.names, key);
                if to < LEAVES && !self.member_eval(to, val) {
                    return false;
                }
            }
        }
        true
    }

    /// [`Self::object_required`], after `min_len`, for any spec with at most
    /// 64 names, as [`Self::object_quick_narrow`].
    #[inline(never)]
    fn object_required_narrow(&mut self, oi: u32, v: Value<'i>, ann: Option<&mut Ann>) -> bool {
        let spec: &'p ObjSpec = &self.p.objs[oi as usize];
        self.required_pass::<Word>(spec, v, ann)
    }

    /// [`Self::object_required_narrow`] for a spec with more than 64 names,
    /// its seen slots in [`Bits`].
    #[inline(never)]
    fn object_required_wide(&mut self, oi: u32, v: Value<'i>, ann: Option<&mut Ann>) -> bool {
        let spec: &'p ObjSpec = &self.p.objs[oi as usize];
        self.required_pass::<Bits>(spec, v, ann)
    }

    /// The pass of [`Self::object_required`] where the plain one does not
    /// do, after `min_len`. A spec with `required` or `dependentRequired`
    /// tracks its slots, so that in one word ([`Word`]) each slot found is
    /// recorded with no test of the flag, and each member is decided as in
    /// [`Self::quick_pass`] (a spec of `required` alone, with no member
    /// keywords, is rare: 0.02 objects a SchemaStore validation of the
    /// tuning set, against 27.6 with `required`).
    #[inline(always)]
    fn required_pass<S: Seen>(
        &mut self,
        spec: &'p ObjSpec,
        v: Value<'i>,
        mut ann: Option<&mut Ann>,
    ) -> bool {
        let mut seen = S::default();
        // Empty entries are `None`, one word written each, where a placeholder
        // member took six stores each at every object.
        let mut deferred: [Option<(usize, u32, &'i str, Value<'i>)>; DEFER] = [None; DEFER];
        let mut n = 0;
        // The member where the first container past the buffer is.
        let mut rest = None;
        if spec.pass() {
            for (j, (key, val)) in v.object_iter().enumerate() {
                let slot = spec.find_quick(key);
                if S::WORD || spec.track_seen {
                    if let Some(s) = slot {
                        seen.set(s);
                    }
                }
                if !S::WORD && !spec.members {
                    continue;
                }
                if matches!(val.value_type(), ValueType::Array | ValueType::Object) {
                    if n < DEFER {
                        deferred[n] = Some((j, slot.map_or(NONE, |s| s as u32), key, val));
                        n += 1;
                    } else if rest.is_none() {
                        rest = Some(j);
                    }
                    continue;
                }
                if !self.member_here(spec, j, key, val, slot, ann.as_deref_mut()) {
                    return false;
                }
            }
        }
        if !names_hold(spec, &seen) {
            return false;
        }
        for &(j, slot, key, val) in deferred[..n].iter().flatten() {
            let slot = (slot != NONE).then_some(slot as usize);
            if !self.member_here(spec, j, key, val, slot, ann.as_deref_mut()) {
                return false;
            }
        }
        if let Some(from) = rest {
            for (j, (key, val)) in v.object_iter().enumerate().skip(from) {
                if matches!(val.value_type(), ValueType::Array | ValueType::Object) {
                    let slot = Self::find_rest(spec, key);
                    if !self.member(spec, j, key, val, slot, ann.as_deref_mut()) {
                        return false;
                    }
                }
            }
        }
        self.object_after(spec, &seen, v, ann)
    }

    /// [`ObjSpec::find`] for [`Self::object_required`]'s rare pass over the
    /// containers past its buffer, out of line, where it lay while each
    /// evaluator had an `object_required` (its one caller now): inlined
    /// there, it grew the function by 0.9 KB on x86-64, and the functions
    /// after it moved (`METRICS.md`, rounds 23 and 25).
    #[inline(never)]
    fn find_rest(spec: &'p ObjSpec, key: &str) -> Option<usize> {
        spec.find(key)
    }

    /// The verdict's `dependentSchemas` and `propertyNames`, after the
    /// members.
    #[inline(always)]
    fn object_after<S: Seen>(
        &mut self,
        spec: &'p ObjSpec,
        seen: &S,
        v: Value<'i>,
        mut ann: Option<&mut Ann>,
    ) -> bool {
        for &(t, sub) in &spec.dep_schemas {
            if seen.get(t as usize) {
                // No path is kept here (`object_in_order` runs when one
                // is), so the keyword's name as written is not read.
                let k2 = Some(KwSeg::Name(&spec.names[t as usize]));
                let kw = KwSeg::Name("dependentSchemas");
                if !self.child(sub, kw, k2, None, v, ann.as_deref_mut()) {
                    return false;
                }
            }
        }
        match spec.names_schema {
            Some(t) => self.property_names(t, v),
            None => true,
        }
    }

    /// The member keywords while errors or annotations are reported: the
    /// members in order, then `required`, `dependentRequired`,
    /// `dependentSchemas` and `propertyNames`, whose errors and
    /// annotations are then moved before the members', where the tree's
    /// evaluator put them.
    #[inline(never)]
    fn object_in_order(&mut self, id: SubId, oi: u32, v: Value<'i>, ann: Option<&mut Ann>) -> bool {
        let spec: &'p ObjSpec = &self.p.objs[oi as usize];
        if spec.plain() & PLAIN_REPORT == 0
            || ann.is_some()
            || self.fmt
            || self.mute != 0
            || self.depth + 1 >= MAX_DEPTH
        {
            return if spec.names.len() > 64 {
                self.pass_in_order_wide(id, oi, v, ann)
            } else {
                self.pass_in_order_narrow(id, oi, v, ann)
            };
        }
        self.object_in_order_plain(id, oi, v)
    }

    /// [`Self::object_in_order`] for a spec that `required` and its members
    /// alone decide (`program::Plain`), where errors are reported, with no
    /// `format` annotation and no record of evaluated members, and within
    /// the depth bound: a member its code decides by its value's type holds
    /// here, and only another is evaluated with its path kept
    /// ([`Self::member_kept`]). Out of line as
    /// [`Self::object_quick_plain`] is.
    #[inline(never)]
    fn object_in_order_plain(&mut self, id: SubId, oi: u32, v: Value<'i>) -> bool {
        let spec: &'p ObjSpec = &self.p.objs[oi as usize];
        let pl: &'p Plain = &self.p.plains[oi as usize];
        let before = self.errors.len();
        let mut seen = Word::default();
        let mut valid = true;
        for (key, val) in v.object_iter() {
            let (slot, to) = pl.member(&spec.names, key);
            if let Some(s) = slot {
                seen.set(s);
            }
            if to >= LEAVES && type_holds(to, val) {
                continue;
            }
            let at = slot.map_or(NONE, |s| s as u32);
            let ok = if to < PATTERNS {
                if to & HOP != 0 {
                    self.member_ref(spec, at, key, val)
                } else if to & ASSERTS != 0 {
                    self.member_scalar(spec, at, key, val)
                } else {
                    self.member_kept(spec, at, key, val)
                }
            } else if to == PATTERNS {
                self.member(spec, 0, key, val, slot, None)
            } else {
                self.member_type(spec, at, key, val)
            };
            valid &= ok;
        }
        if seen.required(spec) {
            return valid;
        }
        self.names_missing(spec, id, oi, seen, before)
    }

    /// A name of `required` is missing in [`Self::object_in_order_plain`]:
    /// its error, moved before the members' (from `before` on).
    #[cold]
    #[inline(never)]
    fn names_missing(
        &mut self,
        spec: &'p ObjSpec,
        id: SubId,
        oi: u32,
        seen: Word,
        before: usize,
    ) -> bool {
        let members = self.errors.len();
        // `required` alone: a plain spec has no `dependentRequired`. Its own
        // report, so that `names_report` keeps the one caller it had in each
        // general pass, which inlines it.
        let missing = spec
            .required
            .iter()
            .copied()
            .filter(|&r| !seen.get(r as usize));
        let rule = Rule::Required {
            spec: oi,
            missing: missing.collect(),
        };
        self.report(id, "required", rule);
        if members > before {
            let none = self.formats.len();
            self.members_last((before, members), (none, none));
        }
        false
    }

    /// Moves the members' errors and annotations, from the first place to the
    /// second of each pair, after those of the names that follow them, where
    /// the tree's evaluator put them. Out of line: the rotation keeps a
    /// buffer on the stack.
    #[cold]
    #[inline(never)]
    fn members_last(&mut self, (e0, e1): (usize, usize), (f0, f1): (usize, usize)) {
        self.errors[e0..].rotate_left(e1 - e0);
        self.formats[f0..].rotate_left(f1 - f0);
    }

    /// The subschema of the member with `slot` (or [`NONE`]), and whether it
    /// is its name's in `properties`, else `additionalProperties`.
    #[inline(always)]
    fn member_sub(spec: &'p ObjSpec, slot: u32) -> (SubId, Option<&'p str>) {
        match spec.props.get(slot as usize) {
            Some(&sub) if sub != NONE => (sub, Some(&spec.names[slot as usize])),
            _ => (spec.additional, None),
        }
    }

    /// A member of [`Self::object_in_order_plain`] evaluated with its path
    /// kept: [`Self::kept`] for it, its path's three segments (or two) taken
    /// from its slot and its name rather than passed, in the place of `kept`
    /// on the way down.
    #[inline(never)]
    fn member_kept(&mut self, spec: &'p ObjSpec, slot: u32, key: &'i str, v: Value<'i>) -> bool {
        let (id, name) = Self::member_sub(spec, slot);
        let (len, cap) = (self.path.len(), self.path.capacity());
        if len == cap || len + 1 == cap || len + 2 == cap {
            return self.member_grow(spec, slot, key, v);
        }
        self.member_path(name, key);
        let ok = self.eval(id, v, None);
        self.path.truncate(len);
        ok
    }

    /// The path's segments for a member, whose keyword is `name` in
    /// `properties`, or `additionalProperties`.
    #[inline(always)]
    fn member_path(&mut self, name: Option<&'p str>, key: &'i str) {
        match name {
            Some(n) => {
                self.path.push(PathSeg::Keyword("properties"));
                self.path.push(PathSeg::Keyword(n));
            }
            None => self.path.push(PathSeg::Keyword("additionalProperties")),
        }
        self.path.push(PathSeg::Key(key));
    }

    /// [`Self::member_kept`] for a `$ref` alone: assertions alone behind it
    /// are checked with no path kept, and a schema object is evaluated from
    /// here, one level deeper and under the keyword `$ref`, where
    /// [`Self::through`] evaluates it; anything else goes there.
    #[inline(never)]
    fn member_ref(&mut self, spec: &'p ObjSpec, slot: u32, key: &'i str, v: Value<'i>) -> bool {
        let p = self.p;
        let (id, name) = Self::member_sub(spec, slot);
        let Op::Ref(t) = p.ops[p.subs[id as usize].start as usize] else {
            unreachable!("a `$ref` alone is one `Op::Ref`")
        };
        let s = &p.subs[t as usize];
        if s.kind == Kind::Scalar {
            let found = self.scalar_check(t, s, v);
            return found == Check::HOLDS || self.member_ref_failed(spec, slot, key, v, found);
        }
        let (len, cap) = (self.path.len(), self.path.capacity());
        if len == cap || len + 1 == cap || len + 2 == cap || len + 3 == cap {
            return self.member_grow(spec, slot, key, v);
        }
        self.member_path(name, key);
        let ok = if s.kind == Kind::Schema {
            self.path.push(PathSeg::Keyword("$ref"));
            self.depth += 1;
            let ok = self.framed(t, v, None, s);
            self.depth -= 1;
            ok
        } else {
            self.eval(id, v, None)
        };
        self.path.truncate(len);
        ok
    }

    /// The failed check of [`Self::member_ref`]'s assertions reported.
    #[cold]
    #[inline(never)]
    fn member_ref_failed(
        &mut self,
        spec: &'p ObjSpec,
        slot: u32,
        key: &'i str,
        v: Value<'i>,
        found: Check,
    ) -> bool {
        let p = self.p;
        let (id, name) = Self::member_sub(spec, slot);
        let len = self.path.len();
        self.member_path(name, key);
        if let Op::Ref(t) = p.ops[p.subs[id as usize].start as usize] {
            self.scalar_failed(t, KwSeg::Name("$ref"), None, None, v, found);
        }
        self.path.truncate(len);
        false
    }

    /// [`Self::member_kept`] where the path has no room for its segments, as
    /// [`Self::kept_grow`].
    #[cold]
    #[inline(never)]
    fn member_grow(&mut self, spec: &'p ObjSpec, slot: u32, key: &'i str, v: Value<'i>) -> bool {
        let len = self.path.len();
        self.path.reserve(PATH_ROOM.max(len));
        self.member_kept(spec, slot, key, v)
    }

    /// [`Self::member_kept`] for assertions alone ([`Self::scalar_kept`]), a
    /// function of its own so that its arguments take no room in the frame
    /// of `member_kept`. A subschema that runs one op at most is checked by
    /// its table here ([`Self::one_check`]), with no call where that
    /// decides; any other by its sections ([`Self::scalar_check_full`]).
    #[inline(never)]
    fn member_scalar(&mut self, spec: &'p ObjSpec, slot: u32, key: &'i str, v: Value<'i>) -> bool {
        let (id, _) = Self::member_sub(spec, slot);
        let s = &self.p.subs[id as usize];
        let found = match s.is_one_scalar().then(|| self.one_check(s, v)) {
            Some(Some(found)) => found,
            _ => self.scalar_check_full(id, s, v),
        };
        found == Check::HOLDS || self.member_failed(spec, slot, key, v, found)
    }

    /// A member whose `type` alone, or its `$ref` target's, has failed in the
    /// pass, reported.
    #[cold]
    #[inline(never)]
    fn member_type(&mut self, spec: &'p ObjSpec, slot: u32, key: &'i str, v: Value<'i>) -> bool {
        let (id, _) = Self::member_sub(spec, slot);
        if self.p.subs[id as usize].kind == Kind::Ref {
            return self.member_ref_failed(spec, slot, key, v, Check::TYPE);
        }
        self.member_failed(spec, slot, key, v, Check::TYPE)
    }

    /// The failed check of [`Self::member_scalar`] reported, its path's
    /// segments made here.
    #[cold]
    #[inline(never)]
    fn member_failed(
        &mut self,
        spec: &'p ObjSpec,
        slot: u32,
        key: &'i str,
        v: Value<'i>,
        found: Check,
    ) -> bool {
        let (id, name) = Self::member_sub(spec, slot);
        let k1 = KwSeg::Name(if name.is_some() {
            "properties"
        } else {
            "additionalProperties"
        });
        let k2 = name.map(KwSeg::Name);
        self.scalar_failed(id, k1, k2, Some(Seg::Key(key)), v, found)
    }

    /// [`Self::object_in_order`] for any spec with at most 64 names, as
    /// [`Self::object_quick_narrow`].
    #[inline(never)]
    fn object_in_order_narrow(
        &mut self,
        id: SubId,
        oi: u32,
        v: Value<'i>,
        ann: Option<&mut Ann>,
    ) -> bool {
        let spec: &'p ObjSpec = &self.p.objs[oi as usize];
        self.in_order_pass::<Word>(id, oi, spec, v, ann)
    }

    /// [`Self::object_in_order_narrow`] for a spec with more than 64 names,
    /// its seen slots in [`Bits`].
    #[inline(never)]
    fn object_in_order_wide(
        &mut self,
        id: SubId,
        oi: u32,
        v: Value<'i>,
        ann: Option<&mut Ann>,
    ) -> bool {
        let spec: &'p ObjSpec = &self.p.objs[oi as usize];
        self.in_order_pass::<Bits>(id, oi, spec, v, ann)
    }

    /// The pass of [`Self::object_in_order`] where the plain one does not
    /// do: in one word ([`Word`]) each slot found is recorded and each
    /// member decided whatever the spec holds, as in the verdict's
    /// [`Self::quick_pass`]. Every member is evaluated, one that fails or
    /// not, also where nothing is reported (inside `not`, say, while
    /// `format` annotations are collected): the verdict's passes take the
    /// members in another order ([`Self::required_pass`], containers last),
    /// and may evaluate, and cut off at the depth bound, one that lies after
    /// the first to fail here ([`Schema::cut_off`]).
    #[inline(always)]
    fn in_order_pass<S: Seen>(
        &mut self,
        id: SubId,
        oi: u32,
        spec: &'p ObjSpec,
        v: Value<'i>,
        mut ann: Option<&mut Ann>,
    ) -> bool {
        let (e0, f0) = (self.errors.len(), self.formats.len());
        let mut seen = S::default();
        let mut valid = true;
        macro_rules! check {
            ($ok:expr) => {
                if !$ok {
                    valid = false;
                    if !self.reporting() {
                        return false;
                    }
                }
            };
        }
        if spec.pass() {
            let mut it = v.object_iter();
            while let Some((key, val)) = it.next() {
                let slot = spec.find_quick(key);
                if S::WORD || spec.track_seen {
                    if let Some(s) = slot {
                        seen.set(s);
                    }
                }
                if S::WORD || spec.members {
                    // The member's index, read only by the record of
                    // evaluated members, is found from what is left of the
                    // iterator rather than carried through the loop.
                    let j = if ann.is_some() {
                        v.len() - it.len() - 1
                    } else {
                        0
                    };
                    valid &= self.member_here(spec, j, key, val, slot, ann.as_deref_mut());
                }
            }
        }
        if !valid && !self.reporting() {
            return false;
        }
        let (e1, f1) = (self.errors.len(), self.formats.len());
        check!(self.names_report(id, oi, spec, &seen));
        for &(t, sub) in &spec.dep_schemas {
            if seen.get(t as usize) {
                let k2 = Some(KwSeg::Name(&spec.names[t as usize]));
                let kw = KwSeg::Name(self.p.subs[id as usize].dependency_names().1);
                check!(self.child(sub, kw, k2, None, v, ann.as_deref_mut()));
            }
        }
        if let Some(t) = spec.names_schema {
            check!(self.property_names(t, v));
        }
        if e1 > e0 {
            self.errors[e0..].rotate_left(e1 - e0);
        }
        if f1 > f0 {
            self.formats[f0..].rotate_left(f1 - f0);
        }
        valid
    }

    /// `required` and `dependentRequired`, from the slots a pass saw, with
    /// their errors.
    fn names_report<S: Seen>(&mut self, id: SubId, oi: u32, spec: &'p ObjSpec, seen: &S) -> bool {
        if names_hold(spec, seen) {
            return true;
        }
        if !self.reporting() {
            return false;
        }
        let missing = |names: &[u32]| -> Box<[u32]> {
            names
                .iter()
                .copied()
                .filter(|&r| !seen.get(r as usize))
                .collect()
        };
        if spec.required.iter().any(|&r| !seen.get(r as usize)) {
            let rule = Rule::Required {
                spec: oi,
                missing: missing(&spec.required),
            };
            self.report(id, "required", rule);
        }
        for (t, needs) in &spec.dep_required {
            if seen.get(*t as usize) && needs.iter().any(|&n| !seen.get(n as usize)) {
                let rule = Rule::DependentRequired {
                    spec: oi,
                    name: *t,
                    missing: missing(needs),
                };
                self.report(id, self.p.subs[id as usize].dependency_names().0, rule);
            }
        }
        false
    }

    /// `propertyNames`: each member's name, as a string instance. Out of
    /// line, as it was while the reporting evaluator had three callers of
    /// it: inlined in `object_in_order`, its one caller there now, it grew
    /// that function by 0.9 KB on x86-64, and objects with every error were
    /// 5 to 9% slower on Zen 3, those with no `propertyNames` among them
    /// (`METRICS.md`, round 25).
    #[inline(never)]
    fn property_names(&mut self, t: SubId, v: Value<'i>) -> bool {
        let mut valid = true;
        for (key, _) in v.object_iter() {
            // A name is a `&str`, and smalti-json makes a `Value` only
            // inside a document, so each name becomes a document of its own
            // (FINDINGS.md, "Values from Rust data").
            let mut text = Vec::with_capacity(key.len() + 2);
            smalti_json::write_str(key, &mut text);
            let doc = smalti_json::parse(&text).expect("a written string parses");
            if !self.detached(t, doc.root(), key) {
                valid = false;
                if !self.reporting() {
                    return false;
                }
            }
        }
        valid
    }

    /// Evaluates a value of a temporary document (a property name) in a
    /// context of its own that shares this one's paths, scope and errors.
    /// A name is no location of its own: its errors point at the object,
    /// and their messages name it; its annotations are not kept. It only
    /// chooses, between the verdict's evaluator where this one is muted
    /// ([`Self::detached_muted`]) and the name's own context
    /// ([`Self::detached_kept`]), so that each keeps its context in a frame
    /// of its own: in one function, once `framed` only chose, LLVM gave the
    /// two contexts a slot each, 112 bytes more than the one slot they
    /// shared before (`METRICS.md`, round 58).
    fn detached(&mut self, t: SubId, v: Value<'_>, key: &'i str) -> bool {
        if E && self.mute > 0 {
            return self.detached_muted(t, v);
        }
        self.detached_kept(t, v, key)
    }

    /// [`Self::detached`] in the name's own context.
    #[inline(never)]
    fn detached_kept(&mut self, t: SubId, v: Value<'_>, key: &'i str) -> bool {
        // The name's context keeps a path of its own, which begins below the
        // name: this one's holds instance segments of another document.
        let mut cx = Cx::<'p, 'r, '_, E> {
            p: self.p,
            depth: self.depth,
            mute: self.mute,
            fmt: false,
            cut: false,
            reasons: self.reasons,
            scope: std::mem::take(&mut self.scope),
            errors: Vec::new(),
            formats: Vec::new(),
            path: Vec::new(),
        };
        let ok = cx.eval(t, v, None);
        self.cut |= cx.cut;
        self.reasons = cx.reasons;
        self.scope = cx.scope;
        if !cx.errors.is_empty() {
            // A name's errors take this one's keyword path and
            // `propertyNames` before their own (nested errors too), and,
            // having no instance path of their own (a string has no members),
            // the object's: a name's own error takes this path as it is, its
            // keyword and instance segments in the order they were entered,
            // then `propertyNames` and its own. They name the key.
            let mut above: Vec<PathSeg<'p, 'i>> =
                self.path.iter().copied().filter(is_keyword).collect();
            above.push(PathSeg::Keyword("propertyNames"));
            for e in cx.errors {
                let mut e = e.rebase(&above);
                let own = &e.path[above.len()..];
                let mut path: Vec<PathSeg<'p, 'i>> =
                    Vec::with_capacity(self.path.len() + 1 + own.len());
                path.extend_from_slice(&self.path);
                path.push(PathSeg::Keyword("propertyNames"));
                path.extend_from_slice(own);
                e.path = path.into_boxed_slice();
                e.name = Some(key);
                self.errors.push(e);
            }
        }
        ok
    }

    /// [`Self::detached`] muted, which here means `format` annotations are
    /// collected (the reporting evaluator meets an object only where the
    /// path is kept) and a name's are not: the verdict's evaluator decides,
    /// as in `eval_muted`.
    #[inline(never)]
    fn detached_muted(&mut self, t: SubId, v: Value<'_>) -> bool {
        let mut q = self.quiet();
        let ok = q.eval(t, v, None);
        self.resume(q);
        ok
    }
}

/// `required` and `dependentRequired` hold for the slots a pass saw.
#[inline]
fn names_hold<S: Seen>(spec: &ObjSpec, seen: &S) -> bool {
    seen.required(spec)
        && spec
            .dep_required
            .iter()
            .all(|(t, needs)| !seen.get(*t as usize) || needs.iter().all(|&n| seen.get(n as usize)))
}

/// Puts the errors from `base` on in the order of their ops' ranks
/// (stably): `marks` holds each reporting op's rank and its first error,
/// in the order the ops ran.
#[cold]
#[inline(never)]
fn reorder<T>(errors: &mut Vec<T>, base: usize, marks: &[(u8, usize)]) {
    let end = errors.len();
    let mut segs: Vec<(u8, usize, usize)> = marks
        .iter()
        .enumerate()
        .map(|(i, &(r, a))| (r, a, marks.get(i + 1).map_or(end, |m| m.1)))
        .collect();
    segs.sort_by_key(|s| s.0);
    let mut tail: Vec<Option<T>> = errors.drain(base..).map(Some).collect();
    for (_, a, b) in segs {
        for e in &mut tail[a - base..b - base] {
            errors.push(e.take().expect("each error is moved once"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bits() {
        let mut b = Bits::default();
        for i in [0, 5, 63, 64, 130, 1000] {
            b.set(i);
        }
        for i in 0..1100 {
            assert_eq!(b.get(i), [0, 5, 63, 64, 130, 1000].contains(&i), "{i}");
        }
        let mut all = Bits::default();
        all.set_all(70);
        assert!((0..70).all(|i| all.get(i)) && !all.get(70));
        let mut w = Bits::default();
        w.set_all(64);
        assert!(w.get(63) && !w.get(64));
        let mut m = Bits::default();
        m.merge(&b);
        assert!(m.get(1000) && m.get(5) && !m.get(6));
    }

    /// The two ways to find a duplicate find the same pair, and generated
    /// code's hash (`codegen/rt.rs`) finds one in the same arrays.
    #[test]
    fn sorting_finds_the_duplicate_that_hashing_finds() {
        use crate::equal::{equal, sorted_duplicate, tests::Random};
        let mut r = Random(3);
        let (mut with, mut without) = (0, 0);
        for round in 0..6_000 {
            let n = r.below(60);
            let mut texts: Vec<String> = (0..n)
                .map(|i| {
                    let v = r.value(2);
                    let text = r.write(&v);
                    // Half the arrays hold no duplicate but by the lines after.
                    if round % 2 == 0 {
                        text
                    } else {
                        format!("[{i}, {text}]")
                    }
                })
                .collect();
            if round % 4 == 1 && n > 0 {
                let again = texts[r.below(n)].clone();
                texts.insert(r.below(n + 1), again);
            }
            let text = format!("[{}]", texts.join(","));
            let doc = crate::registry::parse(text.as_bytes()).unwrap();
            let items: Vec<Value<'_>> = doc.root().array_iter().collect();
            // By the definition: the first item with an equal one before it.
            let pair = (0..items.len())
                .find_map(|j| (0..j).find(|&i| equal(items[i], items[j])).map(|i| (i, j)));
            assert_eq!(sorted_duplicate(doc.root()), pair, "{text}");
            let hashed = first_duplicate(doc.root());
            if items.len() > 16 {
                assert_eq!(hashed, pair, "{text}");
            }
            assert_eq!(hashed.is_some(), pair.is_some(), "{text}");
            let generated = crate::codegen::rt::has_duplicate(doc.root());
            assert_eq!(generated, pair.is_some(), "{text}");
            *(if pair.is_some() {
                &mut with
            } else {
                &mut without
            }) += 1;
        }
        assert!(with > 1000 && without > 1000, "{with}, {without}");
    }

    /// Different integers that round to one `f64`, and so have one key, are
    /// sorted; the same number of integers that do not, are not.
    #[test]
    fn integers_of_one_float_are_sorted() {
        use crate::equal::tests::SORTED;
        for (step, sorted) in [(1, 1), (10u128.pow(11), 0)] {
            let numbers: Vec<String> = (0..2000)
                .map(|i| (10u128.pow(25) + i * step).to_string())
                .collect();
            let doc = crate::registry::parse(format!("[{}]", numbers.join(",")).as_bytes());
            let before = SORTED.with(|n| n.get());
            assert_eq!(first_duplicate(doc.unwrap().root()), None);
            assert_eq!(SORTED.with(|n| n.get()) - before, sorted, "{step}");
        }
    }

    /// A member's code holds its value exactly when its `type` does, for
    /// every set of types, and a check found in one word is what it was.
    #[test]
    fn codes_hold_as_types_do() {
        let all = [
            types::NULL,
            types::BOOLEAN,
            types::NUMBER,
            types::STRING,
            types::ARRAY,
            types::OBJECT,
            types::INTEGER,
        ];
        let text = br#"[null,true,false,0,-1,1.0,1.5,1e400,1e-400,12345678901234567890,
            123456789012345678901234567890,0.1e1,9007199254740993.0,"","a","\u00e9",[],[1],{},{"a":1}]"#;
        let doc = crate::registry::parse(text).unwrap();
        for set in 1u32..1 << all.len() {
            let names: Vec<String> = all
                .iter()
                .enumerate()
                .filter(|(i, _)| set >> i & 1 != 0)
                .map(|(_, &t)| format!("\"{}\"", types::names(t)))
                .collect();
            let bits = all
                .iter()
                .enumerate()
                .filter(|(i, _)| set >> i & 1 != 0)
                .fold(0, |b, (_, &t)| b | t);
            let mut reg = crate::Registry::new();
            let schema = format!(
                "{{\"properties\":{{\"a\":{{\"type\":[{}]}}}}}}",
                names.join(",")
            );
            let root = reg.add("file:///s.json", schema.as_bytes()).unwrap();
            let s = Schema::compile(&reg, root).unwrap();
            let (_, code) = s.program.plains[0].member(&s.program.objs[0].names, "a");
            for v in doc.root().array_iter() {
                assert_eq!(type_holds(code, v), type_matches(bits, v), "{names:?}");
            }
        }
        for found in [Found::Pattern(7), Found::Duplicate(3, (1 << 28) - 1)] {
            for (from, last) in [(0, true), (14, false)] {
                let c = Check::fails(from, found, last);
                assert!(c != Check::HOLDS && c.found() == found);
                assert_eq!((c.from(), c.last()), (from, last));
            }
        }
        let far = Check::fails(2, Found::Duplicate(1, 1 << 28), false);
        assert!(far.found() == Found::Fails && far.from() == 2 && !far.last());
    }

    #[test]
    fn reorder_is_stable_by_rank() {
        let mut errs = vec!["x", "t1", "t2", "r1", "c1", "d1", "d2"];
        // After "x": type (rank 2) gave two, $ref (0) one, const (3) one,
        // $dynamicRef (1) two.
        reorder(&mut errs, 1, &[(2, 1), (0, 3), (3, 4), (1, 5)]);
        assert_eq!(errs, ["x", "r1", "d1", "d2", "t1", "t2", "c1"]);
    }

    /// An error's reasons end [`MAX_REASONS`] levels deep and with
    /// [`REASONS_LEFT`]: an instance nested `n` times that fails at its
    /// innermost, against kinds of node told apart by a tag, all but one of
    /// the same children. Counted (the errors held, one in another), not
    /// timed; without an end it is the kinds to the `n`th.
    #[test]
    fn reasons_end() {
        for keyword in ["oneOf", "anyOf"] {
            // Kinds enough to meet the first limit, and to meet both.
            for kinds in [3, 12, 60] {
                std::thread::Builder::new()
                    .stack_size(512 << 20)
                    .spawn(move || reasons_of(keyword, kinds))
                    .unwrap()
                    .join()
                    .unwrap();
            }
        }
    }

    fn reasons_of(keyword: &str, kinds: usize) {
        fn held(e: &ValidationError<'_, '_>) -> usize {
            1 + match &e.rule {
                Rule::NoneMatch { why, .. } => why.iter().map(|(_, e)| held(e)).sum(),
                _ => 0,
            }
        }
        fn deep(e: &ValidationError<'_, '_>) -> usize {
            match &e.rule {
                Rule::NoneMatch { why, .. } if !why.is_empty() => {
                    1 + why.iter().map(|(_, e)| deep(e)).max().unwrap()
                }
                _ => 0,
            }
        }
        let all: Vec<String> = (0..kinds)
            .map(|t| {
                format!(
                    r##"{{"type":"object","properties":{{"t":{{"const":"{t}"}},"c":{{"$ref":"#"}}}},"required":["t"],"additionalProperties":false}}"##
                )
            })
            .collect();
        let schema = format!(r#"{{"{keyword}":[{},{{"type":"string"}}]}}"#, all.join(","));
        let mut reg = crate::Registry::new();
        let root = reg.add("file:///s.json", schema.as_bytes()).unwrap();
        let s = Schema::compile(&reg, root).unwrap();
        let mut most = 0;
        // The tag before the children and after them.
        for (open, close) in [(r#"{"t":"1","c":"#, "}"), (r#"{"c":"#, r#","t":"1"}"#)] {
            for n in [1usize, 4, 10, 100, 1_000] {
                if n > 100 && kinds > 3 {
                    continue;
                }
                for (leaf, valid) in [("1", false), (r#""x""#, true)] {
                    let text = format!("{}{leaf}{}", open.repeat(n), close.repeat(n));
                    let doc = crate::registry::parse(text.as_bytes()).unwrap();
                    let v = doc.root();
                    assert_eq!(s.is_valid(v), valid);
                    for all_errors in [false, true] {
                        for formats in [false, true] {
                            let opts = Options {
                                all_errors,
                                formats,
                            };
                            assert_eq!(s.validate_with(v, opts).valid, valid);
                        }
                    }
                    let out = s.validate(v);
                    assert_eq!(out.errors.len(), usize::from(!valid));
                    for e in &out.errors {
                        // The error, one for each alternative of its own
                        // and the nested ones'.
                        let bound = 1 + (kinds + 1) + usize::from(REASONS_LEFT);
                        assert!(held(e) <= bound, "{kinds} kinds, {n}: {}", held(e));
                        let levels = (n + 1).min(usize::from(MAX_REASONS));
                        assert!(deep(e) <= levels);
                        // Few kinds stay within the number: four levels.
                        assert!(kinds > 3 || deep(e) == levels, "{n}: {}", deep(e));
                        most = most.max(held(e));
                    }
                }
            }
        }
        // The number is what ends the wide ones.
        assert!(kinds < 12 || most > usize::from(REASONS_LEFT) / 2, "{most}");
    }
}

//! A compiled schema's executable form: the tree that `schema.rs` compiles
//! (references, anchors and vocabularies resolved), lowered into one array
//! of instructions with side tables, which `validate.rs` runs. The design
//! is `ARCHITECTURE.md`'s C1 (`PLAN.md`, stage 4b).
//!
//! - **Sections by instance type.** A subschema is a range of [`Op`]s in
//!   five sections: those for any instance (`type`, `const`, `enum`,
//!   `$ref`, the in-place applicators), then those for numbers, strings,
//!   arrays and objects ([`Sub::at`]). An instance runs the first section
//!   and its own type's, so a keyword that cannot apply to it costs
//!   nothing.
//! - **Cheap checks first.** In the first section the assertions come
//!   before `$ref`, `$dynamicRef` and the applicators, so that a failing
//!   verdict is found early. Errors are still reported in the tree's
//!   keyword order: [`Op::rank`] gives it, and the evaluator puts a
//!   subschema's errors in that order when an op reported out of it.
//! - **One instruction per keyword family.** A subschema's numeric
//!   keywords are one instruction, its string keywords one, and its member
//!   keywords one ([`ObjSpec`]: `properties` to `propertyNames`, decided in
//!   one pass over the members against a table of every name the
//!   subschema mentions).
//! - **Prepared when compiled:** `const` and `enum` split by type,
//!   `multipleOf`'s divisor as an integer or a decimal ([`Mult`]), and
//!   `$dynamicRef`'s anchor looked up per resource.
//! - **Small subschemas without a frame** ([`Kind`]): `true`, `false`, a
//!   schema object that asserts nothing (`{}`), one that only asserts
//!   (`type`, `enum`, `const`, string or number keywords, counts; a `type`
//!   and nothing else is checked by its caller, [`Sub::leaf`]), and a
//!   `$ref` and nothing else, which is passed through to its target:
//!   none takes an evaluation frame of its own.
//!
//! Every index the lowering writes (a subschema, an op range, a side
//! table's entry) is in range by construction; the evaluator indexes with
//! bounds checks, so a broken invariant would panic, never misread.

use core::fmt::Write as _;

use smalti_json::{Value, ValueType};

use crate::ecma;
use crate::equal::equal;
use crate::num::{self, Num};
use crate::schema::{types, Draft, Node, NodeId, Pattern, Resource};

/// Index of a subschema in [`Program::subs`]: the tree's node id.
pub(crate) type SubId = u32;
/// An absent subschema, slot or table entry.
pub(crate) const NONE: u32 = u32::MAX;
/// What a member's value is checked against, in the plain passes over an
/// object's members ([`ObjSpec::plain`]), is one word, the member's code
/// ([`CodeHead::to`], [`Plain::rest`]): below [`PATTERNS`] a subschema's id
/// ([`ID`]) with [`HOP`] and [`ASSERTS`]; at `PATTERNS`, that the object has
/// `patternProperties`, which the member's name is yet to be matched with;
/// and from here up a test of the value's type alone, the low byte one bit
/// for each `ValueType` that holds and [`WHOLE`]. A member with no
/// subschema, or with one that any value passes, has every bit: `NONE`.
pub(crate) const LEAVES: u32 = 0xffff_ff00;
/// See [`LEAVES`].
pub(crate) const PATTERNS: u32 = LEAVES - 1;
/// In a code below [`PATTERNS`]: the member's subschema is a `$ref` alone,
/// and the code holds its target's id, a subschema evaluated one level
/// deeper.
pub(crate) const HOP: u32 = 1 << 30;
/// In a code below [`PATTERNS`]: the subschema it names (with [`HOP`], the
/// target) is assertions alone ([`Kind::Scalar`]).
pub(crate) const ASSERTS: u32 = 1 << 29;
/// The subschema's id in a code below [`PATTERNS`].
pub(crate) const ID: u32 = ASSERTS - 1;
/// In a code from [`LEAVES`] up: an integral number holds.
pub(crate) const WHOLE: u32 = 1 << 7;
/// Every `ValueType` has a bit of a code's low byte below [`WHOLE`].
const _: () = assert!((ValueType::Object as u32) < 7 && (ValueType::Missing as u32) < 7);
/// Bits of [`ObjSpec::plain`].
pub(crate) const PLAIN_VERDICT: u8 = 1;
/// See [`PLAIN_VERDICT`].
pub(crate) const PLAIN_REPORT: u8 = 2;
/// The largest [`ObjSpec::min_len`]: 14 bits of [`ObjSpec::entry`].
const MIN_LEN: u16 = (1 << 14) - 1;
/// Name lists up to this long are searched linearly, longer ones hashed.
const LINEAR_MAX: usize = 8;
/// The most ops one evaluation of a subschema runs: ten in the first
/// section (one per kind) and five in the array section, the longest.
pub(crate) const MAX_RUN: usize = 15;

/// What a subschema is, and so how the evaluator evaluates it: in a frame
/// of its own ([`Kind::Schema`]), or, where the kind allows, without one
/// (the evaluator's `small`, which checks the depth bound as a frame
/// would). Every schema object can still be evaluated in a frame: the
/// root takes one, and so does every kind while `format` annotations are
/// collected.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    /// The schema `true`.
    True,
    /// The schema `false`.
    False,
    /// A schema object evaluated in a frame.
    Schema,
    /// A schema object with no instruction (`{}`, or annotations alone):
    /// valid.
    Empty,
    /// Assertions alone, no subschema in them (`type`, `enum`, `const`,
    /// string and number keywords, item or member counts): its ops run
    /// without a frame, once, in the order and with the errors its frame
    /// would give. A `type` and nothing else is one of these, which a
    /// caller checks inline first ([`Sub::leaf`]).
    Scalar,
    /// A `$ref` and nothing else (its one op, [`Op::Ref`], names the
    /// target): the target is evaluated under the keyword `$ref`, as this
    /// subschema's frame would evaluate it. [`Sub`] is no larger for it,
    /// so that the code that reads the table is what it was. Not where
    /// the dynamic scope could differ: a program with a dynamic
    /// `$dynamicRef` keeps the frame of a `$ref` whose target lies in
    /// another resource.
    Ref,
}

impl Kind {
    /// A schema object (not `true` or `false`), whatever its kind.
    #[inline(always)]
    pub(crate) fn is_object(self) -> bool {
        !matches!(self, Kind::True | Kind::False)
    }
}

/// One subschema.
pub(crate) struct Sub {
    /// Its ops, from `ops[start]` on, in five sections one after another:
    /// those for any instance, then those for numbers, strings, arrays and
    /// objects. Section `t` is `len[t]` ops from `start + off[t]`
    /// ([`Self::at`] gives where each starts in `ops`).
    ///
    /// The evaluator reads a section without a bounds check: it takes the
    /// [`WINDOW`] ops from `start` once, one check
    /// ([`Program::window`]), and a section within them
    /// ([`Sub::section`]), whose offset and length are [`Span`]s, so that
    /// the compiler knows the section lies inside the window. (Read as
    /// `ops[at[t]..at[t + 1]]`, each section took two checks, its start
    /// before its end and its end within `ops`: four a frame, 8% of the
    /// frame's instructions; `METRICS.md`, round 57.)
    pub(crate) start: u32,
    pub(crate) off: [Span; 5],
    pub(crate) len: [Span; 5],
    /// The schema resource it belongs to (the dynamic scope).
    pub(crate) resource: u32,
    /// Its `format`, in [`Program::formats`], or [`NONE`].
    pub(crate) format: u32,
    pub(crate) kind: Kind,
    /// It has `unevaluatedItems` or `unevaluatedProperties`, so it records
    /// what its keywords and in-place subschemas evaluate.
    pub(crate) uneval: bool,
    /// Not zero: it is `{"type": ...}` and nothing else (but perhaps a
    /// `format`), with these type bits; its caller checks it inline.
    pub(crate) leaf: u8,
    /// The draft it was read as (its [`Draft`] bit), and [`ITEMS_ARRAY`]
    /// if its prefix and `items` were written as an array `items` and
    /// `additionalItems`: what its keywords' names and `contains` depend
    /// on (`schema.rs`, "Drafts"); [`REORDER`] if its errors can come
    /// out of [`Op::rank`]'s order; [`LONE_STRING`]; and [`ONE`] or [`ONE_SCALAR`].
    pub(crate) front: u8,
    /// With [`ONE`]: what the frame of this schema object runs
    /// for an instance of each [`ValueType`] (indexed by its value): the
    /// offset in its window ([`Program::window`]) of the one op it runs, or
    /// [`ONE_HOLDS`] (it runs none and holds) or [`ONE_FAILS`] (its
    /// leading `type` does not hold) ([`one_table`]); with [`ONE_SCALAR`], the
    /// same for a subschema of assertions alone, and [`ONE_WHOLE`] or
    /// [`WHOLE_FIRST`] for a number.
    pub(crate) one: [u8; 7],
    /// Unused: with `one` it keeps the struct at 36 bytes, as it was with
    /// `at: [u32; 6]`, so that an index into [`Program::subs`] is one `lea`
    /// (nine times, scaled by four), as before. (At 28 bytes an index took
    /// three instructions and two registers; at 32 a shift and a copy of
    /// the index; and frames that look a subschema up grew: `METRICS.md`,
    /// round 57.)
    _pad: [u8; 1],
}

const _: () = assert!(core::mem::size_of::<Sub>() == 36);

/// A section's offset or length in a subschema's ops ([`Sub`]): below 32,
/// as the type says, so that an offset and a length together stay inside a
/// [`WINDOW`] of ops whatever their values, which the compiler then knows
/// (a load of this type carries its range). A subschema has 21 ops at most
/// (one of each kind in each section), its sections' offsets 17 at most.
#[rustfmt::skip]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum Span {
    S0, S1, S2, S3, S4, S5, S6, S7, S8, S9, S10, S11, S12, S13, S14, S15,
    S16, S17, S18, S19, S20, S21, S22, S23, S24, S25, S26, S27, S28, S29, S30, S31,
}

impl Span {
    #[rustfmt::skip]
    const ALL: [Span; 32] = [
        Span::S0, Span::S1, Span::S2, Span::S3, Span::S4, Span::S5, Span::S6, Span::S7,
        Span::S8, Span::S9, Span::S10, Span::S11, Span::S12, Span::S13, Span::S14, Span::S15,
        Span::S16, Span::S17, Span::S18, Span::S19, Span::S20, Span::S21, Span::S22, Span::S23,
        Span::S24, Span::S25, Span::S26, Span::S27, Span::S28, Span::S29, Span::S30, Span::S31,
    ];

    /// `n`, below 32 (a subschema's sections are shorter: [`Span`]).
    fn of(n: u32) -> Span {
        *Span::ALL
            .get(n as usize)
            .expect("a subschema's sections are shorter than 32 ops")
    }
}

/// The ops [`Program::window`] gives: as many as a section's offset and
/// length can reach together (two [`Span`]s, 62 at most), so that a
/// section read from the window needs no bounds check. `ops` ends with this
/// many ops that no section holds, so that every subschema's window lies
/// inside it.
pub(crate) const WINDOW: usize = 64;

impl Sub {
    /// Its sections from where each starts in `ops` and where the last
    /// ends, as the lowering finds them (`at[t]..at[t + 1]`, section `t`).
    fn spans(at: [u32; 6]) -> (u32, [Span; 5], [Span; 5]) {
        let off = core::array::from_fn(|t| Span::of(at[t] - at[0]));
        let len = core::array::from_fn(|t| Span::of(at[t + 1] - at[t]));
        (at[0], off, len)
    }

    /// Where section `t` starts in `ops` (0 to 4), or where its ops end
    /// (5).
    #[inline]
    pub(crate) fn at(&self, t: usize) -> u32 {
        match t {
            0 => self.start,
            5 => self.start + self.off[4] as u32 + self.len[4] as u32,
            t => self.start + self.off[t] as u32,
        }
    }

    /// Section `t` (0 to 4) of the window [`Program::window`] gave for this
    /// subschema, without a bounds check: its offset and length are two
    /// [`Span`]s.
    #[inline(always)]
    pub(crate) fn section<'o>(&self, w: &'o [Op; WINDOW], t: usize) -> &'o [Op] {
        // The ops for any instance come first.
        let o = if t == 0 { 0 } else { self.off[t] as usize };
        let n = self.len[t] as usize;
        &w[o..o + n]
    }
}

/// [`Sub::front`]: an array `items` and `additionalItems`.
pub(crate) const ITEMS_ARRAY: u8 = 8;

/// [`Sub::front`]: its ops do not run in the order of their errors
/// ([`ranks_rise`] does not hold: a `$ref` or `$dynamicRef` after a
/// `type`, `const` or `enum`, which the lowering puts first), so the
/// reporting evaluator marks where each op's errors start and puts them
/// back in order. Only the reporting evaluator reads it.
pub(crate) const REORDER: u8 = 16;

/// [`Sub::front`]: a [`Kind::Scalar`] subschema that is `{"type":
/// "string"}` and one [`Op::String`] (its `minLength`, `maxLength` and
/// `pattern`) and nothing else, which the verdict's `small` sends to
/// `string_op` itself. Only the verdict's evaluator reads it.
pub(crate) const LONE_STRING: u8 = 32;

/// [`Sub::front`]: a schema object whose frame runs one op at most for an
/// instance of any type, after its leading `type` ([`Sub::one`]): the
/// evaluator decides it with that op alone, without the frame's loop and
/// the registers the loop keeps (the evaluator's `one`; the reporting
/// evaluator leaves to the frame what the frame reports or records). Only
/// in a program without a dynamic scope, for a subschema without
/// `unevaluated*` and with no leading `integer` that `number` is not beside
/// (which the frame decides on the number's value).
pub(crate) const ONE: u8 = 64;
/// [`Sub::one`]: the frame runs no op for an instance of this type, and
/// holds.
pub(crate) const ONE_HOLDS: u8 = 0xfe;
/// [`Sub::one`]: the leading `type` does not hold for an instance of this
/// type.
pub(crate) const ONE_FAILS: u8 = 0xff;

/// [`Sub::front`]: a [`Kind::Scalar`] subschema that runs one op at most
/// for an instance of any type after its leading `type`, as [`ONE`] says of
/// a schema object, and that its table ([`Sub::one`]) gives so: the
/// verdict's evaluator decides it by that op alone (its `scalar_one`),
/// without `scalar`'s loop, its two sections and the registers they keep.
/// Under a leading `type` that holds `integer` and not `number`, a
/// number's entry is [`ONE_WHOLE`], or its op's offset with [`WHOLE_FIRST`]:
/// the verdict decides that `type` by whether the number is whole, as its
/// `lead_typed` does. The reporting evaluator reads the table too, where
/// it checks such a subschema before it reports (its `one_first`).
pub(crate) const ONE_SCALAR: u8 = 128;
/// [`Sub::one`] with [`ONE_SCALAR`]: a number holds if it is whole, and
/// runs no op.
pub(crate) const ONE_WHOLE: u8 = 0xfd;
/// [`Sub::one`] with [`ONE_SCALAR`], beside an offset: a number holds if it
/// is whole and the op at that offset holds.
pub(crate) const WHOLE_FIRST: u8 = 0x80;

impl Sub {
    fn front_is(&self, bits: u8) -> bool {
        self.front & bits != 0
    }

    /// Its errors can come out of [`Op::rank`]'s order ([`REORDER`]).
    #[inline(always)]
    pub(crate) fn reorders(&self) -> bool {
        self.front_is(REORDER)
    }

    /// `{"type": "string"}` and one string op ([`LONE_STRING`]).
    #[inline(always)]
    pub(crate) fn lone_string(&self) -> bool {
        self.front_is(LONE_STRING)
    }

    /// Its verdict frame runs one op at most for an instance of any type
    /// ([`ONE`]).
    #[inline(always)]
    pub(crate) fn is_one(&self) -> bool {
        self.front_is(ONE)
    }

    /// Assertions alone, one op at most for any instance ([`ONE_SCALAR`]).
    #[inline(always)]
    pub(crate) fn is_one_scalar(&self) -> bool {
        self.front_is(ONE_SCALAR)
    }

    /// The names its draft gives what the internal form calls
    /// `prefixItems` and `items`.
    pub(crate) fn items_names(&self) -> (&'static str, &'static str) {
        match self.front_is(ITEMS_ARRAY) {
            true => ("items", "additionalItems"),
            false => ("prefixItems", "items"),
        }
    }

    /// The names of `dependentRequired` and `dependentSchemas`: draft 7's
    /// `dependencies` for both.
    pub(crate) fn dependency_names(&self) -> (&'static str, &'static str) {
        match self.front_is(Draft::D7 as u8) {
            true => ("dependencies", "dependencies"),
            false => ("dependentRequired", "dependentSchemas"),
        }
    }

    /// The name of the dynamic reference: 2019-09's `$recursiveRef`.
    pub(crate) fn dynamic_name(&self) -> &'static str {
        match self.front_is(Draft::D2019 as u8) {
            true => "$recursiveRef",
            false => "$dynamicRef",
        }
    }
}

/// One instruction.
///
/// **The order of the kinds is the order their functions lie in.** The
/// evaluator's `op` jumps to a function for each kind, and in a build
/// linked as one module (the benchmark harness's: fat LTO, one codegen
/// unit) a function lies where it is first referred to: `op`'s code
/// refers to the kinds' functions in the order of the kinds here, and
/// what the first-named refer to in their turn is placed last. So:
/// - first every kind a validation runs rarely: `op` names each one
///   through a function that only passes on (`pass_on!`), and their
///   own functions, in the order written here, lie after everything
///   the other kinds need;
/// - then `Ref`, at which the verdict's `op` names `eval` itself, so
///   that what `eval` leads to (the subschemas without a frame) follows
///   the members' function;
/// - then `Type` and the counts, decided in `op` or by a small function,
///   the item keywords, and the member keywords last: what they need
///   (the members' function) lies right after them.
///
/// Nothing else depends on the order (`METRICS.md`, round 17).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Op {
    /// In [`Program::dyns`].
    DynRef(u32),
    UnevalItems(SubId),
    UnevalProps(SubId),
    Not(SubId),
    /// An `if` with a [`Dispatch`] of its condition: in [`Program::ifs`],
    /// and the dispatch in [`Program::dispatch`]. A kind of its own, so
    /// that `if`'s function stays as it is for every other `if`
    /// (`METRICS.md`, round 53).
    IfBy(u32, u32),
    /// In [`Program::ifs`].
    If(u32),
    Unique,
    /// In [`Program::consts`].
    Const(u32),
    /// In [`Program::enums`].
    Enum(u32),
    /// A `oneOf` or `anyOf` with a [`Dispatch`]: a list in
    /// [`Program::lists`] (its start and length) and the dispatch in
    /// [`Program::dispatch`].
    OneOfBy(u32, u32, u32),
    OneOf(u32, u32),
    /// An `allOf` with a [`Dispatch`] that passes over some entries
    /// (`all_dispatch`): a list in [`Program::lists`] (its start and
    /// length) and the dispatch in [`Program::dispatch`]. A kind of its
    /// own, so that `allOf`'s function stays as it is for every other
    /// `allOf` (`METRICS.md`, round 53).
    AllOfBy(u32, u32, u32),
    /// A list in [`Program::lists`]: its start and length.
    AllOf(u32, u32),
    AnyOfBy(u32, u32, u32),
    AnyOf(u32, u32),
    /// In [`Program::nums`], with the integers that hold it ([`Ints`]), so
    /// that an integer instance among them is decided without the spec.
    Number(u32, Ints),
    /// In [`Program::strs`].
    String(u32),
    Ref(SubId),
    Type(u8),
    MaxItems(u64),
    MinItems(u64),
    MaxProps(u64),
    MinProps(u64),
    /// In [`Program::arrs`]: `prefixItems`, `items`, `contains`.
    Items(u32),
    /// In [`Program::objs`]: every member keyword but the counts and
    /// `unevaluatedProperties`.
    Object(u32),
    /// [`Op::Object`] for a subschema with `required` or
    /// `dependentRequired`: the verdict's pass over its members is a
    /// function of its own, chosen here, when the schema is compiled, so
    /// that no function of the evaluator chooses between the two passes at
    /// every object.
    Required(u32),
}

impl Op {
    /// The op's place in the order a subschema's errors are reported in:
    /// the order of the tree's evaluator (`$ref` and `$dynamicRef` first,
    /// then the assertions and applicators for any instance, then the
    /// instance type's keywords), which the error output keeps.
    pub(crate) fn rank(self) -> u8 {
        match self {
            Op::Ref(_) => 0,
            Op::DynRef(_) => 1,
            Op::Type(_) => 2,
            Op::Const(_) => 3,
            Op::Enum(_) => 4,
            Op::AllOf(..) | Op::AllOfBy(..) => 5,
            Op::AnyOf(..) | Op::AnyOfBy(..) => 6,
            Op::OneOf(..) | Op::OneOfBy(..) => 7,
            Op::Not(_) => 8,
            Op::If(_) | Op::IfBy(..) => 9,
            Op::Number(..) | Op::String(_) | Op::MaxItems(_) | Op::MaxProps(_) => 10,
            Op::MinItems(_) | Op::MinProps(_) => 11,
            Op::Unique | Op::Object(_) | Op::Required(_) => 12,
            Op::Items(_) | Op::UnevalProps(_) => 13,
            Op::UnevalItems(_) => 14,
        }
    }
}

/// A `const`, by type.
pub(crate) enum Constant<'r> {
    Null,
    Bool(bool),
    Str(&'r str),
    Num(Num<'r>),
    /// An array or object, compared deeply.
    Val(Value<'r>),
}

impl<'r> Constant<'r> {
    fn of(v: Value<'r>) -> Constant<'r> {
        match v.value_type() {
            ValueType::Null => Constant::Null,
            ValueType::Bool => Constant::Bool(v.as_bool() == Some(true)),
            ValueType::String => Constant::Str(v.as_str().unwrap_or("")),
            ValueType::Number => match Num::of(v) {
                Some(n) => Constant::Num(n),
                None => Constant::Val(v),
            },
            _ => Constant::Val(v),
        }
    }

    /// Equal by [`equal`]'s rules (numbers by value).
    #[inline]
    pub(crate) fn matches(&self, v: Value<'_>) -> bool {
        match self {
            Constant::Null => v.is_null(),
            Constant::Bool(b) => v.as_bool() == Some(*b),
            Constant::Str(s) => v.as_str() == Some(*s),
            Constant::Num(n) => Num::of(v).is_some_and(|x| num::cmp(&x, n).is_eq()),
            Constant::Val(c) => equal(v, *c),
        }
    }
}

/// An `enum`, split by type.
pub(crate) struct EnumSet<'r> {
    strs: Vec<&'r str>,
    str_index: Lookup,
    nums: Vec<Num<'r>>,
    others: Vec<Value<'r>>,
    /// Every value, in the schema's order, for messages.
    pub(crate) all: Vec<Value<'r>>,
}

impl<'r> EnumSet<'r> {
    fn new(values: Vec<Value<'r>>) -> EnumSet<'r> {
        let mut e = EnumSet {
            strs: Vec::new(),
            str_index: Lookup::default(),
            nums: Vec::new(),
            others: Vec::new(),
            all: Vec::new(),
        };
        for &v in &values {
            match v.value_type() {
                ValueType::String => e.strs.push(v.as_str().unwrap_or("")),
                ValueType::Number => match Num::of(v) {
                    Some(n) => e.nums.push(n),
                    None => e.others.push(v),
                },
                _ => e.others.push(v),
            }
        }
        e.str_index = Lookup::build(&e.strs);
        e.all = values;
        e
    }

    /// Some value equals `v` by [`equal`]'s rules.
    #[inline]
    pub(crate) fn contains(&self, v: Value<'_>) -> bool {
        match v.value_type() {
            ValueType::String => {
                let s = v.as_str().unwrap_or("");
                self.str_index.find(&self.strs, s).is_some()
            }
            ValueType::Number => match Num::of(v) {
                Some(n) => self.nums.iter().any(|x| num::cmp(&n, x).is_eq()),
                None => false,
            },
            _ => self.others.iter().any(|&x| equal(v, x)),
        }
    }
}

/// `multipleOf`'s divisor, prepared.
pub(crate) enum Mult {
    /// A positive integer.
    Int(i128),
    /// A decimal fraction `m` x 10^`e` (`e` < 0): the literal's exact
    /// value, or a float's shortest spelling ([`num::Decimal::of_f64`]).
    Dec { m: u128, e: i32 },
    /// Anything else: [`num::is_multiple_of`].
    Slow,
}

/// 2^53: below it in magnitude every integer is an `f64`.
const TWO_53: f64 = 9007199254740992.0;

impl Mult {
    fn of(d: &Num<'_>) -> Mult {
        match d {
            Num::Int(i) if *i > 0 => Mult::Int(*i),
            // An integral float below 2^53 is its integer.
            Num::Float(f) if f.fract() == 0.0 && f.abs() < TWO_53 && *f > 0.0 => {
                Mult::Int(*f as i128)
            }
            // A literal (a schema's numbers have theirs) or any other
            // float: its exact value, the literal's or the float's shortest
            // spelling.
            Num::Lit(..) | Num::Float(_) => match d.to_decimal().small() {
                Some((false, m, e)) if m > 0 && e >= 0 => 10i128
                    .checked_pow(u32::try_from(e).unwrap_or(u32::MAX))
                    .and_then(|p| i128::try_from(m).ok()?.checked_mul(p))
                    .map_or(Mult::Slow, Mult::Int),
                Some((false, m, e)) if m > 0 => match i32::try_from(e) {
                    Ok(e) => Mult::Dec { m, e },
                    Err(_) => Mult::Slow,
                },
                _ => Mult::Slow,
            },
            _ => Mult::Slow,
        }
    }

    /// `n` is an integer multiple of the divisor, `orig` as written,
    /// exactly (`num`, module documentation).
    pub(crate) fn holds(&self, n: &Num<'_>, orig: &Num<'_>) -> bool {
        match n {
            Num::Int(_) | Num::Float(_) => self.holds_spelled(n, orig),
            // A literal the f64 spells, below 2^53: as that float, whose
            // integral value or shortest spelling the rules below read.
            Num::Lit(f, _) if f.abs() < TWO_53 && n.spelled_by_f64() => {
                self.holds_spelled(&Num::Float(*f), orig)
            }
            Num::Lit(..) => num::is_multiple_of(n, orig),
        }
    }

    /// [`Mult::holds`] for a number whose value is its integer, or its
    /// float's integral value or shortest spelling: integer arithmetic
    /// where it is exact, [`num::is_multiple_of`] where it would overflow.
    fn holds_spelled(&self, n: &Num<'_>, orig: &Num<'_>) -> bool {
        // An integral float below 2^53 is its integer; past it, its value
        // is its shortest spelling, not its binary value (`1e23`).
        let n_int = match n {
            Num::Int(x) => Some(*x),
            Num::Float(f) if f.fract() == 0.0 && f.abs() < TWO_53 => Some(*f as i128),
            _ => None,
        };
        match (self, n_int, n) {
            (Mult::Int(d), Some(x), _) => x % d == 0,
            // A float with a fractional part is no integer's multiple.
            (Mult::Int(_), None, Num::Float(f)) if f.fract() != 0.0 => false,
            (Mult::Dec { m, e }, Some(x), _) => match 10u128
                .checked_pow(e.unsigned_abs())
                .and_then(|p| x.unsigned_abs().checked_mul(p))
            {
                Some(v) => v % m == 0,
                None => num::is_multiple_of(n, orig),
            },
            (Mult::Dec { m, e }, None, Num::Float(f)) => {
                // A float, as its shortest spelling (an integral one here
                // is past 2^53); where that would overflow, exactly.
                let Some((fm, fe)) = shortest(*f) else {
                    return num::is_multiple_of(n, orig);
                };
                let fm = u128::from(fm);
                // In i64: a divisor's exponent may be near i32's limits.
                let d = i64::from(fe) - i64::from(*e);
                let pow = u32::try_from(d.unsigned_abs())
                    .ok()
                    .and_then(|p| 10u128.checked_pow(p));
                let exact = if d >= 0 {
                    pow.and_then(|p| fm.checked_mul(p)).map(|v| v % m == 0)
                } else {
                    pow.and_then(|p| m.checked_mul(p)).map(|q| fm % q == 0)
                };
                exact.unwrap_or_else(|| num::is_multiple_of(n, orig))
            }
            _ => num::is_multiple_of(n, orig),
        }
    }
}

/// A float's shortest decimal spelling as digits and an exponent (the
/// magnitude's), as [`num::Decimal::of_f64`] spells it.
fn shortest(f: f64) -> Option<(u64, i32)> {
    struct Buf {
        b: [u8; 40],
        n: usize,
    }
    impl core::fmt::Write for Buf {
        fn write_str(&mut self, s: &str) -> core::fmt::Result {
            let s = s.as_bytes();
            let end = self.n + s.len();
            if end > self.b.len() {
                return Err(core::fmt::Error);
            }
            self.b[self.n..end].copy_from_slice(s);
            self.n = end;
            Ok(())
        }
    }
    let mut buf = Buf { b: [0; 40], n: 0 };
    write!(buf, "{:e}", f.abs()).ok()?;
    let s = &buf.b[..buf.n];
    let e_at = s.iter().position(|&c| c == b'e')?;
    let (mut m, mut frac, mut dot) = (0u64, 0i32, false);
    for &c in &s[..e_at] {
        if c == b'.' {
            dot = true;
        } else {
            m = m.checked_mul(10)?.checked_add(u64::from(c - b'0'))?;
            frac += i32::from(dot);
        }
    }
    let exp: i32 = core::str::from_utf8(&s[e_at + 1..]).ok()?.parse().ok()?;
    Some((m, exp - frac))
}

/// The numeric keywords of one subschema.
pub(crate) struct NumSpec<'r> {
    pub(crate) max: Option<Num<'r>>,
    pub(crate) exmax: Option<Num<'r>>,
    pub(crate) min: Option<Num<'r>>,
    pub(crate) exmin: Option<Num<'r>>,
    /// The prepared divisor and the divisor as written.
    pub(crate) mult: Option<(Mult, Num<'r>)>,
}

/// The integers of `i32`'s range that hold a subschema's numeric keywords,
/// `lo..=hi` ([`Op::Number`]): the evaluator decides an instance that is
/// a 64-bit integer among them by its node alone, and every other
/// instance by the spec ([`num::cmp`] against each bound). Empty (`lo` >
/// `hi`) where no integer of that range holds, and where the subschema has
/// `multipleOf`. Found when the schema is compiled by bisection with
/// [`num::cmp`] itself, so that a bound of any form (an integer, a float,
/// a literal past `f64`'s range) gives exactly the integers the spec's
/// comparisons accept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Ints {
    pub(crate) lo: i32,
    pub(crate) hi: i32,
}

impl Ints {
    /// No integer: every instance is decided by the spec.
    pub(crate) const NONE: Ints = Ints { lo: 1, hi: 0 };

    pub(crate) fn of(spec: &NumSpec<'_>) -> Ints {
        use core::cmp::Ordering::{Greater, Less};
        if spec.mult.is_some() {
            return Ints::NONE;
        }
        let at = |x: i64| Num::Int(i128::from(x));
        let above = |x: i64| {
            spec.min
                .as_ref()
                .is_none_or(|b| num::cmp(&at(x), b) != Less)
                && spec
                    .exmin
                    .as_ref()
                    .is_none_or(|b| num::cmp(&at(x), b) == Greater)
        };
        let below = |x: i64| {
            spec.max
                .as_ref()
                .is_none_or(|b| num::cmp(&at(x), b) != Greater)
                && spec
                    .exmax
                    .as_ref()
                    .is_none_or(|b| num::cmp(&at(x), b) == Less)
        };
        let (min, max) = (i64::from(i32::MIN), i64::from(i32::MAX));
        if !above(max) || !below(min) {
            return Ints::NONE;
        }
        // The least integer `above` holds for (it rises along the
        // integers), and the greatest `below` holds for (it falls).
        let lo = if above(min) {
            min
        } else {
            let (mut no, mut yes) = (min, max);
            while yes - no > 1 {
                let mid = no + (yes - no) / 2;
                if above(mid) {
                    yes = mid;
                } else {
                    no = mid;
                }
            }
            yes
        };
        let hi = if below(max) {
            max
        } else {
            let (mut yes, mut no) = (min, max);
            while no - yes > 1 {
                let mid = yes + (no - yes) / 2;
                if below(mid) {
                    yes = mid;
                } else {
                    no = mid;
                }
            }
            yes
        };
        match (i32::try_from(lo), i32::try_from(hi)) {
            (Ok(lo), Ok(hi)) if lo <= hi => Ints { lo, hi },
            _ => Ints::NONE,
        }
    }
}

/// The string keywords of one subschema.
pub(crate) struct StrSpec {
    pub(crate) min: Option<u64>,
    pub(crate) max: Option<u64>,
    /// In [`Program::pats`].
    pub(crate) pattern: Option<u32>,
}

/// The item applicators of one subschema.
pub(crate) struct ArrSpec {
    /// `prefixItems`: a list in [`Program::lists`].
    pub(crate) prefix: (u32, u32),
    pub(crate) items: Option<SubId>,
    /// `contains`, and whether it marks the items it matches as evaluated
    /// (2020-12; in 2019-09 `unevaluatedItems` does not see them). The
    /// flag takes no room: the bool's spare values hold the `None`.
    pub(crate) contains: Option<(SubId, bool)>,
    pub(crate) min_contains: Option<u64>,
    pub(crate) max_contains: Option<u64>,
}

/// The member keywords of one subschema, decided in one pass over the
/// members: every name they mention is a slot.
pub(crate) struct ObjSpec {
    pub(crate) names: Vec<Box<str>>,
    /// Per slot: its `properties` subschema, or [`NONE`].
    pub(crate) props: Vec<SubId>,
    index: Lookup,
    /// `patternProperties`: a pattern in [`Program::pats`], its subschema.
    pub(crate) patterns: Vec<(u32, SubId)>,
    /// `additionalProperties`, or [`NONE`].
    pub(crate) additional: SubId,
    pub(crate) required: Vec<u32>,
    pub(crate) dep_required: Vec<(u32, Vec<u32>)>,
    pub(crate) dep_schemas: Vec<(u32, SubId)>,
    /// `propertyNames`.
    pub(crate) names_schema: Option<SubId>,
    /// A member may have a subschema: `properties`, `patternProperties`
    /// or `additionalProperties` is present.
    pub(crate) members: bool,
    /// The pass records which slots it saw (`required`,
    /// `dependentRequired`, `dependentSchemas`).
    pub(crate) track_seen: bool,
    /// What the passes' entries read (`validate.rs`, `object_quick`,
    /// `object_required`, `object_in_order`). The low 14 bits: the fewest
    /// members an object has if `required` holds, its distinct names (at
    /// most [`MIN_LEN`], a bound that still holds; [`Self::min_len`]). The
    /// verdict's pass over an object with fewer fails before it looks up a
    /// member. The top two: which plain passes may take the object
    /// ([`Self::plain`]). A `u16` where a `bool` was, so that the table is
    /// no larger and its other fields keep their places; the plain bits
    /// read beside the spec, in [`Plain`], cost the entries a second
    /// record's bounds check and a frame (`METRICS.md`, round 61).
    pub(crate) entry: u16,
    /// `required`'s slots as bits, for a spec with at most 64 names: the
    /// verdict's passes keep the slots they saw in one word there
    /// (`validate.rs`, `Word`), and `required` holds when the word covers
    /// the mask.
    pub(crate) required_mask: u64,
}

impl ObjSpec {
    /// The slot named `key`.
    #[inline]
    pub(crate) fn find(&self, key: &str) -> Option<usize> {
        self.index.find(&self.names, key)
    }

    /// [`Self::find`], inlined in its caller: for the passes over an
    /// object's members (the verdict's `object_quick` and
    /// `object_required`, the reporting evaluator's `object_in_order`),
    /// where it runs once a member, so that the lookup is that loop's own
    /// code and not a function of its own somewhere else in the binary; a
    /// name over 16 bytes is compared by words inline
    /// ([`KeyHead::same_long`]), so that the lookup holds no call.
    #[inline(always)]
    pub(crate) fn find_quick(&self, key: &str) -> Option<usize> {
        self.index.find_quick(&self.names, key)
    }

    /// Whether the pass over the members is needed at all.
    pub(crate) fn pass(&self) -> bool {
        self.members || self.track_seen
    }

    /// The fewest members an object has if `required` holds
    /// ([`Self::entry`]).
    #[inline(always)]
    pub(crate) fn min_len(&self) -> usize {
        usize::from(self.entry & MIN_LEN)
    }

    /// Which evaluators may take their plain pass over the members
    /// ([`Self::entry`]), for an object that its members and `required`
    /// alone decide: none of `dependentRequired`, `dependentSchemas` and
    /// `propertyNames`, and at most 64 names if `required` reads which were
    /// seen. [`PLAIN_REPORT`]: the reporting evaluator (`validate.rs`,
    /// `object_in_order_plain`). [`PLAIN_VERDICT`]: the verdict's
    /// (`object_quick_plain` and `object_required_plain`; for an
    /// [`Op::Required`], whose pass defers containers, only without
    /// `patternProperties`).
    #[inline(always)]
    pub(crate) fn plain(&self) -> u8 {
        (self.entry >> 14) as u8
    }
}

/// `$dynamicRef`: its static target, and, when its anchor is dynamic, the
/// anchor's subschema in each resource ([`NONE`] where it has none).
pub(crate) struct DynSpec {
    pub(crate) target: SubId,
    pub(crate) by_resource: Option<Vec<SubId>>,
}

/// A name's length and its first and last eight bytes as integers
/// (`jsonschema`'s key heads; `ARCHITECTURE.md`, C5): names of up to 16
/// bytes are equal exactly when their heads are, so they are compared
/// without a byte loop; longer ones are compared in full when their heads
/// agree. A name shorter than eight bytes is read without a copy: its
/// first and last four bytes when it has four to seven, its first, middle
/// and last when it has one to three, which with the length determine
/// every byte.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct KeyHead {
    len: usize,
    head: u64,
    tail: u64,
}

impl KeyHead {
    #[inline]
    fn of(s: &str) -> KeyHead {
        let b = s.as_bytes();
        let n = b.len();
        let (head, tail) = if let (Some(h), Some(t)) = (b.first_chunk::<8>(), b.last_chunk::<8>()) {
            (u64::from_le_bytes(*h), u64::from_le_bytes(*t))
        } else if let (Some(h), Some(t)) = (b.first_chunk::<4>(), b.last_chunk::<4>()) {
            (
                u64::from(u32::from_le_bytes(*h)),
                u64::from(u32::from_le_bytes(*t)),
            )
        } else if let (Some(&f), Some(&l)) = (b.first(), b.last()) {
            let x = u64::from(f) | u64::from(b[n / 2]) << 8 | u64::from(l) << 16;
            (x, x)
        } else {
            (0, 0)
        };
        KeyHead { len: n, head, tail }
    }

    /// Two names of one length over 16 bytes whose heads agree, compared
    /// in full by eight-byte words, inline: the words past the last whole
    /// one lie in the last eight bytes, which the heads compared already.
    #[inline(always)]
    fn same_long(a: &[u8], b: &[u8]) -> bool {
        let (x, y) = (a.as_chunks::<8>().0, b.as_chunks::<8>().0);
        a.len() == b.len()
            && x.iter()
                .zip(y)
                .all(|(p, q)| u64::from_le_bytes(*p) == u64::from_le_bytes(*q))
    }

    /// The head, multiplied for a table that takes the product's top bits
    /// ([`Lookup::slot`]): those depend on every bit of the operand, where
    /// the low bits a mask takes depend only on the operand's low bits,
    /// which left names that differ in one byte of their tail colliding
    /// (`prop0` to `prop99`: 41 probes on average). The shift-xor first
    /// spreads the small operands of names under four bytes.
    #[inline]
    fn hash(&self) -> u64 {
        const K: u64 = 0x9e37_79b9_7f4a_7c15;
        let x = self.head ^ self.tail.rotate_left(32) ^ (self.len as u64).wrapping_mul(K);
        (x ^ (x >> 29)).wrapping_mul(K)
    }
}

/// How a list of distinct names is searched: by their [`KeyHead`]s, in
/// order up to [`LINEAR_MAX`] names, through an open-addressing hash
/// table of the heads beyond.
#[derive(Default)]
struct Lookup {
    heads: Vec<KeyHead>,
    mask: usize,
    /// 64 less the table's bit count: a name's first slot is its hash's top
    /// bits.
    shift: u32,
    /// A name's position plus one; zero is an empty bucket. Empty: the
    /// heads are searched in order.
    table: Vec<u32>,
}

impl Lookup {
    /// A name's first slot in the table.
    #[inline]
    fn slot(&self, k: &KeyHead) -> usize {
        (k.hash() >> self.shift) as usize
    }

    fn build<S: AsRef<str>>(names: &[S]) -> Lookup {
        let heads: Vec<KeyHead> = names.iter().map(|n| KeyHead::of(n.as_ref())).collect();
        if names.len() <= LINEAR_MAX {
            return Lookup {
                heads,
                mask: 0,
                shift: 0,
                table: Vec::new(),
            };
        }
        let cap = (names.len() * 2).next_power_of_two();
        let mask = cap - 1;
        let shift = 64 - cap.trailing_zeros();
        let mut table = vec![0u32; cap];
        for (i, k) in heads.iter().enumerate() {
            let mut h = (k.hash() >> shift) as usize;
            while table[h] != 0 {
                h = (h + 1) & mask;
            }
            table[h] = u32::try_from(i + 1).expect("fewer than 2^32 names");
        }
        Lookup {
            heads,
            mask,
            shift,
            table,
        }
    }

    /// The position of `key` in `names`, the list this was built from.
    #[inline]
    fn find<S: AsRef<str>>(&self, names: &[S], key: &str) -> Option<usize> {
        self.search::<S, false>(names, key)
    }

    /// [`Self::find`], with a name over 16 bytes compared by words inline
    /// ([`KeyHead::same_long`]) where `find` compares it as a `str`, a call
    /// of `bcmp` inside the lookup's loop. For the passes over an object's
    /// members ([`ObjSpec::find_quick`]): with the call there, the
    /// verdict's passes kept their loop's values on the stack at every
    /// lookup, and a pass that defers containers was 6 to 10% slower on
    /// Zen 3 with the member decided in it (`METRICS.md`, round 23). The
    /// reporting evaluator's pass kept the call until round 60
    /// (`METRICS.md`), where its loop's values went to the stack the same
    /// way once smalti-json's unchecked string read inlined into it.
    #[inline(always)]
    fn find_quick<S: AsRef<str>>(&self, names: &[S], key: &str) -> Option<usize> {
        self.search::<S, true>(names, key)
    }

    /// [`Self::find`] and [`Self::find_quick`]: `QUICK` chooses how a
    /// name over 16 bytes whose heads agree is compared.
    #[inline(always)]
    fn search<S: AsRef<str>, const QUICK: bool>(&self, names: &[S], key: &str) -> Option<usize> {
        let k = KeyHead::of(key);
        let same = |i: usize| {
            self.heads[i] == k
                && (k.len <= 16
                    || if QUICK {
                        KeyHead::same_long(names[i].as_ref().as_bytes(), key.as_bytes())
                    } else {
                        names[i].as_ref() == key
                    })
        };
        if self.table.is_empty() {
            return (0..self.heads.len()).find(|&i| same(i));
        }
        let mut h = self.slot(&k);
        loop {
            let e = self.table[h];
            if e == 0 {
                return None;
            }
            let i = (e - 1) as usize;
            if same(i) {
                return Some(i);
            }
            h = (h + 1) & self.mask;
        }
    }
}

/// A name's head as [`Plain`] keeps it: its first and last eight bytes, its
/// length's low 32 bits (exact for a name of up to 16 bytes; a longer one is
/// compared in full, its length too) and, in the same 24 bytes, what the
/// value of the member of this name is checked against ([`LEAVES`]).
#[derive(Clone, Copy, Debug)]
struct CodeHead {
    head: u64,
    tail: u64,
    len: u32,
    to: u32,
}

impl CodeHead {
    /// Whether the name's head is `k`.
    #[inline(always)]
    fn is(&self, k: &KeyHead) -> bool {
        self.len == k.len as u32 && self.head == k.head && self.tail == k.tail
    }
}

/// What the plain passes over an object's members read beside its
/// [`ObjSpec`] (`validate.rs`, `object_quick_plain` and the others), one per
/// spec, in [`Program::plains`]: the names' heads with their codes, the
/// spec's table again, the names' lengths and the code of any other name.
/// A record of its own, so that every other pass reads the spec, its heads
/// and their table laid out as they were and is compiled as it was: with
/// these held in them, the pass that reads each keyword as it meets it ran
/// an object of 50 names 6 to 8% slower on Zen 3 (`METRICS.md`, round 61).
#[derive(Default)]
pub(crate) struct Plain {
    heads: Vec<CodeHead>,
    /// [`Lookup`]'s, for the same names.
    mask: usize,
    shift: u32,
    table: Vec<u32>,
    /// The names' lengths, each a bit (modulo 64): a key of another length
    /// is none of them, decided before its head is taken.
    lens: u64,
    /// What a member without a slot of its own is checked against, or one
    /// whose slot has no `properties` subschema ([`LEAVES`]).
    pub(crate) rest: u32,
}

impl Plain {
    /// For the names `index` was built from, each with its code (`to`), and
    /// `rest` for any other; no plain pass yet.
    fn build<S: AsRef<str>>(
        index: &Lookup,
        names: &[S],
        to: impl Fn(usize) -> u32,
        rest: u32,
    ) -> Plain {
        let heads = index.heads.iter().enumerate().map(|(i, h)| CodeHead {
            head: h.head,
            tail: h.tail,
            len: h.len as u32,
            to: to(i),
        });
        Plain {
            heads: heads.collect(),
            mask: index.mask,
            shift: index.shift,
            table: index.table.clone(),
            lens: names
                .iter()
                .fold(0, |m, n| m | 1u64.wrapping_shl(n.as_ref().len() as u32)),
            rest,
        }
    }

    /// The slot of the member named `key` in `names`, its spec's, and what
    /// its value is checked against ([`LEAVES`]).
    #[inline(always)]
    pub(crate) fn member<S: AsRef<str>>(&self, names: &[S], key: &str) -> (Option<usize>, u32) {
        match self.entry(names, key) {
            Some((i, to)) => (Some(i), to),
            None => (None, self.rest),
        }
    }

    /// [`Lookup::find_quick`] over these heads: the names' lengths are looked
    /// at first, and the code comes with the position, read from the head.
    #[inline(always)]
    fn entry<S: AsRef<str>>(&self, names: &[S], key: &str) -> Option<(usize, u32)> {
        if self.lens.wrapping_shr(key.len() as u32) & 1 == 0 {
            return None;
        }
        let k = KeyHead::of(key);
        let same = |i: usize, h: &CodeHead| {
            h.is(&k)
                && (key.len() <= 16
                    || KeyHead::same_long(names[i].as_ref().as_bytes(), key.as_bytes()))
        };
        if self.table.is_empty() {
            for (i, h) in self.heads.iter().enumerate() {
                if same(i, h) {
                    return Some((i, h.to));
                }
            }
            return None;
        }
        let mut h = (k.hash() >> self.shift) as usize;
        loop {
            let e = self.table[h];
            if e == 0 {
                return None;
            }
            let i = (e - 1) as usize;
            let found = &self.heads[i];
            if same(i, found) {
                return Some((i, found.to));
            }
            h = (h + 1) & self.mask;
        }
    }
}

/// A compiled schema as one instruction array, with its side tables.
pub(crate) struct Program<'r> {
    pub(crate) subs: Vec<Sub>,
    pub(crate) ops: Vec<Op>,
    /// Subschema lists (`allOf`, `anyOf`, `oneOf`, `prefixItems`).
    pub(crate) lists: Vec<SubId>,
    /// Per subschema: its absolute location (`uri#pointer`), for messages.
    pub(crate) abs: Vec<String>,
    /// Each `const` prepared, and as written.
    pub(crate) consts: Vec<(Constant<'r>, Value<'r>)>,
    pub(crate) enums: Vec<EnumSet<'r>>,
    pub(crate) nums: Vec<NumSpec<'r>>,
    pub(crate) strs: Vec<StrSpec>,
    /// Each pattern's ECMA-262 source and its compiled form: each distinct
    /// source once, however often the schema writes it, in the order the
    /// ops first use them ([`lower`]).
    pub(crate) pats: Vec<(String, ecma::Pattern)>,
    pub(crate) arrs: Vec<ArrSpec>,
    pub(crate) objs: Vec<ObjSpec>,
    /// `if`, `then` (or [`NONE`]), `else` (or [`NONE`]).
    pub(crate) ifs: Vec<(SubId, SubId, SubId)>,
    pub(crate) dyns: Vec<DynSpec>,
    pub(crate) dispatch: Vec<Dispatch>,
    /// The `format` values.
    pub(crate) formats: Vec<String>,
    /// Some `$dynamicRef` reads the dynamic scope, so it is kept.
    pub(crate) dynamic: bool,
    pub(crate) root: SubId,
    /// Per spec of [`Self::objs`], what its plain passes read.
    pub(crate) plains: Vec<Plain>,
}

fn sub_id(n: usize) -> SubId {
    u32::try_from(n).expect("fewer than 2^32 subschemas")
}

fn index(len: usize) -> u32 {
    u32::try_from(len).expect("fewer than 2^32 entries")
}

/// Lowers the tree `schema.rs` compiled into a [`Program`]; `patterns` is
/// the compile's table of patterns, which the tree's keywords name by
/// place.
pub(crate) fn lower<'r>(
    nodes: Vec<Node<'r>>,
    patterns: Vec<Pattern>,
    resources: &[Resource],
    root: NodeId,
) -> Program<'r> {
    let mut p = Program {
        subs: Vec::with_capacity(nodes.len()),
        ops: Vec::new(),
        lists: Vec::new(),
        abs: Vec::with_capacity(nodes.len()),
        consts: Vec::new(),
        enums: Vec::new(),
        nums: Vec::new(),
        strs: Vec::new(),
        pats: Vec::new(),
        arrs: Vec::new(),
        objs: Vec::new(),
        ifs: Vec::new(),
        dyns: Vec::new(),
        dispatch: Vec::new(),
        formats: Vec::new(),
        dynamic: false,
        root: sub_id(root),
        plains: Vec::new(),
    };
    // Each pattern was compiled once, however often the schema writes it
    // (`Compiler::pattern`). It moves into `pats` where an op first uses
    // it, so that `pats` holds it once, in the order the ops first use
    // them: a schema that writes no pattern twice gets the table it had
    // when each occurrence was compiled on its own, entry for entry.
    let mut patterns: Vec<Option<Pattern>> = patterns.into_iter().map(Some).collect();
    let mut placed: Vec<u32> = vec![NONE; patterns.len()];
    let mut pat = |p: &mut Program<'r>, i: usize| -> u32 {
        if placed[i] == NONE {
            let pt = patterns[i].take().expect("a pattern moves once");
            p.pats.push((pt.source, pt.regex));
            placed[i] = index(p.pats.len() - 1);
        }
        placed[i]
    };
    for node in nodes {
        let k = match node {
            Node::Bool(b, abs) => {
                p.abs.push(abs);
                let (start, off, len) = Sub::spans([index(p.ops.len()); 6]);
                p.subs.push(Sub {
                    start,
                    off,
                    len,
                    resource: 0,
                    format: NONE,
                    kind: if b { Kind::True } else { Kind::False },
                    uneval: false,
                    leaf: 0,
                    front: 0,
                    one: [0; 7],
                    _pad: [0; 1],
                });
                continue;
            }
            Node::Schema(k) => *k,
        };
        p.abs.push(k.abs);
        let mut at = [0u32; 6];
        at[0] = index(p.ops.len());
        let list = |p: &mut Program<'r>, ids: &[NodeId]| -> (u32, u32) {
            let start = index(p.lists.len());
            p.lists.extend(ids.iter().map(|&i| sub_id(i)));
            (start, index(ids.len()))
        };

        // Any instance: the assertions first, then `$ref` and the in-place
        // applicators.
        if let Some(t) = k.types {
            p.ops.push(Op::Type(t));
        }
        if let Some(c) = k.const_ {
            p.consts.push((Constant::of(c), c));
            p.ops.push(Op::Const(index(p.consts.len() - 1)));
        }
        if let Some(e) = k.enum_ {
            p.enums.push(EnumSet::new(e));
            p.ops.push(Op::Enum(index(p.enums.len() - 1)));
        }
        if let Some(r) = k.ref_ {
            p.ops.push(Op::Ref(sub_id(r)));
        }
        if let Some(d) = &k.dynamic_ref {
            let by_resource = d.anchor.as_ref().map(|name| {
                p.dynamic = true;
                resources
                    .iter()
                    .map(|r| r.dynamic_anchors.get(name).map_or(NONE, |&t| sub_id(t)))
                    .collect()
            });
            p.dyns.push(DynSpec {
                target: sub_id(d.target),
                by_resource,
            });
            p.ops.push(Op::DynRef(index(p.dyns.len() - 1)));
        }
        if !k.all_of.is_empty() {
            let (a, n) = list(&mut p, &k.all_of);
            p.ops.push(Op::AllOf(a, n));
        }
        if !k.any_of.is_empty() {
            let (a, n) = list(&mut p, &k.any_of);
            p.ops.push(Op::AnyOf(a, n));
        }
        if !k.one_of.is_empty() {
            let (a, n) = list(&mut p, &k.one_of);
            p.ops.push(Op::OneOf(a, n));
        }
        if let Some(n) = k.not {
            p.ops.push(Op::Not(sub_id(n)));
        }
        if let Some(c) = k.if_ {
            let opt = |x: Option<NodeId>| x.map_or(NONE, sub_id);
            p.ifs.push((sub_id(c), opt(k.then), opt(k.else_)));
            p.ops.push(Op::If(index(p.ifs.len() - 1)));
        }

        // Numbers.
        at[1] = index(p.ops.len());
        if k.maximum.is_some()
            || k.exclusive_maximum.is_some()
            || k.minimum.is_some()
            || k.exclusive_minimum.is_some()
            || k.multiple_of.is_some()
        {
            let spec = NumSpec {
                max: k.maximum,
                exmax: k.exclusive_maximum,
                min: k.minimum,
                exmin: k.exclusive_minimum,
                mult: k.multiple_of.map(|m| (Mult::of(&m), m)),
            };
            let ints = Ints::of(&spec);
            p.nums.push(spec);
            p.ops.push(Op::Number(index(p.nums.len() - 1), ints));
        }

        // Strings.
        at[2] = index(p.ops.len());
        if k.min_length.is_some() || k.max_length.is_some() || k.pattern.is_some() {
            let pattern = k.pattern.map(|i| pat(&mut p, i));
            p.strs.push(StrSpec {
                min: k.min_length,
                max: k.max_length,
                pattern,
            });
            p.ops.push(Op::String(index(p.strs.len() - 1)));
        }

        // Arrays.
        at[3] = index(p.ops.len());
        if let Some(m) = k.max_items {
            p.ops.push(Op::MaxItems(m));
        }
        if let Some(m) = k.min_items {
            p.ops.push(Op::MinItems(m));
        }
        if k.unique_items {
            p.ops.push(Op::Unique);
        }
        if !k.prefix_items.is_empty() || k.items.is_some() || k.contains.is_some() {
            let prefix = list(&mut p, &k.prefix_items);
            p.arrs.push(ArrSpec {
                prefix,
                items: k.items.map(sub_id),
                contains: k.contains.map(|c| (sub_id(c), k.draft == Draft::D2020)),
                min_contains: k.min_contains,
                max_contains: k.max_contains,
            });
            p.ops.push(Op::Items(index(p.arrs.len() - 1)));
        }
        if let Some(u) = k.unevaluated_items {
            p.ops.push(Op::UnevalItems(sub_id(u)));
        }

        // Objects.
        at[4] = index(p.ops.len());
        if let Some(m) = k.max_properties {
            p.ops.push(Op::MaxProps(m));
        }
        if let Some(m) = k.min_properties {
            p.ops.push(Op::MinProps(m));
        }
        let members = !k.properties.is_empty()
            || !k.pattern_properties.is_empty()
            || k.additional_properties.is_some();
        if members
            || !k.required.is_empty()
            || !k.dependent_required.is_empty()
            || !k.dependent_schemas.is_empty()
            || k.property_names.is_some()
        {
            let mut o = ObjSpec {
                names: Vec::new(),
                props: Vec::new(),
                index: Lookup::default(),
                patterns: Vec::new(),
                additional: k.additional_properties.map_or(NONE, sub_id),
                required: Vec::new(),
                dep_required: Vec::new(),
                dep_schemas: Vec::new(),
                names_schema: k.property_names.map(sub_id),
                members,
                track_seen: false,
                entry: 0,
                required_mask: 0,
            };
            let slot = |o: &mut ObjSpec, name: &str| -> u32 {
                if let Some(i) = o.names.iter().position(|n| **n == *name) {
                    return index(i);
                }
                o.names.push(name.into());
                o.props.push(NONE);
                index(o.names.len() - 1)
            };
            let mut props: Vec<(String, NodeId)> = k.properties.into_iter().collect();
            props.sort();
            for (name, sub) in props {
                let s = slot(&mut o, &name);
                o.props[s as usize] = sub_id(sub);
            }
            for name in &k.required {
                let s = slot(&mut o, name);
                o.required.push(s);
            }
            for (name, needs) in &k.dependent_required {
                let t = slot(&mut o, name);
                let n = needs.iter().map(|x| slot(&mut o, x)).collect();
                o.dep_required.push((t, n));
            }
            for (name, sub) in &k.dependent_schemas {
                let t = slot(&mut o, name);
                o.dep_schemas.push((t, sub_id(*sub)));
            }
            for (i, sub) in k.pattern_properties {
                o.patterns.push((pat(&mut p, i), sub_id(sub)));
            }
            o.track_seen =
                !o.required.is_empty() || !o.dep_required.is_empty() || !o.dep_schemas.is_empty();
            o.index = Lookup::build(&o.names);
            let mut distinct = o.required.clone();
            distinct.sort_unstable();
            distinct.dedup();
            o.entry = u16::try_from(distinct.len()).map_or(MIN_LEN, |n| n.min(MIN_LEN));
            if o.names.len() <= 64 {
                o.required_mask = o.required.iter().fold(0, |m, &r| m | 1 << r);
            }
            // `required` or `dependentRequired`: the verdict decides them
            // before it evaluates container-valued members.
            let required = !k.required.is_empty() || !k.dependent_required.is_empty();
            p.objs.push(o);
            let i = index(p.objs.len() - 1);
            p.ops.push(if required {
                Op::Required(i)
            } else {
                Op::Object(i)
            });
        }
        if let Some(u) = k.unevaluated_properties {
            p.ops.push(Op::UnevalProps(sub_id(u)));
        }
        at[5] = index(p.ops.len());
        let longest = (1..5).map(|i| at[i + 1] - at[i]).max().unwrap_or(0);
        assert!(
            (at[1] - at[0] + longest) as usize <= MAX_RUN,
            "one op of each kind at most"
        );

        // `{"type": ...}` and nothing else.
        let leaf = match &p.ops[at[0] as usize..at[5] as usize] {
            [Op::Type(bits)] => *bits,
            _ => 0,
        };
        let format = k.format.map_or(NONE, |f| {
            p.formats.push(f);
            index(p.formats.len() - 1)
        });
        let (start, off, len) = Sub::spans(at);
        p.subs.push(Sub {
            start,
            off,
            len,
            resource: index(k.resource),
            format,
            kind: Kind::Schema,
            uneval: k.unevaluated_items.is_some() || k.unevaluated_properties.is_some(),
            leaf,
            front: k.draft as u8 | if k.items_array { ITEMS_ARRAY } else { 0 },
            one: [0; 7],
            _pad: [0; 1],
        });
    }
    debug_assert!(
        patterns.iter().all(Option::is_none),
        "every pattern compiled is used"
    );
    add_dispatch(&mut p);
    classify(&mut p);
    members(&mut p);
    // The ops past the last subschema's, which no section holds: every
    // subschema's window lies inside `ops` ([`WINDOW`]).
    p.ops.extend([Op::Unique; WINDOW]);
    p
}

/// An instruction that asserts and evaluates no subschema: what a
/// [`Kind::Scalar`] subschema is made of.
fn asserts_only(op: &Op) -> bool {
    matches!(
        op,
        Op::Type(_)
            | Op::Const(_)
            | Op::Enum(_)
            | Op::Number(..)
            | Op::String(_)
            | Op::MaxItems(_)
            | Op::MinItems(_)
            | Op::Unique
            | Op::MaxProps(_)
            | Op::MinProps(_)
    )
}

/// The ops a subschema runs on an instance of any one type (those for any
/// instance, then that type's) are in the order of their errors
/// ([`Op::rank`]): the evaluator's `scalar_kept` reports a subschema of
/// assertions alone in the order it runs them, and the reporting run of
/// any other subschema keeps no marks. The lowering writes them so but
/// for a `$ref` or `$dynamicRef` after a `type`, `const` or `enum`
/// ([`REORDER`]); a subschema of assertions alone it did not write so
/// would keep its frame.
fn ranks_rise(p: &Program<'_>, s: &Sub) -> bool {
    let section = |i: usize| &p.ops[s.at(i) as usize..s.at(i + 1) as usize];
    (1..5).all(|t| {
        let mut ranks = section(0).iter().chain(section(t)).map(|op| op.rank());
        let mut last = 0;
        ranks.all(|r| {
            let rises = r >= last;
            last = r;
            rises
        })
    })
}

/// What the frame of schema object `s` runs for an instance of each
/// [`ValueType`] ([`Sub::one`]), if that is one op at most for every
/// type: after its leading `type`, as the frame decides it (the evaluator's
/// `lead_typed`), the ops for any instance and those for the instance's
/// type. `None` if it runs two or more for some type, or if its leading
/// `type` holds `integer` without `number`, which the frame decides on a
/// number's value; but with `whole` (a subschema of assertions alone,
/// [`ONE_SCALAR`]), a number's entry under such a `type` is the entry it
/// would have under `number`, marked as needing a whole number
/// ([`ONE_WHOLE`], [`WHOLE_FIRST`]).
fn one_table(p: &Program<'_>, s: &Sub, whole: bool) -> Option<[u8; 7]> {
    let any = &p.ops[s.at(0) as usize..s.at(1) as usize];
    let (lead, first) = match any {
        [Op::Type(bits), ..] => (Some(*bits), 1),
        _ => (None, 0),
    };
    let integer = lead.is_some_and(|b| b & types::INTEGER != 0 && b & types::NUMBER == 0);
    if integer && !whole {
        return None;
    }
    let mut one = [ONE_FAILS; 7];
    for (vt, entry) in one.iter_mut().enumerate() {
        // The type's bit and its section, in `ValueType`'s order.
        let (bit, t) = match vt {
            0 => (0, 0), // missing: no `type` holds
            1 => (types::NULL, 0),
            2 => (types::BOOLEAN, 0),
            3 => (types::NUMBER, 1),
            4 => (types::STRING, 2),
            5 => (types::ARRAY, 3),
            _ => (types::OBJECT, 4),
        };
        let whole_only = integer && t == 1;
        if lead.is_some_and(|b| b & bit == 0) && !whole_only {
            continue;
        }
        let typed = if t == 0 { 0 } else { s.at(t + 1) - s.at(t) };
        *entry = match (any.len() - first, typed) {
            (0, 0) => ONE_HOLDS,
            (1, 0) => first as u8,
            (0, 1) => u8::try_from(s.at(t) - s.at(0)).expect("an offset below 32"),
            _ => return None,
        };
        if whole_only {
            *entry = match *entry {
                ONE_HOLDS => ONE_WHOLE,
                at => at | WHOLE_FIRST,
            };
        }
    }
    Some(one)
}

/// Gives each schema object its [`Kind`], once every op is lowered and
/// [`Program::dynamic`] is known, [`REORDER`] where its ops' ranks fall,
/// [`LONE_STRING`], and [`ONE`] or [`ONE_SCALAR`] with its table.
fn classify(p: &mut Program<'_>) {
    for i in 0..p.subs.len() {
        let s = &p.subs[i];
        if s.kind != Kind::Schema {
            continue;
        }
        let ops = &p.ops[s.at(0) as usize..s.at(5) as usize];
        let kind = match ops {
            [] => Kind::Empty,
            // The frame of the `$ref` would push its resource on the
            // dynamic scope, where its target's frame may not.
            [Op::Ref(t)]
                if s.format == NONE
                    && (!p.dynamic
                        || !p.subs[*t as usize].kind.is_object()
                        || p.subs[*t as usize].resource == s.resource) =>
            {
                Kind::Ref
            }
            _ if ops.iter().all(asserts_only) && ranks_rise(p, s) => Kind::Scalar,
            _ => Kind::Schema,
        };
        // The `type` in the ops for any instance, the string op first in
        // the strings' section.
        let lone = kind == Kind::Scalar
            && matches!(ops, [Op::Type(types::STRING), Op::String(_)])
            && s.at(1) == s.at(0) + 1
            && s.at(2) == s.at(1)
            && s.at(3) == s.at(2) + 1;
        // The frame of a program with a dynamic scope keeps the scope, and
        // one with `unevaluated*` its record (the evaluator's `frame`).
        let one = match kind {
            Kind::Schema if !p.dynamic && !s.uneval => one_table(p, s, false),
            Kind::Scalar => one_table(p, s, true),
            _ => None,
        };
        if !ranks_rise(p, s) {
            p.subs[i].front |= REORDER;
        }
        if lone {
            p.subs[i].front |= LONE_STRING;
        }
        if let Some(one) = one {
            p.subs[i].one = one;
            p.subs[i].front |= if kind == Kind::Scalar {
                ONE_SCALAR
            } else {
                ONE
            };
        }
        p.subs[i].kind = kind;
    }
}

/// Gives each object's members their codes ([`LEAVES`]), and says which
/// objects take the plain passes ([`ObjSpec::plain`]), once [`classify`] has
/// told the subschemas' kinds: [`Program::plains`].
fn members(p: &mut Program<'_>) {
    let subs = &p.subs;
    let code = |id: SubId| -> u32 {
        if id == NONE {
            return NONE;
        }
        assert!(id <= ID, "a subschema's id is below the codes");
        let of = |id: SubId| {
            let s = &subs[id as usize];
            match s.kind {
                Kind::True | Kind::Empty => NONE,
                _ if s.leaf != 0 => type_code(s.leaf),
                Kind::Scalar => id | ASSERTS,
                _ => id,
            }
        };
        let s = &subs[id as usize];
        match (s.kind, p.ops.get(s.start as usize)) {
            // One `$ref` deep; a chain of them is followed as it runs.
            (Kind::Ref, Some(&Op::Ref(t))) if subs[t as usize].kind != Kind::Ref => match of(t) {
                to if to < HOP => to | HOP,
                to => to,
            },
            _ => of(id),
        }
    };
    let mut needs = vec![false; p.objs.len()];
    for op in &p.ops {
        if let Op::Required(i) = op {
            needs[*i as usize] = true;
        }
    }
    let mut plains = Vec::with_capacity(p.objs.len());
    let mut bits = Vec::with_capacity(p.objs.len());
    for (o, needs) in p.objs.iter().zip(needs) {
        let patterned = !o.patterns.is_empty();
        let rest = if patterned {
            PATTERNS
        } else {
            code(o.additional)
        };
        let to = |i: usize| match o.props[i] {
            sub if patterned || sub == NONE => rest,
            sub => code(sub),
        };
        plains.push(Plain::build(&o.index, &o.names, to, rest));
        let mut plain = 0;
        if (o.names.len() <= 64 || !o.track_seen)
            && o.pass()
            && o.dep_required.is_empty()
            && o.dep_schemas.is_empty()
            && o.names_schema.is_none()
        {
            plain = PLAIN_REPORT | if needs && patterned { 0 } else { PLAIN_VERDICT };
        }
        bits.push(plain);
    }
    p.plains = plains;
    for (o, plain) in p.objs.iter_mut().zip(bits) {
        o.entry |= u16::from(plain) << 14;
    }
}

/// A subschema that is only `type` as a member's code ([`LEAVES`]).
fn type_code(bits: u8) -> u32 {
    let of = [
        (types::NULL, 1 << ValueType::Null as u32),
        (types::BOOLEAN, 1 << ValueType::Bool as u32),
        (types::NUMBER, 1 << ValueType::Number as u32),
        (types::STRING, 1 << ValueType::String as u32),
        (types::ARRAY, 1 << ValueType::Array as u32),
        (types::OBJECT, 1 << ValueType::Object as u32),
        (types::INTEGER, WHOLE),
    ];
    of.iter()
        .filter(|(t, _)| bits & t != 0)
        .fold(LEAVES, |c, (_, b)| c | b)
}

/// What can rule a tag's value out in a branch: its `const` or `enum`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TagTest {
    None,
    /// In [`Program::consts`].
    Const(u32),
    /// In [`Program::enums`].
    Enum(u32),
}

/// What rules a branch of `anyOf` or `oneOf`, or the condition of an `if`,
/// out before it is evaluated.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Branch {
    /// The type bits of the branch's `type`, or 0 if it has none.
    pub(crate) types: u8,
    /// The tag's `const` or `enum` in the branch's `properties`.
    pub(crate) tag: TagTest,
    /// The branch requires the tag.
    pub(crate) required: bool,
    /// For an `if`'s condition alone: the condition is exactly this test
    /// ([`Program::exact`]), so it holds wherever the test does not rule it
    /// out.
    pub(crate) exact: bool,
}

/// Direct dispatch for an `anyOf` or `oneOf` (`ARCHITECTURE.md`, C9): a
/// branch that an assertion of its own fails for the instance is not
/// evaluated. A branch is ruled out when its `type` excludes the
/// instance (unless it is a `type` and nothing else, which its caller
/// checks inline anyway), or, for an object, when the tag property is present and fails
/// the branch's `const` or `enum` for it, or absent and the branch requires
/// it. Each of these makes the branch invalid whatever else it holds, so
/// the verdict, the matches and the annotations are those of evaluating
/// every branch; a report still evaluates every branch for its message.
///
/// An `if` has one of one branch, its condition ([`Op::IfBy`]), with
/// any property its `properties` tests by `const` or `enum` as the tag.
/// Where nothing but the verdict is wanted, a condition ruled out fails,
/// as its evaluation would (nothing inside an `if` is reported), so the
/// `then` or `else` that applies is the one its evaluation would have
/// chosen; and a condition that is exactly the test ([`Program::exact`])
/// holds where it is not ruled out. An `allOf` of `if`s on one tag, the
/// usual way to write a tagged union without `oneOf`, gets one too
/// ([`all_dispatch`]): it passes over the entries whose conditions it
/// rules out, reading the tag once.
pub(crate) struct Dispatch {
    /// The tag property's name (empty: none, the types only).
    pub(crate) name: Box<str>,
    pub(crate) branches: Box<[Branch]>,
}

impl Program<'_> {
    /// The [`WINDOW`] ops from subschema `s`'s first, which hold its
    /// sections ([`Sub::section`]): one bounds check, its end within
    /// `ops`, which the ops past the last subschema's make hold for every
    /// subschema (`lower`).
    #[inline(always)]
    pub(crate) fn window(&self, s: &Sub) -> &[Op; WINDOW] {
        let a = s.start as usize;
        <&[Op; WINDOW]>::try_from(&self.ops[a..a + WINDOW]).expect("a window is WINDOW ops")
    }

    /// `id`, or the subschema it refers to when it is a `$ref` and nothing
    /// else, followed a few times.
    fn through_refs(&self, mut id: SubId) -> SubId {
        for _ in 0..8 {
            let s = &self.subs[id as usize];
            if !s.kind.is_object() || s.at(1) != s.at(5) {
                break;
            }
            match &self.ops[s.at(0) as usize..s.at(1) as usize] {
                [Op::Ref(t)] => id = *t,
                _ => break,
            }
        }
        id
    }

    /// The ops of subschema `id` for any instance.
    fn any_ops(&self, id: SubId) -> &[Op] {
        let s = &self.subs[id as usize];
        &self.ops[s.at(0) as usize..s.at(1) as usize]
    }

    /// The member keywords of subschema `id`, if it has them.
    fn obj_spec(&self, id: SubId) -> Option<&ObjSpec> {
        let s = &self.subs[id as usize];
        self.ops[s.at(4) as usize..s.at(5) as usize]
            .iter()
            .find_map(|op| match op {
                Op::Object(i) | Op::Required(i) => Some(&self.objs[*i as usize]),
                _ => None,
            })
    }

    /// The `const` or `enum` the subschema of `name` in branch `b`'s
    /// `properties` asserts.
    fn tag_test(&self, b: SubId, name: &str) -> TagTest {
        let Some(o) = self.obj_spec(b) else {
            return TagTest::None;
        };
        let Some(slot) = o.find(name) else {
            return TagTest::None;
        };
        let sub = o.props[slot];
        if sub == NONE {
            return TagTest::None;
        }
        let sub = self.through_refs(sub);
        if !self.subs[sub as usize].kind.is_object() {
            return TagTest::None;
        }
        self.any_ops(sub)
            .iter()
            .find_map(|op| match op {
                Op::Const(c) => Some(TagTest::Const(*c)),
                Op::Enum(e) => Some(TagTest::Enum(*e)),
                _ => None,
            })
            .unwrap_or(TagTest::None)
    }

    /// The condition `c` of an `if` is exactly the test its one-branch
    /// [`Dispatch`] on `name` makes: through `$ref`s alone, a schema object
    /// whose ops are a `type` at most and the member keywords, which are
    /// `properties` with `name` alone, its subschema (through `$ref`s
    /// alone) a `const` or an `enum` and nothing else, and `required`
    /// naming `name` at most; no `format` and no `unevaluated*` in either.
    /// Such a condition holds wherever the dispatch does not rule it out:
    /// its `type` holds, and the instance is no object, or lacks the tag
    /// and does not require it, or has it and its value passes the test.
    /// That is so within the depth its evaluation would take, at most
    /// [`EXACT_DEPTH`] below the `if`.
    fn exact(&self, c: SubId, name: &str) -> bool {
        let plain = |id: SubId| {
            let s = &self.subs[id as usize];
            s.kind == Kind::Schema && s.format == NONE && !s.uneval
        };
        let b = self.through_refs(c);
        if !plain(b) {
            return false;
        }
        let s = &self.subs[b as usize];
        let mut spec = None;
        for op in &self.ops[s.at(0) as usize..s.at(5) as usize] {
            match op {
                Op::Type(_) => {}
                Op::Object(i) | Op::Required(i) if spec.is_none() => {
                    spec = Some(&self.objs[*i as usize])
                }
                _ => return false,
            }
        }
        let Some(o) = spec else { return false };
        if o.names.len() != 1
            || &*o.names[0] != name
            || o.props[0] == NONE
            || !o.patterns.is_empty()
            || o.additional != NONE
            || o.required.iter().any(|&r| r != 0)
            || !o.dep_required.is_empty()
            || !o.dep_schemas.is_empty()
            || o.names_schema.is_some()
        {
            return false;
        }
        let t = self.through_refs(o.props[0]);
        if !plain(t) {
            return false;
        }
        let s = &self.subs[t as usize];
        matches!(
            &self.ops[s.at(0) as usize..s.at(5) as usize],
            [Op::Const(_) | Op::Enum(_)]
        )
    }

    /// A dispatch for the branches `list`, if some branch can be ruled out
    /// before it is evaluated: the tag is the property name most branches
    /// test by `const` or `enum`, if `min` branches or more do.
    fn dispatch_for(&self, list: &[SubId], min: usize) -> Option<Dispatch> {
        let branches: Vec<SubId> = list.iter().map(|&b| self.through_refs(b)).collect();
        // A branch that is a `type` and nothing else is checked by its
        // caller inline, as cheaply as a dispatch would (`Sub::leaf`):
        // testing it here too would only add work.
        let types = |b: SubId| -> u8 {
            let s = &self.subs[b as usize];
            if !s.kind.is_object() || s.leaf != 0 {
                return 0;
            }
            self.any_ops(b)
                .iter()
                .find_map(|op| match op {
                    Op::Type(t) => Some(*t),
                    _ => None,
                })
                .unwrap_or(0)
        };
        // How many branches test each name.
        let mut counts: std::collections::BTreeMap<&str, usize> = Default::default();
        for &b in &branches {
            if let Some(o) = self.obj_spec(b) {
                for n in &o.names {
                    if self.tag_test(b, n) != TagTest::None {
                        *counts.entry(&**n).or_default() += 1;
                    }
                }
            }
        }
        let best = counts
            .iter()
            .max_by_key(|(_, c)| **c)
            .filter(|(_, c)| **c >= min);
        let name: &str = best.map_or("", |(n, _)| n);
        let tests: Vec<Branch> = branches
            .iter()
            .map(|&b| Branch {
                types: types(b),
                tag: if name.is_empty() {
                    TagTest::None
                } else {
                    self.tag_test(b, name)
                },
                required: !name.is_empty()
                    && self.obj_spec(b).is_some_and(|o| {
                        o.find(name)
                            .is_some_and(|s| o.required.contains(&(s as u32)))
                    }),
                exact: false,
            })
            .collect();
        let typed = tests.iter().any(|t| t.types != 0);
        (!name.is_empty() || typed).then(|| Dispatch {
            name: name.into(),
            branches: tests.into(),
        })
    }
}

/// How far below an `if` the evaluation of an exact condition
/// ([`Program::exact`]) goes: up to 8 `$ref`s alone to the condition
/// ([`Program::through_refs`]), its frame, and up to 8 more to the tag's
/// subschema. The evaluator decides such a condition without evaluating
/// it only where the depth bound is further away than this.
pub(crate) const EXACT_DEPTH: usize = 20;

/// Gives each `anyOf` and `oneOf` its [`Dispatch`], where one applies (a
/// tag that two branches or more test), each `if` its own, and then each
/// `allOf` of `if`s on one tag its own ([`all_dispatch`], [`Op::AllOfBy`]).
fn add_dispatch(p: &mut Program<'_>) {
    for i in 0..p.ops.len() {
        let (a, n) = match p.ops[i] {
            Op::AnyOf(a, n) | Op::OneOf(a, n) => (a, n),
            Op::If(k) => {
                let c = p.ifs[k as usize].0;
                if let Some(mut d) = p.dispatch_for(&[c], 1) {
                    d.branches[0].exact = !d.name.is_empty() && p.exact(c, &d.name);
                    p.dispatch.push(d);
                    p.ops[i] = Op::IfBy(k, index(p.dispatch.len() - 1));
                }
                continue;
            }
            _ => continue,
        };
        let list = &p.lists[a as usize..(a + n) as usize];
        if let Some(d) = p.dispatch_for(list, 2) {
            p.dispatch.push(d);
            let di = index(p.dispatch.len() - 1);
            p.ops[i] = match p.ops[i] {
                Op::AnyOf(a, n) => Op::AnyOfBy(a, n, di),
                Op::OneOf(a, n) => Op::OneOfBy(a, n, di),
                op => op,
            };
        }
    }
    // Each `allOf`'s, once each `if` has its own.
    for i in 0..p.ops.len() {
        if let Op::AllOf(a, n) = p.ops[i] {
            if let Some(d) = all_dispatch(p, a, n) {
                p.dispatch.push(d);
                p.ops[i] = Op::AllOfBy(a, n, index(p.dispatch.len() - 1));
            }
        }
    }
}

/// The [`Dispatch`] of the `allOf` of list `a`, `n` long, if two of its
/// entries or more can be passed over: an entry that is an `if` and
/// nothing else, without `else`, whose own dispatch ([`Op::IfBy`]) tests
/// the tag most of them test (or its type alone). Where the `if`'s
/// dispatch rules its condition out, the entry holds, and evaluating it
/// would add nothing: no error, no annotation (the condition gives none,
/// no `then` or `else` applies, and the entry has no `format` and no
/// `unevaluated*`). Every other entry gets a test that rules nothing out.
/// The reporting evaluator's `allOf` reads the tag once each time it looks
/// for the next entry to evaluate (`validate.rs`, `next_kept`), where each
/// `if` read it in its own frame; the verdict's reads it once
/// (`validate.rs`, `tag_of`, `next_held`), and decides there the entries
/// whose conditions are exact. A list of 2^22 - 1 entries or more gets
/// none, so that an entry's index fits the word `next_held` passes.
fn all_dispatch(p: &Program<'_>, a: u32, n: u32) -> Option<Dispatch> {
    if n >= (1 << 22) - 1 {
        return None;
    }
    let list = &p.lists[a as usize..(a + n) as usize];
    // The entry's `if` dispatch, where the entry can be passed over.
    let of = |c: SubId| -> Option<&Dispatch> {
        let s = &p.subs[c as usize];
        if s.kind != Kind::Schema || s.format != NONE || s.uneval || s.at(5) != s.at(0) + 1 {
            return None;
        }
        let Op::IfBy(k, d) = p.ops[s.at(0) as usize] else {
            return None;
        };
        (p.ifs[k as usize].2 == NONE).then(|| &p.dispatch[d as usize])
    };
    let mut counts: std::collections::BTreeMap<&str, usize> = Default::default();
    for &c in list {
        if let Some(d) = of(c) {
            *counts.entry(&*d.name).or_default() += 1;
        }
    }
    let (name, _) = counts
        .iter()
        .filter(|(n, _)| !n.is_empty())
        .max_by_key(|(_, c)| **c)?;
    let none = Branch {
        types: 0,
        tag: TagTest::None,
        required: false,
        exact: false,
    };
    let mut passed = 0;
    let branches: Box<[Branch]> = list
        .iter()
        .map(|&c| match of(c) {
            // The same tag, or the type alone.
            Some(d) if *d.name == **name || d.name.is_empty() => {
                passed += 1;
                d.branches[0]
            }
            _ => none,
        })
        .collect();
    (passed >= 2).then(|| Dispatch {
        name: (*name).into(),
        branches,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::borrow::Cow;

    /// A tagged union gets a dispatch on its tag, each branch's test found
    /// through `$ref`s.
    #[test]
    fn dispatch_for_a_tagged_union() {
        let mut reg = crate::Registry::new();
        let root = reg
            .add(
                "file:///s.json",
                br##"{"oneOf":[{"type":"null"},
                    {"properties":{"kind":{"const":"a"}},"required":["kind"]},
                    {"$ref":"#/$defs/b"},
                    {"required":["x"]}],
                  "$defs":{"b":{"type":"object","properties":{"kind":{"$ref":"#/$defs/k"}}},
                           "k":{"enum":["b","c"]}}}"##,
            )
            .unwrap();
        let s = crate::Schema::compile(&reg, root).unwrap();
        let p = &s.program;
        assert_eq!(p.dispatch.len(), 1);
        let d = &p.dispatch[0];
        assert_eq!(&*d.name, "kind");
        let b = &d.branches;
        // `{"type":"null"}` is checked inline by its caller: no type test.
        assert_eq!(
            (b[0].types, b[0].tag, b[0].required),
            (0, TagTest::None, false)
        );
        assert!(matches!(b[1].tag, TagTest::Const(_)) && b[1].required && b[1].types == 0);
        assert!(matches!(b[2].tag, TagTest::Enum(_)) && !b[2].required && b[2].types == 4);
        assert_eq!(
            (b[3].types, b[3].tag, b[3].required),
            (0, TagTest::None, false)
        );
        // Nothing to rule out, or nothing the inline type check of a
        // `type`-only branch does not rule out already: no dispatch.
        for schema in [
            &br#"{"anyOf":[{"minimum":1},{"maximum":0}]}"#[..],
            br#"{"anyOf":[{"type":"integer"},{"type":"string"}]}"#,
        ] {
            let root = reg.add("file:///t.json", schema).unwrap();
            let t = crate::Schema::compile(&reg, root).unwrap();
            assert!(t.program.dispatch.is_empty());
        }
        // A typed branch that is more than its `type`: a dispatch.
        let root = reg
            .add(
                "file:///u.json",
                br#"{"anyOf":[{"type":"integer","minimum":1},{"type":"string"}]}"#,
            )
            .unwrap();
        let u = crate::Schema::compile(&reg, root).unwrap();
        assert_eq!(u.program.dispatch.len(), 1);
        assert_eq!(u.program.dispatch[0].branches[0].types, 64);
        assert_eq!(u.program.dispatch[0].branches[1].types, 0);
    }

    /// Each `if` whose condition tests a property by `const` or `enum`, or
    /// has a `type`, gets a dispatch of its own, its one branch; an `if`
    /// whose condition tests neither gets none.
    #[test]
    fn dispatch_for_an_if() {
        let mut reg = crate::Registry::new();
        let root = reg
            .add(
                "file:///i.json",
                br##"{"allOf":[
                    {"if":{"properties":{"type":{"const":"a"}}},"then":{"required":["x"]}},
                    {"if":{"type":"object","properties":{"type":{"$ref":"#/$defs/e"}},
                           "required":["type"]},
                     "else":{"required":["y"]}},
                    {"if":{"minProperties":2},"then":{"required":["z"]}},
                    {"if":{"type":"array","properties":{"type":{"const":"d"},"n":{}}},
                     "then":{"required":["w"]}}],
                  "$defs":{"e":{"enum":["b","c"]}}}"##,
            )
            .unwrap();
        let s = crate::Schema::compile(&reg, root).unwrap();
        let p = &s.program;
        assert_eq!(p.ifs.len(), 4);
        let by: Vec<u32> = p
            .ops
            .iter()
            .filter_map(|op| match op {
                Op::IfBy(_, d) => Some(*d),
                _ => None,
            })
            .collect();
        assert_eq!(by.len(), 3);
        let mut tests: Vec<Branch> = by
            .iter()
            .map(|&d| {
                let d = &p.dispatch[d as usize];
                assert_eq!((&*d.name, d.branches.len()), ("type", 1));
                d.branches[0]
            })
            .collect();
        tests.sort_by_key(|b| b.types);
        // The first two are exactly their tests (`Program::exact`); the
        // last tests a second property too.
        assert!(matches!(tests[0].tag, TagTest::Const(_)) && !tests[0].required && tests[0].exact);
        assert!(matches!(tests[1].tag, TagTest::Enum(_)) && tests[1].required && tests[1].exact);
        assert!(matches!(tests[2].tag, TagTest::Const(_)) && !tests[2].required && !tests[2].exact);
        assert_eq!((tests[0].types, tests[1].types, tests[2].types), (0, 4, 8));
    }

    /// An `allOf` of `if`s on one tag gets a dispatch that passes over the
    /// entries that are an `if` alone without `else` on that tag; every
    /// other entry is always evaluated. One such entry is not enough.
    #[test]
    fn dispatch_for_an_all_of_of_ifs() {
        let mut reg = crate::Registry::new();
        let root = reg
            .add(
                "file:///a.json",
                br##"{"allOf":[
                    {"if":{"properties":{"type":{"const":"a"}}},"then":{"required":["x"]}},
                    {"if":{"properties":{"type":{"const":"b"}}},"then":{"required":["y"]}},
                    {"if":{"properties":{"type":{"const":"c"}}},"else":{"required":["z"]}},
                    {"if":{"properties":{"kind":{"const":"d"}}},"then":{"required":["w"]}},
                    {"if":{"properties":{"type":{"const":"e"}}},"then":{"required":["v"]},
                     "title":"t","minProperties":1},
                    {"required":["type"]}],
                  "$defs":{"one":{"allOf":[
                    {"if":{"properties":{"type":{"const":"a"}}},"then":{"required":["x"]}},
                    {"required":["type"]}]}}}"##,
            )
            .unwrap();
        let s = crate::Schema::compile(&reg, root).unwrap();
        let p = &s.program;
        let by: Vec<u32> = p
            .ops
            .iter()
            .filter_map(|op| match op {
                Op::AllOfBy(_, _, d) => Some(*d),
                _ => None,
            })
            .collect();
        assert_eq!(by.len(), 1);
        let d = &p.dispatch[by[0] as usize];
        assert_eq!((&*d.name, d.branches.len()), ("type", 6));
        let passed: Vec<bool> = d
            .branches
            .iter()
            .map(|b| matches!(b.tag, TagTest::Const(_)))
            .collect();
        assert_eq!(passed, [true, true, false, false, false, false]);
    }

    /// A schema's compile compiles each distinct pattern source once,
    /// written as `pattern` or as a `patternProperties` key, in a 2020-12
    /// schema and in a draft 7 resource it refers to: counted (es-regex's
    /// compiles on this thread, `ecma::COMPILES`), not timed. `pats` holds each source once, every op that writes it names
    /// that entry, and each is matched where it is used.
    #[test]
    fn each_distinct_pattern_compiled_once() {
        let mut reg = crate::Registry::new();
        // `^a` four times, `b$` three times (once in a draft 7 resource),
        // `[0-9]{3}` once: eight occurrences of three sources.
        let root = reg
            .add(
                "file:///p.json",
                br##"{"$defs":{
                    "a":{"type":"string","pattern":"^a"},
                    "c":{"patternProperties":{"^a":{"pattern":"b$"},"b$":{"pattern":"^a"}}},
                    "d":{"$id":"d.json","$schema":"http://json-schema.org/draft-07/schema#",
                         "pattern":"b$"}},
                  "allOf":[{"$ref":"#/$defs/c"},{"$ref":"d.json"}],
                  "properties":{"x":{"$ref":"#/$defs/a"},"y":{"pattern":"[0-9]{3}"},
                                "z":{"pattern":"^a","minLength":2}}}"##,
            )
            .unwrap();
        let compiles = || ecma::COMPILES.with(|n| n.get());
        let before = compiles();
        let s = crate::Schema::compile(&reg, root).unwrap();
        assert_eq!(compiles() - before, 3);
        let p = &s.program;
        let mut sources: Vec<&str> = p.pats.iter().map(|(src, _)| src.as_str()).collect();
        sources.sort_unstable();
        assert_eq!(sources, ["[0-9]{3}", "^a", "b$"]);
        let mut uses: Vec<&str> = p
            .strs
            .iter()
            .filter_map(|s| s.pattern)
            .chain(
                p.objs
                    .iter()
                    .flat_map(|o| o.patterns.iter().map(|&(i, _)| i)),
            )
            .map(|i| p.pats[i as usize].0.as_str())
            .collect();
        uses.sort_unstable();
        assert_eq!(uses, ["[0-9]{3}", "^a", "^a", "^a", "^a", "b$", "b$", "b$"]);
        for (text, valid, failed) in [
            (r#"{"x":"ab","y":"123","z":"ab"}"#, true, ""),
            (r#"{"ab":"ab"}"#, true, ""),
            (r#"{"ab":"xb"}"#, false, "^a"),
            (r#"{"ab":"ax"}"#, false, "b$"),
            (r#"{"y":"12"}"#, false, "[0-9]{3}"),
            (r#"{"z":"ba"}"#, false, "^a"),
            (r#""xb""#, true, ""),
            (r#""ba""#, false, "b$"),
        ] {
            let doc = crate::registry::parse(text.as_bytes()).unwrap();
            assert_eq!(s.is_valid(doc.root()), valid, "{text}");
            let out = s.validate(doc.root());
            let messages: Vec<String> = out.errors.iter().map(|e| e.message()).collect();
            let expected = if valid {
                vec![]
            } else {
                vec![format!("does not match the pattern {failed:?}")]
            };
            assert_eq!(messages, expected, "{text}");
        }
    }

    /// Every name is found, by its head or in full, and nothing else, in
    /// short lists (searched in order) and long ones (hashed).
    /// Names of up to 16 bytes are equal exactly when their heads are:
    /// every name of up to nine bytes over three letters, NUL among them.
    #[test]
    fn short_heads_are_exact() {
        let mut names = vec![String::new()];
        let mut last = vec![String::new()];
        for _ in 0..9 {
            last = last
                .iter()
                .flat_map(|s| ['a', 'b', '\0'].map(|c| format!("{s}{c}")))
                .collect();
            names.extend(last.iter().cloned());
        }
        let heads: std::collections::HashSet<(usize, u64, u64)> = names
            .iter()
            .map(|n| {
                let k = KeyHead::of(n);
                (k.len, k.head, k.tail)
            })
            .collect();
        assert_eq!(heads.len(), names.len());
    }

    /// Names that share all but one byte still spread over the table: the
    /// mean probes to find a name stay below 2 and the worst below 12.
    #[test]
    fn lookup_probes_stay_short() {
        let sets: Vec<Vec<String>> = vec![
            (0..100).map(|i| format!("prop{i}")).collect(),
            (0..20).map(|i| format!("item{i}")).collect(),
            (0..100).map(|i| format!("p{i}")).collect(),
            (0..200).map(|i| format!("{i}")).collect(),
            (0..100).map(|i| format!("property_{i}")).collect(),
            (0..60).map(|i| format!("x-ms-param-{i}")).collect(),
            (0..80)
                .map(|i| format!("a_very_long_property_name_{i}"))
                .collect(),
            (b'a'..=b'z').map(|c| (c as char).to_string()).collect(),
        ];
        for names in &sets {
            let ix = Lookup::build(names);
            assert!(!ix.table.is_empty());
            let (mut total, mut worst) = (0usize, 0usize);
            for (i, n) in names.iter().enumerate() {
                let mut h = ix.slot(&KeyHead::of(n));
                let mut probes = 1;
                while ix.table[h] as usize != i + 1 {
                    h = (h + 1) & ix.mask;
                    probes += 1;
                }
                total += probes;
                worst = worst.max(probes);
            }
            let mean = total as f64 / names.len() as f64;
            assert!(
                mean < 2.0 && worst < 12,
                "{}: mean {mean}, worst {worst}",
                names[0]
            );
        }
    }

    #[test]
    fn lookup_finds_every_name_and_no_other() {
        let mut names: Vec<String> = (0..200)
            .map(|i| format!("{}{i}", "k".repeat(i % 19)))
            .collect();
        // Equal heads, a different middle.
        names.push("aaaaaaaaXbbbbbbbbb".into());
        names.push("aaaaaaaaYbbbbbbbbb".into());
        names.push("".into());
        names.push("\u{e9}t\u{e9}".into());
        let misses = [
            "k",
            "kk200",
            "x0",
            "k0 ",
            "aaaaaaaaZbbbbbbbbb",
            "aaaaaaaabbbbbbbbb",
            "\u{e9}t",
        ];
        for list in [&names[..], &names[..3], &names[200..]] {
            let ix = Lookup::build(list);
            assert_eq!(ix.table.is_empty(), list.len() <= LINEAR_MAX);
            let plain = Plain::build(&ix, list, |i| i as u32, NONE);
            for (i, n) in list.iter().enumerate() {
                assert_eq!(ix.find(list, n), Some(i), "{n}");
                assert_eq!(ix.find_quick(list, n), Some(i), "{n}");
                assert_eq!(plain.member(list, n), (Some(i), i as u32), "{n}");
            }
            for miss in misses {
                assert_eq!(ix.find(list, miss), None, "{miss}");
                assert_eq!(ix.find_quick(list, miss), None, "{miss}");
                assert_eq!(plain.member(list, miss), (None, NONE), "{miss}");
            }
        }
    }

    /// The tables of subschemas of assertions alone ([`ONE_SCALAR`]): by
    /// `ValueType` (missing, null, boolean, number, string, array, object).
    #[test]
    fn scalar_tables() {
        let mut reg = crate::Registry::new();
        let root = reg
            .add(
                "file:///s.json",
                br##"{"properties":{
                        "int":{"type":"integer","minimum":0},
                        "whole":{"type":"integer","enum":[1,2]},
                        "intn":{"type":["integer","null"],"maxLength":3},
                        "num":{"type":"number","maximum":9},
                        "en":{"enum":["a",1]},
                        "two":{"type":"string","minLength":1,"enum":["a"]},
                        "str":{"type":"string","minLength":1},
                        "lone":{"type":["string","array"],"maxItems":2}}}"##,
            )
            .unwrap();
        let s = crate::Schema::compile(&reg, root).unwrap();
        let p = &s.program;
        let o = &p.objs[0];
        let sub = |name: &str| &p.subs[o.props[o.find(name).unwrap()] as usize];
        let table = |name: &str| {
            let s = sub(name);
            assert_eq!(s.kind, Kind::Scalar, "{name}");
            s.is_one_scalar().then_some(s.one)
        };
        let (h, f) = (ONE_HOLDS, ONE_FAILS);
        let op = |name: &str, at: u8| p.window(sub(name))[usize::from(at & !WHOLE_FIRST)];
        // `integer` with `minimum`: a whole number, then the number op.
        let t = table("int").unwrap();
        assert_eq!(t, [f, f, f, t[3], f, f, f]);
        assert!(t[3] & WHOLE_FIRST != 0 && matches!(op("int", t[3]), Op::Number(..)));
        // `integer` with `enum`, in the ops for any instance.
        let t = table("whole").unwrap();
        assert_eq!(t, [f, f, f, t[3], f, f, f]);
        assert!(t[3] & WHOLE_FIRST != 0 && matches!(op("whole", t[3]), Op::Enum(_)));
        // A string's keyword under `integer` and `null`: never run.
        assert_eq!(table("intn").unwrap(), [f, h, f, ONE_WHOLE, f, f, f]);
        let t = table("num").unwrap();
        assert_eq!(t, [f, f, f, t[3], f, f, f]);
        assert!(t[3] < WHOLE_FIRST && matches!(op("num", t[3]), Op::Number(..)));
        // No `type`: the `enum` for every instance, the missing one too.
        let t = table("en").unwrap();
        assert!(t.iter().all(|&at| at == t[0]) && matches!(op("en", t[0]), Op::Enum(_)));
        // Two ops for a string: no table.
        assert_eq!(table("two"), None);
        assert!(table("str").is_some() && sub("str").lone_string());
        let t = table("lone").unwrap();
        assert_eq!(t, [f, f, f, f, h, t[5], f]);
        assert!(matches!(op("lone", t[5]), Op::MaxItems(2)));
    }

    /// What each member is checked against, and which passes are plain.
    #[test]
    fn member_codes() {
        let mut reg = crate::Registry::new();
        let root = reg
            .add(
                "file:///m.json",
                br##"{"properties":{
                        "str":{"type":"string"},
                        "int":{"type":["integer","null"]},
                        "any":{"title":"t"},
                        "yes":true,
                        "no":false,
                        "len":{"type":"string","minLength":1},
                        "obj":{"type":"object","required":["x"]},
                        "rstr":{"$ref":"#/$defs/str"},
                        "rlen":{"$ref":"#/$defs/len"},
                        "robj":{"$ref":"#/$defs/obj"},
                        "rr":{"$ref":"#/$defs/r"}},
                     "required":["str","other"],
                     "additionalProperties":{"type":"array"},
                     "$defs":{"str":{"type":"string"},
                              "len":{"type":"string","minLength":1},
                              "obj":{"type":"object","required":["x"]},
                              "r":{"$ref":"#/$defs/obj"}}}"##,
            )
            .unwrap();
        let s = crate::Schema::compile(&reg, root).unwrap();
        let p = &s.program;
        let oi = p.objs.iter().position(|o| o.names.len() == 12).unwrap();
        let (o, pl) = (&p.objs[oi], &p.plains[oi]);
        let to = |name: &str| pl.member(&o.names, name).1;
        let id = |name: &str| o.props[o.find(name).unwrap()];
        let target = |name: &str| match p.ops[p.subs[id(name) as usize].start as usize] {
            Op::Ref(t) => t,
            _ => panic!("{name} is no `$ref` alone"),
        };
        let bit = |t: ValueType| 1 << t as u32;
        let string = LEAVES | bit(ValueType::String);
        let array = LEAVES | bit(ValueType::Array);
        assert_eq!(to("str"), string);
        assert_eq!(to("int"), LEAVES | WHOLE | bit(ValueType::Null));
        assert_eq!((to("any"), to("yes")), (NONE, NONE));
        assert_eq!(to("no"), id("no"));
        assert_eq!(to("len"), id("len") | ASSERTS);
        assert_eq!(to("obj"), id("obj"));
        assert_eq!(to("rstr"), string);
        assert_eq!(to("rlen"), target("rlen") | HOP | ASSERTS);
        assert_eq!(to("robj"), target("robj") | HOP);
        // Two `$ref`s: followed as they are evaluated.
        assert_eq!(to("rr"), id("rr"));
        // A name of `required` alone, and no name of the object's.
        assert_eq!((to("other"), to("none")), (array, array));
        assert_eq!(pl.member(&o.names, "none").0, None);
        assert_eq!(o.plain(), PLAIN_VERDICT | PLAIN_REPORT);

        let plain = |schema: &str| {
            let mut reg = crate::Registry::new();
            let root = reg.add("file:///p.json", schema.as_bytes()).unwrap();
            let s = crate::Schema::compile(&reg, root).unwrap();
            assert_eq!(s.program.objs.len(), 1, "{schema}");
            let (o, pl) = (&s.program.objs[0], &s.program.plains[0]);
            (o.plain(), pl.rest, pl.member(&o.names, "a").1)
        };
        let both = PLAIN_VERDICT | PLAIN_REPORT;
        for (schema, expected) in [
            (
                r#"{"properties":{"a":{"type":"string"}}}"#,
                (both, NONE, string),
            ),
            (r#"{"required":["a"]}"#, (both, NONE, NONE)),
            (
                r#"{"properties":{"a":{"type":"string"}},"patternProperties":{"b":{}}}"#,
                (both, PATTERNS, PATTERNS),
            ),
            (
                r#"{"required":["a"],"patternProperties":{"b":{}}}"#,
                (PLAIN_REPORT, PATTERNS, PATTERNS),
            ),
            (
                r#"{"properties":{"a":{"type":"string"}},"propertyNames":{"minLength":1}}"#,
                (0, NONE, string),
            ),
            (r#"{"dependentRequired":{"a":["b"]}}"#, (0, NONE, NONE)),
            (
                r#"{"dependentSchemas":{"a":{"minProperties":2}}}"#,
                (0, NONE, NONE),
            ),
        ] {
            assert_eq!(plain(schema), expected, "{schema}");
        }
        // Over 64 names: plain only where no pass reads which were seen.
        let names: Vec<String> = (0..65).map(|i| format!("\"n{i}\"")).collect();
        let required = format!("{{\"required\":[{}]}}", names.join(","));
        assert_eq!(plain(&required).0, 0);
        let props: Vec<String> = names
            .iter()
            .map(|n| format!("{n}:{{\"type\":\"null\"}}"))
            .collect();
        let props = format!("{{\"properties\":{{{}}}}}", props.join(","));
        assert_eq!(plain(&props).0, both);
    }

    #[test]
    fn shortest_spellings() {
        assert_eq!(shortest(0.1), Some((1, -1)));
        assert_eq!(shortest(19.99), Some((1999, -2)));
        assert_eq!(shortest(2.5e-7), Some((25, -8)));
        assert_eq!(shortest(1e300), Some((1, 300)));
        assert_eq!(shortest(-0.07), Some((7, -2)));
    }

    /// [`Ints::of`] gives exactly the integers of `i32`'s range that the spec's
    /// bounds hold, for bounds of every form, exclusive or not; and none
    /// with `multipleOf`.
    #[test]
    fn ints_are_the_integers_the_spec_holds() {
        use core::cmp::Ordering::{Greater, Less};
        let lit = |s: &'static str| Num::Lit(s.parse().unwrap(), Cow::Borrowed(s));
        let bounds = || {
            [
                None,
                Some(Num::Int(0)),
                Some(Num::Int(-1)),
                Some(Num::Int(3)),
                Some(Num::Int(i128::from(i32::MAX))),
                Some(Num::Int(i128::from(i32::MAX) + 1)),
                Some(Num::Int(i128::from(i32::MIN))),
                Some(Num::Int(i128::from(i32::MIN) - 1)),
                Some(Num::Int(1 << 100)),
                Some(Num::Int(-(1 << 100))),
                Some(Num::Float(2.0)),
                Some(Num::Float(2.5)),
                Some(Num::Float(-2.5)),
                Some(Num::Float(1e10)),
                Some(lit("0.5")),
                Some(lit("-0.0")),
                Some(lit("2147483647.5")),
                Some(lit("-2147483648.5")),
                Some(lit("2.0000000000000000000001")),
                Some(lit("1.9999999999999999999999")),
                Some(lit("1e400")),
                Some(lit("-1e400")),
                Some(lit("1e-400")),
            ]
        };
        let xs: Vec<i64> = [
            i64::MIN,
            -(1 << 40),
            i64::from(i32::MIN) - 1,
            i64::from(i32::MIN),
            -3,
            -2,
            -1,
            0,
            1,
            2,
            3,
            4,
            i64::from(i32::MAX),
            i64::from(i32::MAX) + 1,
            1 << 40,
            i64::MAX,
        ]
        .into();
        let mut checked = 0;
        for (a, b) in bounds().into_iter().zip(bounds().into_iter().rev()) {
            for (c, d) in bounds().into_iter().zip(bounds().into_iter().skip(3)) {
                let spec = NumSpec {
                    min: a.clone(),
                    exmin: c.clone(),
                    max: b.clone(),
                    exmax: d.clone(),
                    mult: None,
                };
                let r = Ints::of(&spec);
                for &x in &xs {
                    let n = Num::Int(i128::from(x));
                    let holds = spec.min.as_ref().is_none_or(|b| num::cmp(&n, b) != Less)
                        && spec
                            .exmin
                            .as_ref()
                            .is_none_or(|b| num::cmp(&n, b) == Greater)
                        && spec.max.as_ref().is_none_or(|b| num::cmp(&n, b) != Greater)
                        && spec.exmax.as_ref().is_none_or(|b| num::cmp(&n, b) == Less);
                    let inside = i64::from(r.lo) <= x && x <= i64::from(r.hi);
                    // Inside holds; in `i32`'s range, holding is inside.
                    assert!(
                        !inside || holds,
                        "{x} inside {r:?} but fails {a:?} {c:?} {b:?} {d:?}"
                    );
                    if i32::try_from(x).is_ok() {
                        assert_eq!(inside, holds, "{x} {r:?} {a:?} {c:?} {b:?} {d:?}");
                    }
                    checked += 1;
                }
            }
        }
        assert!(checked > 5000);
        // `multipleOf` takes the range away.
        let spec = NumSpec {
            min: None,
            exmin: None,
            max: None,
            exmax: None,
            mult: Some((Mult::of(&Num::Int(2)), Num::Int(2))),
        };
        assert_eq!(Ints::of(&spec), Ints::NONE);
    }

    /// The prepared divisor decides as `num::is_multiple_of` does, on
    /// every pair of a grid of divisors and numbers, a float without its
    /// literal taken as its shortest spelling (some of those built here
    /// have more digits than such a float has; both paths agree on them
    /// all the same).
    #[test]
    fn mult_agrees_with_the_exact_path() {
        let lit = |s: &'static str| Num::Lit(s.parse().unwrap(), Cow::Borrowed(s));
        let divisors = [
            Num::Int(1),
            Num::Int(2),
            Num::Int(3),
            Num::Int(7),
            Num::Int(1 << 100),
            lit("2.0"),
            lit("0.5"),
            lit("0.1"),
            lit("0.3"),
            lit("2.5"),
            lit("7.5"),
            lit("0.01"),
            lit("1e-5"),
            lit("1e-300"),
            lit("1e300"),
            lit("3e38"),
            lit("1e400"),
            lit("1e23"),
            lit("0.1000000000000000000001"),
        ];
        let texts = [
            "-0.0",
            "0.3",
            "0.6000000000000001",
            "0.9",
            "19.99",
            "19.991",
            "-0.07",
            "7.5",
            "1e-3",
            "1e-300",
            "5e-324",
            "1e30",
            "2e38",
            "1.7014118346046923e38",
            "3.4e38",
            "1e39",
            "7e45",
            "1e300",
            "1.5e300",
            "-1e300",
            "1.7976931348623157e308",
            "1e23",
            "1e41",
            "14.0",
            "9007199254740993.0",
            "1e-400",
            "0.1000000000000000000001",
        ];
        let mut numbers = vec![
            Num::Int(0),
            Num::Int(1),
            Num::Int(-6),
            Num::Int(9),
            Num::Int(i128::from(i64::MAX)),
            Num::Int(i128::from(u64::MAX)),
            Num::Int(i128::MAX),
            Num::Int(i128::MIN + 1),
            lit("3e400"),
            lit("123456789012345678901234567890123456789012345"),
        ];
        for t in texts {
            numbers.push(Num::Float(t.parse().unwrap()));
            numbers.push(lit(t));
        }
        for d in &divisors {
            let m = Mult::of(d);
            for n in &numbers {
                assert_eq!(
                    m.holds(n, d),
                    num::is_multiple_of(n, d),
                    "{n:?} multipleOf {d:?}"
                );
            }
        }
    }
    /// A seeded generator of JSON number literals, weighted to the cases
    /// where an f64 cannot tell numbers apart.
    use crate::num::Decimal;

    struct Lits(u64);

    impl Lits {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
        fn below(&mut self, n: u64) -> u64 {
            self.next() % n
        }
        fn digits(&mut self, n: u64) -> String {
            let mut s = String::new();
            for i in 0..n {
                let lo = u64::from(i == 0);
                s.push(char::from(b'0' + (lo + self.below(10 - lo)) as u8));
            }
            s
        }
        /// A literal with `sig` significant digits and a decimal exponent
        /// near `exp`.
        fn decimal(&mut self, sig: u64, exp: i64) -> String {
            let d = self.digits(sig.max(1));
            let neg = if self.below(4) == 0 { "-" } else { "" };
            match self.below(3) {
                0 => format!("{neg}{}.{}0e{}", &d[..1], &d[1..], exp),
                1 => format!("{neg}{d}e{exp}"),
                _ => format!(
                    "{neg}{}.{}E+{}",
                    &d[..1],
                    if d.len() > 1 { &d[1..] } else { "0" },
                    exp.max(0)
                ),
            }
        }
        fn literal(&mut self) -> String {
            match self.below(10) {
                9 => {
                    // Exponents past i64 and at its limits.
                    const E: [&str; 8] = [
                        "400",
                        "10000000000000000000",
                        "9223372036854775807",
                        "9223372036854775808",
                        "1152921504606846976",
                        "1152921504606846977",
                        "2147483648",
                        "99999999999999999999",
                    ];
                    let sign = if self.below(2) == 0 { "-" } else { "" };
                    let e = E[self.below(8) as usize];
                    format!("{}e{sign}{e}", 1 + self.below(9))
                }
                0 => {
                    let n = 1 + self.below(25);
                    self.digits(n)
                }
                1 => {
                    let (s, e) = (1 + self.below(25), self.below(50) as i64 - 25);
                    self.decimal(s, e)
                }
                2 => {
                    let (s, e) = (1 + self.below(20), 290 + self.below(40) as i64);
                    let e = if self.below(2) == 0 { e } else { -e - 20 };
                    self.decimal(s, e)
                }
                3 => {
                    // A short decimal with digits past f64's precision.
                    let (s, e) = (1 + self.below(15), self.below(20) as i64 - 10);
                    let d = self.digits(s);
                    let tail = if self.below(2) == 0 {
                        "00000000000000000001"
                    } else {
                        "99999999999999999999"
                    };
                    format!("{}.{}{tail}e{e}", &d[..1], &d[1..])
                }
                4 => {
                    // A random f64's shortest spelling (16 or 17 digits often).
                    let f = f64::from_bits(self.next() >> 2);
                    if f.is_finite() {
                        format!("{f:e}")
                    } else {
                        "1e308".into()
                    }
                }
                5 => [
                    "0",
                    "-0",
                    "0.0",
                    "0e5",
                    "-0.000e-3",
                    "1e-400",
                    "-1e-400",
                    "5e-324",
                    "2.4703282292062328e-324",
                ][self.below(9) as usize]
                    .into(),
                6 => {
                    // Integers past 2^53 written as floats.
                    let n = 16 + self.below(10);
                    format!("{}.0", self.digits(n))
                }
                7 => {
                    let k = self.below(40) as i64 - 20;
                    format!("{}e{k}", 1 + self.below(9))
                }
                _ => {
                    let (s, e) = (1 + self.below(17), self.below(30) as i64 - 15);
                    self.decimal(s, e)
                }
            }
        }
    }

    fn num_of<'d>(doc: &'d smalti_json::Document) -> Num<'d> {
        Num::of(doc.root()).unwrap()
    }

    /// Every decision is exact on a document parsed with smalti-json's
    /// defaults, where a float of at most 15 significant digits keeps no
    /// literal, as it is on one parsed with every literal kept
    /// (`keep_number_text`): both are checked against the literals' exact
    /// decimals, for integers, order and equality against bounds as either
    /// parse holds them, and `multipleOf` by divisors parsed either way.
    #[test]
    fn decisions_are_exact_with_and_without_literals() {
        for seed in [0x9e37_79b9_7f4a_7c15, 0xd1b5_4a32_d192_ed03] {
            decisions_are_exact_from(seed);
        }
    }

    fn decisions_are_exact_from(seed: u64) {
        let mut g = Lits(seed);
        let texts: Vec<String> = (0..2500).map(|_| g.literal()).collect();
        let exact = crate::registry::parse_options().keep_number_text(true);
        let plain = crate::registry::parse_options();
        let parse = |t: &str, o: &smalti_json::ParseOptions| {
            smalti_json::parse_with(t.as_bytes(), o).unwrap()
        };
        let bounds: Vec<&String> = texts.iter().step_by(37).collect();
        let divisors = [
            "1",
            "2",
            "3",
            "7",
            "0.5",
            "0.1",
            "0.01",
            "0.3",
            "2.5",
            "1e-5",
            "1e-300",
            "1e300",
            "0.1000000000000000000001",
            "1e23",
            "123456789",
            "0.007",
        ];
        // How the default parse gave the instances: both forms are reached.
        let (mut floats, mut lits, mut checked) = (0u64, 0u64, 0u64);
        for t in &texts {
            let (dl, df) = (parse(t, &exact), parse(t, &plain));
            let (lit, dflt) = (num_of(&dl), num_of(&df));
            match dflt {
                // smalti-json keeps every other float's literal.
                Num::Float(f) => {
                    assert!(num::short_literal(t, f), "{t}: no literal kept");
                    floats += 1
                }
                Num::Lit(..) => lits += 1,
                Num::Int(_) => {}
            }
            let dx = Decimal::parse(t).unwrap();
            // Integers.
            assert_eq!(lit.is_integer(), dx.is_integer(), "is_integer {t}");
            assert_eq!(
                dflt.is_integer(),
                dx.is_integer(),
                "is_integer {t}, default"
            );
            // Order and equality against bounds as either parse holds them:
            // a sample, and bounds whose f64 ties the instance's (its own
            // literal, its float's shortest spelling and integral value).
            let f: f64 = t.parse().unwrap();
            let mut own: Vec<String> = vec![t.clone()];
            if f.is_finite() {
                own.push(format!("{f:e}"));
                if f.fract() == 0.0 && f.abs() < 1e30 {
                    own.push(format!("{f:.0}"));
                }
            }
            for b in bounds.iter().copied().chain(own.iter()) {
                let want = dx.cmp(&Decimal::parse(b).unwrap());
                for o in [&exact, &plain] {
                    let db = parse(b, o);
                    let bn = num_of(&db);
                    assert_eq!(num::cmp(&lit, &bn), want, "{t} vs {b}");
                    assert_eq!(num::cmp(&dflt, &bn), want, "{t} vs {b}, default");
                    checked += 2;
                }
            }
            // multipleOf.
            for d in divisors {
                let want = dx.is_multiple_of(&Decimal::parse(d).unwrap());
                for o in [&exact, &plain] {
                    let dd = parse(d, o);
                    let dn = num_of(&dd);
                    let m = Mult::of(&dn);
                    assert_eq!(m.holds(&lit, &dn), want, "{t} multipleOf {d}");
                    assert_eq!(m.holds(&dflt, &dn), want, "{t} multipleOf {d}, default");
                    checked += 2;
                }
            }
        }
        assert!(
            floats > 500 && lits > 500 && checked > 100_000,
            "{floats} floats, {lits} literals, {checked} decisions"
        );
    }

    /// A literal of at most 15 significant digits whose f64 is normal is
    /// its f64's shortest spelling, and `literal_is_integer` agrees with
    /// the exact decimal.
    #[test]
    fn short_literals_are_their_shortest_spelling() {
        let mut g = Lits(0x2545_f491_4f6c_dd1d);
        let mut short = 0;
        for _ in 0..20_000 {
            let t = g.literal();
            let f: f64 = t.parse().unwrap();
            let d = Decimal::parse(&t).unwrap();
            assert_eq!(num::literal_is_integer(&t), d.is_integer(), "{t}");
            if num::short_literal(&t, f) {
                short += 1;
                let s = Decimal::parse(&format!("{f:e}")).unwrap();
                assert_eq!(s, d, "{t}: shortest {f:e}");
            }
        }
        assert!(short > 5_000, "{short}");
    }
}

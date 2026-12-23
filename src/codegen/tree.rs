//! The tree: what generated code says, decided and not yet written
//! (`CODEGEN.md`, "Deciding and printing"; Decision 2026-12-18, "the
//! generator is kept provable").
//!
//! `decide.rs` makes it from the lowered program and `plan.rs` shares and
//! lays out its functions: every decision is theirs. `print.rs` writes it as
//! Rust and decides nothing. No decision reads printed text: what depends on
//! how long a function is printed reads `trace.rs`, which works that out
//! from the node.
//!
//! - **A name is an id** ([`Name`]) until it is printed, so nothing a schema
//!   holds can be taken for one.
//! - **Meaning and choices are apart.** A field whose doc starts with
//!   *Choice* changes how the code runs and never what it answers (a chain
//!   of comparisons or a switch, an early test, what is deferred, where
//!   a function is written), and its doc says why. Whoever proves a node
//!   reads the others alone.
//! - **Two nodes that differ never print alike**, so that equal nodes are
//!   equal code: what prints nothing (`true`, a count of at least 0) is not
//!   in the tree, and `number` with `integer` is `number`. Sharing rests on
//!   it, and a test pins it (`trace.rs`).
//!
//! The kinds are [`Use`] (a subschema used on a value), [`Node`] (one
//! keyword's statement about a value) and [`Code`] (a function). A value's
//! *answer* is whether a node holds of it; a function that checks the depth
//! may hand over instead, and then the runtime answers for the instance.

use crate::num::Num;

/// What the module names: its functions, its constants and its parts.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Name {
    /// Subschema `t`'s function, `f<t>`; with a caller's record, `f<t>_a`.
    Sub(u32, bool),
    /// The body of such a function that keeps a record of its own,
    /// `..._own`.
    Own(u32, bool),
    /// An object's member function, `m<k>`.
    Member(u32),
    /// A number, `N<k>` ([`Module::numbers`]).
    Number(u32),
    /// The number keywords of one subschema over any number, `n<k>`
    /// ([`Exact`]).
    Exact(u32),
    /// A switch over names, `s<k>` ([`Switch`]).
    Switch(u32),
    /// A hashed table of names, `T<k>` ([`Table`]), which the table form
    /// walks with.
    Table(u32),
    /// An object's members in the table form, `M<k>` ([`Walked`]).
    Walked(u32),
    /// A part of the module, `p<k>`.
    Part(u32),
    /// The function itself, while `plan.rs` compares functions; never
    /// printed.
    This,
}

/// A subschema used on a value.
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Use {
    /// It always holds, or never does.
    Const(bool),
    /// It holds of a value of one of these types (`schema::types`).
    Test(u8),
    /// It holds where its function does.
    Call(Call),
}

/// A call of a subschema's function.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Call {
    /// The function.
    pub f: Name,
    /// For a function that takes the depth: how much deeper than its caller
    /// it is entered, as the terms the caller adds (one for an `if` left
    /// out, one for the `$ref`s alone followed).
    pub deeper: Option<Vec<u32>>,
    /// It writes what it evaluates into the record at hand.
    pub record: bool,
}

/// One statement about a value: a function fails at the first of its nodes
/// that does not hold.
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Node {
    /// The subschema holds.
    Holds(Use),
    /// The subschema does not hold.
    Not(Use),
    /// The value equals a constant, or one of several.
    Equal(Equal),
    /// The number is within the bounds and a multiple of the divisor.
    Number(Number),
    /// The string's length is within the bounds and the pattern matches it.
    Text(Text),
    /// The array or object has at most, or at least, so many entries.
    Count(Rel, u64),
    /// No two items are equal.
    Unique,
    /// All, some or exactly one of the entries hold, one that is ruled out
    /// counting as failed (among all: as held).
    Of(Of),
    /// The branch the condition picks holds.
    If(Box<If>),
    /// The array's items hold by position, and enough of them, not too
    /// many, hold of `contains`.
    Elements(Box<Elements>),
    /// The object's members hold by name, and the names it must have are
    /// there.
    Members(Box<Members>),
    /// As [`Node::Members`], for an object its members and `required` alone
    /// decide, from a static the support module walks.
    Walk(Walk),
    /// The subschema holds of every item, or member, the record has not
    /// marked; then all are marked.
    Unevaluated(Entries, Use),
    /// The nodes for the value's type hold.
    ByType(ByType),
}

/// What an array or an object holds.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Entries {
    /// An array's items.
    Items,
    /// An object's members.
    Members,
}

/// A comparison.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Rel {
    /// At most.
    Le,
    /// Less than.
    Lt,
    /// At least.
    Ge,
    /// More than.
    Gt,
}

/// `const` or `enum`.
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Equal {
    /// `null`.
    Null,
    /// A boolean.
    Bool(bool),
    /// A string.
    Str(String),
    /// A number ([`Module::numbers`]) that is this `i64`, which another
    /// `i64` is compared with first.
    Int(i64, u32),
    /// Any other number ([`Module::numbers`]).
    Number(u32),
    /// An array or object ([`Module::constants`]).
    Json(u32),
    /// One of several.
    OneOf(Box<OneOf>),
}

/// The values of an `enum`, by type.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct OneOf {
    /// The strings.
    pub strings: Names,
    /// The numbers ([`Module::numbers`]).
    pub numbers: Vec<u32>,
    /// *Choice:* the numbers again, where each is an `i64`, which another
    /// `i64` is compared with alone (equal as numbers is equal as `i64`s).
    pub ints: Option<Vec<i64>>,
    /// The rest ([`Module::constants`]).
    pub others: Vec<u32>,
}

/// Names, each with its place in the list: a member's slot.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Names {
    /// The names.
    pub names: Vec<String>,
    /// *Choice:* found by this switch ([`Switch`], of the same names in the
    /// same order), not one after another, so that of many names few are
    /// compared. The place is the same: a name stands in the switch under
    /// its own length and its own byte.
    pub switch: Option<u32>,
}

/// The number keywords of one subschema.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Number {
    /// What they ask of any number ([`Exact`]).
    pub exact: u32,
    /// *Choice:* what they ask of an `i64`, which is decided without the
    /// function (bounds and divisors that are `i64`s themselves compare and
    /// divide exactly; a range is the lowering's).
    pub ints: Ints,
}

/// The number keywords of one subschema asked of an `i64`.
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Ints {
    /// These tests decide it.
    Tests(Vec<IntTest>),
    /// One in this range holds; any other is asked of the function.
    Range(i32, i32),
    /// It is asked of the function.
    Exact,
}

/// A test of an `i64`.
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum IntTest {
    /// Every `i64` holds, or none does (a bound at `i64`'s limit).
    Const(bool),
    /// It compares so with this bound.
    Bound(Rel, i64),
    /// It is a multiple of this divisor, which is positive.
    Multiple(i64),
}

/// The string keywords of one subschema.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Text {
    /// The fewest code points, not zero.
    pub min: Option<u64>,
    /// The most code points.
    pub max: Option<u64>,
    /// The pattern ([`Module::patterns`]).
    pub pattern: Option<u32>,
}

/// `allOf`, `anyOf` or `oneOf`, its entries by a dispatch where it has one.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Of {
    /// How many entries hold.
    pub many: Many,
    /// The member whose value is read as the tag, if the value is an
    /// object.
    pub tag: Option<String>,
    /// The entries.
    pub entries: Vec<Entry>,
}

/// How many entries of an [`Of`] hold.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Many {
    /// Every one.
    All,
    /// One at least; every one that holds and writes a record adds its own.
    Any,
    /// One alone, whose record is added.
    One,
}

/// An entry of an [`Of`].
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Entry {
    /// What decides it without the subschema.
    pub out: Out,
    /// The subschema.
    pub holds: Use,
}

/// What rules a subschema out before it is evaluated (nothing, where both
/// fields are empty): the lowering found that it fails there
/// (`program.rs`, `Branch`), so that asking changes no answer.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Out {
    /// The value has none of these types (0: not asked).
    pub types: u8,
    /// The value is an object whose tag is ruled out.
    pub tag: Option<TagOut>,
}

/// What rules a tag out.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct TagOut {
    /// The object has no such member.
    pub absent: bool,
    /// The member's value is something else.
    pub unless: Option<Equal>,
}

/// `if`, `then` and `else`.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct If {
    /// The condition; one that writes a record adds its own where it holds.
    pub cond: Cond,
    /// Where it holds.
    pub then: Use,
    /// Where it does not.
    pub els: Use,
}

/// An `if`'s condition.
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Cond {
    /// The subschema holds.
    Use(Use),
    /// It is not ruled out, and the subschema, if there is one, holds (if
    /// there is none, the condition is this test exactly).
    Tagged {
        /// As [`Of::tag`].
        tag: Option<String>,
        /// What rules it out.
        out: Out,
        /// The subschema.
        holds: Option<Use>,
    },
}

/// The item keywords of one subschema.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Elements {
    /// The first items', by position.
    pub prefix: Vec<Use>,
    /// Every other item's.
    pub rest: Option<Use>,
    /// `contains`.
    pub contains: Option<Contains>,
    /// The items `prefix` and `rest` are asked of are marked in the record.
    pub marks: bool,
    /// *Choice:* `rest` alone, in a loop that counts nothing (there is
    /// nothing to count).
    pub plain: bool,
}

/// `contains`, `minContains` and `maxContains`.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Contains {
    /// The subschema.
    pub holds: Use,
    /// The fewest items it holds of.
    pub least: u64,
    /// The most.
    pub most: Option<u64>,
    /// Those items are marked in the record.
    pub marks: bool,
    /// *Choice:* counted no further than `least`, where no `most` and no
    /// record asks for more.
    pub early: bool,
}

/// The member keywords of one subschema, in one pass over the members.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Members {
    /// The names the keywords mention; a member's slot is its name's place.
    pub names: Names,
    /// What is asked of each member, if anything is.
    pub member: Option<Place>,
    /// The slots that must be there.
    pub required: Required,
    /// Where the first slot is there, so are the others.
    pub needs: Vec<(u32, Vec<u32>)>,
    /// Where the slot is there, the subschema holds of the object.
    pub dependents: Vec<(u32, Use)>,
    /// What every member's name holds of (`propertyNames`).
    pub each_name: Option<EachName>,
    /// The members a subschema is asked of are marked in the record.
    pub marks: bool,
    /// *Choice:* how the pass goes.
    pub pass: Pass,
}

/// What every member's name holds of (`propertyNames`). A name is a
/// string: a subschema that asks a string nothing is not in the tree.
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum EachName {
    /// The subschema holds of the name as a value of its own, any
    /// subschema.
    Value(Use),
    /// The name passes all of these: the subschema asks a string no more.
    Tests(Vec<NameTest>),
}

/// What a name, a string, is asked by [`EachName::Tests`].
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum NameTest {
    /// Its length is within the bounds and the pattern matches it, as
    /// [`Node::Text`] asks a string.
    Text(Text),
    /// It is one of these.
    In(Names),
}

/// *Choice:* how a pass over an object's members goes. What is asked of the
/// members is asked of every one, whatever the order, and all of it must
/// hold, so none of this changes the answer.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Pass {
    /// An object with fewer members than this many different required names
    /// fails at once: it cannot have them all.
    pub least: Option<usize>,
    /// One `match` on the name, not the slot first.
    pub by_name: bool,
    /// Arrays and objects are asked after every other member and the
    /// required slots, so that an object that fails there is not entered.
    pub defer: bool,
    /// How the slots that are there are kept.
    pub seen: Seen,
}

/// The slots an object must have.
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Required {
    /// As bits of one word.
    Word(u64),
    /// One after another.
    Each(Vec<u32>),
}

/// How a pass keeps the slots that are there.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Seen {
    /// Nothing reads them.
    No,
    /// As bits of one word (up to 64 names).
    Word,
    /// As the support module's bit set.
    Set,
}

/// *Choice:* where the code asked of a member is written.
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Place {
    /// In the arms of the `match` on the name.
    Arms(BySlot),
    /// In a function within the pass, copied where it is called.
    Within(BySlot),
    /// In a function of the module ([`Code::Member`]).
    Apart(Name),
}

/// What is asked of a member, by its slot.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct BySlot {
    /// Slots and what is asked of their members. *Choice:* slots asked the
    /// same share an entry.
    pub arms: Vec<(Vec<u32>, Ask)>,
    /// What is asked of any other.
    pub rest: Ask,
}

impl BySlot {
    /// What is asked of the member in slot `k`.
    #[inline]
    pub fn of(&self, k: u32) -> &Ask {
        self.arms
            .iter()
            .find(|(ks, _)| ks.contains(&k))
            .map_or(&self.rest, |(_, a)| a)
    }
}

/// What is asked of one member.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Ask {
    /// Its name's own subschema.
    pub own: Option<Use>,
    /// The subschemas of the patterns ([`Module::patterns`]) that match its
    /// name.
    pub patterns: Vec<(u32, Use)>,
    /// The subschema of a member none of those was asked of.
    pub other: Option<Use>,
}

/// An object's pass in the table form.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Walk {
    /// The static ([`Walked`]).
    pub members: u32,
    /// It has required slots, which another routine of the support module
    /// reads.
    pub required: bool,
    /// *Choice:* as [`Pass::least`].
    pub least: Option<usize>,
}

/// The nodes of a function that are asked of a value by its type.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct ByType {
    /// The types and their nodes.
    pub arms: Vec<(Type, Vec<Node>)>,
    /// *Choice:* the value has the one type there is (the function's lead
    /// test said so), and is not asked again.
    pub known: bool,
}

/// A type with keywords of its own.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Type {
    /// A number.
    Number,
    /// A string.
    String,
    /// An array.
    Array,
    /// An object.
    Object,
}

/// What a function says. Equal code is written once (`plan.rs`).
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Code {
    /// Of a value: what its subschema says.
    Value(Value),
    /// Of one member of an object: what is asked of it.
    Member(Member),
}

/// A subschema's function.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Value {
    /// It takes the depth it is entered at, and evaluates one deeper.
    pub depth: bool,
    /// It hands over where the depth plus this, the longest path below it,
    /// reaches [`Module::limit`].
    pub check: Option<u32>,
    /// The record its nodes write into.
    pub record: Record,
    /// The value has one of these types, asked first.
    pub lead: Option<u8>,
    /// Then all of these hold.
    pub nodes: Vec<Node>,
}

/// The record of evaluated items and members a function writes into.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Record {
    /// None.
    No,
    /// Its caller's.
    Given,
    /// Its own, which is then dropped.
    Own,
    /// Its own, added to its caller's where it holds.
    Added,
}

/// An object's member function.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Member {
    /// It takes the depth.
    pub depth: bool,
    /// It takes the record, and the member's place in it.
    pub record: bool,
    /// What is asked.
    pub by: BySlot,
}

/// A function of the module.
#[derive(Clone)]
pub struct Func {
    /// Its name.
    pub name: Name,
    /// What it says.
    pub code: Code,
    /// What it is, for the inlining plan.
    pub kind: Kind,
    /// It lies on a cycle.
    pub on_cycle: bool,
    /// *Choice:* it is written into its callers.
    pub inline: bool,
}

/// What a function is, for the inlining plan (`plan.rs`).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A schema object's function (or its record's variant).
    Frame,
    /// A subschema of assertions alone: always written in.
    Small,
    /// An object's member function, written apart.
    Member,
}

/// A number the schema holds.
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Const {
    /// An integer.
    Int(i128),
    /// An `f64`'s bits.
    Float(u64),
    /// An `f64`'s bits and the literal it was read from.
    Literal(u64, String),
}

impl Const {
    /// The number as the generator keeps it.
    #[inline]
    pub fn of(n: &Num<'_>) -> Const {
        match n {
            Num::Int(i) => Const::Int(*i),
            Num::Float(f) => Const::Float(f.to_bits()),
            Num::Lit(f, t) => Const::Literal(f.to_bits(), t.to_string()),
        }
    }
}

/// A constant of the module other than the numbers, patterns and JSON
/// values.
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Static {
    /// `n<k>`.
    Exact(Exact),
    /// `s<k>`.
    Switch(Switch),
    /// `T<k>`.
    Table(Table),
    /// `M<k>`.
    Walked(Walked),
}

/// The number keywords of one subschema, asked of any number.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Exact {
    /// It compares so with these ([`Module::numbers`]).
    pub bounds: Vec<(Rel, u32)>,
    /// It is a multiple of this ([`Module::numbers`], the divisor as
    /// written), prepared.
    pub multiple: Option<(u32, Divisor)>,
}

/// `multipleOf`'s divisor as the interpreter prepares it (`program.rs`,
/// `Mult`): its value again, in the form that says which arithmetic
/// decides a number. Where that arithmetic would overflow, the exact rule
/// (`num::is_multiple_of`) decides by the divisor as written, so a divisor
/// prepared with the written one's value gives the exact rule's answer.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Divisor {
    /// The divisor is this positive integer.
    Int(i128),
    /// The divisor is `m` x 10^`e`, `m` positive, `e` negative.
    Dec(i128, i32),
    /// Any other: the exact rule alone.
    Exact,
}

/// A string's place among names, or that it is none of them, as a function
/// of the string. The names in their order are all it says; *Choice:* the
/// lengths and bytes, which pick the names the string is compared with.
/// Every name stands there once, under its own length and its own byte, so
/// the ones left out differ from the string.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Switch {
    /// *Choice:* it is written into its callers. An object's pass asks it of
    /// every member, an `enum`'s test only where an instance has the string;
    /// written in there, the names' bytes are loaded before the loop of the
    /// pass around it, whatever the instance has (`METRICS.md`, round 78).
    /// An `enum`'s that `propertyNames` asks of a name is out of line too.
    pub inline: bool,
    /// The names.
    pub names: Vec<String>,
    /// The lengths the names have, in bytes and ascending, each with the
    /// names that have it.
    pub lengths: Vec<(usize, Among)>,
}

/// The names of one length, as places in [`Switch::names`].
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Among {
    /// Compared one after another.
    Each(Vec<u32>),
    /// Those with the string's byte at one position, less than the length,
    /// compared one after another.
    Byte {
        /// The position.
        at: usize,
        /// The bytes the names have there, ascending, each with the names
        /// that have it.
        bytes: Vec<(u8, Vec<u32>)>,
    },
}

/// A hashed table of names (`rt::Table`).
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Table {
    /// 64 less the table's bit count.
    pub shift: u32,
    /// The table's size less one.
    pub mask: usize,
    /// A name's position plus one; zero is an empty bucket.
    pub slots: Vec<u32>,
    /// Each name's first and last eight bytes and length.
    pub heads: Vec<(u64, u64, usize)>,
    /// The names.
    pub names: Vec<String>,
}

/// An object's members in the table form (`rt::Members`).
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Walked {
    /// The names ([`Table`]).
    pub table: u32,
    /// What is asked of each name's member.
    pub codes: Vec<Use>,
    /// What is asked of any other.
    pub rest: Use,
    /// The required slots as bits (empty without `required`).
    pub required: Vec<u64>,
}

/// The module's verdict code.
pub struct Module {
    /// What is asked of the instance, entered at depth 0.
    pub entry: Use,
    /// Code below it may hand over to the runtime.
    pub hands_over: bool,
    /// What the module does then.
    pub near: super::decide::Near,
    /// The depth at which code hands over.
    pub limit: u32,
    /// The numbers, `N<k>`.
    pub numbers: Vec<Const>,
    /// The patterns' sources, `P[k]`.
    pub patterns: Vec<String>,
    /// The arrays and objects as JSON texts, `K[k]`.
    pub constants: Vec<String>,
    /// The other constants, by the number in their name.
    pub statics: Vec<(u32, Static)>,
    /// The functions, in the order they are written.
    pub funcs: Vec<Func>,
    /// *Choice:* the parts the functions are cut into, as how many functions
    /// each holds; `None` where the module is whole.
    pub parts: Option<Vec<usize>>,
    /// For the header: the functions decided, before equal ones were shared.
    pub written: usize,
    /// For the header: the plan's estimate of the largest function, bytes.
    pub largest: usize,
}

impl Use {
    /// Whether it writes into the record at hand.
    #[inline]
    pub fn records(&self) -> bool {
        matches!(self, Use::Call(c) if c.record)
    }
}

impl Out {
    /// Whether nothing is ruled out.
    #[inline]
    pub fn never(&self) -> bool {
        self.types == 0 && self.tag.is_none()
    }
}

impl Code {
    /// Every name of a function in it, for `plan.rs` to give the name of the
    /// function it is shared with.
    #[inline]
    pub(crate) fn rename(&mut self, to: &dyn Fn(Name) -> Name) {
        match self {
            Code::Value(v) => {
                for n in &mut v.nodes {
                    n.rename(to);
                }
            }
            Code::Member(m) => m.by.rename(to),
        }
    }
}

impl Use {
    /// As [`Code::rename`].
    #[inline]
    pub(crate) fn rename(&mut self, to: &dyn Fn(Name) -> Name) {
        if let Use::Call(c) = self {
            c.f = to(c.f);
        }
    }
}

impl BySlot {
    /// As [`Code::rename`]. Slots that come to be asked the same, as the
    /// functions they call are shared, share an entry.
    #[inline]
    fn rename(&mut self, to: &dyn Fn(Name) -> Name) {
        for a in self.arms.iter_mut().map(|(_, a)| a).chain([&mut self.rest]) {
            let patterns = a.patterns.iter_mut().map(|(_, u)| u);
            for u in patterns.chain(&mut a.own).chain(&mut a.other) {
                u.rename(to);
            }
        }
        self.merge();
    }

    /// Gives the slots asked the same one entry, the entries and each one's
    /// slots in the order they were in. What is asked of a slot
    /// ([`Self::of`]) stays what it was.
    #[inline]
    fn merge(&mut self) {
        let mut arms: Vec<(Vec<u32>, Ask)> = Vec::new();
        for (ks, ask) in self.arms.drain(..) {
            match arms.iter_mut().find(|(_, a)| *a == ask) {
                Some((same, _)) => same.extend(ks),
                None => arms.push((ks, ask)),
            }
        }
        self.arms = arms;
    }
}

impl Node {
    /// As [`Code::rename`].
    #[inline]
    fn rename(&mut self, to: &dyn Fn(Name) -> Name) {
        match self {
            Node::Holds(u) | Node::Not(u) | Node::Unevaluated(_, u) => u.rename(to),
            Node::Of(o) => o.entries.iter_mut().for_each(|e| e.holds.rename(to)),
            Node::If(i) => {
                match &mut i.cond {
                    Cond::Use(u) => u.rename(to),
                    Cond::Tagged { holds, .. } => holds.iter_mut().for_each(|u| u.rename(to)),
                }
                i.then.rename(to);
                i.els.rename(to);
            }
            Node::Elements(e) => {
                let contains = e.contains.iter_mut().map(|c| &mut c.holds);
                for u in e.prefix.iter_mut().chain(&mut e.rest).chain(contains) {
                    u.rename(to);
                }
            }
            Node::Members(m) => {
                match &mut m.member {
                    Some(Place::Arms(b) | Place::Within(b)) => b.rename(to),
                    Some(Place::Apart(f)) => *f = to(*f),
                    None => {}
                }
                let each_name = match &mut m.each_name {
                    Some(EachName::Value(u)) => Some(u),
                    _ => None,
                };
                let dependents = m.dependents.iter_mut().map(|(_, u)| u);
                for u in dependents.chain(each_name) {
                    u.rename(to);
                }
            }
            Node::ByType(b) => {
                for n in b.arms.iter_mut().flat_map(|(_, ns)| ns) {
                    n.rename(to);
                }
            }
            Node::Equal(_)
            | Node::Number(_)
            | Node::Text(_)
            | Node::Count(..)
            | Node::Unique
            | Node::Walk(_) => {}
        }
    }
}

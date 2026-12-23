//! The deciding half (`CODEGEN.md`, "Deciding and printing"): the lowered
//! program to the tree (`tree.rs`), each subschema the verdict evaluates to
//! a function that answers as the interpreter's verdict does (`validate.rs`,
//! `Cx` with no report), what the interpreter reads from the program at run
//! time read here, when the code is generated. `plan.rs` then shares the
//! functions and lays them out.
//!
//! - **The depth** (`CODEGEN.md`, "The depth bound, the runtime's near
//!   it"): a function that can reach a cycle of the program's graph takes
//!   the depth it is entered at, as the interpreter counts it (a schema
//!   object's frame one, each `$ref` alone one). Only a function on a
//!   cycle checks it: `d + h` against [`MAX_DEPTH`] less [`MARGIN`], `h`
//!   the longest path below it before the next function on a cycle
//!   (`graph.rs`). Where it would come that near, it sets the module's
//!   flag and fails, and the verdict is the runtime's (`runtime()`, the
//!   module's one `#[cold]` hand-off). Elsewhere every depth generated code
//!   reaches is at least `MARGIN` below the bound, where the interpreter
//!   takes its exact paths (`EXACT_DEPTH` < `MARGIN`), so generated code
//!   takes them always. A root whose own acyclic paths come that near, a
//!   program that reads its dynamic scope (`Program::dynamic`; open
//!   question 43, (b)), and one that leads to a loop of `$ref`s alone,
//!   which only the bound ends, have no verdict code: their verdict is the
//!   runtime's.
//! - **Records** (`unevaluated*`): a function takes the caller's record
//!   only where it writes into it (`graph.rs`, `uses_rec`), so most
//!   subschemas have one function, without a record.
//! - **Object passes** ([`Form`]): two stages (the default), one `match`
//!   on the name, or a static table walked by the support module.
//! - **Constants:** numbers as `static`s, container constants and
//!   patterns built once in `LazyLock`s that `Validator::new()` forces.
//!
//! Every function here is `#[inline]` (`super`, "Every function here is
//! `#[inline]`").

use std::collections::{BTreeMap, HashMap, HashSet};

use smalti_json::{Value, ValueType};

use super::graph::{graph, ops_of, Graph};
use super::plan;
use super::rt::KeyHead;
use super::tree::{
    Among, Ask, BySlot, ByType, Call, Code, Cond, Const, Contains, Divisor, EachName, Elements,
    Entries, Entry, Equal, Exact, Func, If, IntTest, Ints, Kind as FKind, Many, Member, Members,
    Module, Name, NameTest, Names, Node, Number, Of, OneOf, Out, Pass, Place, Record, Rel,
    Required, Seen, Static, Switch, Table, TagOut, Text, Type, Use, Value as ValueFn, Walk, Walked,
};
use crate::num::Num;
use crate::program::{Branch, Constant, Kind, Mult, ObjSpec, Op, Program, SubId, TagTest, NONE};
use crate::schema::types;
use crate::validate::MAX_DEPTH;

/// How far below [`MAX_DEPTH`] a function on a cycle hands the instance to
/// the runtime: more than the interpreter's `EXACT_DEPTH` (20) and one, so
/// that generated code never meets the interpreter's fallbacks near the
/// bound.
pub(crate) const MARGIN: u32 = 32;

/// The depth at and past which generated code hands over.
const LIMIT: u32 = MAX_DEPTH as u32 - MARGIN;

/// Which functions are written into their callers (`CODEGEN.md`,
/// "Inlining, by a size budget").
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Inlining {
    /// Step 10.1's: every schema object's function `#[inline(never)]`, the
    /// rest `#[inline]`, an object's member function copied at its sites.
    Probe,
    /// A callee written in (`#[inline]`) while its caller's estimated size,
    /// callees written in counted at each site, stays within this many
    /// bytes; a callee with several sites only up to 256 bytes; the
    /// functions on a cycle never. The member function written once, and
    /// `#[inline]` at one site whatever its size, the plan's sizes counting
    /// it apart (step 10.8, round 3).
    Budget(usize),
}

/// An object's pass (`CODEGEN.md`, "An object's pass, in three forms");
/// each form takes the one before it where it does not apply.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Form {
    /// The slot (one name after another up to 8, a switch past them), then
    /// the member's code by a `match` on the slot.
    TwoStage,
    /// One `match` on the name, each arm the member's code, up to
    /// [`Design::t1`] names; two stages past them.
    Arms,
    /// As `Arms`, and past `t1` names an object its members and `required`
    /// alone decide walked through a static table (`rt::walk`).
    Table,
}

/// The generator's choices (open question 44; Decisions 2026-12-18: the
/// options built, and [`Design::DEFAULT`]).
#[derive(Clone, Copy)]
pub struct Design {
    /// Which functions are written in.
    pub inlining: Inlining,
    /// An object's pass.
    pub form: Form,
    /// Names up to which the arms form applies.
    pub t1: usize,
    /// Lines past which a module is cut into parts of about this many.
    pub part_lines: usize,
    /// What `is_valid` does near the depth bound.
    pub near: Near,
}

/// What `is_valid` does where generated code came near the depth bound:
/// the runtime's verdict, as it must; the other two only measure.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Near {
    /// The runtime's verdict.
    Runtime,
    /// The runtime's verdict, each hand-over counted in the module's
    /// `pub static NEAR_HITS: AtomicUsize` (the sets' count).
    Count,
    /// Generated code's own `false`: the stack generated code alone
    /// needs (the stack gate).
    Fail,
}

impl Design {
    /// The design written by default (Decision 2026-12-18, `PLAN.md`,
    /// after step 10.1b's timed part, the probe's cases): the budget
    /// at 4 KB, every object's pass in two stages, its member code written
    /// once in a function by slot, parts of 3,000 lines. `t1` bears on the
    /// other two forms alone. Step 10.8 compares it with the probe's
    /// policy and the table form on the whole tuning set.
    pub const DEFAULT: Design = Design {
        inlining: Inlining::Budget(4096),
        form: Form::TwoStage,
        t1: 8,
        part_lines: 3000,
        near: Near::Runtime,
    };
}

impl Default for Design {
    #[inline]
    fn default() -> Design {
        Design::DEFAULT
    }
}

/// What an op's children are given.
#[derive(Clone, Copy)]
struct Given {
    /// The function carries the depth.
    depth: bool,
    /// It has a record to write into.
    record: bool,
}

impl Given {
    /// The same without the record: for a subschema of another value, and
    /// where what holds is not recorded.
    #[inline]
    fn alone(self) -> Given {
        Given {
            record: false,
            ..self
        }
    }
}

struct Em<'a, 'r> {
    p: &'a Program<'r>,
    g: Graph,
    design: Design,
    numbers: Vec<Const>,
    number_ix: HashMap<Const, u32>,
    /// The patterns, and their index by the program's.
    patterns: Vec<String>,
    pattern_ix: HashMap<u32, u32>,
    constants: Vec<String>,
    constant_ix: HashMap<String, u32>,
    statics: Vec<(u32, Static)>,
    static_ix: HashMap<Static, u32>,
    /// Functions still to decide, and those asked for.
    want: Vec<(SubId, bool)>,
    queued: HashSet<(SubId, bool)>,
    funcs: Vec<Func>,
    members: Vec<Func>,
    /// The last number given to a static or a member function.
    fresh: u32,
    /// A loop of `$ref`s alone was met ([`Em::follow`]).
    ref_loop: bool,
}

/// `xs` without its repeats, in the order of their first occurrence: a
/// pattern written twice in a `match` is a warning (`unreachable_patterns`,
/// step 10.5's differential: an `enum` that writes a value twice).
#[inline]
fn distinct<T: PartialEq>(xs: Vec<T>) -> Vec<T> {
    let mut out: Vec<T> = Vec::with_capacity(xs.len());
    for x in xs {
        if !out.contains(&x) {
            out.push(x);
        }
    }
    out
}

/// The places `ks` of names longer than `at` bytes, by the byte there.
#[inline]
fn by_byte(names: &[String], ks: &[u32], at: usize) -> Vec<(u8, Vec<u32>)> {
    let mut bytes: BTreeMap<u8, Vec<u32>> = BTreeMap::new();
    for &k in ks {
        let b = names[k as usize].as_bytes()[at];
        bytes.entry(b).or_default().push(k);
    }
    bytes.into_iter().collect()
}

/// The `i64` a number is, if it is one and kept as an integer.
#[inline]
fn as_i64(n: &Num<'_>) -> Option<i64> {
    match n {
        Num::Int(i) => i64::try_from(*i).ok(),
        _ => None,
    }
}

/// A subschema that holds where `u` does, as a statement: none if it always
/// does.
#[inline]
fn holds(u: Use) -> Option<Node> {
    (u != Use::Const(true)).then_some(Node::Holds(u))
}

impl Em<'_, '_> {
    #[inline]
    fn fresh(&mut self) -> u32 {
        self.fresh += 1;
        self.fresh
    }

    /// A static, once whatever asks for it: the number in its name.
    #[inline]
    fn item(&mut self, s: Static) -> u32 {
        if let Some(&k) = self.static_ix.get(&s) {
            return k;
        }
        let k = self.fresh();
        self.statics.push((k, s.clone()));
        self.static_ix.insert(s, k);
        k
    }

    /// A number: its index in [`Module::numbers`].
    #[inline]
    fn number(&mut self, n: &Num<'_>) -> u32 {
        let c = Const::of(n);
        if let Some(&k) = self.number_ix.get(&c) {
            return k;
        }
        let k = self.numbers.len() as u32;
        self.numbers.push(c.clone());
        self.number_ix.insert(c, k);
        k
    }

    /// A container constant: its index in [`Module::constants`].
    #[inline]
    fn constant(&mut self, v: Value<'_>) -> u32 {
        let text = v.to_json();
        if let Some(&k) = self.constant_ix.get(&text) {
            return k;
        }
        let k = self.constants.len() as u32;
        self.constants.push(text.clone());
        self.constant_ix.insert(text, k);
        k
    }

    /// `pattern`, or a pattern of `patternProperties`: its index in
    /// [`Module::patterns`].
    #[inline]
    fn pattern(&mut self, pi: u32) -> u32 {
        if let Some(&k) = self.pattern_ix.get(&pi) {
            return k;
        }
        let k = self.patterns.len() as u32;
        self.patterns.push(self.p.pats[pi as usize].0.clone());
        self.pattern_ix.insert(pi, k);
        k
    }

    /// A hashed table of names (`rt::Table`, whose `find` reads it), for the
    /// table form.
    #[inline]
    fn table(&mut self, names: &[String]) -> u32 {
        let cap = (names.len() * 2).next_power_of_two().max(2);
        let mask = cap - 1;
        let shift = 64 - cap.trailing_zeros();
        let heads: Vec<KeyHead> = names.iter().map(|n| KeyHead::of(n)).collect();
        let mut slots = vec![0u32; cap];
        for (i, k) in heads.iter().enumerate() {
            let mut h = (k.hash() >> shift) as usize;
            while slots[h] != 0 {
                h = (h + 1) & mask;
            }
            slots[h] = i as u32 + 1;
        }
        self.item(Static::Table(Table {
            shift,
            mask,
            slots,
            heads: heads.iter().map(|h| (h.head, h.tail, h.len)).collect(),
            names: names.to_vec(),
        }))
    }

    /// A list of names, looked up one after another up to 8 and by a switch
    /// past them, which is written in where it is asked or not.
    #[inline]
    fn names(&mut self, names: Vec<String>, inline: bool) -> Names {
        let switch = (names.len() > 8).then(|| self.switch(&names, inline));
        Names { names, switch }
    }

    /// A switch over names, no two the same: by their length, and where
    /// three or more share one by the byte at the first position that leaves
    /// a name the fewest others to be told from.
    #[inline]
    fn switch(&mut self, names: &[String], inline: bool) -> u32 {
        let mut lengths: BTreeMap<usize, Vec<u32>> = BTreeMap::new();
        for (k, n) in names.iter().enumerate() {
            lengths.entry(n.len()).or_default().push(k as u32);
        }
        let among = |(len, ks): (usize, Vec<u32>)| {
            if ks.len() < 3 {
                return (len, Among::Each(ks));
            }
            // Over the names, how many share the byte.
            let shared = |&at: &usize| -> usize {
                let bytes = by_byte(names, &ks, at);
                bytes.iter().map(|(_, ks)| ks.len() * ks.len()).sum()
            };
            let at = (0..len).min_by_key(shared).unwrap_or(0);
            let bytes = by_byte(names, &ks, at);
            (len, Among::Byte { at, bytes })
        };
        self.item(Static::Switch(Switch {
            inline,
            names: names.to_vec(),
            lengths: lengths.into_iter().map(among).collect(),
        }))
    }

    /// Follows a chain of `$ref`s alone: the subschema it ends at and its
    /// length, or `None` for a loop of them: the depth bound cuts it off,
    /// whatever the instance, so nothing decided on it stands.
    #[inline]
    fn follow(&self, t: SubId) -> Option<(SubId, u32)> {
        let p = self.p;
        let (mut t, mut hops) = (t, 0u32);
        let mut seen: Vec<SubId> = Vec::new();
        while p.subs[t as usize].kind == Kind::Ref {
            if seen.contains(&t) {
                return None;
            }
            seen.push(t);
            let [Op::Ref(n)] = ops_of(p, t) else {
                unreachable!("a `$ref` alone has one op, its `$ref`")
            };
            t = *n;
            hops += 1;
        }
        Some((t, hops))
    }

    /// Subschema `t` used on a value (the evaluator's `child`: a lone `type`
    /// decided where it is used, `$ref`s alone followed), with what its
    /// caller gives it; `over` is the levels between them that the caller
    /// left out.
    #[inline]
    fn child(&mut self, t: SubId, given: Given, over: Option<u32>) -> Use {
        let Some((t, hops)) = self.follow(t) else {
            // No result of its own, which `not` would invert: the verdict is
            // the runtime's ([`verdict`]).
            self.ref_loop = true;
            return Use::Const(false);
        };
        let s = &self.p.subs[t as usize];
        match s.kind {
            Kind::True | Kind::Empty => Use::Const(true),
            Kind::False => Use::Const(false),
            _ if s.leaf != 0 => Use::Test(s.leaf),
            Kind::Scalar | Kind::Schema => {
                let record = s.kind == Kind::Schema && given.record && self.g.uses_rec[t as usize];
                if self.queued.insert((t, record)) {
                    self.want.push((t, record));
                }
                let deeper = self.g.carries[t as usize].then(|| {
                    assert!(
                        given.depth,
                        "a caller of a function carrying the depth carries it"
                    );
                    over.into_iter().chain((hops > 0).then_some(hops)).collect()
                });
                Use::Call(Call {
                    f: Name::Sub(t, record),
                    deeper,
                    record,
                })
            }
            Kind::Ref => unreachable!("`follow` ends past every `$ref` alone"),
        }
    }

    /// [`Self::child`] of the frame itself.
    #[inline]
    fn using(&mut self, t: SubId, given: Given) -> Use {
        self.child(t, given, None)
    }

    /// `const` (`Constant::matches`).
    #[inline]
    fn const_is(&mut self, c: &Constant<'_>) -> Equal {
        match c {
            Constant::Null => Equal::Null,
            Constant::Bool(b) => Equal::Bool(*b),
            Constant::Str(s) => Equal::Str(s.to_string()),
            Constant::Num(n) => {
                let k = self.number(n);
                as_i64(n).map_or(Equal::Number(k), |i| Equal::Int(i, k))
            }
            Constant::Val(v) => Equal::Json(self.constant(*v)),
        }
    }

    /// `enum` (`EnumSet::contains`).
    #[inline]
    fn enum_has(&mut self, i: u32) -> Equal {
        let p = self.p;
        let mut strings: Vec<String> = Vec::new();
        let mut nums: Vec<Num<'_>> = Vec::new();
        let mut others: Vec<Value<'_>> = Vec::new();
        for &v in &p.enums[i as usize].all {
            match v.value_type() {
                ValueType::String => strings.push(v.as_str().unwrap_or("").to_string()),
                ValueType::Number => match Num::of(v) {
                    Some(n) => nums.push(n),
                    None => others.push(v),
                },
                _ => others.push(v),
            }
        }
        let strings = self.names(distinct(strings), false);
        let numbers = distinct(nums.iter().map(|n| self.number(n)).collect());
        let ints: Option<Vec<i64>> = nums.iter().map(as_i64).collect();
        Equal::OneOf(Box::new(OneOf {
            strings,
            ints: ints.filter(|_| !numbers.is_empty()).map(distinct),
            numbers,
            others: others.iter().map(|v| self.constant(*v)).collect(),
        }))
    }

    /// The number keywords (`Cx::number`): a 64-bit integer by its node
    /// where the bounds and divisor are integers, every other number by a
    /// function of its own over the exact comparisons. `lo` to `hi` are the
    /// integers the lowering found to hold (`Ints`), none where `lo` > `hi`.
    #[inline]
    fn number_keywords(&mut self, i: u32, lo: i32, hi: i32) -> Number {
        let p = self.p;
        let spec = &p.nums[i as usize];
        let mut bounds = Vec::new();
        let mut tests: Option<Vec<IntTest>> = Some(Vec::new());
        for (b, rel) in [
            (&spec.max, Rel::Le),
            (&spec.exmax, Rel::Lt),
            (&spec.min, Rel::Ge),
            (&spec.exmin, Rel::Gt),
        ] {
            let Some(b) = b else { continue };
            bounds.push((rel, self.number(b)));
            match (as_i64(b), &mut tests) {
                // A bound at `i64`'s limit decides every `i64`: its result,
                // since the comparison is a warning (`unused_comparisons`,
                // step 10.5's differential).
                (Some(v), Some(ts)) => ts.push(match (rel, v) {
                    (Rel::Le, i64::MAX) | (Rel::Ge, i64::MIN) => IntTest::Const(true),
                    (Rel::Lt, i64::MIN) | (Rel::Gt, i64::MAX) => IntTest::Const(false),
                    _ => IntTest::Bound(rel, v),
                }),
                _ => tests = None,
            }
        }
        let multiple = spec.mult.as_ref().map(|(prepared, d)| {
            let whole = match d {
                Num::Float(f) if f.fract() == 0.0 && f.abs() < 9_007_199_254_740_992.0 => {
                    Some(*f as i64)
                }
                d => as_i64(d),
            };
            match (whole, &mut tests) {
                (Some(d), Some(ts)) if d > 0 => ts.push(IntTest::Multiple(d)),
                _ => tests = None,
            }
            // The interpreter's divisor (`Mult::of`): a mantissa past
            // `i128` is left to the exact rule.
            let divisor = match *prepared {
                Mult::Int(d) => Divisor::Int(d),
                Mult::Dec { m, e } => match i128::try_from(m) {
                    Ok(m) => Divisor::Dec(m, e),
                    Err(_) => Divisor::Exact,
                },
                Mult::Slow => Divisor::Exact,
            };
            (self.number(d), divisor)
        });
        Number {
            exact: self.item(Static::Exact(Exact { bounds, multiple })),
            ints: match tests {
                Some(ts) => Ints::Tests(ts),
                None if lo <= hi => Ints::Range(lo, hi),
                None => Ints::Exact,
            },
        }
    }

    /// What rules a dispatch's branch out (`Cx::ruled_out`); `tagged` where
    /// the dispatch has a tag.
    #[inline]
    fn out(&mut self, b: &Branch, tagged: bool) -> Out {
        let p = self.p;
        let unless = match b.tag {
            _ if !tagged => None,
            TagTest::None => None,
            TagTest::Const(c) => Some(self.const_is(&p.consts[c as usize].0)),
            TagTest::Enum(e) => Some(self.enum_has(e)),
        };
        Out {
            types: b.types,
            tag: (tagged && (b.required || unless.is_some())).then_some(TagOut {
                absent: b.required,
                unless,
            }),
        }
    }

    /// The member a dispatch reads its tag from, if it has one.
    #[inline]
    fn tag(&self, dd: u32) -> Option<String> {
        let name = &self.p.dispatch[dd as usize].name;
        (!name.is_empty()).then(|| name.to_string())
    }

    /// Whether subschema `t`, through `$ref`s alone, takes a record.
    #[inline]
    fn takes_rec(&self, t: SubId) -> bool {
        match self.follow(t) {
            Some((t, _)) => {
                self.p.subs[t as usize].kind == Kind::Schema && self.g.uses_rec[t as usize]
            }
            None => false,
        }
    }

    /// One op, as the statements it makes of a value.
    #[inline]
    fn op(&mut self, op: &Op, given: Given, out: &mut Vec<Node>) {
        let p = self.p;
        let node = match *op {
            Op::Type(bits) => Some(Node::Holds(Use::Test(bits))),
            Op::Const(i) => Some(Node::Equal(self.const_is(&p.consts[i as usize].0))),
            Op::Enum(i) => Some(Node::Equal(self.enum_has(i))),
            Op::MaxItems(m) | Op::MaxProps(m) => Some(Node::Count(Rel::Le, m)),
            Op::MinItems(0) | Op::MinProps(0) => None,
            Op::MinItems(m) | Op::MinProps(m) => Some(Node::Count(Rel::Ge, m)),
            Op::Unique => Some(Node::Unique),
            Op::Number(i, r) => Some(Node::Number(self.number_keywords(i, r.lo, r.hi))),
            Op::String(i) => {
                let spec = &p.strs[i as usize];
                Some(Node::Text(Text {
                    min: spec.min.filter(|&m| m > 0),
                    max: spec.max,
                    pattern: spec.pattern.map(|pi| self.pattern(pi)),
                }))
            }
            Op::Ref(t) => holds(self.using(t, given)),
            Op::DynRef(i) => {
                let dy = &p.dyns[i as usize];
                assert!(
                    dy.by_resource.is_none(),
                    "a program that reads its dynamic scope is left to the runtime"
                );
                holds(self.using(dy.target, given))
            }
            Op::Not(t) => Some(Node::Not(self.using(t, given.alone()))),
            Op::AllOf(a, n) => {
                for &c in &p.lists[a as usize..(a + n) as usize] {
                    out.extend(holds(self.using(c, given)));
                }
                None
            }
            Op::AllOfBy(a, n, dd) => Some(self.all_of_by(a, n, dd, given)),
            Op::AnyOf(a, n) => Some(self.some_of(Many::Any, a, n, None, given)),
            Op::AnyOfBy(a, n, dd) => Some(self.some_of(Many::Any, a, n, Some(dd), given)),
            Op::OneOf(a, n) => Some(self.some_of(Many::One, a, n, None, given)),
            Op::OneOfBy(a, n, dd) => Some(self.some_of(Many::One, a, n, Some(dd), given)),
            Op::If(k) => self.if_op(k, None, given),
            Op::IfBy(k, dd) => self.if_op(k, Some(dd), given),
            Op::Items(i) => Some(self.items(i, given)),
            Op::Object(i) => Some(self.object(i, false, given)),
            Op::Required(i) => Some(self.object(i, true, given)),
            Op::UnevalItems(u) | Op::UnevalProps(u) => {
                assert!(given.record, "a subschema with unevaluated* keeps a record");
                let what = match op {
                    Op::UnevalItems(_) => Entries::Items,
                    _ => Entries::Members,
                };
                Some(Node::Unevaluated(what, self.using(u, given.alone())))
            }
        };
        out.extend(node);
    }

    /// An `allOf` of `if`s on one tag (`Op::AllOfBy`): an entry whose
    /// condition is ruled out passes; one whose condition is exactly the
    /// test is its `then` alone, one level deeper (the interpreter's direct
    /// path, which a record or a dynamic scope turns off).
    #[inline]
    fn all_of_by(&mut self, a: u32, n: u32, dd: u32, given: Given) -> Node {
        let p = self.p;
        let tag = self.tag(dd);
        let disp = &p.dispatch[dd as usize];
        let direct = !given.record && !p.dynamic;
        let mut entries = Vec::new();
        for (j, b) in disp.branches.iter().enumerate().take(n as usize) {
            let c = p.lists[a as usize + j];
            let out = self.out(b, tag.is_some());
            let holds = if b.exact && direct {
                let [Op::IfBy(k, _)] = ops_of(p, c) else {
                    unreachable!("an exact entry is an `if` alone")
                };
                match p.ifs[*k as usize].1 {
                    NONE => Use::Const(true),
                    th => self.child(th, given, Some(1)),
                }
            } else {
                self.using(c, given)
            };
            // One that always holds and that nothing rules out says nothing.
            if !out.never() || holds != Use::Const(true) {
                entries.push(Entry { out, holds });
            }
        }
        Node::Of(Of {
            many: Many::All,
            tag,
            entries,
        })
    }

    /// `anyOf` or `oneOf`, by its dispatch where it has one. With a record,
    /// a branch that writes one is given its own: `anyOf` evaluates every
    /// branch and merges those that hold, `oneOf` merges the one that does.
    #[inline]
    fn some_of(&mut self, many: Many, a: u32, n: u32, dd: Option<u32>, given: Given) -> Node {
        let p = self.p;
        let tag = dd.and_then(|dd| self.tag(dd));
        let mut entries = Vec::new();
        for (j, &c) in p.lists[a as usize..(a + n) as usize].iter().enumerate() {
            let out = match dd {
                Some(dd) => self.out(&p.dispatch[dd as usize].branches[j], tag.is_some()),
                None => Out {
                    types: 0,
                    tag: None,
                },
            };
            entries.push(Entry {
                out,
                holds: self.using(c, given),
            });
        }
        Node::Of(Of { many, tag, entries })
    }

    /// `if`, `then` and `else` (`Cx::if_op`, `Cx::if_decided`). With a
    /// record the condition writes into, the condition keeps its own,
    /// merged where it holds; otherwise the dispatch rules the condition
    /// out, or decides it where it is exactly its test.
    #[inline]
    fn if_op(&mut self, k: u32, dd: Option<u32>, given: Given) -> Option<Node> {
        let p = self.p;
        let (c, th, el) = p.ifs[k as usize];
        let cond = if given.record && self.takes_rec(c) {
            Cond::Use(self.using(c, given))
        } else if th == NONE && el == NONE {
            return None;
        } else {
            match dd.map(|dd| (dd, &p.dispatch[dd as usize].branches)) {
                Some((dd, branches)) if !branches.is_empty() => {
                    let tag = self.tag(dd);
                    let out = self.out(&branches[0], tag.is_some());
                    let holds = (!branches[0].exact).then(|| self.using(c, given.alone()));
                    Cond::Tagged { tag, out, holds }
                }
                _ => Cond::Use(self.using(c, given.alone())),
            }
        };
        let mut branch = |t: SubId| match t {
            NONE => Use::Const(true),
            t => self.using(t, given),
        };
        Some(Node::If(Box::new(If {
            cond,
            then: branch(th),
            els: branch(el),
        })))
    }

    /// The array keywords (`Cx::items`): `prefixItems` and `items` by
    /// position, `contains` counted as far as `minContains` and
    /// `maxContains` need.
    #[inline]
    fn items(&mut self, i: u32, given: Given) -> Node {
        let p = self.p;
        let spec = &p.arrs[i as usize];
        let list = &p.lists[spec.prefix.0 as usize..(spec.prefix.0 + spec.prefix.1) as usize];
        let item = given.alone();
        let prefix: Vec<Use> = list.iter().map(|&c| self.using(c, item)).collect();
        let rest = spec.items.map(|it| self.using(it, item));
        let by_position = rest.is_some() || !prefix.is_empty();
        let least = spec.min_contains.unwrap_or(1);
        // A record, and `maxContains`, want every match.
        let early = !given.record && spec.max_contains.is_none();
        let contains = spec.contains.map(|(c, marks)| Contains {
            holds: self.using(c, item),
            least,
            most: spec.max_contains,
            marks: given.record && marks,
            early,
        });
        Node::Elements(Box::new(Elements {
            plain: rest.is_some() && !given.record && prefix.is_empty() && contains.is_none(),
            prefix,
            rest,
            // None wanted and nothing else asked: it says nothing.
            contains: contains.filter(|c| !(c.early && c.least == 0)),
            marks: given.record && by_position,
        }))
    }

    /// The member keywords (`Cx::object_quick`, `Cx::object_required`), in
    /// the form the design and the object's names choose.
    #[inline]
    fn object(&mut self, oi: u32, required: bool, given: Given) -> Node {
        let p = self.p;
        let spec = &p.objs[oi as usize];
        let least = Some(spec.min_len()).filter(|&m| required && m > 0);
        let nnames = spec.names.len();
        let names: Vec<String> = spec.names.iter().map(|n| n.to_string()).collect();
        // The table form: past `t1` names, an object its members and
        // `required` alone decide, without patterns or a record.
        if self.design.form == Form::Table
            && nnames > self.design.t1
            && !given.record
            && spec.patterns.is_empty()
            && spec.dep_required.is_empty()
            && spec.dep_schemas.is_empty()
            && spec.names_schema.is_none()
            && spec.pass()
        {
            return Node::Walk(Walk {
                members: self.walked(spec, &names, given),
                required: !spec.required.is_empty(),
                least,
            });
        }
        let by = self.by_slot(spec, given);
        let by_name = self.design.form != Form::TwoStage && nnames <= self.design.t1.min(64);
        // An object with `required` is asked of its containers last, where
        // what is asked of a member can enter one: else there is nothing to
        // put off.
        let defer = required && spec.members && self.enters(&by);
        let member = if by_name && !defer {
            spec.pass().then_some(Place::Arms(by))
        } else if !spec.members {
            None
        } else if self.design.inlining == Inlining::Probe {
            Some(Place::Within(by))
        } else {
            let name = Name::Member(self.fresh());
            self.members.push(Func {
                name,
                code: Code::Member(Member {
                    depth: given.depth,
                    record: given.record,
                    by,
                }),
                kind: FKind::Member,
                on_cycle: false,
                inline: false,
            });
            Some(Place::Apart(name))
        };
        Node::Members(Box::new(Members {
            names: self.names(names, true),
            member,
            required: match spec.required.is_empty() || nnames > 64 {
                true => Required::Each(spec.required.clone()),
                false => Required::Word(spec.required_mask),
            },
            needs: spec
                .dep_required
                .iter()
                .filter(|(_, needs)| !needs.is_empty())
                .cloned()
                .collect(),
            dependents: spec
                .dep_schemas
                .iter()
                .map(|&(t, sub)| (t, self.using(sub, given)))
                .collect(),
            each_name: spec
                .names_schema
                .and_then(|t| self.each_name(t, given.alone())),
            marks: given.record && spec.members,
            pass: Pass {
                least,
                by_name,
                defer,
                seen: match spec.track_seen {
                    false => Seen::No,
                    true if nnames > 64 => Seen::Set,
                    true => Seen::Word,
                },
            },
        }))
    }

    /// An object's members in the table form: the static's number.
    #[inline]
    fn walked(&mut self, spec: &ObjSpec, names: &[String], given: Given) -> u32 {
        let table = self.table(names);
        let mut of = |s: SubId| match s {
            NONE => Use::Const(true),
            s => self.using(s, given),
        };
        let rest = of(spec.additional);
        let codes = spec
            .props
            .iter()
            .map(|&s| if s == NONE { rest.clone() } else { of(s) })
            .collect();
        let words = if spec.required.is_empty() {
            0
        } else {
            names.len().div_ceil(64)
        };
        let mut required = vec![0u64; words];
        for &r in &spec.required {
            required[r as usize / 64] |= 1 << (r % 64);
        }
        self.item(Static::Walked(Walked {
            table,
            codes,
            rest,
            required,
        }))
    }

    /// What an object asks of its members by slot, an arm a slot; those asked
    /// the same are merged where functions are shared (`BySlot::rename`).
    /// `given` is the object's.
    #[inline]
    fn by_slot(&mut self, spec: &ObjSpec, given: Given) -> BySlot {
        let mut arms: Vec<(Vec<u32>, Ask)> = Vec::new();
        for (k, &sub) in spec.props.iter().enumerate() {
            if sub == NONE {
                continue;
            }
            let own = self.using(sub, given.alone());
            arms.push((vec![k as u32], self.ask(spec, Some(own), given)));
        }
        BySlot {
            arms,
            rest: self.ask(spec, None, given),
        }
    }

    /// Whether anything asked of a member can enter an array or an object:
    /// a pass defers its containers ([`Pass::defer`]) only then. A constant,
    /// a type test and a call of a function whose leading `type` admits
    /// neither (its first test refuses a container) cannot; anything else
    /// may.
    #[inline]
    fn enters(&self, by: &BySlot) -> bool {
        let p = self.p;
        let enters = |u: &Use| match u {
            Use::Const(_) | Use::Test(_) => false,
            Use::Call(Call {
                f: Name::Sub(t, _), ..
            }) => {
                let s = &p.subs[*t as usize];
                !matches!(
                    p.ops[s.at(0) as usize..s.at(1) as usize].first(),
                    Some(Op::Type(bits)) if bits & (types::ARRAY | types::OBJECT) == 0
                )
            }
            Use::Call(_) => true,
        };
        by.arms.iter().map(|(_, a)| a).chain([&by.rest]).any(|a| {
            a.own
                .iter()
                .chain(a.patterns.iter().map(|(_, u)| u))
                .chain(&a.other)
                .any(enters)
        })
    }

    /// `propertyNames` (`Cx::property_names`): subschema `t` of each
    /// member's name. A name is a string, so a subschema that asks a string
    /// nothing is left out, and one that asks it no more than its length, a
    /// pattern or to be one of some strings is asked of the name itself
    /// ([`Self::name_tests`]); any other, of the name as a value of its own,
    /// as the interpreter asks every one.
    #[inline]
    fn each_name(&mut self, t: SubId, given: Given) -> Option<EachName> {
        match self.name_tests(t) {
            Some(tests) if tests.is_empty() => None,
            Some(tests) => Some(EachName::Tests(tests)),
            None => Some(EachName::Value(self.using(t, given))),
        }
    }

    /// What subschema `t`, through `$ref`s alone, asks of a string, where
    /// that is no more than [`NameTest`]s: `type` with `string`, `const` or
    /// `enum` (of their strings: a string equals no other value) and the
    /// string keywords; every other keyword is of another type
    /// (`program.rs`'s sections 1, 3 and 4) and passes a string. `None`
    /// where the subschema asks more or fails every string (left to
    /// [`EachName::Value`]); nothing of the module is made then.
    #[inline]
    fn name_tests(&mut self, t: SubId) -> Option<Vec<NameTest>> {
        let p = self.p;
        let (t, _) = self.follow(t)?;
        let s = &p.subs[t as usize];
        match s.kind {
            Kind::True | Kind::Empty => return Some(Vec::new()),
            Kind::False | Kind::Ref => return None,
            _ if s.leaf != 0 => return (s.leaf & types::STRING != 0).then(Vec::new),
            Kind::Scalar | Kind::Schema => {}
        }
        let sec = |i: usize| &p.ops[s.at(i) as usize..s.at(i + 1) as usize];
        // Read first, made after: the tables of strings are the module's.
        let mut lists: Vec<Vec<String>> = Vec::new();
        let mut texts = Vec::new();
        for op in sec(0) {
            match *op {
                Op::Type(bits) if bits & types::STRING != 0 => {}
                Op::Const(i) => match p.consts[i as usize].0 {
                    Constant::Str(s) => lists.push(vec![s.to_string()]),
                    _ => return None,
                },
                Op::Enum(i) => {
                    let strings: Vec<String> = p.enums[i as usize]
                        .all
                        .iter()
                        .filter_map(|v| v.as_str())
                        .map(str::to_string)
                        .collect();
                    if strings.is_empty() {
                        return None;
                    }
                    lists.push(distinct(strings));
                }
                _ => return None,
            }
        }
        for op in sec(2) {
            match *op {
                Op::String(i) => {
                    let spec = &p.strs[i as usize];
                    let text = Text {
                        min: spec.min.filter(|&m| m > 0),
                        max: spec.max,
                        pattern: spec.pattern,
                    };
                    if text.min.is_some() || text.max.is_some() || text.pattern.is_some() {
                        texts.push(text);
                    }
                }
                _ => return None,
            }
        }
        let mut tests: Vec<NameTest> = lists
            .into_iter()
            .map(|l| NameTest::In(self.names(l, false)))
            .collect();
        for mut text in texts {
            text.pattern = text.pattern.map(|pi| self.pattern(pi));
            tests.push(NameTest::Text(text));
        }
        Some(tests)
    }

    /// What an object asks of a member: its name's own subschema, then the
    /// patterns', then `additionalProperties` if none of those was asked.
    #[inline]
    fn ask(&mut self, spec: &ObjSpec, own: Option<Use>, given: Given) -> Ask {
        let patterns: Vec<(u32, Use)> = spec
            .patterns
            .iter()
            .map(|&(pi, sub)| (self.pattern(pi), self.using(sub, given.alone())))
            .collect();
        // Nothing is left to `additionalProperties` where the name's own
        // subschema was asked; with patterns the code finds that as it runs.
        let other = spec.additional != NONE && (own.is_none() || !patterns.is_empty());
        let other = other.then(|| self.using(spec.additional, given.alone()));
        // One that always holds says nothing but that the member is marked.
        let silent = !given.record;
        Ask {
            own,
            patterns,
            other: other.filter(|u| !(silent && *u == Use::Const(true))),
        }
    }

    /// What subschema `t` says: its ops in the program's order, a leading
    /// `type` decided first and the sections it rules out left out
    /// (`Cx::run`).
    #[inline]
    fn body(&mut self, t: SubId, given: Given) -> (Option<u8>, Vec<Node>) {
        let p = self.p;
        let s = &p.subs[t as usize];
        let sec = |i: usize| &p.ops[s.at(i) as usize..s.at(i + 1) as usize];
        let (lead, any) = match sec(0) {
            // An integer is a number: the two together are `number`.
            [Op::Type(bits), rest @ ..] if *bits == types::NUMBER | types::INTEGER => {
                (Some(types::NUMBER), rest)
            }
            [Op::Type(bits), rest @ ..] => (Some(*bits), rest),
            ops => (None, ops),
        };
        let mut nodes = Vec::new();
        for op in any {
            self.op(op, given, &mut nodes);
        }
        let mut arms = Vec::new();
        for (i, ty, of) in [
            (1, Type::Number, types::NUMBER | types::INTEGER),
            (2, Type::String, types::STRING),
            (3, Type::Array, types::ARRAY),
            (4, Type::Object, types::OBJECT),
        ] {
            if !sec(i).is_empty() && lead.is_none_or(|bits| bits & of != 0) {
                let mut out = Vec::new();
                for op in sec(i) {
                    self.op(op, given, &mut out);
                }
                arms.push((ty, out));
            }
        }
        // A lead test of one type: the arm it admits is that type's.
        let known = matches!(
            lead,
            Some(types::OBJECT | types::ARRAY | types::STRING | types::NUMBER | types::INTEGER)
        );
        if arms.iter().any(|(_, ns)| !(known && ns.is_empty())) {
            nodes.push(Node::ByType(ByType { arms, known }));
        }
        (lead, nodes)
    }

    /// Subschema `t`'s function, with the caller's record or without.
    #[inline]
    fn function(&mut self, t: SubId, ann: bool) {
        let s = &self.p.subs[t as usize];
        let depth = self.g.carries[t as usize];
        let frame = s.kind == Kind::Schema;
        assert!(frame || !depth, "assertions alone reach no cycle");
        let on_cycle = self.g.on_cycle[t as usize];
        // With `unevaluated*`, a record of its own (`Cx::run_own`), merged
        // into the caller's.
        let record = match (s.uneval && frame, ann) {
            (true, true) => Record::Added,
            (true, false) => Record::Own,
            (false, true) => Record::Given,
            (false, false) => Record::No,
        };
        let given = Given {
            depth,
            record: record != Record::No,
        };
        let (lead, nodes) = self.body(t, given);
        self.funcs.push(Func {
            name: Name::Sub(t, ann),
            code: Code::Value(ValueFn {
                depth,
                check: on_cycle.then(|| self.g.h[t as usize]),
                record,
                lead,
                nodes,
            }),
            kind: if frame { FKind::Frame } else { FKind::Small },
            on_cycle,
            inline: false,
        });
    }
}

/// The verdict's code for `p` under `design`, or `None` where the verdict
/// is the runtime's: a program that reads its dynamic scope, one whose
/// root's acyclic paths come within [`MARGIN`] of the depth bound, and one
/// that leads to a loop of `$ref`s alone.
#[inline]
pub(crate) fn verdict(p: &Program<'_>, design: Design) -> Result<Module, &'static str> {
    if p.dynamic {
        return Err(
            "the runtime's: the schema reads its dynamic scope ($dynamicRef or $recursiveRef)",
        );
    }
    let g = graph(p);
    let root = p.root;
    if g.h[root as usize] + 1 >= LIMIT {
        return Err("the runtime's: the schema's paths reach the depth bound");
    }
    let hands_over = g.carries[root as usize];
    let mut em = Em {
        p,
        g,
        design,
        numbers: Vec::new(),
        number_ix: HashMap::new(),
        patterns: Vec::new(),
        pattern_ix: HashMap::new(),
        constants: Vec::new(),
        constant_ix: HashMap::new(),
        statics: Vec::new(),
        static_ix: HashMap::new(),
        want: Vec::new(),
        queued: HashSet::new(),
        funcs: Vec::new(),
        members: Vec::new(),
        fresh: 0,
        ref_loop: false,
    };
    let entry = em.using(
        root,
        Given {
            depth: true,
            record: false,
        },
    );
    while let Some((t, a)) = em.want.pop() {
        em.function(t, a);
    }
    if em.ref_loop {
        return Err("the runtime's: the schema leads to a loop of $refs that never ends");
    }
    // The member functions written apart join the functions, after the
    // subschemas'.
    let mut funcs = em.funcs;
    funcs.extend(em.members);
    let mut m = Module {
        entry,
        hands_over,
        near: design.near,
        limit: LIMIT,
        numbers: em.numbers,
        patterns: em.patterns,
        constants: em.constants,
        statics: em.statics,
        written: funcs.len(),
        funcs,
        parts: None,
        largest: 0,
    };
    plan::share(&mut m);
    plan::lay_out(&mut m, design);
    Ok(m)
}

//! A loop of the support module that calls back into a recursive module:
//! through a closure it is taken, with termination, what the callee gives
//! and the depth flag's token. (Through a trait or a function's name Verus
//! refuses it: closure-trait.rs, closure-name.rs.)
use vstd::prelude::*;
verus! {

pub uninterp spec fn truth(v: u8) -> bool;

#[verifier::external_body]
fn near(Tracked(f): Tracked<&mut bool>) -> (r: bool) ensures !r, *final(f) { unimplemented!() }

/// Holds if `f` does of every value below `v`.
pub fn walk<F: Fn(u8, Tracked<&mut bool>) -> bool>(f: F, v: u8, Tracked(nr): Tracked<&mut bool>) -> (r: bool)
    requires
        forall|x: u8, t: Tracked<&mut bool>| call_requires(f, (x, t)),
        forall|x: u8, t: Tracked<&mut bool>, r: bool| #[trigger] call_ensures(f, (x, t), r) ==> (*t@ ==> *final(t@)) && (*final(t@) || r == truth(x)),
    ensures *old(nr) ==> *final(nr), *final(nr) || r == (forall|x: u8| x < v ==> truth(x)),
{
    let mut i = 0u8;
    while i < v
        invariant
            i <= v, *old(nr) ==> *nr, *nr || forall|x: u8| x < i ==> truth(x),
            forall|x: u8, t: Tracked<&mut bool>| call_requires(f, (x, t)),
            forall|x: u8, t: Tracked<&mut bool>, r: bool| #[trigger] call_ensures(f, (x, t), r) ==> (*t@ ==> *final(t@)) && (*final(t@) || r == truth(x)),
        decreases v - i,
    {
        if !f(i, Tracked(nr)) { return false; }
        i += 1;
    }
    true
}

/// `truth` is what `f0` says: every value below holds.
#[verifier::external_body]
proof fn unfold(v: u8) ensures truth(v) == (forall|x: u8| x < v ==> truth(x)) {}

pub fn f0(v: u8, d: u32, Tracked(nr): Tracked<&mut bool>) -> (r: bool)
    ensures *old(nr) ==> *final(nr), *final(nr) || r == truth(v),
    decreases 4000 - d,
{
    if d >= 4000 { return near(Tracked(nr)); }
    proof { unfold(v); }
    walk(|x: u8, t: Tracked<&mut bool>| -> (r: bool)
        ensures *t@ ==> *final(t@), *final(t@) || r == truth(x)
        { let Tracked(t) = t; f0(x, /*deeper*/ d + 1, Tracked(t)) }, v, Tracked(nr))
}

}

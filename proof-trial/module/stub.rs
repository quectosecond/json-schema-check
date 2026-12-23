// The support module as the printed text needs it, with what it promises.
// ASSUMED: every `external_body` here (smalti-json's accessors as functions
// of an abstract value, `rt`'s two helpers).
use vstd::prelude::*;
use vstd::string::*;
use crate::sem::*;

verus! {

#[verifier::external_body]
#[derive(Clone, Copy)]
pub struct Value<'a> { p: &'a u8 }

pub uninterp spec fn json(v: Value<'_>) -> J;

pub open spec fn members(v: J) -> Seq<(Seq<char>, J)> {
    match v { J::Obj(m) => m, _ => Seq::empty() }
}

pub open spec fn elements(v: J) -> Seq<J> {
    match v { J::Arr(xs) => xs, _ => Seq::empty() }
}

#[verifier::external_body]
pub struct ObjectIter<'a> { p: &'a u8 }

#[verifier::external_body]
pub struct ArrayIter<'a> { p: &'a u8 }

impl<'a> Value<'a> {
    #[verifier::external_body]
    pub fn is_object(self) -> (r: bool) ensures r == (json(self) is Obj) { unimplemented!() }
    #[verifier::external_body]
    pub fn is_array(self) -> (r: bool) ensures r == (json(self) is Arr) { unimplemented!() }
    #[verifier::external_body]
    pub fn len(self) -> (r: usize)
        ensures json(self) is Obj ==> r == members(json(self)).len(), json(self) is Arr ==> r == elements(json(self)).len(),
    { unimplemented!() }
    #[verifier::external_body]
    pub fn object_iter(self) -> (it: ObjectIter<'a>)
        ensures it.rest() == members(json(self)), it.rest().len() < usize::MAX,
    { unimplemented!() }
    #[verifier::external_body]
    pub fn array_iter(self) -> (it: ArrayIter<'a>) ensures it.rest() == elements(json(self)) { unimplemented!() }
}

impl<'a> ObjectIter<'a> { pub uninterp spec fn rest(self) -> Seq<(Seq<char>, J)>; }
impl<'a> ArrayIter<'a> { pub uninterp spec fn rest(self) -> Seq<J>; }

#[verifier::external]
impl<'a> Iterator for ObjectIter<'a> { type Item = (&'a str, Value<'a>); fn next(&mut self) -> Option<Self::Item> { unimplemented!() } }
#[verifier::external]
impl<'a> Iterator for ArrayIter<'a> { type Item = Value<'a>; fn next(&mut self) -> Option<Self::Item> { unimplemented!() } }

impl<'a> ObjectIter<'a> {
    #[verifier::external_body]
    pub fn step(&mut self) -> (r: Option<(&'a str, Value<'a>)>)
        ensures
            old(self).rest().len() == 0 ==> r is None && final(self).rest() == old(self).rest(),
            old(self).rest().len() > 0 ==> {
                &&& r matches Some((k, v)) && (k@, json(v)) == old(self).rest()[0]
                &&& final(self).rest() == old(self).rest().drop_first()
            },
    { unimplemented!() }
}
impl<'a> ArrayIter<'a> {
    #[verifier::external_body]
    pub fn step(&mut self) -> (r: Option<Value<'a>>)
        ensures
            old(self).rest().len() == 0 ==> r is None && final(self).rest() == old(self).rest(),
            old(self).rest().len() > 0 ==> (r matches Some(v) && json(v) == old(self).rest()[0]) && final(self).rest() == old(self).rest().drop_first(),
    { unimplemented!() }
}

#[verifier::external_body]
pub fn type_matches(bits: u8, v: Value<'_>) -> (r: bool) ensures r == has_type(bits, json(v)) { unimplemented!() }

#[verifier::external_body]
pub fn is_container(v: Value<'_>) -> (r: bool) ensures r == (json(v) is Arr || json(v) is Obj) { unimplemented!() }

/// The depth flag, in the support module: set by `near`, read and cleared
/// by `verdict`.
#[verifier::external_body]
pub fn near() -> (r: bool) ensures !r { unimplemented!() }
#[verifier::external_body]
pub fn take() -> bool { unimplemented!() }

/// The members from the `n`th on.
#[verifier::external_body]
pub fn from<'a>(v: Value<'a>, n: usize) -> (it: ObjectIter<'a>)
    ensures n <= members(json(v)).len() ==> it.rest() == members(json(v)).skip(n as int), it.rest().len() < usize::MAX,
{ unimplemented!() }

} // verus!

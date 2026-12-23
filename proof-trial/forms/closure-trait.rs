use vstd::prelude::*;
verus! {
// A generic loop of the support module, its object a trait whose code calls
// back into the function that runs the loop.
pub trait Object { fn member(&self, v: u8, d: u32) -> bool; }
#[verifier::exec_allows_no_decreases_clause]
pub fn walk<O: Object>(o: &O, v: u8, d: u32) -> bool { if v == 0 { true } else { o.member(v - 1, d) } }
pub struct M1;
impl Object for M1 { #[verifier::exec_allows_no_decreases_clause] fn member(&self, v: u8, d: u32) -> bool { f0(v, d) } }
#[verifier::exec_allows_no_decreases_clause]
pub fn f0(v: u8, d: u32) -> bool { if d >= 4000 { false } else { walk(&M1, v, d + 1) } }
}

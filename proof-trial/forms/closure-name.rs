use vstd::prelude::*;
verus! {
#[verifier::exec_allows_no_decreases_clause]
pub fn walk<F: Fn(u8, u32) -> bool>(f: F, v: u8, d: u32) -> bool requires forall|a: u8, b: u32| call_requires(f, (a, b)) { if v == 0 { true } else { f(v - 1, d) } }
#[verifier::exec_allows_no_decreases_clause]
pub fn m1(v: u8, d: u32) -> bool { f0(v, d) }
#[verifier::exec_allows_no_decreases_clause]
pub fn f0(v: u8, d: u32) -> bool { if d >= 4000 { false } else { walk(m1, v, d + 1) } }
}

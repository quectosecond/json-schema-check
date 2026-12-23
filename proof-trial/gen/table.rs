//! `rt::Table`: the names hashed when the code is generated (`Em::table`)
//! and looked up at run time (`rt::Table::find`), proved once for every
//! list of distinct names.
use vstd::prelude::*;
use vstd::string::*;
use crate::sem::*;

verus! {

// Pointers of 64 bits, as smalti-json's proofs assume.
global size_of usize == 8;

/// `rt::KeyHead` as data: the first and last eight bytes, the length.
pub type Head = (u64, u64, usize);

pub uninterp spec fn spec_head(key: Seq<char>) -> Head;

pub uninterp spec fn spec_hash(h: Head) -> u64;

/// ASSUMED: `KeyHead::of` is a function of the key, its length in bytes
/// the third part.
#[verifier::external_body]
pub fn head_of(key: &str) -> (h: Head)
    ensures h == spec_head(key@),
{
    let b = key.as_bytes();
    let n = b.len();
    let (head, tail) = if let (Some(h), Some(t)) = (b.first_chunk::<8>(), b.last_chunk::<8>()) {
        (u64::from_le_bytes(*h), u64::from_le_bytes(*t))
    } else if let (Some(h), Some(t)) = (b.first_chunk::<4>(), b.last_chunk::<4>()) {
        (u64::from(u32::from_le_bytes(*h)), u64::from(u32::from_le_bytes(*t)))
    } else if let (Some(&f), Some(&l)) = (b.first(), b.last()) {
        let x = u64::from(f) | u64::from(b[n / 2]) << 8 | u64::from(l) << 16;
        (x, x)
    } else {
        (0, 0)
    };
    (head, tail, n)
}

/// ASSUMED: `KeyHead::hash` is a function of the head (its quality is not
/// the proof's business).
#[verifier::external_body]
pub fn hash(h: Head) -> (x: u64)
    ensures x == spec_hash(h),
{
    const K: u64 = 0x9e37_79b9_7f4a_7c15;
    let x = h.0 ^ h.1.rotate_left(32) ^ (h.2 as u64).wrapping_mul(K);
    (x ^ (x >> 29)).wrapping_mul(K)
}

/// ASSUMED: names of up to 16 bytes are equal where their heads are (the
/// two chunks cover every byte).
#[verifier::external_body]
pub proof fn axiom_heads(a: Seq<char>, b: Seq<char>)
    requires spec_head(a) == spec_head(b), spec_head(a).2 <= 16,
    ensures a == b,
{
}

pub struct Table {
    pub shift: u32,
    pub mask: usize,
    pub slots: Vec<u32>,
    pub heads: Vec<Head>,
    pub names: Vec<String>,
}

/// The bucket `k` steps after `h`.
pub open spec fn at(h: int, k: int, cap: int) -> int {
    if h + k < cap { h + k } else { h + k - cap }
}

pub open spec fn bucket(key: Seq<char>, shift: u32) -> int {
    (spec_hash(spec_head(key)) >> shift) as int
}

/// Name `j` is `k` steps after its bucket, no empty bucket before it.
pub open spec fn placed(slots: Seq<u32>, h: int, j: int, k: int) -> bool {
    &&& 0 <= k < slots.len()
    &&& slots[at(h, k, slots.len() as int)] == j + 1
    &&& forall|i: int| 0 <= i < k ==> slots[#[trigger] at(h, i, slots.len() as int)] != 0
}

/// Name `j` is where a lookup finds it.
pub open spec fn found(t: Table, j: int) -> bool {
    exists|k: int| #[trigger] placed(t.slots@, bucket(t.names@[j]@, t.shift), j, k)
}

/// What a module's table data must satisfy (`Table::wf`, with `found`).
pub open spec fn sized(t: Table) -> bool {
    exists|b: u64| 1 <= b <= 32 && t.shift == 64 - b && t.mask == (1u64 << b) - 1 && t.slots@.len() == t.mask + 1
}

impl Table {
    pub open spec fn wf(self) -> bool {
        &&& sized(self)
        &&& self.heads@.len() == self.names@.len()
        &&& distinct(self.names@)
        &&& forall|i: int| 0 <= i < self.names@.len() ==> #[trigger] self.heads@[i] == spec_head(self.names@[i]@)
        &&& forall|h: int| 0 <= h < self.slots@.len() ==> #[trigger] self.slots@[h] <= self.names@.len()
        &&& exists|h: int| 0 <= h < self.slots@.len() && #[trigger] self.slots@[h] == 0
        &&& forall|j: int| 0 <= j < self.names@.len() ==> #[trigger] found(self, j)
    }

    /// What `find` gives; nothing of a table whose data is wrong.
    pub open spec fn spec_find(self, key: Seq<char>) -> Option<int> {
        if self.wf() { slot_of(self.names@, key) } else { arbitrary() }
    }

    /// `rt::Table::find`, `None` for its `u32::MAX`.
    pub fn find(&self, key: &str) -> (r: Option<u32>)
        requires
            self.wf(),
        ensures
            r matches Some(i) ==> self.spec_find(key@) == Some(i as int),
            r is None ==> self.spec_find(key@) is None,
    {
        let k = head_of(key);
        let x = hash(k);
        let ghost cap = self.slots@.len() as int;
        let ghost h0 = bucket(key@, self.shift);
        proof { lemma_bucket(*self, x); }
        let mut h = (x >> self.shift) as usize;
        let ghost mut n: int = 0;
        loop
            invariant
                self.wf(), cap == self.slots@.len(), k == spec_head(key@), h0 == bucket(key@, self.shift),
                0 <= h0 < cap, 0 <= n < cap, h == at(h0, n, cap),
                forall|i: int| 0 <= i < n ==> {
                    let e = #[trigger] self.slots@[at(h0, i, cap)];
                    e != 0 && self.names@[e - 1]@ != key@
                },
            decreases cap - n,
        {
            let e = self.slots[h];
            if e == 0 {
                proof {
                    if exists|j: int| is_slot(self.names@, key@, j) {
                        let j = choose|j: int| is_slot(self.names@, key@, j);
                        assert(self.names@[j]@ == key@);
                        assert(found(*self, j));
                        let kj = choose|kj: int| #[trigger] placed(self.slots@, bucket(self.names@[j]@, self.shift), j, kj);
                        if n < kj {
                            assert(self.slots@[at(h0, n, cap)] != 0);
                        } else if kj < n {
                            assert(self.slots@[at(h0, kj, cap)] == j + 1);
                        }
                    }
                }
                return None;
            }
            let i = (e - 1) as usize;
            let (hd, tl, ln) = self.heads[i];
            if hd == k.0 && tl == k.1 && ln == k.2 && (k.2 <= 16 || self.names[i].as_str() == key) {
                proof {
                    let name = self.names@[i as int]@;
                    if k.2 <= 16 { axiom_heads(name, key@); }
                    assert(is_slot(self.names@, key@, i as int));
                }
                return Some(i as u32);
            }
            proof {
                lemma_next(*self, h);
                assert(self.slots@[at(h0, n, cap)] == e);
                assert(self.names@[e - 1]@ != key@) by {
                    assert(self.heads@[i as int] == spec_head(self.names@[i as int]@));
                }
                if n + 1 == cap {
                    let z = choose|z: int| 0 <= z < cap && #[trigger] self.slots@[z] == 0;
                    let s = if z >= h0 { z - h0 } else { z - h0 + cap };
                    assert(at(h0, s, cap) == z);
                }
                n = n + 1;
            }
            h = (h + 1) & self.mask;
        }
    }
}

proof fn lemma_bucket(t: Table, x: u64)
    requires sized(t),
    ensures (x >> t.shift) as int <= t.mask, (x >> t.shift) <= usize::MAX,
{
    let b = choose|b: u64| 1 <= b <= 32 && t.shift == 64 - b && t.mask == (1u64 << b) - 1 && t.slots@.len() == t.mask + 1;
    let s = t.shift as u64;
    assert(x >> s <= sub(1u64 << b, 1)) by (bit_vector)
        requires 1 <= b <= 32, s == 64 - b;
    assert(1u64 << b >= 1) by (bit_vector) requires 1 <= b <= 32;
}

proof fn lemma_next(t: Table, h: usize)
    requires sized(t), h <= t.mask,
    ensures h + 1 <= usize::MAX, (h + 1) as usize & t.mask == if h == t.mask { 0 } else { h + 1 },
{
    let b = choose|b: u64| 1 <= b <= 32 && t.shift == 64 - b && t.mask == (1u64 << b) - 1 && t.slots@.len() == t.mask + 1;
    let (x, m) = (h as u64, t.mask as u64);
    assert(1u64 << b >= 1 && 1u64 << b <= 0x1_0000_0000) by (bit_vector) requires 1 <= b <= 32;
    assert(add(x, 1) & m == if x == m { 0 } else { add(x, 1) }) by (bit_vector)
        requires 1 <= b <= 32, m == sub(1u64 << b, 1), x <= m;
}

/// `Em::table`: the data of a static table, for any distinct names.
pub fn build(names: &Vec<String>) -> (t: Table)
    requires
        distinct(names@),
        names@.len() < 0x1000_0000,
    ensures
        t.wf(),
        forall|key: Seq<char>| #[trigger] t.spec_find(key) == slot_of(names@, key),
{
    let mut b: u64 = 1;
    let mut cap: usize = 2;
    assert(1u64 << 1u64 == 2) by (bit_vector);
    while cap < names.len() * 2
        invariant
            names@.len() < 0x1000_0000, 1 <= b <= 30, cap == 1u64 << b, 2 <= cap <= 0x4000_0000,
        decreases 0x4000_0000 - cap,
    {
        assert(b < 30 && 1u64 << add(b, 1) == mul(2, 1u64 << b) && 1u64 << b <= 0x2000_0000) by (bit_vector)
            requires 1 <= b <= 30, 1u64 << b < 0x2000_0000;
        cap = cap * 2;
        b = b + 1;
    }
    let mut copy: Vec<String> = Vec::new();
    let mut heads: Vec<Head> = Vec::new();
    let mut slots: Vec<u32> = Vec::new();
    let mut z = 0;
    while z < cap
        invariant z <= cap, slots@.len() == z, forall|h: int| 0 <= h < z ==> #[trigger] slots@[h] == 0,
        decreases cap - z,
    {
        slots.push(0);
        z += 1;
    }
    let shift = (64 - b) as u32;
    let ghost mut free: Set<int> = vstd::set_lib::set_int_range(0, cap as int);
    proof { vstd::set_lib::lemma_int_range(0, cap as int); }
    let mut t = Table { shift, mask: cap - 1, slots, heads, names: copy };
    let mut i: usize = 0;
    proof { assert(sized(t)) by { assert(1 <= b <= 32 && t.shift == 64 - b); } }
    while i < names.len()
        invariant
            i <= names@.len(), names@.len() < 0x1000_0000, distinct(names@), names@.len() * 2 <= cap,
            sized(t), t.slots@.len() == cap, t.names@.len() == i, t.heads@.len() == i,
            forall|j: int| 0 <= j < i ==> (#[trigger] t.names@[j])@ == names@[j]@,
            forall|j: int| 0 <= j < i ==> #[trigger] t.heads@[j] == spec_head(t.names@[j]@),
            forall|h: int| 0 <= h < cap ==> #[trigger] t.slots@[h] <= i,
            forall|j: int| 0 <= j < i ==> #[trigger] found(t, j),
            free.len() == cap - i,
            forall|h: int| #[trigger] free.contains(h) ==> 0 <= h < cap && t.slots@[h] == 0,
        decreases names@.len() - i,
    {
        let k = head_of(names[i].as_str());
        let x = hash(k);
        proof { lemma_bucket(t, x); }
        let mut h = (x >> t.shift) as usize;
        let ghost h0 = h as int;
        let ghost key = names@[i as int]@;
        let ghost mut n: int = 0;
        assert(exists|z: int| free.contains(z)) by {
            if forall|z: int| !free.contains(z) { assert(free =~= Set::empty()); }
        }
        let ghost z = choose|z: int| free.contains(z);
        while t.slots[h] != 0
            invariant
                sized(t), t.slots@.len() == cap, 0 <= h0 < cap, 0 <= n < cap, h == at(h0, n, cap as int),
                0 <= z < cap, t.slots@[z] == 0,
                forall|j: int| 0 <= j < n ==> t.slots@[#[trigger] at(h0, j, cap as int)] != 0,
            decreases cap - n,
        {
            proof {
                lemma_next(t, h);
                if n + 1 == cap {
                    let s = if z >= h0 { z - h0 } else { z - h0 + cap };
                    assert(at(h0, s, cap as int) == z);
                }
                n = n + 1;
            }
            h = (h + 1) & t.mask;
        }
        let ghost old = t;
        t.slots.set(h, i as u32 + 1);
        t.heads.push(k);
        t.names.push(names[i].clone());
        proof {
            assert(placed(t.slots@, h0, i as int, n)) by {
                assert forall|j: int| 0 <= j < n implies t.slots@[#[trigger] at(h0, j, cap as int)] != 0 by {}
            }
            assert(t.names@[i as int]@ == key);
            assert forall|j: int| 0 <= j < i + 1 implies #[trigger] found(t, j) by {
                if j < i {
                    assert(t.names@[j] == old.names@[j]);
                    let hj = bucket(old.names@[j]@, old.shift);
                    lemma_bucket(old, spec_hash(spec_head(old.names@[j]@)));
                    assert(found(old, j));
                    let kj = choose|kj: int| #[trigger] placed(old.slots@, hj, j, kj);
                    assert(placed(old.slots@, hj, j, kj));
                    assert(placed(t.slots@, hj, j, kj)) by {
                        assert forall|s: int| 0 <= s < kj implies t.slots@[#[trigger] at(hj, s, cap as int)] != 0 by {
                            assert(old.slots@[at(hj, s, cap as int)] != 0);
                        }
                    }
                    assert(bucket(t.names@[j]@, t.shift) == hj);
                    assert(found(t, j));
                } else {
                    assert(bucket(t.names@[j]@, t.shift) == h0);
                    assert(placed(t.slots@, bucket(t.names@[j]@, t.shift), j, n));
                    assert(found(t, j));
                }
            }
            free = free.remove(if free.contains(h as int) { h as int } else { z });
            assert forall|y: int| #[trigger] free.contains(y) implies 0 <= y < cap && t.slots@[y] == 0 by {}
        }
        i += 1;
    }
    proof {
        assert(exists|z: int| free.contains(z)) by {
            if forall|z: int| !free.contains(z) { assert(free =~= Set::empty()); }
        }
        let z = choose|z: int| free.contains(z);
        assert(t.slots@[z] == 0);
        assert(distinct(t.names@));
        assert(t.wf());
        assert forall|key: Seq<char>| #[trigger] t.spec_find(key) == slot_of(names@, key) by {
            assert forall|k: int| #[trigger] is_slot(t.names@, key, k) implies is_slot(names@, key, k) by {
                assert(t.names@[k]@ == names@[k]@);
            }
            if exists|k: int| is_slot(names@, key, k) {
                let k = choose|k: int| is_slot(names@, key, k);
                assert(t.names@[k]@ == names@[k]@);
                assert(is_slot(t.names@, key, k));
                let k2 = choose|k: int| is_slot(t.names@, key, k);
                assert(names@[k2]@ == names@[k]@);
            }
        }
    }
    t
}

} // verus!

//! The bundled metaschemas (`metaschemas/`, compiled into the library by
//! `src/registry.rs`) are the files `tools/fetch_metaschemas.sh` names, each
//! with the SHA-256 it pins, and no others. A changed byte there would
//! change what every schema is checked against.

use std::collections::BTreeMap;
use std::path::Path;

/// SHA-256 (FIPS 180-4), for this test alone: the crate has no dependency
/// that has it.
fn sha256(bytes: &[u8]) -> String {
    // The fractional parts of the square and cube roots of the first primes.
    fn root_bits(p: u64, cube: bool) -> u32 {
        // floor(root(p) * 2^32) mod 2^32, by bisection on integers.
        let (mut lo, mut hi) = (0u128, 1u128 << 40);
        while hi - lo > 1 {
            let mid = (lo + hi) / 2;
            let below = if cube {
                // mid^3 <= p * 2^96, compared without overflow
                mid * mid <= ((u128::from(p) << 96) / mid)
            } else {
                mid * mid <= u128::from(p) << 64
            };
            if below {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        lo as u32
    }
    let primes: Vec<u64> = (2..312u64)
        .filter(|n| (2..*n).all(|d| n % d != 0))
        .collect();
    let k: Vec<u32> = primes.iter().map(|&p| root_bits(p, true)).collect();
    let mut h: Vec<u32> = primes[..8].iter().map(|&p| root_bits(p, false)).collect();
    assert_eq!(k.len(), 64);
    let mut m = bytes.to_vec();
    m.push(0x80);
    while m.len() % 64 != 56 {
        m.push(0);
    }
    m.extend((bytes.len() as u64 * 8).to_be_bytes());
    for block in m.chunks(64) {
        let mut w: Vec<u32> = block
            .chunks(4)
            .map(|c| u32::from_be_bytes(c.try_into().unwrap()))
            .collect();
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w.push(
                w[i - 16]
                    .wrapping_add(s0)
                    .wrapping_add(w[i - 7])
                    .wrapping_add(s1),
            );
        }
        let mut v = h.clone();
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7]
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(k[i])
                .wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v.rotate_right(1);
            v[4] = v[4].wrapping_add(t1);
            v[0] = t1.wrapping_add(t2);
        }
        for (a, b) in h.iter_mut().zip(v) {
            *a = a.wrapping_add(b);
        }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

#[test]
fn sha256_of_the_standard_examples() {
    assert_eq!(
        sha256(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        sha256(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );
}

/// Every file under `dir`, by its path relative to `base`.
fn files(dir: &Path, base: &Path, out: &mut BTreeMap<String, String>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            files(&p, base, out);
        } else if p.extension().is_some_and(|x| x == "json") {
            let name = p.strip_prefix(base).unwrap().to_str().unwrap();
            out.insert(name.replace('\\', "/"), sha256(&std::fs::read(&p).unwrap()));
        }
    }
}

#[test]
fn the_bundled_metaschemas_are_the_pinned_files() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let script = root.join("tools/fetch_metaschemas.sh");
    let script = std::fs::read_to_string(script).expect("tools/fetch_metaschemas.sh");
    let list = script
        .split_once("<<'FILES_EOF'\n")
        .and_then(|(_, rest)| rest.split_once("\nFILES_EOF\n"))
        .expect("the script's list of files")
        .0;
    let pinned: BTreeMap<String, String> = list
        .lines()
        .map(|l| {
            let f: Vec<&str> = l.split(' ').collect();
            assert_eq!(f.len(), 4, "{l}");
            (format!("{}/{}", f[0], f[2]), f[3].to_string())
        })
        .collect();
    assert_eq!(pinned.len(), 17);
    let dir = root.join("metaschemas");
    let mut found = BTreeMap::new();
    files(&dir, &dir, &mut found);
    assert_eq!(found, pinned);
}

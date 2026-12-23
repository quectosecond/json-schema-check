//! An input as a case: a schema with the documents beside it, the dialect it
//! is read as, and a few instances.
//!
//! **The first byte** is the mode: bit 0 set, the rest drives the generator
//! ([`crate::generate`]); clear, the rest is the text itself. Bits 1 and 2:
//! the dialect of a document without `$schema` (0 and 3 draft 2020-12, 1
//! 2019-09, 2 draft 7). The other five are a target's own ([`Case::knobs`]).
//!
//! **A text** is split at NUL bytes, which no JSON text holds: the schema,
//! then its instances, and any part that starts with `@` a document more:
//! `@URI`, a line feed, its text.

use json_schema_check::registry::{DRAFT_7, DRAFT_2019_09, DRAFT_2020_12};
use libfuzzer_sys::arbitrary::Unstructured;

use crate::generate;

/// The schema's retrieval URI.
pub const BASE: &str = "https://jsc.invalid/s.json";

/// The most instances a case keeps.
const INSTANCES: usize = 6;
/// The most documents beside the schema.
const DOCS: usize = 4;

#[derive(Clone, Debug)]
pub struct Case {
    /// What a document without `$schema` is read as.
    pub dialect: &'static str,
    /// Each document's URI and text, the schema's first.
    pub docs: Vec<(String, Vec<u8>)>,
    pub instances: Vec<Vec<u8>>,
    /// The mode byte's upper five bits.
    pub knobs: u8,
    /// The schema was generated, not written in the input.
    pub generated: bool,
    /// A hash of the input: which of the costlier questions this input is
    /// asked, so that none makes every input slow.
    pub roll: u64,
}

impl Case {
    /// The case an input holds; `None` for the empty input.
    pub fn decode(data: &[u8]) -> Option<Case> {
        Case::decode_with(data, generate::case)
    }

    /// [`Self::decode`], a generated schema made by [`generate::deep`].
    pub fn decode_deep(data: &[u8]) -> Option<Case> {
        Case::decode_with(data, |u, _| generate::deep(u))
    }

    fn decode_with(
        data: &[u8],
        generate: impl FnOnce(&mut Unstructured<'_>, &str) -> generate::Generated,
    ) -> Option<Case> {
        let (&mode, rest) = data.split_first()?;
        let dialect = match mode >> 1 & 3 {
            1 => DRAFT_2019_09,
            2 => DRAFT_7,
            _ => DRAFT_2020_12,
        };
        let mut case = Case {
            dialect,
            docs: Vec::new(),
            instances: Vec::new(),
            knobs: mode >> 3,
            generated: mode & 1 != 0,
            // FNV-1a, its upper bits, the better mixed ones.
            roll: data.iter().fold(0xCBF2_9CE4_8422_2325u64, |h, &b| {
                (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01B3)
            }) >> 32,
        };
        if case.generated {
            let g = generate(&mut Unstructured::new(rest), dialect);
            case.docs = vec![(BASE.to_string(), g.schema.into_bytes())];
            case.instances = g.instances.into_iter().map(String::into_bytes).collect();
            return Some(case);
        }
        let mut parts = rest.split(|&b| b == 0);
        let schema = parts.next().unwrap_or_default();
        case.docs.push((BASE.to_string(), schema.to_vec()));
        for p in parts {
            if let Some(doc) = p.strip_prefix(b"@") {
                let cut = doc.iter().position(|&b| b == b'\n').unwrap_or(doc.len());
                if let Ok(uri) = std::str::from_utf8(&doc[..cut])
                    && case.docs.len() <= DOCS
                {
                    let text = doc.get(cut + 1..).unwrap_or_default();
                    case.docs.push((uri.to_string(), text.to_vec()));
                }
            } else if case.instances.len() < INSTANCES {
                case.instances.push(p.to_vec());
            }
        }
        if case.instances.is_empty() {
            let few: [&[u8]; 4] = [b"1", b"\"ab\"", b"[1,\"a\",[]]", b"{\"a\":1,\"b\":{}}"];
            case.instances = few.map(<[u8]>::to_vec).to_vec();
        }
        Some(case)
    }
}

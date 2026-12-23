//! The benchmark cases: read from a set list (bench/sets/*.txt, written by
//! bench/select_sets.py) and the data under data/bench/.
//!
//! A case is one schema with one instance set. Every case is held as bytes,
//! the input both sides parse: files as fetched, and the cases jsonschema's
//! benchmarks keep inside a JSON file or build in code as serde_json writes
//! them (members in key order, as jsonschema's own benchmarks see them).

use serde_json::{json, Value};
use std::fs;
use std::path::Path;

/// The verdict the data expects for an instance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Expect {
    Valid,
    Invalid,
    Unknown,
}

/// The draft a case is run under, on every side: the one its `draft` line
/// names, or else its schema's `$schema` (draft 7 under either scheme, as
/// `jsonschema` reads it), or 2020-12 for a schema without one
/// (bench/README.md, "The sets").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaseDraft {
    D7,
    D2019,
    D2020,
}

impl CaseDraft {
    fn of(schema: &[u8]) -> CaseDraft {
        let v: Value = serde_json::from_slice(schema).unwrap_or(Value::Null);
        match v
            .get("$schema")
            .and_then(Value::as_str)
            .map(|s| s.trim_end_matches('#'))
        {
            Some(
                "http://json-schema.org/draft-07/schema"
                | "https://json-schema.org/draft-07/schema",
            ) => CaseDraft::D7,
            Some("https://json-schema.org/draft/2019-09/schema") => CaseDraft::D2019,
            _ => CaseDraft::D2020,
        }
    }
}

pub struct Case {
    pub id: String,
    /// The URI the schema is loaded under, on both sides.
    pub uri: String,
    pub schema: Vec<u8>,
    /// Other documents the schema refers to: (URI, bytes), loaded on both sides.
    pub resources: Vec<(String, Vec<u8>)>,
    pub instances: Vec<(Expect, Vec<u8>)>,
    pub draft: CaseDraft,
}

impl Case {
    pub fn bytes(&self) -> usize {
        self.instances.iter().map(|(_, b)| b.len()).sum()
    }
}

fn read(data: &Path, rel: &str) -> Vec<u8> {
    fs::read(data.join(rel)).unwrap_or_else(|e| panic!("{}: {e}", data.join(rel).display()))
}

fn expect(label: &str) -> Expect {
    match label {
        "valid" => Expect::Valid,
        "invalid" => Expect::Invalid,
        _ => Expect::Unknown,
    }
}

/// The URI cases without one of their own are loaded under.
const DEFAULT_URI: &str = "https://json-schema-check.invalid/bench/schema.json";

fn to_bytes(v: &Value) -> Vec<u8> {
    serde_json::to_vec(v).expect("a serde_json value writes")
}

/// Reads the cases of one set list.
pub fn load(set: &Path, data: &Path) -> Vec<Case> {
    let text = fs::read_to_string(set).unwrap_or_else(|e| panic!("{}: {e}", set.display()));
    let js = data.join("jsonschema/crates/benchmark/data");
    let keywords: Vec<Value> =
        serde_json::from_slice(&read(&js, "keywords.json")).expect("keywords.json parses");
    let errors: Vec<Value> =
        serde_json::from_slice(&read(&js, "errors.json")).expect("errors.json parses");
    let mut out: Vec<Case> = Vec::new();
    // The cases whose draft a `draft` line sets.
    let mut explicit: Vec<String> = Vec::new();
    for line in text.lines() {
        let mut f: Vec<&str> = line.split_whitespace().collect();
        if f.is_empty() || f[0].starts_with('#') {
            continue;
        }
        // A file's path is the rest of its line: a few SchemaStore test
        // instances have spaces in their names.
        if matches!(f[0], "schema" | "resource" | "instance") {
            f = line.splitn(3, ' ').collect();
        }
        match f[0] {
            "case" => {
                let (id, kind) = (f[1].to_string(), f[2]);
                let mut case = Case {
                    id,
                    uri: DEFAULT_URI.to_string(),
                    schema: Vec::new(),
                    resources: Vec::new(),
                    instances: Vec::new(),
                    draft: CaseDraft::D2020,
                };
                match kind {
                    "keyword" => {
                        let kb = keywords
                            .iter()
                            .find(|k| k["name"] == f[3])
                            .unwrap_or_else(|| panic!("no keyword case {}", f[3]));
                        case.schema = to_bytes(&kb["schema"]);
                        for inst in kb[f[4]].as_array().expect("an instance list") {
                            case.instances.push((expect(f[4]), to_bytes(inst)));
                        }
                    }
                    "error" => {
                        let eb = errors
                            .iter()
                            .find(|k| k["name"] == f[3])
                            .unwrap_or_else(|| panic!("no error case {}", f[3]));
                        case.schema = to_bytes(&eb["schema"]);
                        case.instances
                            .push((Expect::Invalid, to_bytes(&eb["instance"])));
                    }
                    "generated" => {
                        let (schema, instance) = generated(f[3]);
                        case.schema = to_bytes(&schema);
                        case.instances.push((Expect::Invalid, to_bytes(&instance)));
                    }
                    "file" => {}
                    other => panic!("unknown case kind {other}"),
                }
                out.push(case);
            }
            "schema" => {
                let c = out.last_mut().expect("a case before its schema");
                c.uri = f[1].to_string();
                c.schema = read(data, f[2]);
            }
            "resource" => {
                let c = out.last_mut().expect("a case before its resources");
                c.resources.push((f[1].to_string(), read(data, f[2])));
            }
            "instance" => {
                let c = out.last_mut().expect("a case before its instances");
                c.instances.push((expect(f[1]), read(data, f[2])));
            }
            "draft" => {
                let c = out.last_mut().expect("a case before its draft");
                c.draft = match f[1] {
                    "7" => CaseDraft::D7,
                    "2019-09" => CaseDraft::D2019,
                    "2020-12" => CaseDraft::D2020,
                    other => panic!("unknown draft {other}"),
                };
                explicit.push(c.id.clone());
            }
            other => panic!("{}: unknown line {other:?}", set.display()),
        }
    }
    for c in out.iter_mut().filter(|c| !explicit.contains(&c.id)) {
        c.draft = CaseDraft::of(&c.schema);
    }
    out
}

/// The cases jsonschema's benchmarks build in code: its
/// `benches/unevaluated_properties.rs` and `benches/unevaluated_items.rs`
/// (jsonschema 0.60.2, MIT licence, Copyright (c) 2020-2026 Dmitry
/// Dygalo), rebuilt here with the same schema and instance.
fn generated(name: &str) -> (Value, Value) {
    match name {
        "unevaluated_properties" => {
            let mut properties = serde_json::Map::new();
            for i in 0..50 {
                properties.insert(format!("prop{i}"), json!({"type": "string"}));
            }
            let schema = json!({
                "$schema": "https://json-schema.org/draft/2020-12/schema",
                "type": "object",
                "properties": properties,
                "patternProperties": {
                    "^meta_": {"type": "string"}
                },
                "allOf": [
                    {
                        "if": {"properties": {"type": {"const": "user"}}},
                        "then": {
                            "properties": {
                                "email": {"type": "string", "format": "email"},
                                "age": {"type": "integer", "minimum": 0}
                            }
                        },
                        "else": {"properties": {"organization": {"type": "string"}}}
                    }
                ],
                "anyOf": [
                    {"properties": {"status": {"enum": ["active", "inactive"]}}},
                    {"properties": {"archived": {"type": "boolean"}}}
                ],
                "dependentSchemas": {
                    "credit_card": {"properties": {"billing_address": {"type": "string"}}}
                },
                "unevaluatedProperties": false
            });
            let mut obj = serde_json::Map::new();
            for i in 0..50 {
                obj.insert(format!("prop{i}"), json!("value"));
            }
            obj.insert("unexpected".to_string(), json!("property"));
            (schema, Value::Object(obj))
        }
        "unevaluated_items" => {
            let schema = json!({
                "$schema": "https://json-schema.org/draft/2020-12/schema",
                "type": "array",
                "prefixItems": [
                    {"type": "string"},
                    {"type": "number"},
                    {"type": "boolean"}
                ],
                "contains": {
                    "type": "object",
                    "properties": {"special": {"type": "boolean"}}
                },
                "allOf": [
                    {
                        "if": {"contains": {"const": "trigger"}},
                        "then": {
                            "prefixItems": [
                                {"type": "string"},
                                {"type": "number"},
                                {"type": "boolean"},
                                {"type": "string"}
                            ]
                        },
                        "else": {
                            "prefixItems": [
                                {"type": "string"},
                                {"type": "number"},
                                {"type": "boolean"},
                                {"type": "number"}
                            ]
                        }
                    }
                ],
                "anyOf": [
                    {"contains": {"type": "string"}},
                    {"contains": {"type": "number"}}
                ],
                "oneOf": [
                    {
                        "prefixItems": [
                            {"type": "string"},
                            {"type": "number"},
                            {"type": "boolean"},
                            {"type": "string"},
                            {"type": "array"}
                        ]
                    },
                    {
                        "prefixItems": [
                            {"type": "string"},
                            {"type": "number"},
                            {"type": "boolean"},
                            {"type": "number"},
                            {"type": "object"}
                        ]
                    }
                ],
                "unevaluatedItems": false
            });
            let instance = json!(["string", 42, true, 123, {"special": true}, "unexpected"]);
            (schema, instance)
        }
        other => panic!("no generated case {other}"),
    }
}

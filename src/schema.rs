//! Compiling a schema: finding every resource and anchor in the registry,
//! resolving `$ref` and `$dynamicRef`, and turning each subschema reached
//! into a `Node` once, so that many instances validate against one
//! compiled form. The tree of nodes is then lowered into the instruction
//! array that validation runs (`program.rs`); the tree is where the
//! keywords are read and checked.
//!
//! **Drafts** (`PLAN.md`, stage 4c). Each subschema is read by the front
//! end of its dialect's draft (`Draft`: 2020-12, 2019-09 or 7, by its
//! `$schema` or its document's), into the same `Keywords`: draft 7's and
//! 2019-09's array `items` and `additionalItems` as `prefixItems` and
//! `items`, draft 7's `dependencies` as `dependentRequired` and
//! `dependentSchemas`, 2019-09's `$recursiveRef` and `$recursiveAnchor` as
//! a dynamic reference and anchor; `definitions` and draft 7's `$id`
//! anchors are the index's. A keyword a draft lacks is not read. What
//! reaches the lowering is the draft's keyword names, for error locations,
//! and whether `contains` marks the items it matches (2020-12 only).
//!
//! **Locations.** A smalti-json `Value` has no identity that outlives a
//! borrow and no way back to its position (FINDINGS.md, "Value identity"),
//! so every subschema is named by its document and its JSON Pointer, a
//! `Loc`, and the compiler carries pointers along as it walks.

use std::collections::HashMap;
use std::sync::OnceLock;

use smalti_json::{Value, ValueType};

use crate::num::Num;
use crate::pointer;
use crate::registry::{DocId, Entry, Registry, DRAFT_2019_09, DRAFT_2020_12, DRAFT_7};
use crate::uri;

/// A draft, with a bit of its own (for [`SUBSCHEMAS`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum Draft {
    D7 = 1,
    D2019 = 2,
    #[default]
    D2020 = 4,
}

impl Draft {
    /// The draft whose metaschema `uri` names (draft 7's under either
    /// scheme, as it is often written).
    fn of_uri(uri: &str) -> Option<Draft> {
        match uri::split_fragment(uri).0 {
            DRAFT_2020_12 => Some(Draft::D2020),
            DRAFT_2019_09 => Some(Draft::D2019),
            DRAFT_7 | "https://json-schema.org/draft-07/schema" => Some(Draft::D7),
            _ => None,
        }
    }

    /// The vocabularies of the draft's own metaschema.
    fn vocab(self) -> u8 {
        match self {
            Draft::D7 => vocab::ALL & !vocab::UNEVALUATED,
            _ => vocab::ALL,
        }
    }
}

/// The dynamic anchor a 2019-09 `"$recursiveAnchor": true` stands for: a
/// name no `$dynamicAnchor` of a valid schema has (its metaschema asks for
/// a letter or `_` first).
const RECURSIVE: &str = "";

/// A subschema's place: a document and an (escaped) JSON Pointer into it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Loc {
    pub doc: DocId,
    pub ptr: String,
}

impl Loc {
    fn child(&self, tokens: &[&str]) -> Loc {
        let mut ptr = self.ptr.clone();
        for t in tokens {
            pointer::push_token(&mut ptr, t);
        }
        Loc { doc: self.doc, ptr }
    }
}

/// Index of a compiled node.
pub type NodeId = usize;

/// The vocabularies of draft 2020-12, as bits.
#[allow(missing_docs)] // each named for its vocabulary
pub mod vocab {
    pub const CORE: u8 = 1;
    pub const APPLICATOR: u8 = 2;
    pub const UNEVALUATED: u8 = 4;
    pub const VALIDATION: u8 = 8;
    pub const META_DATA: u8 = 16;
    pub const FORMAT_ANNOTATION: u8 = 32;
    pub const CONTENT: u8 = 64;
    pub const ALL: u8 = 127;

    /// 2020-12's vocabularies, then 2019-09's (whose applicator vocabulary
    /// holds `unevaluated*`).
    pub const KNOWN: &[(&str, u8)] = &[
        ("https://json-schema.org/draft/2020-12/vocab/core", CORE),
        (
            "https://json-schema.org/draft/2020-12/vocab/applicator",
            APPLICATOR,
        ),
        (
            "https://json-schema.org/draft/2020-12/vocab/unevaluated",
            UNEVALUATED,
        ),
        (
            "https://json-schema.org/draft/2020-12/vocab/validation",
            VALIDATION,
        ),
        (
            "https://json-schema.org/draft/2020-12/vocab/meta-data",
            META_DATA,
        ),
        (
            "https://json-schema.org/draft/2020-12/vocab/format-annotation",
            FORMAT_ANNOTATION,
        ),
        (
            "https://json-schema.org/draft/2020-12/vocab/content",
            CONTENT,
        ),
        ("https://json-schema.org/draft/2019-09/vocab/core", CORE),
        (
            "https://json-schema.org/draft/2019-09/vocab/applicator",
            APPLICATOR | UNEVALUATED,
        ),
        (
            "https://json-schema.org/draft/2019-09/vocab/validation",
            VALIDATION,
        ),
        (
            "https://json-schema.org/draft/2019-09/vocab/meta-data",
            META_DATA,
        ),
        (
            "https://json-schema.org/draft/2019-09/vocab/format",
            FORMAT_ANNOTATION,
        ),
        (
            "https://json-schema.org/draft/2019-09/vocab/content",
            CONTENT,
        ),
    ];
}

/// Why a schema cannot be compiled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompileError {
    /// Where: the subschema's absolute location (`uri#pointer`).
    pub location: String,
    /// What is wrong there.
    pub message: String,
}

impl core::fmt::Display for CompileError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{}: {}", self.location, self.message)
    }
}

impl std::error::Error for CompileError {}

/// JSON types, as bits for `type`.
#[allow(missing_docs)] // each named for its type
pub mod types {
    pub const NULL: u8 = 1;
    pub const BOOLEAN: u8 = 2;
    pub const OBJECT: u8 = 4;
    pub const ARRAY: u8 = 8;
    pub const NUMBER: u8 = 16;
    pub const STRING: u8 = 32;
    pub const INTEGER: u8 = 64;

    /// The bit of the type `type` calls `s`.
    pub fn from_name(s: &str) -> Option<u8> {
        Some(match s {
            "null" => NULL,
            "boolean" => BOOLEAN,
            "object" => OBJECT,
            "array" => ARRAY,
            "number" => NUMBER,
            "string" => STRING,
            "integer" => INTEGER,
            _ => return None,
        })
    }

    /// The types of `bits` by name, for a message: `string or null`.
    pub fn names(bits: u8) -> String {
        let mut v = Vec::new();
        for (b, n) in [
            (NULL, "null"),
            (BOOLEAN, "boolean"),
            (OBJECT, "object"),
            (ARRAY, "array"),
            (NUMBER, "number"),
            (STRING, "string"),
            (INTEGER, "integer"),
        ] {
            if bits & b != 0 {
                v.push(n);
            }
        }
        v.join(" or ")
    }
}

/// A compiled `pattern`: the ECMA-262 source and its compiled form. A
/// schema's compile holds each distinct source once (`Compiler::pattern`);
/// the [`Keywords`] that use it name it by its place in that table.
pub(crate) struct Pattern {
    pub source: String,
    pub regex: crate::ecma::Pattern,
}

/// `$dynamicRef`: its static target, and the anchor name to look for in the
/// dynamic scope when the static target bookends it (has a matching
/// `$dynamicAnchor`).
pub(crate) struct DynRef {
    pub target: NodeId,
    pub anchor: Option<String>,
}

/// A schema object's keywords, compiled. `None` or empty: keyword absent
/// (or its vocabulary not in use).
#[derive(Default)]
pub(crate) struct Keywords<'r> {
    /// The absolute location (`base#pointer-in-resource`), for messages.
    pub abs: String,
    /// The schema resource this subschema belongs to (dynamic scope).
    pub resource: usize,
    /// The draft it was read as.
    pub(crate) draft: Draft,
    /// `prefix_items` and `items` are a draft 7 or 2019-09 array `items`
    /// and `additionalItems`.
    pub(crate) items_array: bool,

    pub ref_: Option<NodeId>,
    pub dynamic_ref: Option<DynRef>,

    pub all_of: Vec<NodeId>,
    pub any_of: Vec<NodeId>,
    pub one_of: Vec<NodeId>,
    pub not: Option<NodeId>,
    pub if_: Option<NodeId>,
    pub then: Option<NodeId>,
    pub else_: Option<NodeId>,
    pub dependent_schemas: Vec<(String, NodeId)>,

    pub prefix_items: Vec<NodeId>,
    pub items: Option<NodeId>,
    pub contains: Option<NodeId>,
    pub properties: HashMap<String, NodeId>,
    /// Each key's compiled pattern (its place in the compile's table of
    /// patterns) and its subschema.
    pub pattern_properties: Vec<(usize, NodeId)>,
    pub additional_properties: Option<NodeId>,
    pub property_names: Option<NodeId>,

    pub unevaluated_items: Option<NodeId>,
    pub unevaluated_properties: Option<NodeId>,

    pub types: Option<u8>,
    pub enum_: Option<Vec<Value<'r>>>,
    pub const_: Option<Value<'r>>,
    pub multiple_of: Option<Num<'r>>,
    pub maximum: Option<Num<'r>>,
    pub exclusive_maximum: Option<Num<'r>>,
    pub minimum: Option<Num<'r>>,
    pub exclusive_minimum: Option<Num<'r>>,
    pub max_length: Option<u64>,
    pub min_length: Option<u64>,
    /// The compiled pattern: its place in the compile's table of patterns.
    pub pattern: Option<usize>,
    pub max_items: Option<u64>,
    pub min_items: Option<u64>,
    pub unique_items: bool,
    pub max_contains: Option<u64>,
    pub min_contains: Option<u64>,
    pub max_properties: Option<u64>,
    pub min_properties: Option<u64>,
    pub required: Vec<String>,
    pub dependent_required: Vec<(String, Vec<String>)>,

    pub format: Option<String>,
}

/// A compiled subschema.
pub(crate) enum Node<'r> {
    Bool(bool, String),
    Schema(Box<Keywords<'r>>),
}

/// A schema resource (a subschema with `$id`, or a document root): its
/// base URI and its dynamic anchors.
pub(crate) struct Resource {
    /// Read by nothing since the tree became crate-private; kept so that
    /// the change moved no compiled code. Its removal is a change of its own.
    #[allow(dead_code)]
    pub base: String,
    pub dynamic_anchors: HashMap<String, NodeId>,
}

/// A compiled schema, borrowing the registry it was compiled from. Made
/// once, it validates any number of instances:
/// [`is_valid`](Schema::is_valid) for the verdict,
/// [`validate`](Schema::validate) for every error. It is `Send` and `Sync`.
///
/// Inside, it is the tree of `Node`s lowered into one instruction array
/// (`program.rs`), which validation runs.
pub struct Schema<'r> {
    pub(crate) registry: &'r Registry,
    pub(crate) program: crate::program::Program<'r>,
}

/// What the index knows of one schema location.
#[derive(Clone)]
struct Info {
    /// The base URI in effect at this subschema, after its own `$id`.
    base: String,
    /// The `$schema` in effect here, after its own.
    dialect: Option<String>,
}

/// Every resource and anchor of a run of registry documents.
#[derive(Default)]
struct Part {
    resources: HashMap<String, Loc>,
    anchors: HashMap<String, Loc>,
    dynamic_anchors: HashMap<String, Vec<(String, Loc)>>,
    info: HashMap<Loc, Info>,
}

/// Every resource and anchor of a registry: the bundled metaschemas' part,
/// built once per process and shared, then the part of the caller's
/// documents, built for each compile.
///
/// The bundled part is consulted first. That is the order of one index
/// over every document, which this replaces: there the first document to
/// name a URI or an anchor won, and the bundled documents come first. One
/// case could differ, a caller's document retrieved under a URI that a
/// bundled document names only by an embedded `$id`, and it cannot occur:
/// every bundled resource is a bundled document's root, under its
/// retrieval URI (a test checks).
struct Index {
    bundled: Option<&'static Part>,
    own: Part,
}

/// How a keyword holds subschemas.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Holds {
    One,
    Array,
    Object,
}

/// Where each draft keeps subschemas: the keyword, how it holds them, and
/// the drafts that have it (their [`Draft`] bits: 7 every draft, 6 2019-09
/// and 2020-12, 3 draft 7 and 2019-09). In the walk's order: every keyword
/// of one subschema, then the arrays, then the objects.
const SUBSCHEMAS: &[(&str, Holds, u8)] = &[
    ("additionalProperties", Holds::One, 7),
    ("items", Holds::One, 7),
    ("contains", Holds::One, 7),
    ("propertyNames", Holds::One, 7),
    ("if", Holds::One, 7),
    ("then", Holds::One, 7),
    ("else", Holds::One, 7),
    ("not", Holds::One, 7),
    ("unevaluatedItems", Holds::One, 6),
    ("unevaluatedProperties", Holds::One, 6),
    ("contentSchema", Holds::One, 6),
    ("additionalItems", Holds::One, 3),
    ("allOf", Holds::Array, 7),
    ("anyOf", Holds::Array, 7),
    ("oneOf", Holds::Array, 7),
    ("prefixItems", Holds::Array, 4),
    ("items", Holds::Array, 3),
    ("$defs", Holds::Object, 6),
    ("definitions", Holds::Object, 3),
    ("properties", Holds::Object, 7),
    ("patternProperties", Holds::Object, 7),
    ("dependentSchemas", Holds::Object, 6),
    ("dependencies", Holds::Object, 1),
];

/// The draft `dialect` names: a bundled metaschema's, or a loaded one's by
/// its own `$schema` (one level), the metaschema found among `docs` by its
/// retrieval URI or its root's `$id`. The index and the compiler both read
/// a dialect's draft so, the index before it exists, so that they agree;
/// a metaschema that is an embedded resource is not found, and its
/// dialect is read as 2020-12 by both.
fn dialect_draft(dialect: &str, docs: &[Entry]) -> Option<Draft> {
    Draft::of_uri(dialect).or_else(|| {
        let d = uri::split_fragment(dialect).0;
        let named = |e: &&Entry| {
            let id = e.doc.root().get("$id").as_str();
            e.uri == d || id.is_some_and(|i| uri::split_fragment(&uri::resolve(&e.uri, i)).0 == d)
        };
        let meta = docs.iter().find(named)?;
        Draft::of_uri(meta.doc.root().get("$schema").as_str()?)
    })
}

impl Index {
    /// The index of `reg`, its documents without `$schema` read as
    /// `default`.
    fn build(reg: &Registry, default: &str) -> Index {
        let bundled = reg.bundled_docs();
        Index {
            bundled: (!bundled.is_empty()).then(Part::bundled),
            own: Part::build(reg.own_docs(), bundled.len(), default),
        }
    }

    fn resource(&self, uri: &str) -> Option<&Loc> {
        self.bundled
            .and_then(|b| b.resources.get(uri))
            .or_else(|| self.own.resources.get(uri))
    }

    fn anchor(&self, key: &str) -> Option<&Loc> {
        self.bundled
            .and_then(|b| b.anchors.get(key))
            .or_else(|| self.own.anchors.get(key))
    }

    /// The dynamic anchors of the resource `base`, the bundled documents'
    /// first.
    fn dynamic_anchors(&self, base: &str) -> impl Iterator<Item = &(String, Loc)> {
        let bundled = self.bundled.and_then(|b| b.dynamic_anchors.get(base));
        let own = self.own.dynamic_anchors.get(base);
        bundled.into_iter().chain(own).flatten()
    }

    fn info(&self, loc: &Loc) -> Option<&Info> {
        self.bundled
            .and_then(|b| b.info.get(loc))
            .or_else(|| self.own.info.get(loc))
    }

    /// The base and dialect at `loc`: its own, or its nearest indexed
    /// ancestor's (a `$ref` may point into an unknown keyword).
    fn info_at(&self, loc: &Loc, reg: &Registry) -> Info {
        if let Some(i) = self.info(loc) {
            return i.clone();
        }
        let mut ptr = loc.ptr.as_str();
        while let Some(cut) = ptr.rfind('/') {
            ptr = &ptr[..cut];
            if let Some(i) = self.info(&Loc {
                doc: loc.doc,
                ptr: ptr.to_string(),
            }) {
                return i.clone();
            }
        }
        Info {
            base: reg.uri(loc.doc).to_string(),
            dialect: None,
        }
    }
}

impl Part {
    /// The bundled metaschemas' part, built on first use.
    fn bundled() -> &'static Part {
        static PART: OnceLock<Part> = OnceLock::new();
        PART.get_or_init(|| Part::build(crate::registry::bundled(), 0, DRAFT_2020_12))
    }

    /// The part of `docs`, whose ids start at `first`, those without
    /// `$schema` read as `default`: every retrieval URI first, then every
    /// embedded `$id` and anchor, the first to name one winning.
    fn build(docs: &[Entry], first: DocId, default: &str) -> Part {
        let mut ix = Part::default();
        for (i, e) in docs.iter().enumerate() {
            ix.resources.entry(e.uri.clone()).or_insert(Loc {
                doc: first + i,
                ptr: String::new(),
            });
        }
        for (i, e) in docs.iter().enumerate() {
            let loc = Loc {
                doc: first + i,
                ptr: String::new(),
            };
            ix.walk(e.doc.root(), loc, &e.uri, None, (default, docs));
        }
        ix
    }

    /// Indexes `v` and its subschemas, each by its draft's rules. `cx`:
    /// the dialect of documents without `$schema`, and the documents (for
    /// [`dialect_draft`]).
    fn walk(
        &mut self,
        v: Value<'_>,
        loc: Loc,
        base: &str,
        dialect: Option<&str>,
        cx: (&str, &[Entry]),
    ) {
        if !v.is_object() {
            if v.is_bool() {
                let info = Info {
                    base: base.to_string(),
                    dialect: dialect.map(str::to_string),
                };
                self.info.entry(loc).or_insert(info);
            }
            return;
        }
        let dialect = v.get("$schema").as_str().or(dialect).map(str::to_string);
        let draft = dialect_draft(dialect.as_deref().unwrap_or(cx.0), cx.1).unwrap_or_default();
        let mut base = base.to_string();
        // Draft 7 ignores every keyword beside `$ref`, `$id` included.
        let id = v.get("$id").as_str();
        let id = id.filter(|_| draft != Draft::D7 || v.get("$ref").as_str().is_none());
        if let Some(id) = id {
            let abs = uri::resolve(&base, id);
            let (b, frag) = uri::split_fragment(&abs);
            base = b.to_string();
            self.resources
                .entry(base.clone())
                .or_insert_with(|| loc.clone());
            // Draft 7 names an anchor by `$id`'s fragment.
            if draft == Draft::D7 && !frag.is_empty() {
                self.anchors
                    .entry(format!("{base}#{frag}"))
                    .or_insert_with(|| loc.clone());
            }
        }
        let anchor = v.get("$anchor").as_str().filter(|_| draft != Draft::D7);
        if let Some(a) = anchor {
            self.anchors
                .entry(format!("{base}#{a}"))
                .or_insert_with(|| loc.clone());
        }
        let dynamic = v.get("$dynamicAnchor").as_str();
        if let Some(a) = dynamic.filter(|_| draft == Draft::D2020) {
            self.anchors
                .entry(format!("{base}#{a}"))
                .or_insert_with(|| loc.clone());
            self.dynamic_anchors
                .entry(base.clone())
                .or_default()
                .push((a.to_string(), loc.clone()));
        }
        // 2019-09's `$recursiveAnchor` at a resource's root (where
        // `$recursiveRef`, always `#`, can land).
        let root = loc.ptr.is_empty() || id.is_some_and(|i| !uri::split_fragment(i).0.is_empty());
        if draft == Draft::D2019 && root && v.get("$recursiveAnchor").as_bool() == Some(true) {
            self.dynamic_anchors
                .entry(base.clone())
                .or_default()
                .push((RECURSIVE.to_string(), loc.clone()));
        }
        if self.info.contains_key(&loc) {
            return; // reached twice (cannot happen in a tree, but cheap)
        }
        self.info.insert(
            loc.clone(),
            Info {
                base: base.clone(),
                dialect: dialect.clone(),
            },
        );
        let d = dialect.as_deref();
        for &(k, holds, drafts) in SUBSCHEMAS {
            if drafts & draft as u8 == 0 {
                continue;
            }
            let s = v.get(k);
            match holds {
                Holds::One if s.exists() => self.walk(s, loc.child(&[k]), &base, d, cx),
                Holds::One => {}
                Holds::Array => {
                    for (i, s) in s.array_iter().enumerate() {
                        self.walk(s, loc.child(&[k, &i.to_string()]), &base, d, cx);
                    }
                }
                Holds::Object => {
                    for (name, s) in s.object_iter() {
                        self.walk(s, loc.child(&[k, name]), &base, d, cx);
                    }
                }
            }
        }
    }
}

struct Compiler<'r> {
    reg: &'r Registry,
    index: Index,
    /// The dialect of a document without `$schema`.
    default: String,
    nodes: Vec<Option<Node<'r>>>,
    ids: HashMap<Loc, NodeId>,
    queue: Vec<(NodeId, Loc)>,
    resources: Vec<Resource>,
    resource_ids: HashMap<String, usize>,
    vocab_cache: HashMap<String, Result<(Draft, u8), String>>,
    /// Every pattern compiled, each distinct source once, in the order
    /// first met (`pattern` and `patternProperties` keys alike).
    patterns: Vec<Pattern>,
    /// Each source in `patterns`, by its text in the registry's documents.
    pattern_ids: HashMap<&'r str, usize>,
}

impl<'r> Schema<'r> {
    /// Compiles the schema at the root of registry document `root`. A
    /// document without `$schema` (the root, or one it refers to) is read
    /// as the root's dialect: its `$schema`, or draft 2020-12.
    pub fn compile(registry: &'r Registry, root: DocId) -> Result<Schema<'r>, CompileError> {
        let own = registry.document(root).root().get("$schema");
        let dialect = own.as_str().unwrap_or(DRAFT_2020_12).to_string();
        Schema::compile_as(registry, root, &dialect)
    }

    /// [`Schema::compile`], with a document without `$schema` read as the
    /// dialect `dialect` names: a metaschema's URI, a bundled one
    /// ([`DRAFT_2020_12`], [`DRAFT_2019_09`], [`DRAFT_7`]) or one loaded
    /// with the schema.
    pub fn compile_as(
        registry: &'r Registry,
        root: DocId,
        dialect: &str,
    ) -> Result<Schema<'r>, CompileError> {
        let loc = Loc {
            doc: root,
            ptr: String::new(),
        };
        Schema::compile_with(registry, Index::build(registry, dialect), loc, dialect)
    }

    /// Compiles the schema found by `uri` (a resource, an anchor or a
    /// pointer fragment), e.g. the 2020-12 metaschema.
    pub fn compile_uri(registry: &'r Registry, uri: &str) -> Result<Schema<'r>, CompileError> {
        let index = Index::build(registry, DRAFT_2020_12);
        let loc = resolve_ref(&index, registry, uri).map_err(|message| CompileError {
            location: uri.to_string(),
            message,
        })?;
        Schema::compile_with(registry, index, loc, DRAFT_2020_12)
    }

    fn compile_with(
        registry: &'r Registry,
        index: Index,
        loc: Loc,
        default: &str,
    ) -> Result<Schema<'r>, CompileError> {
        let mut c = Compiler {
            reg: registry,
            index,
            default: default.to_string(),
            nodes: Vec::new(),
            ids: HashMap::new(),
            queue: Vec::new(),
            resources: Vec::new(),
            resource_ids: HashMap::new(),
            vocab_cache: HashMap::new(),
            patterns: Vec::new(),
            pattern_ids: HashMap::new(),
        };
        let root = c.node_for(loc);
        while let Some((id, loc)) = c.queue.pop() {
            let node = c.compile_node(&loc)?;
            c.nodes[id] = Some(node);
        }
        let nodes = c
            .nodes
            .into_iter()
            .map(|n| n.expect("every queued node compiled"))
            .collect();
        Ok(Schema {
            registry,
            program: crate::program::lower(nodes, c.patterns, &c.resources, root),
        })
    }

    /// The registry the schema was compiled from.
    pub fn registry(&self) -> &'r Registry {
        self.registry
    }

    /// Number of compiled subschemas.
    pub fn node_count(&self) -> usize {
        self.program.subs.len()
    }
}

/// Resolves an absolute URI reference to a location.
fn resolve_ref(index: &Index, reg: &Registry, abs: &str) -> Result<Loc, String> {
    let (base, frag) = uri::split_fragment(abs);
    let frag = uri::percent_decode(frag).ok_or_else(|| format!("bad fragment in {abs:?}"))?;
    if frag.is_empty() || frag.starts_with('/') {
        let res = index.resource(base).ok_or_else(|| {
            format!("cannot resolve {abs:?}: no such schema loaded (remote references are never fetched)")
        })?;
        let tokens = pointer::parse(&frag).ok_or_else(|| format!("bad JSON Pointer in {abs:?}"))?;
        let mut loc = res.clone();
        for t in &tokens {
            pointer::push_token(&mut loc.ptr, t);
        }
        let all = pointer::parse(&loc.ptr).expect("built from tokens");
        if !pointer::follow(reg.document(loc.doc).root(), &all).exists() {
            return Err(format!("cannot resolve {abs:?}: no value at that pointer"));
        }
        Ok(loc)
    } else {
        index
            .anchor(&format!("{base}#{frag}"))
            .cloned()
            .ok_or_else(|| format!("cannot resolve {abs:?}: no such anchor"))
    }
}

impl<'r> Compiler<'r> {
    fn node_for(&mut self, loc: Loc) -> NodeId {
        if let Some(&id) = self.ids.get(&loc) {
            return id;
        }
        let id = self.nodes.len();
        self.nodes.push(None);
        self.ids.insert(loc.clone(), id);
        self.queue.push((id, loc));
        id
    }

    /// The pattern `src`, compiled, as its place in `patterns`. A source is
    /// compiled the first time it is met, and every later `pattern` or
    /// `patternProperties` key that writes it shares that compiled form,
    /// which depends on the source alone (`ecma::Pattern::compile`). Large
    /// schemas repeat their patterns (one of SchemaStore's writes 1,354 for
    /// 457 sources, `PLAN.md`, stage 8), and es-regex parses every one and
    /// builds and minimises a DFA for most (42 us a pattern at the median
    /// over the tuning set's, `METRICS.md`, round 16). A source that is
    /// refused is not kept: its error ends the compile where it is first
    /// met, as when each occurrence was compiled.
    fn pattern(&mut self, src: &'r str) -> Result<usize, String> {
        use std::collections::hash_map::Entry;
        match self.pattern_ids.entry(src) {
            Entry::Occupied(e) => Ok(*e.get()),
            Entry::Vacant(e) => {
                self.patterns.push(compile_pattern(src)?);
                Ok(*e.insert(self.patterns.len() - 1))
            }
        }
    }

    fn resource_for(&mut self, base: &str) -> usize {
        if let Some(&r) = self.resource_ids.get(base) {
            return r;
        }
        let r = self.resources.len();
        self.resources.push(Resource {
            base: base.to_string(),
            dynamic_anchors: HashMap::new(),
        });
        self.resource_ids.insert(base.to_string(), r);
        // Entering a resource makes its dynamic anchors reachable through
        // the dynamic scope, so they are compiled with it.
        let anchors: Vec<(String, Loc)> = self.index.dynamic_anchors(base).cloned().collect();
        for (name, loc) in anchors {
            let id = self.node_for(loc);
            self.resources[r].dynamic_anchors.entry(name).or_insert(id);
        }
        r
    }

    fn value_at(&self, loc: &Loc) -> Value<'r> {
        let tokens = pointer::parse(&loc.ptr).expect("locations hold valid pointers");
        pointer::follow(self.reg.document(loc.doc).root(), &tokens)
    }

    /// The absolute location of `loc`, for messages.
    fn abs(&self, loc: &Loc, base: &str) -> String {
        match self.index.resource(base) {
            Some(r) if r.doc == loc.doc && loc.ptr.starts_with(&r.ptr) => {
                format!("{base}#{}", &loc.ptr[r.ptr.len()..])
            }
            _ => format!("{}#{}", self.reg.uri(loc.doc), loc.ptr),
        }
    }

    /// The draft and vocabularies of `dialect` (`None`: the default).
    fn vocab(&mut self, dialect: Option<&str>) -> Result<(Draft, u8), String> {
        let d = dialect.unwrap_or(&self.default);
        if let Some(v) = self.vocab_cache.get(d) {
            return v.clone();
        }
        let d = d.to_string();
        let v = self.vocab_uncached(&d);
        self.vocab_cache.insert(d, v.clone());
        v
    }

    fn vocab_uncached(&self, d: &str) -> Result<(Draft, u8), String> {
        if let Some(draft) = Draft::of_uri(d) {
            return Ok((draft, draft.vocab()));
        }
        let d = uri::split_fragment(d).0;
        let Some(loc) = self.index.resource(d) else {
            return Err(format!("unknown $schema {d:?}: only drafts 2020-12, 2019-09 and 7 and metaschemas loaded with them are supported"));
        };
        // A metaschema of the caller's: of its own dialect's draft, with
        // that draft's vocabularies or those its `$vocabulary` names.
        let meta = self.value_at(loc);
        // Its draft as the index read it; a 2020-12 metaschema the index
        // could not find (an embedded resource) is read as 2020-12 by both.
        let embedded = || Draft::of_uri(meta.get("$schema").as_str()?);
        let draft = dialect_draft(d, self.reg.own_docs())
            .or_else(|| embedded().filter(|&e| e == Draft::D2020));
        let vocabs = meta.get("$vocabulary");
        match draft {
            Some(Draft::D7) => return Ok((Draft::D7, Draft::D7.vocab())),
            Some(draft) if !vocabs.exists() => return Ok((draft, draft.vocab())),
            None if !vocabs.exists() => {
                return Err(format!(
                    "$schema {d:?} is not a draft 2020-12, 2019-09 or 7 dialect"
                ))
            }
            _ => {}
        }
        // Read as empty, it would leave its schemas asserting nothing.
        if !vocabs.is_object() || vocabs.object_iter().any(|(_, r)| !r.is_bool()) {
            return Err(format!(
                "$schema {d:?}: its $vocabulary must be an object of booleans"
            ));
        }
        let mut bits = vocab::CORE;
        for (k, required) in vocabs.object_iter() {
            match vocab::KNOWN.iter().find(|(u, _)| *u == k) {
                Some((_, b)) => bits |= b,
                None if required.as_bool() == Some(true) => {
                    return Err(format!(
                        "$schema {d:?} requires vocabulary {k:?}, which this tool does not support"
                    ));
                }
                None => {}
            }
        }
        Ok((draft.unwrap_or_default(), bits))
    }

    fn compile_node(&mut self, loc: &Loc) -> Result<Node<'r>, CompileError> {
        let v = self.value_at(loc);
        let info = self.index.info_at(loc, self.reg);
        let dialect = v
            .get("$schema")
            .as_str()
            .map(str::to_string)
            .or(info.dialect.clone());
        let vocab = self.vocab(dialect.as_deref());
        // Draft 7 ignores every keyword beside `$ref`, `$id` included.
        let only_ref = matches!(vocab, Ok((Draft::D7, _))) && v.get("$ref").as_str().is_some();
        // The base: an indexed location's own; otherwise the ancestor's,
        // with this subschema's `$id` applied.
        let base = if self.index.info(loc).is_some() {
            info.base.clone()
        } else {
            match v.get("$id").as_str().filter(|_| !only_ref) {
                Some(id) => uri::split_fragment(&uri::resolve(&info.base, id))
                    .0
                    .to_string(),
                None => info.base.clone(),
            }
        };
        let abs = self.abs(loc, &base);
        let err = |message: String| CompileError {
            location: abs.clone(),
            message,
        };
        match v.value_type() {
            ValueType::Bool => return Ok(Node::Bool(v.as_bool() == Some(true), abs.clone())),
            ValueType::Object => {}
            t => {
                return Err(err(format!(
                    "a schema must be an object or a boolean, not {t}"
                )))
            }
        }
        let (draft, voc) = vocab.map_err(&err)?;
        // Draft 7 reads nothing beside a `$ref`.
        if !only_ref {
            shapes(&v, draft, voc).map_err(&err)?;
        }
        let resource = self.resource_for(&base);
        let mut k = Keywords {
            abs: abs.clone(),
            resource,
            draft,
            ..Keywords::default()
        };

        // Core.
        if let Some(r) = v.get("$ref").as_str() {
            let target =
                resolve_ref(&self.index, self.reg, &uri::resolve(&base, r)).map_err(&err)?;
            k.ref_ = Some(self.node_for(target));
        }
        if only_ref {
            return Ok(Node::Schema(Box::new(k)));
        }
        // The dynamic reference: 2020-12's `$dynamicRef`, or 2019-09's
        // `$recursiveRef`, dynamic when its target has `$recursiveAnchor:
        // true` (`RECURSIVE` in each resource's dynamic anchors).
        let dynamic = match draft {
            Draft::D2020 => v.get("$dynamicRef").as_str(),
            Draft::D2019 => v.get("$recursiveRef").as_str(),
            Draft::D7 => None,
        };
        if let Some(r) = dynamic {
            let abs_ref = uri::resolve(&base, r);
            let target_loc = resolve_ref(&self.index, self.reg, &abs_ref).map_err(&err)?;
            let frag = uri::split_fragment(&abs_ref).1;
            let tv = self.value_at(&target_loc);
            let anchor = if draft == Draft::D2019 {
                (tv.get("$recursiveAnchor").as_bool() == Some(true)).then(|| RECURSIVE.to_string())
            } else if !frag.is_empty() && !frag.starts_with('/') {
                (tv.get("$dynamicAnchor").as_str() == Some(frag)).then(|| frag.to_string())
            } else {
                None
            };
            k.dynamic_ref = Some(DynRef {
                target: self.node_for(target_loc),
                anchor,
            });
        }

        if voc & vocab::APPLICATOR != 0 {
            for (kw, out) in [
                ("allOf", &mut k.all_of),
                ("anyOf", &mut k.any_of),
                ("oneOf", &mut k.one_of),
            ] {
                let a = v.get(kw);
                if a.exists() {
                    if !a.is_array() || a.is_empty() {
                        return Err(err(format!("{kw} must be a non-empty array")));
                    }
                    for i in 0..a.len() {
                        out.push(self.node_for(loc.child(&[kw, &i.to_string()])));
                    }
                }
            }
            let single = |c: &mut Self, kw: &str| -> Option<NodeId> {
                v.get(kw).exists().then(|| c.node_for(loc.child(&[kw])))
            };
            k.not = single(self, "not");
            k.if_ = single(self, "if");
            k.then = single(self, "then");
            k.else_ = single(self, "else");
            // Drafts 7 and 2019-09: `items` as an array is 2020-12's
            // `prefixItems`, and `additionalItems` beside it its `items`
            // (ignored beside one subschema or none).
            let items = v.get("items");
            if draft != Draft::D2020 && items.is_array() {
                k.items_array = true;
                for i in 0..items.len() {
                    k.prefix_items
                        .push(self.node_for(loc.child(&["items", &i.to_string()])));
                }
                k.items = single(self, "additionalItems");
            } else {
                k.items = single(self, "items");
            }
            k.contains = single(self, "contains");
            k.additional_properties = single(self, "additionalProperties");
            k.property_names = single(self, "propertyNames");
            let pi = v.get("prefixItems");
            if pi.exists() && draft == Draft::D2020 {
                if !pi.is_array() {
                    return Err(err("prefixItems must be an array".into()));
                }
                for i in 0..pi.len() {
                    k.prefix_items
                        .push(self.node_for(loc.child(&["prefixItems", &i.to_string()])));
                }
            }
            for (name, _) in v.get("properties").object_iter() {
                let id = self.node_for(loc.child(&["properties", name]));
                k.properties.insert(name.to_string(), id);
            }
            // Draft 7's `dependencies`: an array of names is
            // `dependentRequired`, a subschema `dependentSchemas`.
            let deps = match draft {
                Draft::D7 => "dependencies",
                _ => "dependentSchemas",
            };
            for (name, d) in v.get(deps).object_iter() {
                if draft == Draft::D7 && d.is_array() {
                    let names = strings(d, deps).map_err(&err)?;
                    k.dependent_required.push((name.to_string(), names));
                    continue;
                }
                let id = self.node_for(loc.child(&[deps, name]));
                k.dependent_schemas.push((name.to_string(), id));
            }
            for (src, _) in v.get("patternProperties").object_iter() {
                let p = self.pattern(src).map_err(&err)?;
                let id = self.node_for(loc.child(&["patternProperties", src]));
                k.pattern_properties.push((p, id));
            }
        }
        if voc & vocab::UNEVALUATED != 0 {
            if v.get("unevaluatedItems").exists() {
                k.unevaluated_items = Some(self.node_for(loc.child(&["unevaluatedItems"])));
            }
            if v.get("unevaluatedProperties").exists() {
                k.unevaluated_properties =
                    Some(self.node_for(loc.child(&["unevaluatedProperties"])));
            }
        }
        if voc & vocab::VALIDATION != 0 {
            self.validation(&v, &mut k).map_err(&err)?;
        }
        if voc & vocab::FORMAT_ANNOTATION != 0 {
            if let Some(f) = v.get("format").as_str() {
                k.format = Some(f.to_string());
            }
        }
        Ok(Node::Schema(Box::new(k)))
    }

    fn validation(&mut self, v: &Value<'r>, k: &mut Keywords<'r>) -> Result<(), String> {
        let t = v.get("type");
        if t.exists() {
            let mut bits = 0;
            let one = |s: Value<'_>| -> Result<u8, String> {
                s.as_str()
                    .and_then(types::from_name)
                    .ok_or_else(|| format!("type: {s} is not a type name"))
            };
            if t.is_array() {
                for s in t.array_iter() {
                    bits |= one(s)?;
                }
            } else {
                bits = one(t)?;
            }
            k.types = Some(bits);
        }
        let e = v.get("enum");
        if e.exists() {
            if !e.is_array() {
                return Err("enum must be an array".into());
            }
            k.enum_ = Some(e.array_iter().collect());
        }
        let c = v.get("const");
        if c.exists() {
            k.const_ = Some(c);
        }
        let number = |kw: &str| -> Result<Option<Num<'r>>, String> {
            let n = v.get(kw);
            if !n.exists() {
                return Ok(None);
            }
            Num::of(n)
                .map(Some)
                .ok_or_else(|| format!("{kw} must be a number"))
        };
        k.multiple_of = number("multipleOf")?;
        if let Some(m) = &k.multiple_of {
            if crate::num::cmp(m, &Num::Int(0)) != core::cmp::Ordering::Greater {
                return Err("multipleOf must be greater than 0".into());
            }
        }
        k.maximum = number("maximum")?;
        k.exclusive_maximum = number("exclusiveMaximum")?;
        k.minimum = number("minimum")?;
        k.exclusive_minimum = number("exclusiveMinimum")?;
        let count = |kw: &str| -> Result<Option<u64>, String> {
            let n = v.get(kw);
            if !n.exists() {
                return Ok(None);
            }
            Num::of(n)
                .and_then(|n| n.as_count())
                .map(Some)
                .ok_or_else(|| format!("{kw} must be a non-negative integer"))
        };
        k.max_length = count("maxLength")?;
        k.min_length = count("minLength")?;
        k.max_items = count("maxItems")?;
        k.min_items = count("minItems")?;
        // Neither `maxContains`, `minContains` nor `dependentRequired` is
        // a draft 7 keyword.
        let d7 = k.draft == Draft::D7;
        if !d7 {
            k.max_contains = count("maxContains")?;
            k.min_contains = count("minContains")?;
        }
        k.max_properties = count("maxProperties")?;
        k.min_properties = count("minProperties")?;
        if let Some(p) = v.get("pattern").as_str() {
            k.pattern = Some(self.pattern(p)?);
        }
        k.unique_items = v.get("uniqueItems").as_bool() == Some(true);
        let r = v.get("required");
        if r.exists() {
            k.required = strings(r, "required")?;
        }
        if d7 {
            return Ok(());
        }
        for (name, list) in v.get("dependentRequired").object_iter() {
            k.dependent_required
                .push((name.to_string(), strings(list, "dependentRequired")?));
        }
        Ok(())
    }
}

/// What a keyword's value must be.
#[derive(Clone, Copy)]
enum Shape {
    String,
    Bool,
    Object,
}

/// The keywords that are read only where their value has the shape they
/// must have, and would else be read as absent: the shape, the drafts that
/// have the keyword (as [`SUBSCHEMAS`] writes them) and its vocabulary. Every
/// other keyword that is read checks its value where it is read.
const SHAPES: &[(&str, Shape, u8, u8)] = &[
    ("$schema", Shape::String, 7, vocab::CORE),
    ("$id", Shape::String, 7, vocab::CORE),
    ("$ref", Shape::String, 7, vocab::CORE),
    ("$anchor", Shape::String, 6, vocab::CORE),
    ("$dynamicRef", Shape::String, 4, vocab::CORE),
    ("$dynamicAnchor", Shape::String, 4, vocab::CORE),
    ("$recursiveRef", Shape::String, 2, vocab::CORE),
    ("$recursiveAnchor", Shape::Bool, 2, vocab::CORE),
    ("$defs", Shape::Object, 6, vocab::CORE),
    ("definitions", Shape::Object, 1, vocab::CORE),
    ("properties", Shape::Object, 7, vocab::APPLICATOR),
    ("patternProperties", Shape::Object, 7, vocab::APPLICATOR),
    ("dependentSchemas", Shape::Object, 6, vocab::APPLICATOR),
    ("dependencies", Shape::Object, 1, vocab::APPLICATOR),
    ("pattern", Shape::String, 7, vocab::VALIDATION),
    ("uniqueItems", Shape::Bool, 7, vocab::VALIDATION),
    ("dependentRequired", Shape::Object, 6, vocab::VALIDATION),
    ("format", Shape::String, 7, vocab::FORMAT_ANNOTATION),
];

/// An error if a keyword of [`SHAPES`] that the schema's draft and
/// vocabularies have holds a value of another shape: read as absent, it
/// would leave a schema that asserts less than its author wrote.
fn shapes(v: &Value<'_>, draft: Draft, voc: u8) -> Result<(), String> {
    for &(kw, shape, drafts, of) in SHAPES {
        // The core vocabulary is always in use.
        if drafts & draft as u8 == 0 || (of != vocab::CORE && voc & of == 0) {
            continue;
        }
        let x = v.get(kw);
        let (ok, what) = match shape {
            Shape::String => (x.is_str(), "a string"),
            Shape::Bool => (x.is_bool(), "a boolean"),
            Shape::Object => (x.is_object(), "an object"),
        };
        if x.exists() && !ok {
            return Err(format!("{kw} must be {what}"));
        }
    }
    Ok(())
}

/// An array of strings, `what`'s value.
fn strings(a: Value<'_>, what: &str) -> Result<Vec<String>, String> {
    if !a.is_array() {
        return Err(format!("{what} must be an array of strings"));
    }
    a.array_iter()
        .map(|s| {
            s.as_str()
                .map(str::to_string)
                .ok_or_else(|| format!("{what} must be an array of strings"))
        })
        .collect()
}

fn compile_pattern(src: &str) -> Result<Pattern, String> {
    let regex = crate::ecma::Pattern::compile(src).map_err(|e| format!("pattern {src:?}: {e}"))?;
    Ok(Pattern {
        source: src.to_string(),
        regex,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bundled part may be consulted before the caller's (see
    /// [`Index`]) because each of its resources is a bundled document's
    /// root under that document's retrieval URI, and each of its anchors
    /// is in such a resource.
    #[test]
    fn bundled_resources_are_bundled_roots() {
        let docs = crate::registry::bundled();
        let part = Part::bundled();
        assert_eq!(part.resources.len(), docs.len());
        for (uri, loc) in &part.resources {
            assert_eq!(&docs[loc.doc].uri, uri);
            assert!(loc.ptr.is_empty(), "{uri}: {}", loc.ptr);
        }
        for key in part.anchors.keys().chain(part.dynamic_anchors.keys()) {
            let base = uri::split_fragment(key).0;
            assert!(part.resources.contains_key(base), "{key}");
        }
    }
}

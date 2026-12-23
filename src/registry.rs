//! The documents a schema may refer to, each under the URI it is retrieved
//! by: the metaschemas of drafts 2020-12, 2019-09 and 7 (compiled into the
//! binary), and whatever the caller adds (the schema itself, `--ref` files,
//! the test suite's `remotes/`). A `$ref` to anything else is an error:
//! nothing is ever fetched.

use std::sync::OnceLock;

use smalti_json::{Document, ParseOptions};

/// One document and the URI it was retrieved by.
#[derive(Clone)]
pub struct Entry {
    /// Its retrieval URI, normalised, without a fragment.
    pub uri: String,
    /// The document, parsed.
    pub doc: Document,
}

/// Identifies a document in a [`Registry`].
pub type DocId = usize;

/// The documents available to `$ref`. A registry made by
/// [`Registry::new`] holds the bundled metaschemas as its first documents;
/// they are parsed once per process and shared by every such registry, so
/// that making, cloning and compiling against a registry does not parse or
/// index them again.
#[derive(Clone, Default)]
pub struct Registry {
    /// The bundled metaschemas are its first documents.
    bundled: bool,
    /// The caller's documents, after them.
    docs: Vec<Entry>,
}

/// The draft 2020-12 dialect's metaschema URI.
pub const DRAFT_2020_12: &str = "https://json-schema.org/draft/2020-12/schema";
/// The draft 2019-09 dialect's metaschema URI.
pub const DRAFT_2019_09: &str = "https://json-schema.org/draft/2019-09/schema";
/// The draft 7 metaschema's URI (it names itself with an empty fragment,
/// `...#`, which names the same document).
pub const DRAFT_7: &str = "http://json-schema.org/draft-07/schema";

/// The metaschemas, from json-schema-spec (`metaschemas/README.md`: the
/// commits, and the BSD-3-Clause notice every program that carries them
/// needs). 2020-12's come first, so that they keep the document ids they
/// had alone.
const METASCHEMAS: &[(&str, &[u8])] = &[
    (
        DRAFT_2020_12,
        include_bytes!("../metaschemas/draft2020-12/schema.json"),
    ),
    (
        "https://json-schema.org/draft/2020-12/meta/core",
        include_bytes!("../metaschemas/draft2020-12/meta/core.json"),
    ),
    (
        "https://json-schema.org/draft/2020-12/meta/applicator",
        include_bytes!("../metaschemas/draft2020-12/meta/applicator.json"),
    ),
    (
        "https://json-schema.org/draft/2020-12/meta/unevaluated",
        include_bytes!("../metaschemas/draft2020-12/meta/unevaluated.json"),
    ),
    (
        "https://json-schema.org/draft/2020-12/meta/validation",
        include_bytes!("../metaschemas/draft2020-12/meta/validation.json"),
    ),
    (
        "https://json-schema.org/draft/2020-12/meta/meta-data",
        include_bytes!("../metaschemas/draft2020-12/meta/meta-data.json"),
    ),
    (
        "https://json-schema.org/draft/2020-12/meta/format-annotation",
        include_bytes!("../metaschemas/draft2020-12/meta/format-annotation.json"),
    ),
    (
        "https://json-schema.org/draft/2020-12/meta/format-assertion",
        include_bytes!("../metaschemas/draft2020-12/meta/format-assertion.json"),
    ),
    (
        "https://json-schema.org/draft/2020-12/meta/content",
        include_bytes!("../metaschemas/draft2020-12/meta/content.json"),
    ),
    (
        DRAFT_7,
        include_bytes!("../metaschemas/draft-07/schema.json"),
    ),
    (
        DRAFT_2019_09,
        include_bytes!("../metaschemas/draft2019-09/schema.json"),
    ),
    (
        "https://json-schema.org/draft/2019-09/meta/core",
        include_bytes!("../metaschemas/draft2019-09/meta/core.json"),
    ),
    (
        "https://json-schema.org/draft/2019-09/meta/applicator",
        include_bytes!("../metaschemas/draft2019-09/meta/applicator.json"),
    ),
    (
        "https://json-schema.org/draft/2019-09/meta/validation",
        include_bytes!("../metaschemas/draft2019-09/meta/validation.json"),
    ),
    (
        "https://json-schema.org/draft/2019-09/meta/meta-data",
        include_bytes!("../metaschemas/draft2019-09/meta/meta-data.json"),
    ),
    (
        "https://json-schema.org/draft/2019-09/meta/format",
        include_bytes!("../metaschemas/draft2019-09/meta/format.json"),
    ),
    (
        "https://json-schema.org/draft/2019-09/meta/content",
        include_bytes!("../metaschemas/draft2019-09/meta/content.json"),
    ),
];

/// How every schema document is parsed: duplicate keys rejected. JSON
/// Schema's data model has none, and a schema whose `get` (first wins)
/// and another validator's reading (often last wins) differ is a schema
/// two tools would enforce differently.
pub fn parse_options() -> ParseOptions {
    ParseOptions::new().reject_duplicate_keys(true)
}

/// [`parse_options`] with every number's literal kept (smalti-json's
/// `keep_number_text`): how schemas are parsed (stage 1). Since
/// smalti-json's round 182 its defaults give every number's exact value as
/// well (`num`, module documentation), and instances are parsed with them;
/// schemas parsed with them too is a lead (PLAN.md).
fn schema_parse_options() -> ParseOptions {
    parse_options().keep_number_text(true)
}

/// Parses JSON as this tool does everywhere: a UTF-8 byte order mark is
/// skipped (smalti-json rejects it), duplicate keys are rejected.
///
/// Validate what this returns, or what [`parse_options`] gives another
/// parse of smalti-json's: an instance with a key written twice has no
/// defined verdict (JSON Schema's data model has no such object), and this
/// parse refuses it.
pub fn parse(bytes: &[u8]) -> Result<Document, smalti_json::Error> {
    parse_with(bytes, &parse_options())
}

/// [`parse`] with the given options.
pub fn parse_with(bytes: &[u8], options: &ParseOptions) -> Result<Document, smalti_json::Error> {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    smalti_json::parse_with(bytes, options)
}

fn entry(uri: &str, doc: Document) -> Entry {
    let (uri, _) = crate::uri::split_fragment(uri);
    Entry {
        uri: crate::uri::resolve(uri, ""),
        doc,
    }
}

/// The bundled metaschemas, parsed once per process and shared by every
/// registry that holds them.
pub(crate) fn bundled() -> &'static [Entry] {
    static BUNDLED: OnceLock<Vec<Entry>> = OnceLock::new();
    BUNDLED.get_or_init(|| {
        METASCHEMAS
            .iter()
            .map(|(uri, bytes)| {
                entry(
                    uri,
                    parse_with(bytes, &schema_parse_options())
                        .expect("the bundled metaschemas parse"),
                )
            })
            .collect()
    })
}

impl Registry {
    /// An empty registry: not even the metaschemas.
    pub fn empty() -> Registry {
        Registry {
            bundled: false,
            docs: Vec::new(),
        }
    }

    /// A registry holding the metaschemas of drafts 2020-12, 2019-09 and 7
    /// (its first documents). They are parsed once per process, on first
    /// use, and shared, so a new registry costs nothing.
    pub fn new() -> Registry {
        Registry {
            bundled: true,
            docs: Vec::new(),
        }
    }

    /// Parses a document and adds it under its retrieval URI, the one a
    /// `$ref` finds it by. Of two documents under one URI a `$ref` finds
    /// the first.
    pub fn add(&mut self, uri: &str, bytes: &[u8]) -> Result<DocId, smalti_json::Error> {
        let doc = parse_with(bytes, &schema_parse_options())?;
        Ok(self.add_document(uri, doc))
    }

    /// Adds a parsed document under its retrieval URI.
    pub fn add_document(&mut self, uri: &str, doc: Document) -> DocId {
        self.docs.push(entry(uri, doc));
        self.len() - 1
    }

    /// The number of documents, the bundled metaschemas included.
    pub fn len(&self) -> usize {
        self.bundled_docs().len() + self.docs.len()
    }

    /// True if it holds no document, not even the metaschemas.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The URI document `id` was added under. Panics if there is no such
    /// document.
    pub fn uri(&self, id: DocId) -> &str {
        &self.entry(id).uri
    }

    /// Document `id`. Panics if there is no such document.
    pub fn document(&self, id: DocId) -> &Document {
        &self.entry(id).doc
    }

    /// The bundled metaschemas, if this registry holds them: its documents
    /// from id 0.
    pub(crate) fn bundled_docs(&self) -> &'static [Entry] {
        if self.bundled {
            bundled()
        } else {
            &[]
        }
    }

    /// The caller's documents, from id `bundled_docs().len()`.
    pub(crate) fn own_docs(&self) -> &[Entry] {
        &self.docs
    }

    fn entry(&self, id: DocId) -> &Entry {
        let b = self.bundled_docs();
        match id.checked_sub(b.len()) {
            None => &b[id],
            Some(own) => &self.docs[own],
        }
    }
}

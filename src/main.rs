//! `json-schema-check`: validates JSON instances against a JSON Schema
//! (draft 2020-12, 2019-09 or 7). See `json-schema-check --help`.

use std::io::{Read, Write};
use std::process::ExitCode;

use json_schema_check::registry::{self, DocId, DRAFT_2020_12, DRAFT_7};
use json_schema_check::{codegen, uri, Format, Options, Output, Registry, Schema};
use smalti_json::{Document, ObjectWriter};

const HELP: &str = "\
json-schema-check: validate JSON against a JSON Schema (draft 2020-12, 2019-09 or 7)

usage: json-schema-check [OPTIONS] SCHEMA [INSTANCE...]

  SCHEMA and INSTANCE are file paths; `-` (or no INSTANCE) reads stdin.

options:
  --lines          each instance file is JSON lines: one instance per line
                   (blank lines skipped)
  --ref FILE       load FILE as a schema that $ref may name, by its $id or
                   its file: URI (repeatable). Nothing is ever fetched.
  --json           one JSON object per instance (JSON lines) instead of text
  --output[=FORMAT]  one JSON object per instance (JSON lines) in JSON
                   Schema 2020-12's standard output format: `basic`, the
                   default (a flat list of errors, or of annotations with
                   --annotations), or `flag` (the verdict only)
  --annotations    also report `format` annotations (format is never
                   asserted, as every draft allows)
  --first          stop at each instance's first failure and report only
                   that it is invalid, not what failed
  --no-meta        do not check the schema against its metaschema
  -q, --quiet      no output; the exit status only
  --emit-rust[=NAME]  validate nothing: write Rust code that validates against
                   SCHEMA to stdout, a module NAME (default `schema`); takes
                   --ref, --no-meta and --base-uri, and no INSTANCE
  --base-uri URI   with --emit-rust: the URI SCHEMA is loaded under (each
                   --ref file under its path relative to SCHEMA's, resolved
                   against it); without it, the schema's own absolute $id.
                   No file: URI, so no path of this machine goes into the code
  -h, --help       this text

The schema's $schema picks its draft; a schema without one is read as
draft 2020-12. Errors name the instance location and the schema keyword as
JSON Pointers. Duplicate object keys are an error in schemas and instances.

exit status: 0 every instance valid; 1 an instance invalid or not JSON;
             2 usage error, unreadable file, or a schema that cannot be used
";

struct Args {
    schema: String,
    instances: Vec<String>,
    refs: Vec<String>,
    lines: bool,
    json: bool,
    output: Option<Format>,
    annotations: bool,
    first: bool,
    meta: bool,
    quiet: bool,
    /// `--emit-rust`: the module's name.
    emit_rust: Option<String>,
    base_uri: Option<String>,
}

fn parse_args() -> Result<Args, String> {
    let mut a = Args {
        schema: String::new(),
        instances: Vec::new(),
        refs: Vec::new(),
        lines: false,
        json: false,
        output: None,
        annotations: false,
        first: false,
        meta: true,
        quiet: false,
        emit_rust: None,
        base_uri: None,
    };
    let mut positional = Vec::new();
    let mut it = std::env::args().skip(1);
    let mut dashdash = false;
    while let Some(s) = it.next() {
        if dashdash || s == "-" || !s.starts_with('-') {
            positional.push(s);
            continue;
        }
        match s.as_str() {
            "--" => dashdash = true,
            "--lines" => a.lines = true,
            "--json" => a.json = true,
            "--output" | "--output=basic" => a.output = Some(Format::Basic),
            "--output=flag" => a.output = Some(Format::Flag),
            "--annotations" => a.annotations = true,
            "--first" => a.first = true,
            "--no-meta" => a.meta = false,
            "-q" | "--quiet" => a.quiet = true,
            "--ref" => a.refs.push(it.next().ok_or("--ref needs a file")?),
            "--emit-rust" => a.emit_rust = Some(codegen::DEFAULT_MODULE.into()),
            "--base-uri" => a.base_uri = Some(it.next().ok_or("--base-uri needs a URI")?),
            "-h" | "--help" => {
                print!("{HELP}");
                std::process::exit(0);
            }
            _ => match s.strip_prefix("--emit-rust=") {
                Some(name) => a.emit_rust = Some(name.into()),
                None => return Err(format!("unknown option {s}")),
            },
        }
    }
    if a.json && a.output.is_some() {
        return Err("--json and --output are two output formats: give one".into());
    }
    let mut p = positional.into_iter();
    a.schema = p.next().ok_or("no schema given")?;
    a.instances = p.collect();
    if a.emit_rust.is_some() {
        if !a.instances.is_empty() {
            return Err("--emit-rust validates nothing: give no INSTANCE".into());
        }
        if a.lines || a.json || a.output.is_some() || a.annotations || a.first || a.quiet {
            return Err(
                "--lines, --json, --output, --annotations, --first and --quiet are for \
                 validating, not --emit-rust"
                    .into(),
            );
        }
    } else if a.base_uri.is_some() {
        return Err("--base-uri goes with --emit-rust".into());
    }
    if a.instances.is_empty() {
        a.instances.push("-".into());
    }
    Ok(a)
}

fn read(path: &str) -> Result<Vec<u8>, String> {
    if path == "-" {
        let mut v = Vec::new();
        std::io::stdin()
            .read_to_end(&mut v)
            .map_err(|e| format!("stdin: {e}"))?;
        Ok(v)
    } else {
        std::fs::read(path).map_err(|e| format!("{path}: {e}"))
    }
}

/// A `file:` URI for a path, so relative `$ref`s between loaded files
/// resolve as they would on disk.
fn file_uri(path: &str) -> String {
    if path == "-" {
        return "file:///dev/stdin".into();
    }
    let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.into());
    let mut s = String::from("file://");
    for b in abs.to_string_lossy().bytes() {
        if b.is_ascii_alphanumeric() || b"/-._~".contains(&b) {
            s.push(b as char);
        } else {
            s.push_str(&format!("%{b:02X}"));
        }
    }
    s
}

fn main() -> ExitCode {
    // Validation recurses once per nested subschema; give it room
    // (validate::MAX_DEPTH bounds the depth).
    let worker = std::thread::Builder::new()
        .stack_size(512 << 20)
        .spawn(run)
        .expect("spawn");
    worker.join().unwrap_or(ExitCode::from(2))
}

fn run() -> ExitCode {
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("json-schema-check: {e}\n\n{HELP}");
            return ExitCode::from(2);
        }
    };
    if args.emit_rust.is_some() {
        return match emit_rust(&args) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("json-schema-check: {e}");
                ExitCode::from(2)
            }
        };
    }
    match check(&args) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            eprintln!("json-schema-check: {e}");
            ExitCode::from(2)
        }
    }
}

fn check(args: &Args) -> Result<bool, String> {
    let mut reg = Registry::new();
    for r in &args.refs {
        reg.add(&file_uri(r), &read(r)?)
            .map_err(|e| format!("{r}: {e}"))?;
    }
    let schema_bytes = read(&args.schema)?;
    let root = reg
        .add(&file_uri(&args.schema), &schema_bytes)
        .map_err(|e| format!("{}: {e}", args.schema))?;

    if args.meta {
        meta_check(&reg, root, &args.schema)?;
    }
    let schema = Schema::compile(&reg, root).map_err(|e| format!("{}: {e}", args.schema))?;
    let opts = Options {
        all_errors: !args.first,
        formats: args.annotations,
    };

    let stdout = std::io::stdout();
    let mut out = std::io::BufWriter::new(stdout.lock());
    let mut all_valid = true;
    let mut doc = Document::new(); // reused for every instance
    for path in &args.instances {
        let bytes = read(path)?;
        if args.lines {
            for (n, line) in bytes.split(|&b| b == b'\n').enumerate() {
                let line = line.strip_suffix(b"\r").unwrap_or(line);
                if line.iter().all(|b| b" \t\r".contains(b)) {
                    continue;
                }
                all_valid &= one(
                    &schema,
                    &mut doc,
                    line,
                    path,
                    Some(n + 1),
                    args,
                    opts,
                    &mut out,
                );
            }
        } else {
            all_valid &= one(&schema, &mut doc, &bytes, path, None, args, opts, &mut out);
        }
    }
    out.flush().map_err(|e| format!("stdout: {e}"))?;
    Ok(all_valid)
}

/// The schema checked against its metaschema, the one its `$schema` names
/// (draft 2020-12's without one).
fn meta_check(reg: &Registry, root: DocId, name: &str) -> Result<(), String> {
    let meta_uri = reg
        .document(root)
        .root()
        .get("$schema")
        .as_str()
        .unwrap_or(DRAFT_2020_12)
        .to_string();
    // Draft 7's metaschema is bundled under its own `http:` URI; the
    // `https:` one names it too.
    let bundled = match meta_uri.trim_end_matches('#') {
        "https://json-schema.org/draft-07/schema" => DRAFT_7,
        _ => &meta_uri,
    };
    let meta = Schema::compile_uri(reg, bundled).map_err(|e| format!("{name}: $schema: {e}"))?;
    let out = meta.validate(reg.document(root).root());
    if !out.valid {
        let mut msg = format!("{name}: not a valid schema (checked against {meta_uri}):");
        for e in &out.errors {
            msg.push_str(&format!(
                "\n  {}: {}",
                loc(&e.instance_location()),
                e.message()
            ));
        }
        return Err(msg);
    }
    Ok(())
}

/// `--emit-rust`: the schema loaded under `--base-uri` or its own absolute
/// `$id`, each `--ref` file under its path relative to the schema's file
/// resolved against that URI (so that relative references between them
/// resolve as on disk), checked against its metaschema, and written as Rust
/// to stdout (`codegen::Generator`).
fn emit_rust(args: &Args) -> Result<(), String> {
    let name = args.emit_rust.as_deref().unwrap_or(codegen::DEFAULT_MODULE);
    let schema_bytes = read(&args.schema)?;
    let base = match &args.base_uri {
        Some(b) => b.clone(),
        None => {
            let doc =
                registry::parse(&schema_bytes).map_err(|e| format!("{}: {e}", args.schema))?;
            match doc.root().get("$id").as_str() {
                Some(id) if uri::is_absolute(id) && uri::split_fragment(id).1.is_empty() => {
                    uri::split_fragment(id).0.to_string()
                }
                _ => {
                    return Err(format!(
                        "{}: --emit-rust needs --base-uri URI, or an absolute $id in the schema: \
                         the URI it is loaded under goes into the generated code",
                        args.schema
                    ))
                }
            }
        }
    };
    if !uri::is_absolute(&base) || !uri::split_fragment(&base).1.is_empty() {
        return Err(format!(
            "--base-uri {base}: an absolute URI without a fragment is needed"
        ));
    }
    if base
        .get(..5)
        .is_some_and(|s| s.eq_ignore_ascii_case("file:"))
    {
        return Err(format!(
            "--base-uri {base}: a file: URI would put this machine's path into the generated code"
        ));
    }
    let mut reg = Registry::new();
    // The schema's directory, which --ref files are taken relative to.
    let dir = if args.schema == "-" {
        std::env::current_dir()
            .and_then(std::fs::canonicalize)
            .map_err(|e| format!("the working directory: {e}"))?
    } else {
        let p = std::fs::canonicalize(&args.schema).map_err(|e| format!("{}: {e}", args.schema))?;
        p.parent().map(|d| d.to_path_buf()).unwrap_or(p)
    };
    for r in &args.refs {
        let p = std::fs::canonicalize(r).map_err(|e| format!("{r}: {e}"))?;
        let rel = relative(&dir, &p).ok_or_else(|| {
            format!("{r}: no path from the schema's directory to it (another drive?)")
        })?;
        reg.add(&uri::resolve(&base, &rel), &read(r)?)
            .map_err(|e| format!("{r}: {e}"))?;
    }
    let root = reg
        .add(&base, &schema_bytes)
        .map_err(|e| format!("{}: {e}", args.schema))?;
    if args.meta {
        meta_check(&reg, root, &args.schema)?;
    }
    let rust = codegen::Generator::new(&reg, root)
        .module(name)
        .emit()
        .map_err(|e| format!("{}: {e}", args.schema))?;
    // A schema whose verdict is left to the runtime (open question 43, (b)):
    // said, since generating its module gains nothing for `is_valid`.
    if let Some(why) = rust
        .lines()
        .find_map(|l| l.strip_prefix("// verdict: the runtime's: "))
    {
        eprintln!(
            "json-schema-check: note: {}: the module's is_valid is the runtime's ({why})",
            args.schema
        );
    }
    // A large module (`CODEGEN.md`, "Code size"): said, for the user to
    // decide, past three times the largest of the benchmark sets' schemas.
    if let Some(n) = rust
        .lines()
        .find_map(|l| l.strip_prefix("// verdict: generated: "))
        .and_then(|h| h.split(' ').next()?.parse::<usize>().ok())
        .filter(|&n| n > 100_000)
    {
        eprintln!(
            "json-schema-check: warning: {}: {n} lines of generated code, which may take minutes and gigabytes to compile",
            args.schema
        );
    }
    let mut out = std::io::stdout().lock();
    out.write_all(rust.as_bytes())
        .and_then(|()| out.flush())
        .map_err(|e| format!("stdout: {e}"))
}

/// The relative reference from directory `dir` to file `to` (both
/// canonical), its segments percent-encoded as `file_uri` encodes.
fn relative(dir: &std::path::Path, to: &std::path::Path) -> Option<String> {
    use std::path::Component;
    let d: Vec<Component> = dir.components().collect();
    let t: Vec<Component> = to.components().collect();
    let common = d.iter().zip(&t).take_while(|(a, b)| a == b).count();
    if common == 0 {
        return None;
    }
    let mut segs: Vec<String> = vec!["..".into(); d.len() - common];
    for c in &t[common..] {
        let mut s = String::new();
        for b in c.as_os_str().to_string_lossy().bytes() {
            if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                s.push(b as char);
            } else {
                s.push_str(&format!("%{b:02X}"));
            }
        }
        segs.push(s);
    }
    Some(segs.join("/"))
}

fn loc(p: &str) -> &str {
    if p.is_empty() {
        "(root)"
    } else {
        p
    }
}

#[allow(clippy::too_many_arguments)]
fn one(
    schema: &Schema<'_>,
    doc: &mut Document,
    bytes: &[u8],
    path: &str,
    line: Option<usize>,
    args: &Args,
    opts: Options,
    out: &mut impl Write,
) -> bool {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let name = match line {
        Some(n) => format!("{path}:{n}"),
        None => path.to_string(),
    };
    let result = doc.parse_from_with(bytes, &registry::parse_options());
    let output = match result {
        Ok(()) => Ok(schema.validate_with(doc.root(), opts)),
        Err(e) => Err(e.to_string()),
    };
    let valid = matches!(&output, Ok(o) if o.valid);
    if args.quiet {
        return valid;
    }
    let _ = if let Some(format) = args.output {
        write_standard(out, format, &output)
    } else if args.json {
        write_json(out, path, line, &output)
    } else {
        write_text(out, &name, &output)
    };
    valid
}

fn write_text(
    out: &mut impl Write,
    name: &str,
    output: &Result<Output<'_, '_>, String>,
) -> std::io::Result<()> {
    match output {
        Err(e) => writeln!(out, "{name}: not JSON: {e}"),
        Ok(o) => {
            writeln!(out, "{name}: {}", if o.valid { "valid" } else { "invalid" })?;
            for e in &o.errors {
                writeln!(
                    out,
                    "  {}: {} [{}]",
                    loc(&e.instance_location()),
                    e.message(),
                    e.keyword_location()
                )?;
            }
            for f in &o.formats {
                writeln!(
                    out,
                    "  {}: format {:?} (annotation, not checked) [{}]",
                    loc(&f.instance_location),
                    f.format,
                    f.keyword_location
                )?;
            }
            Ok(())
        }
    }
}

fn write_json(
    out: &mut impl Write,
    path: &str,
    line: Option<usize>,
    output: &Result<Output<'_, '_>, String>,
) -> std::io::Result<()> {
    let mut buf = Vec::new();
    {
        let mut o = ObjectWriter::new(&mut buf);
        o.str("instance", path);
        if let Some(n) = line {
            o.u64("line", n as u64);
        }
        match output {
            Err(e) => {
                o.bool("valid", false).str("parseError", e);
            }
            Ok(r) => {
                o.bool("valid", r.valid);
                let mut errs = o.array("errors");
                for e in &r.errors {
                    errs.object()
                        .str("instanceLocation", &e.instance_location())
                        .str("keywordLocation", &e.keyword_location())
                        .str("absoluteKeywordLocation", &e.absolute_keyword_location())
                        .str("error", &e.message());
                }
                errs.finish();
                if !r.formats.is_empty() {
                    let mut anns = o.array("annotations");
                    for f in &r.formats {
                        anns.object()
                            .str("instanceLocation", &f.instance_location)
                            .str("keywordLocation", &f.keyword_location)
                            .str("format", &f.format);
                    }
                }
            }
        }
    }
    buf.push(b'\n');
    out.write_all(&buf)
}

/// One instance's result in a standard output format; an instance that is
/// not JSON is an invalid result whose one error says so.
fn write_standard(
    out: &mut impl Write,
    format: Format,
    output: &Result<Output<'_, '_>, String>,
) -> std::io::Result<()> {
    let mut buf = Vec::new();
    match output {
        Ok(o) => o.write_standard(format, &mut buf),
        Err(e) => {
            let mut o = ObjectWriter::new(&mut buf);
            o.bool("valid", false);
            if format == Format::Basic {
                o.str("keywordLocation", "")
                    .str("instanceLocation", "")
                    .str("error", &format!("not JSON: {e}"));
            }
        }
    }
    buf.push(b'\n');
    out.write_all(&buf)
}

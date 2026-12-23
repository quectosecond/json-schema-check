//! Writes a module for each of `cases.rs`'s schemas into `OUT_DIR`, as a
//! user's build script would (`CODEGEN.md`, "What a user writes"), one for
//! each group of the JSON-Schema-Test-Suite (`suite_list.rs`), with
//! `suite.rs` naming them in the groups' order, the near-bound tests'
//! (`near_list.rs`), those the runtime may differ from at the depth bound
//! (`apart_list.rs`), the differential's (`diff/`, step 10.5), and those the
//! golden output and the standard output need beside the suite's (`reports`,
//! step 10.4).

use std::fmt::Write as _;

use json_schema_check::codegen::{Error, Generator};

include!("cases.rs");
include!("suite_list.rs");
include!("near_list.rs");
include!("apart_list.rs");
include!("design.rs");

#[path = "diff/mod.rs"]
mod diff;
/// The root's tests of the reports, for the schemas they run.
#[allow(dead_code)]
mod shared {
    pub mod side {
        include!("../tests/shared/side.rs");
    }
    pub mod golden {
        include!("../tests/shared/golden.rs");
    }
    pub mod output {
        include!("../tests/shared/output.rs");
    }
}

fn main() {
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    println!("cargo::rerun-if-changed=cases.rs");
    println!("cargo::rerun-if-changed=schemas");
    println!("cargo::rerun-if-changed=suite_list.rs");
    println!("cargo::rerun-if-changed=near_list.rs");
    println!("cargo::rerun-if-changed=apart_list.rs");
    println!("cargo::rerun-if-changed=design.rs");
    println!("cargo::rerun-if-changed=../data/suite");
    println!("cargo::rerun-if-changed=../tests/shared");
    for (module, docs, root, dialect, bundled) in CASES {
        let mut reg = if *bundled {
            Registry::new()
        } else {
            Registry::empty()
        };
        let mut ids = Vec::new();
        for (uri, file) in docs.iter() {
            let bytes = std::fs::read(format!("schemas/{file}")).unwrap();
            ids.push(reg.add(uri, &bytes).unwrap());
        }
        let root = root.map_or(0, |i| ids[i]);
        let mut g = Generator::new(&reg, root).module(module);
        if let Some(d) = dialect {
            g = g.dialect(d);
        }
        let rust = g.emit().unwrap_or_else(|e| panic!("{module}: {e}"));
        std::fs::write(out.join(format!("{module}.rs")), rust).unwrap();
    }
    apart(&out);
    println!("cargo::rerun-if-changed=diff");
    println!("cargo::rerun-if-env-changed=JSC_CG_DIFF");
    let long = std::env::var("JSC_CG_DIFF")
        .ok()
        .filter(|s| !s.trim().is_empty());
    // The differential runs the runtime on instances nested to the depth
    // bound while it writes its cases (`diff/r32.rs`, `scan`): a large stack.
    let (o, spec) = (
        out.clone(),
        long.clone().unwrap_or_else(|| DIFF_PARTS.to_string()),
    );
    std::thread::Builder::new()
        .stack_size(1 << 30)
        .spawn(move || diff(&o, &spec))
        .unwrap()
        .join()
        .unwrap();
    if long.is_some() {
        // A batch of the long run: the differential alone.
        std::fs::write(out.join("suite.rs"), SUITE_NONE).unwrap();
        std::fs::write(out.join("near.rs"), NEAR_NONE).unwrap();
        std::fs::write(out.join("reports.rs"), REPORTS_NONE).unwrap();
        return;
    }
    near(&out);
    reports(&out);
    // The suite: a module per group, or `None` where the runtime refuses
    // the schema (the test checks that it does).
    let dir = out.join("suite");
    std::fs::create_dir_all(&dir).unwrap();
    let mut list = String::from(
        "/// Each suite group's generated validator, in `suite_list.rs`'s order.\n#[allow(clippy::all)]\npub static SUITE: &[Option<crate::report::Generated>] = &[\n",
    );
    let mut mods = String::new();
    let mut n = 0;
    for (k, _, doc) in suite_documents() {
        for group in doc.root().array_iter() {
            let (reg, root) = suite_registry(group);
            let rust = Generator::new(&reg, root).dialect(SUITE_DRAFTS[k].1).emit();
            match written(rust) {
                Some(rust) => {
                    std::fs::write(dir.join(format!("s{n}.rs")), rust).unwrap();
                    let _ = writeln!(
                        mods,
                        "pub mod s{n} {{\n    include!(concat!(env!(\"OUT_DIR\"), \"/suite/s{n}.rs\"));\n}}"
                    );
                    let _ = writeln!(list, "    Some(generated!(s{n}::schema)),");
                }
                None => list.push_str("    None,\n"),
            }
            n += 1;
        }
    }
    list.push_str("];\n");
    std::fs::write(out.join("suite.rs"), format!("{mods}{list}")).unwrap();
}

/// The module, or `None` where the runtime refuses the schema; one that did
/// not read back as the tree it was printed from stops the build.
fn written(rust: Result<String, Error>) -> Option<String> {
    match rust {
        Ok(rust) => Some(rust),
        Err(e @ Error::Reread { .. }) => panic!("printing is at fault: {e}"),
        Err(_) => None,
    }
}

/// The near-bound tests' modules (`near_list.rs`): each schema under the
/// default design, and under each of the six designs (`NEAR_DESIGNS`, the
/// default first) counting its hand-overs to the runtime, with `near.rs`
/// naming them in the list's order.
fn near(out: &std::path::Path) {
    use json_schema_check::codegen::rt;
    let dir = out.join("near");
    std::fs::create_dir_all(&dir).unwrap();
    let mut mods = String::new();
    let mut list = String::from(
        "/// Each near-bound schema's validator under the default design, and its verdict under each design of `NEAR_DESIGNS` counting its hand-overs, with its count.\n#[allow(clippy::all)]\npub static NEAR: &[(crate::report::Generated, &[(for<'a> fn(json_schema_check::codegen::rt::Value<'a>) -> bool, fn() -> usize)])] = &[\n",
    );
    for (i, (name, schema, ..)) in NEAR.iter().enumerate() {
        let mut reg = Registry::new();
        let root = reg
            .add(
                &format!("https://example.invalid/near/{name}.json"),
                schema.as_bytes(),
            )
            .unwrap();
        let g = Generator::new(&reg, root).module(name);
        let mut designs = vec![("n".to_string(), rt::Design::DEFAULT)];
        for d in NEAR_DESIGNS {
            let mut count = design(d);
            count.near = rt::Near::Count;
            designs.push((format!("c{d}_"), count));
        }
        for (prefix, design) in designs {
            let rust = rt::emit_with(&g, design).unwrap_or_else(|e| panic!("{name}: {e}"));
            std::fs::write(dir.join(format!("{prefix}{i}.rs")), rust).unwrap();
            let _ = writeln!(
                mods,
                "pub mod {prefix}{i} {{\n    include!(concat!(env!(\"OUT_DIR\"), \"/near/{prefix}{i}.rs\"));\n}}"
            );
        }
        let _ = write!(list, "    (generated!(n{i}::{name}), &[");
        for d in NEAR_DESIGNS {
            let _ = write!(
                list,
                "(|v| c{d}_{i}::{name}::Validator::new().is_valid(v), || c{d}_{i}::{name}::NEAR_HITS.load(std::sync::atomic::Ordering::Relaxed)), "
            );
        }
        list.push_str("]),\n");
    }
    list.push_str("];\n");
    let _ = writeln!(
        list,
        "/// The designs the near-bound tests count under, the default first.\npub const NEAR_DESIGNS: &[&str] = &{NEAR_DESIGNS:?};"
    );
    std::fs::write(out.join("near.rs"), format!("{mods}{list}")).unwrap();
}

/// The modules of `apart_list.rs`, with `apart.rs` naming them in its order.
fn apart(out: &std::path::Path) {
    let mut mods = String::new();
    let mut list = String::from(
        "/// Each schema's validator, in `apart_list.rs`'s order.\n#[allow(clippy::all)]\npub static APART: &[crate::report::Generated] = &[\n",
    );
    for (name, schema, _) in APART {
        let mut reg = Registry::new();
        let uri = format!("https://example.invalid/apart/{name}.json");
        let root = reg.add(&uri, schema.as_bytes()).unwrap();
        let rust = Generator::new(&reg, root).module(name).emit().unwrap();
        assert!(!rust.contains("// verdict: the runtime's"), "{name}");
        mods.push_str(&rust);
        let _ = writeln!(list, "    generated!({name}),");
    }
    std::fs::write(out.join("apart.rs"), format!("{mods}{list}];\n")).unwrap();
}

/// The six designs (`design`), the default first.
const NEAR_DESIGNS: [&str; 6] = ["b2", "ba", "bt", "pt", "pa", "p2"];

/// The suite's and the near-bound tests' lists, empty (a batch of the long
/// run).
const SUITE_NONE: &str =
    "#[allow(clippy::all)]\npub static SUITE: &[Option<crate::report::Generated>] = &[];\n";
const NEAR_NONE: &str = "#[allow(clippy::all)]\npub static NEAR: &[(crate::report::Generated, &[(for<'a> fn(json_schema_check::codegen::rt::Value<'a>) -> bool, fn() -> usize)])] = &[];\npub const NEAR_DESIGNS: &[&str] = &[];\n";
const REPORTS_NONE: &str = "use crate::report::Generated;\npub static META: &[(&str, Generated)] = &[];\npub static CASES: &[(&str, Generated)] = &[];\npub static CONTENT: &[(&str, usize, Generated)] = &[];\npub static PLAIN: &[(&str, &str, usize, Generated)] = &[];\n";

/// The modules of the golden output and the standard output's test that are
/// no suite group's (`tests/reports.rs`), with `reports.rs` naming them: the
/// metaschema of each dialect, the golden output's own cases, each schema
/// once, the output tests' schemas, and the suite's groups whose schema reads
/// otherwise there, parsed without its numbers' literals (a number past an
/// `f64`'s digits), than in `suite.rs`.
fn reports(out: &std::path::Path) {
    let dir = out.join("reports");
    std::fs::create_dir_all(&dir).unwrap();
    let mut mods = String::from("use crate::report::Generated;\n");
    let mut n = 0;
    let mut module = |g: Generator<'_>| {
        let rust = g.emit().unwrap();
        std::fs::write(dir.join(format!("r{n}.rs")), rust).unwrap();
        let _ = writeln!(
            mods,
            "pub mod r{n} {{\n    include!(concat!(env!(\"OUT_DIR\"), \"/reports/r{n}.rs\"));\n}}"
        );
        n += 1;
        format!("generated!(r{}::schema)", n - 1)
    };
    let mut list = String::from(
        "/// The metaschema of each dialect.\npub static META: &[(&str, Generated)] = &[\n",
    );
    let reg = Registry::new();
    for (_, dialect, _) in SUITE_DRAFTS {
        let m = module(Generator::new(
            &reg,
            shared::side::metaschema(&reg, dialect),
        ));
        let _ = writeln!(list, "    ({dialect:?}, {m}),");
    }
    list.push_str("];\n/// The golden output's cases, by their schema's text.\n#[allow(clippy::all)]\npub static CASES: &[(&str, Generated)] = &[\n");
    let mut cases: Vec<String> = shared::golden::cases().into_iter().map(|c| c.0).collect();
    cases.sort();
    cases.dedup();
    for schema in &cases {
        let mut reg = Registry::new();
        let root = reg
            .add(shared::golden::GENERATED_CASE_URI, schema.as_bytes())
            .unwrap();
        let m = module(Generator::new(&reg, root));
        let _ = writeln!(list, "    ({schema:?}, {m}),");
    }
    list.push_str("];\n/// The output tests' schemas: the file, the place in it.\npub static CONTENT: &[(&str, usize, Generated)] = &[\n");
    for (file, i, uri, schema) in shared::output::content_schemas(&suite_dir()) {
        let mut reg = Registry::new();
        let root = reg.add(&uri, &schema).unwrap();
        let m = module(Generator::new(&reg, root));
        let _ = writeln!(list, "    ({file:?}, {i}, {m}),");
    }
    list.push_str("];\n/// Suite groups by draft, file and place, from their schema parsed without literals where that changes its text.\npub static PLAIN: &[(&str, &str, usize, Generated)] = &[\n");
    for (k, file, doc) in suite_documents() {
        let (draft, dialect, _) = SUITE_DRAFTS[k];
        for (i, group) in doc.root().array_iter().enumerate() {
            let text = group.get("schema").to_json_bytes();
            let plain = json_schema_check::registry::parse(&text).unwrap();
            if plain.to_json_bytes() != text {
                let mut reg = Registry::new();
                let root = reg.add(SCHEMA_URI, &plain.to_json_bytes()).unwrap();
                let m = module(Generator::new(&reg, root).dialect(dialect));
                let _ = writeln!(list, "    ({draft:?}, {file:?}, {i}, {m}),");
            }
        }
    }
    list.push_str("];\n");
    std::fs::write(out.join("reports.rs"), format!("{mods}{list}")).unwrap();
}

/// The differential's parts (`diff/mod.rs`) and the design each is written
/// under, as `tests/diff.rs` runs them in the merge's checks: about 2,000
/// schemas under the default design, and a slice of them under each of the
/// other five (open question 44's options; `CODEGEN.md`, step 10.5).
/// `JSC_CG_DIFF` names others instead (`tools/cg_diff.sh`, the long run):
/// `DESIGN@PART,PART;DESIGN@PART...`; with it set, the build writes the
/// differential's modules alone (and `apart_list.rs`'s few), and only
/// `tests/diff.rs` is to be run.
const DIFF_PARTS: &str = "b2@random:1051:0:880,wide:1055:0:120,patterns:1052:0:150,objects:1053:0:150,corpus:40:0,dups,edges,loops,marks,names,marked:1054:0:200,chains:A:far,chains:F:far,chains:IR:far,chains:LM:far;\
    ba@random:1051:0:100,wide:1055:0:20,dups,marks,names,marked:1054:0:40;bt@random:1051:0:100,wide:1055:0:20,dups,marks,names,marked:1054:0:40;pt@random:1051:0:100,wide:1055:0:20,dups,marks,names,marked:1054:0:40;pa@random:1051:0:100,wide:1055:0:20,dups,marks,names,marked:1054:0:40;p2@random:1051:0:100,wide:1055:0:20,dups,marks,names,marked:1054:0:40";

/// The differential's modules: a module for each case of each part, under
/// its design, or `None` where the runtime refuses the schema; and whether
/// the module writes the verdict's code (else its `is_valid` is the
/// runtime's: a schema that reads its dynamic scope, or whose paths reach
/// the depth bound).
fn diff(out: &std::path::Path, spec: &str) {
    use json_schema_check::codegen::rt;
    let dir = out.join("diff");
    std::fs::create_dir_all(&dir).unwrap();
    let mut mods = String::new();
    let mut list = String::from(
        "/// The differential's modules (`build.rs`): each part's design and name, and for each of its cases the generated validator, if any, and whether its verdict is the module's own code.\n#[allow(clippy::all)]\npub static DIFF: &[(&str, &str, &[(Option<crate::report::Generated>, bool)])] = &[\n",
    );
    let mut n = 0usize;
    for group in spec.split(';').map(str::trim).filter(|s| !s.is_empty()) {
        let (dname, parts) = group.split_once('@').expect("DESIGN@PART,...");
        let d = design(dname);
        for p in parts.split(',') {
            let _ = writeln!(list, "    ({dname:?}, {p:?}, &[");
            for case in diff::part(p) {
                let mut reg = Registry::new();
                let mut root = None;
                let mut ok = true;
                for (uri, text) in &case.docs {
                    match reg.add(uri, text.as_bytes()) {
                        Ok(id) => {
                            root.get_or_insert(id);
                        }
                        Err(_) => ok = false,
                    }
                }
                let rust = match root.filter(|_| ok) {
                    Some(root) => written(rt::emit_with(&Generator::new(&reg, root), d)),
                    None => None,
                };
                match rust {
                    Some(rust) => {
                        let own = rust.contains("\n// verdict: generated:");
                        std::fs::write(dir.join(format!("d{n}.rs")), rust).unwrap();
                        let _ = writeln!(
                            mods,
                            "pub mod d{n} {{\n    include!(concat!(env!(\"OUT_DIR\"), \"/diff/d{n}.rs\"));\n}}"
                        );
                        let _ = writeln!(list, "        (Some(generated!(d{n}::schema)), {own}),");
                        n += 1;
                    }
                    None => list.push_str("        (None, false),\n"),
                }
            }
            list.push_str("    ]),\n");
        }
    }
    list.push_str("];\n");
    std::fs::write(out.join("diff.rs"), format!("{mods}{list}")).unwrap();
}

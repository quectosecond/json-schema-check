//! The es-regex json-schema-check links is the commit `es-regex.pin`
//! names (`PLAN.md`, Decisions, 2026-11-16): the lockfiles, by which Cargo
//! builds, name that commit of es-regex's repository, at the tag
//! `Cargo.toml` names. A merge's checks run this test, so that es-regex
//! cannot move under json-schema-check without a commit to the pin
//! (`tools/pin_es_regex.sh` moves all of them together). `bench/build.sh`
//! checks the checkout it builds a timed binary from against the same pin.

use std::path::Path;

/// The pinned commit: the one line of `es-regex.pin` that is not a
/// comment or blank.
fn pinned(root: &Path) -> String {
    let text = std::fs::read_to_string(root.join("es-regex.pin")).expect("es-regex.pin");
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    assert_eq!(lines.len(), 1, "es-regex.pin names one commit");
    let commit = lines[0].to_string();
    assert!(
        commit.len() == 40 && commit.bytes().all(|b| b.is_ascii_hexdigit()),
        "es-regex.pin names a full commit hash, not {commit:?}"
    );
    commit
}

/// The quoted value of `key` in the `es-regex` line of `Cargo.toml`.
fn dependency(root: &Path, key: &str) -> String {
    let manifest = std::fs::read_to_string(root.join("Cargo.toml")).expect("Cargo.toml");
    let line = manifest
        .lines()
        .find(|l| l.starts_with("es-regex"))
        .expect("Cargo.toml has an es-regex dependency");
    let at = line
        .find(&format!("{key} = \""))
        .unwrap_or_else(|| panic!("es-regex has no {key} in Cargo.toml"));
    let value = &line[at + key.len() + 4..];
    value[..value.find('"').expect("a closed quote")].to_string()
}

#[test]
fn es_regex_is_the_pinned_commit() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let source = format!(
        "source = \"git+{}?tag={}#{}\"",
        dependency(root, "git"),
        dependency(root, "tag"),
        pinned(root)
    );
    for lock in ["Cargo.lock", "codegen-tests/Cargo.lock"] {
        let text = std::fs::read_to_string(root.join(lock)).expect(lock);
        let package = text
            .split("[[package]]")
            .find(|p| p.contains("\nname = \"es-regex\"\n"))
            .unwrap_or_else(|| panic!("{lock} has no es-regex"));
        assert!(
            package.lines().any(|l| l == source),
            "{lock} does not link es-regex at the pinned commit (es-regex.pin); it has:{package}\
             moving es-regex is tools/pin_es_regex.sh and a commit, judged as a change"
        );
    }
}

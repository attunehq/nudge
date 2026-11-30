//! Tests for the `no-module-name-stutter` rule and the file variables it uses.
//!
//! The rule is a plain `SyntaxTree` query, so these tests load it from the
//! shipped `examples/rules/rust.yaml` instead of a copy. Nudge's own
//! `.nudge.yaml` does not ship it: Nudge re-exports types from private modules
//! under their full names (`schema::ContentMatcher`), which the rule flags.

use std::fs;
use std::path::Path;
use std::process::Command;

use pretty_assertions::assert_eq as pretty_assert_eq;
use simple_test_case::test_case;
use tempfile::TempDir;

use crate::nudge_binary;

const RULE: &str = "no-module-name-stutter";
const CONFIG: &str = "examples/rules/rust.yaml";

/// A temp project with the shipped Rust example rules as its `.nudge.yaml`.
fn project() -> TempDir {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = TempDir::new().expect("create temp dir");
    fs::copy(repo_root.join(CONFIG), dir.path().join(".nudge.yaml")).expect("copy config");
    dir
}

/// Run `nudge test` for the rule against `content` written to `file`.
fn run_rule(tool: &str, file: &str, content: &str) -> String {
    let dir = project();
    let output = Command::new(nudge_binary())
        .args(["test", "--rule", RULE, "--tool", tool, "--file", file])
        .args(["--content", content])
        .current_dir(dir.path())
        .output()
        .expect("run nudge test");

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr);
    pretty_assert_eq!(
        output.status.code(),
        Some(0),
        "nudge test failed: {stdout}{stderr}"
    );
    stdout
}

#[test_case("src/storage.rs", "pub struct CasStorage;", "`CasStorage`"; "suffix in a file module")]
#[test_case("src/storage/mod.rs", "pub struct DiskStorage { path: String }", "`DiskStorage`"; "suffix in mod.rs")]
#[test_case("src/cache.rs", "pub(crate) enum KeyCache {}", "`KeyCache`"; "enum item")]
#[test_case("src/storage.rs", "struct StorageBackend<T>(T);", "`StorageBackend`"; "prefix with generics")]
#[test_case("src/storage.rs", "pub trait DiskStorage {}", "`DiskStorage`"; "trait item")]
#[test_case("src/storage.rs", "pub type CasStorage = Vec<u8>;", "`CasStorage`"; "type alias")]
#[test_case("src/storage.rs", "union RawStorage { a: u8 }", "`RawStorage`"; "union item")]
#[test_case("src/disk_cache.rs", "pub struct DiskCacheEntry;", "`DiskCacheEntry`"; "snake case module")]
#[test_case("crates/db/src/storage.rs", "struct DiskStorage;", "`DiskStorage`"; "nested crate")]
#[test]
fn test_module_stutter_interrupts(file: &str, content: &str, expected_name: &str) {
    for tool in ["Write", "Edit"] {
        let stdout = run_rule(tool, file, content);
        assert!(
            stdout.contains("Result: Interrupt"),
            "expected interrupt for {file} ({tool}), got: {stdout}"
        );
        assert!(
            stdout.contains(&format!("Rename {expected_name}")),
            "expected rename of {expected_name} for {file} ({tool}), got: {stdout}"
        );
    }
}

#[test_case("src/storage.rs", "pub struct Disk;"; "module provides the context")]
#[test_case("src/storage.rs", "pub struct Storage;"; "exact module name")]
#[test_case("src/error.rs", "pub enum Error {}"; "exact error type")]
#[test_case("src/storage.rs", "pub struct Storages;"; "plural is a different word")]
#[test_case("src/cache.rs", "pub struct Cached;"; "module name is not a whole word")]
#[test_case("src/ache.rs", "pub struct Headache;"; "suffix is not a whole word")]
#[test_case("src/http.rs", "pub struct HTTPClient;"; "acronym in capitals")]
#[test_case("src/lib.rs", "pub struct LibStorage;"; "library crate root")]
#[test_case("src/main.rs", "struct MainConfig;"; "binary crate root")]
#[test_case("src/storage.rs", "fn disk_storage() {}"; "functions are not types")]
#[test_case("src/storage.rs", "mod tests {\n    struct StorageFixture;\n}"; "inline module item belongs to that module")]
#[test_case("src/foo-bar.rs", "struct FooBar;"; "file stem is not a module name")]
#[test]
fn test_module_stutter_passes(file: &str, content: &str) {
    for tool in ["Write", "Edit"] {
        let stdout = run_rule(tool, file, content);
        assert!(
            stdout.contains("Result: Passthrough"),
            "expected passthrough for {file} ({tool}), got: {stdout}"
        );
    }
}

/// `nudge check` derives file variables from each checked file's path.
#[test]
fn test_module_stutter_check_uses_each_file_path() {
    let dir = project();
    let src = dir.path().join("src");
    fs::create_dir_all(src.join("cache")).expect("create src");
    fs::write(src.join("storage.rs"), "pub struct DiskStorage;\n").expect("write storage");
    fs::write(src.join("cache/mod.rs"), "pub struct Memory;\n").expect("write cache");
    fs::write(src.join("lib.rs"), "pub struct LibStorage;\n").expect("write lib");

    let output = Command::new(nudge_binary())
        .args(["check", "src"])
        .current_dir(dir.path())
        .output()
        .expect("run nudge check");
    let stdout = String::from_utf8_lossy(&output.stdout);

    pretty_assert_eq!(output.status.code(), Some(1), "check output: {stdout}");
    let stutters = stdout
        .lines()
        .filter(|line| line.contains(RULE))
        .collect::<Vec<_>>();
    pretty_assert_eq!(stutters.len(), 1, "check output: {stdout}");
    assert!(stutters[0].contains("storage.rs"), "check output: {stdout}");
}

/// File variables need a file, so Bash and prompt rules cannot use them.
#[test]
fn test_file_variables_rejected_outside_file_rules() {
    let dir = TempDir::new().expect("create temp dir");
    fs::write(
        dir.path().join(".nudge.yaml"),
        r#"
version: 1
rules:
  - name: bash-module
    message: never
    on:
      - hook: PreToolUse
        tool: Bash
        command:
          - kind: SyntaxTree
            language: rust
            query: '((identifier) @n (#match? @n "{{ $module }}"))'
"#,
    )
    .expect("write config");

    let output = Command::new(nudge_binary())
        .arg("validate")
        .current_dir(dir.path())
        .output()
        .expect("run nudge validate");
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(!output.status.success(), "validate should fail: {stderr}");
    assert!(
        stderr.contains("apply only to Write and Edit matchers"),
        "stderr: {stderr}"
    );
}

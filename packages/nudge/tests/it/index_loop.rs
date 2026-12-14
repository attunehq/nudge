//! Tests for the `prefer-iter-over-index-range` rule.
//!
//! The rule is a plain `SyntaxTree` query, so these tests load it from the
//! shipped config files instead of a copy. That keeps
//! `examples/rules/rust.yaml` and the dogfooded `.nudge.yaml` covered.

use std::fs;
use std::path::Path;
use std::process::Command;

use pretty_assertions::assert_eq as pretty_assert_eq;
use simple_test_case::test_case;
use tempfile::TempDir;

use crate::nudge_binary;

const RULE: &str = "prefer-iter-over-index-range";

/// Config files (relative to the repository root) that ship this rule.
const CONFIGS: [&str; 2] = ["examples/rules/rust.yaml", ".nudge.yaml"];

/// Run `nudge test` for the rule from `config` and return its stdout.
fn run_rule(config: &str, tool: &str, content: &str) -> String {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = TempDir::new().expect("create temp dir");
    fs::copy(repo_root.join(config), dir.path().join(".nudge.yaml")).expect("copy config");

    let output = Command::new(nudge_binary())
        .args([
            "test",
            "--rule",
            RULE,
            "--tool",
            tool,
            "--file",
            "src/lib.rs",
        ])
        .args(["--content", content])
        .current_dir(dir.path())
        .output()
        .expect("run nudge test");

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr);
    pretty_assert_eq!(
        output.status.code(),
        Some(0),
        "nudge test failed for {config}: {stdout}{stderr}"
    );
    stdout
}

#[test_case(
    "fn f(items: &[u8]) {\n    for i in 0..items.len() {\n        let item = &items[i];\n        process(i, item);\n    }\n}",
    "Iterate over `items` instead of indexing it with `i` over `0..items.len()`";
    "for loop binding a reference"
)]
#[test_case(
    "fn f(items: &[u8]) {\n    for i in 0..items.len() {\n        let item = items[i];\n    }\n}",
    "Iterate over `items` instead of indexing it with `i`";
    "for loop binding a copy"
)]
#[test_case(
    "fn f(items: &[String]) {\n    for idx in 0..items.len() {\n        let item = items[idx].clone();\n    }\n}",
    "Iterate over `items` instead of indexing it with `idx`";
    "for loop binding a clone"
)]
#[test_case(
    "fn f(&self) {\n    for i in 0..self.items.len() {\n        let item = &self.items[i];\n    }\n}",
    "Iterate over `self.items` instead of indexing it with `i` over `0..self.items.len()`";
    "for loop over a field"
)]
#[test_case(
    "fn f(items: &[u8]) {\n    for i in 0..items.len() {\n        // Take the next one.\n        /* by reference */\n        let item = &items[i]; // borrowed\n    }\n}",
    "Iterate over `items`";
    "comments before and after the let"
)]
#[test_case(
    "fn f(items: &[u8]) {\n    for i in 0..items.len() {\n        log(i);\n        let item = &items[i];\n    }\n}",
    "Iterate over `items`";
    "let after another statement"
)]
#[test_case(
    "for i in 0..items.len() {\n    let item = &items[i];\n    process(item);\n}",
    "Iterate over `items` instead of indexing it with `i`";
    "edit snippet that is only the loop"
)]
#[test_case(
    "fn f(items: &[u8]) -> Vec<u8> {\n    (0..items.len()).map(|i| items[i]).collect()\n}",
    "Iterate over `items` instead of indexing it with `i` over `0..items.len()`";
    "range map returning a copy"
)]
#[test_case(
    "fn f(&self) -> Vec<&u8> {\n    (0..self.items.len()).map(|i| &self.items[i]).collect()\n}",
    "Iterate over `self.items`";
    "range map returning a reference to a field"
)]
#[test_case(
    "fn f(items: &[String]) -> Vec<String> {\n    (0..items.len()).map(|i| items[i].clone()).collect()\n}",
    "Iterate over `items`";
    "range map returning a clone"
)]
#[test]
fn test_index_loop_interrupts(content: &str, expected_message: &str) {
    for config in CONFIGS {
        for tool in ["Write", "Edit"] {
            let stdout = run_rule(config, tool, content);
            assert!(
                stdout.contains("Result: Interrupt"),
                "expected interrupt from {config} ({tool}), got: {stdout}"
            );
            assert!(
                stdout.contains(expected_message),
                "expected `{expected_message}` from {config} ({tool}), got: {stdout}"
            );
        }
    }
}

#[test_case(
    "fn f(args: &[String], matches: &[u8]) {\n    let first = &args[0];\n    let second = matches[1];\n}";
    "literal indexes outside a loop"
)]
#[test_case(
    "fn f(items: &[u8], other: &[u8]) {\n    for i in 0..items.len() {\n        let x = other[i];\n    }\n}";
    "indexes a different collection"
)]
#[test_case(
    "fn f(items: &[u8]) {\n    for i in 0..items.len() {\n        let x = items[i + 1];\n    }\n}";
    "index is not the loop variable"
)]
#[test_case(
    "fn f(items: &[u8]) {\n    for i in 1..items.len() {\n        let x = items[i];\n    }\n}";
    "range does not start at zero"
)]
#[test_case(
    "fn f(items: &[u8], n: usize) {\n    for i in 0..n {\n        let x = items[i];\n    }\n}";
    "range does not end at len"
)]
#[test_case(
    "fn f(items: &[u8]) {\n    for i in 0..=items.len() {\n        let x = items[i];\n    }\n}";
    "inclusive range"
)]
#[test_case(
    "fn f(a: &[u8], b: &[u8]) {\n    for i in 0..a.len() {\n        assert_eq!(a[i], b[i]);\n    }\n}";
    "indexing inside a macro"
)]
#[test_case(
    "async fn f(futures: Vec<F>) {\n    tokio::join!(futures[0], futures[1]);\n}";
    "macro arguments with literal indexes"
)]
#[test_case(
    "fn f(items: &mut [u8]) {\n    for i in 0..items.len() {\n        let x = &mut items[i];\n    }\n}";
    "mutable reference"
)]
#[test_case(
    "fn f(items: &mut [u8]) {\n    for i in 0..items.len() {\n        let x = items[i];\n        items[i] = x + 1;\n    }\n}";
    "assignment through the index"
)]
#[test_case(
    "fn f(items: &mut [u8]) {\n    for i in 0..items.len() {\n        let x = items[i];\n        items[i] += x;\n    }\n}";
    "compound assignment through the index"
)]
#[test_case(
    "fn f(segments: &mut [Segment]) {\n    for i in 0..segments.len() {\n        let seg = segments[i];\n        if seg.score < 4 {\n            segments[i].link = None;\n        }\n    }\n}";
    "field assignment through the index"
)]
#[test_case(
    "fn f(items: &mut Vec<u8>) {\n    for i in 0..items.len() {\n        let x = items[i];\n        items.push(x);\n    }\n}";
    "pushes to the collection"
)]
#[test_case(
    "fn f(items: &mut [u8]) {\n    for i in 0..items.len() {\n        let x = items[i];\n        items.swap(0, i);\n    }\n}";
    "swaps in the collection"
)]
#[test_case(
    "fn f(items: &mut [Item]) {\n    for i in 0..items.len() {\n        let x = items[i].clone();\n        items.last_mut().map(|l| l.merge(x));\n    }\n}";
    "calls a method ending in mut"
)]
#[test_case(
    "fn f(items: &[u8]) {\n    for i in 0..items.len() {\n        if ready(i) {\n            let x = items[i];\n        }\n    }\n}";
    "index used deeper in the body"
)]
#[test_case(
    "fn f(items: &[u8]) {\n    for i in 0..items.len() {\n        process(&items[i]);\n    }\n}";
    "index used as a call argument"
)]
#[test_case(
    "fn f(items: &[String]) {\n    for i in 0..items.len() {\n        let n = items[i].len();\n    }\n}";
    "binds a method result other than a clone"
)]
#[test_case(
    "fn f(items: &mut [u8]) {\n    let v: Vec<_> = (0..items.len()).map(|i| &mut items[i]).collect();\n}";
    "range map returning a mutable reference"
)]
#[test_case(
    "fn f(items: &[u8]) -> Vec<u8> {\n    (0..items.len()).map(|i| items[i] + 1).collect()\n}";
    "range map with more than the index"
)]
#[test_case(
    "fn f(items: &[u8], other: &[u8]) -> Vec<u8> {\n    (0..items.len()).map(|i| other[i]).collect()\n}";
    "range map over a different collection"
)]
#[test_case(
    "fn f(items: &[u8]) -> Vec<usize> {\n    (0..items.len()).filter(|i| items[*i] > 0).collect()\n}";
    "range filter"
)]
#[test]
fn test_index_loop_passes(content: &str) {
    for config in CONFIGS {
        for tool in ["Write", "Edit"] {
            let stdout = run_rule(config, tool, content);
            assert!(
                stdout.contains("Result: Passthrough"),
                "expected passthrough from {config} ({tool}), got: {stdout}"
            );
        }
    }
}

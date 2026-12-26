//! Static checks for installer safety behavior.

use std::{fs, path::Path};

use pretty_assertions::assert_eq as pretty_assert_eq;

#[test]
fn powershell_installer_fails_closed_when_checksum_verification_is_unavailable() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("packages dir")
        .parent()
        .expect("repo root");
    let script_path = repo_root.join("scripts/install.ps1");
    let script = fs::read_to_string(&script_path).expect("read install.ps1");

    assert!(
        !script.contains("Write-Warning-Message \"Could not verify checksum"),
        "checksum verification must not warn and continue"
    );
    assert!(
        script.contains("Write-Error-Message \"Could not download checksums"),
        "missing checksum downloads must stop installation"
    );
    assert!(
        script.contains("Write-Error-Message \"Could not find checksum"),
        "missing archive checksums must stop installation"
    );
    assert!(
        script.contains("Write-Error-Message \"Checksum verification failed!"),
        "checksum mismatches must stop installation"
    );
}

#[test]
fn shell_installer_keeps_musl_release_artifacts_available() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("packages dir")
        .parent()
        .expect("repo root");
    let script_path = repo_root.join("scripts/install.sh");
    let script = fs::read_to_string(&script_path).expect("read install.sh");

    assert!(
        script.contains("os=\"$os-musl\""),
        "the installer should continue to request musl release artifacts"
    );
    assert!(
        !script.contains("Linux musl/Alpine release binaries are not currently available"),
        "musl Linux installs should not be blocked by the installer"
    );
}

#[test]
fn installers_find_the_latest_release_without_the_rate_limited_api() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("packages dir")
        .parent()
        .expect("repo root");

    for name in ["scripts/install.sh", "scripts/install.ps1"] {
        let script = fs::read_to_string(repo_root.join(name)).expect("read installer");
        assert!(
            !script.contains("api.github.com"),
            "{name} must not call the GitHub API, which refuses callers that share an IP address"
        );
    }
}

#[test]
fn release_workflow_builds_ort_limited_targets_without_embeddings() {
    let workflow = read_release_workflow();

    pretty_assert_eq!(
        target_embeddings(&workflow, "x86_64-apple-darwin"),
        Some(false),
        "Intel macOS should build without embedding support until ONNX Runtime publishes that target"
    );
    pretty_assert_eq!(
        target_embeddings(&workflow, "aarch64-apple-darwin"),
        Some(true),
        "Apple Silicon macOS should keep local semantic embeddings"
    );
    pretty_assert_eq!(
        target_embeddings(&workflow, "x86_64-unknown-linux-gnu"),
        Some(true),
        "Linux x64 GNU should keep local semantic embeddings"
    );
    pretty_assert_eq!(
        target_embeddings(&workflow, "aarch64-unknown-linux-gnu"),
        Some(false),
        "Linux arm64 GNU should build without embedding support until ONNX Runtime links cleanly"
    );
    pretty_assert_eq!(
        target_embeddings(&workflow, "x86_64-unknown-linux-musl"),
        Some(false),
        "Linux x64 musl should build without embedding support"
    );
    pretty_assert_eq!(
        target_embeddings(&workflow, "aarch64-unknown-linux-musl"),
        Some(false),
        "Linux arm64 musl should build without embedding support"
    );
    pretty_assert_eq!(
        target_embeddings(&workflow, "x86_64-pc-windows-gnu"),
        Some(false),
        "Windows GNU should build without embedding support until ONNX Runtime publishes that target"
    );
    assert!(
        workflow.contains("args+=(--no-default-features)"),
        "feature-limited release builds should disable default embedding support"
    );
}

#[test]
fn release_workflow_checks_out_repo_before_generating_release_notes() {
    let workflow = read_release_workflow();
    let release_job = release_job(&workflow).expect("release job");

    let checkout = release_job
        .find("- uses: actions/checkout@")
        .expect("release job should checkout the repository");
    let generated_notes = release_job
        .find("--generate-notes")
        .expect("release job should create generated notes");

    assert!(
        checkout < generated_notes,
        "gh release create --generate-notes needs a git checkout before release creation"
    );
    assert!(
        release_job[checkout..generated_notes].contains("fetch-depth: 0"),
        "generated notes should have full git history available"
    );
}

fn read_release_workflow() -> String {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("packages dir")
        .parent()
        .expect("repo root");
    let workflow_path = repo_root.join(".github/workflows/release.yml");

    fs::read_to_string(&workflow_path)
        .expect("read release workflow")
        .replace("\r\n", "\n")
}

fn release_job(workflow: &str) -> Option<&str> {
    let start = workflow.find("\n    release:\n")? + 1;
    Some(&workflow[start..])
}

fn target_embeddings(workflow: &str, target: &str) -> Option<bool> {
    let start = workflow.find(&format!("- target: {target}"))?;
    let rest = &workflow[start..];
    let end = rest
        .find("\n                    - target: ")
        .unwrap_or(rest.len());
    let target_entry = &rest[..end];

    if target_entry.contains("embeddings: true") {
        Some(true)
    } else if target_entry.contains("embeddings: false") {
        Some(false)
    } else {
        None
    }
}

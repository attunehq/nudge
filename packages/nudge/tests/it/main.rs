//! Integration tests for the user-defined rules system.
//!
//! These tests verify that the YAML-based rule system works correctly:
//! - Rules are loaded from .nudge.yaml
//! - Rules match based on hook type, tool name, file pattern, and content
//! - Rules produce correct responses (interrupt vs continue vs passthrough)

mod bash;
mod basic;
mod check;
mod check_then_unwrap;
mod cli;
mod codex;
mod cursor;
mod edit_tool;
mod external;
mod find_loop;
mod fold_loop;
mod grok;
mod index_loop;
mod inline_imports;
mod install_script;
mod learn;
mod login;
mod markdown_target;
mod message_content;
mod module_stutter;
mod multiple_rules;
mod non_rust_files;
mod path_exclusions;
mod push_loop;
mod semantic;
mod setup;
mod skills;
mod syntax_tree;
mod user_prompt;
mod webfetch;

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use pretty_assertions::assert_eq as pretty_assert_eq;
use xshell::Shell;

pub fn nudge_binary() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_nudge"))
}

/// Keep credential tests independent of the developer's saved user config.
pub fn isolated_command(home: &Path) -> Command {
    let mut command = Command::new(nudge_binary());
    command
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("APPDATA", home.join("AppData/Roaming"))
        .env("USERPROFILE", home)
        .env_remove("TYPESAFE_API_KEY");
    command
}

/// Expected outcome from running a hook through nudge.
#[derive(Debug, Clone, PartialEq)]
pub enum Expected {
    /// Passthrough: exit 0, no output
    Passthrough,

    /// Continue: exit 0, output contains "continue":true
    #[allow(dead_code)]
    Continue,

    /// Interrupt: exit 2, output contains "continue":false
    Interrupt,
}

/// Build a PreToolUse hook JSON payload for Write tool.
pub fn write_hook(file_path: &str, content: &str) -> String {
    serde_json::json!({
        "hook_event_name": "PreToolUse",
        "session_id": "test",
        "transcript_path": "/tmp/test",
        "permission_mode": "default",
        "cwd": "/tmp",
        "tool_name": "Write",
        "tool_use_id": "123",
        "tool_input": {
            "file_path": file_path,
            "content": content
        }
    })
    .to_string()
}

/// Build a PreToolUse hook JSON payload for Edit tool.
pub fn edit_hook(file_path: &str, old_string: &str, new_string: &str) -> String {
    serde_json::json!({
        "hook_event_name": "PreToolUse",
        "session_id": "test",
        "transcript_path": "/tmp/test",
        "permission_mode": "default",
        "cwd": "/tmp",
        "tool_name": "Edit",
        "tool_use_id": "123",
        "tool_input": {
            "file_path": file_path,
            "old_string": old_string,
            "new_string": new_string
        }
    })
    .to_string()
}

/// Build a UserPromptSubmit hook JSON payload.
pub fn user_prompt_hook(prompt: &str) -> String {
    serde_json::json!({
        "hook_event_name": "UserPromptSubmit",
        "session_id": "test",
        "transcript_path": "/tmp/test",
        "permission_mode": "default",
        "cwd": "/tmp",
        "prompt": prompt
    })
    .to_string()
}

/// Build a PreToolUse hook JSON payload for WebFetch tool.
pub fn webfetch_hook(url: &str, prompt: &str) -> String {
    serde_json::json!({
        "hook_event_name": "PreToolUse",
        "session_id": "test",
        "transcript_path": "/tmp/test",
        "permission_mode": "default",
        "cwd": "/tmp",
        "tool_name": "WebFetch",
        "tool_use_id": "123",
        "tool_input": {
            "url": url,
            "prompt": prompt
        }
    })
    .to_string()
}

/// Build a PreToolUse hook JSON payload for Bash tool.
pub fn bash_hook(command: &str) -> String {
    bash_hook_with_cwd(command, "/tmp")
}

/// Build a PreToolUse hook JSON payload for Bash tool with custom cwd.
pub fn bash_hook_with_cwd(command: &str, cwd: &str) -> String {
    serde_json::json!({
        "hook_event_name": "PreToolUse",
        "session_id": "test",
        "transcript_path": "/tmp/test",
        "permission_mode": "default",
        "cwd": cwd,
        "tool_name": "Bash",
        "tool_use_id": "123",
        "tool_input": {
            "command": command,
            "description": "Test command"
        }
    })
    .to_string()
}

/// Build a Codex PreToolUse hook JSON payload for the apply_patch tool.
pub fn codex_apply_patch_hook(cwd: &str, command: &str) -> String {
    serde_json::json!({
        "hook_event_name": "PreToolUse",
        "session_id": "test",
        "turn_id": "turn",
        "cwd": cwd,
        "tool_name": "apply_patch",
        "tool_input": {
            "command": command
        }
    })
    .to_string()
}

/// Run nudge claude hook with the given input JSON and return (exit_code,
/// output).
pub fn run_hook(_sh: &Shell, input: &str) -> (i32, String) {
    run_agent_hook("claude", input)
}

/// Run nudge codex hook with the given input JSON and return (exit_code,
/// output).
pub fn run_codex_hook(input: &str) -> (i32, String) {
    run_agent_hook("codex", input)
}

/// Run nudge grok hook with the given input JSON and return (exit_code,
/// output).
pub fn run_grok_hook(input: &str) -> (i32, String) {
    run_agent_hook("grok", input)
}

/// Run nudge cursor hook with the given input JSON and return (exit_code,
/// output).
pub fn run_cursor_hook(input: &str) -> (i32, String) {
    run_agent_hook("cursor", input)
}

/// Build a native Cursor preToolUse hook JSON payload.
pub fn cursor_pretooluse_hook(tool_name: &str, tool_input: serde_json::Value) -> String {
    serde_json::json!({
        "hook_event_name": "preToolUse",
        "conversation_id": "test",
        "generation_id": "turn",
        "cwd": "/tmp",
        "workspace_roots": ["/tmp"],
        "tool_name": tool_name,
        "tool_input": tool_input
    })
    .to_string()
}

/// Build a native Grok PreToolUse hook JSON payload.
pub fn grok_pretooluse_hook(tool_name: &str, tool_input: serde_json::Value) -> String {
    serde_json::json!({
        "hookEventName": "pre_tool_use",
        "sessionId": "test",
        "cwd": "/tmp",
        "workspaceRoot": "/tmp",
        "permissionMode": "default",
        "toolName": tool_name,
        "toolInput": tool_input
    })
    .to_string()
}

fn run_agent_hook(agent: &str, input: &str) -> (i32, String) {
    // Run the binary directly with stdin
    let mut child = Command::new(nudge_binary())
        .args([agent, "hook"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to spawn nudge");

    // Write input to stdin
    {
        let stdin = child.stdin.as_mut().expect("failed to get stdin");
        stdin
            .write_all(input.as_bytes())
            .expect("failed to write to stdin");
    }

    let output = child.wait_with_output().expect("failed to wait for nudge");

    let exit_code = output.status.code().unwrap_or(-1);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    // For interrupt responses, output goes to stderr
    // For continue responses, output goes to stdout
    // cargo -q suppresses compiler warnings, so we can use output directly
    let combined = if !stdout.trim().is_empty() {
        stdout.trim().to_string()
    } else {
        stderr.trim().to_string()
    };

    (exit_code, combined)
}

pub fn assert_expected(exit_code: i32, output: &str, expected: Expected) {
    match expected {
        Expected::Passthrough => {
            pretty_assert_eq!(
                exit_code,
                0,
                "expected passthrough (exit 0), output: {output}"
            );
            assert!(
                output.is_empty(),
                "expected no output for passthrough, got: {output}"
            );
        }
        Expected::Continue => {
            pretty_assert_eq!(exit_code, 0, "expected continue (exit 0)");
            assert!(
                !output.is_empty(),
                "expected non-empty output for continue, got nothing"
            );
            // Continue responses are plain text for UserPromptSubmit
        }
        Expected::Interrupt => {
            pretty_assert_eq!(
                exit_code,
                0,
                "expected interrupt (exit 0), output: {output}"
            );
            assert!(
                output.contains(r#""permissionDecision":"deny""#),
                "expected permissionDecision:deny in output, got: {output}"
            );
        }
    }
}

/// Run a nudge subcommand and return (exit_code, stdout, stderr).
pub fn run_nudge(args: &[&str]) -> (i32, String, String) {
    let output = Command::new(nudge_binary())
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("failed to run nudge");

    let exit_code = output.status.code().unwrap_or(-1);
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();

    (exit_code, stdout, stderr)
}

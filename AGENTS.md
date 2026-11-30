# AGENTS.md

This file provides guidance to Codex (Codex.ai/code) when working with code in this repository.

## The Spirit of Nudge

Nudge is a **collaborative partner**, not a rule enforcer. It helps you remember coding conventions so you can focus on the user's actual problem. Internalize these points:

1. **Nudge is on your side.** When it sends a message, that's a colleague tapping your shoulder, not a reprimand.
2. **Direct does not mean hostile.** Messages are blunt because that's what cuts through when you're focused. Trust the feedback.
3. **Don't route around it.** If you're tempted to work around a Nudge message, pause. Either follow the rule, or flag that the rule needs fixing.

For the full philosophy (why Nudge exists, the "collaborative memory layer" framing, the rally copilot analogy), see [README.md](README.md).

### Working on Nudge Itself

Nudge is dogfooded here. Your experience using it is direct feedback:

- **Rule feels unclear?** That's signal to improve the wording. Mention it.
- **Rule feels wrong?** Let's fix the rule, not route around it.

## Build and Test Commands

```bash
# Build
cargo build -p nudge

# Run all tests
cargo test -p nudge

# Run a specific test
cargo test -p nudge test_name

# Run the CLI
cargo run -p nudge -- claude hook      # Respond to Claude hook (reads JSON from stdin)
cargo run -p nudge -- claude setup     # Install hooks, bundled skills, and commands for Claude
cargo run -p nudge -- claude skills install # Install the bundled Claude skills
cargo run -p nudge -- codex hook       # Respond to Codex hook (reads JSON from stdin)
cargo run -p nudge -- codex setup      # Install hooks and bundled skills for Codex
cargo run -p nudge -- codex skills install # Install the bundled Codex skills
cargo run -p nudge -- grok hook        # Respond to Grok Build hook (reads JSON from stdin)
cargo run -p nudge -- grok setup       # Install hooks and bundled skills for Grok Build
cargo run -p nudge -- grok skills install # Install the bundled Grok skills
cargo run -p nudge -- cursor hook      # Respond to Cursor hook (reads JSON from stdin)
cargo run -p nudge -- cursor setup     # Install hooks and bundled skills for Cursor
cargo run -p nudge -- cursor skills install # Install the bundled Cursor skills
cargo run -p nudge -- login typesafe.ai # Verify and save a TypeSafe API key
cargo run -p nudge -- learn add        # Record a repo-local learned incident note
cargo run -p nudge -- learn search     # Search learned incident notes
cargo run -p nudge -- learn embeddings # Manage local learned-note embeddings
cargo run -p nudge -- test             # Test a rule against sample input
cargo run -p nudge -- validate         # Validate rule config files
cargo run -p nudge -- check            # Check project files against rules (for CI)
```

## Release Version Contract

`packages/nudge/Cargo.toml` keeps `[package] version = "0.1.0"` as package
metadata only. This is intentional, not stale metadata.

Nudge is distributed as built GitHub release binaries. The release version
source of truth is the git tag, the built binary version derived by
`packages/nudge/build.rs`, and the GitHub release assets. Do not flag Cargo
package version metadata as a release blocker unless the project explicitly
decides to publish crates.io artifacts.

## Architecture

### CLI Structure

```
nudge claude hook   - Receives hook JSON on stdin, evaluates rules, outputs response
nudge claude setup  - Writes hook configuration and installs the bundled skills and commands for Claude
nudge claude skills install - Installs the bundled skills into .claude/skills
nudge codex hook    - Receives hook JSON on stdin, evaluates rules, outputs response
nudge codex setup   - Writes hook configuration and installs the bundled skills for Codex
nudge codex skills install - Installs the bundled skills into .agents/skills
nudge grok hook     - Receives hook JSON on stdin, evaluates rules, outputs response
nudge grok setup    - Writes hook configuration and installs the bundled skills for Grok Build
nudge grok skills install - Installs the bundled skills into .grok/skills
nudge cursor hook   - Receives hook JSON on stdin, evaluates rules, outputs response
nudge cursor setup  - Writes hook configuration and installs the bundled skills for Cursor
nudge cursor skills install - Installs the bundled skills into .cursor/skills
nudge login typesafe.ai - Verify and save a TypeSafe API key outside the repository
nudge learn add     - Record a repo-local learned incident note in .nudge/learned
nudge learn list    - List repo-local learned incident notes
nudge learn search  - Search learned incident notes with BM25 or configured local embeddings
nudge learn embeddings - Enable, rebuild, or inspect local learned-note embeddings
nudge test          - Test a specific rule against sample input
nudge validate      - Validate and display parsed rule configs
nudge check         - Check project files against rules (CI/linter mode)
```

### Module Layout

- `src/main.rs` - CLI entry point using clap
- `src/credentials.rs` - User-level credential storage and environment overrides
- `src/cmd/login.rs` - TypeSafe API key verification and login
- `src/agent.rs` - Provider adapters for Claude Code, Codex CLI, Grok Build, and Cursor
- `src/hook.rs` - Normalized hook event model
- `src/hook/evaluate.rs` - Provider-neutral rule evaluation
- `src/hook/response.rs` - Provider-specific response rendering
- `src/hook/apply_patch.rs` - Codex apply_patch normalization
- `src/learn.rs` - Repo-local learned incident notes and BM25 retrieval
- `src/learn/embeddings.rs` - Local FastEmbed embedding cache and hybrid retrieval
- `src/skills.rs` - Bundled skill and Claude command assets plus installation helpers
- `src/cmd/command_install.rs` - Shared command/prompt install reporting
- `src/cmd/claude/hook.rs` - Hook command: deserializes input, evaluates rules, emits response
- `src/cmd/claude/setup.rs` - Setup command: configures hooks in settings.local.json
- `src/cmd/claude/skills.rs` - Skills command: installs the bundled skills into .claude/skills
- `src/cmd/codex/hook.rs` - Hook command: deserializes input, evaluates rules, emits response
- `src/cmd/codex/setup.rs` - Setup command: configures hooks in hooks.json
- `src/cmd/codex/skills.rs` - Skills command: installs the bundled skills into .agents/skills
- `src/cmd/grok/hook.rs` - Hook command: deserializes input, evaluates rules, emits response
- `src/cmd/grok/setup.rs` - Setup command: configures hooks in .grok/hooks/nudge.json
- `src/cmd/grok/skills.rs` - Skills command: installs the bundled skills into .grok/skills
- `src/cmd/cursor/hook.rs` - Hook command: deserializes input, evaluates rules, emits response
- `src/cmd/cursor/setup.rs` - Setup command: configures hooks in .cursor/hooks.json
- `src/cmd/cursor/skills.rs` - Skills command: installs the bundled skills into .cursor/skills
- `src/cmd/learn.rs` - CLI for adding, listing, and searching learned notes
- `src/cmd/test.rs` - Test command: test a rule against sample input
- `src/cmd/validate.rs` - Validate command: parse and display rule configs
- `src/cmd/check.rs` - Check command: validate project files against rules for CI
- `packages/nudge/skills/nudge/` - Source files for the bundled Nudge router skill compiled into the binary
- `packages/nudge/skills/nudge-learnings/` - Source files for the bundled Nudge learnings skill compiled into the binary
- `packages/nudge/commands/` - Source files for bundled Claude Nudge slash commands compiled into the binary
- `src/rules.rs` - Rule loading from config files
- `src/rules/schema.rs` - Rule schema facade and hook matcher types
- `src/rules/schema/` - Focused matcher implementations for content, glob paths, project state, tree-sitter syntax, and URLs, plus file variables (`{{ $module }}`) derived from the evaluated file's path
- `src/rules/schema/target.rs` - File content targets, including raw content and Markdown code-block extraction
- `src/snippet.rs` - Code snippet rendering for rule violations (uses `annotate-snippets`)

### How Nudge Communicates

When Nudge has something to share, it responds in one of several ways:

- **Passthrough**: Nothing to note. Carry on!
- **Continue**: For UserPromptSubmit hooks, Nudge injects context as plain text
- **Learned context**: For UserPromptSubmit hooks, Nudge searches `.nudge/learned/*.md` with BM25, or hybrid BM25 plus local embeddings when `learn.embeddings.enabled` is set in `.nudge.yaml` or `.nudge.yml`, and injects the most relevant incident notes when the prompt resembles a known scenario. For supported PreToolUse command surfaces, learned context can be surfaced as an allow-with-context warning.
- **Interrupt**: For PreToolUse hooks, Nudge blocks the operation and explains what to fix
- **Warning**: For uninspectable provider inputs and opt-in Jev semantic findings, uncertainty, or skipped checks, Nudge allows the operation and returns model-visible context.
- **Substitute**: For deterministic PreToolUse Bash rules, Nudge rewrites the command and lets it proceed

The response type is determined by the hook type:
- `PreToolUse` block rules **interrupt** (block provider-supported Write/Edit/WebFetch/Bash operations)
- `PreToolUse` semantic rules choose `warn` (**allow with context**) or `block` (**deny completed findings**). Uncertain judgments and skipped checks always allow with context.
- `PreToolUse` substitute rules **allow with updated input** (Claude Code, Codex CLI, Grok Build, and Cursor Bash commands)
- `UserPromptSubmit` rules always **continue** (inject guidance into the conversation)
- `PermissionRequest` is parsed but always **passes through** until Nudge has a permission-specific rule surface
- `Delete` is normalized but not yet matchable from YAML rules

Write/Edit file rules evaluate a file content `target` before applying content
matchers. `target: { kind: Content }` is the default raw-content behavior.
`target: { kind: MarkdownCodeBlock, language: rust }` evaluates matchers inside
matching fenced Markdown code blocks and translates match spans back to the
physical Markdown file for snippets and `nudge check` line numbers.

## Keeping Documentation in Sync

Nudge has several documentation sources that must stay aligned. When updating one, consider whether the others need updates too.

| Document | Audience | Purpose | Focus |
|----------|----------|---------|-------|
| **AGENTS.md** | Codex, developing Nudge | Repository guidance for Codex | Architecture, internals, testing patterns |
| **CLAUDE.md** | Claude Code, developing Nudge | Repository guidance for Claude | Architecture, internals, testing patterns |
| **README.md** | Humans evaluating or contributing | Landing page and quick orientation | What Nudge is, why it exists, where to start |
| **docs/user-guide.md** | Users installing and configuring Nudge | How to install, configure, and use Nudge | Setup, expectations, examples, troubleshooting |
| **docs/developer-guide.md** | Contributors changing Nudge | How to develop and dogfood Nudge | Architecture, tests, live-agent validation |
| **docs/maintenance.md** | The daily maintenance agent, and Jess | Maintenance policy the daily run follows | Upgrades, issue triage, escalation, merge bar |
| **packages/nudge/skills/nudge/** | Agents using Nudge | How to respond to Nudge, set it up locally, and write/debug rules | Setup, rule syntax, hook responses, validation, CI |
| **packages/nudge/skills/nudge-learnings/** | Agents debugging repo-specific issues | How to search, apply, and record learned incident notes | Proactive debugging memory, BM25/embeddings, recording learnings |

**AGENTS.md** (this file) is Codex-facing bootstrap guidance for developing Nudge.

**CLAUDE.md** is Claude-facing bootstrap guidance for developing Nudge.

**README.md** is the front door: a concise landing page that explains what Nudge is and points to the deeper guides.

**docs/user-guide.md** and **docs/developer-guide.md** are the durable guides for users and contributors.

**docs/maintenance.md** is the policy for the daily maintenance run: what it upgrades and fixes on its own, what it escalates to Jess, and when it merges. Change the policy there, not in the scheduled task prompt.

**packages/nudge/skills/nudge/** is the self-contained agent-facing Nudge router. It should stay scannable, copy-pasteable, and complete enough for modern agents to set up local hooks when needed, understand hook responses, write rules, debug rules, validate changes, and add CI gates without relying on CLI docs subcommands.

**packages/nudge/skills/nudge-learnings/** is the focused agent-facing learnings workflow. It should stay proactive about searching `.nudge/learned` during repo debugging and recording durable repo-specific fixes after the issue is solved.

When you change something fundamental, such as changing the rule format, setup flow, learned-note behavior, or collaborative framing, update every affected source.

## Jev Semantic Rules

Opt-in Write/Edit `semantic` rules select ordinary Rust comments, evaluate Noul
judgments through Jev 1.13.0, and support `action: warn` or `action: block`.
`thresholds.violation` controls the probability at which a finding fires. The
client reads `TYPESAFE_API_KEY`, falling back to user-level `credentials.json`
saved by `nudge login typesafe.ai`, and uses a fixed TypeSafe endpoint.
`src/semantic.rs` owns planning and policy; `src/semantic/` contains configuration,
selection, exact edit snapshots, and the HTTP client. Tests inject a transport,
without reading credentials or contacting Jev. Checks are best effort: retryable
failures back off and retry, and uncertain judgments or checks that cannot run are
warnings naming what was skipped. Only error findings block hooks or fail `nudge check`.
See [the semantic rules guide](docs/semantic-rules.md) for the full contract.

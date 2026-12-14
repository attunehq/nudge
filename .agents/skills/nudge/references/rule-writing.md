# Nudge Rule Writing

Use this reference when writing or changing `.nudge.yaml`, `.nudge.yml`, or
`.nudge/**/*.yaml`. Rules describe deterministic or opt-in semantic conventions. Learned incident notes
are repo memory; use `nudge-learnings` for those.

## Rule Locations

Nudge loads all matching config files additively:

- user-level `rules.yaml`
- project `.nudge.yaml`
- project `.nudge.yml`
- project `.nudge/**/*.{yaml,yml}`

User-level `rules.yaml` lives under the platform config directory:

- Linux: `~/.config/nudge/rules.yaml`
- macOS: `~/Library/Application Support/com.attunehq.nudge/rules.yaml`
- Windows: `%APPDATA%\attunehq\nudge\config\rules.yaml`

Use project files for repo conventions. Use user-level rules for personal
preferences that should follow the user across repositories.

## Commands

```bash
nudge validate
nudge test
nudge test --help
nudge check
nudge check src/ docs/
nudge syntaxtree --language rust src/lib.rs
```

Read [validation.md](validation.md) before choosing proof commands. Read
[ci.md](ci.md) for scripted gates.

## Rule Shape

```yaml
version: 1

rules:
  - name: rule-identifier
    description: Human-readable description
    action: block
    message: "Tell the agent what is wrong and how to fix it, then retry."
    on:
      - hook: PreToolUse
        tool: Write
        file: "**/*.rs"
        target:
          kind: Content
        content:
          - kind: Regex
            pattern: "\\bunwrap\\("
            suggestion: "Return or handle the error instead of unwrapping."

      - hook: PreToolUse
        tool: Edit
        file: "**/*.rs"
        new_content:
          - kind: Regex
            pattern: "\\bunwrap\\("
```

Important defaults:

- `action` defaults to `block`. Other supported actions are `substitute` and `warn` (semantic rules only).
- `description` is optional.
- `message` is required for useful block rules and should be actionable.
- `on` is a list; any matcher can trigger the rule.
- `target` defaults to raw file content with `kind: Content`.

## File Patterns

`file` accepts one glob or an ordered list. In a list, patterns prefixed with
`!` exclude matching paths. The last matching pattern wins, which permits a
later positive pattern to include a path again.

```yaml
file:
  - "**/*.ts"
  - "!**/*.gen.ts"
```

The list must contain at least one positive pattern. Exclusions apply in live
Write and Edit hooks and in `nudge check`.

## Hooks And Tools

Use `PreToolUse` when matching an attempted operation:

- `tool: Write`: match content being written to a new file with `content:`
- `tool: Edit`: match replacement text with `new_content:`; each replacement in
  a multi-edit is matched on its own
- `tool: WebFetch`: match fetched URLs with `url:`
- `tool: Bash`: match shell commands with `command:`

Use `UserPromptSubmit` when injecting guidance at turn start:

```yaml
version: 1
rules:
  - name: dev-server-hint
    message: "Use the repo's existing dev-server command before inventing a new one."
    on:
      - hook: UserPromptSubmit
        prompt:
          - kind: Regex
            pattern: "(?i)start.*(server|dev)|run.*local"
```

`UserPromptSubmit` rules always continue by injecting context. `PreToolUse`
block rules interrupt supported operations. `PreToolUse` Bash substitute rules
rewrite deterministic commands and allow the updated command to run.

## Provider Support

Read [hook-responses.md](hook-responses.md) when a rule behaves differently
between providers.

Supported YAML surfaces today:

- Claude Code: `Write`, `Edit`, `WebFetch`, `Bash`, and `UserPromptSubmit`
- Codex CLI: `UserPromptSubmit`, `Write` through `apply_patch` add-file parsing,
  `Edit` through `apply_patch` update parsing, and partial Bash coverage
- Grok Build: `Write`, `Edit`, `WebFetch`, and `Bash` through Grok tool aliases.
  `UserPromptSubmit` is registered, but Grok currently ignores prompt-hook stdout
- Cursor / cursor-agent: `Write`, `Edit`, and `Bash` through `Write`, `Shell`,
  and `beforeShellExecution`. `UserPromptSubmit` is registered as
  `beforeSubmitPrompt`; native output is a gate, and context is emitted as
  Claude-compat `additionalContext`

`Delete` and `PermissionRequest` are normalized internally, but do not have YAML
matchers yet. Write Codex file rules in terms of `Write` and `Edit`; `apply_patch`
is an adapter detail.

## File Content Targets

File rules evaluate `target:` before running `content:` or `new_content:`.

Raw content is the default:

```yaml
target:
  kind: Content
```

Markdown code blocks can be targeted without matching prose:

```yaml
target:
  kind: MarkdownCodeBlock
  language: rust
```

`MarkdownCodeBlock` evaluates fenced code blocks for one language. The language
comes from the first code-fence info-string word, such as `rust`, `rs`, `ts`, or
`python`. Snippets and `nudge check` line numbers point back to the physical
Markdown file. All content matchers must match the same target string.

## Matcher Kinds

Use these matcher kinds in `content:`, `new_content:`, `command:`, `prompt:`,
and supported project-state fields:

- `Regex`: regular expression match with optional `replace` and `suggestion`
- `SyntaxTree`: tree-sitter query for supported languages
- `External`: run a trusted local command against file content

Use `Regex` for simple text patterns, `SyntaxTree` for structure, and `External`
when an existing checker is the clearest source of truth.

Use `Regex` under `url:`. URL matchers support `pattern:` and optional
`suggestion:`.

## Regex

All regex patterns use Rust regex syntax. Add inline flags at the start for
modifiers, and combine them like `(?im)`.

- `(?i)`: case-insensitive
- `(?m)`: multiline mode; `^` and `$` match line boundaries
- `(?s)`: dot matches newline
- `(?R)`: CRLF mode when multiline is enabled
- `(?U)`: ungreedy mode
- `(?u)`: Unicode mode, enabled by default
- `(?x)`: verbose mode with ignored whitespace and `#` comments

Example:

```yaml
- kind: Regex
  pattern: "(?m)^[ \\t]+use "
```

## Suggestions And Captures

Use `suggestion:` to make messages context-aware:

```yaml
version: 1
rules:
  - name: no-unwrap
    description: Use expect with context instead of unwrap
    message: "{{ $suggestion }}"
    on:
      - hook: PreToolUse
        tool: Write
        file: "**/*.rs"
        content:
          - kind: Regex
            pattern: "(?P<expr>\\w+)\\.unwrap\\(\\)"
            suggestion: "Replace {{ $expr }}.unwrap() with {{ $expr }}.expect(\"...\")"
```

Capture syntax:

- `{{ $1 }}` and `{{ $2 }}` reference positional captures.
- `{{ $name }}` references named captures from `(?P<name>...)`.
- `{{ $suggestion }}` inserts the interpolated matcher suggestion into the
  rule message.

Interpolation is two phase: the matcher suggestion sees captures first, then the
rule message can reference `{{ $suggestion }}`. Each match gets its own
capture-specific suggestion.

## SyntaxTree

Use `kind: SyntaxTree` for AST-aware rules:

```yaml
content:
  - kind: SyntaxTree
    language: typescript
    query: |
      (function_declaration
        name: (identifier) @fn_name)
    suggestion: "Review function {{ $fn_name }}."
```

Supported languages:

- `rust`
- `typescript`
- `javascript`
- `python`
- `go`
- `java`
- `csharp`
- `kotlin`
- `haskell`

Tree-sitter queries use S-expressions. Captures use `@name` and can be
referenced in suggestions. Use `nudge syntaxtree --language <language>
<file-or-source>` to inspect node names while debugging.

Use `SyntaxTree` when regex would match comments, strings, or unrelated syntax.

A query can span several statements. Put `.` between two sibling patterns to
require that they are adjacent, and use `(#eq? @a @b)` to require that two
captures have the same text. This Rust query matches an `is_none()` guard
followed immediately by an unwrap of the same value:

```scheme
(
  (expression_statement
    (if_expression
      condition: (call_expression
        function: (field_expression
          value: (identifier) @checked
          field: (field_identifier) @check))))
  .
  (let_declaration
    value: (call_expression
      function: (field_expression
        value: (identifier) @unwrapped
        field: (field_identifier) @unwrap)))
  (#eq? @check "is_none")
  (#eq? @unwrap "unwrap")
  (#eq? @checked @unwrapped))
```

The two statements form a top-level group with no parent node. For a single
replacement, an Edit's `new_content` may be only the replacement text, a few
lines from inside a function. Those lines parse with `source_file` as their
parent, so `(block ...)` would miss them. When they do not parse cleanly, such
as a `match` arm cut off after `Some(x) => {`, they sit under an `ERROR` node,
which `(_ ...)` does not match.

Comments are named nodes, so a comment between two statements breaks a `.`
anchor. To allow them, put the comments between two anchors:
`(expression_statement) . [(line_comment) (block_comment)]* . (let_declaration)`.
An attribute such as `#[allow(clippy::unwrap_used)]` on the `let` is a separate
`attribute_item` sibling, so add `(attribute_item)` to the alternatives to
allow it. To require that a pattern is the last statement in a block while
allowing comments after it, anchor to the closing brace:
`(block (return_expression) . [(line_comment) (block_comment)]* . "}")`.
A quantifier followed by a bare trailing `.` does not enforce this.
Anchor to the opening brace the same way to require the first statement:
`(block "{" . [(line_comment) (block_comment)]* . (expression_statement) ...)`.
Use both to require that a pattern is the only statement in a block.

Text predicates such as `#not-match?` see a capture's full source, comments
included. To exclude `?` or `return` from a loop, run the predicate on the
narrowest captures that matter, such as the `if` condition, not the whole
body, or a comment like `// done?` will skip a valid match.

`#eq?` behaves differently when a capture is missing from a match, such as a
capture that only one branch of an alternation sets. `(#eq? @a "text")` passes
when `@a` is missing, but `(#eq? @a @b)` fails unless both captures are
present. When an alternation branch has no node to compare, capture a node
that trivially satisfies the check, as in `left: (identifier) @assigned @operand`.

The `prefer-let-else-over-check-unwrap` rule in `examples/rules/rust.yaml`
extends this with negated checks, `Result` checks, and an early-exit
requirement. The `prefer-collect-over-push-loop` rule in the same file uses
both brace anchors to match a `for` loop whose only statement pushes to the
`Vec` declared right before it, `prefer-find-over-search-loop` matches a
loop whose only statement is an `if` that assigns and breaks, and
`prefer-fold-over-accumulator-loop` matches a loop whose only statement
updates the variable declared right before it. `prefer-iter-over-index-range`
uses `#eq?` twice, tying a `for i in 0..items.len()` loop variable to the index
and the range's collection to the indexed one, and leaves out the `"{"` anchor
so the indexing `let` may be any direct statement of the loop body.

### File Variables

In Write and Edit rules, a `SyntaxTree` query can reference values derived
from the path of the file being written, as `{{ $name }}`. Nudge fills them in
before compiling the query for that file:

| Variable | Value | Example |
| --- | --- | --- |
| `{{ $module }}` | The Rust module the file defines | `src/disk_cache.rs` gives `disk_cache` |
| `{{ $module_pascal }}` | That module name in PascalCase | `src/disk_cache.rs` gives `DiskCache` |

`src/storage.rs` and `src/storage/mod.rs` both define `storage`. Crate roots
(`lib.rs`, `main.rs`), non-Rust files, and files whose name is not an
identifier define no module. A query that references a variable the file does
not define does not match that file, so the rule skips it.

Values are regex-escaped before interpolation, so they match literally inside
`#match?`. Put references inside a quoted predicate string:

```scheme
(source_file
  (struct_item name: (type_identifier) @name)
  (#match? @name "[a-z0-9]{{ $module_pascal }}$"))
```

An unknown variable name fails validation, and so does a file variable in a
Bash or UserPromptSubmit rule, which has no file. `nudge check` derives the
variables from each checked file's path, and `nudge test --file` from the
`--file` value. The `no-module-name-stutter` rule in
`examples/rules/rust.yaml` uses `{{ $module_pascal }}` to catch type names that
repeat their module's name, such as `storage::DiskStorage`.

If a parser cannot produce a tree, the matcher passes silently. Tree-sitter
usually recovers from incomplete syntax, so useful matches can still fire while
an agent is mid-edit.

## External

Use `kind: External` to delegate file-content matching to a trusted local
program:

```yaml
content:
  - kind: External
    command: ["npx", "markdownlint", "--stdin"]
    timeout_ms: 10000
```

Nudge pipes the candidate content to the command's stdin:

- exit code `0`: no match
- non-zero exit: match
- missing command, spawn/wait failure, or timeout: match

External matchers fail closed so missing checkers do not silently disable
policy. They expose `{{ $command }}` and `{{ $external_status }}` captures for
messages:

```yaml
message: |
  Format this Markdown table so columns are aligned.
  Status: {{ $external_status }}
  Pipe the content to `{{ $command }}` to inspect the checker output.
```

Rule YAML with `External` matchers is trusted local code. Do not run rules from
a source you would not trust to execute commands on your machine. `timeout_ms`
defaults to `5000`; `0` waits indefinitely.

External matchers do not identify specific spans, so they do not render precise
code snippets.

## Bash Project State

`Bash` rules can add `project_state:` matchers. All project-state matchers must
pass before the command matchers run.

```yaml
version: 1
rules:
  - name: block-main-push
    description: Block git push on main branch
    message: "`git push` is not allowed on `main`. Create a feature branch first."
    on:
      - hook: PreToolUse
        tool: Bash
        command:
          - kind: Regex
            pattern: "git\\s+push"
        project_state:
          - kind: Git
            branch:
              - kind: Regex
                pattern: "^main$"
```

Available project state:

- `kind: Git` with `branch:` matchers against the current branch name

If the current directory is not in a Git repo, `Git` project-state matchers log
a warning and return false.

## Substitution Rules

Use `action: substitute` for deterministic Bash command rewrites:

```yaml
version: 1
rules:
  - name: use-yarn-add
    description: Use yarn add instead of npm install
    action: substitute
    on:
      - hook: PreToolUse
        tool: Bash
        command:
          - kind: Regex
            pattern: "^npm install(?: (?P<args>.*))?$"
            replace: "yarn add {{ $args }}"
```

Substitution rules apply regex `replace:` templates in rule order, return the
provider's full updated tool input, and add provider-specific context so the
model can see what changed. Use substitution only for mechanical rewrites. Do
not use it when judgment or interactive confirmation is needed.

`nudge check` ignores substitute rules because check mode scans repository files
against file-based block rules. Substitutions need a live Bash hook payload and
a provider that can receive updated input.

## Messages

When a block rule matches file content, Nudge displays a compiler-style snippet
and prints your message at each match location. Write the message for one
occurrence.

Good messages answer:

1. What matched?
2. Why does it matter?
3. What should the agent do next?

Prefer direct wording:

```yaml
message: "Move this import to the top of the file, then retry."
```

Avoid vague wording:

```yaml
message: "Please follow best practices."
```

If an agent ignores a rule, make the message clearer and more actionable. Treat
ignored rules as feedback on clarity.

## Examples

### Block Indented Imports

```yaml
version: 1
rules:
  - name: no-inline-imports
    description: Move imports to the top of the file
    message: "Move this import to the top of the file, then retry."
    on:
      - hook: PreToolUse
        tool: Write
        file: "**/*.rs"
        content:
          - kind: Regex
            pattern: "(?m)^[ \\t]+use "
      - hook: PreToolUse
        tool: Edit
        file: "**/*.rs"
        new_content:
          - kind: Regex
            pattern: "(?m)^[ \\t]+use "
```

### Block Rust Syntax In Markdown Code Blocks

```yaml
version: 1
rules:
  - name: no-rust-lhs-type-annotations-in-docs
    description: Use inferred local types in Rust Markdown examples
    message: "Use type inference in this Rust code block, then retry."
    on:
      - hook: PreToolUse
        tool: Write
        file: "**/*.md"
        target:
          kind: MarkdownCodeBlock
          language: rust
        content:
          - kind: SyntaxTree
            language: rust
            query: "(let_declaration type: (_) @type)"
```

### Redirect WebFetch To Local Source

```yaml
version: 1
rules:
  - name: prefer-local-docs
    description: Read local crate source instead of fetching from docs.rs
    message: "{{ $suggestion }}"
    on:
      - hook: PreToolUse
        tool: WebFetch
        url:
          - kind: Regex
            pattern: "docs\\.rs/(?P<crate>[^/]+)"
            suggestion: "Read local source at ~/.cargo/registry/src/*/{{ $crate }}-*"
```

### Run An External Markdown Checker

```yaml
version: 1
rules:
  - name: format-markdown-tables
    description: Ensure Markdown tables have aligned columns
    message: |
      Format this Markdown table so columns are aligned.
      Status: {{ $external_status }}
      Pipe the content to `{{ $command }}` to inspect the checker output.
    on:
      - hook: PreToolUse
        tool: Write
        file: "**/*.md"
        content:
          - kind: External
            command: ["npx", "markdownlint", "--stdin"]
            timeout_ms: 10000
```

### Block Dangerous Shell Commands

```yaml
version: 1
rules:
  - name: block-dangerous-rm
    description: Block dangerous rm commands
    message: "This command could delete critical files. Verify the path first."
    on:
      - hook: PreToolUse
        tool: Bash
        command:
          - kind: Regex
            pattern: "rm\\s+-[rf]*\\s+/"
```

## Validation Workflow

After editing rules, read [validation.md](validation.md) and run the checks that
prove the changed rule parses and behaves as intended.

## Natural-language lint rules with Jev

Semantic rules evaluate ordinary Rust comments in the context of adjacent code.
They run during supported Write/Edit hooks and `nudge check`. Run
`nudge login typesafe.ai` to save a TypeSafe API key, or set `TYPESAFE_API_KEY`
in the environment. Selected source context is sent to TypeSafe; credentials
stay out of rule YAML.
Repositories without semantic rules make no Jev requests.

```yaml
version: 1
rules:
  - name: comments-explain-intent
    action: warn
    message: >-
      Remove this redundant comment or explain the non-obvious intent or
      constraint. Do not invent a reason.
    on:
      - hook: PreToolUse
        tool: Write
        file: "**/*.rs"
        semantic:
          select: { kind: Comments, language: rust }
          violates: >-
            The selected comment merely restates what the adjacent code does
            and adds no useful intent, constraint, contract, or non-obvious context.
          allow: >-
            The comment explains intent, an API contract, a safety invariant,
            compatibility, or non-obvious context.
          thresholds: { clear: 0.1, violation: 0.9 }
```

Add an equivalent `tool: Edit` matcher to check edits. On Edit, Nudge evaluates
comments whose text or adjacent code changed in the resulting file. It does not
interpret a replacement fragment as a complete file. Ambiguous replacements,
missing source files, or invalid Rust syntax skip the file with a warning.
Consecutive comments are grouped; doc comments and comment-like strings are
excluded. A comment is judged with the code after it, the code before it when it
closes a block, or its enclosing block when that block has no other code.
Comments with no code in scope are not evaluated. Rust fences in Markdown are
supported with `target: { kind: MarkdownCodeBlock, language: rust }`.

Optional `content` (Write) or `new_content` (Edit) matchers act as deterministic
preconditions on each selected target. With semantic Edit rules these conditions
apply to the resulting file or code block, not just the replacement string.

Choose `action: warn` for warning-level findings or `action: block` for
error-level findings that prevent the hook operation. Values at or below `clear`
pass; values at or above `violation` trigger the chosen action. Values between
them are uncertain and reported as warnings, even for `action: block`.

`thresholds.violation` is the probability that the violation statement is true,
not a separate confidence score. For example, `violation: 0.95` triggers at 95%
or higher. The thresholds must satisfy `0 <= clear < violation <= 1`. Choose
thresholds for each rule based on your code and tolerance for false positives.
Semantic judgments are probabilistic; selecting `block` does not make them facts.

Semantic checks are best effort. The client pins `jev-1.13.0`, batches
independent judgments, and sends up to eight batches concurrently. It retries
rate limits (429), server errors including overload (5xx), and connection
failures up to three times with jittered exponential backoff (about 200, 400,
and 800 ms), never past the deadline. It does not retry other failures or follow
HTTP redirects. Hooks have a one-second semantic deadline; `nudge check` has 30
seconds for the whole scan.

When a check cannot run, Nudge reports a skipped-check warning naming the file,
line, and rule it did not evaluate, and why: for example, missing credentials,
exhausted retries, timeout, oversized context, or a malformed answer. Failures
are isolated. A failed request skips only its own batch, and a malformed answer
skips only its own comment. Skipped checks never block a hook or fail CI; they
mean Nudge cannot vouch for that code, not that it is clean.

Source selection and Jev's network call are separate from deterministic checks;
existing block rules still take priority in hooks.

`nudge check` exits 1 for error-level semantic findings or deterministic
violations and 0 otherwise. Warnings, uncertain judgments, and skipped checks
are printed, with a count of skipped checks, but do not fail CI.

Validate configuration offline with `nudge validate`. For a sample evaluation:

```sh
nudge test --rule comments-explain-intent --tool Write \
  --file sample.rs --content-file sample.rs
```

Plain `nudge test --tool Edit` supplies a replacement fragment, so semantic
evaluation reports missing full-file context; use a Write sample or an actual
Edit hook to test the judgment.

## Login and credential storage

1. Create an API key at <https://console.typesafe.ai/keys>.
2. Run `nudge login typesafe.ai`.
3. Paste the key into the hidden prompt.

The command verifies the key with a small synthetic Jev request before saving it.
A failed verification leaves any saved key unchanged. For automation, pipe the
key from your secret store into `nudge login typesafe.ai --stdin`; never put it
in command-line arguments or repository files.

Nudge prints the saved path. It uses `credentials.json` in the same user config
directory as global `rules.yaml`:

- macOS: `~/Library/Application Support/com.attunehq.nudge/credentials.json`
- Linux: `$XDG_CONFIG_HOME/nudge/credentials.json`, or `~/.config/nudge/credentials.json`
- Windows: `%APPDATA%\attunehq\nudge\config\credentials.json`

The file stores the key as plaintext, with owner-only permissions on Unix. Each
hook process reads it when needed, so saved credentials work without restarting
the agent. A non-empty `TYPESAFE_API_KEY` overrides the saved credential; use this
for CI secrets or a temporary account override. An agent using an environment
override must inherit it from its launching process.

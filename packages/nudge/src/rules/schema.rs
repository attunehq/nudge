//! Schema types for user-defined rules.

use monostate::MustBe;
use serde::{Deserialize, Deserializer, Serialize, de};

use crate::{
    fmap_match,
    learn::LearnConfig,
    semantic::SemanticConfig,
    snippet::{Annotation, Match, Span},
    template,
};

pub use content::{ContentMatcher, RegexMatcher};
pub use file_variables::{FileVariable, FileVariables};
pub use path::GlobMatcher;
pub use project_state::ProjectStateMatcher;
pub use syntax::{Language, QueryCompileError, ResolvedQuery, TreeSitterQuery};
pub use target::{FileContentTarget, evaluate_all_matched};
pub use url::UrlMatcher;

mod content;
mod file_variables;
mod path;
mod project_state;
mod syntax;
mod target;
mod url;

/// A rule configuration file.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleConfig {
    /// The version of the rule configuration file.
    pub version: MustBe!(1),

    /// The rules defined in this file.
    #[serde(default)]
    pub rules: Vec<Rule>,

    /// Learned-note retrieval configuration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub learn: Option<LearnConfig>,
}

/// A single rule definition.
#[derive(Debug, Clone, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    /// Unique identifier for this rule.
    pub name: String,

    /// Human-readable description of the rule.
    pub description: Option<String>,

    /// The message to provide to the agent when the rule matches.
    ///
    /// This message is displayed to the agent in context with the matched hook
    /// context. For example, if the rule matches on specific content in the
    /// code edited by a `PreToolUse` hook, the message is displayed to the
    /// agent in context with the code that was edited.
    ///
    /// If multiple hook events match, this message is displayed to the agent
    /// for every matching hook event, still in context of the matching content.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,

    /// What to do when this rule matches.
    #[serde(default)]
    pub action: RuleAction,

    /// The criteria under which this rule matches.
    ///
    /// Every incoming hook event from the agent is evaluated against this list
    /// in the order in which they are defined; if any rule matches then the
    /// overall rule is considered to match.
    #[serde(deserialize_with = "deserialize_non_empty_vec")]
    pub on: Vec<Hook>,
}

#[derive(Deserialize)]
#[serde(remote = "Rule", deny_unknown_fields)]
struct RuleDef {
    name: String,
    description: Option<String>,
    message: Option<String>,
    #[serde(default)]
    action: RuleAction,
    #[serde(deserialize_with = "deserialize_non_empty_vec")]
    on: Vec<Hook>,
}

impl<'de> Deserialize<'de> for Rule {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let rule = RuleDef::deserialize(deserializer)?;
        for hook in &rule.on {
            let fileless = match hook {
                Hook::PreToolUse(PreToolUseMatcher::Bash(m)) => m.command.as_slice(),
                Hook::UserPromptSubmit(m) => m.prompt.as_slice(),
                _ => &[],
            };
            if fileless.iter().any(ContentMatcher::uses_file_variables) {
                return Err(de::Error::custom(
                    "file variables such as `{{ $module }}` apply only to Write and Edit matchers",
                ));
            }
            let (content, semantic, target) = match hook {
                Hook::PreToolUse(PreToolUseMatcher::Write(m)) => {
                    (&m.content, &m.semantic, &m.target)
                }
                Hook::PreToolUse(PreToolUseMatcher::Edit(m)) => {
                    (&m.new_content, &m.semantic, &m.target)
                }
                _ if rule.action == RuleAction::Warn => {
                    return Err(de::Error::custom(
                        "warn currently requires a semantic Write/Edit matcher",
                    ));
                }
                _ => continue,
            };
            if content.is_empty() && semantic.is_none() {
                return Err(de::Error::custom(
                    "file matcher requires content or semantic",
                ));
            }
            if let Some(semantic) = semantic {
                if rule.action == RuleAction::Substitute {
                    return Err(de::Error::custom(
                        "semantic rules require action: warn or action: block",
                    ));
                }
                semantic.validate().map_err(de::Error::custom)?;
                if let FileContentTarget::MarkdownCodeBlock { language } = target
                    && *language != Language::Rust
                {
                    return Err(de::Error::custom(
                        "Comments selection currently supports only Rust targets",
                    ));
                }
                if rule.message.as_ref().is_none_or(|m| m.trim().is_empty()) {
                    return Err(de::Error::custom(
                        "semantic rules require an actionable message",
                    ));
                }
            } else if rule.action == RuleAction::Warn {
                return Err(de::Error::custom(
                    "warn currently requires a semantic matcher",
                ));
            }
        }
        Ok(rule)
    }
}

fn deserialize_non_empty_vec<'de, D, T>(deserializer: D) -> Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    let values = Vec::<T>::deserialize(deserializer)?;
    if values.is_empty() {
        return Err(de::Error::invalid_length(0, &"at least one matcher"));
    }

    Ok(values)
}

impl Rule {
    /// Convenience method to filter hooks to `PreToolUse::Write`.
    pub fn hooks_pretooluse_write(&self) -> impl Iterator<Item = &PreToolUseWriteMatcher> {
        self.on
            .iter()
            .filter_map(fmap_match!(Hook::PreToolUse))
            .filter_map(fmap_match!(PreToolUseMatcher::Write))
    }

    /// Convenience method to filter hooks to `PreToolUse::Edit`.
    pub fn hooks_pretooluse_edit(&self) -> impl Iterator<Item = &PreToolUseEditMatcher> {
        self.on
            .iter()
            .filter_map(fmap_match!(Hook::PreToolUse))
            .filter_map(fmap_match!(PreToolUseMatcher::Edit))
    }

    /// Convenience method to filter hooks to `PreToolUse::WebFetch`.
    pub fn hooks_pretooluse_webfetch(&self) -> impl Iterator<Item = &PreToolUseWebFetchMatcher> {
        self.on
            .iter()
            .filter_map(fmap_match!(Hook::PreToolUse))
            .filter_map(fmap_match!(PreToolUseMatcher::WebFetch))
    }

    /// Convenience method to filter hooks to `PreToolUse::Bash`.
    pub fn hooks_pretooluse_bash(&self) -> impl Iterator<Item = &PreToolUseBashMatcher> {
        self.on
            .iter()
            .filter_map(fmap_match!(Hook::PreToolUse))
            .filter_map(fmap_match!(PreToolUseMatcher::Bash))
    }

    /// Convenience method to filter hooks to `UserPromptSubmit`.
    pub fn hooks_userpromptsubmit(&self) -> impl Iterator<Item = &UserPromptSubmitMatcher> {
        self.on
            .iter()
            .filter_map(fmap_match!(Hook::UserPromptSubmit))
    }

    /// Annotate matching spans with the message from the rule.
    pub fn annotate_spans(
        &self,
        spans: impl IntoIterator<Item = impl Into<Span>>,
    ) -> impl Iterator<Item = Annotation> {
        spans.into_iter().map(|span| {
            Annotation::builder()
                .span(span)
                .label(self.message())
                .build()
        })
    }

    /// Annotate matches with interpolated messages.
    ///
    /// Each match's captures are used to interpolate the rule's message.
    /// If the match contains a `suggestion` key in its captures, that
    /// can be referenced in the message as `{{ $suggestion }}`.
    pub fn annotate_matches(
        &self,
        matches: impl IntoIterator<Item = Match>,
    ) -> impl Iterator<Item = Annotation> {
        matches.into_iter().map(|m| {
            let label = template::interpolate(self.message(), &m.captures);
            Annotation::builder().span(m.span).label(label).build()
        })
    }

    /// Message text for blocking annotations.
    pub fn message(&self) -> &str {
        self.message
            .as_deref()
            .unwrap_or("Rule matched. Fix this issue and retry.")
    }
}

/// Rule action when a match is found.
#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleAction {
    /// Block the operation and show the rule message.
    #[default]
    Block,

    /// Rewrite matching Bash commands and let the operation proceed.
    Substitute,

    /// Report a semantic finding without blocking the operation.
    Warn,
}

impl From<&Rule> for Rule {
    fn from(value: &Rule) -> Self {
        value.clone()
    }
}

/// Matches hook events, strongly typed for each kind of hook.
///
/// # Deserialization
///
/// We have multiple types coming out of the same object in this type.
///
/// In the below example, the `on` field is a list of [`Hook`] values, and we
/// want to parse the `Hook` enum with the `hook` field. But we _also_ want to
/// parse the inner `tool` field as [`PreToolUseMatcher`] or
/// [`UserPromptSubmitMatcher`], both of which then parse other fields in the
/// object differently (such as `content`, `new_content`, `prompt`, etc).
///
/// ```yaml
/// version: 1
///
/// rules:
/// # Catch `use` statements inside function bodies.
/// # Pattern: lines starting with horizontal whitespace (not newlines) followed by `use `
/// - name: no-inline-imports
///   description: Move imports to the top of the file
///   message: Move this `use` statement to the top of the file with other imports, then retry.
///   on:
///     - hook: PreToolUse
///       tool: Write
///       file: "**/*.rs"
///       content:
///         - kind: Regex
///           pattern: "(?m)^[ \t]+use "
///     - hook: PreToolUse
///       tool: Edit
///       file: "**/*.rs"
///       new_content:
///         - kind: Regex
///           pattern: "(?m)^[ \t]+use "
/// ```
///
/// We have three options to handle this:
/// - Change the shape of the config file (less ergonomic)
/// - Use a custom deserializer (more complex)
/// - Use `monostate` in combination with fields that are unused in the struct,
///   so that instead of trying to parse as a tagged union serde just tries all
///   options until one works.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(untagged)]
pub enum Hook {
    /// Matches the PreToolUse hook.
    ///
    /// If this rule matches during a `PreToolUse` hook, the message is
    /// displayed to the agent in context with the code that was edited and the
    /// action is blocked. The agent is instructed to retry the operation after
    /// fixing the issues raised by the rule.
    PreToolUse(PreToolUseMatcher),

    /// Matches the UserPromptSubmit hook.
    ///
    /// If this rule matches during a `UserPromptSubmit` hook, the message is
    /// displayed to the agent after the user's prompt; the intention is to
    /// allow rules to provide additional guidance to the agent in specific
    /// scenarios.
    UserPromptSubmit(UserPromptSubmitMatcher),
}

/// Matches the PreToolUse hook.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(untagged)]
pub enum PreToolUseMatcher {
    /// Matches the Write tool.
    Write(PreToolUseWriteMatcher),

    /// Matches the Edit tool.
    Edit(PreToolUseEditMatcher),

    /// Matches the WebFetch tool.
    WebFetch(PreToolUseWebFetchMatcher),

    /// Matches the Bash tool.
    Bash(PreToolUseBashMatcher),
}

/// Matches the Write tool.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PreToolUseWriteMatcher {
    // Monostate fields to parse the overall object.
    hook: MustBe!("PreToolUse"),
    tool: MustBe!("Write"),

    /// Glob pattern or ordered include and exclusion patterns for files to
    /// match.
    ///
    /// When the path of the file being written to by the agent matches this
    /// pattern, the rule is triggered.
    #[serde(default)]
    pub file: GlobMatcher,

    /// The part of the file content to evaluate.
    #[serde(default)]
    pub target: FileContentTarget,

    /// Regex patterns for content to match.
    ///
    /// When the content being written by the agent matches all of these
    /// patterns, the rule is triggered.
    #[serde(default)]
    pub content: Vec<ContentMatcher>,

    /// Opt-in Jev evaluation after deterministic content preconditions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub semantic: Option<SemanticConfig>,
}

/// Matches the Edit tool.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PreToolUseEditMatcher {
    // Monostate fields to parse the overall object.
    hook: MustBe!("PreToolUse"),
    tool: MustBe!("Edit"),

    /// Glob pattern or ordered include and exclusion patterns for files to
    /// match.
    ///
    /// When the path of the file being edited by the agent matches this
    /// pattern, the rule is triggered.
    #[serde(default)]
    pub file: GlobMatcher,

    /// The part of the edited content to evaluate.
    #[serde(default)]
    pub target: FileContentTarget,

    /// Regex patterns for new content to match.
    ///
    /// When the new content being written by the agent matches all of these
    /// patterns, the rule is triggered.
    #[serde(default)]
    pub new_content: Vec<ContentMatcher>,

    /// Opt-in Jev evaluation of the proposed resulting file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub semantic: Option<SemanticConfig>,
}

/// Matches the WebFetch tool.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PreToolUseWebFetchMatcher {
    // Monostate fields to parse the overall object.
    hook: MustBe!("PreToolUse"),
    tool: MustBe!("WebFetch"),

    /// URL patterns to match.
    ///
    /// When the URL being fetched by the agent matches all of these
    /// patterns, the rule is triggered.
    #[serde(deserialize_with = "deserialize_non_empty_vec")]
    pub url: Vec<UrlMatcher>,
}

/// Matches the Bash tool.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PreToolUseBashMatcher {
    // Monostate fields to parse the overall object.
    hook: MustBe!("PreToolUse"),
    tool: MustBe!("Bash"),

    /// Command patterns to match.
    ///
    /// When the command being executed by the agent matches all of these
    /// patterns, the rule is triggered.
    #[serde(deserialize_with = "deserialize_non_empty_vec")]
    pub command: Vec<ContentMatcher>,

    /// Project state matchers.
    ///
    /// When all project state matchers match, the rule proceeds to evaluate
    /// the command matchers. If any project state matcher does not match,
    /// the rule does not fire.
    #[serde(default)]
    pub project_state: Vec<ProjectStateMatcher>,
}

/// Matches the UserPromptSubmit hook.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct UserPromptSubmitMatcher {
    // Monostate field to parse the overall object.
    hook: MustBe!("UserPromptSubmit"),

    /// Regex patterns for user prompt to match.
    ///
    /// When the user's prompt submitted to the agent matches all of these
    /// patterns, the rule is triggered.
    #[serde(deserialize_with = "deserialize_non_empty_vec")]
    pub prompt: Vec<ContentMatcher>,
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq as pretty_assert_eq;

    use super::*;

    #[test]
    fn test_bash_matcher_deserialize() {
        let yaml = r#"
            hook: PreToolUse
            tool: Bash
            command:
              - kind: Regex
                pattern: "git\\s+push"
        "#;
        let matcher =
            yaml_serde::from_str::<PreToolUseBashMatcher>(yaml).expect("valid bash matcher yaml");
        pretty_assert_eq!(matcher.command.len(), 1);
        assert!(matcher.project_state.is_empty());
    }

    #[test]
    fn test_bash_matcher_with_project_state_deserialize() {
        let yaml = r#"
            hook: PreToolUse
            tool: Bash
            command:
              - kind: Regex
                pattern: "git\\s+push"
            project_state:
              - kind: Git
                branch:
                  - kind: Regex
                    pattern: "^main$"
        "#;
        let matcher =
            yaml_serde::from_str::<PreToolUseBashMatcher>(yaml).expect("valid bash matcher yaml");
        pretty_assert_eq!(matcher.command.len(), 1);
        pretty_assert_eq!(matcher.project_state.len(), 1);
    }

    #[test]
    fn rule_config_rejects_unknown_top_level_fields() {
        let yaml = r#"
            version: 1
            rules: []
            workflows: []
        "#;

        let result = yaml_serde::from_str::<RuleConfig>(yaml);

        assert!(result.is_err(), "unknown top-level fields must fail");
    }

    #[test]
    fn rule_config_accepts_learn_only_config() {
        let yaml = r#"
            version: 1
            learn:
              embeddings:
                enabled: true
                model: BAAI/bge-small-en-v1.5
        "#;

        let config = yaml_serde::from_str::<RuleConfig>(yaml).expect("valid learn config");

        assert!(config.rules.is_empty());
        pretty_assert_eq!(
            config.learn.expect("learn config").embeddings.model,
            "BAAI/bge-small-en-v1.5"
        );
    }

    #[test]
    fn rule_rejects_unknown_fields() {
        let yaml = r#"
            version: 1
            rules:
              - name: test
                message: test
                typo: true
                on:
                  - hook: UserPromptSubmit
                    prompt:
                      - kind: Regex
                        pattern: test
        "#;

        let result = yaml_serde::from_str::<RuleConfig>(yaml);

        assert!(result.is_err(), "unknown rule fields must fail");
    }

    #[test]
    fn matcher_rejects_unknown_fields() {
        let yaml = r#"
            version: 1
            rules:
              - name: test
                message: test
                on:
                  - hook: PreToolUse
                    tool: Write
                    file: "**/*.rs"
                    content:
                      - kind: Regex
                        pattern: test
                    typo: true
        "#;

        let result = yaml_serde::from_str::<RuleConfig>(yaml);

        assert!(result.is_err(), "unknown matcher fields must fail");
    }

    #[test]
    fn content_matcher_rejects_unknown_fields() {
        let yaml = r#"
            kind: Regex
            pattern: test
            typo: true
        "#;

        let result = yaml_serde::from_str::<ContentMatcher>(yaml);

        assert!(result.is_err(), "unknown content matcher fields must fail");
    }

    #[test]
    fn write_matcher_requires_content_matchers() {
        let yaml = r#"
            version: 1
            rules:
              - name: test
                message: test
                on:
                  - hook: PreToolUse
                    tool: Write
                    file: "**/*.rs"
                    content: []
        "#;

        let result = yaml_serde::from_str::<RuleConfig>(yaml);

        assert!(result.is_err(), "empty content matcher lists must fail");
    }

    #[test]
    fn bash_matcher_requires_command_matchers() {
        let yaml = r#"
            version: 1
            rules:
              - name: test
                message: test
                on:
                  - hook: PreToolUse
                    tool: Bash
                    command: []
        "#;

        let result = yaml_serde::from_str::<RuleConfig>(yaml);

        assert!(result.is_err(), "empty command matcher lists must fail");
    }

    #[test]
    fn rules_require_at_least_one_hook_matcher() {
        let yaml = r#"
            version: 1
            rules:
              - name: test
                message: test
                on: []
        "#;

        let result = yaml_serde::from_str::<RuleConfig>(yaml);

        assert!(result.is_err(), "rules without hook matchers must fail");
    }
}

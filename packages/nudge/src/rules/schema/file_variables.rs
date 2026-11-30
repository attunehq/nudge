//! Values derived from the path of the file a rule evaluates.
//!
//! `SyntaxTree` queries in Write and Edit rules can reference these as
//! `{{ $name }}`, so a query can compare code against where it lives. A query
//! that references a variable the file does not define does not match that
//! file.

use std::{fmt, path::Path, sync::LazyLock};

use regex::Regex;

/// Matches `{{ $name }}` references in a query template.
static REFERENCE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\{\{\s*\$([A-Za-z_][A-Za-z0-9_]*)\s*\}\}").expect("valid reference regex")
});

/// A variable derived from the evaluated file's path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FileVariable {
    /// The Rust module the file defines, such as `disk_cache`.
    Module,
    /// The module name in PascalCase, such as `DiskCache`.
    ModulePascal,
}

impl FileVariable {
    const ALL: [FileVariable; 2] = [FileVariable::Module, FileVariable::ModulePascal];

    /// The name used in `{{ $name }}` references.
    pub fn name(self) -> &'static str {
        match self {
            FileVariable::Module => "module",
            FileVariable::ModulePascal => "module_pascal",
        }
    }

    fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|variable| variable.name() == name)
    }
}

impl fmt::Display for FileVariable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// The file variables defined for one file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileVariables {
    module: Option<String>,
}

impl FileVariables {
    /// Derive the variables for the file at `path`.
    pub fn from_path(path: impl AsRef<Path>) -> Self {
        Self {
            module: rust_module(path.as_ref()),
        }
    }

    /// The value of `variable` for this file, if the file defines it.
    pub fn get(&self, variable: FileVariable) -> Option<String> {
        let module = self.module.as_deref()?;
        Some(match variable {
            FileVariable::Module => module.to_string(),
            FileVariable::ModulePascal => pascal_case(module),
        })
    }
}

/// A query source split around its `{{ $name }}` references.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Template {
    /// Literal text and references in source order.
    parts: Vec<TemplatePart>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum TemplatePart {
    Literal(String),
    Variable(FileVariable),
}

impl Template {
    /// Parse `source`, returning `None` when it references no file variables.
    pub(super) fn parse(source: &str) -> Result<Option<Self>, UnknownFileVariable> {
        let mut parts = Vec::new();
        let mut last = 0;
        for reference in REFERENCE.captures_iter(source) {
            let whole = reference.get(0).expect("capture 0 is the whole match");
            let name = &reference[1];
            let variable = FileVariable::from_name(name)
                .ok_or_else(|| UnknownFileVariable(name.to_string()))?;
            parts.push(TemplatePart::Literal(
                source[last..whole.start()].to_string(),
            ));
            parts.push(TemplatePart::Variable(variable));
            last = whole.end();
        }

        if parts.is_empty() {
            return Ok(None);
        }
        parts.push(TemplatePart::Literal(source[last..].to_string()));
        Ok(Some(Self { parts }))
    }

    /// Fill every reference with `value`, used to validate the query at load
    /// time before any file is known.
    pub(super) fn render_placeholder(&self, value: &str) -> String {
        self.render_with(|_| Some(value.to_string()))
            .expect("placeholder defines every variable")
    }

    /// Fill every reference from `variables`, or `None` when the file does not
    /// define one of them.
    ///
    /// Values are regex-escaped so they match literally inside `#match?`, then
    /// escaped for a tree-sitter string literal.
    pub(super) fn render(&self, variables: &FileVariables) -> Option<String> {
        self.render_with(|variable| {
            variables
                .get(variable)
                .map(|value| escape_query_string(&regex::escape(&value)))
        })
    }

    fn render_with(&self, value: impl Fn(FileVariable) -> Option<String>) -> Option<String> {
        self.parts.iter().try_fold(String::new(), |mut out, part| {
            match part {
                TemplatePart::Literal(text) => out.push_str(text),
                TemplatePart::Variable(variable) => out.push_str(&value(*variable)?),
            }
            Some(out)
        })
    }
}

/// A `{{ $name }}` reference to a variable Nudge does not define.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownFileVariable(String);

impl fmt::Display for UnknownFileVariable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let known = FileVariable::ALL.map(FileVariable::name).join(", ");
        write!(
            f,
            "unknown file variable `{{{{ ${} }}}}` in query (known: {known})",
            self.0
        )
    }
}

/// The module a Rust source file defines, by Rust's file layout rules.
///
/// `storage.rs` and `storage/mod.rs` define `storage`. Crate roots (`lib.rs`,
/// `main.rs`) and files whose name is not an identifier define none.
fn rust_module(path: &Path) -> Option<String> {
    if path.extension()? != "rs" {
        return None;
    }
    let stem = path.file_stem()?.to_str()?;
    let module = match stem {
        "lib" | "main" => return None,
        "mod" => path.parent()?.file_name()?.to_str()?,
        _ => stem,
    };
    is_module_name(module).then(|| module.to_string())
}

fn is_module_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|first| first.is_alphabetic() || first == '_')
        && chars.all(|c| c.is_alphanumeric() || c == '_')
        && name.chars().any(char::is_alphanumeric)
}

/// Convert a snake_case module name to PascalCase: `disk_cache` to `DiskCache`.
fn pascal_case(module: &str) -> String {
    module
        .split('_')
        .flat_map(|word| {
            let mut chars = word.chars();
            chars
                .next()
                .into_iter()
                .flat_map(char::to_uppercase)
                .chain(chars)
        })
        .collect()
}

/// Escape text for a double-quoted tree-sitter query string.
fn escape_query_string(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"")
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq as pretty_assert_eq;
    use simple_test_case::test_case;

    use super::*;

    #[test_case("src/storage.rs", Some("storage"); "file module")]
    #[test_case("src/storage/mod.rs", Some("storage"); "mod.rs module")]
    #[test_case("/abs/src/disk_cache.rs", Some("disk_cache"); "absolute snake case")]
    #[test_case("src/lib.rs", None; "library crate root")]
    #[test_case("src/main.rs", None; "binary crate root")]
    #[test_case("mod.rs", None; "mod.rs without a directory")]
    #[test_case("src/storage.py", None; "not rust")]
    #[test_case("src/storage", None; "no extension")]
    #[test_case("src/foo-bar.rs", None; "stem is not an identifier")]
    #[test_case("src/foo.test.rs", None; "stem has a dot")]
    #[test_case("src/2fa.rs", None; "stem starts with a digit")]
    #[test_case("src/__.rs", None; "only underscores")]
    #[test_case("src/foo-bar/mod.rs", None; "directory is not an identifier")]
    #[test]
    fn test_rust_module(path: &str, expected: Option<&str>) {
        pretty_assert_eq!(
            FileVariables::from_path(path).get(FileVariable::Module),
            expected.map(String::from)
        );
    }

    #[test_case("storage", "Storage"; "single word")]
    #[test_case("disk_cache", "DiskCache"; "snake case")]
    #[test_case("v2_api", "V2Api"; "digits")]
    #[test_case("_private", "Private"; "leading underscore")]
    #[test_case("a__b", "AB"; "double underscore")]
    #[test]
    fn test_pascal_case(module: &str, expected: &str) {
        pretty_assert_eq!(pascal_case(module), expected);
    }

    #[test]
    fn test_template_without_references_is_none() {
        pretty_assert_eq!(Template::parse("(struct_item)"), Ok(None));
    }

    #[test]
    fn test_template_renders_variables() {
        let template = Template::parse(r#"(#match? @n "^{{ $module_pascal }}|{{$module}}$")"#)
            .expect("known variables")
            .expect("references variables");
        let variables = FileVariables::from_path("src/disk_cache/mod.rs");

        pretty_assert_eq!(
            template.render(&variables),
            Some(String::from(r#"(#match? @n "^DiskCache|disk_cache$")"#))
        );
        pretty_assert_eq!(template.render_placeholder("x"), r#"(#match? @n "^x|x$")"#);
    }

    #[test]
    fn test_template_render_is_none_without_module() {
        let template = Template::parse("{{ $module }}")
            .expect("known variable")
            .expect("references a variable");

        pretty_assert_eq!(
            template.render(&FileVariables::from_path("src/lib.rs")),
            None
        );
    }

    #[test]
    fn test_template_rejects_unknown_variable() {
        let error = Template::parse("{{ $crate }}").expect_err("unknown variable");

        pretty_assert_eq!(
            error.to_string(),
            "unknown file variable `{{ $crate }}` in query (known: module, module_pascal)"
        );
    }

    #[test]
    fn test_values_are_escaped_for_regex_and_query_strings() {
        pretty_assert_eq!(
            escape_query_string(&regex::escape(r#"a.b"c\d"#)),
            r#"a\\.b\"c\\\\d"#
        );
    }
}

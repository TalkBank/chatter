//! `spec/known-failures.toml`: examples a parser does not yet satisfy.
//!
//! One owner for the file's meaning. The example harness reads it to count a
//! listed failure instead of reporting it, and the error-code demonstration
//! gate reads it so that a claim Tree-sitter does not yet satisfy is never
//! counted as evidence that its code fires.
//!
//! An entry names its parser with a closed vocabulary (`tree-sitter` or
//! `re2c`), deserialized straight into [`ListedParser`], so a misspelled
//! parser is refused by the TOML reader rather than by a string match.

use std::collections::HashMap;
use std::fmt;

use talkbank_model::ParserKind;

use super::ExampleName;

/// The file's path relative to the repository root.
pub const KNOWN_FAILURES: &str = "spec/known-failures.toml";

/// A parser as the known-failures file spells it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
enum ListedParser {
    #[serde(rename = "tree-sitter")]
    TreeSitter,
    #[serde(rename = "re2c")]
    Re2c,
}

impl From<ListedParser> for ParserKind {
    fn from(listed: ListedParser) -> Self {
        match listed {
            ListedParser::TreeSitter => Self::TreeSitter,
            ListedParser::Re2c => Self::Re2c,
        }
    }
}

/// How the file spells `parser`: the inverse of [`ListedParser`]'s reading,
/// for messages that tell a person what to write.
#[must_use]
pub const fn spelling(parser: ParserKind) -> &'static str {
    match parser {
        ParserKind::TreeSitter => "tree-sitter",
        ParserKind::Re2c => "re2c",
    }
}

/// Text an entry must actually say: a reason or an owner. Blank text is
/// refused when the file is read, so no reader re-checks it. The CHECK
/// divergence file's reasons are read as the same type.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(try_from = "String")]
pub struct Statement(String);

impl TryFrom<String> for Statement {
    type Error = &'static str;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        match text.trim().is_empty() {
            true => Err(
                "an entry needs its reason (and, where asked, its owner); blank text records nothing",
            ),
            false => Ok(Self(text)),
        }
    }
}

impl fmt::Display for Statement {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// One entry as written.
#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    example: ExampleName,
    parser: ListedParser,
    reason: Statement,
    owner: Statement,
}

/// The whole file as written.
#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default)]
    failure: Vec<Entry>,
}

/// Why a listed example fails, and who fixes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownFailure {
    /// Why it fails and what fixing it needs.
    pub reason: Statement,
    /// Who is responsible for fixing it.
    pub owner: Statement,
}

/// The admitted file: every entry has a reason and an owner (by
/// [`Statement`]), and no example and parser are listed twice.
#[derive(Debug, Clone, Default)]
pub struct KnownFailures {
    entries: HashMap<(ExampleName, ParserKind), KnownFailure>,
}

impl KnownFailures {
    /// Admit the file's text; `label` names it in errors.
    ///
    /// # Errors
    ///
    /// When the text is not the file's format (a blank reason or owner
    /// included), or an example and parser are listed twice.
    pub fn parse(label: &str, text: &str) -> Result<Self, String> {
        let file: File = toml::from_str(text).map_err(|error| format!("{label}: {error}"))?;
        let mut entries = HashMap::new();
        for entry in file.failure {
            let key = (entry.example, ParserKind::from(entry.parser));
            let failure = KnownFailure {
                reason: entry.reason,
                owner: entry.owner,
            };
            if entries.insert(key, failure).is_some() {
                return Err(format!("{label}: an example and parser are listed twice"));
            }
        }
        Ok(Self { entries })
    }

    /// Whether `example` is listed for `parser`.
    #[must_use]
    pub fn lists(&self, example: &ExampleName, parser: ParserKind) -> bool {
        self.entries.contains_key(&(example.clone(), parser))
    }

    /// Every entry, keyed by example and parser, for a caller that must
    /// account for each one.
    #[must_use]
    pub fn into_entries(self) -> HashMap<(ExampleName, ParserKind), KnownFailure> {
        self.entries
    }
}

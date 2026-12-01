//! The vocabulary of the CHAT specification, shared by BOTH cargo
//! workspaces.
//!
//! # Why this is a crate and not a module
//!
//! The code registry (`spec/codes/error-codes.toml`) is read from two cargo
//! workspaces. The spec workspace generates the `ErrorCode` enum and the
//! published documentation from it; the main workspace's test crates need
//! the same closed sets (a code's [`Status`], its [`rule_profile::RuleProfile`])
//! to run each rule's examples, and cannot depend on the generators, which
//! pull comrak, tera, clap and tree-sitter.
//!
//! So each side had its own copy of the vocabulary, and they diverged in the
//! way copies always do: `talkbank-parser-tests` carried a `SpecStatus` with a
//! FIFTH variant, `Undeclared`, documented as "the majority" on the strength of
//! a stale count, while the spec-side loader refused the case it described.
//! One reader treated the case as normal, the other as fatal, and the variant
//! was unreachable.
//!
//! This crate is the one owner. It is deliberately dependency-light, because
//! the main workspace compiles it as part of its test graph.

// A dangling rustdoc link is a doc naming an API that does not exist, which is
// the cheapest possible form of the rot this crate exists to prevent. Phase 1b
// shipped two of them within one commit: a link to a module the same commit
// deleted, and one to a method that never existed. Denied rather than warned,
// so deleting a symbol breaks the build instead of rotting a reference.
#![deny(rustdoc::broken_intra_doc_links)]

use std::fmt;
use std::str::FromStr;

use serde::Deserialize;

pub mod check_assessment;
pub mod claim_table;
#[cfg(feature = "model-runtime")]
pub mod claims;
pub mod registry;
pub mod rule_profile;

/// Raised when a metadata value fails the rule its type states.
#[derive(Debug, thiserror::Error)]
#[error("unknown {field} value {value:?}")]
pub struct UnknownMetadataValue {
    field: &'static str,
    value: String,
}

impl UnknownMetadataValue {
    /// Name the field that was wrong and the value it was given.
    ///
    /// `pub(crate)` and constructor-only: the fields stay private so the
    /// rendered message cannot be assembled from parts by a caller who then
    /// spells the field name differently from the type that owns the rule.
    pub(crate) fn new(field: &'static str, value: &str) -> Self {
        Self {
            field,
            value: value.to_owned(),
        }
    }
}

/// Implementation status of an error CODE: whether the validator actually
/// checks its rule. The runner asserts `Implemented` examples fire and skips
/// the rest.
///
/// A property of the code, declared in [`crate::registry`], NOT of any spec
/// file describing it. It was per-file until R1, so eleven codes carried two
/// or three copies with a generator checking they agreed.
/// # There is deliberately no `Default`
///
/// There was one, `#[default] Implemented`, and removing it is the point of
/// this note. `error.rs` had already made the `**Status**` bullet REQUIRED,
/// naming the file that lacks it, on the reasoning that 104 of 238 specs once
/// declared nothing and had an answer invented for them. When the vocabulary
/// moved here, that `Default` came with it and `error_corpus.rs` kept reaching
/// for it -- so the invented answer had been promoted from one parser's habit
/// into a property of the FORMAT, which is where it would have looked
/// authoritative.
///
/// A `Default` whose wrong value is invisible is banned by name in this
/// project. Since R1 there is no `**Status**` bullet and no `status` key in a
/// spec file at all: the value is declared once per CODE in
/// `spec/codes/error-codes.toml`, which is required by the same schema that
/// reads it, so there is one place for it to be missing from and one error
/// naming it.
/// # Deserialized THROUGH [`FromStr`], not by a `rename_all` derive
///
/// A `rename_all = "snake_case"` derive spells the four names a second time,
/// in serde's generated code, where nothing holds them to [`Self::as_str`] or
/// to `from_str`. Phase 1b left this on the derive while giving the level type
/// (since retired with the old page format) and `ErrorKind` the `try_from`
/// route for exactly that reason, which also
/// orphaned this `FromStr` impl: it had no callers at all between the deletion
/// of the bullet field types and this note. One table, one route, and the four
/// vocabulary types now read the same way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub enum Status {
    /// Rule implemented; a claim on some example must name the code, and the
    /// example harness holds every claim.
    Implemented,
    /// Rule not implemented yet; no claim may name the code.
    NotImplemented,
    /// Code superseded by another rule. Its registry entry and documentation
    /// page stay, so an old diagnostic's number still explains itself, but
    /// it has no `ErrorCode` variant (see `RuntimeCode`) and no claim may
    /// name it. A number that must never be reused, and has nothing left to
    /// document, is a `[[retired]]` entry instead.
    Deprecated,
    /// Rule IS implemented, but no CHAT input can trigger it, so it cannot
    /// have an example and the demonstration gate must not demand one.
    ///
    /// This exists because the honest alternatives were both wrong. Leaving
    /// such a code `Implemented` with no example would fail the
    /// demonstration gate for a rule that is right; marking it
    /// `NotImplemented` would state something false about a rule that fires.
    /// A code in this state owes a NAMED out-of-corpus regression test,
    /// since no example file can carry one; its rule page may have an empty
    /// claim table.
    ///
    /// First user: E768, whose value cannot appear in a `.cha` file because
    /// both parsers end an `@Media` filename at the comma.
    UnreachableFromChat,
}

impl Status {
    /// The spelling a spec file uses, which is also what `Display` renders.
    ///
    /// ONE table. `FromStr` reads it and `Display` writes it, so the parser and
    /// the reports cannot disagree about what a status is called, and a renamed
    /// variant changes both at once.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Implemented => "implemented",
            Self::NotImplemented => "not_implemented",
            Self::Deprecated => "deprecated",
            Self::UnreachableFromChat => "unreachable_from_chat",
        }
    }
}

impl std::fmt::Display for Status {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Status {
    type Err = UnknownMetadataValue;

    /// A plain match.
    ///
    /// This was briefly written as a `find` over a `Status::ALL` array, with a
    /// doc claiming it was "derived from `as_str` so the two cannot drift". That
    /// was false: `ALL` is a second hand-maintained list, of variants instead of
    /// strings, and nothing checks it for completeness. A fifth variant would
    /// break `as_str`'s match at compile time -- which is the guard that matters
    /// -- while `ALL` stayed `[Self; 4]`, so `from_str` would silently reject the
    /// new spelling and every spec declaring it would fail to load. The array
    /// reintroduced one level up exactly the drift it was said to prevent, and
    /// it made the two enums in this file parse two different ways for no
    /// reason a reader could find.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim() {
            "implemented" => Ok(Self::Implemented),
            "not_implemented" => Ok(Self::NotImplemented),
            "deprecated" => Ok(Self::Deprecated),
            "unreachable_from_chat" => Ok(Self::UnreachableFromChat),
            other => Err(UnknownMetadataValue {
                field: "Status",
                value: other.to_owned(),
            }),
        }
    }
}

impl TryFrom<String> for Status {
    type Error = UnknownMetadataValue;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        value.parse()
    }
}

/// A CHAT error/warning code as written in a spec: `E` or `W` followed by three
/// digits.
///
/// # Every route in, enumerated
///
/// [`FromStr`] is the only one that can produce a value. [`Self::parse`] is a
/// yes/no wrapper over it, and `Deserialize` is routed through `TryFrom<String>`
/// so a code read from the registry's TOML is held to the same rule as one
/// parsed from text. Without that last line the derive would have built one
/// from any string, which is a forgeable proof rather than a proof.
///
/// # Why this lives beside the closed vocabularies
///
/// It is not a closed set, so it is a validated newtype rather than an enum.
/// It is here for the same reason [`Status`] is: it is a value type
/// belonging to the specification, shared by both workspaces' readers.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Deserialize)]
#[serde(try_from = "String")]
pub struct SpecErrorCode {
    /// The letter, read once at admission. Declared first so the derived
    /// order is the text's order (`E` before `W`, then the digits).
    prefix: CodePrefix,
    /// The whole `E###`/`W###` text.
    text: String,
}

/// The letter of a token of the exact `E###` / `W###` shape, or `None`.
///
/// The single owner of the rule. [`SpecErrorCode::parse`] and [`FromStr`] both
/// ask it, so the yes/no path allocates nothing. That mattered when codes were
/// tokenized out of an `**Expected Error Codes**` LINE, where asking `FromStr`
/// and dropping its reason built an owned error for every prose word; codes
/// now arrive as a typed TOML array, so the saving is smaller and the split is
/// kept for the yes/no callers rather than for that.
fn exact_code_prefix(token: &str) -> Option<CodePrefix> {
    let bytes = token.as_bytes();
    let prefix = match bytes.first() {
        Some(b'E') => CodePrefix::Error,
        Some(b'W') => CodePrefix::Warning,
        Some(_) | None => return None,
    };
    (bytes.len() == 4 && bytes[1..].iter().all(u8::is_ascii_digit)).then_some(prefix)
}

/// The letter of an error code, which states its severity: `E` for an
/// error, `W` for a warning. Registry admission refuses a code whose letter
/// disagrees with its kind ([`registry::ErrorKind::prefix`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum CodePrefix {
    /// `E`: an invalidity or an internal failure.
    Error,
    /// `W`: an unmodeled construct, a style notice or a deprecation.
    Warning,
}

impl CodePrefix {
    /// The letter as written.
    #[must_use]
    pub const fn letter(self) -> char {
        match self {
            Self::Error => 'E',
            Self::Warning => 'W',
        }
    }
}

impl SpecErrorCode {
    /// The code's letter, read when the code was admitted.
    #[must_use]
    pub const fn prefix(&self) -> CodePrefix {
        self.prefix
    }

    /// Parse an `E###`/`W###` token; `None` if it is not well formed.
    ///
    /// A yes/no verdict on an arbitrary token, where [`FromStr`]'s error would
    /// be built and discarded. Its one caller today is a test fixture in the
    /// spec tools; a caller reading a spec FILE wants [`FromStr`], whose error
    /// says what was wrong and can be reported against the file.
    pub fn parse(token: &str) -> Option<Self> {
        let token = token.trim();
        exact_code_prefix(token).map(|prefix| Self {
            prefix,
            text: token.to_owned(),
        })
    }

    /// The underlying `E###`/`W###` text.
    pub fn as_str(&self) -> &str {
        &self.text
    }
}

impl FromStr for SpecErrorCode {
    type Err = UnknownMetadataValue;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::parse(value).ok_or_else(|| UnknownMetadataValue {
            field: "error code",
            value: value.trim().to_owned(),
        })
    }
}

impl TryFrom<String> for SpecErrorCode {
    type Error = UnknownMetadataValue;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        value.parse()
    }
}

impl fmt::Display for SpecErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

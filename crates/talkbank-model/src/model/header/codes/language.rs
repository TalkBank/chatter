//! `LanguageCode` model and validation helpers.
//!
//! This type is the canonical language token used across headers, utterance
//! language metadata, and word-level language-switch annotations.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Language_Codes>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Language_Switching>

use crate::validation::{Validate, ValidationContext};
use crate::{DiagnosticLocation, ErrorCode, ErrorContext, ParseError};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use smol_str::SmolStr;
use talkbank_derive::{SemanticEq, SpanShift};

/// ISO 639-3 language token used across header/main-tier language fields.
///
/// Three-letter language code following the ISO 639-3 standard. Used throughout
/// CHAT files to specify the language of utterances, participants, and transcripts.
///
/// ## Representation
///
/// A `SmolStr`: a three-letter code is stored inline, with no allocation,
/// no reference count and no global interner, and cloning copies it. A
/// registered code can be a compile-time constant
/// ([`language_code!`](crate::language_code)).
///
/// # CHAT Usage
///
/// **In headers:**
/// - `@Languages:` - Declares all languages used in the transcript
/// - `@Language of SPK:` - Specifies a participant's language
/// - `@ID` header field 1 - Primary language of transcript
///
/// **In main tiers:**
/// - `[- code]` - Language switching annotation for individual words
/// - `[+ code]` - Extended language annotation
///
/// # CHAT Format Examples
///
/// ```text
/// @Languages: eng, spa
/// @Language of CHI: eng
/// @ID: eng|corpus|CHI|...
/// *CHI: I want agua [- spa].
/// *MOT: say [+ eng] water.
/// ```
///
/// # Common Language Codes
///
/// - `eng` - English
/// - `spa` - Spanish
/// - `deu` - German (Deutsch)
/// - `fra` - French
/// - `zho` - Chinese
/// - `jpn` - Japanese
/// - `ita` - Italian
/// - `por` - Portuguese
/// - `rus` - Russian
/// - `ara` - Arabic
/// - `hin` - Hindi
/// - `kor` - Korean
///
/// # Validation
///
/// Parser acceptance is permissive; validation enforces:
/// - Three-letter lowercase format
/// - obvious placeholder rejection (`xyz`, `xxx`, `yyy`, `zzz`)
///
/// # References
///
/// - [CHAT Manual: Language Codes](https://talkbank.org/0info/manuals/CHAT.html#Language_Codes)
/// - [ISO 639-3 Standard](https://iso639-3.sil.org/)
/// - [Language Switching](https://talkbank.org/0info/manuals/CHAT.html#Language_Switching)
#[derive(
    Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq, Hash, SemanticEq, SpanShift,
)]
#[serde(transparent)]
pub struct LanguageCode(SmolStr);

/// Why constructing a [`LanguageCode`] failed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LanguageCodeError {
    /// The input string was empty.
    ///
    /// Missing source data must remain explicit in its owning recovery state.
    #[error("language code cannot be empty")]
    Empty,
}

/// A registered language code checked at compile time:
/// `language_code!("eng")`.
///
/// Expands to a `const` evaluation of
/// [`RegisteredLanguageCode::from_static`], so a code the shared rules refuse
/// (`"en"`, `"xxx"`, `"qzz"`) fails the build and nothing is checked at run
/// time.
///
/// ```
/// let english = talkbank_model::language_code!("eng");
/// assert_eq!(english.as_code().as_str(), "eng");
/// ```
///
/// ```compile_fail
/// let unregistered = talkbank_model::language_code!("qzz");
/// ```
#[macro_export]
macro_rules! language_code {
    ($code:literal) => {{
        // `expect` is evaluated only while compiling this constant: it is how
        // a refused literal becomes a compile error. A `match` with a panic
        // arm cannot be used here: it would need the `Option`'s destructor
        // at compile time (E0493).
        #[allow(
            clippy::expect_used,
            reason = "const evaluation: a refused literal fails to compile"
        )]
        const CODE: $crate::RegisteredLanguageCode =
            $crate::RegisteredLanguageCode::from_static($code)
                .expect(concat!("not a registered ISO 639-3 code: ", $code));
        CODE
    }};
}

/// A language token admitted by the shared CHAT language-code rules.
///
/// Unlike the recovery-capable [`LanguageCode`], this value proves the code's
/// shape, placeholder policy and registry membership. It has no deserializer;
/// imported data must pass the same admission before a rewrite promotes it.
///
/// ```compile_fail
/// let admitted: talkbank_model::RegisteredLanguageCode =
///     serde_json::from_str("\"qzz\"").unwrap();
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisteredLanguageCode(LanguageCode);

impl RegisteredLanguageCode {
    /// A registered code written in the program, or `None` when the shared
    /// rules refuse it. Call it through [`language_code!`](crate::language_code),
    /// which evaluates it while compiling, so a refused literal is a compile
    /// error and nothing can fail at run time.
    #[must_use]
    pub const fn from_static(code: &'static str) -> Option<Self> {
        match admit_spelling(code) {
            Ok(()) => Some(Self(LanguageCode(SmolStr::new_static(code)))),
            Err(_) => None,
        }
    }

    /// Borrow the admitted token.
    #[must_use]
    pub const fn as_code(&self) -> &LanguageCode {
        &self.0
    }

    /// Consume the evidence when inserting its token into the mutable model.
    #[must_use]
    pub fn into_code(self) -> LanguageCode {
        self.0
    }
}

impl TryFrom<LanguageCode> for RegisteredLanguageCode {
    type Error = Vec<ParseError>;

    fn try_from(code: LanguageCode) -> Result<Self, Self::Error> {
        let Err(issue) = RejectedLanguageCode::admit(&code) else {
            return Ok(Self(code));
        };
        let errors = crate::ErrorCollector::new();
        issue.report(DiagnosticLocation::Unlocated, &errors);
        Err(errors.into_vec())
    }
}

impl LanguageCode {
    /// Construct a language token.
    ///
    /// # Errors
    ///
    /// Returns [`LanguageCodeError::Empty`] if `value` is empty. Missing data
    /// must remain explicit in its owning recovery state, never become `und`.
    pub fn new(value: impl AsRef<str>) -> Result<Self, LanguageCodeError> {
        crate::model::NonEmptyStr::new(value.as_ref())
            .map(Self::from_non_empty)
            .map_err(|crate::model::EmptyText| LanguageCodeError::Empty)
    }

    /// Construct a language token from text already proven
    /// nonempty, so the empty case has nowhere to go. Shape and registry
    /// rules remain validation's (`report_code_issues`).
    #[must_use]
    pub fn from_non_empty(value: crate::model::NonEmptyStr<'_>) -> Self {
        Self(SmolStr::new(value.as_str()))
    }

    /// Whether the explicitly supplied code is ISO 639-3 `und` (undetermined).
    /// This says nothing about parser recovery or source-field presence.
    #[must_use]
    pub fn is_undetermined(&self) -> bool {
        self.0 == "und"
    }

    /// Borrow as `&str`.
    ///
    /// Prefer this accessor instead of depending on the internal
    /// representation in callers.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl crate::model::WriteChat for LanguageCode {
    /// Writes the raw code token with no additional normalization.
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        w.write_str(&self.0)
    }
}

impl std::fmt::Display for LanguageCode {
    /// Displays the language code text.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::ops::Deref for LanguageCode {
    type Target = str;

    /// Exposes the code as `&str` for generic string APIs.
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl AsRef<str> for LanguageCode {
    /// Borrows this code as `&str`.
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for LanguageCode {
    type Error = LanguageCodeError;

    /// Admits an owned string as a `LanguageCode`.
    ///
    /// A plain `From` is deliberately not implemented: construction can fail
    /// on empty input, and a silent `From` that panicked or silently
    /// substituted a placeholder would hide that failure from the caller.
    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl TryFrom<&str> for LanguageCode {
    type Error = LanguageCodeError;

    /// Admits a borrowed string as a `LanguageCode`.
    ///
    /// See [`TryFrom<String>`](#impl-TryFrom<String>-for-LanguageCode) for why
    /// this is fallible rather than a plain `From`.
    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl std::borrow::Borrow<str> for LanguageCode {
    /// Supports hashmap/set lookups keyed by `str`.
    fn borrow(&self) -> &str {
        self.as_str()
    }
}

impl Validate for LanguageCode {
    /// Enforce basic CHAT-facing language-code constraints, anchored where
    /// the parent narrowed the context (the header line, or unlocated).
    fn validate(&self, context: &ValidationContext, errors: &impl crate::ErrorSink) {
        self.report_code_issues(context.field_diagnostic_location(), errors);
    }
}

impl LanguageCode {
    /// Report every CHAT-facing constraint violation on this code:
    /// 3-lowercase-letter shape, no disallowed placeholders, and ISO 639-3
    /// registry membership. Context-free so BOTH validation layers share
    /// one rule: header validation (`Validate for LanguageCode`, covering
    /// `@Languages` / `@ID` / `@L1 of`) and word-level explicit-switch
    /// validation (`resolve_word_language`). The caller names the anchor:
    /// the header line, the word, or `Unlocated` when it has none.
    pub(crate) fn report_code_issues(
        &self,
        location: DiagnosticLocation,
        errors: &impl crate::ErrorSink,
    ) {
        if let Err(issue) = RejectedLanguageCode::admit(self) {
            issue.report(location, errors);
        }
    }
}

/// One spelling and registry observation used for both known-code admission
/// and validation. A refusal borrows the code that actually failed.
struct RejectedLanguageCode<'code> {
    code: &'code LanguageCode,
    issue: LanguageCodeIssue,
}

enum LanguageCodeIssue {
    Length,
    Alphabet,
    LengthAndAlphabet,
    Placeholder,
    Unknown,
}

/// The one statement of the shared rules: three lowercase ASCII letters, not
/// a placeholder, in the registry. A `const fn` so a code literal is judged
/// by the same rules at compile time as source text is at run time.
const fn admit_spelling(text: &str) -> Result<(), LanguageCodeIssue> {
    use LanguageCodeIssue as Issue;
    let bytes = text.as_bytes();
    let mut lowercase = true;
    let mut index = 0;
    while index < bytes.len() {
        lowercase &= bytes[index].is_ascii_lowercase();
        index += 1;
    }
    match (bytes, lowercase) {
        (&[first, second, third], true) => {
            let code = [first, second, third];
            if is_disallowed_placeholder_language_code(&code) {
                Err(Issue::Placeholder)
            } else if super::iso639::is_registered(code) {
                Ok(())
            } else {
                Err(Issue::Unknown)
            }
        }
        (&[_, _, _], false) => Err(Issue::Alphabet),
        (_, true) => Err(Issue::Length),
        (_, false) => Err(Issue::LengthAndAlphabet),
    }
}

impl<'code> RejectedLanguageCode<'code> {
    fn admit(code: &'code LanguageCode) -> Result<(), Self> {
        admit_spelling(code.as_str()).map_err(|issue| Self { code, issue })
    }

    fn report(self, location: DiagnosticLocation, errors: &impl crate::ErrorSink) {
        use LanguageCodeIssue as Issue;
        let Self { code, issue } = self;
        // Language codes should be 3 lowercase letters (ISO 639-3 format)
        if matches!(issue, Issue::Length | Issue::LengthAndAlphabet) {
            errors.report(
                ParseError::new(
                    ErrorCode::InvalidLanguageCode,
                    location,
                    ErrorContext::new(
                        code.as_str(),
                        crate::Span::new(0, code.0.len()),
                        "language_code",
                    ),
                    format!(
                        "Language code '{}' should be 3 characters (got {})",
                        code.0,
                        code.0.len()
                    ),
                )
                .with_suggestion("Use ISO 639-3 three-letter language codes (e.g., eng, spa, deu)"),
            );
        }

        // Check if all characters are lowercase letters
        if matches!(issue, Issue::Alphabet | Issue::LengthAndAlphabet) {
            errors.report(
                ParseError::new(
                    ErrorCode::InvalidLanguageCode,
                    location,
                    ErrorContext::new(
                        code.as_str(),
                        crate::Span::new(0, code.0.len()),
                        "language_code",
                    ),
                    format!(
                        "Language code '{}' should be lowercase letters only",
                        code.0
                    ),
                )
                .with_suggestion("Use lowercase ISO 639-3 codes (e.g., eng not ENG)"),
            );
        }

        if matches!(issue, Issue::Placeholder) {
            errors.report(
                ParseError::new(
                    ErrorCode::InvalidLanguageCode,
                    location,
                    ErrorContext::new(
                        code.as_str(),
                        crate::Span::new(0, code.0.len()),
                        "language_code",
                    ),
                    format!("Language code '{}' is a disallowed placeholder", code.0),
                )
                .with_suggestion(
                    "Use a valid ISO 639-3 code (e.g., eng, spa, deu) in @Languages and @ID",
                ),
            );
        }

        // Check ISO 639-3 membership for codes that pass format checks.
        if matches!(issue, Issue::Unknown) {
            errors.report(
                ParseError::new(
                    ErrorCode::InvalidLanguageCode,
                    location,
                    ErrorContext::new(
                        code.as_str(),
                        crate::Span::new(0, code.0.len()),
                        "language_code",
                    ),
                    format!(
                        "Language code '{}' is not in the ISO 639-3 registry",
                        code.0
                    ),
                )
                .with_suggestion(
                    "Use a valid ISO 639-3 code. See https://iso639-3.sil.org/ for the full list",
                ),
            );
        }
    }
}

/// Rejects obvious placeholder values often used in synthetic examples.
///
/// This helper is intentionally conservative and only blocks values that are
/// almost certainly placeholders rather than real language codes.
const fn is_disallowed_placeholder_language_code(code: &[u8; 3]) -> bool {
    matches!(code, b"xyz" | b"xxx" | b"yyy" | b"zzz")
}

#[cfg(test)]
mod tests {
    use super::*;

    // Test concurrency codes-language-isolation: no shared mutable state; the registry table is
    // an immutable constant.

    // Test state codes-language-state: the embedded ISO registry is a real compile-time table.
    // Diagnostics are collected in a local value.

    /// Guards: Invalid imported codes retain their bytes and fail promotion, while eng, spa, nle
    ///   and und are admitted. A two-letter uppercase token reports both spelling violations.
    /// Kind: boundary
    /// Not a type: `NonEmptyStr` admits lexical text and `RegisteredLanguageCode` consumes shared
    ///   registry validation. External JSON can contain recovery tokens whose shape, placeholder
    ///   policy and registry membership must be decided.
    /// State: [codes-language-state]
    /// Concurrency: [codes-language-isolation]
    #[test]
    fn registered_admission_preserves_recovery_and_checks_the_shared_rules()
    -> Result<(), Box<dyn std::error::Error>> {
        for (text, count) in [
            ("", 1),
            ("en", 1),
            ("ENG", 1),
            ("EN", 2),
            ("xxx", 1),
            ("qzz", 1),
        ] {
            let wire =
                serde_json::to_string(text).map_err(|error| format!("string wire: {error:?}"))?;
            let code: LanguageCode = serde_json::from_str(&wire)
                .map_err(|error| format!("recovery import: {error:?}"))?;
            let errors = RegisteredLanguageCode::try_from(code.clone())
                .err()
                .ok_or("invalid code cannot authorize promotion")?;
            assert_eq!(errors.len(), count, "{wire}");
            assert!(
                errors
                    .iter()
                    .all(|error| error.code == ErrorCode::InvalidLanguageCode)
            );
            assert_eq!(
                serde_json::to_string(&code)
                    .map_err(|error| format!("recovery export: {error:?}"))?,
                wire
            );
        }
        for text in ["eng", "spa", "nle", "und"] {
            let code =
                LanguageCode::new(text).map_err(|error| format!("nonempty code: {error:?}"))?;
            let admitted = RegisteredLanguageCode::try_from(code.clone())
                .map_err(|error| format!("registry code: {error:?}"))?;
            assert_eq!(admitted.as_code(), &code);
            assert_eq!(admitted.into_code(), code);
        }
        Ok(())
    }

    /// Guards: A programmatic empty token is rejected before it can enter a language field.
    /// Kind: boundary
    /// Not a type: The raw string arrives before `NonEmptyStr` admission and the constructor
    ///   must refuse empty data. The wire contract independently covers JSON's raw-token path.
    /// State: none.
    /// Concurrency: none.
    #[test]
    fn new_rejects_empty_string() {
        assert_eq!(LanguageCode::new(""), Err(LanguageCodeError::Empty));
    }
}

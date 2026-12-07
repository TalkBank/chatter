//! Resolves effective word language(s) before language-sensitive checks run.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Language_Switching>
//! - <https://talkbank.org/0info/manuals/CHAT.html#SecondLanguage_Marker_Single>
//! - <https://talkbank.org/0info/manuals/CHAT.html#SecondLanguage_Marker_Multiple>
//! - <https://talkbank.org/0info/manuals/CHAT.html#SecondLanguage_Marker_Ambiguous>

use crate::model::{
    CodeSwitchSpan, DeclaredLanguagesRef, LanguageCode, LanguageDeclarationError,
    WordLanguageMarker,
};
use crate::{DiagnosticLocation, ErrorCode, ParseError};
use talkbank_derive::ValidationTagged;

use crate::MultipleLanguageCodes;
use crate::validation::context::ShortcutLanguage;

/// Resolution of a word's applicable languages for validation purposes.
///
/// Different language marker forms resolve to different language sets:
/// - **Single**: One definitive language (explicit marker, shortcut resolved, or tier default)
/// - **Multiple**: Code-mixed content with multiple languages.
/// - **Ambiguous**: Ambiguous between multiple languages.
/// - **Unresolved**: No language context is available, so language-specific checks are skipped.
///
/// Downstream validators choose their own quantification policy (for example
/// "valid in all" vs permissive "valid in any") over the resolved language set.
///
/// References:
/// - <https://talkbank.org/0info/manuals/CHAT.html#Language_Switching>
/// - <https://talkbank.org/0info/manuals/CHAT.html#SecondLanguage_Marker_Single>
/// - <https://talkbank.org/0info/manuals/CHAT.html#SecondLanguage_Marker_Multiple>
/// - <https://talkbank.org/0info/manuals/CHAT.html#SecondLanguage_Marker_Ambiguous>
#[derive(Debug, Clone, PartialEq, Eq, ValidationTagged, serde::Serialize, serde::Deserialize)]
pub enum LanguageResolution {
    /// Single definite language
    Single(LanguageCode),
    /// Multiple languages (code-mixing): @s:eng+fra
    Multiple(MultipleLanguageCodes),
    /// Ambiguous between languages: @s:eng&spa
    Ambiguous(MultipleLanguageCodes),
    /// No language could be resolved
    #[validation_tag(error)]
    Unresolved,
}

impl LanguageResolution {
    /// Consume an explicit word-language resolution into its checked outcome.
    ///
    /// All candidate codes travel through the same rule owner, regardless of
    /// whether the marker means one, mixed, or ambiguous languages. Resolution
    /// and diagnostics are produced together; no candidate is silently dropped.
    fn into_word_outcome(self, location: crate::Location) -> LanguageResolutionOutcome {
        let diagnostics = crate::ErrorCollector::new();
        let location = DiagnosticLocation::from(location);
        for code in self.languages() {
            code.report_code_issues(location, &diagnostics);
        }
        LanguageResolutionOutcome {
            resolution: self,
            diagnostics: diagnostics.into_vec(),
        }
    }

    /// Return the resolved language set used by downstream validators.
    ///
    /// For `Single`, this is a one-element slice. For `Multiple`/`Ambiguous`,
    /// this includes all member languages in marker order.
    #[must_use]
    pub fn languages(&self) -> &[LanguageCode] {
        match self {
            Self::Single(code) => std::slice::from_ref(code),
            Self::Multiple(codes) | Self::Ambiguous(codes) => codes.as_slice(),
            Self::Unresolved => &[],
        }
    }

    /// Render as a human-readable language identifier for error messages.
    #[must_use]
    pub fn as_display_string(&self) -> String {
        match self {
            Self::Single(code) => code.as_str().to_string(),
            Self::Multiple(codes) => codes
                .as_slice()
                .iter()
                .map(crate::LanguageCode::as_str)
                .collect::<Vec<_>>()
                .join("+"),
            Self::Ambiguous(codes) => codes
                .as_slice()
                .iter()
                .map(crate::LanguageCode::as_str)
                .collect::<Vec<_>>()
                .join("&"),
            Self::Unresolved => "<unresolved>".to_string(),
        }
    }
}

/// Outcome of word-language resolution.
///
/// Replaces the pre-2026-05-01 `(LanguageResolution, Vec<ParseError>)`
/// tuple seam with a named struct. The two fields express orthogonal
/// facts: what the resolver concluded, and which surface-syntax issues
/// surfaced during resolution. They are *not* a value/error pair,
/// every legal CHAT input still produces a resolution (possibly
/// `Unresolved`) plus zero or more diagnostics.
///
/// # Rule 6d compliance
///
/// When resolution genuinely cannot succeed (tertiary `@s` shortcut,
/// missing secondary language, no language context), the field
/// `resolution` is [`LanguageResolution::Unresolved`], never a
/// fabricated fallback to the tier language. Callers that need a
/// concrete language for downstream validation must inspect the
/// variant and decide explicitly (skip the check, use a configured
/// default with provenance, etc.) rather than receiving a sentinel.
#[derive(Debug, Clone)]
pub struct LanguageResolutionOutcome {
    /// The resolver's verdict for this word.
    pub resolution: LanguageResolution,
    /// Surface-syntax diagnostics produced during resolution.
    /// May be non-empty even when `resolution` is a concrete language
    /// (e.g., `@s` in tertiary context emits a warning but resolves
    /// honestly to `Unresolved`).
    pub diagnostics: Vec<ParseError>,
}

// Resolve the effective language set for one word token.
//
// Returns a [`LanguageResolutionOutcome`] carrying the resolved
// language (or `Unresolved`) and any surface-syntax diagnostics.
//
// # Semantics
// - **Explicit language**: Returns that language as Single
// - **Shortcut @s**: Resolves to the "other" language in a dual-language context
// - **Multiple languages @s:eng+fra**: Returns all listed languages as Multiple
// - **Ambiguous languages @s:eng&spa**: Returns all listed languages as Ambiguous
// - **No marker**: Returns tier language or `Unresolved` if no language context available
//
// # Rule 6d
//
// When `@s` cannot resolve (tertiary tier, missing secondary, no
// context), the result is `LanguageResolution::Unresolved` together
// with a populated `diagnostics` vec, not a fabricated `Single(tier)`.
// DELETED, deliberately, and this note is here so it is not re-added.
//
// `resolve_word_language(word, tier, declared)` asked a word's language
// WITHOUT saying what scope it was asking under, and silently assumed the
// word's own marker was the whole story. Once `<...> [@s]` spans existed that
// assumption was false, and the function had no place to put the span.
//
// It corrupted data. `chatter debug fix-s` used it to decide that
// `<how@s:fra to@s:fra> [@s:eng] .` was a whole-utterance French switch,
// wrote `[- fra]`, stripped both `@s:fra` suffixes, and left the words inside
// a `[@s:eng]` span that then governed them. Every word it touched changed
// from French to English and the command reported success.
//
// The cure is typestate, not care: [`GoverningMarker`] is now the ONLY route
// to a word's language, and its constructor takes the enclosing span. A caller
// that does not know the scope must write `None`, which is a claim a reviewer
// can see, rather than a default nobody notices. `resolve_word_language_with_
// marker` is private for the same reason: a public primitive beside a typed
// operation is an invitation to re-derive the operation badly.
//
// [`GoverningMarker`]: super::GoverningMarker

/// Language evidence shared by the words of one effective tier.
pub(crate) struct LanguageResolutionScope<'input> {
    tier_language: Option<&'input LanguageCode>,
    declaration: Result<DeclaredLanguagesRef<'input>, LanguageDeclarationError>,
    shortcut: std::cell::OnceCell<ShortcutObservation<'input>>,
}

impl<'input> LanguageResolutionScope<'input> {
    pub(crate) const fn new(
        tier_language: Option<&'input LanguageCode>,
        declaration: Result<DeclaredLanguagesRef<'input>, LanguageDeclarationError>,
    ) -> Self {
        Self {
            tier_language,
            declaration,
            shortcut: std::cell::OnceCell::new(),
        }
    }

    /// Bare word and span markers share the same alternate and refusal evidence.
    /// A diagnostic still takes the location of the word that requested it.
    pub(super) fn shortcut(&self) -> ShortcutObservation<'input> {
        *self
            .shortcut
            .get_or_init(|| ShortcutObservation::observe(self.tier_language, self.declaration))
    }

    /// An unmarked word inherits the tier. This path needs no diagnostic span.
    pub(super) fn unmarked(&self) -> LanguageResolutionOutcome {
        let resolution = match self.tier_language {
            Some(code) => LanguageResolution::Single(code.clone()),
            None => LanguageResolution::Unresolved,
        };
        LanguageResolutionOutcome {
            resolution,
            diagnostics: Vec::new(),
        }
    }

    /// Resolve the borrowed suffix that governs this word and its diagnostics.
    pub(super) fn word_marker(
        &self,
        marker: &WordLanguageMarker,
        location: crate::Location,
    ) -> LanguageResolutionOutcome {
        let explicit = match marker {
            WordLanguageMarker::Shortcut => return self.shortcut().into_outcome(location),
            WordLanguageMarker::Explicit(code) => LanguageResolution::Single(code.clone()),
            WordLanguageMarker::Multiple(codes) => LanguageResolution::Multiple(codes.clone()),
            WordLanguageMarker::Ambiguous(codes) => LanguageResolution::Ambiguous(codes.clone()),
        };
        // Explicit codes need registry admission regardless of the declaration.
        explicit.into_word_outcome(location)
    }

    /// Resolve a borrowed span at the word it governs.
    pub(super) fn span_marker(
        &self,
        span: &CodeSwitchSpan,
        location: crate::Location,
    ) -> LanguageResolutionOutcome {
        match span {
            CodeSwitchSpan::Shortcut => self.shortcut().into_outcome(location),
            CodeSwitchSpan::Explicit(code) => {
                LanguageResolution::Single(code.clone()).into_word_outcome(location)
            }
        }
    }
}

/// The shortcut calculation owns the resolved declaration or the reason it
/// could not supply one. Consumers that only need a rewrite candidate borrow
/// the result without first constructing a diagnostic.
#[derive(Clone, Copy)]
pub(crate) enum ShortcutObservation<'a> {
    Alternate(&'a LanguageCode),
    NoDeclaration,
    UnusableDeclaration,
    NoTierLanguage,
    Tertiary(&'a LanguageCode),
    NoAlternate,
}

impl<'a> ShortcutObservation<'a> {
    pub(crate) const fn alternate(self) -> Option<&'a LanguageCode> {
        match self {
            Self::Alternate(code) => Some(code),
            Self::NoDeclaration
            | Self::UnusableDeclaration
            | Self::NoTierLanguage
            | Self::Tertiary(_)
            | Self::NoAlternate => None,
        }
    }

    pub(crate) fn observe(
        tier_language: Option<&'a LanguageCode>,
        declared_languages: Result<DeclaredLanguagesRef<'a>, LanguageDeclarationError>,
    ) -> Self {
        let declared = match declared_languages {
            Ok(declared) => declared,
            Err(LanguageDeclarationError::Absent) => return Self::NoDeclaration,
            Err(
                LanguageDeclarationError::Rejected
                | LanguageDeclarationError::Empty
                | LanguageDeclarationError::Repeated,
            ) => return Self::UnusableDeclaration,
        };
        let Some(current) = tier_language else {
            return Self::NoTierLanguage;
        };
        match ShortcutLanguage::classify(current, declared) {
            ShortcutLanguage::Alternate(alternate) => Self::Alternate(alternate),
            ShortcutLanguage::Tertiary => Self::Tertiary(current),
            ShortcutLanguage::MissingAlternate | ShortcutLanguage::Undeclared => Self::NoAlternate,
        }
    }

    fn into_outcome(self, location: crate::Location) -> LanguageResolutionOutcome {
        let finding = match self {
            Self::Alternate(code) => {
                return LanguageResolutionOutcome {
                    resolution: LanguageResolution::Single(code.clone()),
                    diagnostics: Vec::new(),
                };
            }
            Self::UnusableDeclaration => None,
            Self::NoDeclaration => Some(ParseError::at_location(
                ErrorCode::MissingLanguageContext,
                location,
                "Cannot use @s shortcut: no language declaration available",
            )),
            Self::NoTierLanguage => Some(ParseError::new(
                ErrorCode::MissingLanguageContext,
                DiagnosticLocation::from(location),
                None,
                "Cannot use @s shortcut: no language context available",
            )),
            Self::Tertiary(current) => Some(ParseError::new(
                ErrorCode::TertiaryLanguageNeedsExplicitCode,
                DiagnosticLocation::from(location),
                None,
                format!("Language '{}' is tertiary, so @s shortcut needs explicit language code (e.g., @s:eng)", current.as_str()),
            )),
            Self::NoAlternate => Some(ParseError::new(
                ErrorCode::MissingLanguageContext,
                DiagnosticLocation::from(location),
                None,
                "No secondary language available for @s shortcut",
            ).with_suggestion("Either add a second language to @Languages header or use explicit language code (e.g., @s:spa)")),
        };
        LanguageResolutionOutcome {
            resolution: LanguageResolution::Unresolved,
            diagnostics: finding.into_iter().collect(),
        }
    }
}

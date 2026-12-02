//! Shared validation context and language-policy helpers.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Headers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Languages_Header>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Participants_Header>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Options_Header>

use crate::model::{CodeSwitchSpan, LanguageCode};
use crate::{ErrorCode, Location};
use std::sync::Arc;

/// Languages that allow numeric digits (`0-9`) inside word tokens.
///
/// This list mirrors the canonical `validNumberLanguages` policy and
/// is used by `E220` digit checks.
const LANGUAGES_ALLOWING_NUMBERS: &[&str] = &[
    "zho", // Chinese
    "cym", // Welsh
    "vie", // Vietnamese
    "tha", // Thai
    "nan", // Min Nan
    "yue", // Cantonese
    "min", // Min Chinese
    "hak", // Hakka
];

/// Returns whether a language code permits numeric digits in words.
///
/// This is a policy helper used by word-level digit checks after language
/// resolution and mirrors legacy CHAT parser behavior.
#[must_use]
pub fn language_allows_numbers(lang: &str) -> bool {
    LANGUAGES_ALLOWING_NUMBERS.contains(&lang)
}

/// Languages that write the prefix marker (`#`) inside word tokens.
///
/// The marker separates a bound prefix from its stem in languages whose
/// orthography glues them together, so a transcriber can annotate morphology
/// on the main tier (`ha# kelev`, "the dog"). It is used by `E763` after
/// language resolution, exactly as [`LANGUAGES_ALLOWING_NUMBERS`] is used by
/// `E220`.
///
/// Derived from the data, not from a manual: a typed survey over every
/// `#`-bearing corpus file (2026-07-26) found 70,654 of 70,668 attestations
/// in these two languages, the remaining 14 being isolated strays across
/// seven unrelated languages.
const LANGUAGES_ALLOWING_PREFIX_MARKER: &[&str] = &[
    "heb", // Hebrew
    "ara", // Arabic
];

/// Returns whether a language code permits the prefix marker inside words.
pub fn language_allows_prefix_marker(lang: &str) -> bool {
    LANGUAGES_ALLOWING_PREFIX_MARKER.contains(&lang)
}

/// Returns whether the text contains at least one ASCII digit.
///
/// Digit policy intentionally targets ASCII `0-9` because CHAT language code
/// rules and historical checks are defined over those characters.
pub fn contains_digits(text: &str) -> bool {
    text.chars().any(|c| c.is_ascii_digit())
}

/// A language's admitted role in the ordered declaration list.
/// Alternate carries the actual borrowed declaration, never an invented code.
pub(crate) enum ShortcutLanguage<'a> {
    Alternate(&'a LanguageCode),
    MissingAlternate,
    Tertiary,
    Undeclared,
}

impl<'a> ShortcutLanguage<'a> {
    pub(crate) fn classify(
        current: &LanguageCode,
        declared: crate::model::DeclaredLanguagesRef<'a>,
    ) -> Self {
        // The role is decided once, by the declaration's membership proof.
        let Some(member) = declared.member(current) else {
            return Self::Undeclared;
        };
        match (member.role(), member.shortcut_alternate()) {
            (_, Some(alternate)) => Self::Alternate(alternate),
            (crate::model::DeclaredRole::Primary, None) => Self::MissingAlternate,
            (crate::model::DeclaredRole::Secondary | crate::model::DeclaredRole::Further, None) => {
                Self::Tertiary
            }
        }
    }
}

mod file;
pub use file::{ConversationMode, SharedValidationData, ValidationContextBuilder};

/// Validation context propagated through file, tier, and token validators.
///
/// This struct represents **file-level knowledge** (participants, languages, options)
/// that flows down the validation hierarchy from `ChatFile` → Utterance → `MainTier` → Word.
///
/// # Design Notes
///
/// File-level constants live in `shared` (`Arc<SharedValidationData>`), so cloning
/// a context copies the `Arc` pointer plus a few small overlay fields.
///
/// The overlay fields vary per-tier, per-item or per-word and are set via builder
/// methods before passing the context down. They are not listed here: the struct
/// below IS the list, and the copy that used to sit in this paragraph named five
/// when there were seven, having gone stale twice without anyone noticing.
#[derive(Clone, Debug)]
pub struct ValidationContext {
    /// File-level constants (participants, languages, options, config).
    /// Shared across clones via `Arc`, cloning copies only the pointer.
    shared: Arc<SharedValidationData>,

    /// The language in force for the active utterance: its `[- code]`
    /// precode, else the declaration's primary language, else none. Seeded
    /// from the declaration when the context is built (an utterance without a
    /// precode) and set by the main tier from its
    /// [`crate::model::UtteranceBaseline`], so both come from one decision.
    pub tier_language: Option<LanguageCode>,

    /// Location of the field under validation, set by the parent when it
    /// narrows to one child token; `Unlocated` until a parent narrows, and
    /// also when the parent's own value has no location. One fact, one
    /// spelling: "no narrowing" and "narrowed to an unlocated value" lead to
    /// the same diagnostic, so nothing distinguishes them.
    pub field_location: Location,

    /// Optional field text for validation context
    pub field_text: Option<String>,

    /// Optional label for field-level errors
    pub field_label: Option<&'static str>,

    /// Optional error code override for field-level validation
    pub field_error_code: Option<ErrorCode>,

    /// The code-switch span (`<...> [@s]`) enclosing the content being validated.
    ///
    /// Owned rather than borrowed because this context is owned and threaded by
    /// value; `LanguageScope` is reconstructed from it at the one place that
    /// asks, so the precedence rule itself stays in `GoverningMarker`.
    ///
    /// `None` is genuinely "no span here", not a missing value: it is the state
    /// of every word outside a span, which is nearly all of them.
    pub enclosing_code_switch: Option<CodeSwitchSpan>,

    /// Whether the active utterance's MAIN tier was read by its parse or
    /// recovered.
    ///
    /// Set per-utterance from [`crate::model::ParseHealth`] before the main
    /// tier validates ([`MainTierParse::of_utterance`]). Structural claims
    /// about content the parser never saw (E306 "utterance is empty", the
    /// model-side E305 "expected terminator not found") are unknowable on a
    /// recovered tier and are not made: the parse-layer E316 alone marks the
    /// utterance invalid. Recovery is not validity; it is also not license
    /// to invent findings.
    pub main_tier_parse: MainTierParse,
}

/// Whether the main tier under validation is content its parse read, or
/// content a parse recovered (so claims about what the source holds there
/// are not made).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MainTierParse {
    /// Content as read, or authored: every claim about it is made. A context
    /// not scoped to an utterance's parse validates a main tier as read,
    /// which is what any main tier outside a parsed utterance is (authored,
    /// or a fragment, which is refused when it needed recovery).
    Read,
    /// The parse recovered the tier: structural claims about content the
    /// parser never saw are withheld.
    Recovered,
}

impl MainTierParse {
    /// The main tier's parse as `utterance`'s parse health records it.
    #[must_use]
    pub fn of_utterance(utterance: &crate::model::Utterance) -> Self {
        Self::of_health(utterance.parse_health())
    }

    pub(crate) const fn of_health(health: crate::model::ParseHealthState) -> Self {
        if health.is_tier_tainted(crate::model::ParseHealthTier::Main) {
            Self::Recovered
        } else {
            Self::Read
        }
    }
}

impl Default for ValidationContext {
    fn default() -> Self {
        Self::builder().build()
    }
}

impl ValidationContext {
    /// Begin validation with unscoped file facts and no local overlays.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Configure file facts before freezing them into a validation context.
    #[must_use]
    pub fn builder() -> ValidationContextBuilder {
        ValidationContextBuilder::default()
    }

    /// Read frozen file facts. Context clones share the same immutable owner.
    #[must_use]
    pub fn shared(&self) -> &SharedValidationData {
        &self.shared
    }

    fn from_file_data(data: SharedValidationData) -> Self {
        // An utterance with no precode is in the declaration's primary
        // language: the same baseline decision the main tier makes.
        let tier_language = crate::model::UtteranceBaseline::of(None, data.language_declaration())
            .code()
            .cloned();
        Self {
            shared: Arc::new(data),
            tier_language,
            field_location: Location::Unlocated,
            field_text: None,
            field_label: None,
            field_error_code: None,
            enclosing_code_switch: None,
            main_tier_parse: MainTierParse::Read,
        }
    }

    // ── Overlay-field builder methods (mutate inline, cheap) ──

    /// Sets the language in force for downstream word checks.
    ///
    /// This does not mutate shared file-level metadata; it only changes this
    /// context instance's overlay field.
    #[must_use]
    pub fn with_tier_language(mut self, lang: Option<LanguageCode>) -> Self {
        self.tier_language = lang;
        self
    }

    /// Sets the code-switch span governing the content about to be validated.
    ///
    /// Called on descent into an annotated container carrying `[@s]`, so the
    /// words inside are language-checked against the span rather than the tier.
    #[must_use]
    pub fn with_code_switch_span(mut self, span: Option<CodeSwitchSpan>) -> Self {
        self.enclosing_code_switch = span;
        self
    }

    /// Sets how the active utterance's main tier was parsed.
    #[must_use]
    pub const fn with_main_tier_parse(mut self, parse: MainTierParse) -> Self {
        self.main_tier_parse = parse;
        self
    }

    /// Sets the active field location used when emitting diagnostics.
    ///
    /// Parents typically call this before validating one child token.
    #[must_use]
    pub fn with_field_location(mut self, location: impl Into<Location>) -> Self {
        self.field_location = location.into();
        self
    }

    /// Where a diagnostic about the field under validation points: the
    /// location the parent narrowed to, or unlocated when no parent did.
    ///
    /// Header payloads and leaf tokens carry no location of their own, so
    /// this is the one place that turns "no narrowing" into an honest
    /// `Unlocated` rather than a fabricated offset.
    #[must_use]
    pub fn field_diagnostic_location(&self) -> crate::DiagnosticLocation {
        crate::DiagnosticLocation::from(self.field_location)
    }

    /// Sets the active field text used in diagnostic context blocks.
    ///
    /// This allows errors to quote the exact offending token even when nested.
    #[must_use]
    pub fn with_field_text(mut self, text: impl Into<String>) -> Self {
        self.field_text = Some(text.into());
        self
    }

    /// Sets the diagnostic label for field-level errors.
    ///
    /// Typical values are domain nouns such as `"word"` or `"speaker"`.
    #[must_use]
    pub const fn with_field_label(mut self, label: &'static str) -> Self {
        self.field_label = Some(label);
        self
    }

    /// Sets an explicit error code override for field-level checks.
    ///
    /// Useful for shared validators that are reused under multiple rule IDs.
    #[must_use]
    pub const fn with_field_error_code(mut self, code: ErrorCode) -> Self {
        self.field_error_code = Some(code);
        self
    }
}

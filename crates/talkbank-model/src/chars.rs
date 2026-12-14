//! Named-constant Unicode codepoints used throughout CHAT structural
//! syntax and CHAT validation.
//!
//! Several non-ASCII codepoints carry stable, load-bearing meaning in
//! CHAT, quotation-group bookends, tag and vocative separators,
//! curly-quote characters CHAT validation flags as illegal, and they
//! were previously inlined as bare `'\u{201C}'`-style char literals at
//! every use site across `talkbank-model`, `talkbank-parser`,
//! the re2c parser, and downstream consumers. That scatter made the
//! codepoints' CHAT semantics
//! invisible at the call site (a reader
//! had to know `\u{201C}` is "the structural quotation-begin
//! character") and made grep-by-name impossible.
//!
//! This module is the single home for those codepoints. Each constant
//! is named after its Unicode designation; the doc comment explains
//! the CHAT role.
//!
//! # Why not an enum
//!
//! These are not a closed set with switching behavior; they're
//! lookup names. Several of them are written by serializers that need
//! a `char` directly (`w.write_char(LEFT_DOUBLE_QUOTE)`); a `match`
//! against a discriminant adds friction without clarifying anything.
//! Named `pub const char` matches the way the codepoints are actually
//! used.

/// `"`, Unicode `LEFT DOUBLE QUOTATION MARK` (U+201C).
///
/// CHAT role: opening bookend of a quotation group (`QuotationGroup`) in the
/// main tier, paired with [`RIGHT_DOUBLE_QUOTE`]. Inside ASR-emitted word
/// tokens (where Whisper transcribes quoted speech verbatim) it is
/// noise that the ASR boundary-trim pipeline strips before validation.
pub const LEFT_DOUBLE_QUOTE: char = '\u{201C}';

/// `"`, Unicode `RIGHT DOUBLE QUOTATION MARK` (U+201D).
///
/// CHAT role: closing bookend of a quotation group (`QuotationGroup`) in the
/// main tier, paired with [`LEFT_DOUBLE_QUOTE`]. Same boundary-noise
/// disposition for ASR-emitted word tokens.
pub const RIGHT_DOUBLE_QUOTE: char = '\u{201D}';

/// `„`, Unicode `DOUBLE LOW-9 QUOTATION MARK` (U+201E).
///
/// CHAT role: the [tag marker][tag] separator
/// (`Separator::Tag`) used in
/// Conversation Analysis transcription. NOT a quotation character in
/// CHAT despite its Unicode name.
///
/// [tag]: https://talkbank.org/0info/manuals/CHAT.html#Tag_Satellite_Marker
pub const TAG_MARKER: char = '\u{201E}';

/// `‡`, Unicode `DOUBLE DAGGER` (U+2021).
///
/// CHAT role: vocative-marker separator
/// (`Separator::Vocative`).
pub const VOCATIVE_MARKER: char = '\u{2021}';

/// `'`, ASCII `APOSTROPHE` (U+0027).
///
/// CHAT role: the one apostrophe a word may contain (`don't`); the curly
/// single quotes below are illegal in its place.
pub const APOSTROPHE: char = '\'';

/// `'`, Unicode `LEFT SINGLE QUOTATION MARK` (U+2018).
///
/// CHAT role: **illegal**. CLAN's `check` flags this as error 139
/// ("Special quote U2018 must be replaced by single quote (')"). ASR
/// engines occasionally emit this curly form when transcribing
/// contractions; the boundary-trim pipeline strips it.
pub const LEFT_SINGLE_QUOTE: char = '\u{2018}';

/// `'`, Unicode `RIGHT SINGLE QUOTATION MARK` (U+2019).
///
/// CHAT role: **illegal**. CLAN's `check` flags this as error 138
/// ("Special quote U2019 must be replaced by single quote (')").
/// Same disposition as [`LEFT_SINGLE_QUOTE`].
pub const RIGHT_SINGLE_QUOTE: char = '\u{2019}';

/// `«`, Unicode `LEFT-POINTING DOUBLE ANGLE QUOTATION MARK` (U+00AB).
///
/// CHAT role: not a structural CHAT character. Some non-English ASR
/// providers emit this guillemet around quoted speech; the boundary-
/// trim pipeline strips it.
pub const LEFT_GUILLEMET: char = '\u{00AB}';

/// `»`, Unicode `RIGHT-POINTING DOUBLE ANGLE QUOTATION MARK` (U+00BB).
///
/// CHAT role: paired with [`LEFT_GUILLEMET`]. Same disposition.
pub const RIGHT_GUILLEMET: char = '\u{00BB}';

/// A character's broad Unicode general category, the one classification
/// every lexical check in Chatter shares (word validity in the validator,
/// token eligibility in speaker identification). Each caller keeps its own
/// policy over these classes; only the category lists live here.
///
/// General categories are listed rather than tested by
/// `char::is_alphabetic`, whose Alphabetic property also admits some symbols
/// (circled letters).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CharacterClass {
    /// Any Letter category (`Lu`, `Ll`, `Lt`, `Lm`, `Lo`), in any script.
    Letter,
    /// Any Number category (`Nd`, `Nl`, `No`).
    Number,
    /// Any Mark category (`Mn`, `Mc`, `Me`): an accent or vowel sign.
    Mark,
    /// Everything else: punctuation, symbols, separators, controls.
    Other,
}

impl CharacterClass {
    /// The class of `character`.
    #[must_use]
    pub fn of(character: char) -> Self {
        use unicode_general_category::GeneralCategory as Category;
        match unicode_general_category::get_general_category(character) {
            Category::UppercaseLetter
            | Category::LowercaseLetter
            | Category::TitlecaseLetter
            | Category::ModifierLetter
            | Category::OtherLetter => Self::Letter,
            Category::DecimalNumber | Category::LetterNumber | Category::OtherNumber => {
                Self::Number
            }
            Category::NonspacingMark | Category::SpacingMark | Category::EnclosingMark => {
                Self::Mark
            }
            Category::ClosePunctuation
            | Category::ConnectorPunctuation
            | Category::Control
            | Category::CurrencySymbol
            | Category::DashPunctuation
            | Category::FinalPunctuation
            | Category::Format
            | Category::InitialPunctuation
            | Category::LineSeparator
            | Category::MathSymbol
            | Category::ModifierSymbol
            | Category::OpenPunctuation
            | Category::OtherPunctuation
            | Category::OtherSymbol
            | Category::ParagraphSeparator
            | Category::PrivateUse
            | Category::SpaceSeparator
            | Category::Surrogate
            | Category::Unassigned => Self::Other,
            // The crate's enum is `#[non_exhaustive]`: a category it adds
            // later is non-lexical until someone decides otherwise here.
            _ => Self::Other,
        }
    }
}

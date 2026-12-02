//! Internal word-content tokens used by the CHAT word model.
//!
//! These types describe what can appear *inside* one word token after lexical
//! parsing (text segments, shortenings, prosodic markers, CA markers, and
//! control markers).
//!
//! # Word Content Types
//!
//! - **Text**: Plain text segments within words
//! - **Shortening**: Omitted sounds in parentheses (`(be)cause`), one item
//!   holding its parentheses and a nonempty body of text and linkage items
//! - **StressMarker**: Primary/secondary stress markers (ˈ, ˌ)
//! - **Lengthening**: Syllable lengthening marker (:)
//! - **SyllablePause**: Pause between syllables (^)
//! - **OverlapPoint**: CA overlap point markers within words (⌈⌉⌊⌋ with optional indices)
//! - **CAElement**: markers that attach to a word (`↑`, `↓`, `∙`, and the
//!   `≠` blocking disfluency mark, which attaches the same way)
//! - **CADelimiter**: PAIRED markers that bracket a stretch (`∆` faster,
//!   `°` softer, and the `↫` segment-repetition disfluency mark)
//! - **UnderlineBegin/End**: Control characters for underlined text
//!
//! # CHAT Format Examples
//!
//! **Shortenings (omitted sounds):**
//! ```text
//! *CHI: (be)cause .                      # "because" with "be" omitted
//! *CHI: (a)bout .                        # "about" with "a" omitted
//! *MOT: gonna (go)ing .                  # "going" with "go" omitted
//! ```
//!
//! **Overlap Points (within words):**
//! ```text
//! *CHI: I w⌈ant it .                     # Overlap begins during "want"
//! *MOT: no you⌉ can't .                  # Overlap ends during "you"
//! ```
//!
//! **Combined Elements:**
//! ```text
//! *CHI: ↑really ?                        # Pitch rise
//! *MOT: (be)∆cause∆ .                    # Shortening + faster speech
//! *CHI: ˈvery nice .                     # Primary stress on "very"
//! ```
//!
//! # References
//!
//! - [Words](https://talkbank.org/0info/manuals/CHAT.html#Words)
//! - [Overlap](https://talkbank.org/0info/manuals/CHAT.html#Overlap)
//! - [Annotations](https://talkbank.org/0info/manuals/CHAT.html#Annotations)

use crate::model::{OverlapPoint, RecoveryText, WriteChat};
use crate::validation::{Validate, ValidationContext};
use crate::{ErrorCode, ErrorSink};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talkbank_derive::{SemanticEq, SpanShift};

/// One token in a word's internal content stream.
///
/// A complete [`crate::model::Word`] is an ordered sequence of these items plus
/// optional outer markers (category, form, language, POS).
///
/// # Variants
///
/// - **Text**: Plain text segment (e.g., `hello`, `want`)
/// - **Shortening**: an omitted sound in parentheses (`(be)` in `(be)cause`):
///   one item whose body is text and linkage items, so a `_` inside it is the
///   same linkage as outside, and its parentheses always pair
/// - **`OverlapPoint`**: CA overlap point marker within word (`⌈`, `⌉`, `⌊`, `⌋` with optional indices)
/// - **`CAElement`**: word-attached marker (e.g. `↑`, `∙`, `≠`). Named for its
///   parse role, not its provenance: `≠` is a disfluency mark, not CA notation.
/// - **`CADelimiter`**: PAIRED marker bracketing a stretch (e.g. `∆`, `°`, `∬`)
/// - **`StressMarker`**: Primary/secondary stress markers (ˈ, ˌ)
/// - **Lengthening**: Syllable lengthening marker (:)
/// - **`SyllablePause`**: Pause between syllables (^)
/// - **UnderlineBegin/End**: Control characters for underlined text
///
/// # CHAT Format Examples
///
/// ```text
/// (be)cause          # Shortening [Text] + Text
/// ↑hello             # CAElement + Text
/// wo⌈rd              # Text + OverlapPoint (overlap begins mid-word)
/// ∆fast∆             # CADelimiter + Text + CADelimiter
/// ˈvery              # StressMarker + Text
/// ```
///
/// # References
///
/// - [Words](https://talkbank.org/0info/manuals/CHAT.html#Words)
/// - [Overlap](https://talkbank.org/0info/manuals/CHAT.html#Overlap)
/// - [Annotations](https://talkbank.org/0info/manuals/CHAT.html#Annotations)
#[derive(
    Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift,
)]
#[serde(tag = "type", content = "content", rename_all = "lowercase")]
pub enum WordContent {
    /// Plain text segment
    Text(WordText),
    /// Phonetic transcription content of a `@u` special form.
    ///
    /// A `@u` word is a phonetic transcription (historically UNIBET, now
    /// usually IPA) standing in a word slot: used when the orthographic
    /// word is unknown, unintelligible, or a paraphasia (frequently the
    /// spoken side of a `[: target]` replacement in aphasia data). Its
    /// content obeys phonetic conventions, not orthographic word
    /// conventions, so it carries this dedicated variant: orthographic
    /// word-hygiene rules structurally cannot apply to it.
    Phonetic(WordPhonetic),
    /// A shortening, an omitted sound in parentheses (`(be)cause`): its two
    /// parentheses and a nonempty body of text and linkage items (`(a_b)c`).
    /// One item, so an unpaired, nested, crossed or empty shortening cannot be
    /// built.
    Shortening(WordShortening),
    /// Overlap point within word
    OverlapPoint(OverlapPoint),
    /// Word-attached marker (`↑`, `↓`, `∾` prosody; `≠` blocking, a disfluency
    /// mark rather than prosody, grouped here because it attaches the same way)
    #[serde(rename = "ca_element")]
    CAElement(super::ca::CAElement),
    /// Paired marker bracketing a stretch (`∆`, `∇`, `°`, `▁` prosody; `↫`
    /// segment repetition, a disfluency mark, grouped here for the same reason)
    #[serde(rename = "ca_delimiter")]
    CADelimiter(super::ca::CADelimiter),
    /// Stress marker (ˈ, ˌ) - NOT a CA element
    #[serde(rename = "stress_marker")]
    StressMarker(WordStressMarker),
    /// Lengthening marker (:) - NOT a CA element
    #[serde(rename = "lengthening")]
    Lengthening(WordLengthening),
    /// Pause between syllables (^) - NOT a CA element
    #[serde(rename = "syllable_pause")]
    SyllablePause(WordSyllablePause),
    /// Underline begin marker (\u0002\u0001)
    UnderlineBegin(UnderlineMarker),
    /// Underline end marker (\u0002\u0002)
    UnderlineEnd(UnderlineMarker),
    /// Compound marker (+) - NOT part of phonetic content
    ///
    /// Marks word-internal compound boundaries (e.g., `ice+cream`, `wai4+yu3`).
    /// This is metadata about word structure and is NOT included in `cleaned_text`.
    #[serde(rename = "compound_marker")]
    CompoundMarker(WordCompoundMarker),
    /// Clitic boundary (~) - marks morphological clitic attachment
    ///
    /// Common in Arabic (`le~ha`, `bba~hum`) and other languages.
    /// This is structural metadata and is NOT included in `cleaned_text`.
    #[serde(rename = "clitic_boundary")]
    CliticBoundary(WordCliticBoundary),
    /// Linkage marker (_) - joins the parts of one word
    ///
    /// A linkage writes one word in several parts (`Santa_Claus`,
    /// `how_about`, `c_d`). Unlike `+` and `~`, the `_` IS included in
    /// `cleaned_text`: a linkage is one lexical token, as CLAN FREQ counts it.
    #[serde(rename = "linkage_marker")]
    LinkageMarker(WordLinkageMarker),
}

impl WriteChat for WordContent {
    /// Serializes a word-internal element using its CHAT surface form.
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        match self {
            Self::Text(text) => w.write_str(text),
            Self::Phonetic(form) => w.write_str(form),
            Self::Shortening(shortening) => shortening.write_chat(w),
            Self::OverlapPoint(point) => point.write_chat(w),
            Self::CAElement(ca) => ca.write_chat(w),
            Self::CADelimiter(ca) => ca.write_chat(w),
            Self::StressMarker(marker) => marker.write_chat(w),
            Self::Lengthening(marker) => marker.write_chat(w),
            Self::SyllablePause(marker) => marker.write_chat(w),
            Self::UnderlineBegin(_) => {
                w.write_char('\u{0002}')?;
                w.write_char('\u{0001}')
            }
            Self::UnderlineEnd(_) => {
                w.write_char('\u{0002}')?;
                w.write_char('\u{0002}')
            }
            Self::CompoundMarker(marker) => marker.write_chat(w),
            Self::CliticBoundary(marker) => marker.write_chat(w),
            Self::LinkageMarker(marker) => marker.write_chat(w),
        }
    }
}

impl Validate for WordContent {
    /// Delegates validation to the concrete inner marker/token type.
    fn validate(&self, context: &ValidationContext, errors: &impl ErrorSink) {
        match self {
            Self::Text(text) => text.validate(context, errors),
            Self::Phonetic(form) => form.validate(context, errors),
            Self::Shortening(shortening) => shortening.validate(context, errors),
            // An overlap point's only checkable fact, its index, is admitted
            // when the point is built.
            Self::OverlapPoint(_) => {}
            Self::CAElement(element) => element.validate(context, errors),
            Self::CADelimiter(delimiter) => delimiter.validate(context, errors),
            Self::StressMarker(marker) => marker.validate(context, errors),
            Self::Lengthening(marker) => marker.validate(context, errors),
            Self::SyllablePause(marker) => marker.validate(context, errors),
            Self::UnderlineBegin(marker) | Self::UnderlineEnd(marker) => {
                marker.validate(context, errors);
            }
            Self::CompoundMarker(marker) => marker.validate(context, errors),
            Self::CliticBoundary(marker) => marker.validate(context, errors),
            Self::LinkageMarker(marker) => marker.validate(context, errors),
        }
    }
}

/// A plain text segment within a word.
///
/// Wraps a [`RecoveryText`]. Every route in (a parser, a producer, JSON)
/// admits only characters of the registry's word-segment class, the class
/// both parsers lex word text by, so a built word holds exactly what a parsed
/// one can. In particular it refuses a join (`+`, `_`, `~`): a join is its
/// own word item ([`WordContent::CompoundMarker`],
/// [`WordContent::LinkageMarker`], [`WordContent::CliticBoundary`]), so text
/// cannot carry one in and [`super::Word::parts`] reads every join from
/// structure. Checked construction also refuses empty text; JSON keeps an
/// empty text as the explicit recovery state, which validation reports.
///
/// # Reference
///
/// - [Words](https://talkbank.org/0info/manuals/CHAT.html#Words)
#[derive(Clone, Debug, PartialEq, Eq, Serialize, SemanticEq, SpanShift)]
#[serde(transparent)]
pub struct WordText(RecoveryText);

/// Why text cannot be word text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum WordTextRefusal {
    /// The text is empty.
    #[error("word text cannot be empty")]
    Empty,
    /// The text holds a join, which is a word item of its own.
    #[error("word text cannot contain {:?}: a join is its own word item", .0.as_char())]
    Join(super::Join),
    /// The text holds a character the registry's word-segment class refuses:
    /// one that marks word structure (`@`, `(`, `)`), ends or annotates a
    /// word (`.`, `?`, `[`, `<`, `,`), a CA mark, a quotation mark, a
    /// separator or a control. The class is the one both parsers lex word
    /// text by.
    #[error("word text cannot contain {0:?}: it is not a word-segment character")]
    Reserved(char),
    /// The text begins with a character a word segment may hold only after
    /// its first: the omission prefix `0`. Both parsers read `0ab` as the
    /// omission of `ab`, never as word text, so a built word beginning with
    /// it would be written as one thing and read back as another.
    #[error("word text cannot begin with {0:?}: a word segment never starts with it")]
    Start(char),
}

impl From<crate::model::EmptyText> for WordTextRefusal {
    fn from(_: crate::model::EmptyText) -> Self {
        Self::Empty
    }
}

/// The scalar value starting at byte `at` of the UTF-8 text `bytes`, with
/// its encoded length: the decoder [`admit_literal_word_text`] needs because
/// it runs in constants, where `str::chars` is not available. The run-time
/// admission, [`admit_word_text`], decodes with `str::chars`.
///
/// `bytes` is a `&str`'s bytes and `at` a character boundary, so the lead
/// byte gives the length and the scalar is valid; `None` cannot occur and is
/// refused rather than assumed away.
const fn scalar_at(bytes: &[u8], at: usize) -> Option<(char, usize)> {
    /// The six payload bits of a continuation byte.
    const fn payload(byte: u8) -> u32 {
        (byte as u32) & 0x3F
    }
    let lead = bytes[at] as u32;
    let (value, length) = if lead < 0x80 {
        (lead, 1)
    } else if lead < 0xE0 {
        (((lead & 0x1F) << 6) | payload(bytes[at + 1]), 2)
    } else if lead < 0xF0 {
        (
            ((lead & 0x0F) << 12) | (payload(bytes[at + 1]) << 6) | payload(bytes[at + 2]),
            3,
        )
    } else {
        (
            ((lead & 0x07) << 18)
                | (payload(bytes[at + 1]) << 12)
                | (payload(bytes[at + 2]) << 6)
                | payload(bytes[at + 3]),
            4,
        )
    };
    match char::from_u32(value) {
        Some(scalar) => Some((scalar, length)),
        None => None,
    }
}

/// The one rule for a character of word text, shared by both admissions:
/// it must be in the registry's word-segment class
/// ([`crate::generated::symbol_sets::is_word_segment_rest_char`]), the class
/// both parsers lex word text by. So a built word holds exactly the text a
/// parsed one can, and text holding `[`, `<`, `.`, `⌈` or `&` is refused
/// rather than written out as something else.
const fn admit_word_scalar(scalar: char) -> Result<(), WordTextRefusal> {
    if crate::generated::symbol_sets::is_word_segment_rest_char(scalar) {
        return Ok(());
    }
    // A join is ASCII, and named as the join it is.
    let join = if scalar.is_ascii() {
        super::Join::of_byte(scalar as u8)
    } else {
        None
    };
    Err(match join {
        Some(join) => WordTextRefusal::Join(join),
        None => WordTextRefusal::Reserved(scalar),
    })
}

/// The rule for the FIRST character of word text: it must be in the
/// registry's word-segment start class
/// ([`crate::generated::symbol_sets::is_word_segment_start_char`]), the class
/// both parsers begin every segment with. Every [`WordText`] is a whole
/// segment as the parsers read one (adjacent text is one run, see
/// [`super::WordContents`]), so its first character is always a segment's
/// first, in a shortening's body and after a join or marker included.
///
/// A character refused everywhere is reported as [`admit_word_scalar`]
/// reports it; one refused only here (the omission prefix `0`) is
/// [`WordTextRefusal::Start`].
const fn admit_word_start(scalar: char) -> Result<(), WordTextRefusal> {
    if crate::generated::symbol_sets::is_word_segment_start_char(scalar) {
        return Ok(());
    }
    match admit_word_scalar(scalar) {
        Err(refusal) => Err(refusal),
        Ok(()) => Err(WordTextRefusal::Start(scalar)),
    }
}

/// The rule for the character at character position `at` of word text: the
/// start rule for the first, the segment rule for every other.
const fn admit_word_char(at: usize, scalar: char) -> Result<(), WordTextRefusal> {
    match at {
        0 => admit_word_start(scalar),
        _ => admit_word_scalar(scalar),
    }
}

/// The admission of word text at run time, for [`WordText::new`]: nonempty,
/// its first character admitted by [`admit_word_start`] and every other by
/// [`admit_word_scalar`]. Returns the text with its nonempty proof, so
/// nothing re-checks it. Most word text is ASCII, which is checked byte by
/// byte without decoding (a byte offset is then a character position).
fn admit_word_text(text: &str) -> Result<crate::model::NonEmptyStr<'_>, WordTextRefusal> {
    let text = crate::model::NonEmptyStr::new(text)?;
    let written = text.as_str();
    if written.is_ascii() {
        written
            .bytes()
            .enumerate()
            .try_for_each(|(at, byte)| admit_word_char(at, char::from(byte)))?;
    } else {
        written
            .chars()
            .enumerate()
            .try_for_each(|(at, scalar)| admit_word_char(at, scalar))?;
    }
    Ok(text)
}

/// The same admission in a constant, for [`WordTextLiteral::new`]: the same
/// checks in the same order, decoding with [`scalar_at`] because `str::chars`
/// and `?` are unavailable in a `const fn`.
const fn admit_literal_word_text(
    text: &str,
) -> Result<crate::model::NonEmptyStr<'_>, WordTextRefusal> {
    let Ok(text) = crate::model::NonEmptyStr::new(text) else {
        return Err(WordTextRefusal::Empty);
    };
    let bytes = text.as_str().as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        let Some((scalar, length)) = scalar_at(bytes, at) else {
            return Err(WordTextRefusal::Reserved(char::REPLACEMENT_CHARACTER));
        };
        // `at` is a byte offset; only the first character sits at 0.
        if let Err(refusal) = admit_word_char(at, scalar) {
            return Err(refusal);
        }
        at += length;
    }
    Ok(text)
}

/// Word text checked when the program is compiled: built by
/// [`crate::word_text!`], which evaluates [`WordText::new`]'s own check in a
/// `const` item, so a literal holding a join does not compile. Converts to
/// [`WordText`] infallibly.
///
/// ```
/// use talkbank_model::{WordText, word_text};
///
/// assert_eq!(&*WordText::from(word_text!("hello")), "hello");
/// ```
///
/// ```compile_fail
/// const BAD: talkbank_model::WordTextLiteral = talkbank_model::word_text!("ice+cream");
/// ```
///
/// Nor is any character outside the word-segment class, such as a
/// bracket:
///
/// ```compile_fail
/// const BAD: talkbank_model::WordTextLiteral = talkbank_model::word_text!("dog[");
/// ```
///
/// Nor text beginning with the omission prefix `0`, which both parsers read
/// as an omission (`0ab` is the omitted word `ab`), though a `0` later in
/// the text is word text (`h0me`):
///
/// ```compile_fail
/// const BAD: talkbank_model::WordTextLiteral = talkbank_model::word_text!("0ab");
/// ```
///
/// ```
/// use talkbank_model::{WordText, word_text};
///
/// assert_eq!(&*WordText::from(word_text!("h0me")), "h0me");
/// ```
///
/// and the run-time admission, which JSON import uses, refuses it the same way:
///
/// ```
/// use talkbank_model::{WordText, WordTextRefusal};
///
/// assert_eq!(WordText::new("ca\\fe"), Err(WordTextRefusal::Reserved('\\')));
/// assert_eq!(WordText::new("dog."), Err(WordTextRefusal::Reserved('.')));
/// assert_eq!(WordText::new("0ab"), Err(WordTextRefusal::Start('0')));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WordTextLiteral(crate::model::NonEmptyStr<'static>);

impl WordTextLiteral {
    /// Admit a static text as word text. A `const fn`: in a constant,
    /// through [`crate::word_text!`], a refusal fails compilation.
    ///
    /// # Errors
    /// [`WordTextRefusal`], exactly as [`WordText::new`] refuses.
    pub const fn new(text: &'static str) -> Result<Self, WordTextRefusal> {
        match admit_literal_word_text(text) {
            Ok(text) => Ok(Self(text)),
            Err(refusal) => Err(refusal),
        }
    }
}

/// A [`WordTextLiteral`] checked at compile time: `word_text!("hello")`.
#[macro_export]
macro_rules! word_text {
    ($text:literal) => {{
        // The panic is evaluated only while compiling this constant: it is
        // how a refused literal becomes a compile error.
        #[allow(
            clippy::panic,
            reason = "const evaluation: a refused literal fails to compile"
        )]
        const LITERAL: $crate::WordTextLiteral = match $crate::WordTextLiteral::new($text) {
            Ok(literal) => literal,
            Err(_) => panic!(concat!("not admissible word text: ", $text)),
        };
        LITERAL
    }};
}

impl From<WordTextLiteral> for WordText {
    fn from(literal: WordTextLiteral) -> Self {
        Self(RecoveryText::NonEmpty(literal.0.into_owned()))
    }
}

/// Placeholder letters (the sanitizer's `worda`) are word text with no
/// refusal to handle: checked below when this crate compiles.
impl From<crate::model::AsciiLowercaseText> for WordText {
    fn from(text: crate::model::AsciiLowercaseText) -> Self {
        Self(RecoveryText::NonEmpty(text.as_non_empty().clone()))
    }
}

/// The proof behind `From<AsciiLowercaseText> for WordText`: every ASCII
/// lowercase letter is admitted word text. A registry change refusing one
/// fails the build.
const _: () = {
    let letters = crate::model::AsciiLowercase::ALL;
    let mut at = 0;
    while at < letters.len() {
        let letter = letters[at].as_char();
        let mut spelled = [0u8; 1];
        spelled[0] = letter as u8;
        let Ok(spelled) = core::str::from_utf8(&spelled) else {
            panic!("an ASCII letter is UTF-8");
        };
        assert!(
            admit_literal_word_text(spelled).is_ok(),
            "an ASCII lowercase letter must be admissible word text"
        );
        at += 1;
    }
};

impl TryFrom<&str> for WordText {
    type Error = WordTextRefusal;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

/// Read through the one admission: an empty string is the explicit recovery
/// state, as it always was, and every character `WordText::new` refuses is
/// refused.
impl<'de> Deserialize<'de> for WordText {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        if text.is_empty() {
            return Ok(Self(RecoveryText::Empty));
        }
        Self::new(text).map_err(serde::de::Error::custom)
    }
}

/// The schema admits what JSON import admits: the empty recovery string, or
/// a string holding no character outside the registry's word-segment class
/// and not beginning with a character only a segment's first position
/// refuses (the omission prefix `0`), the classes the admission reads.
impl JsonSchema for WordText {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "WordText".into()
    }
    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "type": "string",
            "description": "Plain text within a word: only characters of the word-segment class both parsers lex word text by, never beginning with the omission prefix 0. A join (+, _ or ~) is its own word item, @ begins a suffix, a shortening's parentheses are its own item, and terminators, brackets, CA marks, quotation marks, separators and controls are not word text.",
            "not": {
                "anyOf": [
                    { "pattern": crate::generated::symbol_sets::WORD_SEGMENT_FORBIDDEN_PATTERN },
                    { "pattern": crate::generated::symbol_sets::WORD_SEGMENT_FORBIDDEN_START_PATTERN }
                ]
            }
        })
    }
}

impl WordText {
    /// Borrow the admitted storage, including explicit empty recovery.
    pub(super) const fn recovery_text(&self) -> &RecoveryText {
        &self.0
    }

    pub(super) fn into_recovery_text(self) -> RecoveryText {
        self.0
    }

    /// This text followed by `next`: both are admitted, so their
    /// concatenation holds no refused character and needs no check. The
    /// route a generated word takes to join adjacent admitted runs.
    pub(crate) fn followed_by(&self, next: &Self) -> Self {
        match &self.0 {
            RecoveryText::NonEmpty(head) => {
                Self(RecoveryText::NonEmpty(head.with_suffix(next.0.as_str())))
            }
            RecoveryText::Empty => next.clone(),
        }
    }

    /// The explicit empty recovery state, for a word whose text a recovery
    /// observed as empty. Validation reports it.
    pub(super) const fn empty_recovery() -> Self {
        Self(RecoveryText::Empty)
    }

    /// Admit `text` as word text.
    ///
    /// # Errors
    ///
    /// [`WordTextRefusal`] when `text` is empty, holds a join (`+`, `_`,
    /// `~`) or a character outside the word-segment class, or begins with
    /// the omission prefix `0`.
    pub fn new(text: impl AsRef<str>) -> Result<Self, WordTextRefusal> {
        Ok(Self(RecoveryText::NonEmpty(
            admit_word_text(text.as_ref())?.into_owned(),
        )))
    }
}

impl std::ops::Deref for WordText {
    type Target = str;

    /// Borrows the observed text as `&str`.
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl AsRef<str> for WordText {
    /// Borrows the observed text as `&str`.
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl Validate for WordText {
    /// Enforces non-empty lexical text for plain `Text` word segments.
    fn validate(&self, context: &ValidationContext, errors: &impl ErrorSink) {
        let ctx = context
            .clone()
            .with_field_label("word text")
            .with_field_error_code(ErrorCode::EmptyWordContentText);
        self.0.validate(&ctx, errors);
    }
}

/// The phonetic transcription string of a `@u` special-form word.
///
/// Deliberately does NOT enforce a symbol inventory, matching the stance of
/// the `%pho` tier's `PhoWord`: IPA, legacy UNIBET (ASCII), and X-SAMPA
/// notations all pass. Strict phonetic-inventory constraints belong in
/// corpus- or project-specific validators, never here (maintainer ruling,
/// 2026-07-14, docs/design UNIBET modeling). Only non-emptiness is enforced.
#[derive(
    Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift,
)]
#[serde(transparent)]
pub struct WordPhonetic(RecoveryText);

impl From<crate::model::NonEmptyString> for WordPhonetic {
    fn from(text: crate::model::NonEmptyString) -> Self {
        Self(text.into())
    }
}

impl From<RecoveryText> for WordPhonetic {
    /// Retain phonetic text and its explicit recovery state.
    fn from(text: RecoveryText) -> Self {
        Self(text)
    }
}

impl TryFrom<&str> for WordPhonetic {
    type Error = crate::model::EmptyText;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl WordPhonetic {
    /// Borrow the admitted storage, including explicit empty recovery.
    pub(super) const fn recovery_text(&self) -> &RecoveryText {
        &self.0
    }

    pub(super) fn into_recovery_text(self) -> RecoveryText {
        self.0
    }

    /// This transcription followed by `next`, as one run: two phonetic
    /// leaves with nothing between them are written as one.
    pub(crate) fn followed_by(&self, next: &Self) -> Self {
        match &self.0 {
            RecoveryText::NonEmpty(head) => {
                Self(RecoveryText::NonEmpty(head.with_suffix(next.0.as_str())))
            }
            RecoveryText::Empty => next.clone(),
        }
    }

    /// Builds `WordPhonetic` when `text` is non-empty.
    ///
    /// # Errors
    ///
    /// [`crate::model::EmptyText`] if `text` is empty. Deserialization remains
    /// lenient, so values admitted through serde still require validation.
    pub fn new(text: impl AsRef<str>) -> Result<Self, crate::model::EmptyText> {
        RecoveryText::new(text).map(Self)
    }
}

impl std::ops::Deref for WordPhonetic {
    type Target = str;

    /// Borrows the inner non-empty phonetic string as `&str`.
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl AsRef<str> for WordPhonetic {
    /// Borrows the inner non-empty phonetic string as `&str`.
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl Validate for WordPhonetic {
    /// Enforces only non-emptiness: phonetic content is deliberately
    /// lenient (no symbol-inventory checks; see the type docs).
    fn validate(&self, context: &ValidationContext, errors: &impl ErrorSink) {
        let ctx = context
            .clone()
            .with_field_label("phonetic form")
            .with_field_error_code(ErrorCode::EmptyWordContentText);
        self.0.validate(&ctx, errors);
    }
}

/// A parenthesis of a shortening, an omitted sound (`(` and `)` in
/// `(be)cause`). The sound between the two is ordinary word items.
///
/// Its wire payload is an empty object; source locations are process-local.
///
/// # Reference
///
/// - [Shortenings](https://talkbank.org/0info/manuals/CHAT.html#Shortenings)
#[derive(
    Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift,
)]
#[serde(deny_unknown_fields)]
pub struct ShorteningMarker {
    /// Known source location; wire-decoded markers have no source location.
    #[serde(skip, default = "crate::Location::unlocated")]
    #[schemars(skip)]
    #[semantic_eq(skip)]
    location: crate::Location,
}

impl ShorteningMarker {
    /// A shortening parenthesis at `location`.
    pub fn new(location: impl Into<crate::Location>) -> Self {
        Self {
            location: location.into(),
        }
    }

    /// Returns the source location; wire-decoded markers are unlocated.
    #[must_use]
    pub const fn location(&self) -> crate::Location {
        self.location
    }
}

impl ShorteningMarker {
    /// A parenthesis read from JSON or built, whose source is unknown.
    #[must_use]
    pub const fn unlocated() -> Self {
        Self {
            location: crate::Location::Unlocated,
        }
    }
}

/// One item of a shortening's body: word text, or a linkage join between two
/// stretches of it (`(a_b)c`), the same join as a `_` outside a shortening.
#[derive(
    Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift,
)]
#[serde(tag = "type", content = "content", rename_all = "lowercase")]
pub enum ShorteningItem {
    /// Word text, omitted in speech and restored in the cleaned spelling.
    Text(WordText),
    /// A `_` joining two parts of the word.
    #[serde(rename = "linkage_marker")]
    Linkage(WordLinkageMarker),
}

impl ShorteningItem {
    /// The run this item belongs to: text is a run, a linkage delimits one.
    const fn run(&self) -> Option<super::LeafRun> {
        match self {
            Self::Text(_) => Some(super::LeafRun::Text),
            Self::Linkage(_) => None,
        }
    }

    /// Written word text as a body item.
    #[must_use]
    pub fn text(text: super::WrittenWordText) -> Self {
        Self::Text(text.into_leaf())
    }
}

impl WriteChat for ShorteningItem {
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        match self {
            Self::Text(text) => w.write_str(text),
            Self::Linkage(marker) => marker.write_chat(w),
        }
    }
}

/// A shortening (`(be)` in `(be)cause`): its opening parenthesis, a nonempty
/// body of [`ShorteningItem`]s and its closing parenthesis, as one word item.
/// The tree makes a well formed shortening the only kind there is: nothing
/// can store one parenthesis without the other, one shortening inside
/// another, or an empty one.
///
/// Its JSON is the body alone, an array of items; a parenthesis's source
/// location is process-local, so one read from JSON is unlocated.
#[derive(Clone, Debug, PartialEq, Eq, SemanticEq, SpanShift)]
pub struct WordShortening {
    #[semantic_eq(skip)]
    open: ShorteningMarker,
    body: crate::model::NonEmptyVec<ShorteningItem>,
    #[semantic_eq(skip)]
    close: ShorteningMarker,
}

impl WordShortening {
    /// A shortening from its parentheses and its body.
    ///
    /// # Errors
    /// [`super::AdjacentRunLeaves`] when two adjacent body items are both
    /// text: `(ab)` is one text run as written, so a body splitting it has
    /// no CHAT of its own (see [`super::WordContents`]).
    pub fn new(
        open: ShorteningMarker,
        body: crate::model::NonEmptyVec<ShorteningItem>,
        close: ShorteningMarker,
    ) -> Result<Self, super::AdjacentRunLeaves> {
        super::AdjacentRunLeaves::find(body.as_slice().iter().map(ShorteningItem::run))?;
        Ok(Self { open, body, close })
    }

    /// A shortening whose body is one item.
    #[must_use]
    pub fn single(open: ShorteningMarker, item: ShorteningItem, close: ShorteningMarker) -> Self {
        Self {
            open,
            body: crate::model::NonEmptyVec::new(item, []),
            close,
        }
    }

    /// A shortening from a producer's written body items, in order: a text
    /// item after a text item extends that run, as the two are one run as
    /// written.
    #[must_use]
    pub fn from_written(
        open: ShorteningMarker,
        first: ShorteningItem,
        rest: impl IntoIterator<Item = ShorteningItem>,
        close: ShorteningMarker,
    ) -> Self {
        let mut body = crate::model::NonEmptyVec::new(first, []);
        for item in rest {
            match (body.last_mut(), item) {
                (ShorteningItem::Text(run), ShorteningItem::Text(text)) => {
                    *run = run.followed_by(&text);
                }
                (_, item) => body.push(item),
            }
        }
        Self { open, body, close }
    }

    /// The opening parenthesis.
    #[must_use]
    pub const fn open(&self) -> &ShorteningMarker {
        &self.open
    }

    /// The body between the parentheses, nonempty.
    #[must_use]
    pub fn body(&self) -> &[ShorteningItem] {
        self.body.as_slice()
    }

    /// The closing parenthesis.
    #[must_use]
    pub const fn close(&self) -> &ShorteningMarker {
        &self.close
    }

    /// The body's items, consumed (the CA-omission edit keeps them as plain
    /// word items).
    pub(super) fn into_body(self) -> crate::model::NonEmptyVec<ShorteningItem> {
        self.body
    }
}

impl Serialize for WordShortening {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.body.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for WordShortening {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let body = crate::model::NonEmptyVec::<ShorteningItem>::deserialize(deserializer)?;
        Self::new(
            ShorteningMarker::unlocated(),
            body,
            ShorteningMarker::unlocated(),
        )
        .map_err(serde::de::Error::custom)
    }
}

/// The schema is the body: a nonempty array of text and linkage items.
impl JsonSchema for WordShortening {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "WordShortening".into()
    }
    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        <crate::model::NonEmptyVec<ShorteningItem>>::json_schema(generator)
    }
}

impl WriteChat for WordShortening {
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        w.write_char('(')?;
        for item in &self.body {
            item.write_chat(w)?;
        }
        w.write_char(')')
    }
}

impl Validate for WordShortening {
    /// Each body text is nonempty (E251); the tree holds the rest.
    fn validate(&self, context: &ValidationContext, errors: &impl ErrorSink) {
        for item in &self.body {
            match item {
                ShorteningItem::Text(text) => text.validate(context, errors),
                ShorteningItem::Linkage(marker) => marker.validate(context, errors),
            }
        }
    }
}

/// The type of word stress marker.
///
/// - `Primary` corresponds to the IPA primary stress symbol (`\u{02C8}`).
/// - `Secondary` corresponds to the IPA secondary stress symbol (`\u{02CC}`).
///
/// # Reference
///
/// - [Words](https://talkbank.org/0info/manuals/CHAT.html#Words)
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    Hash,
    Serialize,
    Deserialize,
    JsonSchema,
    SemanticEq,
    SpanShift,
)]
#[serde(rename_all = "snake_case")]
pub enum WordStressMarkerType {
    /// Primary stress (`\u{02C8}`).
    Primary,
    /// Secondary stress (`\u{02CC}`).
    Secondary,
}

/// A stress marker within a word (primary or secondary).
///
/// Stress markers indicate lexical stress on syllables. They are distinct from
/// CA prosodic elements and are not included in cleaned text.
///
/// # Reference
///
/// - [Words](https://talkbank.org/0info/manuals/CHAT.html#Words)
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    Hash,
    Serialize,
    Deserialize,
    JsonSchema,
    SemanticEq,
    SpanShift,
)]
pub struct WordStressMarker {
    /// The kind of stress (primary or secondary).
    pub marker_type: WordStressMarkerType,
    /// Source span for error reporting.
    #[serde(skip, default = "crate::Location::unlocated")]
    #[semantic_eq(skip)]
    #[schemars(skip)]
    pub location: crate::Location,
}

impl WordStressMarker {
    /// Builds a stress marker with no span metadata.
    pub fn new(location: impl Into<crate::Location>, marker_type: WordStressMarkerType) -> Self {
        Self {
            marker_type,
            location: location.into(),
        }
    }
}

impl WriteChat for WordStressMarker {
    /// Writes the primary (`ˈ`) or secondary (`ˌ`) stress marker.
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        match self.marker_type {
            WordStressMarkerType::Primary => w.write_char('\u{02C8}'),
            WordStressMarkerType::Secondary => w.write_char('\u{02CC}'),
        }
    }
}

impl Validate for WordStressMarker {
    /// Marker-level semantic checks are performed at word-structure validation time.
    fn validate(&self, _context: &ValidationContext, _errors: &impl ErrorSink) {}
}

/// Syllable lengthening marker (`:`) within a word.
///
/// Indicates that the preceding syllable is lengthened in speech (e.g., `bana:nas`).
/// Not included in cleaned text.
///
/// # Reference
///
/// - [Words](https://talkbank.org/0info/manuals/CHAT.html#Words)
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    Hash,
    Serialize,
    Deserialize,
    JsonSchema,
    SemanticEq,
    SpanShift,
)]
pub struct WordLengthening {
    /// Nonzero number of colons, bounded by source length rather than a byte.
    #[serde(
        default = "WordLengthening::default_count",
        skip_serializing_if = "WordLengthening::is_one"
    )]
    pub count: std::num::NonZeroUsize,
    /// Source span for error reporting.
    #[serde(skip, default = "crate::Location::unlocated")]
    #[semantic_eq(skip)]
    #[schemars(skip)]
    pub location: crate::Location,
}

impl WordLengthening {
    /// Builds a lengthening marker with count 1 and no span metadata.
    pub fn new(location: impl Into<crate::Location>) -> Self {
        Self {
            count: std::num::NonZeroUsize::MIN,
            location: location.into(),
        }
    }

    /// Builds a lengthening marker with a specific colon count.
    pub fn with_count(location: impl Into<crate::Location>, count: std::num::NonZeroUsize) -> Self {
        Self {
            count,
            location: location.into(),
        }
    }

    const fn default_count() -> std::num::NonZeroUsize {
        std::num::NonZeroUsize::MIN
    }
    const fn is_one(count: &std::num::NonZeroUsize) -> bool {
        count.get() == 1
    }
}

impl WriteChat for WordLengthening {
    /// Writes the syllable lengthening marker(s).
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        for _ in 0..self.count.get() {
            w.write_char(':')?;
        }
        Ok(())
    }
}

impl Validate for WordLengthening {
    /// Marker-level semantic checks are performed at word-structure validation time.
    fn validate(&self, _context: &ValidationContext, _errors: &impl ErrorSink) {}
}

/// Pause between syllables (`^`) within a word.
///
/// Indicates a noticeable pause between syllables (e.g., `o^ver`).
/// Not included in cleaned text.
///
/// # Reference
///
/// - [Words](https://talkbank.org/0info/manuals/CHAT.html#Words)
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    Hash,
    Serialize,
    Deserialize,
    JsonSchema,
    SemanticEq,
    SpanShift,
)]
pub struct WordSyllablePause {
    /// Source span for error reporting.
    #[serde(skip, default = "crate::Location::unlocated")]
    #[semantic_eq(skip)]
    #[schemars(skip)]
    pub location: crate::Location,
}

impl WordSyllablePause {
    /// Builds a syllable-pause marker with no span metadata.
    pub fn new(location: impl Into<crate::Location>) -> Self {
        Self {
            location: location.into(),
        }
    }
}

impl WriteChat for WordSyllablePause {
    /// Writes the syllable pause marker (`^`).
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        w.write_char('^')
    }
}

impl Validate for WordSyllablePause {
    /// Marker-level semantic checks are performed at word-structure validation time.
    fn validate(&self, _context: &ValidationContext, _errors: &impl ErrorSink) {}
}

/// Compound marker (+) indicating word-internal compound boundary.
///
/// This marker separates components within a compound word (e.g., `ice+cream`, `wai4+yu3`).
/// It is metadata about word structure and is NOT included in `cleaned_text`.
///
/// # CHAT Format Reference
///
/// - [Compounds](https://talkbank.org/0info/manuals/CHAT.html#Compounds)
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    Hash,
    Serialize,
    Deserialize,
    JsonSchema,
    SemanticEq,
    SpanShift,
)]
pub struct WordCompoundMarker {
    /// Source span for error reporting.
    #[serde(skip, default = "crate::Location::unlocated")]
    #[semantic_eq(skip)]
    #[schemars(skip)]
    pub location: crate::Location,
}

impl WordCompoundMarker {
    /// Builds a compound-boundary marker with no span metadata.
    pub fn new(location: impl Into<crate::Location>) -> Self {
        Self {
            location: location.into(),
        }
    }
}

impl WriteChat for WordCompoundMarker {
    /// Writes the compound boundary marker (`+`).
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        w.write_char('+')
    }
}

impl Validate for WordCompoundMarker {
    /// Marker-level semantic checks are performed at word-structure validation time.
    fn validate(&self, _context: &ValidationContext, _errors: &impl ErrorSink) {}
}

/// Clitic boundary marker (`~`).
///
/// Marks morphological clitic attachment within a word on the main tier.
/// Common in Arabic (`le~ha`, `bba~hum`), Spanish (`nin~o`), and other languages.
/// NOT included in `cleaned_text`.
///
/// Reference: <https://talkbank.org/0info/manuals/CHAT.html#Clitics>
#[derive(
    Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift,
)]
pub struct WordCliticBoundary {
    /// Source span for error reporting.
    #[serde(skip, default = "crate::Location::unlocated")]
    #[semantic_eq(skip)]
    #[schemars(skip)]
    pub location: crate::Location,
}

impl WordCliticBoundary {
    /// Builds a clitic boundary marker with no span metadata.
    pub fn new(location: impl Into<crate::Location>) -> Self {
        Self {
            location: location.into(),
        }
    }
}

impl WriteChat for WordCliticBoundary {
    /// Writes the clitic boundary marker (`~`).
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        w.write_char('~')
    }
}

impl Validate for WordCliticBoundary {
    /// Marker-level semantic checks are performed at word-structure validation time.
    fn validate(&self, _context: &ValidationContext, _errors: &impl ErrorSink) {}
}

/// Linkage marker (`_`).
///
/// Joins the parts of one word on the main tier: a linkage (`Santa_Claus`,
/// `Green_Eggs_and_Ham`), an irregular combination (`how_about`) or a
/// spelled acronym (`c_d`). Included in `cleaned_text`, which keeps a
/// linkage one token.
///
/// Reference: <https://talkbank.org/0info/manuals/CHAT.html#Compounds_and_Linkages>
#[derive(
    Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift,
)]
pub struct WordLinkageMarker {
    /// Source span for error reporting.
    #[serde(skip, default = "crate::Location::unlocated")]
    #[semantic_eq(skip)]
    #[schemars(skip)]
    pub location: crate::Location,
}

impl WordLinkageMarker {
    /// Builds a linkage marker at `location`.
    pub fn new(location: impl Into<crate::Location>) -> Self {
        Self {
            location: location.into(),
        }
    }
}

impl WriteChat for WordLinkageMarker {
    /// Writes the linkage marker (`_`).
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        w.write_char('_')
    }
}

impl Validate for WordLinkageMarker {
    /// Marker-level semantic checks are performed at word-structure validation time.
    fn validate(&self, _context: &ValidationContext, _errors: &impl ErrorSink) {}
}

/// Marker for underline begin/end control characters.
///
/// Its wire payload is an empty object; source locations are process-local.
/// Reference: <https://talkbank.org/0info/manuals/CHAT.html#Word_Tier>
#[derive(
    Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift,
)]
#[serde(deny_unknown_fields)]
pub struct UnderlineMarker {
    /// Known source location; wire-decoded markers have no source location.
    #[serde(skip, default = "crate::Location::unlocated")]
    #[schemars(skip)]
    #[semantic_eq(skip)]
    location: crate::Location,
}

impl UnderlineMarker {
    /// Builds an underline marker whose source location is unknown.
    pub fn new(location: impl Into<crate::Location>) -> Self {
        Self {
            location: location.into(),
        }
    }

    /// Returns the source location; wire-decoded markers are unlocated.
    #[must_use]
    pub const fn location(&self) -> crate::Location {
        self.location
    }
}

impl Validate for UnderlineMarker {
    /// Underline marker pairing is validated at utterance-level structure checks.
    fn validate(&self, _context: &ValidationContext, _errors: &impl ErrorSink) {}
}

#[cfg(test)]
mod underline_wire_tests {
    use super::UnderlineMarker;
    /// Guards: Underline JSON accepts an empty object and refuses null or injected locations.
    /// Kind: wire
    /// Not a type: `UnderlineMarker` has one closed empty-object wire payload and unlocated imported
    ///   provenance. External JSON must honor the marker's closed shape before a typed marker is
    ///   created.
    /// State: none
    /// Concurrency: none
    #[test]
    fn underline_wire_accepts_one_object_shape() -> Result<(), Box<dyn std::error::Error>> {
        let marker: UnderlineMarker =
            serde_json::from_str("{}").map_err(|error| format!("marker object: {error:?}"))?;
        assert!(marker.location().span().is_none());
        assert_eq!(
            serde_json::to_string(&marker).map_err(|error| format!("marker wire: {error:?}"))?,
            "{}"
        );
        for source in ["null", "{\"location\":0}"] {
            assert!(serde_json::from_str::<UnderlineMarker>(source).is_err());
        }
        Ok(())
    }
}

#[cfg(test)]
mod word_text_admission_tests {
    use super::{WordText, WordTextRefusal};
    use crate::model::content::word::Join;

    /// Guards: Word text refuses each join and every other character outside the parsers'
    ///   word-segment class, and a first character outside their segment-start class (the
    ///   omission prefix `0`), by run-time admission and by JSON import, while JSON keeps an
    ///   empty text as the explicit recovery state (a built word once held `[`, `.` or `<` that
    ///   the writer then wrote as other syntax, and `0ab`, which both parsers read back as an
    ///   omission).
    /// Kind: wire
    /// Not a type: `WordText` has one admission shared with its compile-time literal; this is the
    ///   run-time route and the external JSON bytes, which arrive as strings before any proof.
    /// State: none
    /// Concurrency: none
    #[test]
    fn word_text_refuses_non_segment_characters_on_every_route()
    -> Result<(), Box<dyn std::error::Error>> {
        for (text, join) in [
            ("ice+cream", Join::Compound),
            ("Santa_Claus", Join::Linkage),
            ("le~ha", Join::Clitic),
        ] {
            assert_eq!(WordText::new(text), Err(WordTextRefusal::Join(join)));
            assert!(serde_json::from_str::<WordText>(&format!("\"{text}\"")).is_err());
        }
        assert_eq!(WordText::new(""), Err(WordTextRefusal::Empty));
        let recovered: WordText = serde_json::from_str("\"\"")?;
        assert_eq!(&*recovered, "");
        // Outside the word-segment class: a character that marks structure,
        // ends or annotates a word, a CA mark, a separator. A `@u` word's
        // `tʃɛ:` is a phonetic form, never word text.
        for (text, refused) in [
            ("dog[", '['),
            ("<dog", '<'),
            ("3.5", '.'),
            ("dog?", '?'),
            ("1,000", ','),
            ("\u{2308}dog", '\u{2308}'),
            ("&dog", '&'),
            ("dog@q", '@'),
            ("(dog", '('),
            ("ca\\fe", '\\'),
            ("two words", ' '),
            ("t\u{283}\u{25B}:", ':'),
        ] {
            assert_eq!(WordText::new(text), Err(WordTextRefusal::Reserved(refused)));
            let wire = serde_json::to_string(text)?;
            assert!(serde_json::from_str::<WordText>(&wire).is_err(), "{text}");
        }
        // A segment never begins with the omission prefix; a later `0`, or
        // a segment beginning with another digit, is word text.
        assert_eq!(WordText::new("0ab"), Err(WordTextRefusal::Start('0')));
        assert_eq!(WordText::new("0"), Err(WordTextRefusal::Start('0')));
        assert!(serde_json::from_str::<WordText>("\"0ab\"").is_err());
        for admitted in [
            "and/or",
            "re-do",
            "'cause",
            "caf\u{E9}",
            "\u{4F60}\u{597D}",
            "h0me",
            "200",
        ] {
            assert_eq!(&*WordText::new(admitted)?, admitted);
        }
        Ok(())
    }
}

#[cfg(test)]
mod shortening_wire_tests {
    use super::{ShorteningItem, ShorteningMarker, WordContent, WordShortening, WordText};
    use crate::model::{NonEmptyVec, WordLinkageMarker};

    /// Guards: Written shortening pieces merge adjacent text without merging across linkage.
    /// Kind: contract
    /// Not a type: NonEmptyVec supplies the final item, but producer-supplied piece boundaries
    ///   and their normalized spelling are runtime input to the constructor.
    /// State: none
    /// Concurrency: none
    #[test]
    fn written_shortening_normalizes_text_runs_without_crossing_linkage() {
        let location = crate::Location::Unlocated;
        let item = |text| ShorteningItem::Text(WordText::from(text));
        let shortening = WordShortening::from_written(
            ShorteningMarker::new(location),
            item(crate::word_text!("a")),
            [
                item(crate::word_text!("b")),
                ShorteningItem::Linkage(WordLinkageMarker::new(location)),
                item(crate::word_text!("c")),
                item(crate::word_text!("d")),
            ],
            ShorteningMarker::new(location),
        );
        assert_eq!(
            shortening.body(),
            [
                item(crate::word_text!("ab")),
                ShorteningItem::Linkage(WordLinkageMarker::new(location)),
                item(crate::word_text!("cd")),
            ]
        );
    }

    /// Guards: a shortening's JSON is its body alone, read back to the same shortening with
    ///   unlocated parentheses; an empty body, and a body splitting one text run into two
    ///   items, are refused on import.
    /// Kind: wire
    /// Not a type: `WordShortening` cannot be built unpaired, nested, empty or with a split
    ///   run; this is the custom serde boundary that external JSON bytes cross before any of
    ///   that holds.
    /// State: none
    /// Concurrency: none
    #[test]
    fn shortening_json_is_its_nonempty_body() -> Result<(), Box<dyn std::error::Error>> {
        let unlocated = crate::Location::Unlocated;
        let shortening = WordContent::Shortening(WordShortening::new(
            ShorteningMarker::new(unlocated),
            NonEmptyVec::new(
                ShorteningItem::Text(WordText::from(crate::word_text!("a"))),
                [
                    ShorteningItem::Linkage(WordLinkageMarker::new(unlocated)),
                    ShorteningItem::Text(WordText::from(crate::word_text!("b"))),
                ],
            ),
            ShorteningMarker::new(unlocated),
        )?);
        let wire = serde_json::to_value(&shortening)?;
        assert_eq!(wire["type"], "shortening");
        assert_eq!(wire["content"].as_array().map(Vec::len), Some(3));
        assert_eq!(serde_json::from_value::<WordContent>(wire)?, shortening);
        let empty = serde_json::json!({"type": "shortening", "content": []});
        assert!(serde_json::from_value::<WordContent>(empty).is_err());
        let split = serde_json::json!({"type": "shortening", "content": [
            {"type": "text", "content": "a"},
            {"type": "text", "content": "b"},
        ]});
        assert!(serde_json::from_value::<WordContent>(split).is_err());
        Ok(())
    }
}

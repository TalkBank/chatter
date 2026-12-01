//! Word timing tier (`%wor`) with word-level timing annotations.
//!
//! The %wor tier provides word-level timing information. It is a **flat** list
//! of items, primarily words, each optionally paired with a timing bullet,
//! plus untimed tag-marker separators (comma `,`, tag `„`, vocative `‡`).
//! A written `xxx`, `yyy` or `www` is its own item kind: the optional slot
//! of an untranscribed stretch, never a word.
//! Unlike the main tier, %wor never contains groups, annotations, replacements,
//! or events.
//!
//! # Format
//!
//! ```text
//! %wor: [- lang]? (word •start_end•? | (xxx|yyy|www) •start_end•? | separator)* terminator
//! ```
//!
//! # Examples
//!
//! ```text
//! *CHI:    I want cookies .
//! %wor:    I 1000_1200 want 1200_1400 cookies 1400_1800 .
//!
//! *CHI:    he's in the water , too .
//! %wor:    he's 307628_307788 in 307848_307948 the 307948_308008 water 308028_308248 , too 308429_308929 .
//!
//! *CHI:    [- eng] religious studies .
//! %wor:    [- eng] religious 53335_53415 studies 53415_53676 .
//! ```
//!
//! # Reference
//!
//! - [CHAT Manual: Word Tier](https://talkbank.org/0info/manuals/CHAT.html#Word_Tier)

use crate::model::content::word::{UntranscribedStretch, Word};
use crate::model::{Bullet, LanguageCode, Separator, Terminator, UntranscribedStatus};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::ops::Deref;
use talkbank_derive::{SemanticEq, SpanShift};

/// The three standalone separator glyphs admitted on a word timing tier.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift,
)]
pub enum WorSeparator {
    /// Comma.
    #[serde(rename = ",")]
    Comma,
    /// Tag satellite marker.
    #[serde(rename = "„")]
    Tag,
    /// Vocative marker.
    #[serde(rename = "‡")]
    Vocative,
}

impl WorSeparator {
    /// Observe a timing-tier separator and its original main-tier location.
    pub(crate) const fn from_main(separator: &Separator) -> Option<(Self, crate::Location)> {
        match *separator {
            Separator::Comma { location } => Some((Self::Comma, location)),
            Separator::Tag { location } => Some((Self::Tag, location)),
            Separator::Vocative { location } => Some((Self::Vocative, location)),
            Separator::Semicolon { .. }
            | Separator::Colon { .. }
            | Separator::CaContinuation { .. }
            | Separator::UnmarkedEnding { .. }
            | Separator::Uptake { .. }
            | Separator::CaNoBreak { .. }
            | Separator::CaTechnicalBreak { .. }
            | Separator::RisingToHigh { .. }
            | Separator::RisingToMid { .. }
            | Separator::Level { .. }
            | Separator::FallingToMid { .. }
            | Separator::FallingToLow { .. } => None,
        }
    }

    /// The canonical glyph written in CHAT and JSON.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Comma => ",",
            Self::Tag => "„",
            Self::Vocative => "‡",
        }
    }
}

/// A single item in a %wor tier: a timed word, the optional slot of an
/// untranscribed stretch (`xxx`, `yyy` or `www`), or an untimed tag-marker
/// separator.
///
/// A written `xxx`, `yyy` or `www` is never [`WorItem::Word`]: a [`WorWord`] is made only by
/// [`WorItem::from_word`], which both parsers, JSON import,
/// [`WorTier::from_words`] and generation use, so a consumer matching on
/// this enum meets the stretch as its own variant and cannot read it as a
/// word.
///
/// Tag-marker separators (comma `,`, tag `„`, vocative `‡`) appear in %wor
/// between timed words. They correspond to `cm|cm`, `end|end`, and `beg|beg`
/// in %mor. They are never timed and do not count toward alignment with the
/// main tier's word slots.
///
/// # Word Text Is Corroboration, Not Lexical Authority
///
/// The word text exists solely for:
/// - Human readability when viewing CHAT files
/// - Canonical lexical-correspondence diagnostics
/// - CHAT format serialization compliance
///
/// **The word text is NOT used for:**
/// - Forced alignment (uses main tier words)
/// - Morphosyntax processing (uses main tier words)
/// - Lexical identity (always comes from the typed main tier)
///
/// **Current convention**: `generate_wor_tier()` copies `cleaned_text` from
/// main-tier words. Timing consumers may compare a parsed `%wor` sequence with
/// that canonical generated sequence to refuse unsafe positional reuse after a
/// same-count edit. A different display convention therefore requires a new,
/// explicitly named correspondence policy. It cannot change silently.
///
/// **What matters**: The `inline_bullet` field on each word, which contains
/// the actual timing data (`start_ms`, `end_ms`). This is parsed, stored, and
/// used for all timing-related operations.
///
/// # Reference
///
/// - [Word tier](https://talkbank.org/0info/manuals/CHAT.html#Word_Tier)
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema, SemanticEq, SpanShift)]
#[serde(tag = "kind")]
pub enum WorItem {
    /// A word with optional timing bullet.
    ///
    /// The `Word.cleaned_text` and `Word.raw_text` fields are display material
    /// and optional lexical corroboration. They never replace main-tier lexical
    /// identity. Timing data remains in `Word.inline_bullet`.
    #[serde(rename = "word")]
    Word(WorWord),

    /// A written `xxx`, `yyy` or `www`: the slot of an untranscribed
    /// stretch of the main tier. The stretch's `kind()` says which.
    ///
    /// The slot is optional: a tier may omit it, and most do. When present
    /// it binds to the main tier's marker of the same kind at that position, and its bullet
    /// (the word's `inline_bullet`) is the time of that stretch, measured or
    /// estimated. It is not a word: [`WorTier::words`] and
    /// [`WorTier::word_count`] never include it, and its time is read only
    /// through this variant or [`WorTier::untranscribed_stretches`]. The
    /// item keeps the marker as written, with any form or language marker
    /// and part-of-speech tag, so it writes back unchanged.
    #[serde(rename = "untranscribed")]
    Untranscribed(UntranscribedStretch<Box<Word>>),

    /// An untimed tag-marker separator (`,`, `„`, or `‡`).
    #[serde(rename = "separator")]
    Separator {
        /// The admitted separator glyph.
        #[serde(rename = "text")]
        marker: WorSeparator,

        /// Source span for error reporting.
        #[serde(skip, default = "crate::Location::unlocated")]
        #[schemars(skip)]
        location: crate::Location,
    },
}

/// A lexical word of a `%wor` tier: any written word that is not the slot
/// of an untranscribed stretch.
///
/// Read the word through `Deref` (`item_word.cleaned_text()`,
/// `item_word.inline_bullet`), or take it with [`Self::into_word`]. There
/// is no public constructor and no mutable access: the only way to make
/// one is [`WorItem::from_word`], which sends an `xxx`, `yyy` or `www` to
/// [`WorItem::Untranscribed`] instead, and a tier's words are changed
/// through [`WorTier::rewrite_words`], which admits each result again.
///
/// ```compile_fail,E0423
/// use talkbank_model::dependent_tier::WorWord;
/// use talkbank_model::model::Word;
/// fn forge(word: Word) -> WorWord {
///     WorWord(Box::new(word))
/// }
/// ```
#[derive(Clone, Debug, PartialEq, Serialize, SemanticEq, SpanShift)]
#[serde(transparent)]
pub struct WorWord(Box<Word>);

/// On the wire a `%wor` word is the word: the schema names no second type.
impl JsonSchema for WorWord {
    fn inline_schema() -> bool {
        Word::inline_schema()
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        Word::schema_name()
    }

    fn schema_id() -> std::borrow::Cow<'static, str> {
        Word::schema_id()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        Word::json_schema(generator)
    }
}

impl WorWord {
    /// Take the word out of the tier item.
    #[must_use]
    pub fn into_word(self) -> Word {
        *self.0
    }
}

impl Deref for WorWord {
    type Target = Word;

    fn deref(&self) -> &Word {
        &self.0
    }
}

/// The JSON shape of an item before admission. A `word` entry is admitted
/// as whichever item its word is, so an export written before the stretch
/// item existed, which holds `xxx`, `yyy` or `www` as a word, reads as the
/// stretch. `unintelligible` is the name one development build wrote for
/// the stretch entry and reads the same.
#[derive(Deserialize)]
#[serde(tag = "kind")]
enum WorItemWire {
    #[serde(rename = "word")]
    Word(Box<Word>),
    #[serde(rename = "untranscribed", alias = "unintelligible")]
    Untranscribed(Box<Word>),
    #[serde(rename = "separator")]
    Separator {
        #[serde(rename = "text")]
        marker: WorSeparator,
    },
}

/// An `untranscribed` entry whose word is not `xxx`, `yyy` or `www`.
#[derive(Debug, thiserror::Error)]
#[error("a %wor `untranscribed` item must hold `xxx`, `yyy` or `www`, found `{found}`")]
pub struct NotAnUntranscribedStretch {
    found: String,
}

/// Every imported item passes [`WorItem::from_word`]'s admission.
impl<'de> Deserialize<'de> for WorItem {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::try_from(WorItemWire::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}

impl TryFrom<WorItemWire> for WorItem {
    type Error = NotAnUntranscribedStretch;

    fn try_from(wire: WorItemWire) -> Result<Self, Self::Error> {
        match wire {
            WorItemWire::Word(word) => Ok(Self::admit(word)),
            WorItemWire::Untranscribed(word) => match Self::admit(word) {
                Self::Word(word) => Err(NotAnUntranscribedStretch {
                    found: word.raw_text(),
                }),
                stretch @ (Self::Untranscribed(_) | Self::Separator { .. }) => Ok(stretch),
            },
            WorItemWire::Separator { marker } => Ok(Self::Separator {
                marker,
                location: crate::Location::Unlocated,
            }),
        }
    }
}

impl WorItem {
    /// Admit one written `%wor` word as the item it is.
    ///
    /// The one decision, for both parsers, JSON and generated tiers, of
    /// whether a written word is a lexical word or the slot of an
    /// untranscribed stretch. It asks [`UntranscribedStretch::admit`], the
    /// same test the main tier's membership policy uses, so the two tiers
    /// cannot disagree: `xxx`, `yyy`, `www`, `xxx@s:spa` and `yyy$n` are
    /// stretches on both. Either item keeps the
    /// whole word as written.
    #[must_use]
    pub fn from_word(word: Word) -> Self {
        Self::admit(Box::new(word))
    }

    fn admit(word: Box<Word>) -> Self {
        match UntranscribedStretch::admit(word) {
            Ok(stretch) => Self::Untranscribed(stretch),
            Err(word) => Self::Word(WorWord(word)),
        }
    }

    /// Returns a reference to the inner `Word` if this is a `WorItem::Word`.
    ///
    /// This helper is used by `%wor` alignment code to skip untimed separators
    /// and untranscribed stretches without cloning item payloads.
    #[must_use]
    pub fn as_word(&self) -> Option<&Word> {
        match self {
            Self::Word(word) => Some(word),
            Self::Untranscribed(_) | Self::Separator { .. } => None,
        }
    }

    /// The word this item wrote, lexical or a marker; a separator wrote none.
    fn written_word(&self) -> Option<&Word> {
        match self {
            Self::Word(word) => Some(word),
            Self::Untranscribed(stretch) => Some(stretch.word()),
            Self::Separator { .. } => None,
        }
    }

    /// The bullet this item records, whichever kind of slot holds it.
    fn bullet(&self) -> Option<&Bullet> {
        self.written_word()?.inline_bullet.as_ref()
    }
}

/// One slot-bearing item of a written `%wor` tier, as placement reads it.
#[derive(Clone, Copy, Debug)]
pub(crate) enum WorRecordedSlot<'tier> {
    /// A lexical word and its optional bullet.
    Word(&'tier Word),
    /// A written marker, which kind it is, and the time recorded for its
    /// stretch.
    Untranscribed(UntranscribedStatus, Option<&'tier Bullet>),
}

/// Flat %wor tier: a list of `WorItem`s (words and separators) with a terminator.
///
/// Words carry `inline_bullet` set to a `Bullet` if an inline bullet followed
/// them in the source, or `None` if not. `%wor` has no tier-level bullet:
/// timing belongs to individual word entries.
/// A written `xxx`, `yyy` or `www` is [`WorItem::Untranscribed`], holding the time of that
/// stretch; it is not a word and is not counted for alignment.
/// Separators are always untimed and not counted for alignment.
///
/// This model is intentionally simple. Unlike the main tier, %wor tiers
/// do not contain groups, annotations, events, or nested structures.
/// Use `words()` to iterate only over `Word` items for alignment purposes.
///
/// # Word Text Is Corroboration, Not Authority
///
/// Generation remains one-way:
/// ```text
/// Main tier AST
///   ↓
/// generate_wor_tier() copies {cleaned_text, inline_bullet}
///   ↓
/// WorTier AST
///   ↓
/// write_chat() serializes to CHAT format
///   ↓
/// %wor: word 1000_1200 another 1200_1500 .
///       ^^^^ canonical display token
///            ^^^^^^^^^^^ REAL DATA (timing)
/// ```
///
/// When we parse a CHAT file with %wor tiers back:
/// 1. Parser builds a `WorTier` AST and retains its display tokens
/// 2. Timing consumers bind the tier to a typed main-tier projection
/// 3. Count drift prevents positional comparison without invalidating CHAT
/// 4. Canonical token drift prevents positional timing recovery
/// 5. Only corroborated slots expose timing from `inline_bullet`
///
/// **What this means**:
/// - Main-tier words remain the only lexical authority
/// - `%wor` text can refuse reuse but cannot supply replacement lexical data
/// - Newly generated tiers use the named `cleaned_text` convention
/// - Serialization preserves parsed word structure; it does not regenerate it
/// - Timing itself comes only from `inline_bullet`
///
/// See: `book/src/architecture/wor-timing.md` for comprehensive analysis.
///
/// # References
///
/// - [Word tier](https://talkbank.org/0info/manuals/CHAT.html#Word_Tier)
/// - [Media bullets](https://talkbank.org/0info/manuals/CHAT.html#Bullets)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift)]
pub struct WorTier {
    /// Optional language code (e.g., `[- spa]`)
    pub language_code: Option<LanguageCode>,

    /// Flat list of items: words with timing, untranscribed stretches and
    /// untimed tag-marker separators.
    pub items: Vec<WorItem>,

    /// Terminator punctuation (`.`, `?`, `!`, etc.)
    pub terminator: Option<Terminator>,

    /// Source span for error reporting (not serialized to JSON)
    #[serde(skip, default = "crate::Location::unlocated")]
    #[schemars(skip)]
    pub location: crate::Location,
}

/// Presence of an actual timing bullet on a typed `%wor` tier.
///
/// This state is deliberately independent of main-tier correspondence. Equal
/// word counts do not create timing evidence, and count drift does not erase a
/// bullet that is physically present in CHAT.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorTimingEvidence<'tier> {
    /// No word-level bullet is present.
    Absent,
    /// A real parsed or generated bullet is present.
    Recorded(RecordedWorTiming<'tier>),
}

/// First recorded timing bullet found on a typed `%wor` tier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecordedWorTiming<'tier> {
    bullet: &'tier Bullet,
}

impl<'tier> RecordedWorTiming<'tier> {
    /// Bullet that supplies the timing observation.
    #[must_use]
    pub const fn bullet(self) -> &'tier Bullet {
        self.bullet
    }
}

impl WorTier {
    /// Create a new word timing tier from a list of items.
    ///
    /// This constructor keeps item ordering unchanged, because timing alignment
    /// and serialization both depend on original sequence.
    pub fn new(location: impl Into<crate::Location>, items: Vec<WorItem>) -> Self {
        Self {
            language_code: None,
            items,
            terminator: None,
            location: location.into(),
        }
    }

    /// Create a new word timing tier from a list of words (no separators).
    ///
    /// This is a convenience for generated tiers where every slot is a word.
    /// Separator-bearing tiers should use [`Self::new`] with explicit `WorItem`s.
    pub fn from_words(location: impl Into<crate::Location>, words: Vec<Word>) -> Self {
        Self::new(
            location,
            words.into_iter().map(WorItem::from_word).collect(),
        )
    }

    /// Replace every lexical word with what `rewrite` returns for it, in
    /// tier order, leaving untranscribed stretches and separators as
    /// written.
    ///
    /// This is the one way to change a tier's words in place. Each result
    /// is admitted again through [`WorItem::from_word`], so a rewrite that
    /// spells `xxx`, `yyy` or `www` yields a stretch item, never a word
    /// holding one.
    pub fn rewrite_words(&mut self, mut rewrite: impl FnMut(Word) -> Word) {
        self.items = std::mem::take(&mut self.items)
            .into_iter()
            .map(|item| match item {
                WorItem::Word(word) => WorItem::from_word(rewrite(word.into_word())),
                WorItem::Untranscribed(_) | WorItem::Separator { .. } => item,
            })
            .collect();
    }

    /// Iterate over only the `Word` items (skipping separators).
    ///
    /// Use this for alignment counting, separators are not alignable.
    ///
    /// **RESTRICTED**: Used for timing extraction, canonical lexical
    /// corroboration, and TextGrid export. Lexical processing still uses the
    /// main tier.
    pub fn words(&self) -> impl Iterator<Item = &Word> {
        self.items.iter().filter_map(WorItem::as_word)
    }

    /// The time recorded for each written `xxx`, `yyy` or `www`, in tier
    /// order: `None` for a slot written without a bullet. Match
    /// [`WorItem::Untranscribed`] for the stretch's kind and written word.
    ///
    /// These are times of untranscribed stretches, never of words; no
    /// stretch appears in [`Self::words`] or [`Self::word_count`].
    pub fn untranscribed_stretches(&self) -> impl Iterator<Item = Option<&Bullet>> {
        self.items.iter().filter_map(|item| match item {
            WorItem::Untranscribed(stretch) => Some(stretch.bullet()),
            WorItem::Word(_) | WorItem::Separator { .. } => None,
        })
    }

    /// Every slot-bearing item in tier order, for positional placement.
    pub(crate) fn recorded_slots(&self) -> impl Iterator<Item = WorRecordedSlot<'_>> {
        self.items.iter().filter_map(|item| match item {
            WorItem::Word(word) => Some(WorRecordedSlot::Word(word)),
            WorItem::Untranscribed(stretch) => Some(WorRecordedSlot::Untranscribed(
                stretch.kind(),
                stretch.bullet(),
            )),
            WorItem::Separator { .. } => None,
        })
    }

    /// Reject each recorded bullet, on a word or on an unintelligible
    /// stretch, whose end is at or before its start (`E362`).
    /// Overlapping and out-of-order word bullets are legal, and
    /// untimed words remain legitimate partial alignment.
    pub(crate) fn validate_word_intervals(&self, errors: &impl crate::ErrorSink) {
        for bullet in self.items.iter().filter_map(WorItem::bullet) {
            crate::validation::check_word_interval(bullet, errors);
        }
    }

    /// Count of words only (excludes separators and unintelligible
    /// stretches). Used for alignment.
    ///
    /// This is `words().count()`: a written `xxx`, `yyy` or `www` is no
    /// word, timed or not.
    #[must_use]
    pub fn word_count(&self) -> usize {
        self.words().count()
    }

    /// Return whether this tier contains an actual recorded timing bullet.
    ///
    /// The operation inspects the typed tier directly. It never substitutes a
    /// word-count relationship for timing evidence.
    #[must_use]
    pub fn timing_evidence(&self) -> WorTimingEvidence<'_> {
        match self.items.iter().find_map(WorItem::bullet) {
            Some(bullet) => WorTimingEvidence::Recorded(RecordedWorTiming { bullet }),
            None => WorTimingEvidence::Absent,
        }
    }

    /// Create with terminator.
    ///
    /// The terminator is optional so callers can represent partial `%wor`
    /// payloads during intermediate processing.
    #[must_use]
    pub const fn with_terminator(mut self, terminator: Option<Terminator>) -> Self {
        self.terminator = terminator;
        self
    }

    /// Set the language code (builder pattern).
    ///
    /// Language tags affect serialization only; timing data still comes from
    /// per-word inline bullets.
    #[must_use]
    pub fn with_language_code(mut self, language_code: Option<LanguageCode>) -> Self {
        self.language_code = language_code;
        self
    }
}

impl crate::model::WriteChat for WorTier {
    /// Serializes `%wor` items, inline timing bullets, and an optional terminator.
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        w.write_str("%wor:\t")?;

        // Language code
        if let Some(ref lc) = self.language_code {
            {
                w.write_str("[- ")?;
                crate::model::WriteChat::write_chat(&lc.as_str(), w)?;
                w.write_str("] ")
            }?;
        }

        // Items: words with optional timing bullets, and separators.
        // The word's first-class inline bullet is the only `%wor` timing
        // surface; correspondence metadata does not synthesize timing.
        for (i, item) in self.items.iter().enumerate() {
            if i > 0 {
                w.write_char(' ')?;
            }
            match item {
                WorItem::Separator { marker, .. } => w.write_str(marker.as_str())?,
                WorItem::Word(_) | WorItem::Untranscribed(_) => {}
            }
            if let Some(word) = item.written_word() {
                // Generation already constructs canonical display words.
                // A parsed tier can retain shortening, compound and marker
                // structure; serializing it must not flatten that evidence.
                // A written marker is kept whole too, so it writes the same way.
                word.write_chat(w)?;
                if let Some(ref bullet) = word.inline_bullet {
                    w.write_char(' ')?;
                    bullet.write_chat(w)?;
                }
            }
        }

        // Terminator
        if let Some(ref term) = self.terminator {
            if !self.items.is_empty() {
                w.write_char(' ')?;
            }
            term.write_chat(w)?;
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests;

//! Phon dependent tiers: `%modsyl`, `%phosyl`, `%phoaln`, `%phoint`.
//!
//! These tiers originate from the [Phon](https://www.phon.ca/) phonological
//! analysis tool and provide syllable-annotated phonological transcription,
//! segmental alignment between target (model) and actual (phone) IPA forms, and
//! per-phone time intervals. Only the four canonical names select these model
//! types. The custom `%x` namespace carries uninterpreted annotations.
//!
//! # Tier Types
//!
//! | CHAT Tier   | Phon Internal Name | Aligns With                                |
//! |-------------|--------------------|--------------------------------------------|
//! | `%modsyl`  | `TargetSyllables`  | `%mod` (content-based)                      |
//! | `%phosyl`  | `ActualSyllables`  | `%pho` (content-based)                      |
//! | `%phoaln`  | `PhoneAlignment`   | `%mod` & `%pho` (source-owned slots)         |
//! | `%phoint`  | `PhoneIntervals`   | `%pho` (per-phone time bullets)             |
//!
//! # Format Examples
//!
//! Syllabified target (each segment has `phoneme:PositionCode`):
//! ```text
//! %modsyl:    ˈb:Oe:Ns:Ct:R m:Oɔ̃:N
//! ```
//!
//! Syllabified actual:
//! ```text
//! %phosyl:    ˈb:Oe:Nt͡j:Oe:Nĭ:Ns:C
//! ```
//!
//! Phone alignment (source↔target pairs, comma within word, space between words):
//! ```text
//! %phoaln:    a↔a,p↔p b↔b,ɛ↔ɛ,t↔t̪
//! ```
//!
//! # Alignment Semantics
//!
//! - **%modsyl → %mod**: Removing position codes (`:N`, `:O`, `:C`, etc.)
//!   reconstructs the source comparison text, with bare marks preserved.
//! - **%phosyl → %pho**: Same content-based alignment as %modsyl → %mod.
//! - **%phoaln → %mod & %pho**: Alignment words follow source-owned D5 slots,
//!   which pair the two tiers' words by position; a pause stands at the same
//!   position on both (rule 2.8). `∅` is explicit null.
//!
//! Reference: Phon CHAT Extension Tier Alignment specification.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talkbank_derive::{SemanticEq, SpanShift};

use crate::model::required_field::Required;
use crate::model::{Bullet, NonEmptyVec};

mod companion;
mod identity;
mod notation;
mod parse;
mod refused;
mod source;
mod source_tier;
mod syllable;
mod text;
mod write;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod constituent_code_tests {
    use super::{ConstituentCode, PositionCode};

    /// The constructor refuses the colon, and classifies every other
    /// character it can be offered as known or unknown.
    /// Guards: Colon is refused while known N and unknown Unicode or tab codes retain their
    ///   distinct meanings.
    /// Kind: boundary
    /// Not a type: `ConstituentCode` privately classifies admitted lexical scalars as known or
    ///   unknown. External characters need lexical classification before a code proof exists.
    /// State: none
    /// Concurrency: none
    #[test]
    fn a_code_is_any_character_but_a_colon() -> Result<(), Box<dyn std::error::Error>> {
        assert_eq!(ConstituentCode::new(':'), None);
        assert_eq!(
            ConstituentCode::new('N').and_then(ConstituentCode::known),
            Some(PositionCode::Nucleus)
        );
        // Grammatical but unknown, including a no-break space, which is
        // lexical in a Phon token and not a separator.
        for unknown in ['X', 'n', '\u{00a0}', '\t'] {
            let code = ConstituentCode::new(unknown).ok_or("grammatical")?;
            assert_eq!(code.known(), None);
            assert_eq!(code.as_char(), unknown);
        }
        Ok(())
    }
}

pub use companion::{PhonCompanion, PhonCompanionTier};
pub(crate) use identity::{BoundRelation, PhonSources, SylRelation};
pub use identity::{
    ModSource, ModsylRelation, PhoSource, PhoalnRelation, PhointRelation, PhonCompanionRole,
    PhonItemIndex, PhonRelation, PhonRule, PhonRuleCitation, PhonSource, PhosylRelation,
    SyllabifiedRelation,
};
pub(crate) use notation::PhonPauseRef;
pub use notation::{AlignmentSegment, AlignmentSegmentError, PhonBareMark};
pub use parse::{
    PhoalnParseError, PhointParseError, PhonBody, PhonTokenError, PhonTokenPosition,
    PhonWhitespaceError, SylContentError, parse_phoaln_content, parse_phoint_content,
    parse_syl_content,
};
pub use refused::{
    PhoalnGrammar, PhointGrammar, PhonBodyGrammar, PhonLabelMismatch, PhonLineSyntax, PhonRefusal,
    RefusedPhonTier, SylGrammar,
};
pub(crate) use source::{
    IndexedSourceWords, JudgedTier, PhonSourceWord, PhonSourceWords, SourceAdmission,
    SourceReading, SourceVerdict, VerdictOnly, WithWords, is_one_phone_or_pause,
};
pub use source_tier::{PhonologyTierRef, SourceTier};
pub(crate) use syllable::{SylWordError, SylWordRef};
pub use text::{PhointText, PhointTextError, SylWordText};

// ---------------------------------------------------------------------------
// The body of a parsed companion tier
// ---------------------------------------------------------------------------

/// What a parsed Phon companion tier declares: its words or groups, at least
/// one, or nothing at all.
///
/// A tier line with no body (`%modsyl:` and a tab, then the line end) is a
/// declared tier that says nothing. That is one state, [`Self::Empty`], and
/// not a list that happens to have length zero: the lowering that reads the
/// line decides it once, and a reader matches on it instead of asking a list
/// whether it is empty. A declared body keeps the nonemptiness its section
/// grammar proved ([`NonEmptyVec`]), so `first()` on it is total.
///
/// On the wire the body is a plain JSON array, as it always was: an empty
/// array is the empty declared tier.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(from = "Vec<T>", bound(deserialize = "T: Deserialize<'de>"))]
pub enum PhonTierBody<T> {
    /// The tier declares these words or groups, in order.
    Declared(NonEmptyVec<T>),
    /// The tier line has no body.
    Empty,
}

impl<T> PhonTierBody<T> {
    /// The declared words or groups with the proof that there is at least
    /// one, or `None` for a tier that declares nothing.
    #[must_use]
    pub const fn declared(&self) -> Option<&NonEmptyVec<T>> {
        match self {
            Self::Declared(items) => Some(items),
            Self::Empty => None,
        }
    }

    /// The declared words or groups as a slice, for readers that only walk
    /// them. A tier that declares nothing has none to walk.
    #[must_use]
    pub fn items(&self) -> &[T] {
        match self {
            Self::Declared(items) => items.as_slice(),
            Self::Empty => &[],
        }
    }

    /// How many words or groups the tier declares.
    #[must_use]
    pub fn len(&self) -> usize {
        self.items().len()
    }

    /// Whether the tier declares nothing.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        match self {
            Self::Declared(_) => false,
            Self::Empty => true,
        }
    }
}

impl<T> From<NonEmptyVec<T>> for PhonTierBody<T> {
    fn from(items: NonEmptyVec<T>) -> Self {
        Self::Declared(items)
    }
}

impl<T> From<Vec<T>> for PhonTierBody<T> {
    /// The one place a plain list becomes a body: an empty list is the tier
    /// that declares nothing.
    fn from(items: Vec<T>) -> Self {
        match NonEmptyVec::try_from(items) {
            Ok(items) => Self::Declared(items),
            Err(_) => Self::Empty,
        }
    }
}

/// Written as the plain array of its items, borrowed: serializing clones no
/// item.
impl<T: Serialize> Serialize for PhonTierBody<T> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.items().serialize(serializer)
    }
}

impl<T: JsonSchema> JsonSchema for PhonTierBody<T> {
    // The wire form is the plain array, written where it is used.
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        Vec::<T>::schema_name()
    }

    fn schema_id() -> std::borrow::Cow<'static, str> {
        Vec::<T>::schema_id()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        Vec::<T>::json_schema(generator)
    }
}

impl<T: crate::model::SemanticEq> crate::model::SemanticEq for PhonTierBody<T> {
    fn semantic_eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Declared(left), Self::Declared(right)) => left.semantic_eq(right),
            (Self::Empty, Self::Empty) => true,
            (Self::Declared(_), Self::Empty) | (Self::Empty, Self::Declared(_)) => false,
        }
    }
}

impl<T: crate::SpanShift> crate::SpanShift for PhonTierBody<T> {
    fn shift_spans<E>(
        &mut self,
        map: &mut impl FnMut(crate::Span) -> Result<crate::Span, E>,
        pass: crate::SpanShiftPass<'_>,
    ) -> Result<(), E> {
        match self {
            Self::Declared(items) => items.shift_spans(map, pass),
            Self::Empty => Ok(()),
        }
    }
}

// ---------------------------------------------------------------------------
// Syllabified phonology tier (%modsyl, %phosyl)
// ---------------------------------------------------------------------------

/// A syllabified phonology tier: `%modsyl` (`SylTier<ModsylRelation>`) or
/// `%phosyl` (`SylTier<PhosylRelation>`).
///
/// The tier carries its relation in its type, `R`. The two tiers share a
/// grammar and a body shape, and before they were told apart by type a
/// hand table paired each `DependentTier` variant with a tier kind, so a
/// `%modsyl` value could be written, keyed or reported as `%phosyl` and
/// still compile. Now the kind, the written prefix and the source tier are
/// read from `R`, and a `%phosyl` body cannot be stored in the `%modsyl`
/// variant.
///
/// Content is organized as space-separated **words**, each containing
/// IPA phonemes annotated with syllable position codes
/// (`phoneme:Position` pairs, e.g. `b:Oɛ:Nt:C`).
///
/// Each unit is `phone:CODE`; the legal constituent codes are
/// `O N C L R E A D U` (see [`PositionCode`]). Stress markers (`ˈ` primary,
/// `ˌ` secondary) may precede a segment.
///
/// # Alignment
///
/// Each word aligns 1-to-1 with a word in the corresponding phonological
/// tier (`%mod` for modsyl, `%pho` for phosyl). Stripping position codes
/// yields the source word's comparison text, preserving every bare mark.
///
/// # Wire
///
/// The JSON is the same for both relations, `{"words": ...}`; the
/// `DependentTier` variant tag says which tier it is. The schema names the
/// definition for the relation (`ModsylTier`, `PhosylTier`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, SemanticEq, SpanShift)]
#[serde(deny_unknown_fields, bound = "")]
pub struct SylTier<R: SyllabifiedRelation> {
    /// Syllabified words (space-separated in CHAT serialization).
    ///
    /// Each word is the retained text of one `phoneme:Position` sequence:
    /// one nonempty token, so the word boundaries are settled. The unit
    /// grammar inside a word is Phon rule 1.1 and is judged from this text
    /// by validation, so a word here is not yet known to be grammatical.
    ///
    /// [`PhonTierBody::Empty`] is a tier that declares nothing (`%modsyl:`
    /// with no body); the empty-content rule and rule 1.1 both report it.
    pub words: PhonTierBody<SylWordText>,

    /// Source span for error reporting.
    #[serde(skip, default = "crate::Location::unlocated")]
    pub location: crate::Location,

    /// The relation: which tier this is. A marker with no value.
    #[serde(skip)]
    #[semantic_eq(skip)]
    #[span_shift(skip)]
    relation: std::marker::PhantomData<fn() -> R>,
}

/// `%modsyl`, the syllabification of `%mod`.
pub type ModsylTier = SylTier<ModsylRelation>;

/// `%phosyl`, the syllabification of `%pho`.
pub type PhosylTier = SylTier<PhosylRelation>;

// The schema of a syllabified tier, shared by both relations; its doc comment
// is the schema's description of `ModsylTier` and `PhosylTier`.
/// Content of a syllabified phonology tier (`%modsyl` or `%phosyl`).
/// The enclosing `DependentTier` variant owns the identity.
///
/// Content is organized as space-separated **words**, each containing
/// IPA phonemes annotated with syllable position codes
/// (`phoneme:Position` pairs, e.g. `b:Oɛ:Nt:C`).
///
/// Each unit is `phone:CODE`; the legal constituent codes are
/// `O N C L R E A D U` (see [`PositionCode`]). Stress markers (`ˈ` primary,
/// `ˌ` secondary) may precede a segment.
///
/// # Alignment
///
/// Each word aligns 1-to-1 with a word in the corresponding phonological
/// tier (`%mod` for modsyl, `%pho` for phosyl). Stripping position codes
/// yields the source word's comparison text, preserving every bare mark.
#[derive(JsonSchema)]
#[serde(deny_unknown_fields)]
#[allow(dead_code)] // Read only by the schema generator.
struct SylTierWire {
    /// Syllabified words (space-separated in CHAT serialization).
    ///
    /// Each word is the retained text of one `phoneme:Position` sequence:
    /// one nonempty token, so the word boundaries are settled. The unit
    /// grammar inside a word is Phon rule 1.1 and is judged from this text
    /// by validation, so a word here is not yet known to be grammatical.
    ///
    /// [`PhonTierBody::Empty`] is a tier that declares nothing (`%modsyl:`
    /// with no body); the empty-content rule and rule 1.1 both report it.
    words: PhonTierBody<SylWordText>,
}

impl<R: SyllabifiedRelation> JsonSchema for SylTier<R> {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        R::TIER_SCHEMA_NAME.into()
    }

    fn schema_id() -> std::borrow::Cow<'static, str> {
        format!("{}::{}", module_path!(), R::TIER_SCHEMA_NAME).into()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        SylTierWire::json_schema(generator)
    }
}

impl<R: SyllabifiedRelation> SylTier<R> {
    /// Creates a new syllabified tier from its body: the words a section
    /// grammar admitted, or [`PhonTierBody::Empty`].
    pub fn new(
        location: impl Into<crate::Location>,
        words: impl Into<PhonTierBody<SylWordText>>,
    ) -> Self {
        Self {
            words: words.into(),
            location: location.into(),
            relation: std::marker::PhantomData,
        }
    }

    /// Which tier this is, read from the relation.
    #[must_use]
    pub const fn kind(&self) -> crate::generated::phon_tier_labels::PhonTierKind {
        R::KIND
    }

    /// Returns `true` when this tier declares nothing.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    /// Returns the number of syllabified words.
    #[must_use]
    pub fn word_count(&self) -> usize {
        self.words.len()
    }

    /// The word at a position in this tier's own index space.
    #[must_use]
    pub fn word(&self, index: crate::alignment::SylWordIndex) -> Option<&SylWordText> {
        self.words.items().get(index.as_usize())
    }
}

// ---------------------------------------------------------------------------
// Syllable constituent codes (the `:CODE` of a `phone:CODE` unit)
// ---------------------------------------------------------------------------

/// The syllable-constituent code following the `:` in a `phone:CODE` unit on
/// `%modsyl` / `%phosyl`.
///
/// These are the Phon `SyllableConstituentType` mnemonics that appear on the
/// syllabification tiers. IPA length is written `ː` (U+02D0), so the ASCII `:`
/// (U+003A) separating phone from code is unambiguous. A phone may carry `U`
/// (Unknown) when Phon could not assign it a concrete constituent; this is
/// common on `%phosyl` (the actual production) even when the model `%modsyl`
/// is fully syllabified. The remaining mnemonics, `B` (boundary), `S` (stress),
/// `W` (word boundary) and `T` (tone), are never emitted on these tiers:
/// stress and syllable-boundary marks are bare units. Tone numbers remain
/// lexical content and take a constituent code, for example `⁶:U`.
///
/// Reference: [Phon syllabification grammar](https://github.com/speechmetrics/phon-chat-tiers/blob/c9fc896612fe251e4b147e32e1a8c97904335f83/spec/phon-chat-tiers.md).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PositionCode {
    /// `O`, syllable onset.
    Onset,
    /// `N`, monophthong nucleus.
    Nucleus,
    /// `C`, syllable coda.
    Coda,
    /// `L`, left appendix (e.g. /s/ in an /s/-stop cluster).
    LeftAppendix,
    /// `R`, right appendix (e.g. final /z/ in a complex coda).
    RightAppendix,
    /// `E`, onset of an empty-headed syllable (e.g. the stop of an affricate).
    Oehs,
    /// `A`, ambisyllabic.
    Ambisyllabic,
    /// `D`, nucleus member of a diphthong/triphthong (treated as a nucleus).
    Diphthong,
    /// `U`, unknown: Phon could not assign a concrete syllable constituent to
    /// this phone. Common on `%phosyl` (the actual production) where the model
    /// `%modsyl` is fully syllabified but a produced segment is unsyllabifiable.
    Unknown,
}

impl PositionCode {
    /// The single CHAT character for this constituent code.
    #[must_use]
    pub const fn as_char(self) -> char {
        match self {
            Self::Onset => 'O',
            Self::Nucleus => 'N',
            Self::Coda => 'C',
            Self::LeftAppendix => 'L',
            Self::RightAppendix => 'R',
            Self::Oehs => 'E',
            Self::Ambisyllabic => 'A',
            Self::Diphthong => 'D',
            Self::Unknown => 'U',
        }
    }
}

impl TryFrom<char> for PositionCode {
    /// The offending character when it is not a legal constituent code.
    type Error = char;

    fn try_from(c: char) -> Result<Self, char> {
        match c {
            'O' => Ok(Self::Onset),
            'N' => Ok(Self::Nucleus),
            'C' => Ok(Self::Coda),
            'L' => Ok(Self::LeftAppendix),
            'R' => Ok(Self::RightAppendix),
            'E' => Ok(Self::Oehs),
            'A' => Ok(Self::Ambisyllabic),
            'D' => Ok(Self::Diphthong),
            'U' => Ok(Self::Unknown),
            other => Err(other),
        }
    }
}

impl std::fmt::Display for PositionCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_char())
    }
}

/// A grammatical constituent code whose semantic admission is still explicit.
///
/// A value is one character that can stand in the code slot of a `phone:CODE`
/// unit: any character except the colon, which separates the unit's two
/// halves, and the characters that end a Phon token (U+0020 and the two line
/// breaks), which cannot occur inside a syllabification word at all. That is
/// rule 1.1; rule 1.2 separately rejects unknown codes. Keeping that
/// distinction preserves the lexical phone and permits reconstruction after
/// an unknown code is reported.
///
/// The type is not part of the JSON form: a code reaches the model only
/// inside a [`SylWordText`], whose own admission refuses the separators, and
/// only the syllable lexer reading that text can make one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConstituentCode {
    /// One of the nine defined syllable positions.
    Known(PositionCode),
    /// An observed grammatical code absent from the closed vocabulary.
    Unknown(UnknownConstituentCode),
}

/// An unknown code that nevertheless satisfies the single-character grammar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnknownConstituentCode(char);

impl ConstituentCode {
    /// Admit the grammar before classifying the code's semantic meaning.
    ///
    /// `None` for the colon, and for nothing else. Private to the `phon`
    /// module: its one caller is the syllable lexer (`phon::syllable`), which
    /// offers a character of an admitted [`SylWordText`]. That text is one
    /// Phon token, so the character is never a token separator, and nothing
    /// here needs to ask.
    fn new(character: char) -> Option<Self> {
        if character == ':' {
            return None;
        }
        Some(match PositionCode::try_from(character) {
            Ok(code) => Self::Known(code),
            Err(character) => Self::Unknown(UnknownConstituentCode(character)),
        })
    }

    /// The exact code character, including an unknown one.
    #[must_use]
    pub const fn as_char(self) -> char {
        match self {
            Self::Known(code) => code.as_char(),
            Self::Unknown(UnknownConstituentCode(character)) => character,
        }
    }

    /// The admitted constituent, when rule 1.2 accepts this code.
    #[must_use]
    pub const fn known(self) -> Option<PositionCode> {
        match self {
            Self::Known(code) => Some(code),
            Self::Unknown(_) => None,
        }
    }
}

impl std::fmt::Display for ConstituentCode {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.as_char())
    }
}

// ---------------------------------------------------------------------------
// Phone alignment tier (%phoaln)
// ---------------------------------------------------------------------------

/// A pair of lexically admitted alignment sides.
///
/// Ordinary pairs encode correspondence, insertion or deletion. `NullPair`
/// explicitly preserves the grammatical but semantically invalid `∅↔∅`
/// spelling, so validation can report rule 2.2 after grammar admission.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, JsonSchema, SemanticEq, SpanShift)]
#[serde(from = "AlignmentPairWire<AlignmentSegment>")]
#[schemars(with = "AlignmentPairWire<AlignmentSegment>")]
pub enum AlignmentPair {
    /// Both tiers supply a sound or a pause.
    Correspondence {
        /// The phone or pause on the model tier.
        source: AlignmentSegment,
        /// The phone or pause on the actual tier.
        target: AlignmentSegment,
    },
    /// A sound or pause occurs only on the actual tier.
    Insertion {
        /// The inserted phone or pause on the actual tier.
        target: AlignmentSegment,
    },
    /// A sound or pause occurs only on the model tier.
    Deletion {
        /// The deleted phone or pause on the model tier.
        source: AlignmentSegment,
    },
    /// Observed `∅↔∅`; invalid under rule 2.2, never an admitted sound pair.
    NullPair,
}

impl AlignmentPair {
    /// Preserve the distinction between lexical sides and explicit nulls.
    #[must_use]
    pub fn new(source: Option<AlignmentSegment>, target: Option<AlignmentSegment>) -> Self {
        match (source, target) {
            (Some(source), Some(target)) => Self::Correspondence { source, target },
            (None, Some(target)) => Self::Insertion { target },
            (Some(source), None) => Self::Deletion { source },
            (None, None) => Self::NullPair,
        }
    }

    /// The model-side lexical segment; `None` means the authored `∅` only.
    #[must_use]
    pub const fn source(&self) -> Option<&AlignmentSegment> {
        match self {
            Self::Correspondence { source, .. } | Self::Deletion { source } => Some(source),
            Self::Insertion { .. } | Self::NullPair => None,
        }
    }

    /// The actual-side lexical segment; `None` means the authored `∅` only.
    #[must_use]
    pub const fn target(&self) -> Option<&AlignmentSegment> {
        match self {
            Self::Correspondence { target, .. } | Self::Insertion { target } => Some(target),
            Self::Deletion { .. } | Self::NullPair => None,
        }
    }

    /// Whether this explicitly records the rule 2.2 violation.
    #[must_use]
    pub const fn is_null_pair(&self) -> bool {
        matches!(self, Self::NullPair)
    }
}

/// The JSON object of an [`AlignmentPair`]: `{"source": .., "target": ..}`,
/// each side an [`AlignmentSegment`] or an explicit `null` for `∅`.
///
/// Both keys are required and no other key is read. Each side is a
/// [`Required`] option, so a MISSING key is refused instead of silently
/// becoming a null side, and a side that is present is admitted by
/// [`AlignmentSegment`]'s own constructor. `S` is the side: owned when
/// reading, borrowed when writing, so serializing a pair clones nothing.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AlignmentPair")]
#[serde(deny_unknown_fields)]
struct AlignmentPairWire<S> {
    /// The model side, or `null` for `∅`.
    source: Required<Option<S>>,
    /// The actual side, or `null` for `∅`.
    target: Required<Option<S>>,
}

impl From<AlignmentPairWire<AlignmentSegment>> for AlignmentPair {
    fn from(wire: AlignmentPairWire<AlignmentSegment>) -> Self {
        Self::new(wire.source.0, wire.target.0)
    }
}

impl Serialize for AlignmentPair {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        AlignmentPairWire {
            source: Required(self.source()),
            target: Required(self.target()),
        }
        .serialize(serializer)
    }
}

/// Word-level alignment: a sequence of segment alignment pairs.
///
/// Corresponds to one word position in the utterance. Pairs are
/// comma-separated in CHAT serialization.
#[derive(
    Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift,
)]
#[serde(deny_unknown_fields)]
pub struct WordAlignment {
    /// Segment-level alignment pairs for this word: at least one, because a
    /// word of the alignment grammar is `pair ("," pair)*`.
    pub pairs: NonEmptyVec<AlignmentPair>,
}

/// Phone alignment tier (`%phoaln`).
///
/// Provides a segmental alignment between the target (model) and actual
/// (phone) IPA transcriptions, organized word-by-word.
///
/// # Format
///
/// `source↔target` pairs are comma-separated within a word, and words
/// are space-separated:
/// ```text
/// %phoaln:    a↔a,p↔p b↔b,ɛ↔ɛ,t↔t̪
/// ```
///
/// The null symbol `∅` marks insertions (source=∅) or deletions (target=∅).
///
/// # Alignment
///
/// Word `n` aligns the `%mod` and `%pho` words at position `n` (definition
/// D5); a pause stands at the same position on both tiers (rule 2.8).
#[derive(
    Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift,
)]
#[serde(deny_unknown_fields)]
pub struct PhoalnTier {
    /// Per-word alignment data, or [`PhonTierBody::Empty`] for a tier that
    /// declares nothing.
    pub words: PhonTierBody<WordAlignment>,

    /// Source span for error reporting.
    #[serde(skip, default = "crate::Location::unlocated")]
    #[schemars(skip)]
    pub location: crate::Location,
}

impl PhoalnTier {
    /// Creates a new phone alignment tier from its body: the word
    /// alignments the section grammar admitted, or [`PhonTierBody::Empty`].
    pub fn new(
        location: impl Into<crate::Location>,
        words: impl Into<PhonTierBody<WordAlignment>>,
    ) -> Self {
        Self {
            words: words.into(),
            location: location.into(),
        }
    }

    /// Returns `true` when this tier declares nothing.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    /// Returns the number of aligned words.
    #[must_use]
    pub fn word_count(&self) -> usize {
        self.words.len()
    }

    /// The word at a position in this tier's own index space.
    #[must_use]
    pub fn word(&self, index: crate::alignment::PhoalnWordIndex) -> Option<&WordAlignment> {
        self.words.items().get(index.as_usize())
    }
}

// ---------------------------------------------------------------------------
// Phone interval tier (%phoint)
// ---------------------------------------------------------------------------

/// The CLAN time-bullet delimiter (`0x15`, NEGATIVE ACKNOWLEDGE).
const BULLET_DELIM: char = '\u{0015}';

/// One phone and its CLAN time-alignment bullet on `%phoint`.
///
/// The bullet uses the same `\u{0015}start_end\u{0015}` convention CLAN uses on
/// `%wor` and utterance lines, but per phone rather than per word.
#[derive(
    Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift,
)]
#[serde(deny_unknown_fields)]
pub struct PhoneInterval {
    /// The timed element's text as written. Phon rule 3.2 requires it to
    /// equal the corresponding timed element (D4) of the `%pho` word; this
    /// field holds what the tier says and does not prove that.
    pub phone: PhointText,
    /// The phone's time interval (start/end media offsets, milliseconds).
    pub bullet: Bullet,
}

/// One word-group on `%phoint`: the time-aligned phones of a single `%pho`
/// word. Groups are separated by ` / ` in serialization.
#[derive(
    Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift,
)]
#[serde(deny_unknown_fields)]
pub struct PhointGroup {
    /// The phones of this word, each with its bullet, in order: at least
    /// one, because a group of the interval grammar is never empty.
    pub phones: NonEmptyVec<PhoneInterval>,
}

/// Phone interval tier (`%phoint`): the per-phone time segmentation of `%pho`.
///
/// Each `%pho` word becomes a group of `(phone, bullet)` pairs; groups are
/// separated by ` / `. Analogous to `%wor` word timing, one level finer.
#[derive(
    Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift,
)]
#[serde(deny_unknown_fields)]
pub struct PhointTier {
    /// One group per `%pho` word, in order, or [`PhonTierBody::Empty`] for
    /// a tier that declares nothing.
    pub groups: PhonTierBody<PhointGroup>,

    /// Source span for error reporting.
    #[serde(skip, default = "crate::Location::unlocated")]
    #[schemars(skip)]
    pub location: crate::Location,
}

impl PhointTier {
    /// Creates a new phone interval tier from its body: the groups the
    /// section grammar admitted, or [`PhonTierBody::Empty`].
    pub fn new(
        location: impl Into<crate::Location>,
        groups: impl Into<PhonTierBody<PhointGroup>>,
    ) -> Self {
        Self {
            groups: groups.into(),
            location: location.into(),
        }
    }

    /// Returns `true` when this tier declares nothing.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.groups.is_empty()
    }

    /// Number of word groups (aligns 1-to-1 with `%pho` words).
    #[must_use]
    pub fn word_count(&self) -> usize {
        self.groups.len()
    }
}

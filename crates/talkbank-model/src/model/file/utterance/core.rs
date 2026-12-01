//! Core utterance data model (`main` tier + dependent tiers + runtime metadata).
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

use crate::model::dependent_tier::{DependentTier, DependentTierEntry};
use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use smallvec::SmallVec;
use talkbank_derive::{SemanticEq, SpanShift};

use crate::ParseError;
use crate::{AlignmentSet, Header, MainTier};

/// A complete utterance with one main tier and zero or more dependent tiers.
///
/// In CHAT transcripts, each utterance is a speaker turn anchored by a required
/// main line (`*SPEAKER:`). Dependent tiers attach analysis layers (`%mor`,
/// `%gra`, `%pho`, `%wor`, text commentary tiers, etc.) in source order.
///
/// # Structure
///
/// - **Main tier**: required, stores speaker code + utterance content.
/// - **Dependent tiers**: optional, preserves original per-utterance tier order.
/// - **Runtime metadata**: alignment/parse-health/language state derived during validation.
///
/// # Tier Types
///
/// - **%mor**: Morphological analysis (parts of speech, lemmas, affixes)
/// - **%gra**: Grammatical relations (dependency structure for %mor)
/// - **%pho**: Phonological transcription (actual pronunciation)
/// - **%mod**: target/model phonological form
/// - **%sin**: Gesture/sign annotations
/// - **%com**: Comments about the utterance
/// - **%exp**: Explanations or expansions
/// - **%act**: Actions performed during utterance
/// - **%cod**: Coding categories for analysis
///
/// # CHAT Manual Reference
///
/// - [Main Line](https://talkbank.org/0info/manuals/CHAT.html#Utterances)
/// - [Dependent Tiers](https://talkbank.org/0info/manuals/CHAT.html#DependentTiers)
/// - [Morphology (%mor)](https://talkbank.org/0info/manuals/CHAT.html#Morphological_Tier)
/// - [Grammar (%gra)](https://talkbank.org/0info/manuals/CHAT.html#GrammaticalRelations_Tier)
///
/// # Example
///
/// ```
/// use talkbank_model::model::{MainTier, MainTierLocations, Terminator, Utterance};
///
/// let utterance = Utterance::new(
///     MainTier::new(
///         MainTierLocations::UNLOCATED,
///         "CHI",
///         vec![/* words */],
///         Terminator::Period { location: talkbank_model::Location::Unlocated },
///     )
/// );
/// // Dependent tiers can be added via builder methods
/// ```
// Walking the content: use `alignment::helpers::walk_words` with the tier
// domain you care about, and `TierWord::admit` to decide which words that
// domain aligns against. See the Alignment section of `Word`'s rustdoc for why
// hand-rolling the traversal goes wrong; that one is kept as a doc comment
// because `Word`'s schema description stops before it, while everything in
// THIS type's doc comment is published verbatim as the `Utterance`
// description in schema/chat-file.schema.json, where Rust API guidance is
// noise to the reader.
//
// Serialize and Deserialize are written by hand (below): the wire's
// `recovered` is the join of the tiers' records, which no derive can compute.
// The `serde` attributes here are read by the schema derive only, so the
// published schema keeps the shape the wire has.
#[derive(Clone, Debug, PartialEq, JsonSchema, SemanticEq, SpanShift)]
pub struct Utterance {
    #[serde(flatten)]
    pub(super) tiers: UtteranceTiers,

    /// What a producer vouched for about these tiers. Runtime evidence:
    /// never written, never read, withdrawn by every route that lends the
    /// tiers mutably or releases them.
    #[schemars(skip)]
    #[semantic_eq(skip)]
    #[span_shift(skip)]
    pub(super) provenance: super::parse_health::Provenance,

    /// Alignments computed for this utterance's own tiers. Written to model
    /// JSON as presentation and never read back: import recomputes them.
    #[serde(
        default,
        deserialize_with = "super::alignment_metadata::AlignmentMetadata::discard_imported",
        skip_serializing_if = "super::alignment_metadata::AlignmentMetadata::is_uncomputed"
    )]
    #[schemars(with = "Option<AlignmentSet>")]
    #[semantic_eq(skip)]
    pub(super) alignments: super::alignment_metadata::AlignmentMetadata,
}

/// Authored tier data without runtime admission evidence.
///
/// An utterance lends this view immutably. Its explicit edit transition withdraws
/// observations before exposing mutable fields. Consuming extraction also drops
/// the surrounding runtime evidence.
///
/// A parser's recovery record is part of the tiers: the main tier and each
/// dependent tier entry carry their own ([`MainTier::recovery`],
/// [`DependentTierEntry::recovery`]), so building, rebuilding or assigning
/// tiers keeps the record of every tier it keeps.
///
/// No serde derives: the tiers are read and written only as part of an
/// [`Utterance`], whose wire carries the recovery record. Tiers read on their
/// own would import a recovered utterance as clean. `JsonSchema` stays, for
/// the utterance's schema.
#[derive(Clone, Debug, JsonSchema, SemanticEq, SpanShift)]
pub struct UtteranceTiers {
    /// Headers that precede this utterance.
    ///
    /// Some headers (`@Comment`, `@Bg`, `@Eg`, `@G`) can appear between turns.
    /// These are attached here to preserve exact source ordering during read/write.
    ///
    /// Uses `SmallVec<[Header; 2]>` because most utterances carry at most two
    /// interstitial headers.
    ///
    /// See: [Comment Header](https://talkbank.org/0info/manuals/CHAT.html#Comment_Header)
    #[serde(skip_serializing_if = "SmallVec::is_empty", default)]
    #[schemars(with = "Vec<Header>")]
    pub preceding_headers: SmallVec<[Header; 2]>,

    /// Main tier containing the speaker's transcribed words.
    ///
    /// Format: `*SPEAKER: word1 word2 terminator`.
    /// This field is required for every utterance.
    ///
    /// See: [Main Line Structure](https://talkbank.org/0info/manuals/CHAT.html#Utterances)
    pub main: MainTier,

    /// Dependent tiers providing linguistic annotations and auxiliary content.
    ///
    /// Most utterances have 0-3 dependent tiers (e.g., `%mor`, `%gra`, `%pho`).
    /// Keeping tiers in one ordered collection avoids hard-coding one slot per
    /// tier kind and preserves unusual-but-valid tier layouts.
    ///
    /// Uses `SmallVec<[DependentTierEntry; 3]>` to avoid heap allocation for
    /// common short tier lists. Each entry pairs the tier with its source
    /// separator (`colon tab trailing_space?`); the wire format stays exactly
    /// that of `DependentTier` (`DependentTierEntry` is serde-transparent).
    ///
    /// Common tier types:
    /// - **%mor**: Morphological analysis
    /// - **%gra**: Grammatical relations
    /// - **%pho**: Phonological transcription
    /// - **%sin**: Gesture annotations
    /// - **%com**: Comments
    /// - plus additional standard and user-defined `%x*` tiers
    ///
    /// See: [Dependent Tiers](https://talkbank.org/0info/manuals/CHAT.html#DependentTiers)
    #[serde(skip_serializing_if = "SmallVec::is_empty", default)]
    #[schemars(with = "Vec<DependentTier>")]
    pub dependent_tiers: SmallVec<[DependentTierEntry; 3]>,
}

/// Equal when the authored tiers are equal and the tiers' records join to
/// the same record: the record's meaning, which is what the wire carries,
/// not which tier holds it (see `TierRecord`).
impl PartialEq for UtteranceTiers {
    fn eq(&self, other: &Self) -> bool {
        self.preceding_headers == other.preceding_headers
            && self.main == other.main
            && self.dependent_tiers == other.dependent_tiers
            && self.recorded() == other.recorded()
    }
}

impl std::ops::Deref for Utterance {
    type Target = UtteranceTiers;
    fn deref(&self) -> &Self::Target {
        self.tiers()
    }
}

impl Utterance {
    /// Borrow the authored tiers as one immutable view.
    #[must_use]
    pub const fn tiers(&self) -> &UtteranceTiers {
        &self.tiers
    }

    /// Withdraw runtime evidence before lending authored tiers for mutation.
    pub fn edit_tiers(&mut self) -> &mut UtteranceTiers {
        self.forget_edit_metadata();
        &mut self.tiers
    }

    /// Release authored tiers while dropping their previous runtime
    /// evidence. A recorded recovery stays with them, on each tier that
    /// recovered: rebuilding an utterance from them keeps it, and any other
    /// provenance is withdrawn, since the caller may change the tiers.
    #[must_use]
    pub fn into_tiers(self) -> UtteranceTiers {
        self.tiers
    }

    /// Project container geometry while retaining unchanged content and recovery evidence.
    /// Completed runtime computations are withdrawn before their coordinates can become stale.
    #[must_use]
    pub fn map_tier_container_spans(
        mut self,
        mut project: impl FnMut(crate::Span) -> crate::Span,
    ) -> Self {
        self.forget_validation_metadata();
        self.tiers.main.location = self.tiers.main.location.map(&mut project);
        self.tiers.main.content.location = self.tiers.main.content.location.map(&mut project);
        self.tiers.dependent_tiers = self
            .tiers
            .dependent_tiers
            .into_iter()
            .map(|mut entry| {
                entry.tier = entry.tier.map_location(&mut project);
                entry
            })
            .collect();
        self
    }

    /// Borrow the computation attached to this unchanged tier owner.
    #[must_use]
    pub const fn alignments(&self) -> Option<&AlignmentSet> {
        self.alignments.get()
    }

    /// Stream diagnostics from this owner's completed alignment computation.
    pub fn alignment_errors(&self) -> impl Iterator<Item = &ParseError> {
        self.alignments
            .get()
            .into_iter()
            .flat_map(AlignmentSet::errors)
    }
}

impl crate::model::content::word::ca::NormalizeCaOmissions for Utterance {
    fn main_tier(&self) -> &MainTier {
        &self.tiers.main
    }
    fn normalize_ca_omissions(&mut self) {
        self.forget_validation_metadata();
        crate::model::content::word::ca::normalize_ca_omissions_in_main_tier(&mut self.tiers.main);
    }
}

impl UtteranceTiers {
    /// The join of every tier's recovery record, when any tier records one.
    #[must_use]
    pub fn recorded(&self) -> Option<crate::model::RecoveryRecord> {
        self.dependent_tiers
            .iter()
            .filter_map(DependentTierEntry::recovery)
            .chain(self.main.recovery())
            .reduce(crate::model::RecoveryRecord::joined_record)
    }
}

/// The utterance as written: its tiers, the join of their recovery records
/// as `recovered`, and its alignments as presentation.
#[derive(Serialize)]
struct WrittenUtterance<'a> {
    #[serde(skip_serializing_if = "no_headers")]
    preceding_headers: &'a SmallVec<[Header; 2]>,
    main: &'a MainTier,
    #[serde(skip_serializing_if = "no_dependents")]
    dependent_tiers: &'a SmallVec<[DependentTierEntry; 3]>,
    #[serde(
        skip_serializing_if = "Option::is_none",
        with = "super::parse_health::recovery_wire"
    )]
    recovered: Option<crate::model::RecoveryRecord>,
    #[serde(skip_serializing_if = "uncomputed")]
    alignments: &'a super::alignment_metadata::AlignmentMetadata,
}

fn no_headers(headers: &&SmallVec<[Header; 2]>) -> bool {
    headers.is_empty()
}
fn no_dependents(tiers: &&SmallVec<[DependentTierEntry; 3]>) -> bool {
    tiers.is_empty()
}
fn uncomputed(alignments: &&super::alignment_metadata::AlignmentMetadata) -> bool {
    alignments.is_uncomputed()
}

impl Serialize for Utterance {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        WrittenUtterance {
            preceding_headers: &self.tiers.preceding_headers,
            main: &self.tiers.main,
            dependent_tiers: &self.tiers.dependent_tiers,
            recovered: self.tiers.recorded(),
            alignments: &self.alignments,
        }
        .serialize(serializer)
    }
}

/// The utterance as read: the same fields, with `recovered` a recorded
/// recovery that is placed on the tiers as a parse places it, and alignments
/// discarded.
#[derive(Deserialize)]
struct ReadUtterance {
    #[serde(default)]
    preceding_headers: SmallVec<[Header; 2]>,
    main: MainTier,
    #[serde(default)]
    dependent_tiers: SmallVec<[DependentTierEntry; 3]>,
    #[serde(default, with = "super::parse_health::recovery_wire")]
    recovered: Option<crate::model::RecoveryRecord>,
    #[serde(
        default,
        deserialize_with = "super::alignment_metadata::AlignmentMetadata::discard_imported"
    )]
    alignments: super::alignment_metadata::AlignmentMetadata,
}

impl<'de> Deserialize<'de> for Utterance {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let ReadUtterance {
            preceding_headers,
            main,
            dependent_tiers,
            recovered,
            alignments,
        } = ReadUtterance::deserialize(deserializer)?;
        let mut tiers = UtteranceTiers::new(main);
        tiers.preceding_headers = preceding_headers;
        tiers.dependent_tiers = dependent_tiers;
        // The wire holds the join of the tiers' records, not which tier
        // recovered, so the read keeps it on the main tier, the one tier
        // every utterance and every rebuild of one carries: no removal of a
        // dependent tier can drop it, and the JSON route is never weaker
        // than the parse route.
        if let Some(record) = recovered {
            tiers.main.record(record);
        }
        Ok(Self {
            tiers,
            provenance: super::parse_health::Provenance::Withdrawn,
            alignments,
        })
    }
}

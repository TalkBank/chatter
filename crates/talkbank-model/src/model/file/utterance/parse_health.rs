//! Parse-health state used to gate cross-tier alignment checks.
//!
//! When parsers recover from malformed content, they may still produce a partial
//! tier value so downstream consumers can continue. `ParseHealth` records which
//! tiers were recovered (tainted) so alignment validation can skip comparisons
//! that would otherwise produce false positives from corrupted intermediate data.
//!
//! CHAT reference anchors:
//! - [Dependent tiers](https://talkbank.org/0info/manuals/CHAT.html#DependentTiers)
//! - [Morphological tier](https://talkbank.org/0info/manuals/CHAT.html#Morphological_Tier)
//! - [Grammatical relations tier](https://talkbank.org/0info/manuals/CHAT.html#GrammaticalRelations_Tier)
//! - [Phonology tier](https://talkbank.org/0info/manuals/CHAT.html#Phonology_Tier)
//! - [Word tier](https://talkbank.org/0info/manuals/CHAT.html#Word_Tier)
//! - [Gestures](https://talkbank.org/0info/manuals/CHAT.html#Gestures)

use crate::generated::dependent_tier_labels::StandardDependentTierKind;
use crate::generated::phon_tier_labels::PhonTierKind;
use crate::model::{NonEmptyVec, PhoTierType};

/// Runtime parse provenance for one utterance.
///
/// `Unknown` means the current utterance value did not come from a parser path
/// that explicitly established whether recovery was needed, so downstream
/// alignment code must not quietly assume the content is parse-clean.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ParseHealthState {
    /// No explicit parse provenance has been attached yet.
    #[default]
    Unknown,
    /// Parser-backed provenance established that no tracked tier required recovery.
    Clean,
    /// Explicit typed construction, not evidence about any parsed source.
    /// Validity is owned by `ValidChatFile`, not by this runtime marker.
    Constructed,
    /// Parser-backed provenance established that the parser recovered: a
    /// record that always names at least one domain or an undomained
    /// recovery, so an empty taint is no state.
    Tainted(RecoveryRecord),
}

/// A parser's recovery record: a [`ParseHealth`] that records a recovery
/// (a tainted domain, or an undomained recovery). Made only by constructors
/// that record one and changed only by marks that add one, so no record is
/// empty, and an empty taint cannot be confused with a clean parse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecoveryRecord(ParseHealth);

impl RecoveryRecord {
    /// A recovery in one domain.
    #[must_use]
    pub(crate) const fn of_tier(tier: ParseHealthTier) -> Self {
        let mut health = ParseHealth::untainted();
        health.mark(tier);
        Self(health)
    }

    /// A recovery that withdraws no domain.
    #[must_use]
    pub(crate) const fn undomained() -> Self {
        let mut health = ParseHealth::untainted();
        health.mark_undomained();
        Self(health)
    }

    /// A recovery in `domain`, or one that withdraws no domain when no
    /// alignment relationship reads the tier (`None`).
    #[must_use]
    pub(crate) const fn of_domain(domain: Option<ParseHealthTier>) -> Self {
        match domain {
            Some(tier) => Self::of_tier(tier),
            None => Self::undomained(),
        }
    }

    /// A recovery in every dependent-tier domain.
    #[must_use]
    pub(crate) const fn all_dependents() -> Self {
        let mut health = ParseHealth::untainted();
        health.mark_all_dependents();
        Self(health)
    }

    /// A recovery that vouches for nothing: every domain.
    #[must_use]
    pub const fn vouching_nothing() -> Self {
        Self(ParseHealth::vouching_nothing())
    }

    /// The record as a domain set.
    #[must_use]
    pub const fn health(self) -> ParseHealth {
        self.0
    }

    /// Whether `tier`'s domain is clean in this record.
    #[must_use]
    pub const fn is_tier_clean(self, tier: ParseHealthTier) -> bool {
        self.0.is_tier_clean(tier)
    }

    /// Whether `tier`'s domain is tainted in this record.
    #[must_use]
    pub const fn is_tier_tainted(self, tier: ParseHealthTier) -> bool {
        self.0.is_tier_tainted(tier)
    }

    /// This record with `other`'s domains added.
    #[must_use]
    pub const fn joined(self, other: ParseHealth) -> Self {
        Self(self.0.joined(other))
    }

    const fn mark(&mut self, tier: ParseHealthTier) {
        self.0.mark(tier);
    }

    const fn mark_undomained(&mut self) {
        self.0.mark_undomained();
    }

    const fn mark_all_dependents(&mut self) {
        self.0.mark_all_dependents();
    }
}

impl RecoveryRecord {
    /// This record with `other`'s domains added.
    #[must_use]
    pub const fn joined_record(self, other: Self) -> Self {
        self.joined(other.0)
    }
}

/// One tier's recovery record: the parser's record of what it recovered from
/// in that tier, or none. Held privately by [`crate::model::MainTier`] and
/// [`crate::model::DependentTierEntry`], so it travels with every move and
/// copy of the tier.
///
/// Equal to every other tier record. Equality of tiers is equality of their
/// content; an utterance compares the join of its tiers' records, which is
/// what its wire carries. Placement among the tiers is not on the wire (a
/// read places it by rule), so comparing it would make a written utterance
/// differ from itself read back whenever two tiers could hold one record.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TierRecord(Option<RecoveryRecord>);

impl TierRecord {
    /// No record: a tier built anew, or lowered without recovery.
    pub(crate) const NONE: Self = Self(None);

    /// [`Self::NONE`], for serde: a tier read on its own is new
    /// construction, and an utterance's read places its record afterwards.
    pub(crate) const fn none() -> Self {
        Self::NONE
    }

    /// The record, when the parser made one.
    pub(crate) const fn get(self) -> Option<RecoveryRecord> {
        self.0
    }

    /// Add `record`: a record is never lowered.
    pub(crate) fn add(&mut self, record: RecoveryRecord) {
        self.0 = Some(match self.0 {
            Some(held) => held.joined_record(record),
            None => record,
        });
    }
}

impl PartialEq for TierRecord {
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

/// Where the recoveries a main tier holds for content no kept tier holds
/// lie in the source ([`super::UnheldRecovery`]): one region per recovery,
/// recorded beside the main tier's record by
/// [`super::UtteranceTiers::record_unheld`].
///
/// Parse-phase evidence. The funnel's sweep reads it to place an error it
/// finds in such a region on the record the parser already made there,
/// instead of tainting the main tier for it; nothing else reads it. Like
/// [`TierRecord`] it is private to the main tier, never serialized and
/// equal to every other set of regions, and since every region comes with
/// a record, a model holding one is refused by `into_editable`, so no edit
/// can move the source a region names.
#[derive(Clone, Debug)]
pub(crate) struct UnheldRegions(Vec<crate::Span>);

impl UnheldRegions {
    /// No region: a main tier built anew, or one whose utterance recorded
    /// no unheld recovery.
    pub(crate) const NONE: Self = Self(Vec::new());

    /// [`Self::NONE`], for serde: a main tier read from JSON holds no
    /// parse-phase evidence.
    pub(crate) const fn none() -> Self {
        Self::NONE
    }

    /// Add the region of one unheld recovery.
    pub(crate) fn add(&mut self, region: crate::Span) {
        self.0.push(region);
    }

    /// Whether any region satisfies `holds`.
    pub(crate) fn any(&self, holds: impl FnMut(&crate::Span) -> bool) -> bool {
        self.0.iter().any(holds)
    }
}

impl PartialEq for UnheldRegions {
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

/// What an utterance's runtime provenance establishes: nothing, or the
/// state a parse or a construction check observed. Runtime evidence, never
/// authored data: the recovery record lives on the tiers (each
/// [`crate::model::MainTier`] and [`crate::model::DependentTierEntry`]
/// carries its own), so no route that moves a tier can lose it, and this
/// value only says what a producer vouched for about the tiers it saw.
///
/// Every route that lends the tiers mutably or releases them withdraws it,
/// so an observed state never outlives the tiers it was observed on; the
/// routes that add a parser's record or a tier a parse lowered
/// (`record_unheld`, `append_parsed_tier`) observe the tiers again instead,
/// as the same producer.
/// Equal to every other provenance: equality of utterances is that of
/// their authored tiers, records included.
#[derive(Clone, Copy, Debug)]
pub(super) enum Provenance {
    /// No producer vouches for the current tiers: what remains is their
    /// recovery record alone (see [`Self::state`]).
    Withdrawn,
    /// A parser finished these tiers, and observed this state
    /// (`Clean`, or `Tainted` by the tiers' records and the model's own
    /// observations).
    Parsed(ParseHealthState),
    /// A construction check prepared these tiers, and observed this state.
    Constructed(ParseHealthState),
}

impl PartialEq for Provenance {
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

/// Which producer is observing the tiers.
#[derive(Clone, Copy, Debug)]
pub(super) enum Producer {
    /// A parser finishing the tiers it lowered.
    Parser,
    /// A construction check on typed or imported tiers.
    Construction,
}

impl Provenance {
    /// What `producer` observes of `tiers`: their recovery record, then
    /// the model's own observation of kept recovery items.
    pub(super) fn observe(producer: Producer, tiers: &super::UtteranceTiers) -> Self {
        let mut observed = match (producer, tiers.recorded()) {
            (Producer::Parser, None) => ParseHealthState::Clean,
            (Producer::Parser, Some(record)) => ParseHealthState::Tainted(record),
            (Producer::Construction, None) => ParseHealthState::Constructed,
            // A record on tiers no parse vouches for: nothing is trusted.
            (Producer::Construction, Some(_)) => {
                ParseHealthState::Tainted(RecoveryRecord::vouching_nothing())
            }
        };
        // A stretch kept as unreadable content is the main tier's damage,
        // observed from the model itself, so a parser need not report
        // anything for the taint to hold, and JSON holding one is tainted
        // the same way.
        if tiers.main.holds_unreadable() {
            observed.mark(ParseHealthTier::Main);
        }
        for entry in &tiers.dependent_tiers {
            if let Some(recovery) = entry.tier.unparsed_recovery() {
                recovery.taint(&mut observed);
            }
        }
        match producer {
            Producer::Parser => Self::Parsed(observed),
            Producer::Construction => Self::Constructed(observed),
        }
    }

    /// The same producer's observation after the tiers changed in place
    /// (a record added); withdrawn provenance stays withdrawn.
    pub(super) fn reobserved(self, tiers: &super::UtteranceTiers) -> Self {
        match self {
            Self::Withdrawn => Self::Withdrawn,
            Self::Parsed(_) => Self::observe(Producer::Parser, tiers),
            Self::Constructed(_) => Self::observe(Producer::Construction, tiers),
        }
    }

    /// The state read through `Utterance::parse_health`. Withdrawn
    /// provenance vouches for nothing: tiers that record a recovery are
    /// tainted in every domain, others are of unknown provenance.
    pub(super) fn state(self, tiers: &super::UtteranceTiers) -> ParseHealthState {
        match self {
            Self::Parsed(state) | Self::Constructed(state) => state,
            Self::Withdrawn => match tiers.recorded() {
                Some(_) => ParseHealthState::Tainted(RecoveryRecord::vouching_nothing()),
                None => ParseHealthState::Unknown,
            },
        }
    }
}

/// The parse recovery an utterance records on the wire: the domains a
/// parser recovered from, possibly none (a recovery that withdraws no
/// alignment domain). Absent means no parser recorded a recovery.
///
/// The wire carries the join of the tiers' records, so its spelling did
/// not change when the record moved onto the tiers; reading it back keeps
/// it on the main tier.
///
/// The parser's taint is the one fact every damaged sink shares, whether
/// the sink kept the bytes (an unreadable item) or dropped them while the
/// item stayed parsed. Serializing it closes the lenient-parse-to-JSON
/// acceptance for every sink at once: JSON admission refuses a document
/// whose utterance records one ([`crate::RecoveredContent`]).
pub(super) mod recovery_wire {
    use super::{ParseHealthTier, RecoveryRecord};
    use serde::{Deserialize, Deserializer, Serializer};

    /// One entry of the wire record: a domain, or `undomained`.
    #[derive(serde::Serialize, serde::Deserialize)]
    #[serde(untagged)]
    enum WireRecovery {
        Domain(ParseHealthTier),
        Undomained(Undomained),
    }

    /// The `undomained` entry: a recovery that withdrew no domain.
    #[derive(serde::Serialize, serde::Deserialize)]
    #[serde(rename_all = "lowercase")]
    enum Undomained {
        Undomained,
    }

    /// Write the recorded domains of a recovered utterance. Absent records
    /// are skipped by the field's `skip_serializing_if`; a direct call
    /// with none writes nothing recovered.
    pub(in super::super) fn serialize<S: Serializer>(
        record: &Option<RecoveryRecord>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        match record {
            Some(record) => serializer.collect_seq(
                ParseHealthTier::all()
                    .filter(|tier| record.is_tier_tainted(*tier))
                    .map(WireRecovery::Domain)
                    .chain(
                        matches!(
                            record.health().undomained,
                            super::UndomainedRecovery::Recorded
                        )
                        .then_some(WireRecovery::Undomained(Undomained::Undomained)),
                    ),
            ),
            None => serializer.serialize_none(),
        }
    }

    /// Read a recorded recovery: the utterance is recovered, by its parser's
    /// own record, in exactly those domains. A present field is always a
    /// record; `null` is refused.
    pub(in super::super) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<RecoveryRecord>, D::Error> {
        let entries = Vec::<WireRecovery>::deserialize(deserializer)?;
        // Reading the record back, not recording a new recovery: the finding
        // was the producer's. An empty list is a recovery with no domain, as
        // earlier writers wrote it; `undomained` says so explicitly.
        let mut record = RecoveryRecord::undomained();
        let mut entries = entries.into_iter();
        if let Some(first) = entries.next() {
            record = match first {
                WireRecovery::Domain(tier) => RecoveryRecord::of_tier(tier),
                WireRecovery::Undomained(Undomained::Undomained) => RecoveryRecord::undomained(),
            };
        }
        for entry in entries {
            match entry {
                WireRecovery::Domain(tier) => record.mark(tier),
                WireRecovery::Undomained(Undomained::Undomained) => record.mark_undomained(),
            }
        }
        Ok(Some(record))
    }
}

/// Runtime parse provenance used to decide whether alignment comparisons are trustworthy.
///
/// The value stores one taint bit per [`ParseHealthTier`].
/// [`ParseHealth::untainted`] sets none of them, so all tracked tiers are
/// considered clean until a parser marks recovery-tainted domains. There is
/// deliberately no `Default`; see that constructor for why.
///
/// # References
///
/// - [Dependent tiers](https://talkbank.org/0info/manuals/CHAT.html#DependentTiers)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParseHealth {
    /// Bitset of recovery-tainted tiers keyed by [`ParseHealthTier`].
    tainted_tiers: u16,
    /// Whether a recovery was recorded that withdraws no alignment domain
    /// (a damaged `%com`, custom or unsupported tier): its own state, so an
    /// empty bitset never means both "clean" and "recovered".
    undomained: UndomainedRecovery,
}

/// A recovery that belongs to no alignment domain, recorded or not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum UndomainedRecovery {
    /// None recorded.
    Absent,
    /// A parser recovered from damage in a tier no relationship reads.
    Recorded,
}

impl UndomainedRecovery {
    const fn joined(self, other: Self) -> Self {
        match (self, other) {
            (Self::Absent, Self::Absent) => Self::Absent,
            (Self::Recorded, _) | (_, Self::Recorded) => Self::Recorded,
        }
    }
}

/// Tier domains tracked by parse-health taint bits.
///
/// # References
///
/// - [Dependent tiers](https://talkbank.org/0info/manuals/CHAT.html#DependentTiers)
#[repr(u8)]
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum ParseHealthTier {
    /// Main utterance tier.
    Main,
    /// Morphological analysis tier (%mor).
    Mor,
    /// Grammatical relations tier (%gra).
    Gra,
    /// Phonological transcription tier (%pho).
    Pho,
    /// Word-level timing tier (%wor).
    Wor,
    /// Model phonology tier (%mod).
    Mod,
    /// Gesture/sign tier (%sin).
    Sin,
    /// Syllabified model phonology tier (%modsyl).
    Modsyl,
    /// Syllabified actual phonology tier (%phosyl).
    Phosyl,
    /// Phone alignment tier (%phoaln).
    Phoaln,
    /// Phone interval tier (%phoint).
    Phoint,
}

// The list holds every variant once, in order: each entry's discriminant is
// its index, and the list ends at the variant `is_last` names, whose
// exhaustive match stops compiling when a variant is added.
const _: () = {
    let mut index = 0;
    while index < ParseHealthTier::ALL.len() {
        assert!(ParseHealthTier::ALL[index] as usize == index);
        index += 1;
    }
    assert!(ParseHealthTier::ALL[ParseHealthTier::ALL.len() - 1].is_last());
};

impl ParseHealthTier {
    /// Return the taint bit corresponding to this tier.
    const fn bit(self) -> u16 {
        1u16 << (self as u8)
    }

    /// Every tier, in declaration order: the one list, whose length the
    /// compiler checks against the enum's variant count below, and whose
    /// order the bit layout follows (`bit` is the discriminant).
    const ALL: [Self; 11] = [
        Self::Main,
        Self::Mor,
        Self::Gra,
        Self::Pho,
        Self::Wor,
        Self::Mod,
        Self::Sin,
        Self::Modsyl,
        Self::Phosyl,
        Self::Phoaln,
        Self::Phoint,
    ];

    /// Every tier, in declaration order.
    pub fn all() -> impl Iterator<Item = Self> {
        Self::ALL.into_iter()
    }

    /// Whether this is the last tier in declaration order. Exhaustive, so a
    /// new tier breaks compilation here until it is placed, and then the
    /// check on [`Self::ALL`] fails until it is listed.
    const fn is_last(self) -> bool {
        match self {
            Self::Phoint => true,
            Self::Main
            | Self::Mor
            | Self::Gra
            | Self::Pho
            | Self::Wor
            | Self::Mod
            | Self::Sin
            | Self::Modsyl
            | Self::Phosyl
            | Self::Phoaln => false,
        }
    }
}

impl ParseHealth {
    /// A bitset with nothing tainted yet: the identity a parser taints into.
    ///
    /// # Why this is not `Default`
    ///
    /// `Default` is the wrong name for it, next to a type built to draw
    /// exactly the distinction that name blurs. [`ParseHealthState`] separates
    /// `Unknown` from `Clean` because "nobody computed this" and "this was
    /// computed and is clean" are different facts with different consequences
    /// for alignment. A `ParseHealth::default()` would read as the first and
    /// mean the second, so a value that arrived by defaulting would be
    /// indistinguishable from one a parser had established. Every caller is
    /// an accumulator start, and `untainted()` says so.
    #[must_use]
    pub const fn untainted() -> Self {
        Self {
            tainted_tiers: 0,
            undomained: UndomainedRecovery::Absent,
        }
    }

    /// Every domain tainted: a recorded recovery on provenance that vouched
    /// for no tier, so none is trusted.
    #[must_use]
    pub const fn vouching_nothing() -> Self {
        let mut health = Self::untainted();
        health.mark(ParseHealthTier::Main);
        health.mark_all_dependents();
        health
    }

    /// Every domain tainted in either.
    #[must_use]
    pub const fn joined(self, other: Self) -> Self {
        Self {
            tainted_tiers: self.tainted_tiers | other.tainted_tiers,
            undomained: self.undomained.joined(other.undomained),
        }
    }

    /// Build explicit runtime provenance from one concrete parse-health bitset.
    #[must_use]
    pub const fn into_state(self) -> ParseHealthState {
        // The one check that turns a domain set into a record: a record is
        // never empty, so an empty set is a clean parse.
        if self.records_recovery() {
            ParseHealthState::Tainted(RecoveryRecord(self))
        } else {
            ParseHealthState::Clean
        }
    }

    /// Whether any recovery is recorded: a tainted domain, or one that
    /// withdraws no domain.
    #[must_use]
    pub const fn records_recovery(&self) -> bool {
        !self.has_no_tainted_domain() || matches!(self.undomained, UndomainedRecovery::Recorded)
    }

    /// Record a recovery that withdraws no domain.
    const fn mark_undomained(&mut self) {
        self.undomained = UndomainedRecovery::Recorded;
    }

    /// Returns `true` when no alignment domain is tainted. This is not "no
    /// recovery": an undomained recovery (a damaged `%com`) taints no
    /// domain, so use [`Self::records_recovery`] to ask whether the parser
    /// recovered at all.
    #[must_use]
    pub const fn has_no_tainted_domain(&self) -> bool {
        self.tainted_tiers == 0
    }

    /// Returns `true` when the given tier has not been tainted.
    #[must_use]
    pub const fn is_tier_clean(&self, tier: ParseHealthTier) -> bool {
        self.tainted_tiers & tier.bit() == 0
    }

    /// Returns `true` when the given tier has already been tainted.
    #[must_use]
    pub const fn is_tier_tainted(&self, tier: ParseHealthTier) -> bool {
        !self.is_tier_clean(tier)
    }

    /// Set one tier's taint bit: the model's own observation of a kept
    /// item, or a record read back from the wire. Never a parser's route.
    pub(crate) const fn mark(&mut self, tier: ParseHealthTier) {
        self.tainted_tiers |= tier.bit();
    }

    /// Set every dependent alignment domain's taint bit (see [`Self::mark`]).
    pub(crate) const fn mark_all_dependents(&mut self) {
        self.tainted_tiers |= ParseHealthTier::Mor.bit()
            | ParseHealthTier::Gra.bit()
            | ParseHealthTier::Pho.bit()
            | ParseHealthTier::Wor.bit()
            | ParseHealthTier::Mod.bit()
            | ParseHealthTier::Sin.bit()
            | ParseHealthTier::Modsyl.bit()
            | ParseHealthTier::Phosyl.bit()
            | ParseHealthTier::Phoaln.bit()
            | ParseHealthTier::Phoint.bit();
    }

    /// Returns whether main-tier to `%mor` alignment checks are safe to run.
    ///
    /// Requires both source (main) and target (`%mor`) tiers to be parse-clean.
    #[must_use]
    pub const fn can_align_main_to_mor(&self) -> bool {
        self.is_tier_clean(ParseHealthTier::Main) && self.is_tier_clean(ParseHealthTier::Mor)
    }

    /// Returns whether `%mor` to `%gra` alignment checks are safe to run.
    ///
    /// This gate prevents cascading errors when either morphology or dependency
    /// parsing has recovered from malformed input.
    #[must_use]
    pub const fn can_align_mor_to_gra(&self) -> bool {
        self.is_tier_clean(ParseHealthTier::Mor) && self.is_tier_clean(ParseHealthTier::Gra)
    }

    /// Returns whether main-tier to `%pho` alignment checks are safe to run.
    ///
    /// Both the main tier and `%pho` tier must be untainted.
    #[must_use]
    pub const fn can_align_main_to_pho(&self) -> bool {
        self.is_tier_clean(ParseHealthTier::Main) && self.is_tier_clean(ParseHealthTier::Pho)
    }

    /// Returns whether main-tier to `%wor` alignment checks are safe to run.
    ///
    /// `%wor` alignment is skipped when parse recovery may have shifted tier slots.
    #[must_use]
    pub const fn can_resolve_wor_timing_sidecar(&self) -> bool {
        self.is_tier_clean(ParseHealthTier::Main) && self.is_tier_clean(ParseHealthTier::Wor)
    }

    /// Returns whether main-tier to `%mod` alignment checks are safe to run.
    ///
    /// `%mod` is treated symmetrically with `%pho` for parse-health gating.
    #[must_use]
    pub const fn can_align_main_to_mod(&self) -> bool {
        self.is_tier_clean(ParseHealthTier::Main) && self.is_tier_clean(ParseHealthTier::Mod)
    }

    /// Returns whether main-tier to `%sin` alignment checks are safe to run.
    ///
    /// Gesture/sign alignment should be suppressed whenever either side is tainted.
    #[must_use]
    pub const fn can_align_main_to_sin(&self) -> bool {
        self.is_tier_clean(ParseHealthTier::Main) && self.is_tier_clean(ParseHealthTier::Sin)
    }
}

impl ParseHealthState {
    /// Returns `true` when parse provenance is missing.
    #[must_use]
    pub const fn is_unknown(self) -> bool {
        matches!(self, Self::Unknown)
    }

    /// Returns `true` when parser-backed provenance marked every tracked tier clean.
    #[must_use]
    pub const fn is_clean(self) -> bool {
        matches!(self, Self::Clean)
    }

    /// Whether complete model validation may run without recovery suppression.
    /// This is eligibility for checking, not evidence that checks passed.
    #[must_use]
    pub const fn permits_validation(self) -> bool {
        matches!(self, Self::Clean | Self::Constructed)
    }

    /// Returns `true` when the given tier is known clean.
    #[must_use]
    pub const fn is_tier_clean(self, tier: ParseHealthTier) -> bool {
        match self {
            Self::Unknown => false,
            Self::Clean | Self::Constructed => true,
            Self::Tainted(record) => record.health().is_tier_clean(tier),
        }
    }

    /// Returns `true` when the given tier is known tainted.
    #[must_use]
    pub const fn is_tier_tainted(self, tier: ParseHealthTier) -> bool {
        match self {
            Self::Unknown | Self::Clean | Self::Constructed => false,
            Self::Tainted(record) => record.health().is_tier_tainted(tier),
        }
    }

    /// Returns `true` when main-tier to `%mor` alignment checks are safe to run.
    #[must_use]
    pub const fn can_align_main_to_mor(self) -> bool {
        match self {
            Self::Unknown => false,
            Self::Clean | Self::Constructed => true,
            Self::Tainted(record) => record.health().can_align_main_to_mor(),
        }
    }

    /// Returns `true` when `%mor` to `%gra` alignment checks are safe to run.
    #[must_use]
    pub const fn can_align_mor_to_gra(self) -> bool {
        match self {
            Self::Unknown => false,
            Self::Clean | Self::Constructed => true,
            Self::Tainted(record) => record.health().can_align_mor_to_gra(),
        }
    }

    /// Returns `true` when main-tier to `%pho` alignment checks are safe to run.
    #[must_use]
    pub const fn can_align_main_to_pho(self) -> bool {
        self.can_align_main_to_phonology(PhoTierType::Pho)
    }

    /// Whether the main-tier alignment with `%mod` or `%pho` is safe to run:
    /// the main tier and that tier are both known clean. The one body of
    /// the two named gates, for code generic over the phonology tier.
    pub(crate) const fn can_align_main_to_phonology(self, tier: PhoTierType) -> bool {
        self.is_tier_clean(ParseHealthTier::Main) && self.is_tier_clean(tier.health_tier())
    }

    /// Returns `true` when main-tier to `%wor` alignment checks are safe to run.
    #[must_use]
    pub const fn can_resolve_wor_timing_sidecar(self) -> bool {
        match self {
            Self::Unknown => false,
            Self::Clean | Self::Constructed => true,
            Self::Tainted(record) => record.health().can_resolve_wor_timing_sidecar(),
        }
    }

    /// Returns `true` when main-tier to `%mod` alignment checks are safe to run.
    #[must_use]
    pub const fn can_align_main_to_mod(self) -> bool {
        self.can_align_main_to_phonology(PhoTierType::Mod)
    }

    /// Returns `true` when main-tier to `%sin` alignment checks are safe to run.
    #[must_use]
    pub const fn can_align_main_to_sin(self) -> bool {
        match self {
            Self::Unknown => false,
            Self::Clean | Self::Constructed => true,
            Self::Tainted(record) => record.health().can_align_main_to_sin(),
        }
    }

    /// Returns `true` when a Phon companion tier may be bound to its source
    /// tiers: the companion and every source it reads are known clean.
    ///
    /// Which tiers those are is not restated here. It comes from the one
    /// table of companion sources, through the trust the admission asks
    /// for, so this gate cannot disagree with the admission.
    #[must_use]
    pub fn can_bind_phon_companion(self, kind: PhonTierKind) -> bool {
        match self.phon_binding_trust(kind) {
            PhonBindingTrust::Vouched => true,
            PhonBindingTrust::UnknownProvenance | PhonBindingTrust::Recovered(_) => false,
        }
    }

    /// Whether this health vouches for binding a Phon companion tier to its
    /// source tiers, and exactly what withholds that when it does not.
    ///
    /// The one question the Phon admission asks of parse health per
    /// companion. The tiers named in a [`PhonBindingTrust::Recovered`]
    /// answer are read from the same table of companion sources as the
    /// gate ([`Self::can_bind_phon_companion`]), so the answer is never
    /// "withheld, by nothing in particular".
    pub(crate) fn phon_binding_trust(self, kind: PhonTierKind) -> PhonBindingTrust {
        match self {
            Self::Unknown => PhonBindingTrust::UnknownProvenance,
            Self::Clean | Self::Constructed => PhonBindingTrust::Vouched,
            Self::Tainted(record) => {
                // The companion first, then its sources in the order a
                // message names them.
                let recovered = std::iter::once(RecoveredPhonTier::Companion(kind))
                    .chain(kind.sources().tiers().map(RecoveredPhonTier::Source))
                    .filter(|recovered| record.is_tier_tainted(recovered.health_tier()))
                    .collect::<Vec<_>>();
                match NonEmptyVec::try_from(recovered) {
                    Ok(recovered) => PhonBindingTrust::Recovered(recovered),
                    // Other tiers of the utterance were recovered; none of
                    // this binding's were.
                    Err(_) => PhonBindingTrust::Vouched,
                }
            }
        }
    }

    /// Mark one tier as tainted due to parser recovery, reported as
    /// `reported`. A recovery is never discarded: on unknown or
    /// constructed provenance, where damage cannot establish that any other
    /// tier was parsed cleanly, every domain is tainted, so the state both
    /// records the recovery and vouches for nothing.
    pub const fn taint(&mut self, tier: ParseHealthTier, reported: crate::RecoveryFinding) {
        let _: crate::RecoveryFinding = reported;
        match self {
            Self::Unknown | Self::Constructed => {
                *self = Self::Tainted(RecoveryRecord::vouching_nothing())
            }
            Self::Clean | Self::Tainted(_) => self.mark(tier),
        }
    }

    /// [`Self::taint`] without a finding: the model's own observation of a
    /// kept recovery item.
    pub(crate) const fn mark(&mut self, tier: ParseHealthTier) {
        match self {
            Self::Unknown => {}
            Self::Constructed => *self = Self::Unknown,
            Self::Clean => *self = Self::Tainted(RecoveryRecord::of_tier(tier)),
            Self::Tainted(record) => record.mark(tier),
        }
    }

    /// Record that one standard dependent tier met parse damage: its own
    /// alignment domain is tainted, if any relationship reads it, by the
    /// table a parser records a damaged tier with. Unknown provenance stays
    /// unknown. The model's own observation of a kept tier.
    pub(crate) const fn mark_dependent_tier(&mut self, kind: StandardDependentTierKind) {
        if let Some(tier) = kind.health_tier() {
            self.mark(tier);
        }
    }

    /// Record parser recovery that withdraws no alignment domain: a free-text
    /// tier whose body could not be read. The utterance is no longer
    /// parse-clean, so complete validation is not permitted (it would certify
    /// a model that lost a tier), yet every tracked domain stays clean.
    /// Unknown provenance stays unknown.
    pub(crate) const fn record_recovery_without_domain(&mut self) {
        match self {
            Self::Constructed => *self = Self::Unknown,
            Self::Clean => *self = Self::Tainted(RecoveryRecord::undomained()),
            Self::Tainted(record) => record.mark_undomained(),
            Self::Unknown => {}
        }
    }

    /// Mark all dependent-tier alignment domains as tainted, for the
    /// recovery reported as `reported`. Unknown provenance stays unknown,
    /// including the main tier.
    pub const fn taint_all_alignment_dependents(&mut self, reported: crate::RecoveryFinding) {
        let _: crate::RecoveryFinding = reported;
        match self {
            // Never discarded; see [`Self::taint`].
            Self::Unknown | Self::Constructed => {
                *self = Self::Tainted(RecoveryRecord::vouching_nothing())
            }
            Self::Clean => *self = Self::Tainted(RecoveryRecord::all_dependents()),
            Self::Tainted(record) => record.mark_all_dependents(),
        }
    }
}

/// Whether parse health vouches for binding a Phon companion tier to its
/// source tiers.
///
/// Asked once per companion ([`ParseHealthState::phon_binding_trust`]) and
/// then carried: no step after it consults parse health again. The two ways
/// trust is withheld are different facts with different wording, and the
/// recovered case names its tiers, at least one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PhonBindingTrust {
    /// Every tier of the relationship was parsed without recovery.
    Vouched,
    /// The utterance's parse provenance is unknown, so no tier of it is
    /// known clean.
    UnknownProvenance,
    /// These tiers of the relationship were recovered from parse damage.
    Recovered(NonEmptyVec<RecoveredPhonTier>),
}

/// One tier of a Phon binding that parse recovery touched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RecoveredPhonTier {
    /// The companion tier itself.
    Companion(PhonTierKind),
    /// One of the source tiers the companion reads.
    Source(PhoTierType),
}

impl RecoveredPhonTier {
    /// The parse-health domain of this tier.
    const fn health_tier(self) -> ParseHealthTier {
        match self {
            Self::Companion(kind) => kind.health_tier(),
            Self::Source(tier) => tier.health_tier(),
        }
    }

    /// The tier's CHAT prefix, such as `%phoaln` or `%mod`.
    pub(crate) const fn prefix(self) -> &'static str {
        match self {
            Self::Companion(kind) => kind.prefix(),
            Self::Source(tier) => tier.prefix(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ParseHealth, ParseHealthState, ParseHealthTier};

    /// A wire carrier for the utterance record alone.
    #[derive(serde::Serialize, serde::Deserialize)]
    struct Wire {
        #[serde(with = "super::recovery_wire")]
        recovered: Option<super::RecoveryRecord>,
    }

    /// Guards: the utterance record's wire: `"undomained"` reads as an undomained recovery
    ///   and is written back as `["undomained"]`; the empty list earlier writers wrote reads
    ///   as the same record; a domain list reads back exactly; `null` is refused.
    /// Kind: wire
    /// Not a type: the bytes are external JSON; the record type keeps every read value
    ///   non-empty, and only reading the bytes shows which value each spelling becomes.
    /// State: none.
    /// Concurrency: none.
    #[test]
    fn the_recovery_record_wire_round_trips_and_refuses_null() -> Result<(), serde_json::Error> {
        let undomained = super::RecoveryRecord::undomained();
        for written in [r#"{"recovered":["undomained"]}"#, r#"{"recovered":[]}"#] {
            let read: Wire = serde_json::from_str(written)?;
            assert_eq!(read.recovered, Some(undomained));
            assert_eq!(
                serde_json::to_string(&read)?,
                r#"{"recovered":["undomained"]}"#
            );
        }
        let read: Wire = serde_json::from_str(r#"{"recovered":["mor","gra"]}"#)?;
        assert_eq!(
            serde_json::to_string(&read)?,
            r#"{"recovered":["mor","gra"]}"#
        );
        assert!(serde_json::from_str::<Wire>(r#"{"recovered":null}"#).is_err());
        Ok(())
    }

    /// Damage in a tier is confined to that tier's own domain, and a tier
    /// no relationship reads taints nothing.
    /// Guards: Text-tier damage leaves alignment clean while PHOSYL damage stays local.
    /// Kind: policy
    /// Not a type: Closed provenance states and tier-scoped taint retain which dependency domains
    ///   can still be trusted. The dependency map must distinguish unread COM ENG TIM from the
    ///   Phosyl domain.
    /// State: none
    /// Concurrency: none
    #[test]
    fn tier_damage_taints_only_the_domain_that_reads_the_tier() {
        use crate::generated::dependent_tier_labels::StandardDependentTierKind as Kind;
        use crate::generated::phon_tier_labels::PhonTierKind;

        let damaged = |kind: Kind| super::RecoveryRecord::of_domain(kind.health_tier()).health();
        for unread in [Kind::Com, Kind::Eng, Kind::Tim] {
            // No domain is withdrawn, yet the recovery is recorded.
            assert!(damaged(unread).has_no_tainted_domain());
            assert!(damaged(unread).records_recovery());
        }
        let phosyl = damaged(Kind::Phon(PhonTierKind::Phosyl));
        assert!(phosyl.is_tier_tainted(ParseHealthTier::Phosyl));
        assert!(phosyl.is_tier_clean(ParseHealthTier::Pho));
        assert!(phosyl.is_tier_clean(ParseHealthTier::Mor));
    }

    /// Recovery no tier holds in the dependents taints every dependent alignment tier.
    /// Guards: Unknown dependent damage withdraws every dependent domain while preserving main.
    /// Kind: policy
    /// Not a type: Closed provenance states and tier-scoped taint retain which dependency domains
    ///   can still be trusted. The recovery policy widens only dependent evidence when a label
    ///   cannot be identified.
    /// State: none
    /// Concurrency: none
    #[test]
    fn taint_all_alignment_dependents_leaves_main_clean() {
        let health = super::RecoveryRecord::all_dependents().health();

        assert!(health.is_tier_clean(ParseHealthTier::Main));
        assert!(health.is_tier_tainted(ParseHealthTier::Mor));
        assert!(health.is_tier_tainted(ParseHealthTier::Gra));
        assert!(health.is_tier_tainted(ParseHealthTier::Phoaln));
    }

    /// Unknown parse provenance must not be treated as trusted-clean.
    /// Guards: Unknown provenance never grants clean-tier alignment capabilities.
    /// Kind: policy
    /// Not a type: Closed provenance states and tier-scoped taint retain which dependency domains
    ///   can still be trusted. The externally visible Unknown state must deny MOR admission before
    ///   parse evidence exists.
    /// State: none
    /// Concurrency: none
    #[test]
    fn unknown_state_is_not_clean() {
        let state = ParseHealthState::Unknown;

        assert!(state.is_unknown());
        assert!(!state.is_clean());
        assert!(!state.can_align_main_to_mor());
        assert!(!state.is_tier_clean(ParseHealthTier::Main));
    }

    /// Clean parse provenance allows alignment checks without carrying taint bits.
    /// Guards: A clean accumulator consumes into clean alignment provenance.
    /// Kind: boundary
    /// Not a type: Closed provenance states and tier-scoped taint retain which dependency domains
    ///   can still be trusted. The completed accumulator transition must preserve access to clean
    ///   MOR and GRA domains.
    /// State: none
    /// Concurrency: none
    #[test]
    fn clean_health_becomes_clean_state() {
        let state = ParseHealth::untainted().into_state();

        assert_eq!(state, ParseHealthState::Clean);
        assert!(state.can_align_main_to_mor());
        assert!(state.is_tier_clean(ParseHealthTier::Gra));
    }

    /// The trust a Phon binding is given names exactly the recovered tiers
    /// of that binding, and agrees with the gate derived from it.
    /// Guards: Binding trust names exactly its recovered companion and source tiers.
    /// Kind: policy
    /// Not a type: Closed provenance states and tier-scoped taint retain which dependency domains
    ///   can still be trusted. The Phon dependency policy must order companion Mod Pho evidence and
    ///   leave unrelated Modsyl vouched.
    /// State: none
    /// Concurrency: none
    #[test]
    fn phon_binding_trust_names_the_recovered_tiers_of_the_binding()
    -> Result<(), Box<dyn std::error::Error>> {
        use super::{PhonBindingTrust, RecoveredPhonTier};
        use crate::generated::phon_tier_labels::PhonTierKind;
        use crate::model::PhoTierType;

        let recovered = |state: ParseHealthState,
                         kind|
         -> Result<Vec<RecoveredPhonTier>, Box<dyn std::error::Error>> {
            match state.phon_binding_trust(kind) {
                PhonBindingTrust::Recovered(tiers) => Ok(tiers.into_vec()),
                other @ (PhonBindingTrust::Vouched | PhonBindingTrust::UnknownProvenance) => {
                    Err(format!("expected recovered tiers, found {other:?}").into())
                }
            }
        };
        assert_eq!(
            ParseHealthState::Unknown.phon_binding_trust(PhonTierKind::Phoaln),
            PhonBindingTrust::UnknownProvenance
        );
        assert_eq!(
            ParseHealthState::Clean.phon_binding_trust(PhonTierKind::Phoaln),
            PhonBindingTrust::Vouched
        );

        // `%pho` alone was recovered: `%phoaln` and `%phosyl` name it, and
        // `%modsyl`, which does not read it, is still vouched for.
        let mut state = ParseHealthState::Clean;
        state.taint(
            ParseHealthTier::Pho,
            crate::RecoveryFinding::for_unit_test(),
        );
        let pho = RecoveredPhonTier::Source(PhoTierType::Pho);
        assert_eq!(recovered(state, PhonTierKind::Phoaln)?, [pho]);
        assert_eq!(recovered(state, PhonTierKind::Phosyl)?, [pho]);
        assert_eq!(
            state.phon_binding_trust(PhonTierKind::Modsyl),
            PhonBindingTrust::Vouched
        );
        assert!(state.can_bind_phon_companion(PhonTierKind::Modsyl));
        assert!(!state.can_bind_phon_companion(PhonTierKind::Phoaln));

        // The companion and both sources: all three, companion first.
        state.taint(
            ParseHealthTier::Mod,
            crate::RecoveryFinding::for_unit_test(),
        );
        state.taint(
            ParseHealthTier::Phoaln,
            crate::RecoveryFinding::for_unit_test(),
        );
        assert_eq!(
            recovered(state, PhonTierKind::Phoaln)?,
            [
                RecoveredPhonTier::Companion(PhonTierKind::Phoaln),
                RecoveredPhonTier::Source(PhoTierType::Mod),
                pho,
            ]
        );
        Ok(())
    }

    /// Taint helpers withdraw existing clean provenance without creating it.
    /// Guards: GRA damage withdraws previously clean MOR-to-GRA permission.
    /// Kind: boundary
    /// Not a type: Closed provenance states and tier-scoped taint retain which dependency domains
    ///   can still be trusted. A changing recovery event must invalidate the affected domain after
    ///   initial admission.
    /// State: none
    /// Concurrency: none
    #[test]
    fn state_tainting_promotes_into_tainted_state() {
        let mut state = ParseHealthState::Clean;
        state.taint(
            ParseHealthTier::Gra,
            crate::RecoveryFinding::for_unit_test(),
        );

        assert!(state.is_tier_tainted(ParseHealthTier::Gra));
        assert!(!state.can_align_mor_to_gra());
    }
}

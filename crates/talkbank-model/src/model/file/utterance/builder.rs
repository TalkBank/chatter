//! Builder-style constructors for assembling `Utterance` values.
//!
//! `add_dependent_tier` is the consuming route for appending a typed dependent
//! tier and withdrawing stale provenance. Serialization retains append order.
//!
//! Reference: <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

use super::parse_health::{Producer, Provenance};
use super::{Utterance, UtteranceTiers};
use crate::model::dependent_tier::DependentTier;
use crate::model::{MainTier, ParseHealthState, ParseHealthTier};
use smallvec::SmallVec;

impl Utterance {
    /// Create a new utterance with only its required main tier.
    ///
    /// Runtime-derived metadata fields start in their uncomputed/empty state.
    /// Callers can then append dependent tiers in explicit serialization order
    /// via `add_dependent_tier`. Ordinary assembly does not
    /// establish parser provenance, even when components retain source spans.
    #[must_use]
    pub fn new(main: MainTier) -> Self {
        UtteranceTiers::new(main).into()
    }

    /// Read producer provenance, conservatively incorporating retained recovery.
    /// Unknown provenance stays unknown; unparsed tiers never license alignment.
    /// Tiers that record a recovery with no producer vouching for them are
    /// tainted in every domain.
    #[must_use]
    pub fn parse_health(&self) -> ParseHealthState {
        self.provenance.state(&self.tiers)
    }

    /// Whether a parser recorded that it recovered from damage in this
    /// utterance: the record of any of its tiers, serialized as
    /// `recovered`, which JSON admission refuses.
    #[must_use]
    pub fn records_parser_recovery(&self) -> bool {
        self.tiers.recorded().is_some()
    }

    /// Finish a parser's construction: observe the tiers, which carry what
    /// lowering them recorded, as parsed. Reached only through
    /// [`crate::ParseFunnel::finish_utterance`].
    pub(crate) fn finish_parse(&mut self) {
        self.forget_validation_metadata();
        self.provenance = Provenance::observe(Producer::Parser, &self.tiers);
    }

    /// Enable checks on an owned construction candidate. Only the model's
    /// consuming validation boundary may use this; failures withdraw it before
    /// returning the payload. Tiers that record a parser recovery are never
    /// observed as constructed.
    pub(crate) fn prepare_construction_validation(&mut self) {
        if matches!(self.provenance, Provenance::Withdrawn) && self.tiers.recorded().is_none() {
            self.forget_parse_provenance();
            self.provenance = Provenance::observe(Producer::Construction, &self.tiers);
        }
    }

    /// Prepare a member of an immutable completed edit for construction checks.
    /// Edit admission has already withdrawn its source and alignment evidence.
    pub(crate) fn prepare_completed_edit_validation(&mut self) {
        self.provenance = Provenance::observe(Producer::Construction, &self.tiers);
    }

    /// Clear construction metadata even when a refusal preceded preparation.
    pub(crate) fn withdraw_construction_runtime(&mut self) {
        if matches!(
            self.provenance,
            Provenance::Constructed(_) | Provenance::Withdrawn
        ) {
            self.forget_parse_provenance();
        }
    }

    /// Withdraw provenance and its derived alignment results after reconstruction.
    /// This can remove trust but cannot establish clean parser provenance.
    /// A recorded parser recovery survives: it is on the tiers, and
    /// withdrawal removes trust, never a recovery.
    pub fn forget_parse_provenance(&mut self) {
        self.provenance = Provenance::Withdrawn;
        self.alignments = Default::default();
    }

    /// Withdraw every runtime observation affected by an unrestricted model edit.
    pub(crate) fn forget_edit_metadata(&mut self) {
        self.provenance = Provenance::Withdrawn;
        self.forget_validation_metadata();
    }

    /// Withdraw computations without changing the source's parse-health evidence.
    pub(crate) fn forget_validation_metadata(&mut self) {
        self.alignments = Default::default();
    }

    /// Record a recovery a parser made in this utterance, reported as
    /// `reported`, that no tier it kept holds (`recovery`), after the
    /// utterance was finished: on the main tier, with the region it lies
    /// in, and observe the tiers again as the same producer did. The one
    /// route to an unheld record on a finished utterance;
    /// `UtteranceTiers::record_unheld` is the same record before it is
    /// finished.
    pub fn record_unheld(&mut self, recovery: UnheldRecovery, reported: crate::RecoveryFinding) {
        self.forget_validation_metadata();
        self.tiers.record_unheld(recovery, reported);
        self.provenance = self.provenance.reobserved(&self.tiers);
    }

    /// Record a recovery the main tier holds, reported as `reported`: the
    /// funnel's sweep, for an error inside the main tier or between the
    /// utterance's tiers where no recorded region lies.
    ///
    /// Public because it can only taint: a record joins what the tiers hold
    /// and the provenance is observed again by the same producer, so no
    /// call can make an utterance cleaner than it was.
    pub fn record_main_recovery(&mut self, reported: crate::RecoveryFinding) {
        let _: crate::RecoveryFinding = reported;
        self.forget_validation_metadata();
        self.tiers
            .main
            .record(crate::model::RecoveryRecord::of_tier(ParseHealthTier::Main));
        self.provenance = self.provenance.reobserved(&self.tiers);
    }

    /// Record a recovery, reported as `reported`, on every dependent tier
    /// `holds` accepts: in its own alignment domain when a relationship reads
    /// it (`%mor`, `%gra`, ...), otherwise as a recovery with no domain
    /// (`%com`, a user-defined or unsupported tier), so damage in one tier
    /// never withdraws the others. Public for the reason
    /// [`Self::record_main_recovery`] is: it can only taint.
    pub fn record_dependent_recovery(
        &mut self,
        reported: crate::RecoveryFinding,
        mut holds: impl FnMut(&crate::model::DependentTierEntry) -> bool,
    ) {
        let _: crate::RecoveryFinding = reported;
        self.forget_validation_metadata();
        for entry in self
            .tiers
            .dependent_tiers
            .iter_mut()
            .filter(|entry| holds(entry))
        {
            entry.record(crate::model::RecoveryRecord::of_domain(entry.health_tier()));
        }
        self.provenance = self.provenance.reobserved(&self.tiers);
    }

    /// Append one tier a parser lowered after this utterance was finished
    /// (a recovered tier adjacent to it); the entry carries its own record.
    /// Reached only through [`crate::ParseFunnel::append_parsed_tier`].
    ///
    /// The one route that adds a tier to a finished utterance, with one
    /// provenance policy: a parsed utterance is observed as parsed again,
    /// with the tier; any other provenance (unknown, withdrawn, or what a
    /// construction check observed) is withdrawn, since no producer has
    /// seen the tiers as they now are. A parse is never minted on tiers no
    /// parse finished, and a construction check never vouches for a tier it
    /// did not see. A deferred tier joins its utterance before the
    /// utterance is finished, so it needs no route of its own.
    pub(crate) fn append_parsed_tier(
        mut self: Box<Self>,
        entry: crate::model::DependentTierEntry,
    ) -> Box<Self> {
        self.forget_validation_metadata();
        self.tiers.dependent_tiers.push(entry);
        self.provenance = match self.provenance {
            Provenance::Parsed(_) => Provenance::observe(Producer::Parser, &self.tiers),
            Provenance::Withdrawn | Provenance::Constructed(_) => Provenance::Withdrawn,
        };
        self
    }

    /// Appends one dependent tier in serialization order.
    ///
    /// Ordering is significant for roundtrip fidelity and duplicate-tier diagnostics.
    /// A new payload withdraws prior parse provenance and alignment metadata;
    /// a parser must finish admission after collecting all tiers and recovery.
    #[must_use]
    pub fn add_dependent_tier(mut self, tier: DependentTier) -> Self {
        self.forget_edit_metadata();
        self.tiers.dependent_tiers.push(tier.into());
        self
    }
}

/// What a parser recovered from in an utterance that no tier it kept
/// holds, and where in the source it lies. The main tier records it, with
/// the region: the one tier every utterance, and every rebuild of one from
/// its parts, carries, so no change to the dependent tiers moves or drops
/// it. The region is what lets the funnel's sweep place an error it finds
/// there on this record rather than on the main tier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnheldRecovery {
    /// Content of the utterance no tier holds (an unrecognized stretch
    /// between its tiers), at this region: the main tier and every
    /// dependent domain.
    Utterance(crate::Span),
    /// A dependent tier that could not be read, or recovery adjacent to the
    /// utterance, at this region: every dependent domain.
    Dependents(crate::Span),
    /// A dependent tier whose lowering kept no tier: its own domain, or
    /// none.
    DroppedTier {
        /// The tier's standard kind (`None`: a user-defined or unsupported
        /// tier, which has no domain).
        kind: Option<crate::generated::dependent_tier_labels::StandardDependentTierKind>,
        /// The tier's line.
        region: crate::Span,
    },
}

impl UnheldRecovery {
    const fn record(self) -> crate::model::RecoveryRecord {
        match self {
            Self::Utterance(_) => crate::model::RecoveryRecord::of_tier(ParseHealthTier::Main)
                .joined_record(crate::model::RecoveryRecord::all_dependents()),
            Self::Dependents(_) => crate::model::RecoveryRecord::all_dependents(),
            Self::DroppedTier {
                kind: Some(kind), ..
            } => crate::model::RecoveryRecord::of_domain(kind.health_tier()),
            Self::DroppedTier { kind: None, .. } => crate::model::RecoveryRecord::undomained(),
        }
    }

    /// Where the recovery lies in the source.
    #[must_use]
    pub const fn region(self) -> crate::Span {
        match self {
            Self::Utterance(region)
            | Self::Dependents(region)
            | Self::DroppedTier { region, .. } => region,
        }
    }
}

/// What a parser's lowering of one dependent tier left: the tier, or no
/// tier for the line it lowered and the error it reported for losing it.
///
/// A drop carries its [`crate::RecoveryFinding`], so a lowering that keeps
/// no tier and records nothing about it is unrepresentable: the utterance
/// always records the dropped line, in its own domain, and the sweep places
/// an error there on that record.
#[derive(Debug)]
pub enum DependentLowering {
    /// The lowering kept this tier, with what lowering it reported.
    Kept {
        /// The tier.
        entry: crate::model::DependentTierEntry,
        /// Whether its lowering reported an error: a damaged tier records
        /// the recovery in its own domain.
        parse: crate::TierParse,
    },
    /// The lowering kept no tier for the line at `region`.
    Dropped {
        /// The line's standard kind (`None`: a user-defined or unsupported
        /// tier).
        kind: Option<crate::generated::dependent_tier_labels::StandardDependentTierKind>,
        /// The line.
        region: crate::Span,
        /// The error reported for the line it could not keep.
        reported: crate::RecoveryFinding,
    },
}

/// An utterance's tiers while a parser lowers them, before
/// [`crate::ParseFunnel::finish_utterance`] observes them as parsed.
///
/// The parser-side form of [`UtteranceTiers`]: its dependent tiers are added
/// only through [`Self::attach_lowered`] and [`Self::insert_lowered`], one
/// attach policy, so a kept tier always records what lowering it reported
/// and a dropped one always leaves its record. There is no conversion from
/// [`UtteranceTiers`], but any caller can build one from parts
/// ([`Self::new`], [`DependentLowering::Kept`]); what keeps authored parts
/// from becoming parsed tiers is that only a [`crate::ParseFunnel`]
/// finishes one, and only a backend's own parse opens a funnel (with the
/// residual [`crate::ParseFindings`] states). It reads as [`UtteranceTiers`]
/// (`Deref`) and is never mutable as one.
#[derive(Debug)]
pub struct LoweredTiers(UtteranceTiers);

impl LoweredTiers {
    /// Begin lowering an utterance whose main tier is lowered; the main
    /// tier keeps its own recovery record.
    #[must_use]
    pub fn new(main: MainTier) -> Self {
        Self(UtteranceTiers::new(main))
    }

    /// Attach what a parser's lowering of one dependent tier left, after
    /// every tier attached so far: a kept tier records its own damage, and
    /// a dropped one leaves an unheld record of the dropped line, in its
    /// own domain, at its line.
    pub fn attach_lowered(&mut self, lowered: DependentLowering) {
        match lowered {
            DependentLowering::Kept { mut entry, parse } => {
                entry.record_parse(parse);
                self.0.dependent_tiers.push(entry);
            }
            DependentLowering::Dropped {
                kind,
                region,
                reported,
            } => self.record_unheld(UnheldRecovery::DroppedTier { kind, region }, reported),
        }
    }

    /// [`Self::attach_lowered`] at dependent-tier position `index` (a tier
    /// lowered apart from its utterance, placed at its source position).
    ///
    /// # Errors
    ///
    /// Gives `lowered` back when `index` is past the end: the plan and the
    /// utterance disagree, which the caller reports as a tool failure, never
    /// a clamped position.
    pub fn insert_lowered(
        &mut self,
        index: usize,
        lowered: DependentLowering,
    ) -> Result<(), Box<DependentLowering>> {
        match lowered {
            DependentLowering::Kept { mut entry, parse } => {
                if index > self.0.dependent_tiers.len() {
                    return Err(Box::new(DependentLowering::Kept { entry, parse }));
                }
                entry.record_parse(parse);
                self.0.dependent_tiers.insert(index, entry);
                Ok(())
            }
            dropped @ DependentLowering::Dropped { .. } => {
                self.attach_lowered(dropped);
                Ok(())
            }
        }
    }

    /// Record a recovery, reported as `reported`, that no tier holds, on the
    /// main tier with the region it lies in.
    pub fn record_unheld(&mut self, recovery: UnheldRecovery, reported: crate::RecoveryFinding) {
        self.0.record_unheld(recovery, reported);
    }

    /// The tiers, for [`crate::ParseFunnel::finish_utterance`].
    pub(crate) fn into_tiers(self) -> UtteranceTiers {
        self.0
    }
}

impl std::ops::Deref for LoweredTiers {
    type Target = UtteranceTiers;
    fn deref(&self) -> &UtteranceTiers {
        &self.0
    }
}

impl UtteranceTiers {
    /// Record a recovery, reported as `reported`, that no tier holds, on the
    /// main tier with the region it lies in.
    pub(crate) fn record_unheld(
        &mut self,
        recovery: UnheldRecovery,
        reported: crate::RecoveryFinding,
    ) {
        let _: crate::RecoveryFinding = reported;
        self.main
            .record_unheld(recovery.record(), recovery.region());
    }

    /// Begin authored tier construction without any runtime observations.
    /// The main tier keeps its own recovery record.
    #[must_use]
    pub fn new(main: MainTier) -> Self {
        Self {
            main,
            preceding_headers: SmallVec::new(),
            dependent_tiers: SmallVec::new(),
        }
    }
}
impl From<UtteranceTiers> for Utterance {
    /// An utterance of `tiers` that no producer vouches for: their recovery
    /// records, on each tier, are kept.
    fn from(tiers: UtteranceTiers) -> Self {
        Self {
            tiers,
            provenance: Provenance::Withdrawn,
            alignments: Default::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::model::{
        BulletContent, ComTier, DependentTier, MainTier, MainTierLocations, ParseHealthState,
        ParseHealthTier, RecoveryRecord, Terminator, Utterance,
    };

    fn com_entry() -> Result<crate::model::DependentTierEntry, String> {
        let content = BulletContent::from_text("x").map_err(|error| format!("{error:?}"))?;
        Ok(DependentTier::Com(ComTier::new(crate::Location::Unlocated, content)).into())
    }

    fn utterance() -> Box<Utterance> {
        Box::new(Utterance::new(MainTier::new(
            MainTierLocations::UNLOCATED,
            "CHI",
            vec![],
            Terminator::Period {
                location: crate::Location::Unlocated,
            },
        )))
    }

    /// Guards: appending a parser-lowered tier keeps the utterance's provenance class: an
    ///   unknown (constructed) utterance is never upgraded to a clean parse, and a recovery
    ///   the tier records then vouches for nothing; a parse-clean one stays clean or records
    ///   the recovery the tier carries.
    /// Kind: policy
    /// Not a type: the provenance class is a runtime value of one utterance type; which
    ///   state each class leads to is the policy this pins.
    /// State: none.
    /// Concurrency: none.
    #[test]
    fn appending_a_parsed_tier_never_upgrades_unknown_provenance() -> Result<(), String> {
        let funnel = crate::ParseFunnel::for_unit_test();
        let damaged = || -> Result<_, String> {
            let mut entry = com_entry()?;
            entry.record_parse(crate::TierParse::Damaged(
                crate::RecoveryFinding::for_unit_test(),
            ));
            Ok(entry)
        };
        let unknown = funnel.append_parsed_tier(utterance(), com_entry()?);
        assert_eq!(unknown.parse_health(), ParseHealthState::Unknown);

        let recovered = funnel.append_parsed_tier(utterance(), damaged()?);
        assert_eq!(
            recovered.parse_health(),
            ParseHealthState::Tainted(RecoveryRecord::vouching_nothing())
        );

        let parsed = Box::new(
            funnel.finish_utterance(super::LoweredTiers::new(utterance().into_tiers().main)),
        );
        assert_eq!(parsed.parse_health(), ParseHealthState::Clean);
        let still_clean = funnel.append_parsed_tier(parsed.clone(), com_entry()?);
        assert_eq!(still_clean.parse_health(), ParseHealthState::Clean);
        let now_recovered = funnel.append_parsed_tier(parsed, damaged()?);
        assert!(now_recovered.records_parser_recovery());
        assert!(
            now_recovered
                .parse_health()
                .is_tier_clean(ParseHealthTier::Mor)
        );
        Ok(())
    }
}

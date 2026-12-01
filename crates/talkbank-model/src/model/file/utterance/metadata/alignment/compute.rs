use super::diagnostics::{TierSide, blocked_alignment_warning};
use super::units::AlignmentSources;
use crate::Utterance;
use crate::alignment::{MainPhonologyPositions, PhonAlignmentOutcomes};
use crate::model::{AlignmentSet, ParseHealthState, ParseHealthTier};
use crate::validation::utterance::{JudgedPhonSources, PhonAdmission};

/// The aligned value and the provenance observed while computing it.
/// The report's optional findings belong to the same observation.
struct CompletedAlignments<Findings> {
    set: AlignmentSet,
    health: ParseHealthState,
    findings: Findings,
}

impl Utterance {
    /// Recompute all derived alignment metadata for this utterance.
    ///
    /// This caller only wants the metadata, so the Phon admission records
    /// its outcomes and builds no diagnostic. A Phon outcome holds positions
    /// and counts only, so there is none to store either; a later `validate`
    /// admits the tiers as they then are and states every Phon rule.
    pub fn compute_alignments(&mut self) {
        self.compute_alignments_with(|judged| (PhonAdmission::record(judged), ()));
    }

    /// Recompute alignment metadata and return the parse health and Phon
    /// findings observed by that computation.
    ///
    /// For the alignment phase, which keeps each utterance's findings for
    /// the validation of that same utterance, so the Phon companion tiers
    /// are admitted once.
    #[must_use = "report the findings in the validation of this utterance, or call `compute_alignments`"]
    pub(crate) fn compute_alignments_carrying(
        &mut self,
    ) -> (
        ParseHealthState,
        Option<crate::validation::utterance::PhonFindings>,
    ) {
        self.compute_alignments_with(PhonAdmission::record_carrying)
    }

    /// This utterance's alignments as the alignment phase computed them, for
    /// [`crate::validation::AlignedUtterance`].
    ///
    /// Every utterance of an aligned or valid file holds its computed set, so
    /// this borrows it. The reader stays total without a sentinel or a panic:
    /// an utterance that somehow held none would get the same set computed
    /// now, from the same tiers, which is the value the phase stores.
    pub(crate) fn aligned_alignments(&self) -> std::borrow::Cow<'_, AlignmentSet> {
        use super::super::super::alignment_metadata::AlignmentMetadata;
        match &self.alignments {
            AlignmentMetadata::Computed(set) => std::borrow::Cow::Borrowed(set),
            AlignmentMetadata::Uncomputed => std::borrow::Cow::Owned(
                self.computed_alignments(|judged| (PhonAdmission::record(judged), ()))
                    .set,
            ),
        }
    }

    /// The one alignment computation. `phon` runs the Phon admission and
    /// returns its outcomes with whatever else that caller keeps of it.
    ///
    /// The `%mod` and `%pho` tiers are judged under D8 once, here: the
    /// main-tier alignments and the Phon admission read the same verdict.
    fn compute_alignments_with<F>(
        &mut self,
        phon: impl FnOnce(&JudgedPhonSources<'_, '_>) -> (PhonAlignmentOutcomes, F),
    ) -> (ParseHealthState, F) {
        let CompletedAlignments {
            set,
            health,
            findings,
        } = self.computed_alignments(phon);
        self.alignments = super::super::super::alignment_metadata::AlignmentMetadata::Computed(set);
        (health, findings)
    }

    /// Every alignment of the utterance as it stands, read without editing it.
    fn computed_alignments<F>(
        &self,
        phon: impl FnOnce(&JudgedPhonSources<'_, '_>) -> (PhonAlignmentOutcomes, F),
    ) -> CompletedAlignments<F> {
        let (sources, phon_tiers) = AlignmentSources::capture(self);
        phon_tiers.with_judged(|judged| self.complete_from_sources(sources, judged, phon))
    }

    fn complete_from_sources<F>(
        &self,
        sources: AlignmentSources<'_>,
        judged: &JudgedPhonSources<'_, '_>,
        phon: impl FnOnce(&JudgedPhonSources<'_, '_>) -> (PhonAlignmentOutcomes, F),
    ) -> CompletedAlignments<F> {
        let health = judged.health();
        // A timing sidecar has no structural error stream. A parse-tainted
        // source keeps its unit inventory but leaves the summary absent.
        let wor_timings = if health.can_resolve_wor_timing_sidecar() {
            sources.wor_sidecar()
        } else {
            None
        };
        let mor = sources.mor.map(|inventory| {
            if health.can_align_main_to_mor() {
                sources.main_mor.align(inventory.tier())
            } else {
                crate::alignment::MorAlignment::blocked(blocked_alignment_warning(
                    health,
                    "main↔%mor",
                    TierSide {
                        label: "main tier",
                        location: self.main.location,
                        tier: ParseHealthTier::Main,
                    },
                    TierSide {
                        label: "%mor tier",
                        location: inventory.tier().location,
                        tier: ParseHealthTier::Mor,
                    },
                ))
            }
        });

        let gra = sources.mor.zip(sources.gra).map(|(inventory, gra)| {
            if health.can_align_mor_to_gra() {
                inventory.align(gra)
            } else {
                crate::alignment::GraAlignment::blocked(blocked_alignment_warning(
                    health,
                    "%mor↔%gra",
                    TierSide {
                        label: "%mor tier",
                        location: inventory.tier().location,
                        tier: ParseHealthTier::Mor,
                    },
                    TierSide {
                        label: "%gra tier",
                        location: gra.location,
                        tier: ParseHealthTier::Gra,
                    },
                ))
            }
        });

        let pho = Self::main_to_phonology::<crate::alignment::PhoSource>(
            health,
            judged,
            &sources.main_phonology,
        );

        let mod_ = Self::main_to_phonology::<crate::alignment::ModSource>(
            health,
            judged,
            &sources.main_phonology,
        );

        let sin = sources.sin.map(|tier| {
            if health.can_align_main_to_sin() {
                sources.main_sin.align(tier)
            } else {
                crate::alignment::SinAlignment::blocked(blocked_alignment_warning(
                    health,
                    "main↔%sin",
                    TierSide {
                        label: "main tier",
                        location: self.main.location,
                        tier: ParseHealthTier::Main,
                    },
                    TierSide {
                        label: "%sin tier",
                        location: tier.location,
                        tier: ParseHealthTier::Sin,
                    },
                ))
            }
        });

        // Phon companions. One admission decides each companion's recorded
        // outcome and finds every Phon rule it breaks, so presence is judged
        // in one place and a refused tier is recorded as refused, never as an
        // absent entry. The outcomes are stored as the admission built them;
        // its diagnostics, the skipped-binding warning included, are never
        // stored.
        let (phon, kept) = phon(judged);
        let units = sources.into_units();
        CompletedAlignments {
            set: AlignmentSet {
                units,
                mor,
                gra,
                pho,
                wor_timings,
                mod_,
                sin,
                phon,
            },
            health,
            findings: kept,
        }
    }

    /// The main-tier alignment with the `S` phonology tier (`%mod` or
    /// `%pho`): computed when parse health vouches for both tiers, replaced
    /// by the warning that says why not otherwise, and `None` when the
    /// utterance has no parsed `S` tier. One body for both tiers; the
    /// parse-health domain and the tier's name follow from `S`.
    fn main_to_phonology<S: crate::validation::utterance::PhonSide>(
        health: crate::model::ParseHealthState,
        judged: &JudgedPhonSources<'_, '_>,
        source: &MainPhonologyPositions<'_>,
    ) -> Option<crate::alignment::PhonologyAlignment<S::Index>> {
        let judged = judged.judged::<S>()?;
        let tier = judged.tier();
        Some(if health.can_align_main_to_phonology(S::TIER) {
            source.align_judged(judged)
        } else {
            crate::alignment::PhonologyAlignment::blocked(blocked_alignment_warning(
                health,
                &format!("main↔{}", S::TIER.prefix()),
                TierSide {
                    label: "main tier",
                    location: source.location(),
                    tier: ParseHealthTier::Main,
                },
                TierSide {
                    label: S::TIER_NAME,
                    location: tier.body().location,
                    tier: S::TIER.health_tier(),
                },
            ))
        })
    }
}

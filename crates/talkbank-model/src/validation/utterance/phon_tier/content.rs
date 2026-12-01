//! Consumers of admitted syllable grammar and source-owned alignment slots.
//!
//! Each admitted companion is read once. Its rule findings and, when the
//! alignment set records the relationship, its binding come from the same
//! pass: [`Admitted::report`] for the findings alone, [`Bound::conclude`]
//! for both.

use crate::alignment::{
    PhoalnBindings, PhoalnSlot, PhonAlignmentOutcome, SylBindings, SylCountMismatch,
};
use crate::model::PhoTierType;
use crate::model::dependent_tier::{PhonRule, PhonSource, PhonSourceWord, SylRelation};
use crate::model::{PhoalnSlots, PhoalnWordBinding, SourceSlotCount};
use crate::{ErrorCode, Location, ParseError};

use super::sources::{AlignmentSources, ReconstructionSource, Side};
use super::{
    Admitted, AdmittedAlignment, AdmittedSyllables, Bound, Findings, Ordinal, SylWords, numbered,
};

impl<R: SylRelation> AdmittedSyllables<'_, R>
where
    R::Sources: Side,
{
    /// The binding of this tier to its source: the two word counts, from
    /// which rule 1.4 and the bound positions both follow. `None` when the
    /// source has no words to count.
    fn binding(&self) -> Option<SylBindings<<R::Sources as PhonSource>::Index>> {
        match &self.source {
            ReconstructionSource::Admitted(source) => {
                Some(SylBindings::new(self.words.len(), source.len()))
            }
            ReconstructionSource::Withheld => None,
        }
    }

    fn count_diagnostic(&self, mismatch: SylCountMismatch) -> ParseError {
        ParseError::at_location(
            R::COUNT_MISMATCH,
            self.location,
            format!(
                "{} has {} words but {} has {} ({})",
                R::KIND.prefix(),
                mismatch.words(),
                <R::Sources as PhonSource>::TIER.prefix(),
                mismatch.source_words(),
                PhonRule::SylCount.citation()
            ),
        )
    }

    /// Every rule of the tier, in the order they are reported: 1.2 for each
    /// word, then 1.4, then 1.3 for each word. Returns the binding the
    /// count rule was judged from, when the source has words to count.
    fn rules<F: Findings>(
        &self,
        findings: &mut F,
    ) -> Option<SylBindings<<R::Sources as PhonSource>::Index>> {
        let binding = self.binding();
        let report_count = |findings: &mut F| {
            if let Some(mismatch) = binding.as_ref().and_then(SylBindings::count_mismatch) {
                findings.find(|| self.count_diagnostic(mismatch));
            }
        };
        // The per-word rules are stated from the words' tokens, which exist
        // only when someone reads the findings.
        let words = match &self.words {
            SylWords::Tokenized(words) => words,
            SylWords::Counted(_) => {
                report_count(findings);
                return binding;
            }
        };
        // Illegal constituent codes are semantic, not grammar failures. Their
        // original characters remain available to reconstruction under rule 1.3.
        for (ordinal, word) in numbered(words) {
            for code in word.illegal_codes() {
                findings.find(|| {
                    ParseError::at_location(
                        ErrorCode::SylIllegalConstituentCode,
                        self.location,
                        format!(
                            "{} word {ordinal} has illegal constituent code '{code}' ({})",
                            R::KIND.prefix(),
                            PhonRule::SylCode.citation()
                        ),
                    )
                });
            }
        }

        // Rule 1.4 is reported with the tier's other rules.
        report_count(findings);

        // Rule 1.3 needs the source's words; without them it is skipped, and
        // the source or the withheld warning says why.
        let source = match &self.source {
            ReconstructionSource::Admitted(source) => source,
            ReconstructionSource::Withheld => return binding,
        };
        for (ordinal, (word, source)) in numbered(words.iter().zip(source.words())) {
            let expected = source.comparison_text();
            if let Err(reconstructed) = word.compare_text(expected.as_ref()) {
                findings.find(|| {
                    ParseError::at_location(
                        R::RECONSTRUCTION_MISMATCH,
                        self.location,
                        format!(
                            "{} word {ordinal} reconstructs to '{reconstructed}', but {} comparison text is '{expected}' ({})",
                            R::KIND.prefix(),
                            <R::Sources as PhonSource>::TIER.prefix(),
                            PhonRule::SylReconstruction.citation()
                        ),
                    )
                });
            }
        }
        binding
    }
}

impl<R: SylRelation> Admitted for AdmittedSyllables<'_, R>
where
    R::Sources: Side,
{
    fn report(self, findings: &mut impl Findings) {
        // The binding is two counts; a reader of findings alone drops it.
        let _ = self.rules(findings);
    }
}

impl<R: SylRelation> Bound for AdmittedSyllables<'_, R>
where
    R::Sources: Side,
{
    type Bindings = SylBindings<<R::Sources as PhonSource>::Index>;

    /// Each word is bound to the source item at its own position, for as
    /// many positions as both tiers have. The relationship `R` supplies the
    /// source's index space, so a `%modsyl` binding cannot yield a `%pho`
    /// index.
    fn conclude(self, findings: &mut impl Findings) -> PhonAlignmentOutcome<Self::Bindings> {
        // The binding holds the two counts and no diagnostic: rule 1.4 is
        // formatted only for a reader of the findings.
        match self.rules(findings) {
            Some(binding) => PhonAlignmentOutcome::Aligned(binding),
            None => PhonAlignmentOutcome::SourceUnavailable {},
        }
    }
}

impl AdmittedAlignment<'_> {
    /// Every rule of the tier, and the rows of its binding, from ONE walk of
    /// the D5 slots.
    ///
    /// Findings keep their established order: 2.2 for each word, then the
    /// count rule 2.5, then 2.3 and 2.4 for each bound word. The count is
    /// known only when the walk ends, so the per-word findings of the walk
    /// are held until it has been reported.
    ///
    /// `keep` receives the slot of each bound word, in tier order: a caller
    /// that records the binding collects them, and one that only reports
    /// passes a closure that drops them, so no row is built for it.
    ///
    /// Returns what the walk counted, or `None` when a source's words are
    /// withheld: rules 2.3 to 2.5 need both sources' words.
    fn judge<F: Findings>(
        &self,
        findings: &mut F,
        mut keep: impl FnMut(PhoalnSlot),
    ) -> Option<SourceSlotCount> {
        for ordinal in &self.grammar.null_pairs {
            findings.find(|| {
                ParseError::at_location(
                    ErrorCode::PhoalnPairMalformed,
                    self.location,
                    format!(
                        "%phoaln word {ordinal} contains a two-null pair ({})",
                        PhonRule::AlignmentNullPair.citation()
                    ),
                )
            });
        }
        let (model, actual) = match &self.sources {
            AlignmentSources::Admitted { model, actual } => (*model, *actual),
            AlignmentSources::Withheld => return None,
        };
        let mut held = Vec::new();
        let mut position = 0usize;
        // Projected source words travel through the D5 owner with their slots;
        // no optional index lookup can turn an unbound word into an empty side.
        let count = PhoalnSlots::from_admitted(model, actual).walk(self.grammar.words, |binding| {
            let ordinal = Ordinal::of(position);
            position += 1;
            let bound = match binding {
                PhoalnWordBinding::Bound(bound) => bound,
                PhoalnWordBinding::MissingAlignment | PhoalnWordBinding::SurplusAlignment => {
                    return;
                }
            };
            keep(bound.slot());
            if !F::READ {
                return;
            }
            let word = bound.word();
            let left = word
                .pairs
                .iter()
                .filter_map(|pair| pair.source())
                .map(crate::dependent_tier::AlignmentSegment::as_str);
            let right = word
                .pairs
                .iter()
                .filter_map(|pair| pair.target())
                .map(crate::dependent_tier::AlignmentSegment::as_str);
            compare_alignment_side(
                left,
                bound.model_word(),
                self.location,
                ordinal,
                PhoTierType::Mod,
                findings,
                &mut held,
            );
            compare_alignment_side(
                right,
                bound.actual_word(),
                self.location,
                ordinal,
                PhoTierType::Pho,
                findings,
                &mut held,
            );
        });
        // Rule 2.5 first, then what the walk held back. The diagnostic is
        // formatted only for a reader.
        if let Some(mismatch) = count.mismatch() {
            findings.find(|| mismatch.diagnostic(self.location));
        }
        findings.release(held);
        Some(count)
    }
}

impl Admitted for AdmittedAlignment<'_> {
    fn report(self, findings: &mut impl Findings) {
        // The slots are dropped: no row is built.
        let _ = self.judge(findings, |_slot| {});
    }
}

impl Bound for AdmittedAlignment<'_> {
    type Bindings = PhoalnBindings;

    fn conclude(self, findings: &mut impl Findings) -> PhonAlignmentOutcome<PhoalnBindings> {
        // The binding holds the bound slots and what the walk met past
        // them, and no diagnostic.
        let mut bound = Vec::new();
        match self.judge(findings, |slot| bound.push(slot)) {
            Some(count) => {
                PhonAlignmentOutcome::Aligned(PhoalnBindings::new(bound, count.excess()))
            }
            None => PhonAlignmentOutcome::SourceUnavailable {},
        }
    }
}

/// Rules 2.3 and 2.4: the non-null sides of one authored word against the
/// phones of the source word its slot holds on `side`.
fn compare_alignment_side<'a>(
    observed: impl Iterator<Item = &'a str> + Clone,
    expected: Option<&PhonSourceWord<'_>>,
    location: Location,
    word: Ordinal,
    side: PhoTierType,
    findings: &mut impl Findings,
    held: &mut Vec<ParseError>,
) {
    // Each nonnull side is a phone from this bound source word (D8). Equal
    // concatenation cannot admit a diacritic reassigned to the next phone.
    let mismatch = match expected {
        Some(source) => !observed.clone().eq(source.phones()),
        None => observed.clone().next().is_some(),
    };
    if mismatch {
        findings.hold(held, || {
            let source_label = side.prefix();
            let (code, rule) = match side {
                PhoTierType::Mod => (
                    ErrorCode::PhoalnModReconstructionMismatch,
                    PhonRule::AlignmentModel,
                ),
                PhoTierType::Pho => (
                    ErrorCode::PhoalnPhoReconstructionMismatch,
                    PhonRule::AlignmentActual,
                ),
            };
            let expected_description = match expected {
                Some(source) => format!(
                    "the source phones {:?}",
                    source.phones().collect::<Vec<_>>()
                ),
                None => "a genuinely absent source side, which requires only nulls".to_owned(),
            };
            ParseError::at_location(
                code,
                location,
                format!(
                    "%phoaln word {word} has phones {:?} on {source_label}, inconsistent with {expected_description} ({})",
                    observed.collect::<Vec<_>>(),
                    rule.citation()
                ),
            )
        });
    }
}

//! Producer-owned word tiers, held before retention or regeneration is chosen.
//!
//! The adaptive word-timing plan lowers every concrete `%wor` tier separately
//! from the retained document, with its own diagnostics. When the plan
//! finishes the tier's utterance, still inside the parse, it moves each tier
//! that lowered cleanly into the utterance at its source position, before
//! the utterance is finished, so the tier is lowered and placed by the same
//! parse and no tier leaves a parse to be placed after it. When validation
//! rejects the document, every tier holding an error inside its source span
//! is taken out again and the rest are kept. Each removal is recorded as a
//! [`RemovedTier`] carrying the diagnostics that cost it, so the smallest
//! wrong unit is refused and the evidence is never discarded.
//!
//! ```mermaid
//! stateDiagram-v2
//!     [*] --> Deferred: lower each %wor once, apart from its utterance
//!     Deferred --> Completed: consume intrinsic diagnostic admission
//!     Deferred --> ToolFailure: internal finding, regardless of severity
//!     Completed --> Removed: own lowering failed (OwnLowering)
//!     Completed --> Inserted: entry placed before its utterance is finished
//!     Inserted --> Removed: validation error inside this tier (LocatedValidation)
//!     Inserted --> Removed: errors in no word tier, remove all (UnattributedValidation)
//! ```
use std::collections::BTreeMap;
use std::sync::Arc;

use super::super::dependent_tier_dispatch::parse_wor_entry;
use super::replacement::{RemovalCause, RemovedTier, ReplacementFailure, SourceTier, TierTiming};
use crate::error::{ErrorCollector, ParseError};
use crate::generated_views::{SourceBound, WorDependentTierNode};
use crate::parser::CstNodeId;
use talkbank_model::model::{ChatFile, DependentTier, DependentTierEntry, Line, Utterance};
use talkbank_model::{CompletedDiagnostics, InternalFailure, Span};

mod candidate;
pub(super) use candidate::{CandidateVerdict, WordTimingCandidate};

/// One concrete word tier and its own lowering evidence, never a global
/// diagnostic-code filter or a tier recovered from a rendered model.
pub(crate) struct DeferredWordTier<Diagnostics = Vec<ParseError>> {
    /// The tier, lowered with no error, or the finding of the error that
    /// refused it. It joins its utterance only inside the parse that lowered
    /// it, when the plan finishes the utterance.
    entry: Result<DependentTierEntry, talkbank_model::RecoveryFinding>,
    /// Read from the lowered tier before it was held.
    timing: TierTiming,
    source: SourceTier,
    diagnostics: Diagnostics,
}

/// A source-bound tier whose complete findings exclude intrinsic tool faults.
type CompletedWordTier = DeferredWordTier<CompletedDiagnostics>;

impl DeferredWordTier {
    pub(crate) fn lower<'tree>(
        node: SourceBound<'tree, '_, WorDependentTierNode<'tree>>,
        cursor: &mut tree_sitter::TreeCursor<'tree>,
    ) -> Self {
        let errors = ErrorCollector::new();
        let lowered = parse_wor_entry(node, &errors, cursor);
        let timing = TierTiming::of(lowered.as_ref().ok().map(|lowered| lowered.tier()));
        Self {
            entry: lowered.map(|lowered| lowered.into_entry()),
            timing,
            source: SourceTier::from_word(node),
            diagnostics: errors.into_vec(),
        }
    }

    /// Consume this producer's complete findings before permitting assembly.
    /// An internal fault refuses the entire plan.
    fn admit(self) -> Result<CompletedWordTier, InternalFailure> {
        Ok(CompletedWordTier {
            source: self.source,
            diagnostics: CompletedDiagnostics::admit(self.diagnostics)?,
            entry: self.entry,
            timing: self.timing,
        })
    }
}

impl<Diagnostics> DeferredWordTier<Diagnostics> {
    /// Exact CST identity is independent of diagnostic admission.
    fn node_id(&self) -> CstNodeId {
        self.source.node_id()
    }
}

impl DeferredWordTier<CompletedDiagnostics> {
    /// Only intrinsically completed producers may select an assembly outcome.
    /// A tier its own lowering refused (with the finding of that error) is
    /// removed.
    fn into_lowered(
        self,
        line: usize,
    ) -> Result<(DependentTierEntry, InsertedWordTier), RemovedTier> {
        let timing = self.timing;
        let diagnostics = self.diagnostics.into_diagnostics();
        match self.entry {
            Ok(entry) => Ok((
                entry,
                InsertedWordTier {
                    line,
                    source: self.source,
                    timing,
                    diagnostics,
                },
            )),
            Err(reported) => Err(RemovedTier::word(
                self.source,
                RemovalCause::OwnLowering {
                    diagnostics,
                    reported,
                },
                timing,
            )),
        }
    }
}

/// A tier a plan lowered apart from its utterance, and where it sat.
pub(crate) struct PlacedTier<D> {
    /// Index among the utterance's dependent tiers in source order, counting
    /// every earlier deferred tier as present.
    position: usize,
    tier: D,
}

impl<D> PlacedTier<D> {
    /// Place `tier` after every tier the utterance already holds and every
    /// tier deferred from it earlier: the only position it can have.
    pub(in crate::parser::chat_file_parser) fn after(
        utterance: &talkbank_model::LoweredTiers,
        earlier: &[PlacedTier<D>],
        tier: D,
    ) -> Self {
        Self {
            position: utterance.dependent_tiers.len() + earlier.len(),
            tier,
        }
    }
}

/// The utterance and its deferred tiers move together until their actual line
/// position is known. The document owner alone can bind the insertion point.
/// `D` is the plan's deferred type, uninhabited for a plan that never defers.
pub(crate) struct LoweredUtterance<D> {
    pub(crate) tiers: talkbank_model::LoweredTiers,
    pub(crate) words: Vec<PlacedTier<D>>,
}

/// The adaptive plan while the document lowers: it defers every concrete
/// word tier, and places each one in its utterance as the utterance is
/// finished. The only route that defers word tiers, and the only consumer
/// of a deferred one.
pub(super) struct DeferredWordTiming {
    /// Every deferred tier's CST node, placed or not: the coverage check
    /// does not report recovery inside them as unreported, since each
    /// tier's own lowering reported it apart from the document.
    withheld: Vec<CstNodeId>,
    /// The tiers placed and removed so far, or the tool failure that
    /// refused the plan, after which no tier is placed.
    assembly: Result<WordTimingTiers, InternalFailure>,
}

impl DeferredWordTiming {
    pub(super) fn new() -> Self {
        Self {
            withheld: Vec::new(),
            assembly: Ok(WordTimingTiers {
                inserted: BTreeMap::new(),
                removed: RemovalReceipts::new(),
            }),
        }
    }

    /// Finish one lowered utterance at document line `line`, inside the
    /// parse (`funnel`): move every deferred word tier that lowered cleanly
    /// into it at its source position, record every one whose own lowering
    /// failed as removed, then finish it. A tier joins the utterance before
    /// the parse observes it, so the parse vouches for the tiers it holds.
    pub(super) fn finish(
        &mut self,
        line: usize,
        utterance: LoweredUtterance<DeferredWordTier>,
        funnel: talkbank_model::ParseFunnel<'_>,
    ) -> Utterance {
        let LoweredUtterance { mut tiers, words } = utterance;
        self.withheld
            .extend(words.iter().map(|placed| placed.tier.node_id()));
        if let Ok(assembly) = &mut self.assembly
            && let Err(failure) = assembly.place(line, &mut tiers, words)
        {
            self.assembly = Err(failure);
        }
        funnel.finish_utterance(tiers)
    }

    /// The deferred tiers' CST nodes.
    pub(super) fn deferred_nodes(&self) -> impl Iterator<Item = CstNodeId> + '_ {
        self.withheld.iter().copied()
    }

    /// The placed and removed tiers, or the tool failure that refused the
    /// plan.
    pub(super) fn into_assembly(self) -> Result<WordTimingTiers, InternalFailure> {
        self.assembly
    }
}

/// Start offset of a word tier's source span. Distinct tiers never overlap,
/// so it identifies a tier and orders tiers in source order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct SourceStart(usize);

impl SourceStart {
    fn of(source: &SourceTier) -> Self {
        Self(source.span().start())
    }
}

/// A word tier whose entry now lives in the candidate document.
struct InsertedWordTier {
    /// The document line of the owning utterance.
    line: usize,
    source: SourceTier,
    /// Read from the lowered entry before it moved into the document.
    timing: TierTiming,
    /// Its own lowering warnings, reported with the retained document.
    diagnostics: Vec<ParseError>,
}

/// A retained word tier holding an error, already taken out of the
/// candidate's `inserted` set, with every diagnostic located inside it.
struct FaultyTier {
    start: SourceStart,
    tier: InsertedWordTier,
    diagnostics: Vec<ParseError>,
}

/// What a rejected candidate's diagnostics say about the retained word tiers.
enum Attribution {
    /// Errors lie inside these tiers, which attribution moved out of the
    /// retained set. Never empty, so every round removes a tier.
    Located(talkbank_model::NonEmptyVec<FaultyTier>),
    /// No error lies inside a retained word tier. This includes a failure
    /// whose errors carry no source location and an incomplete-parse failure
    /// with no error at all.
    Unattributed(Vec<ParseError>),
}

/// Validation coverage required by the actual removal history.
#[derive(Clone, Copy)]
enum WordTimingValidation {
    Complete,
    Regenerating,
}

/// The only owner that records removals and updates their validation coverage.
struct RemovalReceipts {
    by_source: BTreeMap<SourceStart, RemovedTier>,
    validation: WordTimingValidation,
}

impl RemovalReceipts {
    fn new() -> Self {
        Self {
            by_source: BTreeMap::new(),
            validation: WordTimingValidation::Complete,
        }
    }

    fn record(&mut self, start: SourceStart, removed: RemovedTier) {
        if removed.discarded_recorded_timing() {
            self.validation = WordTimingValidation::Regenerating;
        }
        self.by_source.insert(start, removed);
    }
}

/// Private tier maps, accessible only through the consuming candidate phases.
pub(super) struct WordTimingTiers {
    inserted: BTreeMap<SourceStart, InsertedWordTier>,
    removed: RemovalReceipts,
}

impl WordTimingTiers {
    /// Move every cleanly lowered tier of `words` into `tiers`, the
    /// utterance at document line `line` before it is finished, at its
    /// source position; record every tier whose own lowering failed as
    /// removed.
    fn place(
        &mut self,
        line: usize,
        tiers: &mut talkbank_model::LoweredTiers,
        words: Vec<PlacedTier<DeferredWordTier>>,
    ) -> Result<(), InternalFailure> {
        // Each placement counts every earlier deferred tier as present; one
        // refused below is not, so later ones shift.
        let mut refused = 0;
        for PlacedTier {
            position,
            tier: word,
        } in words
        {
            let start = SourceStart::of(&word.source);
            let span = word.source.span();
            match word.admit()?.into_lowered(line) {
                Ok((entry, inserted)) => {
                    // Past the end means the plan and the utterance
                    // disagree, a tool failure: never a clamped position.
                    // A word tier placed here lowered cleanly on its own
                    // (`into_lowered` refuses one that reported an error).
                    let index = position
                        .checked_sub(refused)
                        .ok_or_else(|| disagreement("a word tier's position", span))?;
                    tiers
                        .insert_lowered(
                            index,
                            talkbank_model::DependentLowering::Kept {
                                entry,
                                parse: talkbank_model::TierParse::Clean,
                            },
                        )
                        .map_err(|_| disagreement("a word tier's position", span))?;
                    self.inserted.insert(start, inserted);
                }
                Err(removed) => {
                    refused += 1;
                    self.removed.record(start, removed);
                }
            }
        }
        Ok(())
    }

    /// Apply the source-bound attribution retained by the completed plan.
    fn apply(
        &mut self,
        document: &mut talkbank_model::ChatFileEdit,
        attribution: Attribution,
    ) -> Result<(), ReplacementFailure> {
        match attribution {
            Attribution::Located(faulty) => {
                for FaultyTier {
                    start,
                    tier,
                    diagnostics,
                } in faulty
                {
                    Self::take_out(
                        &mut self.removed,
                        document,
                        start,
                        tier,
                        RemovalCause::LocatedValidation { diagnostics },
                    )?;
                }
            }
            Attribution::Unattributed(diagnostics) => {
                let shared: Arc<[ParseError]> = diagnostics.into();
                for (start, tier) in std::mem::take(&mut self.inserted) {
                    Self::take_out(
                        &mut self.removed,
                        document,
                        start,
                        tier,
                        RemovalCause::UnattributedValidation {
                            diagnostics: Arc::clone(&shared),
                        },
                    )?;
                }
            }
        }
        Ok(())
    }

    /// Consume the plan: every removal receipt, and the own-lowering
    /// diagnostics of every tier still retained, both in source order.
    fn into_parts(self) -> (Vec<RemovedTier>, impl Iterator<Item = ParseError>) {
        let retained = self
            .inserted
            .into_values()
            .flat_map(|tier| tier.diagnostics);
        (self.removed.by_source.into_values().collect(), retained)
    }

    /// Bind each diagnostic to the retained tier it lies in, and move every
    /// tier holding an error out of the retained set.
    fn attribute(
        &mut self,
        diagnostics: Vec<ParseError>,
    ) -> Result<Attribution, ReplacementFailure> {
        let mut located: BTreeMap<SourceStart, Vec<ParseError>> = BTreeMap::new();
        let mut unlocated = Vec::new();
        for diagnostic in diagnostics {
            // An unlocated diagnostic lies in no tier.
            match diagnostic
                .location
                .span()
                .and_then(|span| self.locate(span))
            {
                Some(start) => located.entry(start).or_default().push(diagnostic),
                None => unlocated.push(diagnostic),
            }
        }
        // A tier is wrong only if an error lies inside it; a tier holding
        // only warnings stays, and revalidation reports them again.
        located.retain(|_, diagnostics| diagnostics.iter().any(|diagnostic| diagnostic.is_error()));
        let mut faulty = located.into_iter().map(|(start, diagnostics)| {
            // Only located keys enter this map. Disagreement remains a tool fault.
            let tier = self
                .inserted
                .remove(&start)
                .ok_or_else(|| disagreement("a located word tier", Span::new(start.0, start.0)))?;
            Ok::<_, ReplacementFailure>(FaultyTier {
                start,
                tier,
                diagnostics,
            })
        });
        let Some(first) = faulty.next() else {
            return Ok(Attribution::Unattributed(unlocated));
        };
        let faulty = talkbank_model::NonEmptyVec::try_new(first?, faulty)?;
        Ok(Attribution::Located(faulty))
    }

    /// The retained word tier whose source span contains `span`, if any.
    /// Callers pass only located spans; an unlocated diagnostic is in no tier.
    fn locate(&self, span: Span) -> Option<SourceStart> {
        let (start, tier) = self
            .inserted
            .range(..=SourceStart(span.start()))
            .next_back()?;
        tier.source.span().contains_span(span).then_some(*start)
    }

    /// Take one inserted tier's entry out of `document`, found by its own
    /// source span, and record why.
    fn take_out(
        removed: &mut RemovalReceipts,
        document: &mut ChatFile,
        start: SourceStart,
        tier: InsertedWordTier,
        cause: RemovalCause,
    ) -> Result<(), ReplacementFailure> {
        let span = tier.source.span();
        let utterance = utterance_at(document, tier.line, span)?;
        let index = utterance
            .dependent_tiers
            .iter()
            .position(|entry| matches!(&entry.tier, DependentTier::Wor(wor) if wor.location == talkbank_model::Location::Located(span)))
            .ok_or_else(|| disagreement("a retained word tier's entry", span))?;
        // The entry itself is dropped: the receipt keeps its source span and
        // its timing was read before it moved into the document.
        drop(utterance.edit_tiers().dependent_tiers.remove(index));
        removed.record(start, RemovedTier::word(tier.source, cause, tier.timing));
        Ok(())
    }
}

/// The utterance the producer bound to `line`, for the word tier at `span`.
/// Anything else there means the plan and the document disagree, which is a
/// tool failure.
fn utterance_at(
    document: &mut ChatFile,
    line: usize,
    span: Span,
) -> Result<&mut Utterance, ReplacementFailure> {
    match document.lines_mut().as_mut_slice().get_mut(line) {
        Some(Line::Utterance(utterance)) => Ok(utterance),
        Some(Line::Header(_) | Line::Unreadable(_) | Line::Record(_)) | None => {
            Err(disagreement("the line of a word tier's utterance", span).into())
        }
    }
}

/// The plan and the document it assembled disagree about `what`. That is a
/// tool failure, never evidence about the CHAT input.
fn disagreement(what: &str, span: Span) -> InternalFailure {
    InternalFailure::tool_fault(
        format!("word-timing plan and document disagree about {what}"),
        span,
    )
}

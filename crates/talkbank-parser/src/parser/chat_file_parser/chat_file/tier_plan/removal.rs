//! The removal routes: a fixed plan that removes the tiers a caller selected
//! (`TierRemoval`) and the adaptive word-timing plan's selected route
//! (`SelectedWordTimingPlan`), with the removable-tier reading both share.
//!
//! Reached only through the replacement and planned admission APIs
//! (`admit_replacing_tiers`, `admit_planned_tiers`, `admit_word_timing_plan`),
//! for callers that regenerate dependent tiers; plain parsing routes every
//! tier through `RetainAll` and never reaches this module.

use super::super::plan_decision::PlanDecision;
use super::super::replacement::{RemovedTier, ReplacementTiers, SourceTier, WordTimingPlan};
use super::super::word_timing_plan::{
    DeferredWordTier, DeferredWordTiming, LoweredUtterance, WordTimingTiers,
};
use super::{LoweredPlan, RetainAll, TierRoute, TierRouting, finish_undeferred};
use crate::generated_views::{
    AsRawNode, DependentTierChoice as Choice, DependentTierChoice as ChoiceView, SourceBound,
    WorDependentTierNode,
};
use crate::parser::CstNodeId;
use talkbank_model::model::ParseHealthTier;
use talkbank_model::{InternalFailure, ParseFunnel, Utterance};

/// The removable alignment domain of a concrete tier, read once from the
/// generated choice. Every other tier kind is retained by every plan.
enum RemovableTier<'tree, 'source> {
    Morphology,
    GrammaticalRelations,
    WordTiming(SourceBound<'tree, 'source, WorDependentTierNode<'tree>>),
}

impl<'tree, 'source> RemovableTier<'tree, 'source> {
    /// Exhaustive over the generated choice: a new tier kind is a compile
    /// error here rather than silently retained.
    fn of(view: ChoiceView<'tree, crate::generated_views::Bound<'source>>) -> Option<Self> {
        match view {
            ChoiceView::MorDependentTier(_) => Some(Self::Morphology),
            ChoiceView::GraDependentTier(_) => Some(Self::GrammaticalRelations),
            ChoiceView::WorDependentTier(node) => Some(Self::WordTiming(node)),
            ChoiceView::ActDependentTier(_)
            | ChoiceView::AddDependentTier(_)
            | ChoiceView::AltDependentTier(_)
            | ChoiceView::CodDependentTier(_)
            | ChoiceView::CohDependentTier(_)
            | ChoiceView::ComDependentTier(_)
            | ChoiceView::DefDependentTier(_)
            | ChoiceView::EngDependentTier(_)
            | ChoiceView::ErrDependentTier(_)
            | ChoiceView::ExpDependentTier(_)
            | ChoiceView::FacDependentTier(_)
            | ChoiceView::FloDependentTier(_)
            | ChoiceView::GlsDependentTier(_)
            | ChoiceView::GpxDependentTier(_)
            | ChoiceView::IntDependentTier(_)
            | ChoiceView::ModDependentTier(_)
            | ChoiceView::ModsylDependentTier(_)
            | ChoiceView::OrtDependentTier(_)
            | ChoiceView::ParDependentTier(_)
            | ChoiceView::PhoDependentTier(_)
            | ChoiceView::PhoalnDependentTier(_)
            | ChoiceView::PhosylDependentTier(_)
            | ChoiceView::SinDependentTier(_)
            | ChoiceView::SitDependentTier(_)
            | ChoiceView::SpaDependentTier(_)
            | ChoiceView::TimDependentTier(_)
            | ChoiceView::UnsupportedDependentTier(_)
            | ChoiceView::XDependentTier(_)
            | ChoiceView::PhointDependentTier(_) => None,
        }
    }

    /// The tier's domain when `selection` removes it.
    fn removed_by(&self, selection: ReplacementTiers) -> Option<ParseHealthTier> {
        match (selection, self) {
            (ReplacementTiers::Morphosyntax, Self::Morphology) => Some(ParseHealthTier::Mor),
            (ReplacementTiers::Morphosyntax, Self::GrammaticalRelations) => {
                Some(ParseHealthTier::Gra)
            }
            (ReplacementTiers::WordTiming, Self::WordTiming(_)) => Some(ParseHealthTier::Wor),
            (ReplacementTiers::Morphosyntax, Self::WordTiming(_))
            | (ReplacementTiers::WordTiming, Self::Morphology | Self::GrammaticalRelations) => None,
        }
    }
}

/// A fixed plan, and afterwards its receipt: nothing removed, or the
/// caller's selection with every concrete tier it removed. A receipt with
/// removals and no selection is unrepresentable.
#[derive(Debug)]
pub(crate) enum TierRemoval {
    /// No selection: every dependent tier is retained.
    Nothing,
    /// Every tier of the selected domains is removed; `removed` may be empty
    /// when no tier matched, which still never certifies the original bytes.
    Selected {
        /// The domains removed: the caller's fixed selection, or
        /// `WordTiming` for the adaptive plan's evidence-named removals.
        selection: ReplacementTiers,
        /// One receipt per concrete tier removed, in source order.
        removed: Vec<RemovedTier>,
    },
}

impl TierRemoval {
    pub(in super::super) fn from_selection(selection: Option<ReplacementTiers>) -> Self {
        match selection {
            None => Self::Nothing,
            Some(selection) => Self::Selected {
                selection,
                removed: Vec::new(),
            },
        }
    }

    /// The receipt of the adaptive word-timing plan: nothing when it removed
    /// no tier, otherwise the word tiers its evidence named.
    pub(in super::super) fn adaptive(removed: Vec<RemovedTier>) -> Self {
        match removed.as_slice() {
            [] => Self::Nothing,
            [_, ..] => Self::Selected {
                selection: ReplacementTiers::WordTiming,
                removed,
            },
        }
    }

    pub(in super::super) fn selection(&self) -> Option<ReplacementTiers> {
        match self {
            Self::Nothing => None,
            Self::Selected { selection, .. } => Some(*selection),
        }
    }

    pub(in super::super) fn removed(&self) -> &[RemovedTier] {
        match self {
            Self::Nothing => &[],
            Self::Selected { removed, .. } => removed,
        }
    }
}

impl TierRouting for TierRemoval {
    type Deferred = std::convert::Infallible;

    /// Selection and physical removal happen at the same generated position.
    fn route<'tree>(
        &mut self,
        choice: Choice<'tree, crate::generated_views::Bound<'_>>,
        _cursor: &mut tree_sitter::TreeCursor<'tree>,
    ) -> TierRoute<Self::Deferred> {
        match self {
            Self::Nothing => TierRoute::Lower,
            Self::Selected { selection, removed } => {
                match RemovableTier::of(choice).and_then(|tier| tier.removed_by(*selection)) {
                    Some(tier) => {
                        removed.push(RemovedTier::selected(SourceTier::of(
                            tier,
                            choice.raw_node(),
                        )));
                        TierRoute::Removed
                    }
                    None => TierRoute::Lower,
                }
            }
        }
    }

    fn finish_utterance(
        &mut self,
        _line: usize,
        utterance: LoweredUtterance<Self::Deferred>,
        funnel: ParseFunnel<'_>,
    ) -> Utterance {
        finish_undeferred(utterance, funnel)
    }
}

impl talkbank_model::ParseResidue for TierRemoval {}
impl LoweredPlan for TierRemoval {
    type Admitted = Self;
    fn admit_deferred(self) -> Result<Self::Admitted, InternalFailure> {
        Ok(self)
    }
    fn withheld_nodes(&self) -> impl Iterator<Item = CstNodeId> + '_ {
        self.removed().iter().map(RemovedTier::node_id)
    }
}

/// The selected route carries only its own completion payload: nothing,
/// or the adaptive plan (`D`), lowering or assembled.
pub(in super::super) enum SelectedWordTimingPlan<D> {
    Preserved,
    Deferred(D),
}

impl PlanDecision for WordTimingPlan {
    type Direct = std::convert::Infallible;
    type Lowered = SelectedWordTimingPlan<DeferredWordTiming>;
    fn lower_direct<'tree, S: talkbank_model::FunnelSink>(
        _root: crate::parser::document_root::DocumentRoot<'tree>,
        _errors: &S,
        never: Self::Direct,
        _cursor: &mut tree_sitter::TreeCursor<'tree>,
    ) -> (talkbank_model::DocumentLines, Self::Lowered) {
        match never {}
    }
    fn lower_selected<'a>(
        self,
        held: super::super::lowering_lines::HeldLines<'a>,
        errors: &impl talkbank_model::FunnelSink,
        cursor: &mut tree_sitter::TreeCursor<'a>,
    ) -> (talkbank_model::DocumentLines, Self::Lowered) {
        match self {
            Self::Preserve => {
                let (lines, RetainAll) = held.lower_routed(errors, RetainAll, cursor);
                (lines, SelectedWordTimingPlan::Preserved)
            }
            Self::PreferRetained => {
                let (lines, plan) = held.lower_routed(errors, DeferredWordTiming::new(), cursor);
                (lines, SelectedWordTimingPlan::Deferred(plan))
            }
        }
    }
}

impl TierRouting for DeferredWordTiming {
    type Deferred = DeferredWordTier;
    fn route<'tree>(
        &mut self,
        choice: Choice<'tree, crate::generated_views::Bound<'_>>,
        cursor: &mut tree_sitter::TreeCursor<'tree>,
    ) -> TierRoute<Self::Deferred> {
        match RemovableTier::of(choice) {
            Some(RemovableTier::WordTiming(node)) => {
                TierRoute::Deferred(DeferredWordTier::lower(node, cursor))
            }
            Some(RemovableTier::Morphology | RemovableTier::GrammaticalRelations) | None => {
                TierRoute::Lower
            }
        }
    }
    fn finish_utterance(
        &mut self,
        line: usize,
        utterance: LoweredUtterance<Self::Deferred>,
        funnel: ParseFunnel<'_>,
    ) -> Utterance {
        self.finish(line, utterance, funnel)
    }
}
impl talkbank_model::ParseResidue for DeferredWordTiming {}
impl LoweredPlan for DeferredWordTiming {
    type Admitted = WordTimingTiers;
    fn admit_deferred(self) -> Result<Self::Admitted, InternalFailure> {
        self.into_assembly()
    }
    fn withheld_nodes(&self) -> impl Iterator<Item = CstNodeId> + '_ {
        self.deferred_nodes()
    }
}
impl talkbank_model::ParseResidue for SelectedWordTimingPlan<DeferredWordTiming> {}
impl LoweredPlan for SelectedWordTimingPlan<DeferredWordTiming> {
    type Admitted = SelectedWordTimingPlan<WordTimingTiers>;
    fn admit_deferred(self) -> Result<Self::Admitted, InternalFailure> {
        Ok(match self {
            Self::Preserved => SelectedWordTimingPlan::Preserved,
            Self::Deferred(plan) => SelectedWordTimingPlan::Deferred(plan.admit_deferred()?),
        })
    }
    fn withheld_nodes(&self) -> impl Iterator<Item = CstNodeId> + '_ {
        let plan = match self {
            Self::Preserved => None,
            Self::Deferred(plan) => Some(plan),
        };
        plan.into_iter()
            .flat_map(DeferredWordTiming::deferred_nodes)
    }
}

//! Concrete dependent-tier routes and their completed source records.
//!
//! Header admission lives in `plan_decision`. Only selected concrete owners
//! implement `TierRouting`. Retain-all and removal routes use an uninhabited
//! deferred type. The deferred word route places each deferred tier in its
//! utterance as the utterance is finished, inside the parse, and keeps the
//! placed and removed tiers; `LoweredPlan` hands that record, or the tool
//! failure that refused it, to admission.
//!
//! Plain parsing uses only `RetainAll`, here. The removal routes
//! (`TierRemoval`, `SelectedWordTimingPlan`) live in `removal`, reached only
//! through the replacement and planned admission APIs.

// The removal routes, apart from the plain-parsing route above them.
mod removal;
pub(super) use removal::SelectedWordTimingPlan;
pub(crate) use removal::TierRemoval;

use super::word_timing_plan::LoweredUtterance;
use crate::generated_views::DependentTierChoice as Choice;
use crate::parser::CstNodeId;
use talkbank_model::{InternalFailure, ParseFunnel, Utterance};

/// Producer findings and withheld source identities belong to the completed route.
pub(crate) trait LoweredPlan: talkbank_model::ParseResidue {
    type Admitted;
    fn admit_deferred(self) -> Result<Self::Admitted, InternalFailure>;
    fn withheld_nodes(&self) -> impl Iterator<Item = CstNodeId> + '_;
}

/// What happens to one concrete dependent tier at its generated position.
pub(crate) enum TierRoute<D> {
    /// Lower the tier into the utterance as usual.
    Lower,
    /// The plan removed the tier. It never enters the model or its parse
    /// health, and the plan holds its receipt.
    Removed,
    /// The plan lowered the tier apart from the document, to judge it later.
    Deferred(D),
}

/// The routing a DECIDED plan performs while utterances lower. Only decided
/// plans implement it, so routing an undecided plan does not type-check.
pub(crate) trait TierRouting: LoweredPlan {
    /// A tier this plan lowers apart from the document.
    /// [`std::convert::Infallible`] for a plan that never defers, which makes
    /// its utterances' deferred lists empty by type.
    type Deferred;

    /// Route one concrete tier at its generated position.
    fn route<'tree>(
        &mut self,
        choice: Choice<'tree, crate::generated_views::Bound<'_>>,
        cursor: &mut tree_sitter::TreeCursor<'tree>,
    ) -> TierRoute<Self::Deferred>;

    /// Finish one lowered utterance inside the parse (`funnel`), placing
    /// its deferred tiers in it first, at its assigned line. The document
    /// owner appends the result.
    fn finish_utterance(
        &mut self,
        line: usize,
        utterance: LoweredUtterance<Self::Deferred>,
        funnel: ParseFunnel<'_>,
    ) -> Utterance;
}

/// The plain-parsing plan: every tier lowers, nothing is deferred or
/// withheld, and there is no receipt to return.
pub(crate) struct RetainAll;

impl TierRouting for RetainAll {
    type Deferred = std::convert::Infallible;

    fn route<'tree>(
        &mut self,
        _choice: Choice<'tree, crate::generated_views::Bound<'_>>,
        _cursor: &mut tree_sitter::TreeCursor<'tree>,
    ) -> TierRoute<Self::Deferred> {
        TierRoute::Lower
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

impl talkbank_model::ParseResidue for RetainAll {}
impl LoweredPlan for RetainAll {
    type Admitted = Self;
    fn admit_deferred(self) -> Result<Self::Admitted, InternalFailure> {
        Ok(self)
    }
    fn withheld_nodes(&self) -> impl Iterator<Item = CstNodeId> + '_ {
        std::iter::empty()
    }
}

/// Finish an utterance of a plan that never defers: its deferred list is
/// empty by type.
fn finish_undeferred(
    utterance: LoweredUtterance<std::convert::Infallible>,
    funnel: ParseFunnel<'_>,
) -> Utterance {
    // Its deferred element type is uninhabited, so the vector is empty.
    let LoweredUtterance { tiers, words: _ } = utterance;
    funnel.finish_utterance(tiers)
}

//! Header selection consumes one decision before any concrete tier route runs.
//!
//! ```mermaid
//! flowchart TD
//!     entry[PlanEntry] --> direct[Already selected concrete route]
//!     entry --> headers[Source-bound header observation]
//!     headers --> decision[Consume header decision once]
//!     decision --> retain[RetainAll with Infallible deferred type]
//!     decision --> defer[DeferredWordTiming places word tiers as utterances finish]
//!     direct --> lowered[LoweredPlan retains source and producer findings]
//!     retain --> lowered
//!     defer --> lowered
//! ```

use super::tier_plan::{LoweredPlan, TierRouting};
use talkbank_model::DocumentLines;
use talkbank_model::model::Header;

/// The decision a header-dependent plan defers: called once, with every
/// lowered header (misplaced ones included), it returns the decided plan `P`.
pub(crate) type HeaderSelection<'select, P> = Box<dyn FnOnce(&[&Header]) -> P + 'select>;

/// A dependent-tier plan before the document's headers decided it.
///
/// The decision is a transition, not a field: lowering consumes the entry and
/// hands back the decided plan `P`, so no code can route a tier, or ask for a
/// selection, while the plan is still undecided. An entry that needs headers
/// makes lowering hold every utterance until the last header is lowered.
pub(super) enum PlanEntry<'select, P: PlanDecision> {
    /// A directly routed plan. Header-only decisions use an uninhabited payload.
    Decided(P::Direct),
    /// Lower headers before choosing the actual routing capability.
    AfterHeaders(HeaderSelection<'select, P>),
}
impl<P: TierRouting> PlanEntry<'_, P> {
    pub(super) fn decided(plan: P) -> Self {
        Self::Decided(plan)
    }
}

/// A document decision selects an actual lowering route before any tier uses it.
pub(super) trait PlanDecision: Sized {
    type Direct;
    type Lowered: LoweredPlan;
    fn lower_direct<'tree, S: talkbank_model::FunnelSink>(
        root: crate::parser::document_root::DocumentRoot<'tree>,
        errors: &S,
        direct: Self::Direct,
        cursor: &mut tree_sitter::TreeCursor<'tree>,
    ) -> (DocumentLines, Self::Lowered);
    fn lower_selected<'a>(
        self,
        held: super::lowering_lines::HeldLines<'a>,
        errors: &impl talkbank_model::FunnelSink,
        cursor: &mut tree_sitter::TreeCursor<'a>,
    ) -> (DocumentLines, Self::Lowered);
}

impl<P: TierRouting> PlanDecision for P {
    type Direct = P;
    type Lowered = P;
    fn lower_direct<'tree, S: talkbank_model::FunnelSink>(
        root: crate::parser::document_root::DocumentRoot<'tree>,
        errors: &S,
        plan: P,
        cursor: &mut tree_sitter::TreeCursor<'tree>,
    ) -> (DocumentLines, P) {
        let capacity = crate::parser::ChildCapacity::for_node(root.node());
        let mut direct = super::lowering_lines::DirectLines::new(capacity, errors, plan);
        super::document_lowering::DocumentLowering::walk(root, errors, &mut direct, cursor);
        direct.into_parts()
    }
    fn lower_selected<'a>(
        self,
        held: super::lowering_lines::HeldLines<'a>,
        errors: &impl talkbank_model::FunnelSink,
        cursor: &mut tree_sitter::TreeCursor<'a>,
    ) -> (DocumentLines, P) {
        held.lower_routed(errors, self, cursor)
    }
}

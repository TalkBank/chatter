//! GRA admission retains the relation, native geometry and optional computed host.

use super::{
    Link, ModelOnly, Morphology, TierView, UtteranceCursor, UtteranceView, ViewState, nodes,
};
use talkbank_model::Span;
use talkbank_model::alignment::{GraIndex, GraPairing};
use talkbank_model::model::{GraTier, GrammaticalRelation};
use talkbank_parser::node_types::GRA_RELATION;

pub(crate) struct GraView<'view, 'main: 'view, State: ViewState = ModelOnly> {
    state: &'view State,
    tier: &'main GraTier,
    pairing: Option<GraPairing<'main>>,
    hosts: Option<TierView<'view, 'main, Morphology, State>>,
}

pub(crate) struct SelectedGra<'view, 'main: 'view> {
    relation: &'main GrammaticalRelation,
    host: Option<Link<'view, 'main, Morphology, UtteranceCursor<'main>>>,
    span: Span,
}

pub(crate) struct GraLink<'view, 'main: 'view> {
    host: Link<'view, 'main, Morphology, UtteranceCursor<'main>>,
    span: Span,
}

impl<'view, 'main: 'view, State: ViewState> GraView<'view, 'main, State> {
    pub(crate) fn new(view: &'view UtteranceView<'main, State>) -> Option<Self> {
        let utterance = view.utterance;
        Some(Self {
            state: &view.state,
            tier: utterance.gra_tier()?,
            pairing: utterance.gra_pairing().ok(),
            hosts: TierView::new(view),
        })
    }

    pub(crate) fn host_for_relation(
        &self,
        index: GraIndex,
    ) -> Option<Link<'view, 'main, Morphology, State>> {
        let host = self.pairing.as_ref()?.source_of(index)?.host()?;
        self.hosts.as_ref()?.at_index(host)
    }
}

impl<'view, 'main: 'view> GraView<'view, 'main, UtteranceCursor<'main>> {
    pub(crate) fn at_target(&self) -> Option<SelectedGra<'view, 'main>> {
        let (index, span) = nodes::selected_item(
            self.state.root_node(),
            self.tier.location.span()?,
            GRA_RELATION,
            self.state.offset(),
        )?;
        Some(SelectedGra {
            relation: self.tier.relations().get(index)?,
            host: self.host_for_relation(GraIndex::new(index)),
            span,
        })
    }
}

impl<'view, 'main: 'view> SelectedGra<'view, 'main> {
    pub(crate) fn relation(&self) -> &'main GrammaticalRelation {
        self.relation
    }
    pub(crate) fn host(&self) -> Option<&Link<'view, 'main, Morphology, UtteranceCursor<'main>>> {
        self.host.as_ref()
    }
    pub(crate) fn into_link(self) -> Option<GraLink<'view, 'main>> {
        Some(GraLink {
            host: self.host?,
            span: self.span,
        })
    }
}

impl<'view, 'main: 'view> GraLink<'view, 'main> {
    pub(crate) fn host(&self) -> &Link<'view, 'main, Morphology, UtteranceCursor<'main>> {
        &self.host
    }
    pub(crate) fn span(&self) -> Span {
        self.span
    }
    pub(crate) fn into_host(self) -> Link<'view, 'main, Morphology, UtteranceCursor<'main>> {
        self.host
    }
}

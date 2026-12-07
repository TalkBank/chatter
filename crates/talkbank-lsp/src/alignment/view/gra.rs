//! GRA admission retains the relation, native geometry and optional computed host.

use super::{Link, Morphology, NativeUtteranceView, TierView, UtteranceCursor, nodes};
use talkbank_model::Span;
use talkbank_model::alignment::helpers::MorPosition;
use talkbank_model::alignment::{GraIndex, GraNeighborhood, GraPairing};
use talkbank_model::model::{GraTier, GrammaticalRelation, Mor};
use talkbank_parser::node_types::GRA_RELATION;

pub(crate) struct GraView<'view, 'main: 'view> {
    state: &'view UtteranceCursor<'main>,
    tier: &'main GraTier,
    pairing: Option<GraPairing<'main>>,
    hosts: Option<TierView<'view, 'main, Morphology, UtteranceCursor<'main>>>,
}

pub(crate) enum GraHover<'main> {
    Linked {
        neighborhood: GraNeighborhood<'main>,
        host: Option<(&'main Mor, MorPosition<'main>)>,
    },
    Local(&'main GrammaticalRelation),
}

pub(crate) struct GraLink<'view, 'main: 'view> {
    host: Link<'view, 'main, Morphology, UtteranceCursor<'main>>,
    span: Span,
}

impl<'view, 'main: 'view> GraView<'view, 'main> {
    pub(crate) fn new(view: &'view NativeUtteranceView<'main>) -> Option<Self> {
        let utterance = view.utterance;
        Some(Self {
            state: &view.state,
            tier: utterance.gra_tier()?,
            pairing: utterance.gra_pairing().ok(),
            hosts: TierView::new(view),
        })
    }

    fn cursor_relation(&self) -> Option<(GraIndex, Span)> {
        let (index, span) = nodes::selected_item(
            self.state.root_node(),
            self.tier.location.span()?,
            GRA_RELATION,
            self.state.offset(),
        )?;
        Some((GraIndex::new(index), span))
    }

    pub(crate) fn at_target(&self) -> Option<GraLink<'view, 'main>> {
        let (index, span) = self.cursor_relation()?;
        let host = self.pairing.as_ref()?.source_of(index)?.host()?;
        Some(GraLink {
            host: self.hosts.as_ref()?.at_index(host)?,
            span,
        })
    }

    pub(crate) fn at_hover(&self) -> Option<GraHover<'main>> {
        let (index, _) = self.cursor_relation()?;
        if let Some(neighborhood) = self
            .pairing
            .as_ref()
            .and_then(|pairing| pairing.neighborhood(index))
        {
            let host = neighborhood
                .source()
                .host()
                .and_then(|host| self.hosts.as_ref()?.at_index(host))
                .map(|link| (link.item(), link.source()));
            return Some(GraHover::Linked { neighborhood, host });
        }
        self.tier
            .relations()
            .get(index.as_usize())
            .map(GraHover::Local)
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

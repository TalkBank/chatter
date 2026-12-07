//! Editor relationships retain canonical source payloads and actual target membership.

mod companion;
mod cursor;
pub(crate) use companion::SelectedCompanion;
mod domains;
pub(crate) use cursor::{AlignmentTarget, SourceCursor, UtteranceCursor};
mod gra;
mod nodes;
mod selection;
pub(crate) use domains::{ModelPhonology, Morphology, Phonology, Sign};
pub(crate) use gra::{GraHover, GraView};
use selection::PositionQuery;

use std::cell::OnceCell;
use std::ops::ControlFlow;

use talkbank_model::alignment::helpers::{MorPosition, PhoPosition, SinPosition};
use talkbank_model::alignment::{AlignmentPair, MainTierAlignment, MainWordIndex};
use talkbank_model::model::{Utterance, WriteChat};
use talkbank_model::{Location, Span};

pub(crate) trait MainPosition: WriteChat + Copy {
    fn index(&self) -> MainWordIndex;
    fn location(&self) -> Location;
    fn anchor_location(&self) -> Option<Location> {
        None
    }
}

macro_rules! source_position {
    ($($position:ident),+) => {$(
        impl MainPosition for $position<'_> {
            fn index(&self) -> MainWordIndex { self.index() }
            fn location(&self) -> Location { self.location() }
        }
    )+};
}
source_position!(PhoPosition, SinPosition);
impl MainPosition for MorPosition<'_> {
    fn index(&self) -> MainWordIndex {
        self.index()
    }
    fn location(&self) -> Location {
        self.location()
    }
    fn anchor_location(&self) -> Option<Location> {
        self.anchor_location()
    }
}

/// Implementations live in the closed domain module. Associated types prevent
/// a phonological source position from being queried as morphology or sign.
pub(crate) trait TierDomain: Sized {
    type Position<'a>: MainPosition;
    type Item: 'static;
    type Index: 'static + Copy + From<usize> + Into<usize> + PartialEq;
    type Alignment: 'static
        + MainTierAlignment<Target = Self::Index, Pair = AlignmentPair<MainWordIndex, Self::Index>>;
    const NODE_KIND: &'static str;
    fn try_visit<'main, B>(
        content: &'main [talkbank_model::model::UtteranceContent],
        sink: &mut impl FnMut(Self::Position<'main>) -> ControlFlow<B>,
    ) -> ControlFlow<B>;
    fn selected<'main>(cursor: &UtteranceCursor<'main>) -> Option<Self::Position<'main>>;
    fn input(utterance: &Utterance) -> Option<TierInput<'_, Self>>;
}

pub(crate) struct TierInput<'a, D: TierDomain> {
    items: &'a [D::Item],
    alignment: Option<&'a D::Alignment>,
    location: Location,
}

/// Per-request cells retain one completed native selection per domain. Model and
/// actual phonology share the phonological selection, and GRA reuses morphology.
pub(super) struct MainSelections<'main> {
    mor: OnceCell<Option<MorPosition<'main>>>,
    pho: OnceCell<Option<PhoPosition<'main>>>,
    sin: OnceCell<Option<SinPosition<'main>>>,
}
impl MainSelections<'_> {
    fn new() -> Self {
        Self {
            mor: OnceCell::new(),
            pho: OnceCell::new(),
            sin: OnceCell::new(),
        }
    }
}

pub(crate) struct ModelOnly;

/// Source geometry is admitted once for native views. Pure index queries need
/// no location evidence from JSON, which intentionally omits source spans.
pub(crate) trait ViewState {
    type TierGeometry: Copy;
    fn tier_geometry(location: Location) -> Option<Self::TierGeometry>;
}
impl ViewState for ModelOnly {
    type TierGeometry = ();
    fn tier_geometry(_: Location) -> Option<()> {
        Some(())
    }
}
impl ViewState for UtteranceCursor<'_> {
    type TierGeometry = Span;
    fn tier_geometry(location: Location) -> Option<Span> {
        location.span()
    }
}

pub(crate) type NativeUtteranceView<'main> = UtteranceView<'main, UtteranceCursor<'main>>;

pub(crate) struct UtteranceView<'main, State = ModelOnly> {
    state: State,
    utterance: &'main Utterance,
}

impl<'main, State> UtteranceView<'main, State> {
    fn admit(utterance: &'main Utterance, state: State) -> Self {
        Self { utterance, state }
    }
    pub(crate) fn utterance(&self) -> &'main Utterance {
        self.utterance
    }
}

impl<'main> UtteranceView<'main, UtteranceCursor<'main>> {
    pub(crate) fn from_cursor(cursor: UtteranceCursor<'main>) -> Self {
        Self::admit(cursor.utterance(), cursor)
    }
    pub(crate) fn cursor(&self) -> &UtteranceCursor<'main> {
        &self.state
    }
}

/// One immutable utterance's completed relationships and selected source domain.
/// No caller can supply unrelated pairs, items or a separately counted inventory.
pub(crate) struct TierView<'view, 'main: 'view, D: TierDomain, State: ViewState = ModelOnly> {
    state: &'view State,
    items: &'main [D::Item],
    span: State::TierGeometry,
    relationships: Relationships<'main, D>,
}

/// Missing metadata carries no invented rows or unnecessary source walk.
/// Computed rows retain their producing utterance for canonical source selection.
enum Relationships<'main, D: TierDomain> {
    Missing,
    Computed(ComputedRelationships<'main, D>),
}

struct ComputedRelationships<'main, D: TierDomain> {
    alignment: &'main D::Alignment,
    utterance: &'main Utterance,
}

impl<'main, D: TierDomain> Relationships<'main, D> {
    fn computed(&self) -> Option<&ComputedRelationships<'main, D>> {
        match self {
            Self::Missing => None,
            Self::Computed(computed) => Some(computed),
        }
    }
}

/// Actual target membership and its native geometry, with explicit missing link.
/// Local hover can use the admitted item even when its computed row is absent.
pub(crate) struct SelectedTarget<'main, D: TierDomain> {
    index: D::Index,
    item: &'main D::Item,
    source: Option<D::Position<'main>>,
    span: Span,
}

/// A completed relationship retains both payloads. Rendering accepts this owner
/// instead of interpreting a primitive ordinal in another domain.
pub(crate) struct Link<'view, 'main: 'view, D: TierDomain, State: ViewState = ModelOnly> {
    state: &'view State,
    source: D::Position<'main>,
    item: &'main D::Item,
    index: D::Index,
    tier_span: State::TierGeometry,
}

/// A located relationship is ready for highlights or navigation without another
/// CST walk to rediscover the selected dependent item.
pub(crate) struct LocatedLink<'main, D: TierDomain> {
    source: D::Position<'main>,
    span: Span,
}

impl<'view, 'main: 'view, D: TierDomain, State: ViewState> TierView<'view, 'main, D, State> {
    pub(crate) fn new(view: &'view UtteranceView<'main, State>) -> Option<Self> {
        let TierInput {
            items,
            alignment,
            location,
        } = D::input(view.utterance)?;
        let span = State::tier_geometry(location)?;
        let relationships = match alignment {
            None => Relationships::Missing,
            Some(alignment) => Relationships::Computed(ComputedRelationships {
                alignment,
                utterance: view.utterance,
            }),
        };
        Some(Self {
            state: &view.state,
            items,
            span,
            relationships,
        })
    }

    fn source_for_target(&self, index: D::Index) -> Option<D::Position<'main>> {
        let computed = self.relationships.computed()?;
        let source = computed.alignment.source_for_target(index)?;
        selection::select::<D>(
            &computed.utterance.main.content.content,
            PositionQuery::Index(source),
        )
    }

    /// The typed host index originates in the model's GRA chunk projection.
    pub(crate) fn at_index(&self, index: D::Index) -> Option<Link<'view, 'main, D, State>> {
        Some(Link {
            state: self.state,
            source: self.source_for_target(index)?,
            item: self.items.get(index.into())?,
            index,
            tier_span: self.span,
        })
    }

    fn link_at_main(
        &self,
        select: impl FnOnce(&'main Utterance) -> Option<D::Position<'main>>,
    ) -> Option<Link<'view, 'main, D, State>> {
        let computed = self.relationships.computed()?;
        let source = select(computed.utterance)?;
        let index = computed.alignment.target_for_source(source.index())?;
        Some(Link {
            state: self.state,
            source,
            item: self.items.get(index.into())?,
            index,
            tier_span: self.span,
        })
    }
}

impl<'view, 'main: 'view, D: TierDomain> TierView<'view, 'main, D, UtteranceCursor<'main>> {
    pub(crate) fn at_target(&self) -> Option<SelectedTarget<'main, D>> {
        let (index, span) = nodes::selected_item(
            self.state.root_node(),
            self.span,
            D::NODE_KIND,
            self.state.offset(),
        )?;
        Some(SelectedTarget {
            index: D::Index::from(index),
            item: self.items.get(index)?,
            source: self.source_for_target(D::Index::from(index)),
            span,
        })
    }

    pub(crate) fn at_main(&self) -> Option<Link<'view, 'main, D, UtteranceCursor<'main>>> {
        self.link_at_main(|_| D::selected(self.state))
    }
}

impl<'main, D: TierDomain> SelectedTarget<'main, D> {
    pub(crate) fn item(&self) -> &'main D::Item {
        self.item
    }
    pub(crate) fn index(&self) -> D::Index {
        self.index
    }
    pub(crate) fn source(&self) -> Option<D::Position<'main>> {
        self.source
    }
    pub(crate) fn into_link(self) -> Option<LocatedLink<'main, D>> {
        Some(LocatedLink {
            source: self.source?,
            span: self.span,
        })
    }
}

impl<'view, 'main: 'view, D: TierDomain, State: ViewState> Link<'view, 'main, D, State> {
    pub(crate) fn source(&self) -> D::Position<'main> {
        self.source
    }
    pub(crate) fn item(&self) -> &'main D::Item {
        self.item
    }
    pub(crate) fn index(&self) -> D::Index {
        self.index
    }
}

impl<'view, 'main: 'view, D: TierDomain> Link<'view, 'main, D, UtteranceCursor<'main>> {
    pub(crate) fn locate(self) -> Option<LocatedLink<'main, D>> {
        let span = nodes::item_span(
            self.state.root_node(),
            self.tier_span,
            D::NODE_KIND,
            self.index.into(),
        )?;
        Some(LocatedLink {
            source: self.source,
            span,
        })
    }
}

impl<'main, D: TierDomain> LocatedLink<'main, D> {
    pub(crate) fn source(&self) -> D::Position<'main> {
        self.source
    }
    pub(crate) fn span(&self) -> Span {
        self.span
    }
}

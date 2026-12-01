//! Native companion selection consumes source membership into completed counterparts.

use super::{NativeUtteranceView, nodes};
use crate::alignment::AlignmentHoverInfo;
use crate::alignment::formatters::format_pho_item;
use talkbank_model::alignment::{ModItemIndex, PhoItemIndex, PhoalnWordIndex, SylWordIndex};
use talkbank_model::model::dependent_tier::{
    ModsylRelation, PhoalnRelation, PhonBody, PhonCompanionTier, PhonRelation, PhosylRelation,
};
use talkbank_model::model::{PhoItem, Utterance};
use talkbank_parser::node_types::TEXT_WITH_BULLETS;

type Item<K> = <<K as PhonRelation>::Tier as PhonCompanionTier>::Item;

pub(crate) trait CompanionDomain: PhonRelation {
    type Index: From<usize>;
    type Sources<'a>;
    fn sources(utterance: &Utterance, index: Self::Index) -> Self::Sources<'_>;
}

/// Private construction pairs an actual native-selected model word and its own index.
pub(crate) struct SelectedCompanion<'source, K: CompanionDomain> {
    utterance: &'source Utterance,
    word: &'source Item<K>,
    index: K::Index,
}

/// Rendering sees completed source lookup, including explicit unavailable counterparts.
pub(crate) struct ResolvedCompanion<'source, K: CompanionDomain> {
    word: &'source Item<K>,
    sources: K::Sources<'source>,
}

impl<'source, K: CompanionDomain> SelectedCompanion<'source, K> {
    pub(crate) fn at(view: &NativeUtteranceView<'source>) -> Option<Self> {
        let utterance = view.utterance();
        let tier = utterance.phon_companion::<K>()?.parsed()?;
        let cursor = view.cursor();
        let span = nodes::item_span(
            cursor.root_node(),
            tier.location().span()?,
            TEXT_WITH_BULLETS,
            0,
        )?;
        let body = PhonBody::new(cursor.source().get(span.to_range())?).ok()?;
        let selected = body
            .word_at(cursor.offset().checked_sub(span.start())?)
            .ok()??;
        Some(Self {
            utterance,
            word: tier.body().items().get(selected.index())?,
            index: K::Index::from(selected.index()),
        })
    }

    pub(crate) fn resolve(self) -> ResolvedCompanion<'source, K> {
        ResolvedCompanion {
            word: self.word,
            sources: K::sources(self.utterance, self.index),
        }
    }
}

pub(crate) struct ModelPhone<'a>(&'a PhoItem);
pub(crate) struct ActualPhone<'a>(&'a PhoItem);
impl<'a> ModelPhone<'a> {
    fn at(utterance: &'a Utterance, index: ModItemIndex) -> Option<Self> {
        utterance.mod_item(index).map(Self)
    }
}
impl<'a> ActualPhone<'a> {
    fn at(utterance: &'a Utterance, index: PhoItemIndex) -> Option<Self> {
        utterance.pho_item(index).map(Self)
    }
}

impl CompanionDomain for ModsylRelation {
    type Index = SylWordIndex;
    type Sources<'a> = Option<ModelPhone<'a>>;
    fn sources(utterance: &Utterance, index: Self::Index) -> Self::Sources<'_> {
        let source = utterance
            .alignments()?
            .phon
            .modsyl
            .as_ref()?
            .aligned()?
            .source_of(index)?;
        ModelPhone::at(utterance, source)
    }
}

impl ResolvedCompanion<'_, ModsylRelation> {
    pub(crate) fn into_hover(self) -> AlignmentHoverInfo {
        let word = self.word;
        let source = self.sources;
        let mut info =
            AlignmentHoverInfo::new("Syllabified Target (Model) Phonology", word.as_str());
        info.aligned_to_mod = source.map(|source| format_pho_item(source.0));
        info
    }
}

impl CompanionDomain for PhosylRelation {
    type Index = SylWordIndex;
    type Sources<'a> = Option<ActualPhone<'a>>;
    fn sources(utterance: &Utterance, index: Self::Index) -> Self::Sources<'_> {
        let source = utterance
            .alignments()?
            .phon
            .phosyl
            .as_ref()?
            .aligned()?
            .source_of(index)?;
        ActualPhone::at(utterance, source)
    }
}

impl ResolvedCompanion<'_, PhosylRelation> {
    pub(crate) fn into_hover(self) -> AlignmentHoverInfo {
        let word = self.word;
        let source = self.sources;
        let mut info =
            AlignmentHoverInfo::new("Syllabified Actual (Phone) Production", word.as_str());
        info.aligned_to_pho = source.map(|source| format_pho_item(source.0));
        info
    }
}

pub(crate) struct AlignedPhones<'a> {
    model: Option<ModelPhone<'a>>,
    actual: Option<ActualPhone<'a>>,
}

impl CompanionDomain for PhoalnRelation {
    type Index = PhoalnWordIndex;
    type Sources<'a> = Option<AlignedPhones<'a>>;
    fn sources(utterance: &Utterance, index: Self::Index) -> Self::Sources<'_> {
        let row = utterance
            .alignments()?
            .phon
            .phoaln
            .as_ref()?
            .aligned()?
            .row(index)?;
        Some(AlignedPhones {
            model: row
                .model()
                .and_then(|index| ModelPhone::at(utterance, index)),
            actual: row
                .actual()
                .and_then(|index| ActualPhone::at(utterance, index)),
        })
    }
}

impl ResolvedCompanion<'_, PhoalnRelation> {
    pub(crate) fn into_hover(self) -> AlignmentHoverInfo {
        let word = self.word;
        let sources = self.sources;
        let mut info = AlignmentHoverInfo::new("Phone Alignment", word.to_string());
        if let Some(sources) = sources {
            info.aligned_to_mod = sources.model.map(|source| format_pho_item(source.0));
            info.aligned_to_pho = sources.actual.map(|source| format_pho_item(source.0));
        }
        info.details = word
            .pairs
            .iter()
            .map(|pair| ("Segment".to_string(), pair.to_string()))
            .collect();
        info
    }
}

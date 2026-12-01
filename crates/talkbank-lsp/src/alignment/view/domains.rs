//! Closed editor domains bind canonical source positions to actual tier items.

use std::ops::ControlFlow;

use super::{TierDomain, TierInput, UtteranceCursor};
use talkbank_model::alignment::helpers::{
    MorPosition, PhoPosition, SinPosition, try_visit_mor_positions, try_visit_pho_positions,
    try_visit_sin_positions,
};
use talkbank_model::alignment::*;
use talkbank_model::model::{Mor, PhoItem, SinItem, Utterance};
use talkbank_parser::node_types::{MOR_CONTENT, PHO_GROUP, SIN_GROUP};

pub(crate) struct Morphology;
pub(crate) struct Phonology;
pub(crate) struct ModelPhonology;
pub(crate) struct Sign;

macro_rules! domain {
    ($domain:ty, $alignment_type:ty, $position:ident, $item:ty, $index:ty, $node:ident, $visit:ident, $cache:ident, $tier:ident, $tier_var:ident => $items:expr, $alignment:ident) => {
        impl TierDomain for $domain {
            type Position<'a> = $position<'a>;
            type Item = $item;
            type Index = $index;
            type Alignment = $alignment_type;
            const NODE_KIND: &'static str = $node;
            fn try_visit<'main, B>(
                content: &'main [talkbank_model::model::UtteranceContent],
                sink: &mut impl FnMut(Self::Position<'main>) -> ControlFlow<B>,
            ) -> ControlFlow<B> {
                $visit(content, sink)
            }
            fn selected<'main>(cursor: &UtteranceCursor<'main>) -> Option<Self::Position<'main>> {
                *cursor.selections.$cache.get_or_init(|| {
                    super::selection::select::<Self>(
                        &cursor.utterance().main.content.content,
                        super::selection::PositionQuery::Offset(cursor.offset()),
                    )
                })
            }
            fn input(utterance: &Utterance) -> Option<TierInput<'_, Self>> {
                let $tier_var = utterance.$tier()?;
                let alignment = utterance
                    .alignments()
                    .and_then(|set| set.$alignment.as_ref());
                Some(TierInput {
                    items: $items,
                    alignment,
                    location: $tier_var.location,
                })
            }
        }
    };
}

domain!(Morphology, MorAlignment, MorPosition, Mor, MorItemIndex, MOR_CONTENT, try_visit_mor_positions, mor,
    mor_tier, tier => tier.items(), mor);
domain!(Phonology, PhoAlignment, PhoPosition, PhoItem, PhoItemIndex, PHO_GROUP, try_visit_pho_positions, pho,
    pho_tier, tier => tier.items.as_ref(), pho);
domain!(ModelPhonology, ModAlignment, PhoPosition, PhoItem, ModItemIndex, PHO_GROUP, try_visit_pho_positions, pho,
    mod_tier, tier => tier.items.as_ref(), mod_);
domain!(Sign, SinAlignment, SinPosition, SinItem, SinItemIndex, SIN_GROUP, try_visit_sin_positions, sin,
    sin_tier, tier => tier.items.as_ref(), sin);

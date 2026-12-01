//! One owner for a tier fragment's label, wrapper suffix and consuming projection.

use crate::api::single_item::SingleItem;
use talkbank_model::SpanShift;
use talkbank_model::dependent_tier::DependentTier;
use talkbank_model::generated::dependent_tier_labels::StandardDependentTierKind;
use talkbank_model::model::{
    ActTier, AddTier, CodTier, ComTier, ExpTier, GpxTier, GraTier, GrammaticalRelation, IntTier,
    MorTier, MorWord, PhoItem, PhoTier, PhoWord, SinTier, SitTier, SpaTier, WorTier,
};

/// A fragment can refuse a producer's unexpected tier or an actual input shape.
pub(in crate::api) enum TierProjectionError {
    WrongKind,
    InvalidShape(&'static str),
}

/// Synthetic ending to append without claiming ownership of the caller's text.
pub(in crate::api) enum TierSuffix {
    CallerLineEnding,
    MorWordTerminator,
}

/// The requested shape owns the route from a registry label to one result type.
pub(in crate::api) trait TierFragment {
    type Output: SpanShift;

    const KIND: StandardDependentTierKind;
    const SUFFIX: TierSuffix = TierSuffix::CallerLineEnding;

    fn project(tier: DependentTier) -> Result<Self::Output, TierProjectionError>;
}

macro_rules! whole_tier_fragments {
    ($($variant:ident => $model:ty),+ $(,)?) => {
        $(
            impl TierFragment for $model {
                type Output = Self;
                const KIND: StandardDependentTierKind = StandardDependentTierKind::$variant;

                fn project(tier: DependentTier) -> Result<Self::Output, TierProjectionError> {
                    let DependentTier::$variant(tier) = tier else {
                        return Err(TierProjectionError::WrongKind);
                    };
                    Ok(tier)
                }
            }
        )+
    };
}

whole_tier_fragments! {
    Mor => MorTier,
    Gra => GraTier,
    Pho => PhoTier,
    Sin => SinTier,
    Act => ActTier,
    Cod => CodTier,
    Com => ComTier,
    Exp => ExpTier,
    Add => AddTier,
    Gpx => GpxTier,
    Int => IntTier,
    Spa => SpaTier,
    Sit => SitTier,
    Wor => WorTier,
}

pub(in crate::api) struct MorWordFragment;

impl TierFragment for MorWordFragment {
    type Output = MorWord;
    const KIND: StandardDependentTierKind = MorTier::KIND;
    // A lone MOR word borrows this terminator solely for the wrapper grammar.
    const SUFFIX: TierSuffix = TierSuffix::MorWordTerminator;

    fn project(tier: DependentTier) -> Result<Self::Output, TierProjectionError> {
        let item = SingleItem::admit(MorTier::project(tier)?.into_items())
            .map(SingleItem::into_inner)
            .map_err(|_| TierProjectionError::InvalidShape("Expected exactly one MOR word"))?;
        if !item.post_clitics.is_empty() {
            return Err(TierProjectionError::InvalidShape(
                "A MOR word fragment cannot include post-clitics",
            ));
        }
        Ok(item.main)
    }
}

pub(in crate::api) struct GraRelationFragment;

impl TierFragment for GraRelationFragment {
    type Output = GrammaticalRelation;
    const KIND: StandardDependentTierKind = GraTier::KIND;

    fn project(tier: DependentTier) -> Result<Self::Output, TierProjectionError> {
        SingleItem::admit(GraTier::project(tier)?.into_relations())
            .map(SingleItem::into_inner)
            .map_err(|_| {
                TierProjectionError::InvalidShape("Expected exactly one grammatical relation")
            })
    }
}

pub(in crate::api) struct PhoWordFragment;

impl TierFragment for PhoWordFragment {
    type Output = PhoWord;
    const KIND: StandardDependentTierKind = PhoTier::KIND;

    fn project(tier: DependentTier) -> Result<Self::Output, TierProjectionError> {
        let item = SingleItem::admit(PhoTier::project(tier)?.items.into_vec())
            .map(SingleItem::into_inner)
            .map_err(|_| {
                TierProjectionError::InvalidShape("Expected exactly one phonological word")
            })?;
        match item {
            PhoItem::Word(word) => Ok(word),
            PhoItem::Group(_) => Err(TierProjectionError::InvalidShape(
                "A phonological word fragment cannot include a group",
            )),
        }
    }
}

//! Lower phonology and sign bodies from deterministic, source-bound views.

use super::pho::cst::PhoTierFailure;
use crate::CstFailure;
use crate::generated_views::{
    AsRawNode, PhoGroupNode, PhoGroupedContentNode, PhoGroupsNode, SinGroupNode,
    SinGroupedContentNode, SinGroupsNode, SourceBound, SourceSlice, pho_group, pho_grouped_content,
    pho_groups, sin_group, sin_grouped_content, sin_groups,
};
use crate::parser::node_span::span_of;
use crate::parser::typed_cst::{
    require_clean_view, required_view_member, required_view_slice, selected_view_slice,
};
use talkbank_model::model::dependent_tier::PhoGroupWords;
use talkbank_model::model::{NonEmptyVec, PhoItem, PhoWord, SinGroupGestures, SinItem, SinToken};

fn pho_group<'tree>(
    group: SourceBound<'tree, '_, PhoGroupNode<'tree>>,
) -> Result<PhoItem, PhoTierFailure> {
    const RULE: &str = "pho_group";
    let view = pho_group::SourceView::of(group).map_err(CstFailure::from)?;
    require_clean_view(view.walk(), RULE)?;
    match view.body() {
        pho_group::Choice0::Alternative0(word) => {
            Ok(PhoItem::Word(pho_word(selected_view_slice(word, RULE)?)?))
        }
        pho_group::Choice0::Alternative1(group) => {
            let content = required_view_member::<PhoGroupedContentNode>(
                group.pho_grouped_content(),
                RULE,
                "pho_grouped_content",
            )?;
            Ok(PhoItem::Group(lower_pho_grouped_content(content)?))
        }
        pho_group::Choice0::Absent => {
            Err(CstFailure::DeterministicRuleMismatch { rule: RULE }.into())
        }
    }
}

fn lower_pho_grouped_content<'tree>(
    content: SourceBound<'tree, '_, PhoGroupedContentNode<'tree>>,
) -> Result<PhoGroupWords, PhoTierFailure> {
    const RULE: &str = "pho_grouped_content";
    let view = pho_grouped_content::SourceView::of(content).map_err(CstFailure::from)?;
    require_clean_view(view.walk(), RULE)?;
    let body = view.body();
    let word = |slot| pho_word(required_view_slice(slot, RULE, "pho_words")?);
    let first = word(body.pho_words())?;
    let repeat = body.part2();
    let rest = repeat.iter().map(|pair| word(pair.pho_words()));
    Ok(PhoGroupWords::new(NonEmptyVec::try_new(first, rest)?))
}

fn pho_word(word: SourceSlice<'_, '_>) -> Result<PhoWord, PhoTierFailure> {
    Ok(PhoWord::new(span_of(word.raw_node()), word.text())?)
}

fn sin_group<'tree>(
    group: SourceBound<'tree, '_, SinGroupNode<'tree>>,
) -> Result<SinItem, CstFailure> {
    const RULE: &str = "sin_group";
    let view = sin_group::SourceView::of(group)?;
    require_clean_view(view.walk(), RULE)?;
    match view.body() {
        sin_group::Choice0::Alternative0(word) => Ok(SinItem::Token(sin_token(
            selected_view_slice(word, RULE)?,
            RULE,
        )?)),
        sin_group::Choice0::Alternative1(group) => {
            let content = required_view_member::<SinGroupedContentNode>(
                group.sin_grouped_content(),
                RULE,
                "sin_grouped_content",
            )?;
            Ok(SinItem::SinGroup(lower_sin_grouped_content(content)?))
        }
        sin_group::Choice0::Absent => Err(CstFailure::DeterministicRuleMismatch { rule: RULE }),
    }
}

fn lower_sin_grouped_content<'tree>(
    content: SourceBound<'tree, '_, SinGroupedContentNode<'tree>>,
) -> Result<SinGroupGestures, CstFailure> {
    const RULE: &str = "sin_grouped_content";
    let view = sin_grouped_content::SourceView::of(content)?;
    require_clean_view(view.walk(), RULE)?;
    let body = view.body();
    let word = |slot| sin_token(required_view_slice(slot, RULE, "sin_word")?, RULE);
    let first = word(body.sin_word())?;
    let repeat = body.part2();
    let rest = repeat.iter().map(|pair| word(pair.sin_word()));
    Ok(SinGroupGestures::new(NonEmptyVec::try_new(first, rest)?))
}

fn sin_token(word: SourceSlice<'_, '_>, rule: &'static str) -> Result<SinToken, CstFailure> {
    SinToken::new(word.text()).map_err(|_| CstFailure::DeterministicRuleMismatch { rule })
}

pub(super) fn lower_pho_groups<'tree>(
    groups: SourceBound<'tree, '_, PhoGroupsNode<'tree>>,
) -> Result<Vec<PhoItem>, PhoTierFailure> {
    const RULE: &str = "pho_groups";
    let view = pho_groups::SourceView::of(groups).map_err(CstFailure::from)?;
    require_clean_view(view.walk(), RULE)?;
    let body = view.body();
    let group = |slot| {
        pho_group(required_view_member::<PhoGroupNode>(
            slot,
            RULE,
            "pho_group",
        )?)
    };
    let first = group(body.pho_group())?;
    let repeat = body.part1();
    let rest = repeat.iter().map(|pair| group(pair.pho_group()));
    Ok(NonEmptyVec::try_new(first, rest)?.into_vec())
}

pub(super) fn lower_sin_groups<'tree>(
    groups: SourceBound<'tree, '_, SinGroupsNode<'tree>>,
) -> Result<NonEmptyVec<SinItem>, CstFailure> {
    const RULE: &str = "sin_groups";
    let view = sin_groups::SourceView::of(groups)?;
    require_clean_view(view.walk(), RULE)?;
    let body = view.body();
    let group = |slot| {
        sin_group(required_view_member::<SinGroupNode>(
            slot,
            RULE,
            "sin_group",
        )?)
    };
    let first = group(body.sin_group())?;
    let repeat = body.part1();
    let rest = repeat.iter().map(|pair| group(pair.sin_group()));
    NonEmptyVec::try_new(first, rest)
}

//! Parsing for base (non-group) main-tier content items.
//!
//! CHAT reference anchors:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
#![deny(clippy::wildcard_enum_match_arm)]

mod internal_bullet;
mod labeled_marker;
mod long_feature;
mod nonvocal;
mod other_spoken;
mod overlap_point;

// Re-export overlap_point parser for use in other modules
pub(crate) use overlap_point::{parse_overlap_point, parse_overlap_point_token};

use crate::error::ErrorSink;
use crate::generated_views::{
    AsRawNode, BaseContentItemNode, BulletNode, FreecodeNode, LongFeatureNode, NonvocalNode,
    NonwordWithOptionalAnnotationsNode, OtherSpokenEventNode, PauseTokenNode, SourceBound,
    SourceMember, UnderlineBeginNode, UnderlineEndNode, WordWithOptionalAnnotationsNode,
    base_content_item::Choice0,
};
use crate::model::UtteranceContent;
use crate::parser::tree_parsing::parser_helpers::{
    check_not_missing, parse_pause_node, surface_view_displaced,
};
use crate::parser::typed_cst::report_admission;
use talkbank_model::ParseOutcome;

use super::super::super::freecode::parse_freecode;
use super::{nonword::parse_nonword_content, word::parse_word_content};

/// Lower the selected alternative with its own source. Native placeholders
/// cannot reach a payload reader, even when their expected kind is known.
pub(crate) fn parse_base_content<'tree>(
    typed: SourceBound<'tree, '_, BaseContentItemNode<'tree>>,
    errors: &impl ErrorSink,
) -> ParseOutcome<UtteranceContent> {
    const RULE: &str = "base_content_item";
    let view = crate::generated_views::base_content_item::SourceView::of(typed)
        .map_err(crate::CstFailure::from);
    let Ok(view) = report_admission(view, typed.raw_node(), typed.source(), errors) else {
        return ParseOutcome::Rejected;
    };
    surface_view_displaced(view.walk(), RULE, errors);
    macro_rules! lower {
        ($kind:ident, $member:expr, $lower:expr) => {{
            match $member {
                SourceMember::Present(node) => match report_admission(
                    node.typed::<$kind>()
                        .ok_or(crate::CstFailure::DeterministicRuleMismatch { rule: RULE }),
                    node.raw_node(),
                    node.source(),
                    errors,
                ) {
                    Ok(node) => $lower(node),
                    Err(_) => ParseOutcome::Rejected,
                },
                SourceMember::Missing(node) => {
                    check_not_missing(node.raw_node(), node.source(), errors, RULE);
                    ParseOutcome::Rejected
                }
                SourceMember::Absent => ParseOutcome::Rejected,
            }
        }};
    }
    match view.body() {
        Choice0::Alternative0(member) => lower!(UnderlineBeginNode, member, |n: SourceBound<
            '_,
            '_,
            UnderlineBeginNode<'_>,
        >| {
            ParseOutcome::parsed(UtteranceContent::UnderlineBegin(
                talkbank_model::UnderlineMarker::new(span_of(n.raw_node())),
            ))
        }),
        Choice0::Alternative1(member) => lower!(UnderlineEndNode, member, |n: SourceBound<
            '_,
            '_,
            UnderlineEndNode<'_>,
        >| {
            ParseOutcome::parsed(UtteranceContent::UnderlineEnd(
                talkbank_model::UnderlineMarker::new(span_of(n.raw_node())),
            ))
        }),
        Choice0::Alternative2(member) => lower!(PauseTokenNode, member, |n: SourceBound<
            'tree,
            '_,
            PauseTokenNode<'tree>,
        >| {
            parse_pause_node(n.node(), n.source(), errors).map(UtteranceContent::Pause)
        }),
        Choice0::Alternative3(member) => lower!(WordWithOptionalAnnotationsNode, member, |n| {
            parse_word_content(n, errors)
        }),
        Choice0::Alternative4(member) => lower!(NonwordWithOptionalAnnotationsNode, member, |n| {
            parse_nonword_content(n, errors)
        }),
        Choice0::Alternative5(member) => lower!(OtherSpokenEventNode, member, |n| {
            other_spoken::parse_other_spoken_event(n, errors)
        }),
        Choice0::Alternative6(member) => lower!(LongFeatureNode, member, |n| {
            long_feature::parse_long_feature(n, errors)
        }),
        Choice0::Alternative7(member) => {
            lower!(NonvocalNode, member, |n| nonvocal::parse_nonvocal(
                n, errors
            ))
        }
        Choice0::Alternative8(member) => {
            lower!(FreecodeNode, member, |n| parse_freecode(n, errors))
        }
        Choice0::Alternative9(member) => lower!(BulletNode, member, |n| {
            internal_bullet::parse_internal_bullet(n, errors)
        }),
        Choice0::Absent => ParseOutcome::Rejected,
    }
}

/// The span of a leaf or marker node, for the sibling content modules.
pub(super) use crate::parser::node_span::span_of;

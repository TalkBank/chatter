//! Parser for `%sin` tier bodies.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#Gestures>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Sign_Group>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

use super::super::grouped_views::lower_sin_groups;
use crate::generated_views::{AsRawNode, SinGroupsNode};
use crate::parser::tier_parsers::located::{HealthyTierEnvelope, located_envelope};
use talkbank_model::model::SinTier;
use talkbank_model::{ErrorSink, ParseOutcome};
use tree_sitter::TreeCursor;

located_envelope!(
    SinDependentTierNode,
    sin_dependent_tier,
    sin_tier_prefix,
    SinGroupsNode,
    sin_groups
);

pub(in crate::parser) fn parse_healthy_sin_envelope<'tree, 'source>(
    selected: HealthyTierEnvelope<'tree, 'source, SinGroupsNode<'tree>>,
    errors: &impl ErrorSink,
    cursor: &mut TreeCursor<'tree>,
) -> ParseOutcome<SinTier> {
    selected.lower(
        |groups, source, span| match lower_sin_groups(groups, cursor) {
            Ok(items) => ParseOutcome::Parsed(SinTier::new(span, items)),
            Err(failure) => {
                crate::parser::typed_cst::report_cst_failure(source.raw_node(), failure, errors);
                ParseOutcome::Rejected
            }
        },
    )
}

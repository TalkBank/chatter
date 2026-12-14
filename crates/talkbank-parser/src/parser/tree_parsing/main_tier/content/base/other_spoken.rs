//! Parsing for background other-speaker events.
//! Generated child types own kind and position; recovery remains explicit.

use crate::error::ErrorSink;
use crate::generated_views::{
    AsRawNode, OtherSpokenEventNode, Placement, SourceBound, SourceMember, SpeakerNode,
    StandaloneWordNode,
};
use crate::model::{OtherSpokenEvent, UtteranceContent};
use crate::parser::node_span::span_of;
use crate::parser::tree_parsing::parser_helpers::check_not_missing;
use crate::parser::typed_cst::{report_admission, required_view_member};
use talkbank_model::ParseOutcome;
use tree_sitter::TreeCursor;

/// Lower the generated event shape, never a raw node plus guessed positions.
pub(crate) fn parse_other_spoken_event<'tree>(
    event: SourceBound<'tree, '_, OtherSpokenEventNode<'tree>>,
    errors: &impl ErrorSink,
    cursor: &mut TreeCursor<'tree>,
) -> ParseOutcome<UtteranceContent> {
    const RULE: &str = "other_spoken_event";
    let view = crate::generated_views::other_spoken_event::SourceView::of(event, cursor)
        .map_err(crate::CstFailure::from);
    let Ok(view) = report_admission(view, event.raw_node(), errors) else {
        return ParseOutcome::Rejected;
    };
    if view
        .walk()
        .children()
        .iter()
        .any(|(_, placement)| matches!(placement, Placement::Listed(_)))
    {
        let span = span_of(event.raw_node());
        let Some(stretch) = talkbank_model::UnreadableContent::new(span, event.text()) else {
            return ParseOutcome::Rejected;
        };
        errors.report(stretch.diagnostic());
        return ParseOutcome::parsed(UtteranceContent::Unreadable(stretch));
    }
    let body = view.body();
    for member in [body.ampersand(), body.star(), body.colon(), body.speaker()] {
        match member {
            SourceMember::Present(_) => {}
            SourceMember::Missing(node) => {
                check_not_missing(node.raw_node(), errors, RULE);
                return ParseOutcome::Rejected;
            }
            SourceMember::Absent => return ParseOutcome::Rejected,
        }
    }
    let projected =
        required_view_member::<SpeakerNode>(body.speaker(), RULE, "speaker").and_then(|speaker| {
            Ok((
                speaker,
                required_view_member::<StandaloneWordNode>(
                    body.standalone_word(),
                    RULE,
                    "standalone_word",
                )?,
            ))
        });
    let Ok((speaker, text)) = report_admission(projected, event.raw_node(), errors) else {
        return ParseOutcome::Rejected;
    };
    let Ok(lowered) =
        crate::parser::tree_parsing::main_tier::word::convert_word_node(text, errors, cursor)
    else {
        return ParseOutcome::rejected();
    };
    let ParseOutcome::Parsed(word) = lowered.into_word() else {
        return ParseOutcome::rejected();
    };
    let node = event.raw_node();
    ParseOutcome::parsed(UtteranceContent::OtherSpokenEvent(OtherSpokenEvent::new(
        span_of(node),
        speaker.text(),
        word,
    )))
}

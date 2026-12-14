//! The `contents` inside a bracketed construct, as `BracketedItem`s.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Group_Scopes>
//! - <https://talkbank.org/0info/manuals/CHAT.html#OverlapMarkers>

use super::super::recovery::{ContentsPlace, Flank, SlotLayout, keep_view_sink};
use crate::error::ErrorSink;
use crate::generated_views::{AsRawNode, ContentsNode, SourceBound, SourceMember, SourceWalk};
use crate::model::{BracketedContent, BracketedItem, UtteranceContent};
use crate::parser::tree_parsing::main_tier::structure::contents::parse_enclosed_contents;
use crate::parser::typed_cst::{
    CstFailure, GeneratedPosition, report_admission, required_view_member,
};
use talkbank_model::ParseOutcome;
use tree_sitter::TreeCursor;

/// Bracketed and top-level contents share the one source-bound walk; this
/// scope is the enclosed one.
pub(crate) fn parse_group_contents<'tree>(
    contents: SourceBound<'tree, '_, ContentsNode<'tree>>,
    errors: &impl ErrorSink,
    cursor: &mut TreeCursor<'tree>,
) -> ParseOutcome<Vec<BracketedItem>> {
    match report_admission(
        parse_enclosed_contents(contents, errors, cursor),
        contents.raw_node(),
        errors,
    ) {
        Ok(items) => {
            ParseOutcome::Parsed(items.into_iter().map(convert_to_group_content).collect())
        }
        Err(_) => ParseOutcome::Rejected,
    }
}

/// The bracketed construct whose `contents` are being lowered: the rule that
/// names it and the code a missing closing delimiter gets.
#[derive(Clone, Copy)]
pub(crate) struct Construct {
    pub(crate) rule: &'static str,
    pub(crate) close_fault: crate::error::ErrorCode,
}

/// Close a group or quotation around its source-owned contents.
pub(crate) fn lower_bracketed_contents<'tree, R>(
    walk: &SourceWalk<'tree, '_, R>,
    contents: SourceMember<'tree, '_>,
    close: SourceMember<'tree, '_>,
    construct: Construct,
    errors: &impl ErrorSink,
    past: &mut Flank,
    cursor: &mut TreeCursor<'tree>,
) -> ParseOutcome<BracketedContent> {
    let Construct { rule, close_fault } = construct;
    let parent = walk.source();
    let projected = required_view_member::<ContentsNode>(contents, rule, "contents");
    let Ok(contents) = report_admission(projected, parent.raw_node(), errors) else {
        crate::parser::tree_parsing::parser_helpers::surface_view_displaced(walk, rule, errors);
        return ParseOutcome::Rejected;
    };
    let close_start = match close {
        SourceMember::Present(close) => close.raw_node().start_byte(),
        SourceMember::Missing(close) => {
            // A delimiter the source does not hold is never fabricated into
            // the model; the construct is refused with its own fault.
            let span = crate::parser::node_span::span_of(close.raw_node());
            errors.report(crate::error::ParseError::new(
                close_fault,
                crate::error::DiagnosticLocation::new(span),
                "Missing closing delimiter".to_string(),
            ));
            return ParseOutcome::Rejected;
        }
        SourceMember::Absent => {
            let fault = CstFailure::AbsentRequiredPosition {
                rule,
                position: GeneratedPosition::new("closing delimiter"),
            };
            let _ = report_admission::<()>(Err(fault), parent.raw_node(), errors);
            return ParseOutcome::Rejected;
        }
    };
    let items = parse_group_contents(contents, errors, cursor);
    let layout = SlotLayout::new(
        None,
        ContentsPlace::At(contents.raw_node().byte_range()),
        Some(close_start),
    );
    let displaced = keep_view_sink(walk, rule, &layout, errors);
    let ParseOutcome::Parsed(items) = items else {
        past.append_past(displaced.abandon());
        return ParseOutcome::Rejected;
    };
    let (items, tail) = displaced.around(items, BracketedItem::Unreadable);
    past.append_past(tail);
    // A bracketed construct encloses at least one item; an empty one is
    // rejected here, where its contents are admitted.
    match talkbank_model::model::NonEmptyVec::try_from(items) {
        Ok(items) => ParseOutcome::Parsed(BracketedContent::new(items)),
        Err(talkbank_model::model::EmptyCollection) => ParseOutcome::Rejected,
    }
}

/// Convert `UtteranceContent` into `BracketedItem` when the content is valid inside a bracketed tier.
///
/// Convert one piece of utterance content for use inside brackets.
///
/// # Total, and that is the whole guarantee
///
/// Every variant has an answer and none of them is a failure, so there is no
/// arm a caller can discard. It returned `Result<BracketedItem, Group>` until
/// 2026-08-26, and five of its six call sites wrote `if let Ok(item)`,
/// silently dropping a group and every word inside it.
///
/// Replacing the `Result` with a two-variant enum was the first attempt, and
/// it did not actually close the hole: `if let (item)`
/// compiles and drops exactly as `if let Ok(item)` did, so the rename made the
/// drop unidiomatic rather than unrepresentable. A total function has no
/// second arm to ignore.
///
/// The one caller that genuinely discriminates is `marker_chain::retrace`,
/// where a BARE group hands its brackets to the retrace rather than nesting:
/// `<a b> [/]` is one retrace wearing the group's brackets, recorded as
/// `RetraceContent::Group`, and nesting it would serialize `<<a b>> [/]`. That
/// caller tests for `UtteranceContent::Group` itself, before converting, which
/// is where the distinction actually lives.
pub(crate) fn convert_to_group_content(content: UtteranceContent) -> BracketedItem {
    match content {
        UtteranceContent::Word(word) => BracketedItem::Word(word),
        UtteranceContent::AnnotatedWord(ann) => BracketedItem::AnnotatedWord(ann),
        UtteranceContent::ReplacedWord(rw) => BracketedItem::ReplacedWord(rw),
        UtteranceContent::Event(event) => BracketedItem::Event(event),
        UtteranceContent::AnnotatedEvent(ann) => BracketedItem::AnnotatedEvent(ann),
        UtteranceContent::Pause(pause) => BracketedItem::Pause(pause),
        UtteranceContent::Action(action) => BracketedItem::Action(action),
        UtteranceContent::AnnotatedAction(ann) => BracketedItem::AnnotatedAction(ann),
        UtteranceContent::Group(group) => BracketedItem::Group(group),
        UtteranceContent::OverlapPoint(marker) => BracketedItem::OverlapPoint(marker),
        UtteranceContent::Separator(sep) => BracketedItem::Separator(sep),
        UtteranceContent::InternalBullet(bullet) => BracketedItem::InternalBullet(bullet),
        UtteranceContent::Freecode(freecode) => BracketedItem::Freecode(freecode),
        UtteranceContent::OrphanAnnotation(raw) => BracketedItem::OrphanAnnotation(raw),
        UtteranceContent::Unreadable(stretch) => BracketedItem::Unreadable(stretch),
        UtteranceContent::LongFeatureBegin(marker) => BracketedItem::LongFeatureBegin(marker),
        UtteranceContent::LongFeatureEnd(marker) => BracketedItem::LongFeatureEnd(marker),
        UtteranceContent::NonvocalBegin(marker) => BracketedItem::NonvocalBegin(marker),
        UtteranceContent::NonvocalEnd(marker) => BracketedItem::NonvocalEnd(marker),
        UtteranceContent::NonvocalSimple(marker) => BracketedItem::NonvocalSimple(marker),
        UtteranceContent::UnderlineBegin(marker) => BracketedItem::UnderlineBegin(marker),
        UtteranceContent::UnderlineEnd(marker) => BracketedItem::UnderlineEnd(marker),
        UtteranceContent::OtherSpokenEvent(event) => BracketedItem::OtherSpokenEvent(event),
        // Groups CAN contain annotated groups (e.g., retraces inside pho groups)
        UtteranceContent::AnnotatedGroup(ann) => BracketedItem::AnnotatedGroup(ann),
        UtteranceContent::Retrace(retrace) => BracketedItem::Retrace(retrace),
        UtteranceContent::AnnotatedRetrace(annotated) => BracketedItem::AnnotatedRetrace(annotated),
        UtteranceContent::PhoGroup(pho) => BracketedItem::PhoGroup(pho),
        UtteranceContent::SinGroup(sin) => BracketedItem::SinGroup(sin),
        UtteranceContent::Quotation(quot) => BracketedItem::Quotation(quot),
        UtteranceContent::AnnotatedQuotation(ann) => BracketedItem::AnnotatedQuotation(ann),
    }
}

//! Parsing for `word_with_optional_annotations` content items.
//!
//! Combines the base word token with optional replacement and scoped
//! annotations into one `UtteranceContent` variant.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#Words>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Group_Scopes>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Retracing_Scope>

use crate::error::ErrorSink;
use crate::generated_views::{
    AsRawNode, BaseAnnotationsNode, ReplacementNode, SourceBound, SourceMember, StandaloneWordNode,
    WordWithOptionalAnnotationsNode,
};
use crate::model::{ReplacedWord, Replacement, UtteranceContent, Word};
use crate::parser::node_span::span_of;
use crate::parser::typed_cst::{optional_view_member, report_admission, required_view_member};
use talkbank_model::ParseOutcome;

use super::super::annotations::{ParsedAnnotation, parse_replacement, parse_scoped_annotations};
use super::super::word::convert_word_node;
use super::marker_chain::{MarkerSeed, fold_marker_chain};
use crate::parser::tree_parsing::parser_helpers::surface_view_displaced;

/// A recovered replacement may fall back to its base word; a producer fault
/// may not. The latter travels outside this syntax enum as a Result error.
enum ReplacementSyntax {
    Absent,
    Recovered,
    Complete {
        replacement: Replacement,
        end: usize,
    },
}

/// Resolve replacement and scoped markers around the same placed word.
pub(crate) fn parse_word_content<'tree>(
    typed: SourceBound<'tree, '_, WordWithOptionalAnnotationsNode<'tree>>,
    errors: &impl ErrorSink,
) -> ParseOutcome<UtteranceContent> {
    const RULE: &str = "word_with_optional_annotations";
    let view = crate::generated_views::word_with_optional_annotations::SourceView::of(typed)
        .map_err(crate::CstFailure::from);
    let node = typed.raw_node();
    let source = typed.source();
    let Ok(view) = report_admission(view, node, source, errors) else {
        return ParseOutcome::Rejected;
    };
    surface_view_displaced(view.walk(), RULE, errors);
    let body = view.body();
    let word = required_view_member::<StandaloneWordNode>(body.word(), RULE, "word");
    let replacement = body
        .part1()
        .map_or(SourceMember::Absent, |group| group.replacement());
    let replacement = optional_view_member::<ReplacementNode>(replacement, RULE, "replacement");
    let annotations =
        optional_view_member::<BaseAnnotationsNode>(body.annotations(), RULE, "annotations");
    let word = report_admission(word, node, source, errors);
    let replacement = report_admission(replacement, node, source, errors);
    let annotations = report_admission(annotations, node, source, errors);
    let (Ok(word), Ok(replacement), Ok(annotations)) = (word, replacement, annotations) else {
        return ParseOutcome::Rejected;
    };
    let word = convert_word_node(word, errors).map(|lowered| lowered.into_word());
    let replacement = match replacement {
        Some(bound) => {
            let end = bound.raw_node().end_byte();
            parse_replacement(bound, errors).map(|outcome| match outcome {
                ParseOutcome::Parsed(replacement) => {
                    ReplacementSyntax::Complete { replacement, end }
                }
                ParseOutcome::Rejected => ReplacementSyntax::Recovered,
            })
        }
        None => Ok(ReplacementSyntax::Absent),
    };
    let markers = annotations
        .map(|node| parse_scoped_annotations(node, errors))
        .transpose();
    match (word, replacement, markers) {
        (Ok(ParseOutcome::Parsed(word)), Ok(replacement), Ok(markers)) => {
            finish_annotated_word(node, word, replacement, markers.unwrap_or_default())
        }
        _ => ParseOutcome::Rejected,
    }
}

fn finish_annotated_word(
    node: tree_sitter::Node<'_>,
    w: Word,
    replacement: ReplacementSyntax,
    markers: Vec<ParsedAnnotation>,
) -> ParseOutcome<UtteranceContent> {
    // The node is the whole chain, word through its final `]`; the fold
    // reads only its start, and each value it builds ends at its own last
    // part. A replaced word ends at the replacement's `]` (through its last
    // scoped annotation once the fold attaches one), as the re2c backend
    // places it.
    let whole = span_of(node);
    let core = match replacement {
        ReplacementSyntax::Complete { replacement, end } => {
            MarkerSeed::ReplacedWord(Box::new(ReplacedWord::new(
                talkbank_model::Span::new(whole.start(), end),
                w,
                replacement,
            )))
        }
        ReplacementSyntax::Absent | ReplacementSyntax::Recovered => MarkerSeed::Word(Box::new(w)),
    };
    ParseOutcome::parsed(fold_marker_chain(core, markers, whole))
}

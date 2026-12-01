//! Parsing for replacement annotations (`[: ... ]`), over the generated
//! typed traversal.
//!
//! CHAT reference anchors:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Replacement_Scope>

use crate::error::{DiagnosticLocation, ErrorCode, ErrorContext, ErrorSink, ParseError};
use crate::generated_views::{
    AsRawNode, ReplacementNode, SourceBound, SourceMember, StandaloneWordNode,
};
use crate::model::Replacement;
use crate::parser::node_span::span_of;
use crate::parser::tree_parsing::main_tier::word::convert_word_node;
use crate::parser::tree_parsing::parser_helpers::surface_view_displaced;
use crate::parser::typed_cst::{ReportedCstFailure, report_admission, required_view_member};
use talkbank_model::ParseOutcome;
use tree_sitter::Node;

/// Lower the first and repeated placed replacement words in source order.
pub(in crate::parser) fn parse_replacement<'tree>(
    typed: SourceBound<'tree, '_, ReplacementNode<'tree>>,
    errors: &impl ErrorSink,
) -> Result<ParseOutcome<Replacement>, ReportedCstFailure> {
    const RULE: &str = "replacement";
    let source = typed.source();
    let node = typed.raw_node();
    let view = report_admission(
        crate::generated_views::replacement::SourceView::of(typed).map_err(crate::CstFailure::from),
        node,
        source,
        errors,
    )?;
    surface_view_displaced(view.walk(), RULE, errors);
    let fields = view.body();
    let members = std::iter::once(fields.part2().standalone_word())
        .chain(fields.part3().iter().map(|group| group.standalone_word()));
    let mut words = Vec::new();
    let mut failure = None;
    for member in members {
        if !matches!(member, SourceMember::Present(_)) {
            continue;
        }
        let word = report_admission(
            required_view_member::<StandaloneWordNode>(member, RULE, "standalone_word"),
            node,
            source,
            errors,
        )
        .and_then(|word| {
            let raw = word.raw_node();
            if raw.start_byte() == raw.end_byte() {
                report(
                    raw,
                    word.source(),
                    errors,
                    "Replacement text empty".to_string(),
                );
                return Ok(ParseOutcome::Rejected);
            }
            convert_word_node(word, errors).map(|word| word.into_replacement_word(errors))
        });
        match word {
            Ok(ParseOutcome::Parsed(word)) => words.push(word),
            Ok(ParseOutcome::Rejected) => {}
            Err(reported) => {
                failure.get_or_insert(reported);
            }
        }
    }
    if let Some(failure) = failure {
        return Err(failure);
    }
    Ok(
        match talkbank_model::model::annotation::ReplacementWords::new(words) {
            Ok(words) => ParseOutcome::Parsed(Replacement::new(words)),
            Err(_) => ParseOutcome::Rejected,
        },
    )
}

/// A `ReplacementParseError` at `node`.
fn report(node: Node, source: &str, errors: &impl ErrorSink, message: String) {
    errors.report(ParseError::new(
        ErrorCode::ReplacementParseError,
        DiagnosticLocation::new(span_of(node)),
        ErrorContext::new(source, span_of(node), ""),
        message,
    ));
}

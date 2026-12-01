//! Checked CST recovery and transitional text boundaries.
//!
//! Generated slots describe grammar structure. These helpers report recovery
//! states and reject failed reads without manufacturing successful values.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#File_Format>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>

use crate::error::{DiagnosticLocation, ErrorCode, ErrorContext, ErrorSink, ParseError};
use crate::generated_views::SourceBindingError;
use crate::parser::node_span::span_of;
use talkbank_model::ParseOutcome;
use tree_sitter::Node;

/// Check if a node is a MISSING placeholder and report error if so
///
/// **Purpose:** Report MISSING nodes at raw-node boundaries not yet using typed slots.
///
/// Returns `true` if node is valid (not MISSING), `false` if MISSING (error already reported)
pub fn check_not_missing(node: Node, source: &str, errors: &impl ErrorSink, context: &str) -> bool {
    if node.is_missing() {
        errors.report(ParseError::new(
            ErrorCode::MissingRequiredElement,
            DiagnosticLocation::new(span_of(node)),
            ErrorContext::new(source, span_of(node), node.kind()),
            format!(
                "Tree-sitter error recovery: MISSING '{}' node inserted in {}",
                node.kind(),
                context
            ),
        ).with_suggestion(
            "This CHAT construct appears to be invalid or malformed. Check the CHAT format specification for correct syntax."
        ));
        false
    } else {
        true
    }
}

/// Read a node range or report rejection; failure cannot manufacture text.
///
/// This transitional raw-node boundary checks bounds and UTF-8 boundaries.
/// It does not certify source provenance: migrated consumers use the generated
/// producer-bound SourceSlice instead of passing an independent string.
pub fn extract_utf8_text<'a>(
    node: Node,
    source: &'a str,
    errors: &impl ErrorSink,
    context: &str,
) -> ParseOutcome<&'a str> {
    match source.get(node.byte_range()) {
        Some(text) => ParseOutcome::parsed(text),
        None => {
            errors.report(crate::parser::typed_cst::cst_failure_diagnostic(
                node,
                source,
                SourceBindingError::InvalidRange,
            ).with_suggestion(format!(
                "While reading {context}, use the source that produced this tree; node ranges must be valid UTF-8 boundaries in that source."
            )));
            ParseOutcome::rejected()
        }
    }
}

/// The first direct child of `node` whose kind is `kind`.
///
/// One owner for a five-line idiom that had grown three byte-identical private
/// copies (header dispatch, the `@Types` header, the `@PID` header) plus a
/// fourth inline use. None of them is reachable from the others, so each new
/// need produced another copy; that is how the third one came to exist.
///
/// This is NOT the banned `node.kind()` hand-walk. That ban is about driving
/// the PARSE by scanning kinds instead of the generated typed traversal. This
/// looks inside a node the traversal does not type: an ERROR node's recovered
/// children, or a header whose internals predate the migration.
pub(crate) fn find_child_by_kind<'a>(node: Node<'a>, kind: &str) -> Option<Node<'a>> {
    let mut cursor = node.walk();
    node.children(&mut cursor)
        .find(|child| child.kind() == kind)
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod text_boundary_tests {
    use super::*;
    use crate::TreeSitterParser;
    use talkbank_model::ErrorCollector;

    // Raw-node compatibility boundary: a mismatched source must neither panic
    // on indexing nor manufacture an empty successful text value.
    /// Guards: Raw node text extraction refuses an unrelated empty source with one internal fault.
    /// Kind: contract
    /// Not a type: Production SourceBound readers retain origin, while this raw node adapter admits
    ///   independent external arguments. The raw adapter still accepts node and source separately,
    ///   so an actual native root versus empty bytes must cross its range edge.
    /// State: One native reference parse supplies the root and actual bytes. The second source is
    ///   intentionally unrelated to exercise the remaining raw API.
    /// Concurrency: The parser tree and sink belong exclusively to this invocation.
    #[test]
    fn text_read_rejects_out_of_source_ranges() {
        let source = include_str!("../../../../../../spec/rules/E502/no-end-header.cha");
        let parser = TreeSitterParser::new().expect("grammar");
        let parsed = parser.parse_source(source).expect("parse");
        let errors = ErrorCollector::new();
        assert_eq!(
            extract_utf8_text(parsed.root_node().node(), source, &errors, "root").into_option(),
            Some(source),
        );
        assert!(errors.to_vec().is_empty());
        assert!(extract_utf8_text(parsed.root_node().node(), "", &errors, "root").is_none());
        let diagnostics = errors.into_vec();
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].code, ErrorCode::InternalError);
        assert!(talkbank_model::CompletedDiagnostics::admit(diagnostics).is_err());
    }
}

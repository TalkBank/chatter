//! Admission and lowering of one complete wrapped header fragment.

use super::super::header_parser::{parse_header_node, parse_pre_begin_header};
use super::finder::{HeaderLookupError, SelectedHeader, find_header_node_in_tree, first_child};
use crate::api::fragment::{FragmentCoverageError, ParsedFragment, Synthetic};
use crate::error::{
    DiagnosticLocation, ErrorCode, ErrorContext, ErrorSink, ParseError, ParseErrors, ParseResult,
};
use crate::generated_views::{AsRawNode, PreBeginHeaderChoice};
use crate::model::Header;
use crate::node_types::*;
use crate::parser::node_span::span_of;
use talkbank_model::{ParseOutcome, TierFindings};

/// How much of the header line the caller supplied.
#[derive(Clone, Copy)]
pub(crate) enum HeaderCoverage {
    /// The caller's input is the whole header line; the node must start
    /// where it starts and leave at most one line ending after it.
    WholeLine,
    /// The wrapper supplied the `@Label:\t` prefix; the node may start in it
    /// but must still account for every non-whitespace byte of caller input.
    LabelSupplied,
}

/// Lowering owns the node and the source whose complete input it represents.
/// No caller can lower a header merely because it starts inside the input.
///
/// Every diagnostic this type returns or reports is in the caller's DOCUMENT
/// coordinates: lowering faults pass through the wrapper's sink, and
/// admission refusals are placed at the caller's whole input. A caller
/// reports them as they are, without a second rebase.
pub(crate) struct HeaderFragment<'tree, 'source, 'input> {
    header: SelectedHeader<'tree, 'source>,
    parsed: &'tree ParsedFragment<'source, 'input>,
}

impl<'tree, 'source, 'input> HeaderFragment<'tree, 'source, 'input> {
    pub(crate) fn admit(
        parsed: &'tree ParsedFragment<'source, 'input>,
        header_index: usize,
        coverage: HeaderCoverage,
    ) -> ParseResult<Self> {
        let fragment = parsed.fragment();
        let header = (|| -> Result<_, HeaderLookupError> {
            let root = parsed.parsed_source().root()?;
            let root = if root.raw_node().kind() == SOURCE_FILE {
                first_child(root)?
                    .filter(|child| child.raw_node().kind() == FULL_DOCUMENT)
                    .unwrap_or(root)
            } else {
                root
            };
            find_header_node_in_tree(root, header_index)
        })()
        .map_err(|error| {
            let code = match &error {
                HeaderLookupError::NotFound { .. } => ErrorCode::TierValidationError,
                HeaderLookupError::Binding(_) => ErrorCode::TreeParsingError,
            };
            ParseErrors::from(vec![
                fragment
                    .whole_input_error(code, "header", error.to_string())
                    .with_suggestion(
                        "Check that all header lines are well-formed and appear before utterances",
                    ),
            ])
        })?;
        let node = header.source().raw_node();
        let span = parsed.node_span(node);
        match coverage {
            HeaderCoverage::WholeLine => fragment.require_complete_input(span),
            HeaderCoverage::LabelSupplied => fragment.require_complete_labelled_input(span),
        }
        .map_err(|failure| {
            let error = match failure {
                FragmentCoverageError::OutsideInput => fragment
                    .whole_input_error(
                        ErrorCode::TierValidationError,
                        "header",
                        "Tier validation error: header node resolved outside input range (wrapper artifact)",
                    )
                    .with_suggestion(
                        "Check header formatting, the line may be malformed or in the wrong position",
                    ),
                FragmentCoverageError::Incomplete => fragment.whole_input_error(
                    ErrorCode::TierValidationError,
                    "header",
                    "Expected exactly one complete header fragment",
                ),
            };
            ParseErrors::from(vec![error])
        })?;
        Ok(Self { header, parsed })
    }

    /// Lower the admitted header. Its spans are synthetic; the wrapper that
    /// owns `parsed` rebases them. Every diagnostic reaches `errors`, in the
    /// caller's coordinates; a header lowered past an error is still
    /// returned, for the fragment admission to refuse.
    pub(crate) fn lower(self, errors: &impl ErrorSink) -> ParseOutcome<Synthetic<Header>> {
        let Self { header, parsed } = self;
        let fragment = parsed.fragment();
        let source = header.source();
        let header_node = source.raw_node();
        let wrapped = source.source();
        // Dispatch to appropriate header parser
        // The source owner projects diagnostics into the caller's input; the
        // recorder only says whether an error was reported, for the backstop
        // below.
        let projected = fragment.error_sink(errors);
        let error_sink = TierFindings::new(&projected);
        // SelectedHeader admits only generated named header kinds, never a
        // generic ERROR. MISSING placeholders still require normal lowering
        // and recovery diagnostics; kind admission does not certify validity.
        let header = if let Some(choice) = source.typed::<PreBeginHeaderChoice>() {
            match parse_pre_begin_header(choice, &error_sink) {
                Ok(ParseOutcome::Parsed(header)) => header,
                // A source-admission fault: the fragment's own diagnostics
                // are the result, and no header is lowered.
                Ok(ParseOutcome::Rejected) => return ParseOutcome::Rejected,
                Err(fault) => {
                    crate::parser::typed_cst::report_cst_failure(
                        header_node,
                        wrapped,
                        fault,
                        &error_sink,
                    );
                    return ParseOutcome::Rejected;
                }
            }
        } else {
            match header_node.kind() {
                // Document anchors are outside both header supertype choices.
                UTF8_HEADER => Header::Utf8,
                BEGIN_HEADER => Header::Begin,
                END_HEADER => Header::End,
                // EVERYTHING ELSE goes to the one exhaustive dispatcher.
                //
                // This used to be nineteen more hand-written arms plus an
                // `unknown =>` catch-all, and it covered 19 of the `header`
                // supertype's 34 subtypes. The other 15 (`@Activities`,
                // `@Location`, `@Options`, `@Time Start`, `@Transcriber`,
                // ...) parsed correctly INSIDE a document, where
                // `parse_header_node` matches `HeaderChoice` exhaustively,
                // and were REJECTED here, out of the public header fragment
                // entry point. Two dispatchers for one job, one of them a
                // drifted subset, and the tests covered only the arms that
                // existed.
                //
                // `dispatch_header_choice` has no `_` arm, so a future
                // `header` subtype fails to compile until it is handled
                // rather than silently reaching a catch-all here.
                unknown => match parse_header_node(source, &error_sink) {
                    ParseOutcome::Parsed(header) => header,
                    // Not a `header` subtype at all: reported, and no
                    // unknown-header model is constructed.
                    ParseOutcome::Rejected => {
                        error_sink.report(ParseError::new(
                            ErrorCode::MalformedTierContent,
                            DiagnosticLocation::new(span_of(header_node)),
                            ErrorContext::new(wrapped, span_of(header_node), ""),
                            format!(
                                "Unknown header type '{unknown}' - will be flagged during validation"
                            ),
                        ));
                        return ParseOutcome::Rejected;
                    }
                },
            }
        };

        // The fragment has no whole-tree backstop. A header kept as unknown
        // because its body is unparsable (an ERROR where the body belongs)
        // carries no diagnostic of its own, since in a document the backstop
        // reports it; here the fragment reports the header's recovery nodes
        // itself, unless its lowering already reported an error, so the
        // outcome does not depend on the entry point.
        error_sink.finish().report_consequence(|| {
            crate::parser::tree_parsing::parser_helpers::collect_recovery_nodes(
                source.language_node(),
                wrapped,
                |diagnostic| projected.report(diagnostic),
            );
        });
        ParseOutcome::Parsed(parsed.lowered(header))
    }
}

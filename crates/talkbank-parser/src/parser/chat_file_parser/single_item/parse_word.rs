//! Parse isolated CHAT words via multi-root grammar.
//!
//! With `standalone_word` in the source_file union, a bare word like `hello`
//! or `&-uh` is parsed directly, no synthetic wrapper needed.
//!
//! CHAT reference anchors:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Words>

use super::TreeSitterParser;
use super::helpers::{FragmentChoice, FragmentRoot};
use crate::api::fragment::reported;
use crate::error::{
    DiagnosticLocation, ErrorCode, ErrorContext, ParseError, ParseErrors, ParseResult,
};
use crate::generated_views::{AsRawNode, ParsedSource, SourceBound, StandaloneWordNode};
use crate::model::Word;
use crate::parser::tree_parsing::main_tier::word::convert_word_node;
use talkbank_model::{ErrorSink, ParseOutcome};

/// Lower a single word token directly via the multi-root grammar, in input
/// coordinates.
///
/// The input (e.g., `hello`, `&-uh`, `hel(lo)`) is parsed directly as a
/// `standalone_word` fragment. No synthetic `*CHI:\t... .` wrapper is needed.
/// Every diagnostic reaches `errors`; a word lowered past one is still
/// returned, for the fragment admission to refuse.
pub(super) fn lower_word(
    parser: &TreeSitterParser,
    input: &str,
    errors: &impl ErrorSink,
) -> ParseOutcome<Word> {
    if input.is_empty() {
        errors.report(ParseError::new(
            ErrorCode::InvalidWordFormat,
            DiagnosticLocation::from_offsets(0, 0),
            ErrorContext::new(input, talkbank_model::Span::new(0, 0), input),
            "Empty word input",
        ));
        return ParseOutcome::Rejected;
    }

    let ParseOutcome::Parsed(tree) = reported(parser.parse_source(input), errors) else {
        return ParseOutcome::Rejected;
    };
    match WordFragment::admit(&tree) {
        Ok(admitted) => admitted.lower(errors),
        Err(refused) => {
            errors.report_vec(refused.into_error_vec());
            ParseOutcome::Rejected
        }
    }
}

/// A complete standalone-word selection and the source owned by its producer.
/// Only admission constructs this phase; lowering accepts no independent bytes.
struct WordFragment<'tree, 'source> {
    source: SourceBound<'tree, 'source, StandaloneWordNode<'tree>>,
}

impl<'tree, 'source> WordFragment<'tree, 'source> {
    fn admit(parsed: &'tree ParsedSource<'source>) -> ParseResult<Self> {
        let input = parsed.source();
        let failure = |code, message: String| {
            ParseErrors::from(vec![ParseError::new(
                code,
                DiagnosticLocation::from_offsets(0, input.len()),
                ErrorContext::new(input, talkbank_model::Span::new(0, input.len()), input),
                message,
            )])
        };
        let root = FragmentRoot::inspect(parsed)
            .map_err(|error| {
                failure(
                    ErrorCode::TreeParsingError,
                    format!("Word root is unreadable: {error}"),
                )
            })?
            .ok_or_else(|| {
                failure(
                    ErrorCode::TreeParsingError,
                    format!(
                        "Expected source_file root, got '{}'",
                        parsed.root_node().node().kind()
                    ),
                )
            })?;
        let Some(FragmentChoice::StandaloneWord(node)) = root.choice() else {
            // Raw shape is used only to describe the refused input. Admission
            // and lowering dispatch through the generated typed selection.
            let found = match parsed.root_node().node().child(0) {
                Some(child) => format!("got '{}'", child.kind()),
                None => "got no node at all".to_owned(),
            };
            return Err(failure(
                ErrorCode::InvalidWordFormat,
                format!("Expected standalone_word fragment, {found}"),
            ));
        };
        if root.has_surplus() || node.raw_node().has_error() {
            return Err(failure(
                ErrorCode::InvalidWordFormat,
                "Word input contains unparsable content".to_owned(),
            ));
        }
        Ok(Self { source: node })
    }

    fn lower(self, errors: &impl ErrorSink) -> ParseOutcome<Word> {
        let input = self.source.source();
        let word_span = crate::parser::node_span::span_of(self.source.raw_node());

        // Every diagnostic of the conversion reaches the caller; a word
        // lowered past an error is returned for the fragment admission to
        // refuse. A rejection, or a CST failure, was reported by its producer.
        let recorder = talkbank_model::TierFindings::new(errors);
        let converted = convert_word_node(self.source, &recorder);
        // A conversion that reported an error is refused on it: the shape
        // and suffix checks below would only add a cascade.
        if let talkbank_model::TierParse::Damaged(_) = recorder.finish() {
            return ParseOutcome::Rejected;
        }
        let Ok(lowered) = converted else {
            return ParseOutcome::Rejected;
        };
        let incomplete = || {
            ParseError::new(
                ErrorCode::InvalidWordFormat,
                DiagnosticLocation::from_offsets(0, input.len()),
                ErrorContext::new(input, talkbank_model::Span::new(0, input.len()), input),
                "Failed to build word from parse tree",
            )
        };
        lowered
            .into_fragment_word(errors, incomplete)
            .and_then(|word| {
                // Standalone admission retains its suffix-refusal contract.
                // The shared model owns the rule; document lowering instead
                // keeps this recovery for its subsequent validation phase.
                match word
                    .form_type()
                    .and_then(|form| form.recovery_diagnostic(word.location))
                {
                    Some(mut diagnostic) => {
                        diagnostic.context = Some(ErrorContext::new(input, word_span, input));
                        errors.report(diagnostic);
                        ParseOutcome::Rejected
                    }
                    None => ParseOutcome::Parsed(word),
                }
            })
    }
}

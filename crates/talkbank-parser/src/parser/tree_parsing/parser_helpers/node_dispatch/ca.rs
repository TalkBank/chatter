//! Parsers for Conversation Analysis marker tokens.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#CA_Option>

use crate::error::{DiagnosticLocation, ErrorCode, ErrorContext, ErrorSink, ParseError, Span};
use crate::generated_views::{AsRawNode, CaDelimiterNode, CaElementNode, SourceBound};
use crate::model::{CADelimiter, CADelimiterType, CAElement, CAElementType};
use crate::parser::node_span::span_of;
use crate::parser::typed_cst::BoundKind;
use talkbank_model::ParseOutcome;

/// Closed within this module: a generated CA kind determines both the symbol
/// registry and the output model. A caller cannot mix element and delimiter
/// labels, decoders or model constructors.
trait CaToken<'tree>: BoundKind<'tree> {
    type Output;
    const LABEL: &'static str;
    fn from_char(ch: char, span: Span) -> Option<Self::Output>;
}

impl<'tree> CaToken<'tree> for CaElementNode<'tree> {
    type Output = CAElement;
    const LABEL: &'static str = "element";

    fn from_char(ch: char, span: Span) -> Option<Self::Output> {
        CAElementType::from_char(ch).map(|kind| CAElement::new(span, kind))
    }
}

impl<'tree> CaToken<'tree> for CaDelimiterNode<'tree> {
    type Output = CADelimiter;
    const LABEL: &'static str = "delimiter";

    fn from_char(ch: char, span: Span) -> Option<Self::Output> {
        CADelimiterType::from_char(ch).map(|kind| CADelimiter::new(span, kind))
    }
}

/// Converts a generated CA element through checked source admission.
pub(crate) fn parse_ca_element_node<'tree>(
    node: SourceBound<'tree, '_, CaElementNode<'tree>>,
    errors: &impl ErrorSink,
) -> ParseOutcome<CAElement> {
    parse_ca_token(node, errors)
}

/// Converts a generated CA delimiter through checked source admission.
pub(crate) fn parse_ca_delimiter_node<'tree>(
    node: SourceBound<'tree, '_, CaDelimiterNode<'tree>>,
    errors: &impl ErrorSink,
) -> ParseOutcome<CADelimiter> {
    parse_ca_token(node, errors)
}

fn parse_ca_token<'tree, T: CaToken<'tree>>(
    typed: SourceBound<'tree, '_, T>,
    errors: &impl ErrorSink,
) -> ParseOutcome<T::Output> {
    let node = typed.raw_node();
    // The whole-tree recovery pass reports MISSING (E342); it names no symbol.
    if node.is_missing() {
        return ParseOutcome::rejected();
    }
    let text = typed.text();
    let source = typed.source();
    let span = span_of(node);
    // Present CA tokens are single symbols from the shared generated registry.
    // Empty or unknown text means a producer or source-association fault;
    // actual MISSING recovery was handled above.
    let Some(ch) = text.chars().next() else {
        errors.report(ParseError::new(
            ErrorCode::InternalError,
            DiagnosticLocation::new(span_of(node)),
            ErrorContext::new(source, span_of(node), ""),
            format!("Empty CA {} token", T::LABEL),
        ));
        return ParseOutcome::rejected();
    };
    match T::from_char(ch, span) {
        Some(value) => ParseOutcome::parsed(value),
        None => {
            errors.report(ParseError::new(
                ErrorCode::InternalError,
                DiagnosticLocation::new(span_of(node)),
                ErrorContext::new(source, span_of(node), ""),
                format!("Unknown CA {} character '{ch}'", T::LABEL),
            ));
            ParseOutcome::rejected()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TreeSitterParser;
    use crate::error::ErrorCollector;

    /// Guards: CA registry dispatch decodes actual native element and delimiter spellings.
    /// Kind: boundary
    /// Not a type: SourceBound carries exact tree and bytes. The CA reference spellings still
    ///   need to be accepted by the corresponding model token registries.
    /// State: [native-parser-embedded-bytes]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn reference_ca_tokens_keep_typed_registries_and_checked_source_reads() {
        let parser = TreeSitterParser::new().expect("grammar");
        let mut elements = 0;
        let mut delimiters = 0;
        for source in [
            include_str!("../../../../../../../corpus/reference/ca/intonation.cha"),
            include_str!("../../../../../../../corpus/reference/ca/nonvocal-and-long-features.cha"),
            include_str!("../../../../../../../corpus/reference/ca/stacked-markers.cha"),
        ] {
            let parsed = parser.parse_source(source).expect("parse");
            for node in parsed.root().expect("root").descendants() {
                let node = node.expect("readable descendant");
                if let Some(typed) = node.typed::<CaElementNode>() {
                    check_source(typed);
                    elements += 1;
                }
                if let Some(typed) = node.typed::<CaDelimiterNode>() {
                    check_source(typed);
                    delimiters += 1;
                }
            }
        }
        assert!(elements > 0);
        assert!(delimiters > 0);
    }

    fn check_source<'tree, T: CaToken<'tree>>(bound: SourceBound<'tree, '_, T>) {
        let errors = ErrorCollector::new();
        assert!(parse_ca_token(bound, &errors).into_option().is_some());
        assert!(errors.into_vec().is_empty());
    }
}

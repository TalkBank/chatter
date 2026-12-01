//! Lexical admission for the deliberately opaque `word_lang_suffix` token.
//!
//! The grammar keeps this immediate token whole so `:` and `&` cannot be
//! consumed as unrelated word structure. Decode only the source-bound kind,
//! then convert every component atomically; registry validity is a later policy.

use crate::error::{DiagnosticLocation, ErrorCode, ErrorContext, ErrorSink, ParseError};
use crate::generated_views::{AsRawNode, SourceBound, WordLangSuffixNode};
use crate::parser::node_span::span_of;
use talkbank_model::ParseOutcome;
use talkbank_model::WordLanguageMarker;

fn report_fault<'tree>(
    token: SourceBound<'tree, '_, WordLangSuffixNode<'tree>>,
    message: &str,
    errors: &impl ErrorSink,
) {
    let node = token.raw_node();
    errors.report(ParseError::new(
        ErrorCode::TreeParsingError,
        DiagnosticLocation::new(span_of(node)),
        ErrorContext::new(token.source(), span_of(node), WordLangSuffixNode::KIND.name),
        message,
    ));
}

pub(super) fn parse_language_suffix<'tree>(
    token: SourceBound<'tree, '_, WordLangSuffixNode<'tree>>,
    errors: &impl ErrorSink,
) -> ParseOutcome<WordLanguageMarker> {
    let spelling = token.text();
    if spelling == "@s" {
        return ParseOutcome::Parsed(WordLanguageMarker::Shortcut);
    }
    let Some(payload) = spelling.strip_prefix("@s:") else {
        report_fault(token, "Expected @s or @s:codes", errors);
        return ParseOutcome::Rejected;
    };
    match WordLanguageMarker::from_explicit_payload(payload) {
        Ok(marker) => ParseOutcome::Parsed(marker),
        Err(error) => {
            report_fault(token, &format!("Invalid @s language code: {error}"), errors);
            ParseOutcome::Rejected
        }
    }
}

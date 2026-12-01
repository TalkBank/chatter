//! Parser for main-tier postcodes (`[+ ... ]`).
//!
//! # Related CHAT Manual Sections
//!
//! - CHAT manual, "Utterance level error coding (post-codes)" (section 18.2;
//!   it has no named anchor, `#_Toc208734963` in the 2026-09-03 build)
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>

use crate::error::{DiagnosticLocation, ErrorCode, ErrorContext, ErrorSink, ParseError};
use crate::generated_views::{AsRawNode, PostcodeNode, SourceBound};
use crate::model::Postcode;
use crate::parser::node_span::span_of;
use talkbank_model::ParseOutcome;

/// Parse a single postcode node [+ text].
///
/// The grammar's `postcode` is `[+`, a space, an optional trimmed code and
/// the shared bracket close. The code is the node's text between `[+ ` and
/// `]`, trimmed on both sides; a postcode with none is E363.
pub fn parse_postcode_node<'tree>(
    typed: SourceBound<'tree, '_, PostcodeNode<'tree>>,
    errors: &impl ErrorSink,
) -> ParseOutcome<Postcode> {
    let node = typed.raw_node();
    let source = typed.source();
    let text = typed.text();

    // Strip the "[+ " prefix and "]" suffix; padding on either side of the
    // code is extra whitespace, trimmed (ruling of 2026-11-18).
    let code = text
        .strip_prefix("[+ ")
        .and_then(|s| s.strip_suffix(']'))
        .map(str::trim);

    let value = match code {
        Some(payload) => Postcode::from_lexed(span_of(node), payload, text),
        None => Postcode::unparsed(span_of(node), text),
    };
    if value.text().is_none() {
        errors.report(ParseError::new(
            ErrorCode::InvalidPostcode,
            DiagnosticLocation::new(span_of(node)),
            ErrorContext::new(source, span_of(node), "postcode"),
            "Postcode is missing required content".to_string(),
        ));
    }
    ParseOutcome::parsed(value)
}

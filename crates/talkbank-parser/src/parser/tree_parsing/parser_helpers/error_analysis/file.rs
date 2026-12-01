//! File-level `ERROR` analysis and fallback diagnostic routing.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#File_Format>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Headers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

use crate::error::{DiagnosticLocation, ErrorCode, ErrorContext, ErrorSink, ParseError};
use crate::generated_views::{AsRawNode, SourceSlice};

/// Report top-level recovery without inventing header or utterance structure
/// from its text. Delimiter diagnostics require actual parsed delimiter nodes.
pub(crate) fn analyze_error_node(
    bound: SourceSlice<'_, '_>,
    errors: &impl ErrorSink,
) -> Option<talkbank_model::RecoveryFinding> {
    let node = bound.raw_node();
    let source = bound.source();
    let error_text = bound.text();
    if error_text.trim_end_matches(['\r', '\n']) == "@End" {
        return None;
    }
    let start = node.start_byte();
    let end = node.end_byte();

    if let super::dedicated::QuotationDelimiterScan::Unbalanced(finding) =
        super::dedicated::scan_quotation_delimiters(node)
    {
        return talkbank_model::RecoveryFinding::report(errors, finding.into_diagnostic(source));
    }

    // Generic file-level error
    talkbank_model::RecoveryFinding::report(
        errors,
        ParseError::new(
            ErrorCode::UnparsableContent,
            DiagnosticLocation::from_offsets(start, end),
            ErrorContext::new(source, talkbank_model::Span::new(start, end), error_text),
            format!(
                "Unparsable content at file level: '{}'",
                match error_text.lines().next() {
                    Some(line) => line,
                    None => error_text,
                }
            ),
        )
        .with_suggestion("Check CHAT format specification for valid syntax at this position"),
    )
}

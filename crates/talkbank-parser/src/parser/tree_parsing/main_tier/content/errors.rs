//! Error classification for main-tier word/content parse failures.
//!
//! This module upgrades generic tree-sitter error spans to domain-specific
//! error codes used by TalkBank diagnostics.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#Words>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Group_Scopes>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Retracing_Scope>

use crate::error::{DiagnosticLocation, ErrorCode, ErrorContext, ErrorSink, ParseError};
use crate::generated_views::{AsRawNode, LinkerChoice, SourceBindingError};
use crate::node_types::{CONTENT_ITEM, LINKER_QUICK_UPTAKE, TAB, WHITESPACES};
use crate::parser::node_span::span_of;
use crate::parser::tree_parsing::helpers::ReadableRecovery;
use crate::parser::tree_parsing::parser_helpers::find_child_by_kind;
use crate::parser::typed_cst::Classified;
use talkbank_model::chars::{LEFT_SINGLE_QUOTE, RIGHT_SINGLE_QUOTE};
use tree_sitter::Node;

/// Classify a main-tier recovery node.
///
/// The fault is a fact about the user's file, not about where Tree-sitter's
/// recovery placed the node, so the node's own content decides it: a stray
/// tab (E370) wherever it stands, word-level classification otherwise.
pub(crate) fn classify_main_tier_recovery(error_node: Node, source: &str) -> ParseError {
    // A stray tab is the same fault wherever recovery leaves it: beside the
    // body (a displaced prefix) or inside a word in the body (`he<tab>llo`,
    // where recovery since 2026-11-18 keeps the tab local to the word).
    match stray_tab(error_node, source) {
        Some(tab) => tab,
        None => analyze_word_error(error_node, source),
    }
}

/// Keep a main-tier ERROR stretch as the model's unreadable item, after
/// reporting it as [`classify_main_tier_recovery`] names it. The item holds
/// the stretch's text without the padding around it, so the CHAT writer,
/// which separates items itself, writes the author's bytes back. `None` for
/// an ERROR holding only padding (nothing was written there).
pub(crate) fn unreadable_item(
    error_node: Node,
    source: &str,
    errors: &impl ErrorSink,
) -> Option<talkbank_model::UnreadableContent> {
    errors.report(classify_main_tier_recovery(error_node, source));
    let span = span_of(error_node);
    let text = source.get(span.to_range())?;
    let lead = text.len() - text.trim_start().len();
    let written = text.trim();
    let start = span.start() + lead;
    talkbank_model::UnreadableContent::new(
        talkbank_model::Span::new(start, start + written.len()),
        written,
    )
}

/// E370 for a recovery node holding a stray tab.
///
/// The tab after the speaker code is the tier DELIMITER, so a second one
/// mid-line (CLAN CHECK 132) breaks the line's structure and no word-level code
/// can say so. This was previously reported as a structural error only by
/// accident: a recovery node displaced `tier_body` into an `Unexpected` slot,
/// and the ordering complaint that produced happened to be true. With the
/// displacement fixed, `tier_body` is Present and correct, so the fault has to
/// be named directly rather than inferred from a broken shape.
///
/// The tab is found by looking for a `tab` CHILD of the recovery node, not by
/// searching its text: a tab inside a word or a comment is not this fault, and
/// a substring search cannot tell the difference.
fn stray_tab(error_node: Node, source: &str) -> Option<ParseError> {
    let tab = find_child_by_kind(error_node, TAB)?;
    // The diagnostic is the model's, the one re2c reports for the same tab
    // from `TierWhitespace::judge`, and it points at the tab itself.
    talkbank_model::TierWhitespace::TabWhereSpaceBelongs { tab: span_of(tab) }.diagnostic(source)
}

/// Classifies a word/content `ERROR` node into a specific `ParseError`.
///
/// Private on purpose. Reaching it means going through
/// [`classify_main_tier_recovery`] and naming a region, so the pre-fix
/// affordance (call the word classifier wherever you happen to be) no longer
/// exists. Leaving it reachable would have left the cheaper path the old one,
/// and the guarantee would hold only where someone remembered to opt in.
fn analyze_word_error(error_node: Node, source: &str) -> ParseError {
    match ReadableRecovery::admit(error_node, source) {
        Some(recovery) => analyze_readable_word_error(recovery),
        None => crate::parser::typed_cst::cst_failure_diagnostic(
            error_node,
            source,
            SourceBindingError::InvalidRange,
        ),
    }
}

fn analyze_readable_word_error(recovery: ReadableRecovery<'_, '_>) -> ParseError {
    let error_node = recovery.node();
    let source = recovery.source();
    let error_text = recovery.text();

    if let crate::parser::tree_parsing::parser_helpers::error_analysis::dedicated::QuotationDelimiterScan::Unbalanced(finding) =
        crate::parser::tree_parsing::parser_helpers::error_analysis::dedicated::scan_quotation_delimiters(error_node)
    {
        return finding.into_diagnostic(source);
    }

    // Invalid, redundant, or followed-by-text delimiters do not establish a
    // missing terminator. That rule belongs to validation of the typed main
    // tier. Recovery remains an error here without fabricating that state.
    // E316, the lowest-priority fallback: the model's one diagnostic for an
    // unreadable main-tier stretch, the one re2c reports for the stretch its
    // grammar refuses.
    match talkbank_model::UnreadableStretch::new(span_of(error_node), error_text) {
        Some(stretch) => stretch.diagnostic(),
        // An ERROR node always covers text, so an empty one is a producer
        // fault, not a stretch.
        None => crate::parser::typed_cst::cst_failure_diagnostic(
            error_node,
            source,
            SourceBindingError::InvalidRange,
        ),
    }
}

/// E330 at a node that sits where a bracketed construct (angle group,
/// quotation, pho or sin group) expected a delimiter, its contents or its
/// annotations: the construct has lost its shape there. One owner for the
/// message-only reporter the four construct parsers had each written per
/// position.
pub(crate) fn report_tree_shape(bad: Node, message: String, source: &str, errors: &impl ErrorSink) {
    errors.report(ParseError::new(
        ErrorCode::TreeParsingError,
        DiagnosticLocation::new(span_of(bad)),
        ErrorContext::new(source, span_of(bad), ""),
        message,
    ));
}

/// Diagnose the grammar's dedicated illegal-curly-quote token, not a substring
/// of an otherwise malformed recovery region.
pub(crate) fn illegal_curly_quote_error(node: Node, source: &str) -> ParseError {
    ParseError::new(
        ErrorCode::IllegalCurlyQuote,
        DiagnosticLocation::new(span_of(node)),
        ErrorContext::new(source, span_of(node), ""),
        format!(
            "Curly single quotation mark ({LEFT_SINGLE_QUOTE}/{RIGHT_SINGLE_QUOTE}) is not \
             a legal word character; CHAT requires the ASCII apostrophe (')"
        ),
    )
    .with_suggestion("Replace the curly single quote with the ASCII apostrophe (')")
}

/// Builds the diagnostic for a linker parsed in content position:
/// normally E766, with one carve-out.
///
/// Linkers (`+"`, `++`, `+<`, `+^`, `+,`, `+≈`, `+≋`) connect an utterance
/// to the PREVIOUS one, so they are utterance-initial by definition; the
/// grammar deliberately parses a misplaced one into the CST (the
/// strict+catch-all pattern) so this rule can name and locate it instead
/// of leaving it to ERROR-node recovery's generic E316. `node` is exactly
/// the offending linker token.
///
/// **Carve-out (E233):** a `++` glued to items on BOTH sides (`un++do`)
/// is not a linker at all; it is a word run with an empty compound part.
/// The linker token only wins that lex because `++` outranks the
/// compound marker wherever the content position admits a linker, so
/// naming it "linker must be utterance-initial" would be the
/// message-does-not-match-input defect this rule exists to remove. The
/// glued shape keeps E233, matching the word-level
/// `check_compound_markers` rule in talkbank-model. This parser diagnostic
/// names the adjacent `++` spelling; model validation additionally recognizes
/// empty spoken parts containing only nonlexical markers. The re2c front end
/// still lexes the run as one word, so its E233 comes from the model rule.
/// Adjacency is judged at the enclosing `content_item` wrapper against
/// its non-whitespace siblings, the same span-adjacency mechanism as the
/// E764/E765 family.
pub(crate) fn misplaced_linker_error<'tree>(
    linker: Classified<'tree, '_, LinkerChoice<'tree>>,
) -> ParseError {
    let linker = linker.slice();
    let node = linker.raw_node();
    let source = linker.source();
    if node.kind() == LINKER_QUICK_UPTAKE && is_glued_both_sides(node) {
        return ParseError::new(
            ErrorCode::EmptyCompoundPart,
            DiagnosticLocation::new(span_of(node)),
            ErrorContext::new(source, span_of(node), ""),
            "Compound marker '+' cannot have empty parts (++)".to_string(),
        )
        .with_suggestion("Remove one '+' or add content between compound markers");
    }

    // The source-bound choice already admitted this exact token's text.
    let linker_text = linker.text();
    ParseError::new(
        ErrorCode::LinkerNotUtteranceInitial,
        DiagnosticLocation::new(span_of(node)),
        ErrorContext::new(source, span_of(node), ""),
        format!(
            "Linker '{linker_text}' must be utterance-initial; it links this \
             utterance to the previous one and cannot follow content"
        ),
    )
    .with_suggestion(
        "Move the linker to the start of the utterance, or remove it if no link is intended",
    )
}

/// Whether the (wrapped) item containing `node` is directly glued, with
/// no intervening whitespace sibling, to a sibling item on each side.
fn is_glued_both_sides(node: Node) -> bool {
    // Judge adjacency at the `content_item` wrapper when present: the
    // wrapper is the sibling-level item inside `contents`.
    let item = match node.parent() {
        Some(parent) if parent.kind() == CONTENT_ITEM => parent,
        _ => node,
    };
    let glued_prev = item
        .prev_sibling()
        .is_some_and(|prev| prev.kind() != WHITESPACES && prev.end_byte() == item.start_byte());
    let glued_next = item
        .next_sibling()
        .is_some_and(|next| next.kind() != WHITESPACES && next.start_byte() == item.end_byte());
    glued_prev && glued_next
}

#[cfg(test)]
mod tests {
    /// Guards: Recovery classification requires readable bytes before assigning a CHAT finding.
    /// Kind: boundary
    /// Not a type: SourceBound and selected range admission retain the exact native tree, readable
    ///   slices and structured choices through lowering. The authored lone bracket must classify as
    ///   unparsable while empty and split UTF8 replacement sources produce intrinsic faults.
    /// State: [native-parser-embedded-bytes]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn real_recovery_text_refuses_incompatible_sources_before_classification() {
        use super::{ErrorCode, classify_main_tier_recovery};
        let source = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../spec/rules/E316/an-opening-bracket-inside-a-scoped-group.cha"
        ));
        let parser = crate::TreeSitterParser::new().expect("grammar");
        let parsed = parser.parse_source(source).expect("parse");
        let foreign = "é".repeat(source.len());
        let mut pending = vec![parsed.root_node().node()];
        let mut witnessed = false;
        while let Some(node) = pending.pop() {
            let mut cursor = node.walk();
            pending.extend(node.children(&mut cursor));
            if !node.is_error() || source.get(node.byte_range()) != Some("[") {
                continue;
            }
            assert_eq!(
                classify_main_tier_recovery(node, source).code,
                ErrorCode::UnparsableContent
            );
            for incompatible in ["", foreign.as_str()] {
                let error = classify_main_tier_recovery(node, incompatible);
                assert_eq!(error.code, ErrorCode::InternalError);
                assert!(talkbank_model::CompletedDiagnostics::admit(vec![error]).is_err());
                let mut findings = Vec::new();
                crate::parser::tree_parsing::parser_helpers::collect_recovery_nodes(
                    crate::parser::typed_cst::same_tree(parsed.root_node(), node)
                        .expect("a node of the parsed tree"),
                    incompatible,
                    |diagnostic| findings.push(diagnostic),
                );
                assert_eq!(findings.len(), 1);
                assert_eq!(findings[0].code, ErrorCode::InternalError);
                assert!(talkbank_model::CompletedDiagnostics::admit(findings).is_err());
            }
            witnessed = true;
        }
        assert!(
            witnessed,
            "retained spec must supply a real one-byte recovery node"
        );
    }
}

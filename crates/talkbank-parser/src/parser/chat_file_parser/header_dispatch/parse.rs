//! Header parsing dispatch from tree-sitter nodes to strongly-typed `Header` values.
//!
//! CHAT reference anchors:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Headers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Comment_Header>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Date_Header>

use super::fragment::{HeaderCoverage, HeaderFragment};
use crate::api::fragment::reported;
use crate::api::fragment::{Synthetic, WrappedFragment};
use crate::error::{ErrorCode, ErrorCollector, ErrorSink, ParseError};
use crate::model::Header;
use crate::parser::TreeSitterParser;
use talkbank_model::ParseOutcome;

/// The synthetic documents a lone header line is parsed inside: before
/// `@Begin` (index 1) and after the preamble (index 5).
pub(crate) const PRE_BEGIN_PREFIX: &str = "@UTF8\n";
pub(crate) const PRE_BEGIN_SUFFIX: &str = "\n@Begin\n@Languages:\teng\n@Participants:\tCHI Target_Child\n@ID:\teng|corpus|CHI|||||Target_Child|||\n@End\n";
pub(crate) const POST_BEGIN_PREFIX: &str = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Target_Child\n@ID:\teng|corpus|CHI|||||Target_Child|||\n";
pub(crate) const POST_BEGIN_SUFFIX: &str = "\n@End\n";
/// The header index of a line placed after `POST_BEGIN_PREFIX`.
pub(crate) const POST_BEGIN_HEADER_INDEX: usize = 5;

impl TreeSitterParser {
    /// Parse a header inside a wrapper this caller built, keeping the result
    /// in the wrapper's coordinates for the caller to rebase. Every
    /// diagnostic reaches `errors`, already projected into the caller's
    /// coordinates by the wrapper's sink; a header lowered past an error is
    /// still returned, for the fragment admission to refuse.
    pub(crate) fn lower_wrapped_header(
        &self,
        fragment: &WrappedFragment<'_>,
        header_index: usize,
        coverage: HeaderCoverage,
        errors: &impl ErrorSink,
    ) -> ParseOutcome<Synthetic<Header>> {
        let parsed = match fragment.parse(self) {
            Ok(parsed) => parsed,
            Err(_) => {
                errors.report(
                    fragment
                        .whole_input_error(
                            ErrorCode::TierValidationError,
                            "header",
                            "Tier validation error: tree-sitter could not parse this header line",
                        )
                        .with_suggestion(
                            "Check that the header line follows CHAT format (e.g., @Header:<TAB>value)",
                        ),
                );
                return ParseOutcome::Rejected;
            }
        };
        match HeaderFragment::admit(&parsed, header_index, coverage) {
            Ok(admitted) => admitted.lower(errors),
            Err(refused) => {
                errors.report_vec(refused.into_error_vec());
                ParseOutcome::Rejected
            }
        }
    }

    /// Lower one header line in isolation, in input coordinates, using a
    /// minimal wrapper CHAT document.
    ///
    /// Because tree-sitter requires a complete CHAT document for context, this
    /// wraps the input in two synthetic documents (pre-`@Begin` and
    /// post-`@Begin` positions) and lowers it in each. Structural headers
    /// (`@UTF8`, `@Begin`, `@End`, `@New Episode`, `@Blank`) are recognized on
    /// a fast path without wrapping.
    ///
    /// The positions are ranked by what they reported: a lowered header
    /// before a refusal, then fewer errors, then fewer warnings. The
    /// pre-`@Begin` position is tried first and, when it lowers a header with
    /// no diagnostic at all, taken without trying the other; otherwise the
    /// better-ranked position wins (on a tie, the pre-`@Begin` one when it
    /// lowered with no error, else the post-`@Begin` one), so a clean
    /// post-`@Begin` header beats a warning-only pre-`@Begin` one. Only the
    /// chosen position's diagnostics reach `errors`: the other position is a
    /// wrapper choice, not a reading of the caller's input. A refusal with no
    /// error reported is this backend's defect and is reported as a tool
    /// failure, never left silent.
    pub(crate) fn lower_header_input(
        &self,
        input: &str,
        errors: &impl ErrorSink,
    ) -> ParseOutcome<Header> {
        // Structural headers cannot be wrapped without colliding with the
        // wrapper's own. They are recognized only as written: the header and
        // at most one line ending ([`talkbank_model::FragmentLine`]).
        // Trailing whitespace after one is reported as the whole-file parse
        // reports it (E316); anything else irregular takes the wrapper,
        // which refuses it.
        if let Some(line) = talkbank_model::FragmentLine::of(input) {
            let text = line.text();
            let header = text.trim_end_matches([' ', '\t']);
            let structural = match header {
                "@UTF8" => Some(Header::Utf8),
                "@Begin" => Some(Header::Begin),
                "@End" => Some(Header::End),
                "@New Episode" => Some(Header::NewEpisode),
                "@Blank" => Some(Header::Blank),
                _ => None,
            };
            match (structural, header.len() == text.len()) {
                (Some(header), true) => return ParseOutcome::Parsed(header),
                (Some(_), false) => {
                    errors.report(ParseError::trailing_header_whitespace(
                        talkbank_model::Span::new(header.len(), text.len()),
                    ));
                    return ParseOutcome::Rejected;
                }
                (None, _) => {}
            }
        }

        // One position: its lowered header in the caller's (input-relative,
        // origin 0) coordinates, and every diagnostic it reported.
        let attempt = |prefix: &str, suffix: &str, header_index: usize| {
            let found = ErrorCollector::new();
            let outcome = reported(WrappedFragment::local(&[prefix], input, suffix), &found)
                .and_then(|fragment| {
                    self.lower_wrapped_header(
                        &fragment,
                        header_index,
                        HeaderCoverage::WholeLine,
                        &found,
                    )
                    .and_then(|header| reported(fragment.rebase(header), &found))
                });
            (outcome, found.into_vec())
        };
        let rank = |outcome: &ParseOutcome<Header>, found: &[ParseError]| {
            let errors = found.iter().filter(|error| error.is_error()).count();
            (
                matches!(outcome, ParseOutcome::Rejected),
                errors,
                found.len() - errors,
            )
        };

        let (pre_outcome, pre_found) = attempt(PRE_BEGIN_PREFIX, PRE_BEGIN_SUFFIX, 1);
        let pre_rank = rank(&pre_outcome, &pre_found);
        let (outcome, found) = if pre_rank == (false, 0, 0) {
            (pre_outcome, pre_found)
        } else {
            let (post_outcome, post_found) = attempt(
                POST_BEGIN_PREFIX,
                POST_BEGIN_SUFFIX,
                POST_BEGIN_HEADER_INDEX,
            );
            let post_rank = rank(&post_outcome, &post_found);
            let pre_lowered_clean = matches!(pre_rank, (false, 0, _));
            if post_rank < pre_rank || (post_rank == pre_rank && !pre_lowered_clean) {
                (post_outcome, post_found)
            } else {
                (pre_outcome, pre_found)
            }
        };
        if matches!(outcome, ParseOutcome::Rejected) && !found.iter().any(ParseError::is_error) {
            let _ = talkbank_model::RecoveryFinding::report_tool_failure(
                errors,
                talkbank_model::Span::new(0, input.len()),
                "a header fragment was refused with no error reported",
            );
        }
        errors.report_all(found);
        outcome
    }
}

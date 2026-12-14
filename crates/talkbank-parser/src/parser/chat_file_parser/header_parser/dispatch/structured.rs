//! Source-bound dispatch for headers with dedicated structured sub-parsers.
//!
//! Every entry retains its parse owner's node/source capability. One wrapper
//! forwards collected diagnostics and distinguishes producer failure from CHAT
//! recovery; callers cannot substitute an unrelated source string.

use crate::error::{ErrorCollector, ErrorSink};
use crate::generated_views::{
    AsRawNode, IdHeaderNode, LanguagesHeaderNode, MediaHeaderNode, ParticipantsHeaderNode,
    SourceBound, TypesHeaderNode,
};
use crate::model::Header;
use crate::parser::typed_cst::BoundKind;
use talkbank_model::ParseOutcome;

use crate::parser::tree_parsing::header::{
    parse_id_header, parse_languages_header, parse_media_header, parse_participants_header,
    parse_types_header,
};

/// Preserve diagnostics already collected before an internal producer failure.
///
/// `sub` hands back an outcome, which may decline to lower a header (an
/// ERROR where its content belongs, which the whole-tree backstop reports);
/// a sub-parser that always lowers one is mapped to that outcome at its call
/// site.
fn call_sub<'tree, 'source, N, F, E>(
    header: SourceBound<'tree, 'source, N>,
    errors: &impl ErrorSink,
    cursor: &mut tree_sitter::TreeCursor<'tree>,
    sub: F,
) -> ParseOutcome<Header>
where
    N: BoundKind<'tree>,
    F: FnOnce(
        SourceBound<'tree, 'source, N>,
        &ErrorCollector,
        &mut tree_sitter::TreeCursor<'tree>,
    ) -> Result<ParseOutcome<Header>, E>,
    E: Into<crate::CstFailure>,
{
    let header_errors = ErrorCollector::new();
    let node = header.raw_node();
    let result = sub(header, &header_errors, cursor);
    errors.report_all(header_errors.into_vec());
    match result {
        Ok(outcome) => outcome,
        Err(failure) => {
            crate::parser::typed_cst::report_cst_failure(node, failure, errors);
            ParseOutcome::Rejected
        }
    }
}

/// Lower this header without separating its node from its source.
pub(super) fn languages<'tree>(
    header: SourceBound<'tree, '_, LanguagesHeaderNode<'tree>>,
    errors: &impl ErrorSink,
    cursor: &mut tree_sitter::TreeCursor<'tree>,
) -> ParseOutcome<Header> {
    call_sub(header, errors, cursor, |header, errors, cursor| {
        parse_languages_header(header, errors, cursor).map(ParseOutcome::Parsed)
    })
}

/// Lower this header without separating its node from its source.
pub(super) fn participants<'tree>(
    header: SourceBound<'tree, '_, ParticipantsHeaderNode<'tree>>,
    errors: &impl ErrorSink,
    cursor: &mut tree_sitter::TreeCursor<'tree>,
) -> ParseOutcome<Header> {
    call_sub(header, errors, cursor, |header, errors, cursor| {
        parse_participants_header(header, errors, cursor).map(ParseOutcome::Parsed)
    })
}

/// Lower this header without separating its node from its source.
pub(super) fn id<'tree>(
    header: SourceBound<'tree, '_, IdHeaderNode<'tree>>,
    errors: &impl ErrorSink,
    cursor: &mut tree_sitter::TreeCursor<'tree>,
) -> ParseOutcome<Header> {
    call_sub(header, errors, cursor, |header, errors, cursor| {
        parse_id_header(header, errors, cursor).map(ParseOutcome::Parsed)
    })
}

/// Lower this header without separating its node from its source.
pub(super) fn media<'tree>(
    header: SourceBound<'tree, '_, MediaHeaderNode<'tree>>,
    errors: &impl ErrorSink,
    cursor: &mut tree_sitter::TreeCursor<'tree>,
) -> ParseOutcome<Header> {
    call_sub(header, errors, cursor, parse_media_header)
}

/// Lower this header without separating its node from its source.
pub(super) fn types<'tree>(
    header: SourceBound<'tree, '_, TypesHeaderNode<'tree>>,
    errors: &impl ErrorSink,
    cursor: &mut tree_sitter::TreeCursor<'tree>,
) -> ParseOutcome<Header> {
    call_sub(header, errors, cursor, parse_types_header)
}

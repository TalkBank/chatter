//! Parsing for `@Media` headers.
//!
//! CHAT reference anchors:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Media_Header>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Media_Linking>

use crate::generated_views::{
    MediaContentsNode, MediaFilenameNode, MediaHeaderNode, MediaStatusNode, MediaTypeNode,
    SourceBound,
};

use crate::error::ErrorSink;
use crate::node_types::MEDIA_CONTENTS;
use crate::parser::node_span::span_of;
use crate::parser::tree_parsing::parser_helpers::{
    Body, ContentSlot, HeaderSite, read_view_body, read_view_content, surface_view_displaced,
};
use crate::parser::typed_cst::CstFailure;
use talkbank_model::ParseOutcome;
use talkbank_model::model::{
    Header, MediaFilename, MediaHeader, MediaStatus, MediaType, PlainKind, StructuredKind,
};
use tree_sitter::TreeCursor;

/// The fix every `@Media` recovery suggests.
const MEDIA_FIX: &str = "Expected @Media:\tfilename, audio|video[, status]";

/// Lower a producer-bound media header without accepting a separate source.
/// Generated projections retain association through the body and optional
/// status group. Body ranges are admitted together; recovery states and
/// the validated filename constructor remain independent obligations.
pub fn parse_media_header<'tree>(
    typed: SourceBound<'tree, '_, MediaHeaderNode<'tree>>,
    errors: &impl ErrorSink,
    cursor: &mut TreeCursor<'tree>,
) -> Result<ParseOutcome<Header>, CstFailure> {
    let view = crate::generated_views::media_header::SourceView::of(typed, cursor)
        .map_err(crate::CstFailure::from)?;
    let site = HeaderSite::from_walk(view.walk());
    site.surface_displaced(errors);
    let words = ContentSlot {
        missing: "Missing @Media content",
        suggested_fix: Some(MEDIA_FIX),
    };
    let contents = match read_view_body::<MediaContentsNode>(
        &site,
        view.body().part2(),
        &words,
        errors,
        cursor,
    ) {
        Ok(Body::Empty(separator)) => {
            return Ok(ParseOutcome::Parsed(
                PlainKind::Structured(StructuredKind::Media).empty(separator),
            ));
        }
        Ok(Body::Written { body, .. }) => body.into_inner(),
        Err(failure) => return Ok(failure.into_outcome(&site, errors)),
    };

    let view = crate::generated_views::media_contents::SourceView::of(contents, cursor)
        .map_err(crate::CstFailure::from)?;
    let body = view.body();
    let filename_words = ContentSlot {
        missing: "Missing media filename in @Media header",
        suggested_fix: Some(MEDIA_FIX),
    };
    let filename = match read_view_content::<MediaFilenameNode>(
        &site,
        body.media_filename(),
        &filename_words,
        errors,
    ) {
        Ok(field) => field.text(),
        Err(failure) => return Ok(failure.into_outcome(&site, errors)),
    };

    let type_words = ContentSlot {
        missing: "Missing media type in @Media header",
        suggested_fix: Some(MEDIA_FIX),
    };
    let media_type =
        match read_view_content::<MediaTypeNode>(&site, body.media_type(), &type_words, errors) {
            Ok(field) => match MediaType::try_new(field.text()) {
                Ok(media_type) => media_type,
                Err(_) => {
                    return Ok(blank_field(
                        &site,
                        "Blank media type in @Media header",
                        errors,
                    ));
                }
            },
            Err(failure) => return Ok(failure.into_outcome(&site, errors)),
        };

    let status_words = ContentSlot {
        missing: "Missing media status in @Media header",
        suggested_fix: Some(MEDIA_FIX),
    };
    let status = match body.part5() {
        Some(group) => match read_view_content::<MediaStatusNode>(
            &site,
            group.media_status(),
            &status_words,
            errors,
        ) {
            Ok(field) => match MediaStatus::try_new(field.text()) {
                Ok(status) => Some(status),
                Err(_) => {
                    return Ok(blank_field(
                        &site,
                        "Blank media status in @Media header",
                        errors,
                    ));
                }
            },
            Err(failure) => return Ok(failure.into_outcome(&site, errors)),
        },
        None => None,
    };
    surface_view_displaced(view.walk(), MEDIA_CONTENTS, errors);

    // The grammar stops the filename at the comma, so a well-formed parse
    // always satisfies the invariant. Going through the checked constructor
    // anyway means a grammar change that broke that assumption surfaces as a
    // diagnostic here rather than as a header that serializes back wrong.
    let filename = match MediaFilename::parse(filename) {
        Ok(filename) => filename,
        Err(err) => {
            return Ok(ParseOutcome::Parsed(site.unknown(
                format!("Invalid @Media filename: {err}"),
                Some(MEDIA_FIX),
            )));
        }
    };

    let mut media_header = MediaHeader::new(filename, media_type);
    if let Some(s) = status {
        media_header = media_header.with_status(s);
    }
    Ok(ParseOutcome::Parsed(Header::Media(media_header)))
}

/// A `@Media` field that is present but blank (a trailing comma with nothing
/// after it, which the grammar holds as a zero-width field rather than a
/// recovery node): a malformed header, E316 and an unknown header, exactly
/// as the re2c field combinator refuses it. Never an unsupported value named
/// `""`.
fn blank_field(
    site: &HeaderSite<'_, '_, '_>,
    reason: &str,
    errors: &impl ErrorSink,
) -> ParseOutcome<Header> {
    errors.report(talkbank_model::ParseError::at_span(
        talkbank_model::ErrorCode::UnparsableContent,
        span_of(site.actual()),
        reason,
    ));
    ParseOutcome::Parsed(site.unknown(reason, Some(MEDIA_FIX)))
}

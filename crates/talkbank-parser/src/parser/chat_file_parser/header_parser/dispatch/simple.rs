//! Per-kind parsing for scalar/textual header forms.
//!
//! These headers are decoded from a single content field without invoking
//! multi-node structural parsers. Each is one [`TextKind`] and one call to
//! [`content_header`]: the parser maps the node to its kind and the model
//! does the rest. The one emptiness decision ([`read_body`]) makes the empty
//! state from the kind, and the kind's own constructor ([`TextKind::header`])
//! makes the header from content, so pairing one header's empty form with
//! another header's builder is not expressible. Entry points consume
//! `SourceBound` rather than independently supplied nodes and source.
//! Shared recovery remains in `content_header`; finite lack of a
//! malformed-slot witness is not a proof that recovery is impossible.
//!
//! CHAT reference anchors:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Date_Header>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Warning_Header>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Tape_Location_Header>

use crate::error::ErrorSink;
use crate::generated_views::{
    ActivitiesHeaderNode, AsRawNode, BckHeaderNode, DateContentsNode, DateHeaderNode, FreeTextNode,
    LocationHeaderNode, PageHeaderNode, PageNumberNode, RoomLayoutHeaderNode, SituationHeaderNode,
    SourceBound, SourceMember, THeaderNode, TapeLocationHeaderNode, TimeDurationContentsNode,
    TimeDurationHeaderNode, TimeStartHeaderNode, TranscriberHeaderNode, VideosHeaderNode,
    WarningHeaderNode,
};
use crate::model::{Header, PlainKind, StructuredKind, TextKind};
use crate::parser::tree_parsing::parser_helpers::{
    Body, ContentSlot, HeaderSite, read_view_body, unsupported_header_from_node,
};
use crate::parser::typed_cst::BoundKind;
use crate::parser::typed_cst::report_admission;
use talkbank_model::ParseOutcome;
use tree_sitter::Node;

/// One text header owns its layout, body selection and displaced children.
pub(crate) fn content_header<'tree, 'source, T>(
    site: &HeaderSite<'_, 'tree, 'source>,
    content: SourceMember<'tree, 'source>,
    words: &ContentSlot<'_>,
    errors: &impl ErrorSink,
    kind: TextKind,
    cursor: &mut tree_sitter::TreeCursor<'tree>,
) -> ParseOutcome<Header>
where
    T: BoundKind<'tree>,
{
    let header = match read_view_body::<T>(site, content, words, errors, cursor) {
        Ok(Body::Empty(separator)) => ParseOutcome::parsed(PlainKind::Text(kind).empty(separator)),
        Ok(Body::Written { text, .. }) => ParseOutcome::parsed(kind.header(text)),
        Err(failure) => failure.into_outcome(site, errors),
    };
    site.surface_displaced(errors);
    header
}

/// One text-kind header entry point: admit the envelope, then
/// [`content_header`] over its content slot (`child_2`) with the kind.
macro_rules! text_header {
    ($(#[$doc:meta])* $name:ident, $node:ident, $view:ident, $content:ident, $kind:expr, $missing:literal) => {
        $(#[$doc])*
        pub(super) fn $name<'tree>(
            typed: SourceBound<'tree, '_, $node<'tree>>,
            errors: &impl ErrorSink,
            cursor: &mut tree_sitter::TreeCursor<'tree>,
        ) -> ParseOutcome<Header> {
            let view = crate::generated_views::$view::SourceView::of(typed, cursor)
                .map_err(crate::CstFailure::from);
            let Ok(view) = report_admission(view, typed.raw_node(), errors) else {
                return ParseOutcome::Rejected;
            };
            let site = HeaderSite::from_walk(view.walk());
            content_header::<$content>(
                &site,
                view.body().part2(),
                &ContentSlot {
                    missing: $missing,
                    suggested_fix: None,
                },
                errors,
                $kind,
                cursor,
            )
        }
    };
}

text_header!(
    /// `@Date` -> `Header::Date`. `date_contents` is `choice(strict_date,
    /// generic_date)`; the text is kept and `ChatDate` classifies it, and the
    /// validator reports E518 for a malformed date.
    date,
    DateHeaderNode,
    date_header,
    DateContentsNode,
    TextKind::Date,
    "Missing @Date content"
);
text_header!(
    /// `@Situation` -> `Header::Situation`.
    situation,
    SituationHeaderNode,
    situation_header,
    FreeTextNode,
    TextKind::Situation,
    "Missing @Situation content"
);
text_header!(
    /// `@Tape Location` -> `Header::TapeLocation`.
    tape_location,
    TapeLocationHeaderNode,
    tape_location_header,
    FreeTextNode,
    TextKind::TapeLocation,
    "Missing @Tape Location content"
);
text_header!(
    /// `@Time Duration` -> `Header::TimeDuration`.
    time_duration,
    TimeDurationHeaderNode,
    time_duration_header,
    TimeDurationContentsNode,
    TextKind::TimeDuration,
    "Missing @Time Duration content"
);
text_header!(
    /// `@Time Start` -> `Header::TimeStart`.
    time_start,
    TimeStartHeaderNode,
    time_start_header,
    TimeDurationContentsNode,
    TextKind::TimeStart,
    "Missing @Time Start content"
);
text_header!(
    /// `@Location` -> `Header::Location`.
    location,
    LocationHeaderNode,
    location_header,
    FreeTextNode,
    TextKind::Location,
    "Missing @Location content"
);
text_header!(
    /// `@Room Layout` -> `Header::RoomLayout`.
    room_layout,
    RoomLayoutHeaderNode,
    room_layout_header,
    FreeTextNode,
    TextKind::RoomLayout,
    "Missing @Room Layout content"
);
text_header!(
    /// `@Transcriber` -> `Header::Transcriber`.
    transcriber,
    TranscriberHeaderNode,
    transcriber_header,
    FreeTextNode,
    TextKind::Transcriber,
    "Missing @Transcriber content"
);
text_header!(
    /// `@Warning` -> `Header::Warning`.
    warning,
    WarningHeaderNode,
    warning_header,
    FreeTextNode,
    TextKind::Warning,
    "Missing @Warning content"
);
text_header!(
    /// `@Activities` -> `Header::Activities`.
    activities,
    ActivitiesHeaderNode,
    activities_header,
    FreeTextNode,
    TextKind::Activities,
    "Missing @Activities content"
);
text_header!(
    /// `@Bck` -> `Header::Bck`.
    bck,
    BckHeaderNode,
    bck_header,
    FreeTextNode,
    TextKind::Bck,
    "Missing @Bck content"
);
text_header!(
    /// `@Videos` -> `Header::Videos`.
    videos,
    VideosHeaderNode,
    videos_header,
    FreeTextNode,
    TextKind::Videos,
    "Missing @Videos content"
);
text_header!(
    /// `@T` -> `Header::T`.
    t,
    THeaderNode,
    t_header,
    FreeTextNode,
    TextKind::T,
    "Missing @T content"
);

/// `@Page` -> `Header::Page`. Its content is a page number, admitted by
/// `PageNumber` when built; a malformed one is E316 and an unknown header.
pub(super) fn page<'tree>(
    typed: SourceBound<'tree, '_, PageHeaderNode<'tree>>,
    errors: &impl ErrorSink,
    cursor: &mut tree_sitter::TreeCursor<'tree>,
) -> ParseOutcome<Header> {
    let view = crate::generated_views::page_header::SourceView::of(typed, cursor)
        .map_err(crate::CstFailure::from);
    let Ok(view) = report_admission(view, typed.raw_node(), errors) else {
        return ParseOutcome::Rejected;
    };
    let site = HeaderSite::from_walk(view.walk());
    let words = ContentSlot {
        missing: "Missing @Page number",
        suggested_fix: None,
    };
    let header = match read_view_body::<PageNumberNode>(
        &site,
        view.body().part2(),
        &words,
        errors,
        cursor,
    ) {
        Ok(Body::Empty(separator)) => {
            ParseOutcome::parsed(PlainKind::Structured(StructuredKind::Page).empty(separator))
        }
        Ok(Body::Written { text, .. }) => match crate::model::PageNumber::new(text.as_str()) {
            Ok(page) => ParseOutcome::parsed(Header::Page { page }),
            Err(error) => ParseOutcome::parsed(site.refuse_content(&error.to_string(), errors)),
        },
        Err(failure) => failure.into_outcome(&site, errors),
    };
    site.surface_displaced(errors);
    header
}

/// An `unsupported_header` node: the grammar recognised a header the model
/// does not carry, so it is kept as `Header::Unknown` with its text.
pub(super) fn unsupported(
    header_actual: Node,
    input: &str,
    errors: &impl ErrorSink,
) -> ParseOutcome<Header> {
    match unsupported_header_from_node(header_actual, input) {
        Ok(header) => ParseOutcome::parsed(header),
        Err(error) => {
            crate::parser::typed_cst::report_cst_failure(header_actual, error, errors);
            ParseOutcome::Rejected
        }
    }
}

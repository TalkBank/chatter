//! Header dispatch through the generated source-bound supertype extractor.
//!
//! LEVEL 1 (which-header-kind dispatch): the concrete header subtype CST node is
//! classified by `SourceSlice::extract_header` into an associated
//! `HeaderChoice`, then routed to its per-kind logic by `dispatch_header_choice`,
//! which matches all 34 `HeaderChoice` variants exhaustively (no `_` catch-all
//! that could silently drop a header). This replaces the pre-migration 5-step
//! `node.kind()` string pipeline (`resolve_header_node` + `parse_core_header` +
//! the four `parse_*_header(header_kind, ...)` sub-dispatchers + the
//! `ends_with("_header")` fall-through), and, as of the Task B2 migration, the
//! OLD `TypedTraversal.classify_header` trait-receiver call.
//!
//! LEVEL 2 (the per-header internal parsing inside each per-kind function) is
//! migrated alongside this dispatcher, in the sibling `simple`/`special`/`gem`
//! sub-modules and in `tree_parsing/header/`.
//!
//! CHAT reference anchors:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Headers>

mod gem;
mod simple;
mod special;
mod structured;

pub(super) use simple::content_header;

use crate::error::{DiagnosticLocation, ErrorCode, ErrorSink, ParseError};
use crate::generated_views::{
    AsRawNode, HeaderChoice, SourceBound, SourceSlice, ThumbnailHeaderNode,
};
use crate::model::Header;
use crate::parser::node_span::span_of;
use talkbank_model::ParseOutcome;

/// Refine the line's selected source directly to a concrete header kind.
/// Header is a grammar supertype, so it has no native body of its own to walk.
pub fn parse_header_node<'tree>(
    header_node: SourceSlice<'tree, '_>,
    errors: &impl ErrorSink,
    cursor: &mut tree_sitter::TreeCursor<'tree>,
) -> ParseOutcome<Header> {
    let Some(choice) = header_node.typed::<HeaderChoice>() else {
        return ParseOutcome::rejected();
    };
    dispatch_header_choice(choice, errors, cursor)
}

/// Route a classified header to its per-kind LEVEL-1 logic.
///
/// Exhaustive over all 34 `HeaderChoice` variants. The variant set is partitioned
/// into: 2 marker-only (inline), 6 structured, 8 special, 3 GEM, 14 simple
/// scalar (each delegating to a per-kind function in the topical sub-module), and
/// 1 `thumbnail_header` gap (the only `header` subtype with no model variant,
/// handled by `thumbnail`). There is deliberately NO `_` catch-all: a future
/// grammar change that adds a `header` subtype must add an arm here, which fails
/// to compile until handled, so no header can be silently dropped.
///
/// Each generated choice variant carries the source range already admitted
/// by the line placement.
fn dispatch_header_choice<'tree>(
    choice: HeaderChoice<'tree, crate::generated_views::Bound<'_>>,
    errors: &impl ErrorSink,
    cursor: &mut tree_sitter::TreeCursor<'tree>,
) -> ParseOutcome<Header> {
    match choice {
        // Marker-only headers (no node content used).
        HeaderChoice::NewEpisodeHeader(_) => ParseOutcome::parsed(Header::NewEpisode),
        HeaderChoice::BlankHeader(_) => ParseOutcome::parsed(Header::Blank),

        // Structured headers (dedicated sub-parsers in tree_parsing/header/).
        HeaderChoice::LanguagesHeader(n) => structured::languages(n, errors, cursor),
        HeaderChoice::ParticipantsHeader(n) => structured::participants(n, errors, cursor),
        HeaderChoice::IdHeader(n) => structured::id(n, errors, cursor),
        HeaderChoice::MediaHeader(n) => structured::media(n, errors, cursor),
        HeaderChoice::TypesHeader(n) => structured::types(n, errors, cursor),

        // Special (mixed-shape) headers.
        HeaderChoice::CommentHeader(n) => special::comment(n, errors, cursor),
        HeaderChoice::NumberHeader(n) => special::number(n, errors, cursor),
        HeaderChoice::RecordingQualityHeader(n) => special::recording_quality(n, errors, cursor),
        HeaderChoice::TranscriptionHeader(n) => special::transcription(n, errors, cursor),
        HeaderChoice::BirthOfHeader(n) => special::birth_of(n, errors, cursor),
        HeaderChoice::BirthplaceOfHeader(n) => special::birthplace_of(n, errors, cursor),
        HeaderChoice::L1OfHeader(n) => special::l1_of(n, errors, cursor),
        HeaderChoice::OptionsHeader(n) => special::options(n, errors, cursor),

        // GEM headers.
        HeaderChoice::BgHeader(n) => gem::bg(n, errors, cursor),
        HeaderChoice::EgHeader(n) => gem::eg(n, errors, cursor),
        HeaderChoice::GHeader(n) => gem::g(n, errors, cursor),

        // Simple scalar headers.
        HeaderChoice::DateHeader(n) => simple::date(n, errors, cursor),
        HeaderChoice::SituationHeader(n) => simple::situation(n, errors, cursor),
        HeaderChoice::TapeLocationHeader(n) => simple::tape_location(n, errors, cursor),
        HeaderChoice::TimeDurationHeader(n) => simple::time_duration(n, errors, cursor),
        HeaderChoice::TimeStartHeader(n) => simple::time_start(n, errors, cursor),
        HeaderChoice::LocationHeader(n) => simple::location(n, errors, cursor),
        HeaderChoice::RoomLayoutHeader(n) => simple::room_layout(n, errors, cursor),
        HeaderChoice::TranscriberHeader(n) => simple::transcriber(n, errors, cursor),
        HeaderChoice::WarningHeader(n) => simple::warning(n, errors, cursor),
        HeaderChoice::ActivitiesHeader(n) => simple::activities(n, errors, cursor),
        HeaderChoice::BckHeader(n) => simple::bck(n, errors, cursor),
        HeaderChoice::PageHeader(n) => simple::page(n, errors, cursor),
        HeaderChoice::VideosHeader(n) => simple::videos(n, errors, cursor),
        HeaderChoice::THeader(n) => simple::t(n, errors, cursor),
        HeaderChoice::UnsupportedHeader(n) => simple::unsupported(n.raw_node(), n.source(), errors),

        // Grammar recognition does not imply supported model semantics.
        HeaderChoice::ThumbnailHeader(n) => thumbnail(n, errors),
    }
}

/// Report the `UnknownHeader` diagnostic for a `@Thumbnail` header and reject.
///
/// The grammar recognizes this declaration, but no supported model variant
/// exists. Keep its diagnostic bound to the admitted node's own source.
fn thumbnail<'tree>(
    typed: SourceBound<'tree, '_, ThumbnailHeaderNode<'tree>>,
    errors: &impl ErrorSink,
) -> ParseOutcome<Header> {
    let node = typed.raw_node();
    errors.report(ParseError::new(
        ErrorCode::UnknownHeader,
        DiagnosticLocation::new(span_of(node)),
        "Unsupported @Thumbnail header",
    ));
    ParseOutcome::rejected()
}

//! Per-kind parsing for option-driven and mixed-shape headers.
//!
//! Each function here is the LEVEL-2 entry for one `HeaderChoice` special
//! variant, reading the generated typed slots (`extract_<kind>(node).child_N`).
//!
//! The special family is more varied than the simple scalars:
//!
//! - `@Number` / `@Recording Quality` / `@Transcription`: one option content
//!   child (`child_2`), so each is one call to [`content_header`] with its
//!   own words and its `TextKind`, exactly like the simple family.
//! - `@Birth of` / `@Birthplace of` / `@L1 of`: TWO content children, a
//!   `speaker` at `child_2` and the value at `child_4` (both model an optional
//!   `header_gap` at `child_1`, whose absence is E777). Read speaker first; a failed speaker returns
//!   its recovery before reading the value. [`participant_header`] owns the
//!   two slots and builds through the `QualifiedKind` for all three.
//! - `@Comment`: the `text_with_bullets_and_pics` content child (`child_2`) fed
//!   to `parse_bullet_content`. An ERROR where the body belongs reports no
//!   diagnostic of its own (the whole-tree backstop does) and keeps the line
//!   as an unknown header with its text.
//! - `@Options`: the `options_contents` content child (`child_2`), read by the
//!   model's one option-list reader (`ChatOptionFlags::parse`). A list with an
//!   empty position is recovery, never an unsupported flag named `""`.
//!
//! Every content child is optional in the grammar: an omitted or blank one is
//! `Header::EmptyContent`, decided once by `read_body`.
//!
//! The three single-value option headers and three participant/value headers
//! retain producer-bound source identity through their payload projections.
//! Comment retains association through body admission, then uses the existing
//! bullet-text leaf adapter. Ordinary eligible envelopes consume compiled
//! per-rule admission; nested malformed-slot recovery stays broad.
//!
//! CHAT reference anchors:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Options_Header>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Number_Header>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Transcription_Header>

use crate::error::ErrorSink;
use crate::generated_views::{
    AsRawNode, BirthOfHeaderNode, BirthplaceOfHeaderNode, CommentHeaderNode, DateContentsNode,
    FreeTextNode, L1OfHeaderNode, LanguageCodeNode, NumberHeaderNode, NumberOptionNode,
    OptionsContentsNode, OptionsHeaderNode, RecordingQualityHeaderNode, RecordingQualityOptionNode,
    SourceBound, SourceMember, SpeakerNode, TextWithBulletsAndPicsNode, TranscriptionHeaderNode,
    TranscriptionOptionNode,
};
use crate::model::{
    self, ChatOptionFlags, Header, ParticipantGap, PlainKind, QualifiedKind, StructuredKind,
    TextKind,
};
use crate::parser::node_span::span_of;
use crate::parser::tree_parsing::bullet_content::parse_bullet_content;
use crate::parser::tree_parsing::parser_helpers::{
    Body, ContentReadError, ContentSlot, HeaderSite, read_view_body, read_view_content,
};
use crate::parser::typed_cst::BoundKind;
use talkbank_model::ParseOutcome;

use super::simple::content_header;
use crate::parser::typed_cst::report_admission;
use tree_sitter::TreeCursor;

/// Why an `@Comment` whose nonblank body lowered to blank content is refused.
const COMMENT_LOST_CONTENT: &str = "@Comment content lowered to nothing";

/// `@Comment` -> `Header::Comment`. All bullet content that writes something
/// is accepted.
pub(super) fn comment<'tree>(
    typed: SourceBound<'tree, '_, CommentHeaderNode<'tree>>,
    errors: &impl ErrorSink,
    cursor: &mut tree_sitter::TreeCursor<'tree>,
) -> ParseOutcome<Header> {
    // The ordinary envelope proves this composite bullet body present.
    // Nested bullet recovery and source-read failures remain independent.
    let view = crate::generated_views::comment_header::SourceView::of(typed, cursor)
        .map_err(crate::CstFailure::from);
    let Ok(view) = report_admission(view, typed.raw_node(), errors) else {
        return ParseOutcome::Rejected;
    };
    let site = HeaderSite::from_walk(view.walk());
    // The body is optional in the grammar; an omitted or blank one is the
    // one empty-content state, refused by validation (E553). An ERROR where
    // the body belongs is unparsable text, the whole-tree backstop's to
    // report, and the line is kept as an unknown header with its text.
    let words = ContentSlot {
        missing: "Missing @Comment content",
        suggested_fix: None,
    };
    let header = match read_view_body::<TextWithBulletsAndPicsNode>(
        &site,
        view.body().part2(),
        &words,
        errors,
        cursor,
    ) {
        Ok(Body::Empty(separator)) => {
            PlainKind::Structured(StructuredKind::Comment).empty(separator)
        }
        // Bullet-text lowering is still a transitional leaf adapter; its
        // node and source come from this single admitted body.
        Ok(Body::Written { body, .. }) => {
            let body = body.into_inner();
            match parse_bullet_content(body.into(), errors, cursor) {
                Ok(ParseOutcome::Parsed(content)) => {
                    match model::CommentContent::try_from_bullets(content) {
                        Ok(content) => Header::Comment { content },
                        // The body's text is nonblank, so lowering it to content that
                        // writes nothing lost what the author wrote: malformed
                        // content (E316) kept as an unknown header, exactly as re2c
                        // refuses the same line, never a blank comment.
                        Err(model::BlankContent) => {
                            site.refuse_content(COMMENT_LOST_CONTENT, errors)
                        }
                    }
                }
                Ok(ParseOutcome::Rejected) => return ParseOutcome::Rejected,
                Err(fault) => {
                    crate::parser::typed_cst::report_cst_failure(body.raw_node(), fault, errors);
                    return ParseOutcome::Rejected;
                }
            }
        }
        Err(failure) => return failure.into_outcome(&site, errors),
    };
    site.surface_displaced(errors);
    ParseOutcome::parsed(header)
}

/// `@Number` -> `Header::Number`. All values accepted; validator flags unsupported.
pub(super) fn number<'tree>(
    typed: SourceBound<'tree, '_, NumberHeaderNode<'tree>>,
    errors: &impl ErrorSink,
    cursor: &mut tree_sitter::TreeCursor<'tree>,
) -> ParseOutcome<Header> {
    let view = crate::generated_views::number_header::SourceView::of(typed, cursor)
        .map_err(crate::CstFailure::from);
    let Ok(view) = report_admission(view, typed.raw_node(), errors) else {
        return ParseOutcome::Rejected;
    };
    let site = HeaderSite::from_walk(view.walk());
    content_header::<NumberOptionNode>(
        &site,
        view.body().part2(),
        &ContentSlot {
            missing: "Missing @Number option",
            suggested_fix: Some("Use @Number:\t1|2|3|4|5|more|audience"),
        },
        errors,
        TextKind::Number,
        cursor,
    )
}

/// `@Recording Quality` -> `Header::RecordingQuality`. All values accepted;
/// validator flags unsupported.
pub(super) fn recording_quality<'tree>(
    typed: SourceBound<'tree, '_, RecordingQualityHeaderNode<'tree>>,
    errors: &impl ErrorSink,
    cursor: &mut tree_sitter::TreeCursor<'tree>,
) -> ParseOutcome<Header> {
    let view = crate::generated_views::recording_quality_header::SourceView::of(typed, cursor)
        .map_err(crate::CstFailure::from);
    let Ok(view) = report_admission(view, typed.raw_node(), errors) else {
        return ParseOutcome::Rejected;
    };
    let site = HeaderSite::from_walk(view.walk());
    content_header::<RecordingQualityOptionNode>(
        &site,
        view.body().part2(),
        &ContentSlot {
            missing: "Missing @Recording Quality option",
            suggested_fix: Some("Use @Recording Quality:\t1|2|3|4|5"),
        },
        errors,
        TextKind::RecordingQuality,
        cursor,
    )
}

/// `@Transcription` -> `Header::Transcription`. All values accepted; validator
/// flags unsupported.
pub(super) fn transcription<'tree>(
    typed: SourceBound<'tree, '_, TranscriptionHeaderNode<'tree>>,
    errors: &impl ErrorSink,
    cursor: &mut tree_sitter::TreeCursor<'tree>,
) -> ParseOutcome<Header> {
    let view = crate::generated_views::transcription_header::SourceView::of(typed, cursor)
        .map_err(crate::CstFailure::from);
    let Ok(view) = report_admission(view, typed.raw_node(), errors) else {
        return ParseOutcome::Rejected;
    };
    let site = HeaderSite::from_walk(view.walk());
    content_header::<TranscriptionOptionNode>(
        &site,
        view.body().part2(),
        &ContentSlot {
            missing: "Missing @Transcription option",
            suggested_fix: Some("Use a valid @Transcription option value"),
        },
        errors,
        TextKind::Transcription,
        cursor,
    )
}

/// Read the source-bound speaker before the optional value. Admission keeps
/// each header's missing-speaker policy separate from its value policy.
fn participant_header<'tree, 'source, 'w, V>(
    site: &HeaderSite<'_, 'tree, 'source>,
    participant: ParticipantSlots<'tree, 'source, 'w>,
    value: SourceMember<'tree, 'source>,
    value_words: &'w ContentSlot<'w>,
    errors: &impl ErrorSink,
    kind: QualifiedKind,
    cursor: &mut TreeCursor<'tree>,
) -> Result<Header, ContentReadError<'source, 'w>>
where
    V: BoundKind<'tree>,
{
    let speaker =
        read_view_content::<SpeakerNode>(site, participant.speaker, participant.words, errors)?;
    let gap = match participant.gap {
        SourceMember::Absent => ParticipantGap::Missing(span_of(speaker.raw_node())),
        SourceMember::Present(_) | SourceMember::Missing(_) => ParticipantGap::Written,
    };
    let participant = model::SpeakerCode::new(speaker.text());
    Ok(
        match read_view_body::<V>(site, value, value_words, errors, cursor)? {
            Body::Empty(separator) => kind.empty(participant, gap, separator, errors),
            Body::Written { text, .. } => kind.header(participant, gap, text, errors),
        },
    )
}

struct ParticipantSlots<'tree, 'source, 'w> {
    gap: SourceMember<'tree, 'source>,
    speaker: SourceMember<'tree, 'source>,
    words: &'w ContentSlot<'w>,
}

/// `@Birth of` -> `Header::Birth`.
pub(super) fn birth_of<'tree>(
    typed: SourceBound<'tree, '_, BirthOfHeaderNode<'tree>>,
    errors: &impl ErrorSink,
    cursor: &mut tree_sitter::TreeCursor<'tree>,
) -> ParseOutcome<Header> {
    let view = crate::generated_views::birth_of_header::SourceView::of(typed, cursor)
        .map_err(crate::CstFailure::from);
    let Ok(view) = report_admission(view, typed.raw_node(), errors) else {
        return ParseOutcome::Rejected;
    };
    let site = HeaderSite::from_walk(view.walk());
    let children = view.body();
    let header = match participant_header::<DateContentsNode>(
        &site,
        ParticipantSlots {
            gap: children.part1(),
            speaker: children.speaker(),
            words: &ContentSlot {
                missing: "Missing participant code in @Birth of header",
                suggested_fix: None,
            },
        },
        children.part4(),
        &ContentSlot {
            missing: "Missing date value in @Birth of header",
            suggested_fix: None,
        },
        errors,
        QualifiedKind::Birth,
        cursor,
    ) {
        Ok(header) => ParseOutcome::parsed(header),
        Err(failure) => failure.into_outcome(&site, errors),
    };
    site.surface_displaced(errors);
    header
}

/// `@Birthplace of` -> `Header::Birthplace`.
pub(super) fn birthplace_of<'tree>(
    typed: SourceBound<'tree, '_, BirthplaceOfHeaderNode<'tree>>,
    errors: &impl ErrorSink,
    cursor: &mut tree_sitter::TreeCursor<'tree>,
) -> ParseOutcome<Header> {
    let view = crate::generated_views::birthplace_of_header::SourceView::of(typed, cursor)
        .map_err(crate::CstFailure::from);
    let Ok(view) = report_admission(view, typed.raw_node(), errors) else {
        return ParseOutcome::Rejected;
    };
    let site = HeaderSite::from_walk(view.walk());
    let children = view.body();
    let header = match participant_header::<FreeTextNode>(
        &site,
        ParticipantSlots {
            gap: children.part1(),
            speaker: children.speaker(),
            words: &ContentSlot {
                missing: "Missing participant code in @Birthplace of header",
                suggested_fix: None,
            },
        },
        children.part4(),
        &ContentSlot {
            missing: "Missing place value in @Birthplace of header",
            suggested_fix: None,
        },
        errors,
        QualifiedKind::Birthplace,
        cursor,
    ) {
        Ok(header) => ParseOutcome::parsed(header),
        Err(failure) => failure.into_outcome(&site, errors),
    };
    site.surface_displaced(errors);
    header
}

/// `@L1 of` -> `Header::L1Of`. The value is an ISO 639-3 code (typed model
/// migration, 2026-07-16); its shape and registry membership are validation's.
pub(super) fn l1_of<'tree>(
    typed: SourceBound<'tree, '_, L1OfHeaderNode<'tree>>,
    errors: &impl ErrorSink,
    cursor: &mut tree_sitter::TreeCursor<'tree>,
) -> ParseOutcome<Header> {
    let view = crate::generated_views::l1_of_header::SourceView::of(typed, cursor)
        .map_err(crate::CstFailure::from);
    let Ok(view) = report_admission(view, typed.raw_node(), errors) else {
        return ParseOutcome::Rejected;
    };
    let site = HeaderSite::from_walk(view.walk());
    let children = view.body();
    let header = match participant_header::<LanguageCodeNode>(
        &site,
        ParticipantSlots {
            gap: children.part1(),
            speaker: children.speaker(),
            words: &ContentSlot {
                missing: "Missing participant code in @L1 of header",
                suggested_fix: None,
            },
        },
        children.part4(),
        &ContentSlot {
            missing: "Missing language value in @L1 of header",
            suggested_fix: None,
        },
        errors,
        QualifiedKind::L1Of,
        cursor,
    ) {
        Ok(header) => ParseOutcome::parsed(header),
        Err(failure) => failure.into_outcome(&site, errors),
    };
    site.surface_displaced(errors);
    header
}

/// `@Options` -> `Header::Options`, read by the model's one option-list
/// reader. A list with an empty position (`CA,,NoAlign`, a trailing comma, a
/// recovered option name) is recovery: E316 when the tree holds no recovery
/// node of its own (the whole-tree backstop reports one that does), and an
/// unknown header either way. (A body with an ERROR in or beside it never
/// reaches the reader; `read_body` refuses it. A MISSING option name, which
/// drops no text, does.)
pub(super) fn options<'tree>(
    typed: SourceBound<'tree, '_, OptionsHeaderNode<'tree>>,
    errors: &impl ErrorSink,
    cursor: &mut tree_sitter::TreeCursor<'tree>,
) -> ParseOutcome<Header> {
    let view = crate::generated_views::options_header::SourceView::of(typed, cursor)
        .map_err(crate::CstFailure::from);
    let Ok(view) = report_admission(view, typed.raw_node(), errors) else {
        return ParseOutcome::Rejected;
    };
    let site = HeaderSite::from_walk(view.walk());
    site.surface_displaced(errors);
    let words = ContentSlot {
        missing: "Missing @Options content",
        suggested_fix: None,
    };
    match read_view_body::<OptionsContentsNode>(&site, view.body().part2(), &words, errors, cursor)
    {
        Ok(Body::Empty(separator)) => {
            ParseOutcome::parsed(PlainKind::Structured(StructuredKind::Options).empty(separator))
        }
        Ok(Body::Written { body, text }) => match ChatOptionFlags::parse(text) {
            Ok(options) => ParseOutcome::parsed(Header::Options { options }),
            Err(malformed) => {
                let reason = malformed.to_string();
                if !body.into_inner().raw_node().has_error() {
                    errors.report(talkbank_model::ParseError::at_span(
                        talkbank_model::ErrorCode::UnparsableContent,
                        crate::parser::node_span::span_of(site.actual()),
                        reason.clone(),
                    ));
                }
                ParseOutcome::parsed(site.unknown(reason, None))
            }
        },
        Err(failure) => failure.into_outcome(&site, errors),
    }
}

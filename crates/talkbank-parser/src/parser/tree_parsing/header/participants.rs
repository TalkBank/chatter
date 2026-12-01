//! Lower the placed participant entries from their source-bound list.

use crate::generated_views::{
    AsRawNode, ParticipantNode, ParticipantWordNode, ParticipantsHeaderNode, Placement,
    SourceBound, SourceMember, SpeakerNode,
};
use crate::node_types::{PARTICIPANT, PARTICIPANTS_CONTENTS, PARTICIPANTS_HEADER};
use tree_sitter::Node;

use crate::error::{DiagnosticLocation, ErrorCode, ErrorContext, ErrorSink, ParseError};
use crate::parser::node_span::span_of;
use crate::parser::tree_parsing::parser_helpers::{check_not_missing, surface_view_displaced};
use crate::parser::typed_cst::{CstFailure, required_view_member};
use talkbank_model::model::{Header, ParticipantEntry, SpeakerCode};
use talkbank_model::{ParseOutcome, ParticipantListGap};

/// Parse a `@Participants` header into [`Header::Participants`].
///
/// An observed speaker without a role remains an explicit shared recovery
/// entry. Missing speaker codes still reject: a missing CST token cannot
/// supply a declaration identity.
pub fn parse_participants_header<'tree>(
    typed: SourceBound<'tree, '_, ParticipantsHeaderNode<'tree>>,
    errors: &impl ErrorSink,
) -> Result<Header, crate::parser::typed_cst::CstFailure> {
    // A recovered CST may expose a truncated code or promote a role to a code.
    if !typed.raw_node().has_error() {
        return parse_participants_payload(typed, errors);
    }

    // A missing role may already be explained by syntax damage. Collect
    // those findings only on this path so the ordinary header streams its
    // findings and retains no second copy of its source.
    let findings = talkbank_model::ErrorCollector::new();
    let result = parse_participants_payload(typed, &findings);
    for finding in findings.into_vec() {
        if finding.code != ErrorCode::EmptyParticipantRole {
            errors.report(finding);
        }
    }
    let result = result?;
    let empty_body = typed
        .text()
        .strip_prefix("@Participants:\t")
        .is_some_and(|body| body.trim().is_empty());
    if empty_body {
        Ok(result)
    } else {
        Ok(Header::UnparsedParticipants(
            talkbank_model::model::UnparsedParticipantHeader::new(
                span_of(typed.raw_node()),
                typed.text(),
            ),
        ))
    }
}

fn parse_participants_payload<'tree>(
    typed: SourceBound<'tree, '_, ParticipantsHeaderNode<'tree>>,
    errors: &impl ErrorSink,
) -> Result<Header, CstFailure> {
    let source = typed.source();
    super::report_header_structural_errors(typed.raw_node(), PARTICIPANTS_HEADER, source, errors);
    let header = crate::generated_views::participants_header::SourceView::of(typed)
        .map_err(crate::CstFailure::from)?;
    surface_view_displaced(header.walk(), PARTICIPANTS_HEADER, errors);
    let contents = crate::parser::typed_cst::required_present_member::<
        crate::generated_views::ParticipantsContentsNode,
    >(
        header.body().participants_contents(),
        PARTICIPANTS_HEADER,
        PARTICIPANTS_CONTENTS,
    )?;
    let view = crate::generated_views::participants_contents::SourceView::of(contents)?;

    let mut entries = Vec::new();
    let body = view.body();
    for member in std::iter::once(body.participant())
        .chain(body.part1().iter().map(|group| group.participant()))
    {
        match member {
            SourceMember::Present(_) => {
                let participant = required_view_member::<ParticipantNode>(
                    member,
                    PARTICIPANTS_CONTENTS,
                    "participant",
                )?;
                entries.extend(parse_participant_entry(participant, errors)?.into_option());
            }
            SourceMember::Missing(child) => {
                check_not_missing(child.raw_node(), source, errors, PARTICIPANTS_CONTENTS);
            }
            SourceMember::Absent => {}
        }
    }
    for &(child, placement) in view.walk().children() {
        if let Placement::Listed(_) = placement {
            errors.report(
                ParticipantListGap::CommaBetweenEntries.diagnostic(span_of(child.raw_node())),
            );
        }
    }
    Ok(Header::Participants {
        entries: entries.into(),
    })
}

fn report_entry_shape(node: Node<'_>, source: &str, errors: &impl ErrorSink) {
    errors.report(ParseError::new(
        ErrorCode::UnparsableContent,
        DiagnosticLocation::new(span_of(node)),
        ErrorContext::new(source, span_of(node), PARTICIPANT),
        format!("Unparsable content in participant entry: {}", node.kind()),
    ));
}

/// Assign the last observed word as the role only after admitting the speaker.
fn parse_participant_entry<'tree>(
    typed: SourceBound<'tree, '_, ParticipantNode<'tree>>,
    errors: &impl ErrorSink,
) -> Result<ParseOutcome<ParticipantEntry>, CstFailure> {
    let node = typed.raw_node();
    let source = typed.source();
    let view = crate::generated_views::participant::SourceView::of(typed)
        .map_err(crate::CstFailure::from)?;
    surface_view_displaced(view.walk(), PARTICIPANT, errors);
    let body = view.body();
    if let SourceMember::Missing(code) = body.code() {
        check_not_missing(code.raw_node(), source, errors, PARTICIPANT);
        return Ok(ParseOutcome::rejected());
    }
    let speaker = required_view_member::<SpeakerNode>(body.code(), PARTICIPANT, "code")?;
    let speaker_code = speaker.text();
    let mut words = smallvec::SmallVec::<[&str; 2]>::new();
    for group in body.part1().iter() {
        match group.participant_word() {
            member @ SourceMember::Present(_) => {
                let word = required_view_member::<ParticipantWordNode>(
                    member,
                    PARTICIPANT,
                    "participant_word",
                )?;
                words.push(word.text());
            }
            SourceMember::Missing(word) => {
                check_not_missing(word.raw_node(), source, errors, PARTICIPANT);
            }
            SourceMember::Absent => {}
        }
    }
    // Each token the grammar's `participant_word` matched is one word by the
    // same rule `ParticipantWord::new` admits, so refusal means the grammar
    // and the model disagree: the entry is rejected, not repaired.
    let Ok(words) = talkbank_model::model::ParticipantWords::try_assign(
        words
            .into_iter()
            .map(talkbank_model::model::ParticipantWord::new),
    ) else {
        report_entry_shape(node, source, errors);
        return Ok(ParseOutcome::rejected());
    };
    // Extra words are modeled as observed and reported by validation
    // (E554); only a missing role is a parse-time finding here.
    if let talkbank_model::model::ParticipantWords::MissingRole = words {
        errors.report(ParseError::new(
            ErrorCode::EmptyParticipantRole,
            DiagnosticLocation::new(span_of(node)),
            ErrorContext::new(source, span_of(node), PARTICIPANT),
            "Participant role cannot be empty",
        ));
    }
    Ok(ParseOutcome::parsed(ParticipantEntry::from_words(
        SpeakerCode::new(speaker_code),
        words,
    )))
}

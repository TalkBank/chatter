//! Parsing for the three required fields of a written `@Types` body.
//!
//! CHAT reference anchors:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Types_Header>

use crate::CstFailure;
use crate::error::{DiagnosticLocation, ErrorCode, ErrorContext, ErrorSink, ParseError};
use crate::generated_views::{
    AsRawNode, Placement, SourceBound, SourceMember, TypesHeaderNode, Verdict,
};
use crate::node_types::TYPES_HEADER;
use crate::parser::node_span::span_of;
use crate::parser::tree_parsing::parser_helpers::{
    HeaderSite, error_checking::surface_displaced_node, read_empty_body,
};
use crate::parser::typed_cst::GeneratedPosition;
use talkbank_model::ParseOutcome;
use talkbank_model::model::{
    ActivityType, DesignType, GroupType, Header, InvalidTypesField, PlainKind, StructuredKind,
    TypesHeader,
};

const SUGGESTION: &str = "Expected @Types:\tdesign, activity, group";

/// The optional body is the design, activity and group together. An empty
/// header with its written separator is lowered as empty content for validation.
/// The header's admission still refuses partial text before any field lowers.
pub fn parse_types_header<'tree>(
    typed: SourceBound<'tree, '_, TypesHeaderNode<'tree>>,
    errors: &impl ErrorSink,
) -> Result<ParseOutcome<Header>, CstFailure> {
    let view = crate::generated_views::types_header::SourceView::of(typed)
        .map_err(crate::CstFailure::from)?;
    let site = HeaderSite::from_walk(view.walk());
    let walk = view.walk();
    for &(node, placement) in walk.children() {
        if let Placement::Listed(_) = placement {
            surface_displaced_node(node.language_node(), node.source(), TYPES_HEADER, errors);
        }
    }
    if walk.verdict() == Verdict::Disagrees {
        return Err(CstFailure::DeterministicRuleMismatch { rule: TYPES_HEADER });
    }

    let Some(group) = view.body().part2() else {
        return Ok(match read_empty_body(&site) {
            Ok(separator) => {
                ParseOutcome::Parsed(PlainKind::Structured(StructuredKind::Types).empty(separator))
            }
            Err(failure) => failure.into_outcome(&site, errors),
        });
    };
    let group = match site.complete_body(group) {
        Ok(complete) => complete.into_inner(),
        Err(failure) => return Ok(failure.into_outcome(&site, errors)),
    };

    let Some(design) = read_field(
        group.types_design(),
        &site,
        "types_design",
        DesignType::from_text,
        errors,
    )?
    else {
        return Ok(ParseOutcome::Parsed(site.unknown(
            "Invalid or missing design field in @Types header",
            Some(SUGGESTION),
        )));
    };
    let Some(activity) = read_field(
        group.types_activity(),
        &site,
        "types_activity",
        ActivityType::from_text,
        errors,
    )?
    else {
        return Ok(ParseOutcome::Parsed(site.unknown(
            "Invalid or missing activity field in @Types header",
            Some(SUGGESTION),
        )));
    };
    let Some(group) = read_field(
        group.types_group(),
        &site,
        "types_group",
        GroupType::from_text,
        errors,
    )?
    else {
        return Ok(ParseOutcome::Parsed(site.unknown(
            "Invalid or missing group field in @Types header",
            Some(SUGGESTION),
        )));
    };
    Ok(ParseOutcome::Parsed(Header::Types(TypesHeader::new(
        design, activity, group,
    ))))
}

fn read_field<T>(
    member: SourceMember<'_, '_>,
    site: &HeaderSite<'_, '_, '_>,
    position: &'static str,
    admit: impl FnOnce(&str) -> Result<T, InvalidTypesField>,
    errors: &impl ErrorSink,
) -> Result<Option<T>, CstFailure> {
    let node = match member {
        SourceMember::Present(node) => node,
        SourceMember::Missing(node) => {
            errors.report(ParseError::at_span(
                ErrorCode::TreeParsingError,
                span_of(node.raw_node()),
                format!("Missing {position} in @Types header"),
            ));
            return Ok(None);
        }
        SourceMember::Absent => {
            return Err(CstFailure::AbsentRequiredPosition {
                rule: TYPES_HEADER,
                position: GeneratedPosition::new(position),
            });
        }
    };
    let text = node.text();
    match admit(text) {
        Ok(value) => Ok(Some(value)),
        Err(reason) => {
            let span = span_of(node.raw_node());
            errors.report(ParseError::new(
                ErrorCode::UnparsableContent,
                DiagnosticLocation::new(span),
                ErrorContext::new(site.input(), span, position),
                reason.to_string(),
            ));
            Ok(None)
        }
    }
}

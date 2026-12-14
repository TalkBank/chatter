//! Parses one scoped annotation token (or wrapper) at a time.
//!
//! This module is the main dispatch point from coarsened tree-sitter nodes
//! into typed `ContentAnnotation` values.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#Group_Scopes>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Retracing_Scope>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Comment_Scope>

use crate::error::{DiagnosticLocation, ErrorCode, ErrorSink, ParseError};
use crate::generated_views::{
    AsRawNode, BaseAnnotationChoice, CodeSwitchAnnotationNode, Placement, SourceBound,
    SourceMember, SourceSelectedMember, code_switch_annotation::Choice0,
};
use crate::model::ContentAnnotation;
use crate::parser::node_span::span_of;
use crate::parser::typed_cst::BoundKind;
use crate::parser::typed_cst::{ReportedCstFailure, report_admission};
use crate::tokens;
use talkbank_model::LanguageCode;
use talkbank_model::ParseOutcome;
use talkbank_model::Span;
use talkbank_model::model::CodeSwitchSpan;
use talkbank_model::model::RetraceKind;
use tree_sitter::TreeCursor;

/// Result of parsing a single annotation token: either a content annotation
/// or a retrace marker.
pub(crate) enum ParsedAnnotation {
    /// A non-retrace content annotation (`[*]`, `[= text]`, `[!]`, etc.),
    /// with the annotation node's own bytes: the wrapper that receives it
    /// ends where this annotation ends, not where the whole chain ends.
    Content {
        annotation: ContentAnnotation,
        span: Span,
    },
    /// A retrace marker (`[/]`, `[//]`, `[///]`, `[/-]`), with the marker
    /// token's own bytes, which the retrace it builds records as
    /// `marker_span` so a diagnostic about the marker can point at it. The
    /// chain's span cannot: it runs through the last annotation of the chain.
    Retrace { kind: RetraceKind, span: Span },
}

impl ParsedAnnotation {
    /// The marker's own source bytes, whichever kind it is.
    pub(crate) fn span(&self) -> Span {
        match self {
            Self::Content { span, .. } | Self::Retrace { span, .. } => *span,
        }
    }
}

/// The byte span of a CST node.
fn node_span<'tree, T: BoundKind<'tree>>(node: SourceBound<'tree, '_, T>) -> Span {
    let node = node.raw_node();
    span_of(node)
}

/// Decode an already source-bound generated alternative. Kind/source admission
/// is not lexical validity: payload tokens retain their policy refusals, and
/// recovery slots are never passed here as present marker values.
pub(in crate::parser) fn parse_single_annotation<'tree, 'source>(
    choice: BaseAnnotationChoice<'tree, crate::generated_views::Bound<'source>>,
    errors: &impl ErrorSink,
    cursor: &mut TreeCursor<'tree>,
) -> Result<ParseOutcome<ParsedAnnotation>, ReportedCstFailure> {
    Ok(match choice {
        BaseAnnotationChoice::ExplanationAnnotation(node) => {
            parse_content_token(node, tokens::parse_explanation_token, errors)
        }
        BaseAnnotationChoice::ParaAnnotation(node) => {
            parse_content_token(node, tokens::parse_para_token, errors)
        }
        BaseAnnotationChoice::AltAnnotation(node) => {
            parse_content_token(node, tokens::parse_alt_token, errors)
        }
        BaseAnnotationChoice::PercentAnnotation(node) => {
            parse_content_token(node, tokens::parse_percent_token, errors)
        }
        BaseAnnotationChoice::ErrorMarkerAnnotation(node) => {
            parse_content_token(node, tokens::parse_error_marker_token, errors)
        }
        BaseAnnotationChoice::IndexedOverlapPrecedes(node) => {
            parse_content_token(node, tokens::parse_overlap_precedes_token, errors)
        }
        BaseAnnotationChoice::IndexedOverlapFollows(node) => {
            parse_content_token(node, tokens::parse_overlap_follows_token, errors)
        }
        BaseAnnotationChoice::ScopedStressing(node) => {
            ParseOutcome::parsed(ParsedAnnotation::Content {
                annotation: ContentAnnotation::Stressing,
                span: node_span(node),
            })
        }
        BaseAnnotationChoice::ScopedContrastiveStressing(node) => {
            ParseOutcome::parsed(ParsedAnnotation::Content {
                annotation: ContentAnnotation::ContrastiveStressing,
                span: node_span(node),
            })
        }
        BaseAnnotationChoice::ScopedUncertain(node) => {
            ParseOutcome::parsed(ParsedAnnotation::Content {
                annotation: ContentAnnotation::Uncertain,
                span: node_span(node),
            })
        }
        BaseAnnotationChoice::RetraceComplete(node) => {
            ParseOutcome::parsed(ParsedAnnotation::Retrace {
                kind: RetraceKind::Retracing,
                span: node_span(node),
            })
        }
        BaseAnnotationChoice::RetracePartial(node) => {
            ParseOutcome::parsed(ParsedAnnotation::Retrace {
                kind: RetraceKind::Repetition,
                span: node_span(node),
            })
        }
        BaseAnnotationChoice::RetraceMultiple(node) => {
            ParseOutcome::parsed(ParsedAnnotation::Retrace {
                kind: RetraceKind::Reformulation,
                span: node_span(node),
            })
        }
        BaseAnnotationChoice::RetraceReformulation(node) => {
            ParseOutcome::parsed(ParsedAnnotation::Retrace {
                kind: RetraceKind::FalseStart,
                span: node_span(node),
            })
        }
        BaseAnnotationChoice::ExcludeMarker(node) => {
            ParseOutcome::parsed(ParsedAnnotation::Content {
                annotation: ContentAnnotation::Exclude,
                span: node_span(node),
            })
        }
        BaseAnnotationChoice::CodeSwitchAnnotation(node) => {
            return parse_code_switch(node, errors, cursor);
        }
    })
}

/// Token policy consumes only the readable spelling owned by this node.
fn parse_content_token<'tree, T: BoundKind<'tree>>(
    node: SourceBound<'tree, '_, T>,
    parse: fn(&str) -> Option<ContentAnnotation>,
    errors: &impl ErrorSink,
) -> ParseOutcome<ParsedAnnotation> {
    delegate_content_or_error(parse(node.text()), node, errors)
}

/// Only a `[@s` closed at once names the shortcut. A recovered explicit
/// language position cannot silently become `[@s]`.
fn parse_code_switch<'tree>(
    node: SourceBound<'tree, '_, CodeSwitchAnnotationNode<'tree>>,
    errors: &impl ErrorSink,
    cursor: &mut TreeCursor<'tree>,
) -> Result<ParseOutcome<ParsedAnnotation>, ReportedCstFailure> {
    let view = report_admission(
        crate::generated_views::code_switch_annotation::SourceView::of(node, cursor)
            .map_err(crate::CstFailure::from),
        node.raw_node(),
        errors,
    )?;
    let span = match view.body().part1() {
        Choice0::Alternative0(SourceSelectedMember::Present(close))
        | Choice0::Alternative1(SourceSelectedMember::Present(close)) => {
            let recovered = view.walk().children().iter().any(|(child, placement)| {
                child.raw_node().start_byte() < close.raw_node().start_byte()
                    && matches!(placement, Placement::Listed(_) | Placement::Extra)
            });
            (!recovered).then_some(CodeSwitchSpan::Shortcut)
        }
        Choice0::Alternative2(group) => match group.code() {
            SourceMember::Present(code) => LanguageCode::new(code.text())
                .ok()
                .map(CodeSwitchSpan::Explicit),
            SourceMember::Missing(_) | SourceMember::Absent => None,
        },
        Choice0::Alternative0(SourceSelectedMember::Missing(_))
        | Choice0::Alternative1(SourceSelectedMember::Missing(_))
        | Choice0::Absent => None,
    };
    Ok(delegate_content_or_error(
        span.map(ContentAnnotation::CodeSwitch),
        node,
        errors,
    ))
}

/// Policy failure retains this token's own source and readable spelling.
fn delegate_content_or_error<'tree, T: BoundKind<'tree>>(
    result: Option<ContentAnnotation>,
    token: SourceBound<'tree, '_, T>,
    errors: &impl ErrorSink,
) -> ParseOutcome<ParsedAnnotation> {
    match result {
        Some(annotation) => ParseOutcome::parsed(ParsedAnnotation::Content {
            annotation,
            span: span_of(token.raw_node()),
        }),
        None => {
            let node = token.raw_node();
            errors.report(ParseError::new(
                ErrorCode::ContentAnnotationParseError,
                DiagnosticLocation::new(span_of(node)),
                format!("Failed to parse {} token: '{}'", node.kind(), token.text()),
            ));
            ParseOutcome::rejected()
        }
    }
}

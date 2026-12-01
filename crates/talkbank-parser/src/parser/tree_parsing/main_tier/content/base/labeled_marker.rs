//! Checked construction of located long-feature and nonvocal markers.
//!
//! Only the source transition can produce `CheckedMarker`. Callers hand over
//! a generated marker node, never a label beside an independent shape flag.

use crate::error::ErrorSink;
use crate::generated_views::{
    AsRawNode, LongFeatureBeginNode, LongFeatureEndNode, LongFeatureLabelNode, NonvocalBeginNode,
    NonvocalEndNode, NonvocalSimpleNode, Placement, SourceBound, SourceMember,
};
use crate::model::{
    LongFeatureBegin, LongFeatureEnd, LongFeatureLabel, NonvocalBegin, NonvocalEnd, NonvocalLabel,
    NonvocalSimple, UtteranceContent,
};
use crate::parser::node_span::span_of;
use crate::parser::tree_parsing::main_tier::content::report_tree_shape;
use crate::parser::tree_parsing::parser_helpers::{check_not_missing, surface_view_displaced};
use crate::parser::typed_cst::report_admission;
use talkbank_model::{ParseOutcome, Span};

/// The closed set of generated shapes that carry these labels.
pub(super) enum MarkerSource<'tree, 'source> {
    LongFeatureBegin(SourceBound<'tree, 'source, LongFeatureBeginNode<'tree>>),
    LongFeatureEnd(SourceBound<'tree, 'source, LongFeatureEndNode<'tree>>),
    NonvocalBegin(SourceBound<'tree, 'source, NonvocalBeginNode<'tree>>),
    NonvocalEnd(SourceBound<'tree, 'source, NonvocalEndNode<'tree>>),
    NonvocalSimple(SourceBound<'tree, 'source, NonvocalSimpleNode<'tree>>),
}

/// An enclosing or local producer has already reported the rejection.
struct ReportedMarkerDefect;

/// Each payload is available only after all of its local checks complete.
enum CheckedMarker {
    LongFeatureBegin { span: Span, label: LongFeatureLabel },
    LongFeatureEnd { span: Span, label: LongFeatureLabel },
    NonvocalBegin { span: Span, label: NonvocalLabel },
    NonvocalEnd { span: Span, label: NonvocalLabel },
    NonvocalSimple { span: Span, label: NonvocalLabel },
}

// The generated carriers have distinct position types. Keep each field at its
// generated type while sharing the consuming admission and reporting order.
macro_rules! admit_marker {
    ($node:ident, $errors:ident, $rule:ident,
     [$($field:ident => $what:literal),+], $variant:ident, $label:ident) => {{
        let within = stringify!($rule);
        let source = $node.source();
        let view = crate::generated_views::$rule::SourceView::of($node).map_err(crate::CstFailure::from);
        let view = report_admission(view, $node.raw_node(), source, $errors)
            .map_err(|_| ReportedMarkerDefect)?;
        let children = view.body();
        surface_view_displaced(view.walk(), within, $errors);
        let displaced = if view.walk().children().iter().any(|(_, placement)| matches!(placement, Placement::Listed(_))) {
            Err(ReportedMarkerDefect)
        } else {
            Ok(())
        };
        let delimiters = [$(delimiter(
            children.$field(), $what, within, $node.raw_node(), source, $errors,
        )),+];
        let label = marker_label(children.long_feature_label(), within, $errors);
        displaced
            .and(delimiters.into_iter().collect::<Result<(), _>>())
            .and(label)
            .and_then(|label| {
                let label = $label::new(label).map_err(|error| {
                    report_tree_shape($node.raw_node(), error.to_string(), source, $errors);
                    ReportedMarkerDefect
                })?;
                Ok(CheckedMarker::$variant { span: span_of($node.raw_node()), label })
            })
    }};
}

impl MarkerSource<'_, '_> {
    pub(super) fn parse(self, errors: &impl ErrorSink) -> ParseOutcome<UtteranceContent> {
        match self.admit(errors) {
            Ok(marker) => ParseOutcome::Parsed(marker.into_content()),
            Err(ReportedMarkerDefect) => ParseOutcome::Rejected,
        }
    }

    fn admit(self, errors: &impl ErrorSink) -> Result<CheckedMarker, ReportedMarkerDefect> {
        match self {
            Self::LongFeatureBegin(node) => admit_marker!(
                node, errors, long_feature_begin,
                [ampersand => "'&'", long_feature_begin_marker => "'{l='"], LongFeatureBegin, LongFeatureLabel
            ),
            Self::LongFeatureEnd(node) => admit_marker!(
                node, errors, long_feature_end,
                [ampersand => "'&'", long_feature_end_marker => "'}l='"], LongFeatureEnd, LongFeatureLabel
            ),
            Self::NonvocalBegin(node) => admit_marker!(
                node, errors, nonvocal_begin,
                [ampersand => "'&'", nonvocal_begin_marker => "'{n='"], NonvocalBegin, NonvocalLabel
            ),
            Self::NonvocalEnd(node) => admit_marker!(
                node, errors, nonvocal_end,
                [ampersand => "'&'", nonvocal_end_marker => "'}n='"], NonvocalEnd, NonvocalLabel
            ),
            Self::NonvocalSimple(node) => admit_marker!(
                node, errors, nonvocal_simple,
                [ampersand => "'&'", nonvocal_begin_marker => "'{n='", right_brace => "'}'"],
                NonvocalSimple, NonvocalLabel
            ),
        }
    }
}

impl CheckedMarker {
    fn into_content(self) -> UtteranceContent {
        match self {
            Self::LongFeatureBegin { span, label } => {
                UtteranceContent::LongFeatureBegin(LongFeatureBegin::new(span, label))
            }
            Self::LongFeatureEnd { span, label } => {
                UtteranceContent::LongFeatureEnd(LongFeatureEnd::new(span, label))
            }
            Self::NonvocalBegin { span, label } => {
                UtteranceContent::NonvocalBegin(NonvocalBegin::new(span, label))
            }
            Self::NonvocalEnd { span, label } => {
                UtteranceContent::NonvocalEnd(NonvocalEnd::new(span, label))
            }
            Self::NonvocalSimple { span, label } => {
                UtteranceContent::NonvocalSimple(NonvocalSimple::new(span, label))
            }
        }
    }
}

/// Missing delimiters are reported by the whole-tree owner.
fn delimiter(
    member: SourceMember<'_, '_>,
    what: &str,
    within: &str,
    parent: tree_sitter::Node<'_>,
    source: &str,
    errors: &impl ErrorSink,
) -> Result<(), ReportedMarkerDefect> {
    match member {
        SourceMember::Present(_) | SourceMember::Missing(_) => Ok(()),
        SourceMember::Absent => {
            report_tree_shape(
                parent,
                format!("Expected {what} in {within}"),
                source,
                errors,
            );
            Err(ReportedMarkerDefect)
        }
    }
}

fn marker_label<'source>(
    member: SourceMember<'_, 'source>,
    within: &str,
    errors: &impl ErrorSink,
) -> Result<&'source str, ReportedMarkerDefect> {
    match member {
        SourceMember::Present(node) => node
            .typed::<LongFeatureLabelNode>()
            .map(|label| label.text())
            .ok_or(ReportedMarkerDefect),
        SourceMember::Missing(node) => {
            check_not_missing(node.raw_node(), node.source(), errors, within);
            Err(ReportedMarkerDefect)
        }
        SourceMember::Absent => Err(ReportedMarkerDefect),
    }
}

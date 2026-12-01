//! Lower scoped annotations in the same order as their placed source nodes.

use crate::generated_views::{
    AsRawNode, BaseAnnotationChoice, BaseAnnotationsNode, SourceBound, SourceMember,
};
use crate::parser::ChildCapacity;
use crate::parser::tree_parsing::parser_helpers::surface_view_displaced;
use crate::parser::typed_cst::{ReportedCstFailure, report_admission};
use talkbank_model::ParseOutcome;

use super::single::{ParsedAnnotation, parse_single_annotation};

/// Each marker scopes over the run to its left. Keeping the placed order
/// preserves the difference between an error on an abandoned attempt and
/// an error on the retrace itself.
pub(in crate::parser) fn parse_scoped_annotations<'tree>(
    typed: SourceBound<'tree, '_, BaseAnnotationsNode<'tree>>,
    errors: &impl crate::error::ErrorSink,
) -> Result<Vec<ParsedAnnotation>, ReportedCstFailure> {
    const RULE: &str = "base_annotations";
    let node = typed.raw_node();
    let view = report_admission(
        crate::generated_views::base_annotations::SourceView::of(typed)
            .map_err(crate::CstFailure::from),
        node,
        typed.source(),
        errors,
    )?;
    surface_view_displaced(view.walk(), RULE, errors);
    let mut markers = ChildCapacity::for_pairs_of(node).into_vec();
    let body = view.body();
    let mut result = Ok(());
    for member in
        std::iter::once(body.part0().part1()).chain(body.part1().iter().map(|pair| pair.part1()))
    {
        if let SourceMember::Present(child) = member {
            let choice = report_admission(
                child
                    .typed::<BaseAnnotationChoice>()
                    .ok_or(crate::CstFailure::DeterministicRuleMismatch { rule: RULE }),
                node,
                typed.source(),
                errors,
            );
            result = result.and(choice.and_then(|choice| {
                if let ParseOutcome::Parsed(marker) = parse_single_annotation(choice, errors)? {
                    markers.push(marker);
                }
                Ok(())
            }));
        }
    }
    result?;
    Ok(markers)
}

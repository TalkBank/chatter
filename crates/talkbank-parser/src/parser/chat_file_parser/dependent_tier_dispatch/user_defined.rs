//! Dispatch for user-defined and unsupported dependent tiers.
//!
//! Every `%x` tier is stored as `UserDefined` with its original label and
//! uninterpreted content. Structured Phon names use their dedicated grammar
//! routes; custom labels never acquire Phon semantics during lowering.
//!
//! CHAT reference anchors:
//! - <https://talkbank.org/0info/manuals/CHAT.html#User_Defined_Tiers>

use crate::error::{DiagnosticLocation, ErrorCode, ErrorContext, ErrorSink, ParseError};
use crate::generated_views::{
    AsRawNode, Placement, SourceBindingError, SourceBound, SourceMember, TextWithBulletsNode,
    TierSepNode, UnsupportedDependentTierNode, UnsupportedTierPrefixNode, XDependentTierNode,
    XTierPrefixNode,
};
use crate::model::RecoveryText;
use crate::model::dependent_tier::{DependentTier, DependentTierEntry};
use crate::node_types::{
    UNSUPPORTED_DEPENDENT_TIER, UNSUPPORTED_TIER_PREFIX, X_DEPENDENT_TIER, X_TIER_PREFIX,
};
use crate::parser::tier_parsers::located::{
    FlatBody, LocatedFlatTier, TierLowered, content_range, locate_flat_tier, located_envelope,
};
use talkbank_model::{RecoveryFinding, TierFindings};

use crate::parser::node_span::span_of;
use crate::parser::tree_parsing::parser_helpers::{
    analyze_dependent_tier_error_with_context, check_not_missing, surface_view_displaced,
};
use crate::parser::typed_cst::{CstFailure, GeneratedPosition, ReportedCstFailure};

/// Decode an unsupported prefix without erasing its source owner.
/// The readable token does not itself carry a proof of its lexical spelling.
fn prefix_name<'tree>(
    prefix: SourceBound<'tree, '_, UnsupportedTierPrefixNode<'tree>>,
    errors: &impl ErrorSink,
) -> Result<RecoveryText, RecoveryFinding> {
    let input = prefix.source();
    let Some(name) = prefix.text().strip_prefix('%') else {
        let raw = prefix.raw_node();
        return Err(RecoveryFinding::report_refusal(
            errors,
            ParseError::new(
                ErrorCode::TreeParsingError,
                DiagnosticLocation::new(span_of(raw)),
                ErrorContext::new(prefix.source(), span_of(raw), UNSUPPORTED_TIER_PREFIX),
                "Unsupported tier prefix does not begin with '%'",
            ),
        ));
    };
    RecoveryText::new(name).map_err(|_| {
        let prefix = prefix.raw_node();
        RecoveryFinding::report_refusal(
            errors,
            ParseError::new(
                ErrorCode::TreeParsingError,
                DiagnosticLocation::new(span_of(prefix)),
                ErrorContext::new(input, span_of(prefix), UNSUPPORTED_TIER_PREFIX),
                "Unsupported tier prefix declares no name after '%'",
            ),
        )
    })
}

located_envelope!(
    XDependentTierNode,
    x_dependent_tier,
    x_tier_prefix,
    TextWithBulletsNode,
    part2
);

/// Lower a user-defined tier using the envelope that located its own source.
///
/// The grammar uses a single greedy token for the full prefix (e.g. "%xfoo"),
/// so the model admits the full label after the percent sign.
///
/// Driven by the generated typed visitor: `extract_x_dependent_tier` yields the
/// prefix (`child_0`, an `x_tier_prefix`) and the body (`child_2`, a
/// `text_with_bullets`) as typed slots, replacing the removed
/// `find_child_by_kind(tier_node, X_TIER_PREFIX)` / `..(tier_node,
/// TEXT_WITH_BULLETS)` `match child.kind()` scans. The prefix is read as
/// the state its position is in. A present prefix must pass custom-label
/// admission before content lowering.
pub(super) fn lower_x_tier<'tree, S: ErrorSink + ?Sized>(
    node: SourceBound<'tree, '_, XDependentTierNode<'tree>>,
    errors: &TierFindings<'_, S>,
) -> Result<TierLowered, CstFailure> {
    let located = locate_flat_tier(node)?;
    if let Some(marker) = located.unreadable_text(errors) {
        return Ok(Ok(located.into_entry(marker)));
    }
    located.report_displaced(X_DEPENDENT_TIER, errors);
    let lowered = read_x_tier(&located, errors);
    Ok(lowered.map(|tier| located.into_entry(tier)))
}

fn read_x_tier<'tree, 'source, S: ErrorSink + ?Sized>(
    located: &LocatedFlatTier<'tree, 'source, TextWithBulletsNode<'tree>>,
    errors: &TierFindings<'_, S>,
) -> Result<DependentTier, RecoveryFinding> {
    let owner = located.parent();
    let input = owner.source();
    let span = located.span();
    let prefix = match located.prefix() {
        SourceMember::Present(prefix) => prefix.typed::<XTierPrefixNode>().ok_or_else(|| {
            ReportedCstFailure::report(
                owner.raw_node(),
                input,
                CstFailure::DeterministicRuleMismatch {
                    rule: X_DEPENDENT_TIER,
                },
                errors,
            )
            .finding()
        })?,
        SourceMember::Absent => {
            return Err(ReportedCstFailure::report(
                owner.raw_node(),
                input,
                CstFailure::AbsentRequiredPosition {
                    rule: X_DEPENDENT_TIER,
                    position: GeneratedPosition::new("x_tier_prefix"),
                },
                errors,
            )
            .finding());
        }
        SourceMember::Missing(missing) => {
            check_not_missing(
                missing.raw_node(),
                missing.source(),
                errors,
                X_DEPENDENT_TIER,
            );
            return Err(errors.refusal(
                span_of(missing.raw_node()),
                "a MISSING user-defined tier prefix was not reported",
            ));
        }
    };
    // The model owns custom-label admission, including structured-label
    // exclusions. A mismatch here is a grammar/lowering fault.
    let stored_label = match prefix
        .text()
        .strip_prefix('%')
        .ok_or(crate::model::InvalidUserDefinedDependentTierLabel)
        .and_then(crate::model::UserDefinedDependentTierLabel::new)
    {
        Ok(label) => label,
        Err(error) => {
            return Err(RecoveryFinding::report_refusal(
                errors,
                ParseError::new(
                    ErrorCode::TreeParsingError,
                    DiagnosticLocation::new(span_of(prefix.raw_node())),
                    ErrorContext::new(input, span_of(prefix.raw_node()), X_TIER_PREFIX),
                    format!("Invalid generated custom-tier prefix: {error}"),
                ),
            ));
        }
    };

    // An absent body remains a declared tier with no content. An error in
    // the selected body reports the original finding followed by E330.
    let content = match located.body() {
        FlatBody::Absent => None,
        FlatBody::Present(node) => {
            // The body is kept as text, but a closed bullet in it is a
            // media bullet like one in `%com`: its times are checked
            // (E748 leading zero, E360 too large). Inspection reads
            // the same typed leaves without materializing segments.
            if let Err(fault) =
                crate::parser::tree_parsing::bullet_content::inspect_bullet_text(node, errors)
            {
                return Err(ReportedCstFailure::report(
                    node.raw_node(),
                    node.source(),
                    fault,
                    errors,
                )
                .finding());
            }

            Some(RecoveryText::free_text(node.text()).map_err(|_| {
                RecoveryFinding::report_refusal(
                    errors,
                    ParseError::new(
                        ErrorCode::TreeParsingError,
                        DiagnosticLocation::new(span),
                        ErrorContext::new(input, span, ""),
                        format!("Empty content in user-defined tier %{stored_label}"),
                    ),
                )
            })?)
        }
        FlatBody::Error(node) | FlatBody::Missing(node) => {
            errors.report(analyze_dependent_tier_error_with_context(
                node.raw_node(),
                node.source(),
                None,
            ));
            // A malformed body is reported by the rule that owns it,
            // E316, never as a traversal fault (E330 is reserved for
            // the producer's own failure, which no CHAT reaches).
            return Err(RecoveryFinding::report_refusal(
                errors,
                ParseError::new(
                    ErrorCode::UnparsableContent,
                    DiagnosticLocation::new(span),
                    ErrorContext::new(input, span, ""),
                    format!("Missing content in user-defined tier %{stored_label}"),
                ),
            ));
        }
    };

    Ok(DependentTier::UserDefined(
        crate::model::UserDefinedDependentTier {
            label: stored_label,
            content,
            location: span.into(),
        },
    ))
}

/// An unsupported label has an anonymous text token. The canonical prefix,
/// separator, and following child bound those authored bytes in one view.
pub(super) fn lower_unsupported_tier<'tree, S: ErrorSink + ?Sized>(
    node: SourceBound<'tree, '_, UnsupportedDependentTierNode<'tree>>,
    errors: &TierFindings<'_, S>,
) -> Result<TierLowered, CstFailure> {
    let rule = UNSUPPORTED_DEPENDENT_TIER;
    let view = crate::generated_views::unsupported_dependent_tier::SourceView::of(node)
        .map_err(crate::CstFailure::from)?;
    let body = view.body();
    let span = span_of(node.raw_node());
    surface_view_displaced(view.walk(), rule, errors);
    let prefix = match body.unsupported_tier_prefix() {
        SourceMember::Present(prefix) => prefix
            .typed::<UnsupportedTierPrefixNode>()
            .ok_or(CstFailure::DeterministicRuleMismatch { rule })?,
        SourceMember::Missing(missing) => {
            check_not_missing(missing.raw_node(), missing.source(), errors, rule);
            return Ok(Err(errors.refusal(
                span_of(missing.raw_node()),
                "Missing unsupported tier prefix",
            )));
        }
        SourceMember::Absent => {
            return Err(CstFailure::AbsentRequiredPosition {
                rule,
                position: GeneratedPosition::new("unsupported_tier_prefix"),
            });
        }
    };
    let label = match prefix_name(prefix, errors) {
        Ok(label) => label,
        Err(finding) => return Ok(Err(finding)),
    };
    let separator = match body.tier_sep() {
        SourceMember::Present(sep) => Some(
            sep.typed::<TierSepNode>()
                .ok_or(CstFailure::DeterministicRuleMismatch { rule })?,
        ),
        SourceMember::Missing(_) | SourceMember::Absent => None,
    };
    let newline = match body.newline() {
        SourceMember::Present(newline) | SourceMember::Missing(newline) => {
            Some(newline.raw_node().start_byte())
        }
        SourceMember::Absent => None,
    };
    let content_span = match separator {
        Some(sep) => content_range(span, sep, newline)?,
        None => None,
    };

    let boundary = separator.map_or(prefix.raw_node(), |sep| sep.raw_node());
    let start = boundary.end_byte();
    let end = view
        .walk()
        .children()
        .iter()
        .skip_while(|(child, _)| child.raw_node() != boundary)
        .skip(1)
        .find(|(_, place)| *place != Placement::Extra)
        .map_or(node.raw_node().end_byte(), |(child, _)| {
            child.raw_node().start_byte()
        });
    let text = node
        .source()
        .get(start..end)
        .ok_or(SourceBindingError::InvalidRange)?;
    if text.is_empty() && node.raw_node().has_error() {
        return Ok(Err(errors.refusal(
            span,
            "an unsupported tier's content is a recovery with no error reported",
        )));
    }
    let tier = DependentTier::Unsupported(crate::model::UnsupportedDependentTier {
        label,
        content: RecoveryText::new(text.trim()).ok(),
        location: span.into(),
    });
    Ok(Ok(DependentTierEntry::from_source(tier, content_span)))
}

//! Shared helpers for text-like dependent tier parsers.
//!
//! CHAT reference anchors:
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

use crate::generated_views::{AsRawNode, SourceBound, SourceSlice};
use crate::parser::tier_parsers::located::{
    FlatBody, FlatTierRule, TierLowered, admit_body, locate_flat_tier,
};
use crate::parser::tier_parsers::standard_tier::StandardTierNode;
use crate::parser::tree_parsing::bullet_content::{BulletTextNode, parse_bullet_content};
use crate::parser::tree_parsing::helpers::unexpected_node_error;
use crate::parser::typed_cst::CstFailure;
use talkbank_model::model::BulletContent;
use talkbank_model::model::dependent_tier::BulletTextTierKind;
use talkbank_model::{
    DiagnosticLocation, ErrorCode, ErrorContext, ErrorSink, ParseError, ParseOutcome, TierFindings,
};

/// Byte span of an entire tier node.
///
/// Re-exported for the seven text-tier parsers that reach for it through this
/// module; the conversion lives in [`crate::parser::node_span`].
pub(super) use crate::parser::node_span::span_of;

/// A bullet-text tier's native node determines its model constructor.
pub(crate) trait TextTierBody: StandardTierNode {
    const BODY_KIND: BulletTextTierKind;
}

/// The nine tiers this module parses.
mod policies {
    use super::{BulletTextTierKind, StandardTierNode, TextTierBody};
    use crate::generated_views::{
        ActDependentTierNode, AddDependentTierNode, CodDependentTierNode, ComDependentTierNode,
        ExpDependentTierNode, GpxDependentTierNode, IntDependentTierNode, SitDependentTierNode,
        SpaDependentTierNode,
    };
    use crate::parser::tier_parsers::located::located_envelope;
    use talkbank_model::model::dependent_tier::StandardTierBody;

    macro_rules! text_tiers {
        ($($node:ident / $rule:ident / $prefix:ident => $body:ident, $variant:ident),* $(,)?) => { $(
            located_envelope!($node, $rule, $prefix, $body, part2);
            const _: () = assert!(matches!(
                <$node<'static> as StandardTierNode>::TIER.body(),
                StandardTierBody::BulletText(BulletTextTierKind::$variant)
            ));
            impl TextTierBody for $node<'_> {
                const BODY_KIND: BulletTextTierKind = BulletTextTierKind::$variant;
            }
        )* };
    }

    text_tiers! {
        ActDependentTierNode / act_dependent_tier / act_tier_prefix => TextWithBulletsNode, Act,
        AddDependentTierNode / add_dependent_tier / add_tier_prefix => TextWithBulletsNode, Add,
        CodDependentTierNode / cod_dependent_tier / cod_tier_prefix => TextWithBulletsNode, Cod,
        ComDependentTierNode / com_dependent_tier / com_tier_prefix => TextWithBulletsAndPicsNode, Com,
        ExpDependentTierNode / exp_dependent_tier / exp_tier_prefix => TextWithBulletsNode, Exp,
        GpxDependentTierNode / gpx_dependent_tier / gpx_tier_prefix => TextWithBulletsNode, Gpx,
        IntDependentTierNode / int_dependent_tier / int_tier_prefix => TextWithBulletsNode, Int,
        SitDependentTierNode / sit_dependent_tier / sit_tier_prefix => TextWithBulletsNode, Sit,
        SpaDependentTierNode / spa_dependent_tier / spa_tier_prefix => TextWithBulletsNode, Spa,
    }
}

/// Lower the same selected envelope that established this document tier's
/// source geometry. Free-text refusal precedes displaced or body diagnostics.
pub(in crate::parser) fn lower_document_bullet_tier<'tree, 'source, W, S>(
    node: SourceBound<'tree, 'source, W>,
    errors: &TierFindings<'_, S>,
) -> Result<TierLowered, CstFailure>
where
    S: ErrorSink + ?Sized,
    W: TextTierBody + FlatTierRule<'tree>,
    SourceBound<'tree, 'source, W::Body>: Into<BulletTextNode<'tree, 'source>>,
{
    let tier = locate_flat_tier(node)?;
    if let Some(marker) = tier.unreadable_text(errors) {
        return Ok(Ok(tier.into_entry(marker)));
    }
    tier.report_displaced(W::KIND.name, errors);
    let body = match tier.body() {
        FlatBody::Present(body) => parse_bullet_content(body.into(), errors)?,
        FlatBody::Absent => ParseOutcome::Parsed(BulletContent::empty()),
        FlatBody::Error(node) | FlatBody::Missing(node) => {
            errors.report(unexpected_node_error(
                node.raw_node(),
                node.source(),
                W::KIND.name,
            ));
            report_missing_text_content::<W>(tier.parent(), errors);
            ParseOutcome::Rejected
        }
    };
    Ok(admit_body(body, tier.span(), errors).map(|body| {
        let model = W::BODY_KIND.lower(tier.span().into(), body);
        tier.into_entry(model)
    }))
}

/// Report the "no content" rejection for a text-like dependent tier whose body
/// slot carried no parseable `text_with_bullets` node.
///
/// Reproduces the removed hand-walk loop's end-of-loop `TreeParsingError`
/// byte-identically: the same error code, severity, span (the whole tier node),
/// context, and caller-supplied message (for example "Missing content in %com
/// tier").
fn report_missing_text_content<
    'tree,
    Tier: TextTierBody + crate::parser::typed_cst::BoundKind<'tree>,
>(
    tier: SourceSlice<'_, '_>,
    errors: &impl ErrorSink,
) {
    let tier_node = tier.raw_node();
    errors.report(ParseError::new(
        ErrorCode::TreeParsingError,
        DiagnosticLocation::new(span_of(tier_node)),
        ErrorContext::new(tier.source(), span_of(tier_node), Tier::KIND.name),
        // The label is the model's key for the tier this node type is,
        // not a piece of the grammar's rule name.
        format!("Missing content in %{} tier", Tier::TIER.key()),
    ));
}

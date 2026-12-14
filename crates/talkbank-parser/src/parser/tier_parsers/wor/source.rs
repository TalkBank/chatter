//! Select and locate a native word tier before lowering or retaining it.

use super::{WorBodyFailure, lower_body};
use crate::generated_views::{
    AsRawNode, SourceBound, SourceMember, TierSepNode, WorDependentTierNode, WorTierBodyNode,
    wor_tier_body,
};
use crate::node_types::{WOR_DEPENDENT_TIER, WOR_TIER_BODY};
use crate::parser::node_span::span_of;
use crate::parser::tier_parsers::admission::TierAdmission;
use crate::parser::tier_parsers::located::content_range;
use crate::parser::tree_parsing::parser_helpers::surface_view_displaced;
use crate::parser::typed_cst::{require_clean_view, required_view_member};
use talkbank_model::model::dependent_tier::{
    DependentTier, DependentTierContentSpan, DependentTierEntry, WorTier,
};
use talkbank_model::{ErrorSink, Span};
use tree_sitter::TreeCursor;

/// A concrete word tier's source through rejection or completed lowering.
pub(crate) enum WorDisposition<'tree, 'source> {
    Lowered(LoweredWorTier),
    Rejected(RejectedWorTier<'tree, 'source>),
}

struct LocatedWorTier<'tree, 'source> {
    node: SourceBound<'tree, 'source, WorDependentTierNode<'tree>>,
    span: Span,
    content: Option<DependentTierContentSpan>,
}

/// Only lowering can produce a source eligible for raw retention.
pub(crate) struct RejectedWorTier<'tree, 'source>(LocatedWorTier<'tree, 'source>);

impl RejectedWorTier<'_, '_> {
    /// Keep the rejected line as unparsed source, or refuse it: as E316
    /// when recovery ran the tier on to the next line, otherwise with the
    /// finding of the tool failure the shared model reported.
    pub(crate) fn into_entry(
        self,
        errors: &impl ErrorSink,
    ) -> Result<DependentTierEntry, talkbank_model::RecoveryFinding> {
        let raw = crate::parser::tier_parsers::located::retain_rejected_tier(
            self.0.span,
            self.0.node.text(),
            errors,
        )?;
        Ok(DependentTierEntry::from_source(
            DependentTier::UnparsedWor(raw),
            self.0.content,
        ))
    }
}

/// A lowered word tier holding the exact body range of its native owner.
pub(crate) struct LoweredWorTier {
    tier: WorTier,
    content: Option<DependentTierContentSpan>,
}

impl LoweredWorTier {
    pub(crate) const fn tier(&self) -> &WorTier {
        &self.tier
    }

    pub(crate) fn into_entry(self) -> DependentTierEntry {
        DependentTierEntry::from_source(DependentTier::Wor(self.tier), self.content)
    }
}

/// This owner exists only for a recovery-free tier with a readable selected
/// body. The same body yields both the content range and the model's items.
struct ReadyWorTier<'tree, 'source> {
    source: LocatedWorTier<'tree, 'source>,
    body: wor_tier_body::SourceView<'tree, 'source>,
}

impl<'tree, 'source> ReadyWorTier<'tree, 'source> {
    fn lower(
        self,
        errors: &impl ErrorSink,
        cursor: &mut TreeCursor<'tree>,
    ) -> Result<WorDisposition<'tree, 'source>, crate::CstFailure> {
        match lower_body(self.source.span, &self.body, errors, cursor) {
            Ok(tier) => Ok(WorDisposition::Lowered(LoweredWorTier {
                tier,
                content: self.source.content,
            })),
            Err(WorBodyFailure::ItemRejected) => {
                Ok(WorDisposition::Rejected(RejectedWorTier(self.source)))
            }
            Err(WorBodyFailure::Projection(fault)) => Err(fault),
        }
    }
}

/// The same body walk serves both normal lowering and rejected-source geometry.
pub(crate) fn parse_wor_tier<'tree, 'source>(
    node: SourceBound<'tree, 'source, WorDependentTierNode<'tree>>,
    errors: &impl ErrorSink,
    cursor: &mut TreeCursor<'tree>,
) -> Result<WorDisposition<'tree, 'source>, crate::CstFailure> {
    let envelope = crate::generated_views::wor_dependent_tier::SourceView::of(node, cursor)
        .map_err(crate::CstFailure::from)?;
    let fields = envelope.body();
    let separator =
        required_view_member::<TierSepNode>(fields.tier_sep(), WOR_DEPENDENT_TIER, "tier_sep")?;
    let body = required_view_member::<WorTierBodyNode>(
        fields.wor_tier_body(),
        WOR_DEPENDENT_TIER,
        "wor_tier_body",
    )?;
    let body = crate::generated_views::wor_tier_body::SourceView::of(body, cursor)
        .map_err(crate::CstFailure::from)?;
    let newline = match body.body().newline() {
        SourceMember::Present(newline) | SourceMember::Missing(newline) => {
            Some(newline.raw_node().start_byte())
        }
        SourceMember::Absent => None,
    };
    let span = span_of(node.raw_node());
    let content = content_range(span, separator, newline)?;
    match TierAdmission::admit(node) {
        TierAdmission::Recovery(recovery) => {
            let source = LocatedWorTier {
                node: recovery.report(errors),
                span,
                content,
            };
            Ok(WorDisposition::Rejected(RejectedWorTier(source)))
        }
        TierAdmission::Healthy(healthy) => {
            require_clean_view(body.walk(), WOR_TIER_BODY)?;
            surface_view_displaced(envelope.walk(), WOR_DEPENDENT_TIER, errors);
            let source = LocatedWorTier {
                node: healthy.node(),
                span,
                content,
            };
            ReadyWorTier { source, body }.lower(errors, cursor)
        }
    }
}

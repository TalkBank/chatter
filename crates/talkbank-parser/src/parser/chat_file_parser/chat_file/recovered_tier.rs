//! Admit document-level recovery from surviving generated CST kinds.

use crate::generated_views::{
    AsRawNode, ContinuationNode, GraTierPrefixNode, MorTierPrefixNode, SourceBound, SourceSlice,
    TierSepNode, UtteranceNode,
};
use crate::parser::node_span::span_of;
use talkbank_model::Span;
use talkbank_model::model::dependent_tier::{GraLine, MorLine, UnparsedStructuredTier};
use talkbank_model::model::{DependentTier, DependentTierEntry, UnparsedTier};

/// The observed prefix determines the shared recovery variant.
enum RecoveryKind {
    Mor,
    Gra,
}

/// The retained line, proved by the shared model to carry the label of the
/// recovery variant it becomes.
enum RecoveredLine {
    Mor(UnparsedStructuredTier<MorLine>),
    Gra(UnparsedStructuredTier<GraLine>),
}

/// Only typed CST admission can construct this trailing tier evidence.
/// A prefix, separator and ERROR extent establish raw retention, not a complete
/// dependent-tier envelope with a selected newline. Consequently this carrier
/// does not certify a body range from the ERROR node's endpoint.
pub(super) struct RecoveredTier {
    span: Span,
    line: RecoveredLine,
}

/// A recovered tier whose source starts at its owning native utterance's tail.
pub(super) struct AdjacentRecovery(RecoveredLine);

/// The open tail of a native utterance. Only its source-bound CST node can
/// establish the initial endpoint, and only admitted recovery can advance it.
pub(super) struct UtteranceEnd(usize);

impl UtteranceEnd {
    pub(super) fn of<'tree>(node: &SourceBound<'tree, '_, UtteranceNode<'tree>>) -> Self {
        Self(node.raw_node().end_byte())
    }

    pub(super) fn attach(&mut self, tier: RecoveredTier) -> Option<AdjacentRecovery> {
        if tier.span.start() != self.0 {
            return None;
        }
        self.0 = tier.span.end();
        Some(AdjacentRecovery(tier.line))
    }
}

impl AdjacentRecovery {
    pub(super) fn into_entry(self) -> DependentTierEntry {
        let tier = match self.0 {
            RecoveredLine::Mor(line) => DependentTier::UnparsedMor(line),
            RecoveredLine::Gra(line) => DependentTier::UnparsedGra(line),
        };
        DependentTierEntry::new(tier)
    }
}

/// Recognize one rejected logical tier without parsing its ERROR text.
/// Every internal line break must belong to an observed continuation node;
/// a region spanning independent lines cannot be admitted as one tier.
pub(super) fn read(
    source: SourceSlice<'_, '_>,
) -> Result<Option<RecoveredTier>, crate::CstFailure> {
    let mut prefix = None;
    // The observed tier separator directly after the prefix: admission
    // requires one, though its content is not retained.
    let mut tier_sep = None;
    let mut continuations = Vec::new();
    for child in source.descendants() {
        let child = child?;
        let observed_prefix = if let Some(node) = child.typed::<MorTierPrefixNode>() {
            Some((RecoveryKind::Mor, node.raw_node()))
        } else {
            child
                .typed::<GraTierPrefixNode>()
                .map(|node| (RecoveryKind::Gra, node.raw_node()))
        };
        if let Some((kind, node)) = observed_prefix
            && !node.is_missing()
            && node.start_byte() == source.raw_node().start_byte()
        {
            prefix = Some((kind, node.end_byte()));
        }
        if let Some(node) = child.typed::<TierSepNode>()
            && prefix
                .as_ref()
                .is_some_and(|(_, end)| *end == node.raw_node().start_byte())
            && !node.raw_node().is_missing()
            && !node.raw_node().has_error()
        {
            tier_sep = Some(node.raw_node());
        }
        if let Some(node) = child.typed::<ContinuationNode>()
            && !node.raw_node().is_missing()
            && !node.raw_node().has_error()
        {
            continuations.push(node.raw_node().byte_range());
        }
    }
    let (Some((kind, _)), Some(_)) = (prefix, tier_sep) else {
        return Ok(None);
    };
    for (offset, byte) in source
        .text()
        .trim_end_matches(['\r', '\n'])
        .bytes()
        .enumerate()
    {
        if matches!(byte, b'\r' | b'\n')
            && !continuations
                .iter()
                .any(|range| range.contains(&(source.raw_node().start_byte() + offset)))
        {
            return Ok(None);
        }
    }
    // The shared model holds a retained line only as one tier line carrying
    // the label of its variant. A region it refuses is not admitted as a
    // tier, like the region spanning independent lines above.
    let span = span_of(source.raw_node());
    let Ok(line) = UnparsedTier::new(span, source.text()) else {
        return Ok(None);
    };
    let line = match kind {
        RecoveryKind::Mor => line.try_into().map(RecoveredLine::Mor),
        RecoveryKind::Gra => line.try_into().map(RecoveredLine::Gra),
    };
    Ok(line.ok().map(|line| RecoveredTier { span, line }))
}

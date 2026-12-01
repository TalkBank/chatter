//! Whole-tier recovery admission for dependent-tier document dispatch.
//!
//! tree-sitter sets `has_error()` on a node when the node itself or any
//! descendant is an ERROR or a MISSING placeholder: in the runtime,
//! `ts_node_has_error` is `ts_subtree_error_cost(subtree) > 0`, a missing
//! subtree carries a nonzero cost, and a parent's cost sums its children's
//! (tree-sitter 0.27, `src/node.c`, `src/subtree.h`, `src/subtree.c`). A
//! dependent tier is therefore in exactly one of two states, and
//! [`TierAdmission::admit`] is total over them:
//!
//! - [`TierRecovery`]: the tier carries a recovery node somewhere. The
//!   dispatcher reports every ERROR and MISSING node in it with the
//!   whole-tier recovery walk and substitutes the tier's recovery
//!   disposition (explicit unparsed source for MOR/GRA/PHO/MOD/SIN/WOR).
//!   The document dispatcher does not run the typed tier parser on it.
//! - [`HealthyTier`]: no descendant is ERROR or MISSING. MOR and WOR require
//!   this proof at their lowering entry points. A recovery slot encountered
//!   under that proof contradicts admission and is a producer fault
//!   (`CstFailure::RecoveryInsideHealthyTier`), never a CHAT diagnostic.
//!
//! Other typed tier entry points accept a source-bound node without this
//! proof. In particular, the public GRA CST API also handles recovery-bearing
//! nodes and rejects incomplete graphs. Document-dispatch admission does not
//! make recovery unreachable through those direct APIs. Their recovery arms
//! must retain their own diagnostic and rejection contracts.
//!
//! Even where the entry signature requires the proof, generated slot types
//! still admit recovery states. Making those states uninhabited under the proof
//! is a generator change (a `HealthyTier`-narrowed extraction), recorded with
//! the coverage drive.

use crate::error::{DiagnosticLocation, ErrorCode, ErrorContext, ErrorSink, ParseError};
use crate::generated_views::{AsRawNode, SourceBound, SourceSlice};
use crate::parser::node_span::span_of;
use crate::parser::tree_parsing::helpers::ReadableRecovery;
use crate::parser::tree_parsing::parser_helpers::error_analysis::analyze_readable_dependent_error;
use crate::parser::typed_cst::BoundKind;
use talkbank_model::generated::dependent_tier_labels::StandardDependentTierKind;

use super::standard_tier::StandardTierNode;

/// Source-owned proof that a tier needs recovery, consumed by reporting.
#[must_use]
pub struct TierRecovery<'tree, 'source, T: BoundKind<'tree>>(SourceBound<'tree, 'source, T>);

impl<'tree, 'source, T: BoundKind<'tree>> TierRecovery<'tree, 'source, T> {
    /// Report this tier's concrete syntax findings and return its original
    /// source for the caller's retention policy. The label comes from the
    /// admitted node type, so diagnostics cannot name a different tier.
    pub(crate) fn report(self, errors: &impl ErrorSink) -> SourceBound<'tree, 'source, T>
    where
        T: StandardTierNode,
    {
        let tier = self.0.source_slice();
        let mut found = Vec::new();
        report_recovery_nodes(tier, &mut found, T::TIER);
        if found.is_empty() {
            let span = span_of(tier.raw_node());
            found.push(ParseError::new(
                ErrorCode::UnparsableContent,
                DiagnosticLocation::new(span),
                ErrorContext::new(tier.source(), span, tier.text()),
                T::TIER.unreadable_body_message(),
            ));
        }
        errors.report_all(found);
        self.0
    }
}

/// Recursively walks one structured tier's subtree, reporting every recovery
/// node in it with that tier as context.
///
/// The tier is the caller's, read from its typed node. This walk once took
/// the kind from each node as it descended. The admitted root already owns
/// the kind of every node beneath it. Visit only children with recovery.
fn report_recovery_nodes(
    bound: SourceSlice<'_, '_>,
    errors: &mut Vec<ParseError>,
    tier: StandardDependentTierKind,
) {
    let node = bound.raw_node();
    let source = bound.source();
    // Check for ERROR nodes (tree-sitter couldn't parse this content)
    if node.is_error() {
        errors.push(analyze_readable_dependent_error(
            ReadableRecovery::from_bound(bound),
            Some(tier),
        ));
        return;
    }

    // Check for MISSING nodes (tree-sitter inserted placeholder for required element)
    if node.is_missing() {
        let tier_context = format!(" in {} tier", tier.key());
        errors.push(ParseError::new(
            ErrorCode::MissingRequiredElement,
            DiagnosticLocation::new(span_of(node)),
            ErrorContext::new(source, span_of(node), ""),
            format!(
                "Missing required '{}'{} at byte {} (tree-sitter error recovery)",
                node.kind(),
                tier_context,
                node.start_byte()
            ),
        ));
        return;
    }

    let mut cursor = node.walk();
    for child in bound.children(&mut cursor) {
        match child {
            Ok(child) if child.raw_node().has_error() => {
                report_recovery_nodes(child, errors, tier);
            }
            Ok(_) => {}
            Err(fault) => errors.push(crate::parser::typed_cst::cst_failure_diagnostic(
                node, source, fault,
            )),
        }
    }
}

/// Source-owned proof that a tier carries no ERROR or MISSING node anywhere
/// beneath it. Built only by [`TierAdmission::admit`].
#[derive(Debug, Clone, Copy)]
pub struct HealthyTier<'tree, 'source, T: BoundKind<'tree>>(SourceBound<'tree, 'source, T>);

impl<'tree, 'source, T: BoundKind<'tree>> HealthyTier<'tree, 'source, T> {
    /// The admitted node. Typed parsers that still take a bare source-bound
    /// node read it here; MOR and WOR instead require the proof at their
    /// lowering entry points. Note that
    /// `SourceBound` is `Copy`, so the raw node a caller admitted stays in
    /// its scope too; only the parsers that take the proof close that.
    pub fn node(self) -> SourceBound<'tree, 'source, T> {
        self.0
    }
}

/// Which of the two states a dependent tier is in. Exhaustive: a caller
/// that forgets the recovery branch does not compile.
pub enum TierAdmission<'tree, 'source, T: BoundKind<'tree>> {
    /// The tier carries a recovery node; report it, never parse it.
    Recovery(TierRecovery<'tree, 'source, T>),
    /// The tier is recovery-free; its typed parser may run.
    Healthy(HealthyTier<'tree, 'source, T>),
}

impl<'tree, 'source, T: BoundKind<'tree>> TierAdmission<'tree, 'source, T> {
    /// Decide a tier's state from tree-sitter's own `has_error` flag.
    pub fn admit(tier: SourceBound<'tree, 'source, T>) -> Self {
        if tier.raw_node().has_error() {
            Self::Recovery(TierRecovery(tier))
        } else {
            Self::Healthy(HealthyTier(tier))
        }
    }
}

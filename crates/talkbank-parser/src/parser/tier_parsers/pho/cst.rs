//! Source-bound CST decoding for `%pho` and `%mod` tiers.

use super::super::grouped_views::lower_pho_groups;
use crate::generated_views::{AsRawNode, PhoGroupsNode};
use crate::parser::tier_parsers::located::{HealthyTierEnvelope, located_envelope};
use talkbank_model::model::{PhoTier, PhoTierType, PhoWordError};
use talkbank_model::{ErrorSink, ParseOutcome};

/// Why a `%pho` or `%mod` tier node did not become a [`PhoTier`].
///
/// Either way the caller retains the tier's source line as the unparsed
/// variant: a tier is never built from part of a body, and no word is made
/// up to stand for text that could not be read.
#[derive(Debug)]
pub enum PhoTierFailure {
    /// The typed tree could not be read: a defect of the producer, reported
    /// as an internal error.
    Cst(crate::CstFailure),
    /// The tree was read, and its body is not a phonology body.
    Word,
}

impl From<crate::CstFailure> for PhoTierFailure {
    fn from(failure: crate::CstFailure) -> Self {
        Self::Cst(failure)
    }
}

impl From<PhoWordError> for PhoTierFailure {
    fn from(_: PhoWordError) -> Self {
        Self::Word
    }
}

impl PhoTierFailure {
    /// Report why the tier at `tier_node` is retained as unparsed source.
    ///
    /// A refused body gets the code and the message the other backend gives
    /// a `%pho` or `%mod` body it cannot parse, so the same line reads the
    /// same way through either parser.
    pub(crate) fn report(
        self,
        tier: PhoTierType,
        tier_node: tree_sitter::Node<'_>,
        source: &str,
        errors: &impl ErrorSink,
    ) {
        use talkbank_model::{DiagnosticLocation, ErrorCode, ErrorContext, ParseError};
        match self {
            Self::Cst(failure) => {
                crate::parser::typed_cst::report_cst_failure(tier_node, source, failure, errors);
            }
            Self::Word => {
                let span = crate::parser::node_span::span_of(tier_node);
                errors.report(ParseError::new(
                    ErrorCode::UnparsableContent,
                    DiagnosticLocation::new(span),
                    ErrorContext::new(source, span, tier_node.kind()),
                    tier.unreadable_body_message(),
                ));
            }
        }
    }
}

// The selected native envelope supplies both the source of the report and
// the body to decode. The same groups reader serves the direct PHO CST adapter.
macro_rules! healthy_phonology_tier {
    ($name:ident, $node:ident, $rule:ident, $prefix:ident, $kind:ident) => {
        located_envelope!($node, $rule, $prefix, PhoGroupsNode, pho_groups);

        pub(in crate::parser) fn $name<'tree, 'source>(
            selected: HealthyTierEnvelope<'tree, 'source, PhoGroupsNode<'tree>>,
            errors: &impl ErrorSink,
        ) -> ParseOutcome<PhoTier> {
            selected.lower(|body, source, span| match lower_pho_groups(body) {
                Ok(items) => ParseOutcome::Parsed(PhoTier::new(span, items)),
                Err(failure) => {
                    failure.report(
                        PhoTierType::$kind,
                        source.raw_node(),
                        source.source(),
                        errors,
                    );
                    ParseOutcome::Rejected
                }
            })
        }
    };
}

healthy_phonology_tier!(
    parse_healthy_pho_envelope,
    PhoDependentTierNode,
    pho_dependent_tier,
    pho_tier_prefix,
    Pho
);
healthy_phonology_tier!(
    parse_healthy_mod_envelope,
    ModDependentTierNode,
    mod_dependent_tier,
    mod_tier_prefix,
    Mod
);

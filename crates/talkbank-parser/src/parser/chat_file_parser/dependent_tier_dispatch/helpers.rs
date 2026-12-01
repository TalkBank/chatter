//! Shared helper routines for dependent-tier dispatch.
//!
//! CHAT reference anchors:
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

use crate::error::{DiagnosticLocation, ErrorCode, ErrorContext, ErrorSink, ParseError};
use crate::generated_views::{AsRawNode, SourceBound, SourceSlice, TextWithBulletsNode};
use crate::model::{NonEmptyStr, NonEmptyString, TextTier};
use crate::parser::node_span::span_of;
use crate::parser::tier_parsers::located::{FlatBody, LocatedFlatTier};
use crate::parser::tree_parsing::parser_helpers::analyze_dependent_tier_error_with_context;
use talkbank_model::ParseOutcome;

/// E330 at the tier: the typed walk arrived at the body slot and found no
/// content node there.
fn report_missing_content_node(tier: SourceSlice<'_, '_>, errors: &impl ErrorSink) {
    let tier_node = tier.raw_node();
    errors.report(ParseError::new(
        ErrorCode::TreeParsingError,
        DiagnosticLocation::new(span_of(tier_node)),
        ErrorContext::new(tier.source(), span_of(tier_node), "tier"),
        "Tier is missing content node",
    ));
}

/// Read a text tier's body when the grammar makes that body OPTIONAL.
///
/// The ten text-payload tiers (`%alt %coh %def %eng %err %fac %flo %gls %ort
/// %par`) gained optional bodies on 2026-08-15 with the E756 widening; every
/// other free-text tier followed on 2026-08-16. A tier
/// line with nothing after the separator is a real, invalid construct a file
/// can contain: before, it failed to parse and recovered as E602 "malformed
/// dependent tier header" while the re2c backend read the same file as VALID.
///
/// The empty case lowers to [`TextTier::empty`] rather than reporting from the
/// parse path, because recovery is not validity: the parser says what the file
/// contains and `DependentTier::empty_content_location` lets the validator judge
/// it. That also keeps the tier in the model, so the line survives a roundtrip.
///
/// `TextTier::empty` is called here and in the re2c converter's own lowering;
/// both are parsers saying what the file contains, which is what that
/// constructor's doc asks for.
pub(super) fn read_optional_tier_body_text<'tree, 'source>(
    location: impl Into<talkbank_model::Location>,
    tier: &LocatedFlatTier<'tree, 'source, TextWithBulletsNode<'tree>>,
    errors: &impl ErrorSink,
) -> ParseOutcome<TextTier> {
    // Defined over the raw reader rather than repeating its `match`, so the
    // absent-body policy (report nothing, return a
    // payload that says it is empty) is stated in exactly one place. Two copies
    // thirty lines apart would agree only by inspection.
    let location: talkbank_model::Location = location.into();
    read_optional_tier_body(tier, errors).map(|content| match content {
        Some(text) => TextTier::new(location, NonEmptyString::free_text(text).into()),
        None => TextTier::empty(location),
    })
}

/// Read a tier's body when the grammar makes that body OPTIONAL and the caller
/// builds its own model type from the raw text.
///
/// Sibling of [`read_optional_tier_body_text`], which owns [`TextTier`]
/// construction because all ten of its callers build the same type. The five
/// remaining free-text tiers (`%tim %modsyl %phosyl %phoaln %phoint`) each
/// lower their text differently: `%tim` classifies it into time segments, the
/// Phon tiers run their own fallible content parsers. So this returns the
/// question rather than an answer, and each caller says what an absent body
/// means IN ITS OWN TYPE (`TimTier::empty`, or the Phon tiers' empty word
/// lists), which is the state `DependentTier::empty_content_location` then reads.
///
/// `Parsed(None)` is an absent body, NOT a failure: the outer [`ParseOutcome`]
/// says whether the body could be read, the inner [`Option`] says whether there
/// was one to read. Collapsing the two would make an empty tier
/// indistinguishable from an unreadable one, and they get different diagnostics
/// (E756 versus a parse error).
pub(super) fn read_optional_tier_body<'tree, 'source>(
    tier: &LocatedFlatTier<'tree, 'source, TextWithBulletsNode<'tree>>,
    errors: &impl ErrorSink,
) -> ParseOutcome<Option<NonEmptyStr<'source>>> {
    match tier.body() {
        FlatBody::Present(body) => decode_body_text(tier.parent(), body, errors).map(Some),
        FlatBody::Absent => ParseOutcome::Parsed(None),
        FlatBody::Missing(node) | FlatBody::Error(node) => {
            errors.report(analyze_dependent_tier_error_with_context(
                node.raw_node(),
                node.source(),
                None,
            ));
            report_missing_content_node(tier.parent(), errors);
            ParseOutcome::Rejected
        }
    }
}

/// Decode a retained body slice; empty content reports at the tier-node span.
fn decode_body_text<'tree, 'source>(
    tier: SourceSlice<'tree, 'source>,
    body: SourceBound<'tree, 'source, TextWithBulletsNode<'tree>>,
    errors: &impl ErrorSink,
) -> ParseOutcome<NonEmptyStr<'source>> {
    match NonEmptyStr::new(body.text()) {
        Ok(content) => ParseOutcome::parsed(content),
        Err(_) => {
            let tier_node = tier.raw_node();
            errors.report(ParseError::new(
                ErrorCode::TreeParsingError,
                DiagnosticLocation::new(span_of(tier_node)),
                ErrorContext::new(tier.source(), span_of(tier_node), "tier"),
                "Tier has empty content",
            ));
            ParseOutcome::rejected()
        }
    }
}

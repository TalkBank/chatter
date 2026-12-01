//! Convert `main_tier` CST nodes into `MainTier` model values.
//!
//! Driven by the generated typed visitor. `extract_main_tier` yields the speaker
//! prefix slots (`star`, `speaker`, `colon`, `tab`) plus the `tier_body` slot;
//! `extract_tier_body` then yields the body/end slots (linkers, langcode,
//! contents, `utterance_end`) in a single pass. This replaces the previous
//! positional `idx`-cursor + `node.kind()` hand-walk and unifies what were
//! separate body and end re-walks. The `utterance_end` internals are decoded off
//! the generated visitor by `ending::parse_utterance_end` (task 3d, via
//! `extract_utterance_end`); the `contents` internals are still handed to the
//! existing `parse_main_tier_contents` (task 3c).
//!
//! CHAT reference anchors:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterance_Linkers>

use crate::error::{DiagnosticLocation, ErrorCode, ErrorContext, ErrorSink, ParseError, Span};
use crate::generated_views::{
    AsRawNode, MainTierNode, Placement, Recovery, SourceBound, SourceMember, SourceSlice,
    TierBodyNode,
};
use crate::model::{Linker, MainTier, Postcode, SpeakerCode, Terminator, UtteranceContent};

use super::super::content::{
    DisplacedStretches, Place, classify_main_tier_recovery, unreadable_item,
};
use crate::parser::node_span::span_of;
use crate::parser::tree_parsing::parser_helpers::surface_displaced_node;

use crate::parser::typed_cst::{report_admission, required_view_member};

mod body;
mod ending;
mod linkers;
mod prefix;

pub(in crate::parser) use body::{decode_language_precode, unreadable_ending};
pub(in crate::parser) use ending::{UtteranceEndTail, parse_final_codes, parse_tail_bullet};
pub(in crate::parser) use linkers::parse_linkers;

/// Evidence that conversion already emitted its rejection diagnostic.
/// Only the reporting transition constructs this value; a failed conversion
/// cannot return a diagnostic-free rejection to its consumers.
pub struct ReportedMainTierError {
    _private: (),
}

impl ReportedMainTierError {
    fn report(error: ParseError, errors: &impl ErrorSink) -> Self {
        errors.report(error);
        Self { _private: () }
    }
}

impl From<crate::parser::typed_cst::ReportedCstFailure> for ReportedMainTierError {
    fn from(_reported: crate::parser::typed_cst::ReportedCstFailure) -> Self {
        Self { _private: () }
    }
}

/// Project the prefix and body from the same source-owned main-tier walk.
/// Direct recovery after the tab belongs to the body's preceding content.
pub fn convert_main_tier_node<'tree>(
    typed: SourceBound<'tree, '_, MainTierNode<'tree>>,
    errors: &impl ErrorSink,
) -> Result<MainTier, ReportedMainTierError> {
    const RULE: &str = "main_tier";
    let view =
        crate::generated_views::main_tier::SourceView::of(typed).map_err(crate::CstFailure::from);
    let view = report_admission(view, typed.raw_node(), typed.source(), errors)?;
    let fields = view.body();
    let prefix = prefix::parse_prefix(
        view.walk().source(),
        fields.speaker(),
        fields.colon(),
        errors,
    );
    let tab_end = match fields.tab() {
        SourceMember::Present(tab) | SourceMember::Missing(tab) => tab.raw_node().end_byte(),
        SourceMember::Absent => typed.raw_node().start_byte(),
    };
    let mut leading = DisplacedStretches::none();
    for &(child, placement) in view.walk().children() {
        match placement {
            Placement::Listed(Recovery::Error) => {
                let node = child.raw_node();
                if node.start_byte() >= tab_end {
                    if let Some(stretch) = unreadable_item(node, child.source(), errors) {
                        leading.push(stretch, Place::AheadOfHead);
                    }
                } else {
                    errors.report(classify_main_tier_recovery(node, child.source()));
                }
            }
            Placement::Listed(Recovery::Unexpected) => {
                surface_displaced_node(child.language_node(), child.source(), RULE, errors);
            }
            Placement::Placed { .. } | Placement::Extra => {}
        }
    }
    let tier = report_admission(
        required_view_member::<TierBodyNode>(fields.tier_body(), RULE, "tier_body"),
        typed.raw_node(),
        typed.source(),
        errors,
    )
    .map_err(ReportedMainTierError::from)
    .and_then(|tier| {
        body::parse_tier_body(tier, leading, errors).map_err(ReportedMainTierError::from)
    });
    let prefix = prefix?;
    Ok(finish_main_tier(
        typed,
        prefix.speaker?,
        prefix.colon_end,
        tier?,
    ))
}

fn finish_main_tier<'tree, 'source>(
    typed: SourceBound<'tree, 'source, MainTierNode<'tree>>,
    speaker: prefix::ParsedSpeakerPrefix<'source>,
    colon_end: usize,
    tier: TierBodyData,
) -> MainTier {
    let (speaker, speaker_span) = speaker.into_parts();
    let node = typed.raw_node();
    let mut main = tier.into_main(
        talkbank_model::MainTierLocations {
            line: span_of(node).into(),
            speaker: speaker_span.into(),
            content: Span::new(colon_end, node.end_byte()).into(),
        },
        speaker,
    );
    main.content.close_unreadable_gaps(typed.source());
    main
}

/// Parsed prefix slice (`*`, speaker, `:`, tab).
pub(super) struct PrefixData<'source> {
    speaker: Result<prefix::ParsedSpeakerPrefix<'source>, ReportedMainTierError>,
    colon_end: usize,
}

/// Parsed `tier_body` payload: linkers, optional language code, content, and the
/// terminator / postcode / bullet tail.
///
/// Unifies what were previously separate `BodyData` (linkers / langcode /
/// content) and `EndData` (terminator / postcodes / bullet) values, now that a
/// single `extract_tier_body` call yields every tier-body slot.
pub(in crate::parser) struct TierBodyData {
    pub linkers: Vec<Linker>,
    /// The `[- code]` precode with its location, when one parsed.
    pub language_code: Option<talkbank_model::model::LanguagePrecode>,
    pub content: Vec<UtteranceContent>,
    pub terminator: Option<Terminator>,
    pub postcodes: Vec<Postcode>,
    pub bullet: Option<talkbank_model::BulletState>,
    /// The tier's ending from the first stretch the grammar could not read
    /// in or past it, when there is one.
    pub unreadable_ending: Option<talkbank_model::UnreadableContent>,
}

impl TierBodyData {
    pub(in crate::parser) fn into_main(
        self,
        locations: talkbank_model::MainTierLocations,
        speaker: SpeakerCode,
    ) -> MainTier {
        let mut main = MainTier::new(locations, speaker, self.content, self.terminator)
            .with_linkers(self.linkers)
            .with_postcodes(self.postcodes);
        if let Some(precode) = self.language_code {
            main = main.with_language_code(precode);
        }
        // The grammar-owned terminal slot takes precedence over a content tail.
        if let Some(bullet) = self.bullet {
            main = main.with_bullet(bullet);
        }
        main.content.extract_terminal_bullet();
        match self.unreadable_ending {
            Some(ending) => main.with_unreadable_ending(ending),
            None => main,
        }
    }
}

/// Report a required-child omission, located on the carrier node.
///
/// The admitted carrier owns both the node range and its complete parse source.
/// A caller cannot pair a document-absolute range with a local tier substring.
/// This is a reporting boundary, not proof that a required child can be absent.
pub(super) fn report_missing_child(
    carrier: SourceSlice<'_, '_>,
    errors: &impl ErrorSink,
    code: ErrorCode,
    message: &str,
) -> ReportedMainTierError {
    let range = carrier.raw_node().byte_range();
    ReportedMainTierError::report(
        ParseError::new(
            code,
            DiagnosticLocation::from_offsets(range.start, range.end),
            ErrorContext::new(
                carrier.source(),
                talkbank_model::Span::new(range.start, range.end),
                "",
            ),
            message,
        ),
        errors,
    )
}

#[cfg(test)]
mod diagnostic_source_tests {
    use super::*;
    use crate::generated_views::TierBodyNode;
    use crate::{TreeSitterParser, error::ErrorCollector};

    /// Exercise the reporter boundary with real owned carriers, not a claim
    /// that valid reference syntax reaches missing-child recovery.
    /// Guards: Diagnostic context retains complete document coordinates.
    /// Kind: boundary
    /// Not a type: SourceBound and selected range admission retain the exact native tree, readable
    ///   slices and structured choices through lowering. Eight actual main-tier and body carriers
    ///   must preserve whole-source context and absolute ranges when reporting a missing child.
    /// State: [native-parser-embedded-bytes]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn diagnostic_source_owner_retains_document_coordinates() {
        let source = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../corpus/reference/content/terminators-standard.cha"
        ));
        let parser = TreeSitterParser::new().expect("grammar");
        let parsed = parser.parse_source(source).expect("tree");
        let root = parsed.root().expect("owned root");
        let mut checked = 0;
        for carrier in root.descendants() {
            let carrier = carrier.expect("owned descendant");
            if carrier.typed::<MainTierNode>().is_none()
                && carrier.typed::<TierBodyNode>().is_none()
            {
                continue;
            }
            let errors = ErrorCollector::new();
            report_missing_child(
                carrier,
                &errors,
                ErrorCode::MissingTerminator,
                "boundary control",
            );
            let diagnostics = errors.into_vec();
            assert_eq!(diagnostics.len(), 1);
            let error = &diagnostics[0];
            let range = carrier.raw_node().byte_range();
            assert!(range.start > 0);
            let context = error.context.as_ref().expect("context");
            assert_eq!(context.source_text, source);
            assert_eq!(context.span, Span::new(range.start, range.end));
            assert_eq!(
                error.location.span().expect("located diagnostic"),
                context.span
            );
            assert_eq!(context.source_text.get(range), Some(carrier.text()));
            checked += 1;
        }
        assert_eq!(checked, 8, "four main-tier and four body carriers");
    }

    /// Guards: Fragment diagnostics remain within the original caller extent.
    /// Kind: boundary
    /// Not a type: SourceBound and selected range admission retain the exact native tree, readable
    ///   slices and structured choices through lowering. Four real fragment parses and the E312
    ///   rejection must keep every located diagnostic inside the original input bytes.
    /// State: [native-parser-embedded-bytes]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn diagnostic_source_owner_preserves_fragment_extent() {
        let valid = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../corpus/reference/content/terminators-standard.cha"
        ));
        let parser = TreeSitterParser::new().expect("grammar");
        let mut checked = 0;
        for input in valid.lines().filter(|line| line.starts_with('*')) {
            let tier = crate::api::fragment_result(|errors| {
                talkbank_model::ChatParser::parse_main_tier(&parser, input, 0, errors)
            })
            .expect("reference fragment");
            assert_eq!(tier.location.span().expect("located").end(), input.len());
            assert!(tier.content.location.span().expect("located").end() <= input.len());
            checked += 1;
        }
        assert_eq!(checked, 4);
        let invalid = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../spec/rules/E316/an-opening-bracket-inside-a-scoped-group.cha"
        ));
        let input = invalid
            .lines()
            .find(|line| line.starts_with('*'))
            .expect("main tier");
        let errors = crate::api::fragment_result(|errors| {
            talkbank_model::ChatParser::parse_main_tier(&parser, input, 0, errors)
        })
        .expect_err("authored invalid fragment");
        assert!(!errors.is_empty());
        for error in &errors.errors {
            assert!(error.location.span().expect("located diagnostic").end() <= input.len());
            if let Some(context) = &error.context {
                assert_eq!(context.source_text, input);
                assert!(context.span.end() <= input.len());
            }
        }
    }
}

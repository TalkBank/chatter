//! Parse utterance CST nodes into model utterances with per-tier recovery records.
//!
//! This file is the bridge between raw utterance CST and `model::Utterance`.
//! It performs three critical tasks:
//! 1. Builds the main tier from CST.
//! 2. Dispatches each dependent tier to typed parsers.
//! 3. Records each recovery on the tier it lowered, or on the main tier for
//!    content no tier holds, and finishes the utterance inside the parse.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Morphological_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Word_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#GrammaticalRelations_Tier>

use super::chat_file::tier_plan::{TierRoute, TierRouting};
use super::chat_file::word_timing_plan::{LoweredUtterance, PlacedTier};
use super::dependent_tier_dispatch::lower_dependent_tier;
use crate::error::{DiagnosticLocation, ErrorCode, ErrorSink, ParseError};
use crate::generated_views::{
    AsRawNode, DependentTierChoice, MainTierNode, Placement, Recovery, SourceBound, SourceMember,
    UtteranceNode, Verdict,
};
use crate::model::{MainTier, Utterance};
use crate::node_types::UTTERANCE;
use crate::parser::node_span::span_of;
use crate::parser::terminal_main_tier::{FlattenedMainTier, refused_last_line};
use crate::parser::tier_parsers::standard_tier::standard_tier_of;
use crate::parser::tree_parsing::helpers::ReadableRecovery;
use crate::parser::tree_parsing::main_tier::structure::convert_main_tier_node;
use crate::parser::tree_parsing::parser_helpers::surface_displaced_node;
use crate::parser::typed_cst::Classified;
use crate::parser::typed_cst::{CstFailure, report_cst_failure};
use talkbank_model::generated::dependent_tier_labels::StandardDependentTierKind;
use talkbank_model::model::DependentLowering;
use talkbank_model::{
    FunnelSink, ParseOutcome, RecoveryFinding, TierFindings, UnheldRecovery, UnreadableLastLine,
};
use tree_sitter::TreeCursor;

/// Builds one `Utterance` from a CST utterance subtree and attaches dependent tiers.
///
/// The parser keeps going after local tier failures, reports every error through
/// `errors`, and records each recovery on the tier it lowered (or, for content
/// no tier holds, on the utterance), so downstream alignment logic can treat
/// this utterance conservatively. The entry point consumes the document
/// owner's source association; callers cannot supply a separate source string.
/// Internal leaf adapters still receive this same source while their generated
/// field projections are migrated. Recovery states are not removed by binding.
pub fn parse_utterance_node<'tree, P: TierRouting>(
    typed: SourceBound<'tree, '_, UtteranceNode<'tree>>,
    errors: &impl FunnelSink,
    routing: &mut P,
    cursor: &mut TreeCursor<'tree>,
) -> ParseOutcome<LoweredUtterance<P::Deferred>> {
    match lower_utterance_view(typed, errors, routing, cursor) {
        Ok(outcome) => outcome,
        Err(fault) => {
            report_cst_failure(typed.raw_node(), fault, errors);
            ParseOutcome::Rejected
        }
    }
}

/// The placed walk retains both selected tiers and native ERROR children in
/// source order. A dependent may attach only after a main tier is built.
fn lower_utterance_view<'tree, P: TierRouting>(
    typed: SourceBound<'tree, '_, UtteranceNode<'tree>>,
    errors: &impl FunnelSink,
    routing: &mut P,
    cursor: &mut TreeCursor<'tree>,
) -> Result<ParseOutcome<LoweredUtterance<P::Deferred>>, CstFailure> {
    let view = crate::generated_views::utterance::SourceView::of(typed, cursor)
        .map_err(crate::CstFailure::from)?;
    if view.walk().verdict() == Verdict::Disagrees && !typed.raw_node().has_error() {
        return Err(CstFailure::DeterministicRuleMismatch { rule: UTTERANCE });
    }
    let main = match view.body().main_tier() {
        SourceMember::Present(child) => Some(child),
        SourceMember::Missing(child) => {
            surface_displaced_node(child.language_node(), child.source(), UTTERANCE, errors);
            None
        }
        SourceMember::Absent => None,
    };
    let mut utterance = None;
    for &(child, placement) in view.walk().children() {
        match placement {
            Placement::Placed { .. }
                if main.is_some_and(|main| main.raw_node() == child.raw_node()) =>
            {
                let main = child
                    .typed::<MainTierNode>()
                    .ok_or(CstFailure::DeterministicRuleMismatch { rule: UTTERANCE })?;
                let refused = refused_last_line(main.raw_node(), main.source());
                utterance = build_main_tier_from_node(main, errors, refused, cursor);
            }
            Placement::Placed { .. } if !child.raw_node().is_missing() => {
                let tier = Classified::<DependentTierChoice>::of(child)
                    .ok_or(CstFailure::DeterministicRuleMismatch { rule: UTTERANCE })?;
                utterance = attach_bound_tier(utterance, tier, errors, routing, cursor);
            }
            Placement::Listed(Recovery::Error) => {
                let reported =
                    handle_readable_utterance_error(ReadableRecovery::from_bound(child), errors);
                record_unheld(&mut utterance, reported);
            }
            Placement::Listed(Recovery::Unexpected) => {
                surface_displaced_node(child.language_node(), child.source(), UTTERANCE, errors);
            }
            Placement::Placed { .. } | Placement::Extra => {}
        }
    }
    Ok(match utterance {
        Some(utterance) => ParseOutcome::Parsed(utterance.into_lowered()),
        None => ParseOutcome::Rejected,
    })
}

/// Record a recovery in content of the utterance no tier holds, with the
/// finding its report gave (`reported`). With no main tier the utterance is
/// rejected, and the recovery goes with it.
fn record_unheld<D>(
    builder: &mut Option<UtteranceUnderConstruction<D>>,
    reported: Option<(UnheldRecovery, RecoveryFinding)>,
) {
    if let (Some(builder), Some((recovery, reported))) = (builder.as_mut(), reported) {
        builder.tiers.record_unheld(recovery, reported);
    }
}

/// Recover a main tier left at the end of the input as one CST node.
/// `refused` is its line when E321's rule refuses it.
pub(super) fn recover_wrapped_main_tier<'tree>(
    main: SourceBound<'tree, '_, MainTierNode<'tree>>,
    errors: &impl FunnelSink,
    refused: Option<UnreadableLastLine>,
    cursor: &mut TreeCursor<'tree>,
) -> ParseOutcome<Utterance> {
    recover_terminal_main_tier(errors, refused, |sink| {
        convert_main_tier_node(main, sink, cursor)
    })
}

/// Recover a main tier left at the end of the input as sibling nodes.
/// `refused` is its line when E321's rule refuses it.
pub(super) fn recover_flattened_main_tier<'tree>(
    main: FlattenedMainTier<'tree, '_>,
    errors: &impl FunnelSink,
    refused: Option<UnreadableLastLine>,
    cursor: &mut TreeCursor<'tree>,
) -> ParseOutcome<Utterance> {
    recover_terminal_main_tier(errors, refused, |sink| main.lower(sink, cursor))
}

/// Recover a main tier at document EOF through the ordinary utterance
/// builder, finished inside the parse.
fn recover_terminal_main_tier<E, S: FunnelSink>(
    errors: &S,
    refused: Option<UnreadableLastLine>,
    lower: impl FnOnce(&TierFindings<'_, S>) -> Result<MainTier, E>,
) -> ParseOutcome<Utterance> {
    match build_main_tier::<std::convert::Infallible, _, _>(errors, refused, lower) {
        Some(utterance) => ParseOutcome::parsed(errors.funnel().finish_utterance(utterance.tiers)),
        None => ParseOutcome::rejected(),
    }
}

/// Build the main tier from its CST node, and with it the only thing a
/// dependent tier can attach to.
///
/// The shared builder reports diagnostics and records main-tier damage
/// on the main tier.
/// Dependents can attach only after it constructs an utterance.
fn build_main_tier_from_node<'tree, D>(
    typed: SourceBound<'tree, '_, MainTierNode<'tree>>,
    errors: &impl ErrorSink,
    refused: Option<UnreadableLastLine>,
    cursor: &mut TreeCursor<'tree>,
) -> Option<UtteranceUnderConstruction<D>> {
    build_main_tier(errors, refused, |sink| {
        convert_main_tier_node(typed, sink, cursor)
    })
}

/// Lower a main tier and record its findings. When E321's rule refuses its line
/// (`refused`), report that line's one diagnostic instead, as re2c does,
/// and keep no utterance, so no record either.
fn build_main_tier<D, E, S: ErrorSink>(
    errors: &S,
    refused: Option<UnreadableLastLine>,
    lower: impl FnOnce(&TierFindings<'_, S>) -> Result<MainTier, E>,
) -> Option<UtteranceUnderConstruction<D>> {
    if let Some(line) = refused {
        errors.report(line.diagnostic());
        return None;
    }
    let findings = TierFindings::new(errors);
    let lowered = lower(&findings);
    let lowering = findings.finish();
    // A failed lowering keeps no utterance, so what it reported goes with it.
    lowered.ok().map(|mut main_tier| {
        main_tier.record_parse(lowering);
        UtteranceUnderConstruction {
            tiers: talkbank_model::LoweredTiers::new(main_tier),
            words: Vec::new(),
        }
    })
}

/// An utterance whose MAIN TIER has been built.
///
/// Only [`build_main_tier`] produces one, and it is the only thing a
/// dependent tier can attach to, so "attach a dependent tier before the main
/// tier exists" has no signature to travel through. That ordering used to be
/// stated in two prose paragraphs ("processed FIRST so it is built before any
/// dependent tier is attached", "only once a main tier has been built") and
/// pinned by a characterization test.
///
/// It is also why [`attach_bound_tier`] takes the utterance BY VALUE
/// and returns it. The previous `&mut Option<Utterance>` was `take()`n and put
/// back around the attach, so `Option` carried two meanings at once, "no main
/// tier" and "currently borrowed out", and any early return added inside that
/// window would have dropped the utterance and rejected the whole line with no
/// diagnostic saying so.
struct UtteranceUnderConstruction<D> {
    tiers: talkbank_model::LoweredTiers,
    words: Vec<PlacedTier<D>>,
}
impl<D> UtteranceUnderConstruction<D> {
    fn defer(&mut self, tier: D) {
        let placed = PlacedTier::after(&self.tiers, &self.words, tier);
        self.words.push(placed);
    }
    fn into_lowered(self) -> LoweredUtterance<D> {
        LoweredUtterance {
            tiers: self.tiers,
            words: self.words,
        }
    }
}

/// Route one attached tier with the source and concrete kind selected by
/// the same utterance walk.
fn attach_bound_tier<'tree, P: TierRouting>(
    utterance: Option<UtteranceUnderConstruction<P::Deferred>>,
    tier: Classified<'tree, '_, DependentTierChoice<'tree>>,
    errors: &impl FunnelSink,
    routing: &mut P,
    cursor: &mut TreeCursor<'tree>,
) -> Option<UtteranceUnderConstruction<P::Deferred>> {
    // Removed and deferred content never enters the retained model or its
    // parse health. Unclassified recovery never reaches this concrete
    // source-bound choice.
    let choice = tier.kind();
    match routing.route(choice, cursor) {
        TierRoute::Removed => return utterance,
        TierRoute::Deferred(tier) => {
            // With no main tier the utterance is rejected, and every tier it
            // held goes with it, deferred or not.
            return utterance.map(|mut builder| {
                builder.defer(tier);
                builder
            });
        }
        TierRoute::Lower => {}
    }
    // The tier's own recovery nodes are reported by the typed dispatch below
    // (each tier kind's `report_tier_parse_error`, and the tier parser's own
    // diagnostics), and whatever no region reports, the whole-tree backstop
    // does. Until 2026-09-08 this function walked the tier's children first
    // and reported every ERROR and MISSING node itself, so a `%wor` line with
    // an unparsable word carried the same E316 twice, at the same span. With
    // no main tier to attach to, the backstop is the reporter.
    //
    // A Phon companion whose BODY the Phon grammar refuses reports nothing
    // here: the shared model keeps the typed refusal in the recovery variant,
    // validation reports the rule in the specification's order, and that
    // variant withdraws its own tier's alignment trust. So "this tier's parse
    // reported an error" means recovery damage in this line and nothing else.
    let UtteranceUnderConstruction { mut tiers, words } = utterance?;
    let standard_tier = standard_tier(choice);
    let findings = TierFindings::new(errors);
    let lowered = lower_dependent_tier(tier, &findings, cursor);
    let region = span_of(choice.raw_node());
    // A refused line carries the finding of the error its lowering reported
    // for it (a tool failure when it had nothing to report), so the drop
    // records it by type.
    let lowered = match lowered {
        Ok(entry) => DependentLowering::Kept {
            entry,
            parse: findings.finish(),
        },
        Err(reported) => DependentLowering::Dropped {
            kind: standard_tier,
            region,
            reported,
        },
    };
    // A kept tier records its own damage, in its own domain; custom and
    // unsupported tiers have none, so theirs is recorded with no domain,
    // never dropped. A dropped tier's damage is recorded in its domain at
    // its line, so the sweep places an error there on that record alone.
    tiers.attach_lowered(lowered);

    Some(UtteranceUnderConstruction { tiers, words })
}

/// Report and retain the placed source of an utterance ERROR whose bytes
/// belong to no typed tier.
fn handle_readable_utterance_error(
    recovery: ReadableRecovery<'_, '_>,
    errors: &impl ErrorSink,
) -> Option<(UnheldRecovery, RecoveryFinding)> {
    let error_node = recovery.node();
    let error_start = error_node.start_byte();
    let error_end = error_node.end_byte();
    let error_text = recovery.text();
    let stretch = talkbank_model::Span::new(error_start, error_end);

    RecoveryFinding::report(
        errors,
        ParseError::new(
            ErrorCode::UnrecognizedUtteranceError,
            DiagnosticLocation::from_offsets(error_start, error_end),
            format!(
                "Unrecognized ERROR node in utterance: {}",
                match error_text.lines().next() {
                    Some(line) => line,
                    None => error_text,
                }
            ),
        ),
    )
    .map(|reported| (UnheldRecovery::Utterance(stretch), reported))
}

/// The standard tier a typed dependent-tier choice is, as the shared model
/// names tiers, or `None` for a tier that is none: a custom `%x` tier (which
/// never acquires a standard tier's meaning, whatever its label: `%xmod` is
/// not model phonology) and the grammar's catch-all for any other label.
/// The two are one answer here because the only question asked is which
/// alignment domain the tier's damage belongs to, and neither has one.
///
/// The tier arrives already classified as a [`DependentTierChoice`] variant,
/// so this is an exhaustive typed match with no catch-all and no label text.
/// Each standard arm reads the kind from the node type it holds
/// ([`standard_tier_of`], whose table is the one statement of which node is
/// which tier), so no arm can name another tier's kind. Everything that
/// follows from the kind (the alignment domain its damage belongs to, above
/// all) is the model's answer.
fn standard_tier<'tree>(
    choice: DependentTierChoice<'tree, crate::generated_views::Bound<'_>>,
) -> Option<StandardDependentTierKind> {
    use DependentTierChoice as C;
    Some(match choice {
        C::MorDependentTier(n) => standard_tier_of(n),
        C::GraDependentTier(n) => standard_tier_of(n),
        C::PhoDependentTier(n) => standard_tier_of(n),
        C::ModDependentTier(n) => standard_tier_of(n),
        C::WorDependentTier(n) => standard_tier_of(n),
        C::SinDependentTier(n) => standard_tier_of(n),
        C::ModsylDependentTier(n) => standard_tier_of(n),
        C::PhosylDependentTier(n) => standard_tier_of(n),
        C::PhoalnDependentTier(n) => standard_tier_of(n),
        C::PhointDependentTier(n) => standard_tier_of(n),
        C::ActDependentTier(n) => standard_tier_of(n),
        C::AddDependentTier(n) => standard_tier_of(n),
        C::AltDependentTier(n) => standard_tier_of(n),
        C::CodDependentTier(n) => standard_tier_of(n),
        C::CohDependentTier(n) => standard_tier_of(n),
        C::ComDependentTier(n) => standard_tier_of(n),
        C::DefDependentTier(n) => standard_tier_of(n),
        C::EngDependentTier(n) => standard_tier_of(n),
        C::ErrDependentTier(n) => standard_tier_of(n),
        C::ExpDependentTier(n) => standard_tier_of(n),
        C::FacDependentTier(n) => standard_tier_of(n),
        C::FloDependentTier(n) => standard_tier_of(n),
        C::GlsDependentTier(n) => standard_tier_of(n),
        C::GpxDependentTier(n) => standard_tier_of(n),
        C::IntDependentTier(n) => standard_tier_of(n),
        C::OrtDependentTier(n) => standard_tier_of(n),
        C::ParDependentTier(n) => standard_tier_of(n),
        C::SitDependentTier(n) => standard_tier_of(n),
        C::SpaDependentTier(n) => standard_tier_of(n),
        C::TimDependentTier(n) => standard_tier_of(n),
        C::XDependentTier(_) | C::UnsupportedDependentTier(_) => return None,
    })
}

#[cfg(test)]
mod tests {
    use crate::TreeSitterParser;
    use crate::generated_views::AsRawNode;

    /// Direct recovery-boundary test using real ERROR nodes; this does not
    /// claim that the fixture routes through an utterance slot in production.
    /// Guards: Bound unclosed-bracket recovery reports once, as an error, and gives the unheld record
    ///   of exactly the stretch's bytes, which on an utterance withdraws every trust domain.
    /// Kind: contract
    /// Not a type: SourceBound and ReadableRecovery retain the exact producing tree and admitted
    ///   source ranges before model lowering. The real E312 native ERROR must remain source-owned,
    ///   and only reading the native node shows the region the record carries is the node's.
    /// State: [native-tree-identity]
    /// Concurrency: [native-tree-isolation]
    #[test]
    fn bound_utterance_recovery_retains_ownership_and_conservative_taint() {
        use super::{ReadableRecovery, UnheldRecovery, handle_readable_utterance_error};
        use crate::error::{ErrorCode, ErrorCollector};
        use talkbank_model::model::{MainTier, MainTierLocations, RecoveryRecord, Terminator};
        let source = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../spec/rules/E316/an-opening-bracket-inside-a-scoped-group.cha"
        ));
        let parser = TreeSitterParser::new().expect("grammar");
        let parsed = parser.parse_source(source).expect("parse");
        let mut witnessed = false;
        for region in parsed.root().expect("root").descendants() {
            let region = region.expect("readable descendant");
            let node = region.raw_node();
            if !node.is_error() {
                continue;
            }
            // The readable side of this same recovery boundary preserves its
            // utterance-specific diagnostic and conservatively taints all domains.
            let errors = ErrorCollector::new();
            let reported =
                handle_readable_utterance_error(ReadableRecovery::from_bound(region), &errors);
            let diagnostics = errors.into_vec();
            assert_eq!(diagnostics.len(), 1);
            assert_eq!(diagnostics[0].code, ErrorCode::UnrecognizedUtteranceError);
            let (recovery, finding) = reported.expect("an error report gives the unheld record");
            // The record names the stretch itself, so the sweep places an
            // error there on it.
            assert_eq!(
                recovery,
                UnheldRecovery::Utterance(crate::parser::node_span::span_of(node))
            );
            // Conservative: content no tier holds withdraws every domain.
            let mut tiers = talkbank_model::LoweredTiers::new(MainTier::new(
                MainTierLocations::UNLOCATED,
                "CHI",
                Vec::new(),
                Terminator::Period {
                    location: talkbank_model::Location::Unlocated,
                },
            ));
            tiers.record_unheld(recovery, finding);
            assert_eq!(
                tiers.main.recovery(),
                Some(RecoveryRecord::vouching_nothing())
            );
            witnessed = true;
        }
        assert!(
            witnessed,
            "retained bracket fixture must supply a real ERROR"
        );
    }

    /// Guards: Main-tier lowering retains speaker and content coordinates.
    /// Kind: boundary
    /// Not a type: SourceBound retains the actual tree and prefix admission retains the speaker
    ///   slice and colon end. Actual Tree-sitter nodes from the linker reference must lower to the
    ///   speaker bytes and content boundary in their own input.
    /// State: [native-tree-identity]
    /// Concurrency: [native-tree-isolation]
    #[test]
    fn main_tier_construction_places_the_speaker_and_content() {
        use super::{MainTierNode, build_main_tier_from_node};
        use crate::error::ErrorCollector;
        let source = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../corpus/reference/content/linkers-multiple.cha"
        ));
        let parser = TreeSitterParser::new().expect("grammar");
        let parsed = parser.parse_source(source).expect("parse");
        let mut witnessed = 0;
        for region in parsed.root().expect("root").descendants() {
            let region = region.expect("readable descendant");
            let node = region.raw_node();
            let Some(bound) = region.typed::<MainTierNode>() else {
                continue;
            };
            let errors = ErrorCollector::new();
            let (expected_speaker, _) = bound.text()[1..].split_once(':').expect("authored prefix");
            let mut cursor = region.raw_node().walk();
            let utterance = build_main_tier_from_node::<std::convert::Infallible>(
                bound,
                &errors,
                None,
                &mut cursor,
            )
            .expect("admitted main tier");
            let main = &utterance.tiers.main;
            let speaker = main.speaker_location.span().expect("source speaker");
            let content = main.content.location.span().expect("source content");
            assert_eq!(main.speaker.as_str(), expected_speaker);
            assert_eq!(source.get(speaker.to_range()), Some(expected_speaker));
            assert_eq!(
                content.start(),
                node.start_byte() + expected_speaker.len() + 2
            );
            assert!(main.recovery().is_none());
            assert!(errors.into_vec().is_empty());
            witnessed += 1;
        }
        assert!(witnessed > 0);
    }
}

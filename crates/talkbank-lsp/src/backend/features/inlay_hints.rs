//! Inlay hint annotations for alignment mismatches near `%mor`/`%gra`.
//!
//! Generates inline annotations that the editor renders alongside the source
//! text, surfacing alignment count mismatches (e.g. 3 main-tier words vs 4
//! `%mor` items) without requiring the user to hover or run a separate command.
//! Each hint carries a tooltip explaining the mismatch.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

use tower_lsp::lsp_types::*;

use crate::backend::utils::LineIndex;

/// Only positions inside the requested half-open range may become wire hints.
struct ScopedHintPosition(Position);

/// The immutable source, its index and the requested viewport travel together.
struct HintScope<'source> {
    index: LineIndex<'source>,
    range: Range,
}

impl<'source> HintScope<'source> {
    fn new(index: LineIndex<'source>, range: Range) -> Self {
        Self { index, range }
    }

    fn tier_end(&self, span: talkbank_model::Span) -> Option<ScopedHintPosition> {
        let tier = self.index.source().get(span.to_range())?;
        // Tier locations may include a physical line ending. The annotation
        // belongs beside that tier's text, not at the next line's column zero.
        let end = span.start() + tier.trim_end_matches(['\r', '\n']).len();
        let (position, _) = self.index.exact_position_and_line(end)?;
        (self.range.start <= position && position < self.range.end)
            .then_some(ScopedHintPosition(position))
    }
}

/// Produce a hint for each visible MOR or GRA alignment mismatch, using the
/// canonical `talkbank-model` alignment result as the
/// single source of truth for what counts as a mismatch.
///
/// The LSP never does its own tier counting: the canonical validator already
/// understands clitic expansion (`it's` → two `%gra` indices but one joined
/// `%mor` token), terminator matching, and other domain subtleties, and it
/// stores its verdict on `utterance.alignments()`. If the verdict is
/// `is_error_free()`, no hint is emitted, otherwise the hint surfaces the
/// canonical pair counts that the model itself used.
pub(crate) fn generate_alignment_hints(
    analysis: &crate::backend::diagnostics::DocumentAnalysis,
    range: Range,
) -> Vec<InlayHint> {
    let chat_file = analysis.document();
    let mut hints = Vec::new();
    let scope = HintScope::new(analysis.line_index(), range);

    for utterance in chat_file.utterances() {
        let Some(alignments) = utterance.alignments() else {
            continue;
        };

        if let Some(mor_result) = alignments.mor.as_ref()
            && !mor_result.is_error_free()
            && let Some(main_span) = utterance.main.location.span()
            && let Some(position) = scope.tier_end(main_span)
        {
            let counts = mor_result.cardinality();
            hints.push(alignment_hint(
                position,
                format!(
                    " [alignment: {} main ↔ {} mor]",
                    counts.main_words(),
                    counts.mor_items()
                ),
                "Main tier and %mor tier do not align. See the diagnostic for details.",
            ));
        }

        if let Some(gra_result) = alignments.gra.as_ref()
            && !gra_result.is_error_free()
            && let Some(gra_tier) = utterance.gra_tier()
            && let Some(gra_span) = gra_tier.location.span()
            && let Some(position) = scope.tier_end(gra_span)
        {
            let cardinality = gra_result.cardinality();
            hints.push(alignment_hint(
                position,
                format!(
                    " [alignment: {} gra ↔ {} mor]",
                    cardinality.gra_relations(),
                    cardinality.mor_chunks()
                ),
                "%gra relations and %mor chunks do not align. See the diagnostic for details.",
            ));
        }
    }

    hints
}

/// Build an inlay hint at `position` with the given inline label and tooltip.
/// Centralised so both the `%mor` and `%gra` branches emit visually identical
/// hints.
fn alignment_hint(position: ScopedHintPosition, label: String, tooltip: &str) -> InlayHint {
    InlayHint {
        position: position.0,
        label: InlayHintLabel::String(label),
        kind: Some(InlayHintKind::PARAMETER),
        text_edits: None,
        tooltip: Some(InlayHintTooltip::String(tooltip.to_string())),
        padding_left: Some(true),
        padding_right: None,
        data: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_fixtures::document_analysis;

    /// Guards: Source-owned hints preserve actual mismatch counts, clitic expansion and viewport admission.
    /// Kind: boundary
    /// Not a type: DocumentAnalysis couples source, native model and completed alignment. HintScope
    ///   issues only exact half-open viewport positions. The retained source cases still determine
    ///   wire labels: three main words versus two MOR entries, accepted clitic-expanded GRA chunks,
    ///   and a real mismatch withheld from a header-only viewport. A no-hint aligned control and
    ///   positive mismatch control keep suppression from concealing an absent renderer.
    /// State: One real native analysis per source is required to observe the parser and model's
    ///   actual alignment results. All full and narrow viewport projections reuse that owner.
    /// Concurrency: Each case owns its parser outcome and source, with no files, editor or sleeps.
    #[test]
    fn source_owned_hint_contracts_share_completed_alignment_and_geometry() {
        enum Expected {
            Aligned,
            MorMismatch,
            Clitic,
            Outside,
        }
        for (source, expected) in [
            (
                "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Child\n@ID:\teng|corpus|CHI|||||Child|||\n*CHI:\thello world .\n%mor:\tn|hello n|world .\n@End\n",
                Expected::Aligned,
            ),
            (
                "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Child\n@ID:\teng|corpus|CHI|||||Child|||\n*CHI:\thello big world .\n%mor:\tn|hello n|world .\n@End\n",
                Expected::MorMismatch,
            ),
            (
                "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Child\n@ID:\teng|corpus|CHI|3;00.||||Child|||\n*CHI:\tit's I want cookies .\n%mor:\tpron|it~aux|be-Fin-Ind-Pres-S3 pron|I-Prs-Nom-S1 verb|want-Fin-Ind-Pres noun|cookie-Plur .\n%gra:\t1|4|NSUBJ 2|1|AUX 3|4|NSUBJ 4|0|ROOT 5|4|OBJ 6|4|PUNCT\n@End\n",
                Expected::Clitic,
            ),
            (
                "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Child\n@ID:\teng|corpus|CHI|||||Child|||\n*CHI:\thello world .\n%mor:\tn|hello n|world adj|big .\n@End\n",
                Expected::Outside,
            ),
        ] {
            let analysis =
                document_analysis(&Url::parse("file:///hint-source.cha").unwrap(), source);
            let full = generate_alignment_hints(
                &analysis,
                Range::new(Position::new(0, 0), Position::new(1000, 0)),
            );
            match expected {
                Expected::Aligned => assert!(full.is_empty()),
                Expected::MorMismatch => {
                    assert_eq!(full.len(), 1);
                    let InlayHintLabel::String(label) = &full[0].label else {
                        panic!("string count label");
                    };
                    assert!(label.contains("3 main") && label.contains("2 mor"));
                }
                Expected::Clitic => {
                    assert!(full.iter().all(|hint| match &hint.label {
                        InlayHintLabel::String(label) =>
                            !(label.contains("gra") && label.contains("mor")),
                        InlayHintLabel::LabelParts(_) => true,
                    }));
                }
                Expected::Outside => assert!(
                    !full.is_empty(),
                    "the narrow control must contain a real hidden mismatch"
                ),
            }
            assert!(
                generate_alignment_hints(
                    &analysis,
                    Range::new(Position::new(0, 0), Position::new(1, 0))
                )
                .is_empty()
            );
        }
    }
}

#![deny(clippy::wildcard_enum_match_arm)]

//! Alignment sidecar document builder.
//!
//! Produces a JSON sidecar describing per-utterance alignment data
//! (main-tier words, `%mor`/`%gra` links, timing) for the VS Code extension's
//! alignment visualization panel.

use crate::backend::documents::AnalyzedRevision;
use talkbank_model::Span;
use talkbank_model::alignment::helpers::visit_mor_positions;
use talkbank_model::model::WriteChat;
use tower_lsp::lsp_types::*;

use crate::backend::utils;

// ---------------------------------------------------------------------------
// Sidecar types
// ---------------------------------------------------------------------------

mod wire;
use wire::*;

// ---------------------------------------------------------------------------
// Builder
// ---------------------------------------------------------------------------

pub(crate) fn build_alignment_sidecar(document: &AnalyzedRevision) -> AlignmentSidecarDocument {
    let index = document.line_index();
    let utterances = document
        .file()
        .utterances()
        .enumerate()
        .map(|(utterance_index, utterance)| {
            // Reuse the producing analysis's completed MOR inventory as a capacity hint.
            let capacity = utterance
                .alignments()
                .map_or(0, |alignment| alignment.units.main_mor.len());
            let mut main_units = Vec::with_capacity(capacity);
            visit_mor_positions(&utterance.main.content.content, &mut |position| {
                let word = position.word();
                main_units.push(AlignmentSidecarMainUnit {
                    alignment_index: position.index().as_usize(),
                    text: position.to_chat_string(),
                    range: position
                        .location()
                        .span()
                        .map(|span| span_to_range(span, &index)),
                    word_id: word
                        .and_then(|word| word.word_id.as_ref())
                        .map(ToString::to_string),
                    inline_timing: word
                        .and_then(|word| word.inline_bullet.as_ref())
                        .map(bullet_to_timing),
                });
            });

            let alignments = utterance.alignments();
            let links = AlignmentSidecarLinks {
                mor: alignments
                    .and_then(|a| a.mor.as_ref())
                    .map(|a| collect_alignment_pairs(a.pairs()))
                    .unwrap_or_default(),
                gra: alignments
                    .and_then(|a| a.gra.as_ref())
                    .map(|a| collect_alignment_pairs(a.pairs()))
                    .unwrap_or_default(),
                pho: alignments
                    .and_then(|a| a.pho.as_ref())
                    .map(|a| collect_alignment_pairs(a.pairs()))
                    .unwrap_or_default(),
                mod_: alignments
                    .and_then(|a| a.mod_.as_ref())
                    .map(|a| collect_alignment_pairs(a.pairs()))
                    .unwrap_or_default(),
                sin: alignments
                    .and_then(|a| a.sin.as_ref())
                    .map(|a| collect_alignment_pairs(a.pairs()))
                    .unwrap_or_default(),
            };

            AlignmentSidecarUtterance {
                utterance_index,
                speaker: utterance.main.speaker.to_string(),
                range: utterance
                    .main
                    .location
                    .span()
                    .map(|span| span_to_range(span, &index)),
                timing: utterance
                    .main
                    .content
                    .bullet
                    .as_ref()
                    .and_then(talkbank_model::BulletState::as_parsed)
                    .map(bullet_to_timing),
                main_units,
                alignments: links,
            }
        })
        .collect();

    AlignmentSidecarDocument {
        schema_version: AlignmentSidecarSchema,
        uri: document.uri().to_string(),
        utterances,
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Flatten any tier-alignment pair list to the sidecar JSON shape.
///
/// Each tier's `AlignmentPair` carries
/// its own source/target index newtypes (e.g. `MainWordIndex`/`MorItemIndex`
/// for `MorAlignment`). The sidecar wire format is plain `usize`, so we take
/// a trait-object view via `IndexPair` that unwraps to raw positions at this
/// JSON boundary. See `talkbank-lsp/AGENTS.md` for the three index spaces.
fn collect_alignment_pairs<P>(pairs: impl Iterator<Item = P>) -> Vec<AlignmentPairView>
where
    P: talkbank_model::alignment::IndexPair,
{
    pairs
        .map(|pair| AlignmentPairView {
            source_index: pair.source(),
            target_index: pair.target(),
        })
        .collect()
}

fn span_to_range(span: Span, index: &utils::LineIndex) -> Range {
    Range {
        start: index.offset_to_position(span.start()),
        end: index.offset_to_position(span.end()),
    }
}

fn bullet_to_timing(bullet: &talkbank_model::model::Bullet) -> SidecarTiming {
    SidecarTiming {
        start_ms: bullet.timing.start_ms,
        end_ms: bullet.timing.end_ms,
    }
}

#[cfg(test)]
mod tests;

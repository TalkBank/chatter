//! Alignment rendering orchestration.
//!
//! Iterates utterances, dispatches to per-tier renderers in [`tiers`], and
//! accumulates [`RenderTotals`] for the final [`summary`]. Tier filtering and
//! compact-mode suppression are resolved here so the individual tier renderers
//! don't need to re-check them.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

use super::AlignmentView;
use std::path::Path;

use talkbank_model::model::ReadChatFile;

use crate::cli::AlignmentTier;

mod header;
mod summary;
mod tiers;

/// Render utterance-by-utterance alignment output plus summary totals.
///
/// This routine iterates through each validated utterance, pulls the alignment crates for `%mor`, `%gra`, `%pho`, and `%sin`,
/// and prints them in the style described in the CLI’s alignment debugging section of the CHAT manual. It respects
/// any `AlignmentTier` filter and optionally omits detail in compact mode. Totals recorded in `RenderTotals` keep the
/// summary consistent with the manual’s reporting format, which also highlights whether validation failed before rendering.
pub(super) fn render_alignments(
    input: &Path,
    chat_file: &(impl ReadChatFile + ?Sized),
    tier_filter: Option<AlignmentTier>,
    view: AlignmentView,
    had_validation_errors: bool,
) -> crate::exit_codes::CommandResult {
    header::render_intro(input)?;

    let mut totals = RenderTotals::default();

    for (utt_idx, utterance) in chat_file.utterances().enumerate() {
        let Some(display) = tiers::UtteranceDisplay::admit(utterance, tier_filter) else {
            continue;
        };
        let (shown, errors) = display.render(utt_idx, view)?;
        totals.total_alignments += shown;
        totals.total_errors += errors;
    }

    summary::render_summary(input, tier_filter, &totals, had_validation_errors)?;
    Ok(())
}

/// Aggregate counters accumulated during rendering.
///
/// Tracks how many alignments were shown and how many errors the renderer encountered so the summary view
/// surfaces the same metrics highlighted in the manual's alignment troubleshooting guide.
#[derive(Default)]
struct RenderTotals {
    total_alignments: usize,
    total_errors: usize,
}

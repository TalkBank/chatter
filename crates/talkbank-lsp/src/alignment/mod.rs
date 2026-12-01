//! LSP hover support for cross-tier alignment in CHAT utterances.
//!
//! Alignment semantics are defined in `talkbank-model::alignment`; this module
//! is strictly a presentation/query layer on top of those model results.
//!
//! # Architecture
//!
//! 1. Map cursor position → UtteranceContent item (using parsed data model)
//! 2. Determine alignment index (using count_tier_positions logic)
//! 3. Query the model-owned computed alignment relationships
//! 4. Format hover info from parsed tier data
//!
//! # Guardrails
//!
//! - Do not re-tokenize raw text in LSP code.
//! - Do not duplicate model alignment logic here.
//! - Preserve model handling of fragments, compounds, clitics, and replacements.
//! - Treat alignment as index-based metadata, not naive word-position matching.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#File_Format>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Headers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

pub mod formatters;
#[cfg(test)]
mod tests;
mod tier_hover;
mod types;
pub(crate) mod view;

pub use formatters::format_alignment_info;
pub use types::AlignmentHoverInfo;

use crate::backend::diagnostics::SyntaxAnalysis;
use tower_lsp::lsp_types::Position;

use tier_hover::{
    find_gra_tier_hover_info, find_main_tier_hover_info, find_mod_tier_hover_info,
    find_modsyl_tier_hover_info, find_mor_tier_hover_info, find_pho_tier_hover_info,
    find_phoaln_tier_hover_info, find_phosyl_tier_hover_info, find_sin_tier_hover_info,
};
use view::{AlignmentTarget, UtteranceCursor, UtteranceView};

/// Compute alignment hover information for an LSP cursor position.
///
/// This is the main alignment-hover entry point used by the backend hover feature.
///
/// # Arguments
///
/// * `syntax` - One parsed document revision and its source coordinates
/// * `position` - LSP cursor position (line, character)
///
/// # Returns
///
/// `Some(AlignmentHoverInfo)` if the cursor is on a supported alignable element;
/// otherwise `None`.
pub(crate) fn find_alignment_hover_info(
    syntax: &SyntaxAnalysis<'_>,
    position: Position,
) -> Option<AlignmentHoverInfo> {
    let cursor = UtteranceCursor::select(syntax, position)?;
    let source_view = UtteranceView::from_cursor(cursor);
    match source_view.cursor().alignment_target() {
        AlignmentTarget::Main => find_main_tier_hover_info(&source_view),
        AlignmentTarget::Morphology => find_mor_tier_hover_info(&source_view),
        AlignmentTarget::Grammar => find_gra_tier_hover_info(&source_view),
        AlignmentTarget::Phonology => find_pho_tier_hover_info(&source_view),
        AlignmentTarget::ModelPhonology => find_mod_tier_hover_info(&source_view),
        AlignmentTarget::Sign => find_sin_tier_hover_info(&source_view),
        AlignmentTarget::ModelSyllables => find_modsyl_tier_hover_info(&source_view),
        AlignmentTarget::PhoneSyllables => find_phosyl_tier_hover_info(&source_view),
        AlignmentTarget::PhoneAlignment => find_phoaln_tier_hover_info(&source_view),
        AlignmentTarget::Unsupported => None,
    }
}

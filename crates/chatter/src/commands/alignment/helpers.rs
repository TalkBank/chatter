//! Extraction helpers for alignment tier display text.
//!
//! Each helper maps a tier-item index to a human-readable string suitable for
//! the `show-alignment` tabular output. Words use `cleaned_text()` (stripping
//! CHAT markup), while non-word content and dependent-tier items serialise via
//! `WriteChat` / `to_chat_string()` so the display stays faithful to the source.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

#![deny(clippy::wildcard_enum_match_arm)]

use crate::cli::AlignmentTier;

/// Formats a human-readable label for the provided alignment tier (`%mor`, `%gra`, `%pho`, `%sin`).
///
/// Keeping these labels aligned with the CHAT manual’s Dependent Tier nomenclature makes the CLI output easier to trace.
pub(super) fn format_tier_label(tier: AlignmentTier) -> &'static str {
    match tier {
        AlignmentTier::Mor => "%mor",
        AlignmentTier::Gra => "%gra",
        AlignmentTier::Pho => "%pho",
        AlignmentTier::Sin => "%sin",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guards: each CLI tier renders its canonical percent label
    /// Kind: policy
    /// Not a type: AlignmentTier and grammatical relation/index types separate meanings before CLI
    ///   presentation; optional relation lookup explicitly represents missing positions. Exact
    ///   human-facing tier label spelling is presentation policy.
    /// State: none
    /// Concurrency: none
    #[test]
    fn format_tier_label_maps_cli_tiers() {
        assert_eq!(format_tier_label(AlignmentTier::Mor), "%mor");
        assert_eq!(format_tier_label(AlignmentTier::Gra), "%gra");
        assert_eq!(format_tier_label(AlignmentTier::Pho), "%pho");
        assert_eq!(format_tier_label(AlignmentTier::Sin), "%sin");
    }
}

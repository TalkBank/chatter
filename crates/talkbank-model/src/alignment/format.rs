//! Shared formatting for alignment mismatch and provenance diagnostics.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Morphological_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Word_Timing_Tier>

use super::helpers::TierPosition;
use crate::{DiagnosticLocation, ErrorCode, ErrorLabel, Location, ParseError};

/// A position as a message states it: counted from one.
///
/// Built from a zero-based position or a typed index, and only displayed.
/// A message ordinal is therefore never used to index a tier, and no call
/// site adds one by hand. Shared by the alignment diagnostics and the Phon
/// tier rules.
#[derive(Clone, Copy)]
pub(crate) struct Ordinal(usize);

impl Ordinal {
    /// The ordinal of the item at this zero-based position.
    pub(crate) fn of(position: impl Into<usize>) -> Self {
        Self(position.into())
    }
}

impl std::fmt::Display for Ordinal {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.0.saturating_add(1))
    }
}

/// "A", "A and B", "A, B and C": a list as a message states it. Empty when
/// the list is.
pub(crate) fn join_with_and<T: std::fmt::Display>(items: &[T]) -> String {
    match items {
        [] => String::new(),
        [only] => only.to_string(),
        [init @ .., last] => {
            let init: Vec<String> = init.iter().map(ToString::to_string).collect();
            format!("{} and {last}", init.join(", "))
        }
    }
}

/// The first located tier side, or an unlocated diagnostic when neither side
/// has a position. An absent grouped partner has no right side at all.
pub(crate) fn location_of(left: Location, right: Option<Location>) -> DiagnosticLocation {
    match [Some(left), right]
        .into_iter()
        .flatten()
        .find_map(Location::span)
    {
        Some(span) => DiagnosticLocation::new(span),
        None => DiagnosticLocation::Unlocated,
    }
}

/// Shared warning for file validation and derived metadata when an alignment
/// is blocked by unknown parse provenance. Only held, known spans get labels.
pub(crate) fn unknown_alignment_warning(
    alignment_name: &str,
    left_label: &str,
    left_location: Location,
    right_label: &str,
    right_location: Option<Location>,
) -> ParseError {
    let mut error = ParseError::at_location(
        ErrorCode::AlignmentNotChecked,
        location_of(left_location, right_location),
        format!(
            "Tier validation warning: skipped {alignment_name} alignment because parse provenance is unknown for {left_label} and {right_label}"
        ),
    )
    .with_suggestion(
        "Run parser-backed validation to establish parse provenance before alignment checks",
    );

    if let Some(left_span) = left_location.span() {
        error.labels.push(ErrorLabel::new(left_span, left_label));
    }
    if let Some(right_span) = right_location.and_then(Location::span) {
        error.labels.push(ErrorLabel::new(right_span, right_label));
    }
    error
}

/// Format a positional alignment mismatch for cross-domain tiers.
///
/// Uses simple positional pairing. Appropriate for tiers like %mor, %pho,
/// and %sin where the dependent tier items are in a completely different
/// domain (morphological tags, phonological tokens, gestures) and string
/// matching is meaningless.
pub fn format_positional_mismatch(
    left_name: &str,
    right_name: &str,
    left_items: &[TierPosition],
    right_items: &[TierPosition],
) -> String {
    let left_count = left_items.len();
    let right_count = right_items.len();

    let mut msg = format!(
        "{left_name} has {left_count} alignable items, but {right_name} has {right_count} items\n\n",
    );
    push_positional_table(&mut msg, left_name, right_name, left_items, right_items);
    msg
}

/// Format a main-to-phonology pause mismatch: the counts agree, but the
/// pauses stand at different positions. Positions are given from 1, as a
/// reader counts the items of a line, and the table shows both tiers.
pub(crate) fn format_pause_position_mismatch(
    tier_name: &str,
    main_pauses: &[Ordinal],
    tier_pauses: &[Ordinal],
    main_items: &[TierPosition],
    tier_items: &[TierPosition],
) -> String {
    let mut msg = format!(
        "A pause must stand at the same position on the main tier and the {tier_name}: \
         the main tier has {}, but the {tier_name} has {}\n\n",
        describe_pause_positions(main_pauses),
        describe_pause_positions(tier_pauses),
    );
    push_positional_table(&mut msg, "Main tier", tier_name, main_items, tier_items);
    msg
}

/// "no pause", "a pause at position 2", or "pauses at positions 1 and 3".
fn describe_pause_positions(positions: &[Ordinal]) -> String {
    match positions {
        [] => "no pause".to_string(),
        [only] => format!("a pause at position {only}"),
        several => format!("pauses at positions {}", join_with_and(several)),
    }
}

/// The two tiers side by side, one row per position; a row past the end of
/// one side shows `-` there and marks which side has the excess.
fn push_positional_table(
    msg: &mut String,
    left_name: &str,
    right_name: &str,
    left_items: &[TierPosition],
    right_items: &[TierPosition],
) {
    msg.push_str(&format!("{left_name:<30} {right_name}\n"));
    msg.push_str(&format!("{:<30} {}\n", "─".repeat(28), "─".repeat(28)));

    let max_len = left_items.len().max(right_items.len());
    for i in 0..max_len {
        let left_text = left_items.get(i).map_or("-", |item| &item.text);
        let right_text = right_items.get(i).map_or("-", |item| &item.text);

        let marker = if i >= left_items.len() {
            " ⊕"
        } else if i >= right_items.len() {
            " ⊖"
        } else {
            ""
        };

        msg.push_str(&format!("{left_text:<30} {right_text}{marker}\n"));
    }
}

#[cfg(test)]
mod tests {
    use super::{Ordinal, format_pause_position_mismatch};

    /// Guards: E775's message names the tier and the positions of the pauses
    ///   on both sides, counted from 1, for none, one and several pauses. The
    ///   rule was ruled on 2026-11-13 after a PhonBank session wrote a pause
    ///   first on the main line and second on `%mod` and `%pho`, and a reader
    ///   fixes the line from these positions: the wording is what a person
    ///   acts on.
    /// Kind: contract
    /// Not a type: the positions are already typed indices until rendering;
    ///   what is checked is the English they become, which no type states.
    /// State: none; pure string formatting of literal inputs.
    /// Concurrency: none; nothing is shared.
    #[test]
    fn pause_mismatch_names_the_tier_and_both_sides_positions() {
        let one_each = format_pause_position_mismatch(
            "%mod tier",
            &[Ordinal::of(0usize)],
            &[Ordinal::of(1usize)],
            &[],
            &[],
        );
        assert!(one_each.starts_with(
            "A pause must stand at the same position on the main tier and the %mod tier: \
             the main tier has a pause at position 1, but the %mod tier has a pause at position 2"
        ));

        let several_and_none = format_pause_position_mismatch(
            "%pho tier",
            &[0usize, 2, 4].map(Ordinal::of),
            &[],
            &[],
            &[],
        );
        assert!(several_and_none.contains(
            "the main tier has pauses at positions 1, 3 and 5, but the %pho tier has no pause"
        ));
    }
}

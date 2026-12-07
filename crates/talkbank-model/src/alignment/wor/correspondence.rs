//! Lexical corroboration for placed `%wor` timing.
//!
//! Unique slot placement permits a positional comparison, but it cannot detect a
//! same-count edit. This module refines that weak state by comparing the
//! canonical display token for every selected main-tier word with the token
//! physically stored in the corresponding `%wor` slot. The `%wor` token is
//! corroborating evidence only. Lexical identity continues to come from the
//! typed main tier.

use super::{
    CountMatchedWorTimings, PlacedWorStretches, WorRecordedInterval, WorSlotIndex,
    WorSlotMembershipPolicy, WorSlotTiming, WorUntranscribedStretch,
};
use crate::model::{NonEmptyStr, NonEmptyVec, WorTier, Word};

/// Result of checking canonical display-token correspondence after counts match.
///
/// Only [`Corroborated`](Self::Corroborated) exposes positional timing slots.
/// This prevents a same-count edit from silently attaching an old `%wor`
/// interval to a different main-tier word. Corroboration is stronger than a
/// count match, but it still does not claim acoustic boundary quality.
#[derive(Debug, PartialEq)]
#[must_use = "lexical correspondence must be handled before `%wor` timing is used"]
pub enum WorTimingCorrespondence<'source> {
    /// Every `%wor` display token matched the canonical token derived from the
    /// corresponding main-tier word.
    Corroborated(CorroboratedWorTimings<'source>),
    /// At least one display token differed, so no timing slots are exposed.
    Uncorroborated(UncorroboratedWorTimings<'source>),
}

/// Main-tier slots with count-matched and lexically corroborated `%wor` timing.
///
/// Construction is private. The only public transition is
/// [`corroborate_wor_timing`].
#[derive(Debug, PartialEq)]
pub struct CorroboratedWorTimings<'source> {
    pub(super) policy: WorSlotMembershipPolicy,
    pub(super) tier: &'source WorTier,
    pub(super) slots: Vec<CorroboratedWorTimingSlot<'source>>,
    pub(super) stretches: PlacedWorStretches<WorUntranscribedStretch<'source>>,
}

impl<'source> CorroboratedWorTimings<'source> {
    /// The exact sidecar supplying the corroborating slots and separators.
    #[must_use]
    pub const fn tier(&self) -> &'source WorTier {
        self.tier
    }

    /// Membership policy whose projection was corroborated.
    #[must_use]
    pub const fn membership_policy(&self) -> WorSlotMembershipPolicy {
        self.policy
    }

    /// Corroborated word slots in main-tier order. An unintelligible
    /// stretch is never among them, whether or not the tier writes its slot.
    #[must_use]
    pub fn slots(&self) -> &[CorroboratedWorTimingSlot<'source>] {
        &self.slots
    }

    /// The main-tier `xxx` stretches whose slot the tier writes, in
    /// main-tier order, each with the time recorded for it. Empty for a tier
    /// that writes no `xxx` slot.
    #[must_use]
    pub fn untranscribed_stretches(&self) -> &[WorUntranscribedStretch<'source>] {
        self.stretches.written()
    }
}

/// One main-tier word plus timing from a canonically matching `%wor` slot.
#[derive(Debug, PartialEq)]
pub struct CorroboratedWorTimingSlot<'source> {
    pub(super) main_slot: super::projection::ProjectedWorWord<'source>,
    pub(super) wor_word: &'source Word,
    pub(super) timing: WorSlotTiming,
}

impl<'source> CorroboratedWorTimingSlot<'source> {
    /// Exact corroborating word, for source-bound updates that preserve timing.
    /// Lexical identity continues to belong to [`Self::main_word`].
    #[must_use]
    pub const fn wor_word(&self) -> &'source Word {
        self.wor_word
    }

    /// Typed main-tier word that owns lexical identity.
    #[must_use]
    pub const fn main_word(&self) -> &'source Word {
        self.main_slot.word()
    }

    /// Producing root content from the canonical word-selection projection.
    #[must_use]
    pub const fn source_content(&self) -> super::WorSourceContent<'source> {
        self.main_slot.source_content()
    }

    /// Cleaned lexical text from the typed main-tier word.
    #[must_use]
    pub fn main_text(&self) -> &str {
        self.main_slot.display_text().as_str()
    }

    /// Timing observation from the corroborating `%wor` slot.
    #[must_use]
    pub const fn timing(&self) -> WorSlotTiming {
        self.timing
    }
}

/// Evidence that a count-matched pair failed canonical lexical corroboration.
///
/// No positional timing slots are exposed from this state. The mismatches are
/// retained only to explain why reuse was refused.
#[derive(Debug, PartialEq)]
pub struct UncorroboratedWorTimings<'source> {
    policy: WorSlotMembershipPolicy,
    mismatches: NonEmptyVec<WorLexicalMismatch<'source>>,
}

impl<'source> UncorroboratedWorTimings<'source> {
    /// Membership policy whose projection was compared.
    #[must_use]
    pub const fn membership_policy(&self) -> WorSlotMembershipPolicy {
        self.policy
    }

    /// Exhaustive canonical display-token mismatches.
    #[must_use]
    pub fn mismatches(&self) -> &[WorLexicalMismatch<'source>] {
        self.mismatches.as_slice()
    }
}

/// One count-matched position whose display token did not corroborate.
///
/// References are retained instead of copying strings. Accessors expose only
/// diagnostic text so the `%wor` word cannot become lexical processing input.
#[derive(Debug, PartialEq)]
pub struct WorLexicalMismatch<'source> {
    slot: WorSlotIndex,
    main_text: NonEmptyStr<'source>,
    wor_text: &'source str,
}

impl WorLexicalMismatch<'_> {
    /// Position under the selected main-tier membership policy.
    #[must_use]
    pub const fn slot(&self) -> WorSlotIndex {
        self.slot
    }

    /// Canonical cleaned display text derived from the main tier.
    #[must_use]
    pub fn main_text(&self) -> &str {
        self.main_text.as_str()
    }

    /// Display text physically recorded in the parsed `%wor` slot.
    #[must_use]
    pub fn wor_text(&self) -> &str {
        self.wor_text
    }
}

/// Refine equal slot counts into canonical lexical correspondence.
///
/// The comparison uses the same display-token owner as `%wor` generation.
/// `%wor` text can therefore refuse unsafe reuse, but can never replace the
/// main-tier word as lexical identity.
pub fn corroborate_wor_timing(
    count_matched: CountMatchedWorTimings<'_>,
) -> WorTimingCorrespondence<'_> {
    let CountMatchedWorTimings {
        policy,
        tier,
        slots: matched_slots,
        stretches,
    } = count_matched;
    let count = matched_slots.len();
    let mut pairs = matched_slots.into_iter().enumerate();
    let mut slots = Vec::new();

    while let Some((index, pair)) = pairs.next() {
        let main_slot = pair.main;
        let wor_word = pair.recorded;
        if let Some(first) = mismatch(index, main_slot, wor_word) {
            // A refusal retains only diagnostics. No later pair can restore
            // corroboration or obtain a timing capability.
            drop(slots);
            let remaining =
                pairs.filter_map(|(index, pair)| mismatch(index, pair.main, pair.recorded));
            return WorTimingCorrespondence::Uncorroborated(UncorroboratedWorTimings {
                policy,
                mismatches: NonEmptyVec::new(first, remaining),
            });
        }

        if slots.is_empty() {
            slots.reserve_exact(count);
        }
        slots.push(CorroboratedWorTimingSlot {
            main_slot,
            wor_word,
            timing: match wor_word.inline_bullet.as_ref() {
                Some(bullet) => WorSlotTiming::Timed(WorRecordedInterval::from_bullet(bullet)),
                None => WorSlotTiming::Unaligned,
            },
        });
    }

    // A placed stretch is `xxx` on both tiers by type: nothing to compare.
    let stretches = stretches.map_written(|stretch| {
        WorUntranscribedStretch::new(
            stretch.main,
            stretch.index,
            stretch.bullet.map(WorRecordedInterval::from_bullet),
        )
    });
    WorTimingCorrespondence::Corroborated(CorroboratedWorTimings {
        policy,
        tier,
        slots,
        stretches,
    })
}

fn mismatch<'source>(
    index: usize,
    main: super::projection::ProjectedWorWord<'source>,
    wor: &'source Word,
) -> Option<WorLexicalMismatch<'source>> {
    let main_text = main.display_text();
    let wor_text = wor.cleaned_text();
    (main_text.as_str() != wor_text).then_some(WorLexicalMismatch {
        slot: WorSlotIndex(index),
        main_text,
        wor_text,
    })
}

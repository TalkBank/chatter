//! Main-tier to `%pho` and main-tier to `%mod` alignment.
//!
//! The two tiers share one body type and one positional algorithm. What
//! differs is identity: the diagnostics name their own tier, and the target
//! side of a pair is a position in that tier's own index space
//! ([`PhoItemIndex`] or [`ModItemIndex`]). Both follow from the source tag
//! `S` of the borrowed tier ([`PhonologyTierRef`]), so a `%mod` position
//! cannot be read against the `%pho` tier or the reverse.
//!
//! # One admission: count, then pause positions
//!
//! The main tier, `%mod` and `%pho` pair their items by position, and a
//! pause is one of the items, so a pause stands at the same position on all
//! three (CHAT; the Phon CHAT tier specification's rule 2.8 states the same
//! for `%mod` and `%pho`). [`align_main_to_pho`] reads the main tier's
//! positions once, learning both how many there are
//! and which hold a pause, and judges the two facts in order:
//!
//! 1. The counts (E714/E715 on `%pho`, E733/E734 on `%mod`).
//! 2. Only when the counts agree, the pause positions (E775). When the
//!    counts differ, every position after the first difference is shifted,
//!    so a pause comparison would report the same fault a second time; the
//!    count diagnostic stands alone.
//!
//! An error-free result therefore certifies that every row pairs a pause
//! with a pause token and a spoken unit with an item that is not one.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Phonology_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

use super::format::{Ordinal, format_pause_position_mismatch};
use super::helpers::{
    PhoSlot, PositionalDomain, TierPosition, collect_tier_items,
    to_chat_display_string as to_string, visit_pho_slots,
};
use super::indices::{MainWordIndex, ModItemIndex, PhoItemIndex};
use super::positional::{Correspondence, SourceCount};
use super::traits::{
    AlignableTier, EqualPositionRows, PositionAdmission, TierAlignmentResult, positional_rows,
};
use super::types::AlignmentPair;
use super::{NativePairing, PhoPairing};
use crate::model::dependent_tier::{
    PhonItemIndex, PhonSource, PhonologyTierRef, SourceAdmission, VerdictOnly,
};
use crate::model::{MainTier, Utterance};
use crate::validation::utterance::JudgedPhonTier;
use crate::{ErrorCode, ParseError};
use schemars::JsonSchema;
use talkbank_derive::SpanShift;

/// Result of aligning main-tier units to the items of a `%pho` or `%mod`
/// tier. `I` is the index space of that tier's items, and only the two
/// phonology index spaces qualify ([`PhonItemIndex`] is sealed).
///
/// The fields are private. A value is built by [`align_main_to_pho`], by the
/// alignment computation when parse health does not vouch for the two tiers
/// (no rows, one warning), or read from a document; nothing else can add a
/// row or a diagnostic to one. `pairs` preserves positional intent, with
/// placeholder entries for mismatches; `errors` explains why those
/// placeholders were needed.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, JsonSchema, SpanShift)]
#[schemars(rename = "MainWordIndexTo{I}Alignment")]
pub struct PhonologyAlignment<I: PhonItemIndex> {
    /// Positional mapping rows: a [`MainWordIndex`] beside a position in
    /// the dependent tier's own index space.
    #[serde(rename = "pairs")]
    #[schemars(with = "Vec<AlignmentPair<MainWordIndex, I>>")]
    rows: Correspondence<I>,

    /// Diagnostics produced while enforcing count/position invariants.
    errors: Vec<ParseError>,
}

/// Main-tier to `%pho` alignment: targets are [`PhoItemIndex`].
pub type PhoAlignment = PhonologyAlignment<PhoItemIndex>;

/// Main-tier to `%mod` alignment: targets are [`ModItemIndex`].
pub type ModAlignment = PhonologyAlignment<ModItemIndex>;

impl Utterance {
    /// Borrow the attached native main-to-`%pho` rows or blocked findings.
    /// Returns `None` when there is no native computation to present.
    #[must_use]
    pub fn pho_pairing(&self) -> Option<NativePairing<'_, PhoPairing<'_>>> {
        let alignment = self.alignments()?.pho.as_ref()?;
        NativePairing::from_native(&alignment.rows, alignment.errors(), || {
            Some(PhoPairing::bind(
                &self.main.content.content,
                self.pho_tier()?.items.as_slice(),
                alignment.errors(),
            ))
        })
    }
}

impl<I: PhonItemIndex> PhonologyAlignment<I> {
    /// The alignment that was not computed because parse health does not
    /// vouch for the two tiers: no rows, and the warning that says so.
    pub(crate) fn blocked(warning: ParseError) -> Self {
        Self {
            rows: Correspondence::Blocked,
            errors: vec![warning],
        }
    }

    /// The positional rows, in main-tier order.
    pub fn pairs(&self) -> impl ExactSizeIterator<Item = AlignmentPair<MainWordIndex, I>> + '_ {
        self.rows.pairs()
    }

    /// The diagnostics found while aligning.
    #[must_use]
    pub fn errors(&self) -> &[ParseError] {
        &self.errors
    }

    /// The item of the dependent tier aligned with a main-tier position,
    /// when the row at that position is that position's row and has a
    /// target.
    #[must_use]
    pub fn target_of(&self, position: MainWordIndex) -> Option<I> {
        self.rows
            .pair_at(position.as_usize())
            .filter(|pair| pair.source_index == Some(position))
            .and_then(|pair| pair.target_index)
    }

    /// Returns `true` when no mismatch diagnostics are stored.
    #[must_use]
    pub const fn is_error_free(&self) -> bool {
        self.errors.is_empty()
    }
}

impl<I: PhonItemIndex> TierAlignmentResult for PhonologyAlignment<I> {
    type Pair = AlignmentPair<MainWordIndex, I>;

    fn pairs(&self) -> impl ExactSizeIterator<Item = Self::Pair> + '_ {
        self.pairs()
    }

    fn errors(&self) -> &[ParseError] {
        &self.errors
    }
}

impl<S: PhonSource> AlignableTier for PhonologyTierRef<'_, S> {
    /// The tier's own index space, from its source tag.
    type Target = S::Index;
    const DOMAIN: PositionalDomain = PositionalDomain::Pho;

    // The source tag supplies all tier-specific diagnostic policy, as
    // associated constants: nothing here asks at run time which tier it is.
    fn tier_name(&self) -> &str {
        S::TIER_NAME
    }

    fn target_count(&self) -> usize {
        self.body().len()
    }

    fn extract_target_items(&self) -> Vec<TierPosition> {
        self.body()
            .items
            .iter()
            .map(|token| TierPosition {
                text: to_string(token),
                description: None,
            })
            .collect()
    }

    fn location(&self) -> crate::Location {
        self.body().location
    }

    fn error_code_too_few(&self) -> ErrorCode {
        S::COUNT_TOO_FEW
    }

    fn error_code_too_many(&self) -> ErrorCode {
        S::COUNT_TOO_MANY
    }

    fn suggestion_too_few(&self) -> &str {
        S::SUGGESTION_TOO_FEW
    }

    fn suggestion_too_many(&self) -> &str {
        S::SUGGESTION_TOO_MANY
    }
}

/// Align main-tier content to a borrowed `%pho` or `%mod` tier: one walk of
/// the main tier, then the count, then (when the counts agree) the pause
/// positions.
///
/// The tier's source tag decides the diagnostics' identity and
/// the index space of the result's targets.
///
/// The tier's words are judged under D8 here, verdict only, to learn which
/// positions cannot be judged a pause. The alignment computation of an
/// utterance judges them once for every reader and uses
/// the shared `MainPhonologyPositions` instead.
#[must_use]
pub fn align_main_to_pho<S: PhonSource>(
    main: &MainTier,
    tier: PhonologyTierRef<'_, S>,
) -> PhonologyAlignment<S::Index> {
    let admission = SourceAdmission::<S, VerdictOnly>::of(tier);
    MainPhonologyPositions::new(main).align_judged(admission.judged())
}

/// One immutable main tier owns the source evidence shared by `%mod` and
/// `%pho`. A blocked or absent side never forces a walk.
pub(crate) struct MainPhonologyPositions<'a> {
    main: &'a MainTier,
    slots: std::cell::OnceCell<MainSlots>,
    preview: std::cell::OnceCell<Vec<TierPosition>>,
}

struct MainSlots {
    count: usize,
    pauses: Vec<MainWordIndex>,
}

impl<'a> MainPhonologyPositions<'a> {
    pub(crate) const fn new(main: &'a MainTier) -> Self {
        Self {
            main,
            slots: std::cell::OnceCell::new(),
            preview: std::cell::OnceCell::new(),
        }
    }

    pub(crate) const fn location(&self) -> crate::Location {
        self.main.location
    }

    /// If either phonology relationship ran, reuse its observed main count.
    /// With neither relationship computed, count for the inventory without
    /// allocating pause positions.
    pub(crate) fn count_for_units(self) -> usize {
        self.slots.into_inner().map_or_else(
            || {
                super::helpers::count_tier_positions(
                    &self.main.content.content,
                    PositionalDomain::Pho,
                )
            },
            |slots| slots.count,
        )
    }

    fn slots(&self) -> &MainSlots {
        self.slots.get_or_init(|| {
            let mut count = 0;
            let mut pauses = Vec::new();
            visit_pho_slots(&self.main.content.content, &mut |index, slot| {
                count += 1;
                match slot {
                    PhoSlot::Pause => pauses.push(index),
                    PhoSlot::Unit => {}
                }
            });
            MainSlots { count, pauses }
        })
    }

    fn preview(&self) -> &[TierPosition] {
        self.preview
            .get_or_init(|| collect_tier_items(&self.main.content.content, PositionalDomain::Pho))
    }

    /// Align the observed pauses of this exact D8-judged source.
    pub(crate) fn align_judged<S: PhonSource>(
        &self,
        judged: JudgedPhonTier<'_, '_, S>,
    ) -> PhonologyAlignment<S::Index> {
        let slots = self.slots();
        match positional_rows(
            self.main,
            &judged.tier(),
            SourceCount::new(slots.count),
            || self.preview(),
        ) {
            PositionAdmission::Unequal { rows, error } => PhonologyAlignment {
                rows,
                errors: vec![*error],
            },
            PositionAdmission::Equal(rows) => CountMatchedPhonology {
                source: self,
                pauses: &slots.pauses,
                judged,
                rows,
            }
            .finish(),
        }
    }
}

/// Only native count admission issues these rows. Main-tier and judged
/// target positions therefore address the same sequence of ordinals.
struct CountMatchedPhonology<'main, 'observed, 'tier, S: PhonSource> {
    source: &'main MainPhonologyPositions<'main>,
    pauses: &'main [MainWordIndex],
    judged: JudgedPhonTier<'observed, 'tier, S>,
    rows: EqualPositionRows<S::Index>,
}
impl<S: PhonSource> CountMatchedPhonology<'_, '_, '_, S> {
    /// Suppress an E775 pairing only where D8 already refused its mate.
    /// The successful comparison needs neither an allocation nor a tier walk.
    fn finish(self) -> PhonologyAlignment<S::Index> {
        let Self {
            source,
            pauses,
            judged,
            rows,
        } = self;
        let observed_main = || {
            pauses
                .iter()
                .map(|index| S::Index::from(index.as_usize()))
                .filter(|&position| judged.can_judge_position(position))
        };
        let observed_target = || judged.pauses().iter().map(|pause| pause.position());
        let rows = rows.into_rows();
        if observed_main().eq(observed_target()) {
            PhonologyAlignment {
                rows,
                errors: Vec::new(),
            }
        } else {
            MisplacedPauses {
                source,
                target_tier: judged.tier(),
                rows,
                main: observed_main().map(Ordinal::of).collect(),
                target: observed_target().map(Ordinal::of).collect(),
            }
            .into_alignment()
        }
    }
}

/// Equal counts, with the pauses at different positions: E775. Each side's
/// pause positions, as the message states them.
struct MisplacedPauses<'main, 'tier, S: PhonSource> {
    source: &'main MainPhonologyPositions<'main>,
    target_tier: PhonologyTierRef<'tier, S>,
    rows: Correspondence<S::Index>,
    main: Vec<Ordinal>,
    target: Vec<Ordinal>,
}

impl<S: PhonSource> MisplacedPauses<'_, '_, S> {
    /// The diagnostic, at the main tier, naming the tier and the positions
    /// of the pauses on both. The error path borrows the main-tier preview.
    fn into_alignment(self) -> PhonologyAlignment<S::Index> {
        let main = self.source.main;
        let tier = self.target_tier;
        let message = format_pause_position_mismatch(
            S::TIER_NAME,
            &self.main,
            &self.target,
            self.source.preview(),
            &tier.extract_target_items(),
        );
        let finding =
            ParseError::at_location(ErrorCode::PhonologyPauseMisplaced, main.location, message)
                .with_label_at(main.location, "Main tier")
                .with_label_at(tier.location(), S::TIER_NAME)
                .with_suggestion(
                    "Write each pause at the same position on the main tier, %mod and %pho",
                );
        PhonologyAlignment {
            rows: self.rows,
            errors: vec![finding],
        }
    }
}

impl<I: PhonItemIndex> PartialEq for PhonologyAlignment<I> {
    fn eq(&self, other: &Self) -> bool {
        self.pairs().eq(other.pairs()) && self.errors == other.errors
    }
}
impl<I: PhonItemIndex> super::MainTierAlignment for PhonologyAlignment<I> {
    type Target = I;
    fn source_for_target(&self, target: I) -> Option<MainWordIndex> {
        self.rows.source_for_target(target)
    }
    fn target_for_source(&self, source: MainWordIndex) -> Option<I> {
        self.rows.target_for_source(source)
    }
}

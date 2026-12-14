//! Main-tier to `%wor` timing sidecar.
//!
//! `%wor` is **not** a structural tier alignment. It is a timing-annotation
//! sidecar: a record of bullets attached to the subset of main-tier words
//! that passed the Wor-domain filter at the moment forced alignment ran.
//!
//! The older `WorAlignment` / `align_main_to_wor` /
//! `WorTier: AlignableTier` design modeled `%wor` as a fifth positional
//! alignment alongside `%mor`, `%gra`, `%pho`, `%sin`. It didn't fit: its
//! membership is a named policy over main-tier words, not a structural
//! correspondence. The sidecar records the outcome. [`WorTimingBinding`]
//! proves positional placement under a named membership policy. A
//! placed pair must then pass [`corroborate_wor_timing`], which compares
//! the canonical display-token sequences and refuses detectable same-count
//! edits without treating `%wor` text as lexical authority.
//! [`assess_wor_timing_sequence`] provides a third transition for
//! consumers that require complete positive timing plus explicit adjacency
//! geometry and a min/max timing hull.
//! None of these transitions claims acoustic accuracy.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Word_Timing_Tier>

use crate::model::{Bullet, MainTier, WorTier, Word};
use schemars::JsonSchema;
use talkbank_derive::SpanShift;

/// Describes the correspondence between the main tier's Wor-filtered words
/// and the entries in a `%wor` tier, at the moment of read.
///
/// Placement is independent of CHAT validity and does not prove common origin.
///
/// - [`Positional`](Self::Positional), all recorded slots have a provisional
///   placement. The count is of words; a placed `xxx` stretch is not a
///   word. Timing consumers still call [`bind_wor_timing`] and
///   [`corroborate_wor_timing`].
/// - [`Drifted`](Self::Drifted), filtered counts differ: the main tier was
///   edited after `align` without a re-run, or `%wor` was written under an
///   older membership convention (one that timed fragments and nonwords).
///   No positional correspondence is available; the file must be
///   re-aligned before reusing timing.
/// - [`UnplacedUntranscribed`](Self::UnplacedUntranscribed), the word counts
///   agree but a written `xxx`, `yyy` or `www` has no unique place.
///
/// `None` at the containing [`Option<WorTimingSidecar>`] level on
/// [`AlignmentSet`](crate::model::AlignmentSet) means the utterance has no
/// `%wor` tier at all.
#[derive(
    Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, JsonSchema, SpanShift,
)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WorTimingSidecar {
    /// All recorded slots have a unique position under the membership policy.
    Positional {
        /// Number of paired word slots. A uniquely placed `xxx` is the slot
        /// of an untranscribed stretch and is not counted, so a tier that
        /// writes the slot and one that omits it report the same count.
        count: usize,
    },
    /// Filtered counts differ. No positional correspondence is defined.
    Drifted {
        /// Number of Wor-filtered main-tier words.
        main_count: usize,
        /// Number of `%wor.words()` entries; a written `xxx` is not one.
        wor_count: usize,
    },
    /// The word counts agree, but a written `xxx`, `yyy` or `www` has no
    /// unique place on the main tier.
    UnplacedUntranscribed {
        /// Number of words, the same on both tiers; a marker is not one.
        count: usize,
        /// Why placement was refused.
        reason: WorUntranscribedPlacement,
    },
}

/// `word` or `words`, for a count.
const fn words(count: usize) -> &'static str {
    if count == 1 { "word" } else { "words" }
}

/// Explain why the timing consumer refused this tier.
impl std::fmt::Display for WorTimingDrift {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let main = self.main_count.get();
        match self.misfit {
            WorTimingMisfit::WordCount(wor) => write!(
                f,
                "%wor records {} {} but the main tier has {main} timed {}",
                wor.get(),
                words(wor.get()),
                words(main),
            ),
            WorTimingMisfit::Untranscribed(WorUntranscribedPlacement::Ambiguous) => f.write_str(
                "%wor writes only part of a run of xxx, yyy or www markers, so which of them it times is ambiguous",
            ),
            WorTimingMisfit::Untranscribed(WorUntranscribedPlacement::Unmatched) => f.write_str(
                "%wor writes an xxx, yyy or www where the main tier has no marker of that kind",
            ),
        }
    }
}

/// Why a written `xxx`, `yyy` or `www` could not be placed on the main tier,
/// whose word count it agrees with.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, JsonSchema, SpanShift,
)]
#[serde(rename_all = "snake_case")]
pub enum WorUntranscribedPlacement {
    /// Some but not all markers of a run between two main-tier words were
    /// written.
    Ambiguous,
    /// No main-tier marker of its kind stands between the same two words:
    /// the gap has none, has one of another kind, or has fewer than written.
    Unmatched,
}

mod placement;
mod projection;
mod stretch;
pub use projection::{
    MainWorSlotIndex, WorMainSourceSlot, WorMainTierProjection, WorSlotMembershipPolicy,
    WorSourceContent,
};
use stretch::PlacedWorStretches;
pub use stretch::{
    MainWorStretchCount, MainWorStretchIndex, WorMainStretchDisposition, WorUntranscribedStretch,
};

mod correspondence;
pub use correspondence::{
    CorroboratedWorTimingSlot, CorroboratedWorTimings, UncorroboratedWorTimings,
    WorLexicalMismatch, WorTimingCorrespondence, corroborate_wor_timing,
};

mod complete_slots;
pub use complete_slots::CompleteWorTimingSlots;

mod timing_sequence;
pub use timing_sequence::{
    CompleteWorTimingSlot, CompleteWorTimings, EmptyWorTimingSequence, RejectedWorTimingSequence,
    WorAdjacentTimingRelation, WorTimingHull, WorTimingSequence, WorTimingSequenceIssue,
    assess_wor_timing_sequence,
};

/// Number of main-tier slots admitted by the selected `%wor` policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MainWorSlotCount(usize);

impl MainWorSlotCount {
    /// Return the primitive count at reporting or comparison boundaries.
    #[must_use]
    pub const fn get(self) -> usize {
        self.0
    }
}

impl std::fmt::Display for MainWorSlotCount {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

/// Number of word entries on a `%wor` tier. A written `xxx`, `yyy` or `www`
/// is the slot of a stretch, never a word, and is in no count.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WorTierSlotCount(usize);

impl WorTierSlotCount {
    /// Return the primitive count at reporting or comparison boundaries.
    #[must_use]
    pub const fn get(self) -> usize {
        self.0
    }
}

/// Parsed `%wor` timing state for one main tier.
///
/// [`CountMatched`](Self::CountMatched) permits the next correspondence check
/// but exposes no timing slots. A caller cannot zip a count-drifted pair
/// accidentally because [`Drifted`](Self::Drifted) carries only a diagnostic
/// witness. Absence is distinct from a present empty, count-matched tier
/// through [`Missing`](Self::Missing).
#[derive(Debug, PartialEq)]
#[must_use = "timing binding state must be handled before `%wor` timing is used"]
pub enum WorTimingBinding<'main> {
    /// No `%wor` tier was present.
    Missing(MissingWorTimings),
    /// The sidecar could not be placed under the main-tier policy.
    Drifted(WorTimingDrift),
    /// Every sidecar slot was placed. The pairing still needs lexical corroboration.
    CountMatched(CountMatchedWorTimings<'main>),
}

/// Evidence that an utterance has no `%wor` tier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MissingWorTimings {
    policy: WorSlotMembershipPolicy,
    main_count: MainWorSlotCount,
}

impl MissingWorTimings {
    /// Membership policy used to count eligible main-tier slots.
    #[must_use]
    pub const fn membership_policy(&self) -> WorSlotMembershipPolicy {
        self.policy
    }

    /// Eligible main-tier slot count despite the missing sidecar.
    #[must_use]
    pub const fn main_count(&self) -> MainWorSlotCount {
        self.main_count
    }
}

/// Evidence that a main tier and `%wor` tier cannot be bound positionally.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorTimingDrift {
    policy: WorSlotMembershipPolicy,
    main_count: MainWorSlotCount,
    misfit: WorTimingMisfit,
}

/// What keeps a `%wor` tier from being placed on its main tier. A count
/// difference is decided before any marker is placed, so a tier with both
/// faults reports its count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorTimingMisfit {
    /// The tier records this many words, not the main tier's number.
    WordCount(WorTierSlotCount),
    /// The word counts agree, but a written `xxx`, `yyy` or `www` has no
    /// unique place on the main tier.
    Untranscribed(WorUntranscribedPlacement),
}

impl WorTimingDrift {
    /// Membership policy used to count eligible main-tier slots.
    #[must_use]
    pub const fn membership_policy(&self) -> WorSlotMembershipPolicy {
        self.policy
    }

    /// Eligible main-tier slot count.
    #[must_use]
    pub const fn main_count(&self) -> MainWorSlotCount {
        self.main_count
    }

    /// Why the tier cannot be placed.
    #[must_use]
    pub const fn misfit(&self) -> WorTimingMisfit {
        self.misfit
    }

    /// The `%wor` word count: the misfit's own count, or the main tier's
    /// when the counts agree and a marker failed to place.
    const fn wor_count(&self) -> WorTierSlotCount {
        match self.misfit {
            WorTimingMisfit::WordCount(wor) => wor,
            WorTimingMisfit::Untranscribed(_) => WorTierSlotCount(self.main_count.get()),
        }
    }

    const fn into_sidecar(self) -> WorTimingSidecar {
        let main_count = self.main_count.get();
        match self.misfit {
            WorTimingMisfit::WordCount(wor) => WorTimingSidecar::Drifted {
                main_count,
                wor_count: wor.get(),
            },
            WorTimingMisfit::Untranscribed(reason) => WorTimingSidecar::UnplacedUntranscribed {
                count: main_count,
                reason,
            },
        }
    }
}

/// Main-tier and recorded slots after positional placement was proved.
///
/// Construction is private to the projection's checked binding transitions,
/// also reached through [`bind_wor_timing`]. This state exposes the admitted
/// count and borrowed word pairs,
/// not corroborated timing slots. Its private pairs are
/// consumed by [`corroborate_wor_timing`] before a caller can obtain corroborated
/// timing slots. The borrowed words themselves retain their original fields;
/// reading a bullet through a word is not timing admission.
#[derive(Debug, PartialEq)]
pub struct CountMatchedWorTimings<'main> {
    policy: WorSlotMembershipPolicy,
    tier: &'main WorTier,
    slots: Vec<CountMatchedWorSlot<'main>>,
    stretches: PlacedWorStretches<CountMatchedWorStretch<'main>>,
}

#[derive(Debug, PartialEq)]
struct CountMatchedWorSlot<'main> {
    main: projection::ProjectedWorWord<'main>,
    recorded: &'main Word,
}

/// A main-tier `xxx` beside the written `xxx` slot placed on it. Both sides
/// are the same marker by type, so there is no spelling to corroborate.
#[derive(Debug, PartialEq)]
struct CountMatchedWorStretch<'main> {
    main: projection::ProjectedWorStretch<'main>,
    index: MainWorStretchIndex,
    bullet: Option<&'main Bullet>,
}

impl<'main> CountMatchedWorTimings<'main> {
    /// Membership policy that admitted this pairing.
    #[must_use]
    pub const fn membership_policy(&self) -> WorSlotMembershipPolicy {
        self.policy
    }

    /// The positional pairing, main-tier word slot beside the `%wor` word at
    /// the same position. A placed `xxx` stretch is not a pair of words and
    /// is not here, exactly as it is not in [`WorTier::words`]. This is the
    /// convention `corroborate_wor_timing`
    /// compares under; a consumer that rewrites `%wor` in the main tier's
    /// terms (the sanitizer) pairs through it rather than zipping by hand,
    /// so it cannot pair a drifted tier.
    pub fn pairs(&self) -> impl ExactSizeIterator<Item = (&'main Word, &'main Word)> + '_ {
        self.slots
            .iter()
            .map(|slot| (slot.main.word(), slot.recorded))
    }

    /// Admitted main-tier display text in this count-matched pairing's order.
    ///
    /// Retains nonempty evidence from the membership projection instead of
    /// asking a rewriting consumer to admit the same text again. This proves
    /// neither lexical corroboration nor the validity of the original word.
    pub fn main_display_texts(
        &self,
    ) -> impl ExactSizeIterator<Item = crate::model::NonEmptyStr<'main>> + '_ {
        self.slots.iter().map(|slot| slot.main.display_text())
    }

    /// Each main-tier slot's display spelling, in this pairing's order: the
    /// leaves of the word a generated `%wor` carries for that slot, so a
    /// linkage's `_` is its join item. A consumer that rewrites `%wor` words
    /// in the main tier's terms (the sanitizer) puts these into its words
    /// ([`Word::replace_glue_free`]), so it writes the structure a parser
    /// reads back, never a spelling holding a join as text. The leaves are
    /// text and joins, or one phonetic leaf: nothing a written form glues.
    pub fn main_display_spellings(
        &self,
    ) -> impl ExactSizeIterator<Item = crate::model::content::word::GlueFreeContents> + '_ {
        self.slots.iter().map(|slot| slot.main.display_spelling())
    }

    /// Shared word-slot count proved by the count-matching transition.
    #[must_use]
    pub const fn slot_count(&self) -> MainWorSlotCount {
        MainWorSlotCount(self.slots.len())
    }
}

/// Timing state of one count-matched and corroborated main-tier slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorSlotTiming {
    /// The `%wor` slot carried an inline media bullet.
    Timed(WorRecordedInterval),
    /// The `%wor` slot existed but carried no inline media bullet.
    Unaligned,
}

/// Zero-based position in a count-matched `%wor` sequence.
///
/// Construction is private. An index is evidence emitted by chatter's
/// sequence assessment, not a caller-supplied offset into an unrelated tier.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WorSlotIndex(usize);

impl WorSlotIndex {
    /// Return the primitive index at reporting boundaries.
    #[must_use]
    pub const fn get(self) -> usize {
        self.0
    }
}

impl std::fmt::Display for WorSlotIndex {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

/// Millisecond media offset recorded on a corroborated `%wor` bullet.
///
/// Construction is private so arbitrary arithmetic cannot be presented as a
/// recorded `%wor` coordinate. Use [`Self::get`] only at reporting or wire
/// boundaries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WorMediaOffsetMs(u64);

impl WorMediaOffsetMs {
    /// Return the primitive offset at reporting boundaries.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

impl std::fmt::Display for WorMediaOffsetMs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

/// Millisecond duration derived from complete `%wor` timing geometry.
///
/// This is a different type from a recorded media offset because subtraction,
/// not parsing, produced it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WorDurationMs(u64);

impl WorDurationMs {
    /// Return the primitive duration at reporting boundaries.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

impl std::fmt::Display for WorDurationMs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

/// Start and end offsets recorded on one admitted `%wor` bullet.
///
/// This type does not assert positive duration. [`Self::admit`] makes the
/// admitted interval ([`crate::model::MediaTiming`]) that
/// [`assess_wor_timing_sequence`] keeps in each [`CompleteWorTimingSlot`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorRecordedInterval {
    start: WorMediaOffsetMs,
    end: WorMediaOffsetMs,
}

impl WorRecordedInterval {
    /// Recorded start offset.
    #[must_use]
    pub const fn start(self) -> WorMediaOffsetMs {
        self.start
    }

    /// Recorded end offset.
    #[must_use]
    pub const fn end(self) -> WorMediaOffsetMs {
        self.end
    }

    /// Admit the recorded offsets as an interval of media time.
    ///
    /// # Errors
    /// [`crate::model::NonPositiveTiming`] when the end does not follow the
    /// start.
    pub const fn admit(self) -> Result<crate::model::MediaTiming, crate::model::NonPositiveTiming> {
        crate::model::MediaTiming::try_new(self.start.0, self.end.0)
    }

    /// The offsets of an admitted interval.
    pub(super) const fn of_admitted(interval: crate::model::MediaTiming) -> Self {
        Self {
            start: WorMediaOffsetMs(interval.start_ms()),
            end: WorMediaOffsetMs(interval.end_ms()),
        }
    }

    const fn from_bullet(bullet: &Bullet) -> Self {
        Self {
            start: WorMediaOffsetMs(bullet.timing.start_ms),
            end: WorMediaOffsetMs(bullet.timing.end_ms),
        }
    }
}

/// Bind a possibly absent `%wor` timing sidecar to its main tier.
///
/// Main-tier lexical slots are extracted with the canonical Wor-domain policy.
/// A supplied `xxx`, `yyy` or `www` is bound, as an untranscribed stretch and never as a
/// word, only if it identifies one position. Placement does
/// not expose timing or prove common origin after a same-count main-tier edit.
/// The count-matched state retains both typed sequences privately for the
/// required [`corroborate_wor_timing`] transition. Generation and binding share
/// the same [`WorMainTierProjection`], so there is no second membership
/// implementation that can disagree.
pub fn bind_wor_timing<'main>(
    main: &'main MainTier,
    wor: Option<&'main WorTier>,
) -> WorTimingBinding<'main> {
    main.wor_projection().bind_timing(wor)
}

/// Placement metadata without allocating the actual word pairs.
pub(crate) enum ObservedWorCounts {
    Missing(MainWorSlotCount),
    Placed(MainWorSlotCount),
    Drifted(WorTimingDrift),
}

impl ObservedWorCounts {
    pub(crate) fn observe(main: &MainTier, wor: Option<&WorTier>) -> Self {
        let Some(wor) = wor else {
            return Self::Missing(projection::count_main_slots(main));
        };
        match Self::observe_present(main, wor) {
            Ok(placed) => Self::Placed(placed),
            Err(drift) => Self::Drifted(drift),
        }
    }

    fn observe_present(main: &MainTier, wor: &WorTier) -> Result<MainWorSlotCount, WorTimingDrift> {
        let policy = WorSlotMembershipPolicy::FilteredLexicalV1;
        let mut placement = placement::WorPlacement::new(wor);
        // The placement counts the main tier's words as it observes them.
        let _: MainWorSlotCount =
            projection::visit_main_slots(main, policy, |item| placement.observe(item, |_| ()));
        placement.finish(policy).map(|counts| counts.words)
    }

    pub(crate) const fn main(&self) -> MainWorSlotCount {
        match self {
            Self::Missing(main) | Self::Placed(main) => *main,
            Self::Drifted(drift) => drift.main_count(),
        }
    }

    pub(crate) const fn tier(&self) -> Option<WorTierSlotCount> {
        match self {
            Self::Missing(_) => None,
            Self::Placed(main) => Some(WorTierSlotCount(main.get())),
            Self::Drifted(drift) => Some(drift.wor_count()),
        }
    }

    pub(crate) fn sidecar(&self) -> Option<WorTimingSidecar> {
        match self {
            Self::Missing(_) => None,
            Self::Placed(main) => Some(WorTimingSidecar::Positional { count: main.get() }),
            Self::Drifted(drift) => Some(drift.into_sidecar()),
        }
    }
}

/// Summarize positional placement of a present `%wor` tier.
/// Timing consumers use [`bind_wor_timing`] followed by [`corroborate_wor_timing`].
#[must_use]
pub fn resolve_wor_timing_sidecar(main: &MainTier, wor: &WorTier) -> WorTimingSidecar {
    match ObservedWorCounts::observe_present(main, wor) {
        Ok(placed) => WorTimingSidecar::Positional {
            count: placed.get(),
        },
        Err(drift) => drift.into_sidecar(),
    }
}

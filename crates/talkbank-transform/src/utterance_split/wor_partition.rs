//! Carry parent correspondence and recorded intervals into the rebuilt children.

use talkbank_model::alignment::{
    CompleteWorTimings, WorMainTierProjection, WorSlotTiming, WorSourceContent,
    WorTimingCorrespondence, WorUntranscribedStretch, corroborate_wor_timing,
};
use talkbank_model::model::dependent_tier::wor::WorItem;
use talkbank_model::model::{Bullet, DependentTier, MediaTiming, WorTier};

use super::content_groups::{ContentItemGroups, RebuiltChildren};

/// Evidence available from the entry point that admitted the split groups.
pub(super) enum SplitWordTiming<'source> {
    /// Morphology labels describe a different population from spoken timing.
    Morphology,
    /// Ordinary WOR labels already used this projection of the producing main tier.
    Projected(WorMainTierProjection<'source>),
}

impl<'source> SplitWordTiming<'source> {
    /// Partition the first parsed sidecar using the producing root of each slot.
    pub(super) fn partition<Affiliation>(
        self,
        groups: &ContentItemGroups<'source, Affiliation>,
    ) -> Option<PartitionedWorTiers<'source>> {
        let projection = match self {
            Self::Projected(projection) => Some(projection),
            Self::Morphology => None,
        };
        let source = groups.source().utterance();
        let parent = source.wor_tier()?;
        let projection = projection.unwrap_or_else(|| source.main.wor_projection());
        let matched = match projection.bind_present_timing(parent) {
            Ok(matched) => matched,
            Err(drift) => {
                tracing::debug!(
                    parent_wor_words = drift.wor_count().get(),
                    main_eligible_words = drift.main_count().get(),
                    "%wor count mismatch on split, dropping tier (stale %wor expected after prior edits)"
                );
                return None;
            }
        };
        let corroborated = match corroborate_wor_timing(matched) {
            WorTimingCorrespondence::Corroborated(corroborated) => corroborated,
            WorTimingCorrespondence::Uncorroborated(uncorroborated) => {
                tracing::debug!(
                    lexical_mismatches = uncorroborated.mismatches().len(),
                    "%wor lexical mismatch on split, dropping stale timing tier"
                );
                return None;
            }
        };
        partition(
            corroborated.tier(),
            corroborated.slots().iter().map(|slot| {
                // An empty or backward interval times nothing, exactly as an
                // unaligned word does: either leaves its child incomplete.
                let interval = match slot.timing() {
                    WorSlotTiming::Timed(interval) => interval.admit().ok(),
                    WorSlotTiming::Unaligned => None,
                };
                (slot.source_content(), interval)
            }),
            corroborated.untranscribed_stretches(),
            groups,
        )
    }
}

/// Speaker assignment retains the complete witness admitted before inference.
pub(super) fn partition_complete_timing<'source, Affiliation>(
    timing: &CompleteWorTimings<'source>,
    groups: &ContentItemGroups<'source, Affiliation>,
) -> Option<PartitionedWorTiers<'source>> {
    partition(
        timing.tier(),
        timing
            .slots()
            .iter()
            .map(|slot| (slot.source_content(), Some(slot.interval()))),
        timing.untranscribed_stretches(),
        groups,
    )
}

/// Every admitted word slot corresponds to one Word item in the producing
/// sidecar, and every bound stretch to one written `xxx` item. A stretch
/// goes to the child holding its main-tier `xxx` and adds nothing to that
/// child's word timing. Separators have no slot and follow the preceding
/// item's child. Leading separators belong to the first child.
fn partition<'source, Affiliation>(
    parent: &'source WorTier,
    mut slots: impl Iterator<Item = (WorSourceContent<'source>, Option<MediaTiming>)>,
    stretches: &[WorUntranscribedStretch<'source>],
    groups: &ContentItemGroups<'source, Affiliation>,
) -> Option<PartitionedWorTiers<'source>> {
    if parent.items.is_empty() {
        return None;
    }
    let mut children: Vec<_> = (0..groups.group_count()).map(|_| ChildWor::new()).collect();
    let mut boundaries = groups.later_group_starts().peekable();
    let mut child_index = 0;
    let mut stretches = stretches.iter();
    for item in &parent.items {
        // The item and its child borrow the same producing root, including
        // whole retraces and replacements. Word timing is a word's only.
        let placed = match item {
            WorItem::Word(_) => slots.next().map(|(root, interval)| (root, Some(interval))),
            WorItem::Untranscribed(_) => stretches
                .next()
                .map(|stretch| (stretch.source_content(), None)),
            WorItem::Separator { .. } => None,
        };
        if let Some((root, word_timing)) = placed {
            while let Some((_, index)) = boundaries.next_if(|&(start, _)| start <= root.index()) {
                child_index = index;
            }
            if let Some(interval) = word_timing {
                children[child_index].timing.include(interval);
            }
        }
        children[child_index].items.push(item.clone());
    }
    Some(PartitionedWorTiers { parent, children })
}

/// Per-child sidecars and hull evidence from the same copied slots.
/// Every original item belongs to one child, so a nonempty parent tier
/// always yields at least one attached child tier.
pub(super) struct PartitionedWorTiers<'source> {
    parent: &'source WorTier,
    children: Vec<ChildWor>,
}

impl PartitionedWorTiers<'_> {
    /// Only the sidecar that produced this partition has been retained.
    pub(super) fn retains(&self, tier: &WorTier) -> bool {
        std::ptr::eq(self.parent, tier)
    }

    /// Attach a hull only when every child has complete positive word timing.
    /// A separator-only or untimed child leaves the whole split unmeasured.
    pub(super) fn attach(self, rebuilt: &mut RebuiltChildren) {
        let main_timing = SplitMainTiming::admit(&self.children);
        for (child, partition) in rebuilt.as_mut_slice().iter_mut().zip(self.children) {
            if partition.items.is_empty() {
                continue;
            }
            let tiers = child.edit_tiers();
            let tier = WorTier::new(self.parent.location, partition.items)
                .with_language_code(self.parent.language_code.clone())
                .with_terminator(tiers.main.content.terminator.clone());
            tiers.main.content.bullet = main_timing.bullet(partition.timing).map(Into::into);
            tiers.dependent_tiers.push(DependentTier::Wor(tier).into());
        }
    }
}

/// The split-wide decision made before any child's timing is installed.
#[derive(Clone, Copy)]
enum SplitMainTiming {
    PublishHulls,
    WordTimingOnly,
}

impl SplitMainTiming {
    fn admit(children: &[ChildWor]) -> Self {
        if children
            .iter()
            .all(|child| matches!(child.timing, ChildTiming::Complete(_)))
        {
            Self::PublishHulls
        } else {
            Self::WordTimingOnly
        }
    }

    fn bullet(self, timing: ChildTiming) -> Option<Bullet> {
        match (self, timing) {
            (Self::PublishHulls, ChildTiming::Complete(hull)) => Some(Bullet::from_timing(
                talkbank_model::Location::Unlocated,
                hull,
            )),
            (Self::WordTimingOnly, _)
            | (Self::PublishHulls, ChildTiming::NoWords | ChildTiming::Incomplete) => None,
        }
    }
}

struct ChildWor {
    items: Vec<WorItem>,
    timing: ChildTiming,
}

impl ChildWor {
    const fn new() -> Self {
        Self {
            items: Vec::new(),
            timing: ChildTiming::NoWords,
        }
    }
}

/// What a child's words say about its time, folded word by word.
#[derive(Clone, Copy)]
enum ChildTiming {
    /// No word yet.
    NoWords,
    /// Every word so far is timed; the hull of their intervals.
    Complete(MediaTiming),
    /// A word without a positive interval: the child cannot be timed.
    Incomplete,
}

impl ChildTiming {
    /// Fold one word's interval (or its absence) into the child's timing.
    fn include(&mut self, interval: Option<MediaTiming>) {
        *self = match (*self, interval) {
            (Self::NoWords | Self::Complete(_), None) | (Self::Incomplete, _) => Self::Incomplete,
            (Self::NoWords, Some(interval)) => Self::Complete(interval),
            (Self::Complete(hull), Some(interval)) => Self::Complete(hull.hull(interval)),
        };
    }
}

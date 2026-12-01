//! A total assignment of top-level content items to the children of a split,
//! and the one owner of "is this content node a retrace".
use std::cmp::Ordering;
use std::collections::HashSet;

use talkbank_model::model::{NonEmptyVec, Retrace, UtteranceContent};

use super::source_slots::{OccupiedRoot, SplitSourceSlots};
use super::{AdmittedEndings, BoundaryTerminator, EarlierChildEndings, SplitRefusal};

/// The retrace this content node is, in EITHER spelling, or `None`.
///
/// One owner for the question, because the answer is what decides whether a
/// node binds forward to its material. It was written inline as
/// `matches!(item, UtteranceContent::Retrace(_))`, and when chatter v0.10.0
/// added `AnnotatedRetrace` that expression silently started answering "no"
/// for every retrace carrying an error code: the crate compiled, and the
/// stranding regression this module documents came back for exactly the
/// utterances a transcriber had annotated. A `matches!` is a catch-all wearing
/// a macro. The exhaustive match below makes a third spelling a compile error.
///
/// Returns the NODE rather than a bool: the two spellings differ only in
/// carrying the annotations that follow the marker, so a caller that later
/// needs the retraced material has it, and a predicate that answers `true`
/// and throws the answer away cannot be extended without being rewritten.
pub(super) fn as_retrace(item: &UtteranceContent) -> Option<&Retrace> {
    match item {
        UtteranceContent::Retrace(retrace) => Some(retrace),
        UtteranceContent::AnnotatedRetrace(annotated) => Some(&annotated.inner),
        UtteranceContent::Word(_)
        | UtteranceContent::AnnotatedWord(_)
        | UtteranceContent::ReplacedWord(_)
        | UtteranceContent::Event(_)
        | UtteranceContent::AnnotatedEvent(_)
        | UtteranceContent::Pause(_)
        | UtteranceContent::Group(_)
        | UtteranceContent::AnnotatedGroup(_)
        | UtteranceContent::Quotation(_)
        | UtteranceContent::AnnotatedQuotation(_)
        | UtteranceContent::PhoGroup(_)
        | UtteranceContent::SinGroup(_)
        | UtteranceContent::Action(_)
        | UtteranceContent::AnnotatedAction(_)
        | UtteranceContent::OrphanAnnotation(_)
        | UtteranceContent::Unreadable(_)
        | UtteranceContent::Freecode(_)
        | UtteranceContent::Separator(_)
        | UtteranceContent::OverlapPoint(_)
        | UtteranceContent::InternalBullet(_)
        | UtteranceContent::LongFeatureBegin(_)
        | UtteranceContent::LongFeatureEnd(_)
        | UtteranceContent::UnderlineBegin(_)
        | UtteranceContent::UnderlineEnd(_)
        | UtteranceContent::NonvocalBegin(_)
        | UtteranceContent::NonvocalEnd(_)
        | UtteranceContent::NonvocalSimple(_)
        | UtteranceContent::OtherSpokenEvent(_) => None,
    }
}

/// One nonempty, contiguous slice of the producing main-tier content.
/// Only partition admission constructs this; readers cannot pair it with a
/// second source, invent an empty bucket or supply a different affiliation.
pub(super) struct ContentGroup<'source, Affiliation = ()> {
    index: usize,
    content_index: usize,
    first: &'source UtteranceContent,
    remaining: &'source [UtteranceContent],
    affiliation: Affiliation,
}

impl<'source, Affiliation> ContentGroup<'source, Affiliation> {
    fn items(&self) -> impl Iterator<Item = &'source UtteranceContent> {
        std::iter::once(self.first).chain(self.remaining)
    }

    pub(super) fn cloned_content(&self) -> Vec<UtteranceContent> {
        self.items().cloned().collect()
    }

    pub(super) fn affiliation(&self) -> &Affiliation {
        &self.affiliation
    }
}

/// Metadata position in a split that has distinct first and last children.
pub(super) enum ChildPosition {
    First(BoundaryTerminator),
    Interior(BoundaryTerminator),
    Last,
}

/// Source-associated admission of two or more nonempty content groups.
/// Both endpoint fields are mandatory; optional interior groups cannot erase
/// either endpoint. Count, content and affiliations have this single owner.
pub(super) struct ContentItemGroups<'source, Affiliation = ()> {
    source: &'source talkbank_model::model::Utterance,
    first: ContentGroup<'source, Affiliation>,
    interior: Vec<ContentGroup<'source, Affiliation>>,
    last: ContentGroup<'source, Affiliation>,
    endings: AdmittedEndings,
}

/// Rebuilt children with the admitted partition's cardinality.
/// Construction and length-changing access stay private to this producer.
pub(super) struct RebuiltChildren(Vec<talkbank_model::model::Utterance>);

impl RebuiltChildren {
    pub(super) fn as_mut_slice(&mut self) -> &mut [talkbank_model::model::Utterance] {
        &mut self.0
    }

    pub(super) fn into_vec(self) -> Vec<talkbank_model::model::Utterance> {
        self.0
    }
}

impl<'source> ContentItemGroups<'source> {
    /// Admit labels against their producing slot inventory.
    pub(super) fn admit(
        slots: &SplitSourceSlots<'source>,
        assignments: &[usize],
        endings: EarlierChildEndings<'_>,
    ) -> Result<Option<Self>, SplitRefusal> {
        Self::admit_with_affiliation(slots, assignments, endings, |_| ())
    }
}

/// Collect only the starts of later runs. The first run starts at slot zero;
/// an empty result proves the entire source stays together.
fn later_run_starts(assignments: &[usize]) -> Result<Option<NonEmptyVec<usize>>, SplitRefusal> {
    let Some((&first, rest)) = assignments.split_first() else {
        return Ok(None);
    };
    let mut labels = rest
        .iter()
        .copied()
        .enumerate()
        .map(|(index, label)| (index + 1, label));
    let Some((second_slot, second_label)) = labels.find(|&(_, label)| label != first) else {
        return Ok(None);
    };
    let mut previous = second_label;
    let mut seen = HashSet::from([first, second_label]);
    NonEmptyVec::try_new(
        second_slot,
        labels.filter_map(|(slot, label)| {
            if label == previous {
                return None;
            }
            previous = label;
            Some(if seen.insert(label) {
                Ok(slot)
            } else {
                Err(SplitRefusal::DisjointGroup { group: label })
            })
        }),
    )
    .map(Some)
}

/// The content cut and first slot of the child it introduces.
#[derive(Clone, Copy)]
struct ContentStart {
    content_index: usize,
    first_slot: usize,
}

impl ContentStart {
    /// Consume root boundaries in source order across all cuts. A cut between
    /// occupied roots travels back to the first retrace in that gap: the
    /// following child then owns that retrace and everything after it.
    fn after_roots<'a>(
        slot: usize,
        items: &[UtteranceContent],
        pairs: &mut impl Iterator<Item = (&'a OccupiedRoot, &'a OccupiedRoot)>,
        last: &OccupiedRoot,
    ) -> Result<Self, SplitRefusal> {
        for (left, right) in pairs {
            match slot.cmp(&left.end_slot) {
                Ordering::Less => {
                    return Err(SplitRefusal::IndivisibleContent {
                        content_index: left.content_index,
                    });
                }
                Ordering::Equal => {
                    let gap_start = left.content_index + 1;
                    let content_index = items[gap_start..right.content_index]
                        .iter()
                        .position(|item| as_retrace(item).is_some())
                        .map_or(right.content_index, |offset| gap_start + offset);
                    return Ok(Self {
                        content_index,
                        first_slot: slot,
                    });
                }
                Ordering::Greater => {}
            }
        }
        // All label boundaries are strictly before the admitted last slot's
        // exclusive endpoint. If none of the preceding roots owns this slot,
        // the cut falls inside the final root.
        Err(SplitRefusal::IndivisibleContent {
            content_index: last.content_index,
        })
    }
}

impl<'source, Affiliation> ContentItemGroups<'source, Affiliation> {
    /// Attach evidence at the producing word slot, before content is rebuilt.
    pub(super) fn admit_with_affiliation(
        slots: &SplitSourceSlots<'source>,
        assignments: &[usize],
        endings: EarlierChildEndings<'_>,
        mut affiliation: impl FnMut(usize) -> Affiliation,
    ) -> Result<Option<Self>, SplitRefusal> {
        let expected = slots.slot_count();
        if assignments.len() != expected {
            return Err(SplitRefusal::SlotCount {
                expected,
                actual: assignments.len(),
            });
        }
        let Some((last_root, preceding_roots)) = slots.roots().split_last() else {
            AdmittedEndings::admit(endings, 0)?;
            return Ok(None);
        };
        let Some(boundaries) = later_run_starts(assignments)? else {
            AdmittedEndings::admit(endings, 0)?;
            return Ok(None);
        };

        let source = slots.source();
        let items = &source.main.content.content;
        let mut pairs = preceding_roots.iter().zip(slots.roots().iter().skip(1));
        let mut current =
            ContentStart::after_roots(*boundaries.first(), items, &mut pairs, last_root)?;
        let mut completed = |index, start: ContentStart, end| ContentGroup {
            index,
            content_index: start.content_index,
            first: &items[start.content_index],
            remaining: &items[start.content_index + 1..end],
            affiliation: affiliation(start.first_slot),
        };
        let first = completed(
            0,
            ContentStart {
                content_index: 0,
                first_slot: 0,
            },
            current.content_index,
        );
        let mut interior = Vec::with_capacity(boundaries.len() - 1);
        for (index, &slot) in boundaries.iter().enumerate().skip(1) {
            let next = ContentStart::after_roots(slot, items, &mut pairs, last_root)?;
            interior.push(completed(index, current, next.content_index));
            current = next;
        }
        let last = completed(boundaries.len(), current, items.len());
        // Check headings after all cuts have been placed, so indivisible
        // content takes precedence over a separator refusal.
        for group in std::iter::once(&first)
            .chain(&interior)
            .chain(std::iter::once(&last))
        {
            if matches!(group.first, UtteranceContent::Separator(_)) {
                return Err(SplitRefusal::LeadingSeparator {
                    content_index: group.content_index,
                });
            }
        }
        Ok(Some(Self {
            source,
            first,
            interior,
            last,
            endings: AdmittedEndings::admit(endings, boundaries.len())?,
        }))
    }

    fn groups(&self) -> impl Iterator<Item = &ContentGroup<'source, Affiliation>> {
        std::iter::once(&self.first)
            .chain(&self.interior)
            .chain(std::iter::once(&self.last))
    }

    pub(super) fn source(&self) -> &'source talkbank_model::model::Utterance {
        self.source
    }

    /// Later child starts in source order, including each child's dense index.
    pub(super) fn later_group_starts(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        self.groups()
            .skip(1)
            .map(|group| (group.content_index, group.index))
    }

    /// Every admitted run owns content, so this also sizes dense tier partitions.
    pub(super) fn group_count(&self) -> usize {
        self.interior.len() + 2
    }

    /// The only route to rebuilt children: one child for each source group.
    pub(super) fn rebuild(
        &self,
        mut make_child: impl FnMut(
            ChildPosition,
            &ContentGroup<'source, Affiliation>,
        ) -> talkbank_model::model::Utterance,
    ) -> RebuiltChildren {
        let mut children = Vec::with_capacity(self.group_count());
        children.push(make_child(
            ChildPosition::First(self.endings.at(self.first.index)),
            &self.first,
        ));
        children.extend(
            self.interior.iter().map(|group| {
                make_child(ChildPosition::Interior(self.endings.at(group.index)), group)
            }),
        );
        children.push(make_child(ChildPosition::Last, &self.last));
        RebuiltChildren(children)
    }
}

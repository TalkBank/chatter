//! Writing a sound pairing's indices into the model.
//!
//! A converter that builds a transcript from model nodes (the transform
//! crate's `build_chat` with typed main tiers) writes its overlap marks
//! unindexed, asks the pairing query which indices settle its sets, and
//! then needs those indices on the nodes. There is no source text to
//! splice, so the indices are set on the `OverlapPoint`s themselves:
//!
//! ```text
//! &ChatFile --OverlapQuery::of--> ... --sound--> SoundPairing
//!     --apply--> IndexedChatFile { ChatFile, FileOverlaps }
//! ```
//!
//! The sound pairing borrows the queried document, so its indices can only
//! be written into a copy of that document's file: no other file can be
//! handed in. Points are found by the place the shared walk gives them,
//! `(UtteranceIdx, PointWithin)`, never by a source location (a built model
//! has none). The plan of what to write is owned and consumed by the
//! writer, so a planned point the writer's walk does not reach is left in
//! the plan and refused ([`IndexWriteFailure`]), never skipped.

use std::collections::HashMap;

use super::collect::walk_utterance_points_mut;
use super::{DocumentOrder, FileOverlaps, OverlapDocument, PointWithin, SoundPairing};
use crate::indices::UtteranceIdx;
use crate::model::{ChatFile, NonEmptyVec, OverlapIndex};

/// A copy of a queried file with a sound pairing's indices set on its
/// overlap points, and that file's relation.
#[derive(Debug)]
pub struct IndexedChatFile {
    file: ChatFile,
    overlaps: FileOverlaps,
}

impl IndexedChatFile {
    /// The file with the indices set: a mutable model, which
    /// `ChatFile::validate_construction` admits.
    #[must_use]
    pub const fn file(&self) -> &ChatFile {
        &self.file
    }

    /// The file's relation, as validation builds it.
    #[must_use]
    pub const fn overlaps(&self) -> &FileOverlaps {
        &self.overlaps
    }

    /// The file, dropping the relation.
    #[must_use]
    pub fn into_file(self) -> ChatFile {
        self.file
    }

    /// Both parts.
    #[must_use]
    pub fn into_parts(self) -> (ChatFile, FileOverlaps) {
        (self.file, self.overlaps)
    }
}

/// The index each planned point gets, and the point's place in document
/// order (so a failure can name it), by utterance and then by the point's
/// number within it, so the writer walks only the utterances that hold a
/// planned point.
///
/// Owned and consumed by [`write_plan`]: each entry is removed as it is
/// written, so whatever is left when the walk ends is a planned point the
/// walk never reached.
type IndexPlan = HashMap<UtteranceIdx, PointPlan>;

/// One utterance's planned points, by their number within it.
type PointPlan = HashMap<PointWithin, (OverlapIndex, DocumentOrder)>;

/// The typed index writer could not write a sound pairing.
///
/// Every variant is an internal failure, never a fault of the file or of the
/// proposals: the place each proposal's mark was planned at comes from the
/// collection's walk ([`super::collect::walk_utterance`]), and the writer
/// finds the points again by its mutable twin
/// ([`super::collect::walk_utterance_points_mut`]). If the two walks ever
/// disagreed, writing on would put an index on the wrong point or on none,
/// so the writer refuses instead of skipping. A point is named by its place
/// in the queried file's document order.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum IndexWriteFailure {
    /// Two proposal marks were planned at one overlap point.
    #[error(
        "internal failure: two proposal marks are planned at one overlap point ({first:?} and {second:?})"
    )]
    PlannedTwice {
        /// The mark planned there first.
        first: DocumentOrder,
        /// The mark planned there second.
        second: DocumentOrder,
    },
    /// The walk reached a planned point that already carries an index. A
    /// proposal numbers only unindexed points, so the walk is on another
    /// point than the plan meant.
    #[error("internal failure: the overlap point planned at {point:?} already carries an index")]
    AlreadyIndexed {
        /// The planned point.
        point: DocumentOrder,
    },
    /// Planned points the walk never reached, in document order.
    #[error(
        "internal failure: the index writer never reached the planned overlap points {points:?}"
    )]
    Unreached {
        /// The points left in the plan.
        points: NonEmptyVec<DocumentOrder>,
    },
}

impl<D: OverlapDocument + ?Sized> SoundPairing<'_, '_, D> {
    /// Write the proposals' indices into a copy of the queried file: each
    /// proposal's index on its opening's `OverlapPoint` and on the bare end
    /// closing its region, when the region is closed, a point inside a word
    /// included.
    ///
    /// Every other node of the copy is the queried file's, locations
    /// included. The pairing's relation is therefore the copy's relation as
    /// validation builds it (its locations are the queried file's), and it
    /// is returned with the copy rather than paired again. For an admitted
    /// transcript whose source must keep every byte, write the digits into
    /// the text instead (the transform crate's splice).
    ///
    /// # Errors
    ///
    /// [`IndexWriteFailure`] when the plan and the walk that writes it
    /// disagree: an internal failure, refused rather than skipped.
    pub fn apply(self) -> Result<IndexedChatFile, IndexWriteFailure> {
        let (proposals, overlaps) = self.into_parts();
        let mut plan = IndexPlan::new();
        for proposal in proposals.proposals() {
            for (_, facts) in proposal.marks() {
                let (utterance, within) = facts.place();
                let planned = (proposal.index(), facts.order());
                // Two marks at one point would leave one index unwritten.
                if let Some((_, first)) = plan.entry(utterance).or_default().insert(within, planned)
                {
                    return Err(IndexWriteFailure::PlannedTwice {
                        first,
                        second: facts.order(),
                    });
                }
            }
        }
        let mut file = proposals.query().file().clone();
        write_plan(&mut file, plan)?;
        Ok(IndexedChatFile { file, overlaps })
    }
}

/// Set every planned point's index, walking only the utterances that hold
/// one, and consuming the plan as it goes. An utterance is numbered by its
/// place among the file's utterances, as the collection numbers it:
/// `utterances_mut` is the mutable twin of the `utterances` the collection
/// enumerates.
///
/// # Errors
///
/// [`IndexWriteFailure::AlreadyIndexed`] when a planned point already has
/// an index, [`IndexWriteFailure::Unreached`] when planned points are left
/// after the walk.
fn write_plan(file: &mut ChatFile, mut plan: IndexPlan) -> Result<(), IndexWriteFailure> {
    let mut unreached = Vec::new();
    let planned_utterances =
        file.utterances_mut()
            .enumerate()
            .filter_map(|(ordinal, utterance)| {
                plan.remove(&UtteranceIdx::new(ordinal))
                    .map(|points| (utterance, points))
            });
    for (utterance, mut points) in planned_utterances {
        let mut already_indexed = None;
        // `edit_tiers` withdraws the utterance's computed evidence
        // (alignments), which an edit of its main tier makes stale.
        let content = utterance.edit_tiers().main.content.content.as_mut_slice();
        walk_utterance_points_mut(content, &mut |within, point| {
            // A point no proposal numbers is not in the plan and is left as
            // written; a planned one leaves the plan as it is written.
            let Some((index, order)) = points.remove(&within) else {
                return;
            };
            match point.index {
                None => point.index = Some(index),
                Some(_) => {
                    already_indexed.get_or_insert(order);
                }
            }
        });
        if let Some(point) = already_indexed {
            return Err(IndexWriteFailure::AlreadyIndexed { point });
        }
        unreached.extend(points.into_values().map(|(_, order)| order));
    }
    // Utterances the walk never reached (the plan names an utterance the
    // file does not have) leave their points behind too.
    unreached.extend(
        plan.into_values()
            .flat_map(|points| points.into_values().map(|(_, order)| order)),
    );
    unreached.sort_unstable();
    match NonEmptyVec::try_from(unreached) {
        Ok(points) => Err(IndexWriteFailure::Unreached { points }),
        Err(_) => Ok(()),
    }
}

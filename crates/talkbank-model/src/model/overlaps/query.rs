//! Asking how Chatter would pair a file if some unindexed openings carried
//! an index, without writing the file.
//!
//! A converter producing CHAT from another format (where overlaps are
//! numbered or timed rather than marked) writes unindexed marks and then
//! needs to know which of its sets Chatter would misread, and whether a
//! proposed index fixes that without creating a finding. Re-deriving the
//! matching rule by hand (a look-back window, a same-utterance index rule)
//! drifts from the rule. Here the answer comes from the pairing code
//! validation runs, over the same collected points with the proposed
//! indices written in:
//!
//! ```text
//! &ChatFile --OverlapQuery::of--> OverlapQuery --IndexProposals::new--> IndexProposals
//!           --pair--> PairingAnswer (FileOverlaps + findings)
//! ```
//!
//! An index proposed for an opening applies to its region: when the region
//! is closed, its (bare) end gets the same index, as the closing rule
//! requires of a numbered region.

use std::collections::{HashMap, HashSet};

use super::{
    BottomStatus, ClosedRegion, DocumentOrder, FileOverlaps, OpeningId, OverlapFinding, PointFacts,
    Region, TopStatus,
};
use crate::model::{ChatFile, OverlapIndex};

/// One file and its overlap relation, held together so that a proposal or a
/// region read is always about the file the relation was built from.
#[derive(Debug)]
pub struct OverlapQuery<'file> {
    file: &'file ChatFile,
    overlaps: FileOverlaps,
}

impl<'file> OverlapQuery<'file> {
    /// Build the relation of `file` and hold both.
    #[must_use]
    pub fn of(file: &'file ChatFile) -> Self {
        Self {
            file,
            overlaps: FileOverlaps::of(file),
        }
    }

    /// The file asked about.
    #[must_use]
    pub const fn file(&self) -> &'file ChatFile {
        self.file
    }

    /// The file's relation as written: the one validation judges.
    #[must_use]
    pub const fn overlaps(&self) -> &FileOverlaps {
        &self.overlaps
    }

    /// The facts of an opening of this file, or `None` when the id names
    /// no opening of it.
    #[must_use]
    pub fn opening_facts(&self, opening: OpeningId) -> Option<&PointFacts> {
        match opening {
            OpeningId::Top(id) => self
                .overlaps
                .tops
                .get(id.0)
                .map(|top| top.opening().facts()),
            OpeningId::Bottom(id) => self
                .overlaps
                .bottoms
                .get(id.0)
                .map(|bottom| bottom.opening().facts()),
        }
    }

    /// The region an opening of this file begins, or `None` when the id
    /// names no opening of it.
    #[must_use]
    pub fn region_of(&self, opening: OpeningId) -> Option<&Region> {
        self.opening_facts(opening)?;
        self.overlaps
            .regions
            .iter()
            .find(|region| region.opening() == opening)
    }
}

impl FileOverlaps {
    /// The unindexed openings this relation does not settle, in document
    /// order: each is unresolved (W347) or paired only by a preference.
    /// These are the openings an index would have to settle; with
    /// [`UnresolvedReason::Ambiguous`](super::UnresolvedReason::Ambiguous),
    /// the ones Chatter could misread.
    #[must_use]
    pub fn unsettled_unindexed(&self) -> Vec<OpeningId> {
        let tops = self.top_ids().zip(&self.tops).filter_map(|(id, top)| {
            let unindexed = top.opening().facts().index().is_none();
            match top.status() {
                TopStatus::Settled(_) => None,
                TopStatus::Proposed(_) | TopStatus::Unresolved(_) => {
                    unindexed.then_some((top.opening().facts().order(), OpeningId::Top(id)))
                }
            }
        });
        let bottoms = self
            .bottoms
            .iter()
            .enumerate()
            .filter_map(|(position, bottom)| {
                let unindexed = bottom.opening().facts().index().is_none();
                match bottom.status() {
                    BottomStatus::Settled { .. } => None,
                    BottomStatus::Proposed { .. } | BottomStatus::Unresolved(_) => unindexed
                        .then_some((
                            bottom.opening().facts().order(),
                            OpeningId::Bottom(super::BottomId(position)),
                        )),
                }
            });
        let mut openings: Vec<_> = tops.chain(bottoms).collect();
        openings.sort_unstable_by_key(|(order, _)| *order);
        openings.into_iter().map(|(_, opening)| opening).collect()
    }
}

/// Why a proposal was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ProposalError {
    /// The id names no opening of the queried file.
    #[error("{0:?} names no overlap opening of this file")]
    UnknownOpening(OpeningId),
    /// The opening already carries an index; a proposal only numbers an
    /// unindexed one.
    #[error("{opening:?} already carries index {index}")]
    AlreadyIndexed {
        /// The opening.
        opening: OpeningId,
        /// Its written index.
        index: OverlapIndex,
    },
    /// The same opening is proposed twice.
    #[error("{0:?} is proposed more than once")]
    Duplicate(OpeningId),
}

/// One admitted proposal: an unindexed opening of the queried file, the
/// index it would carry, and the bare end of its region, when it has one,
/// which would carry the same index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IndexProposal<'q> {
    opening: OpeningId,
    index: OverlapIndex,
    opening_facts: &'q PointFacts,
    closing_facts: Option<&'q PointFacts>,
}

impl<'q> IndexProposal<'q> {
    /// The opening.
    #[must_use]
    pub const fn opening(&self) -> OpeningId {
        self.opening
    }

    /// The proposed index.
    #[must_use]
    pub const fn index(&self) -> OverlapIndex {
        self.index
    }

    /// The opening mark's facts (its location is where the digit goes).
    #[must_use]
    pub const fn opening_facts(&self) -> &'q PointFacts {
        self.opening_facts
    }

    /// The facts of the end that closes the opening's region, when it is
    /// closed: that end carries the same index.
    #[must_use]
    pub const fn closing_facts(&self) -> Option<&'q PointFacts> {
        self.closing_facts
    }
}

/// Indices proposed for unindexed openings of one queried file. Built only
/// by [`IndexProposals::new`], which admits each opening against that file.
#[derive(Clone, Debug)]
pub struct IndexProposals<'q, 'file> {
    query: &'q OverlapQuery<'file>,
    /// In document order of the opening.
    proposals: Vec<IndexProposal<'q>>,
}

impl<'q, 'file> IndexProposals<'q, 'file> {
    /// Admit proposals against `query`'s file.
    ///
    /// # Errors
    /// [`ProposalError`] for an id that names no opening of the file, an
    /// opening that already carries an index, or one proposed twice.
    pub fn new(
        query: &'q OverlapQuery<'file>,
        proposals: impl IntoIterator<Item = (OpeningId, OverlapIndex)>,
    ) -> Result<Self, ProposalError> {
        let mut seen: HashSet<DocumentOrder> = HashSet::new();
        let mut admitted = Vec::new();
        for (opening, index) in proposals {
            let opening_facts = query
                .opening_facts(opening)
                .ok_or(ProposalError::UnknownOpening(opening))?;
            if let Some(written) = opening_facts.index() {
                return Err(ProposalError::AlreadyIndexed {
                    opening,
                    index: written,
                });
            }
            if !seen.insert(opening_facts.order()) {
                return Err(ProposalError::Duplicate(opening));
            }
            let closing_facts = match query.region_of(opening) {
                Some(Region::Closed(ClosedRegion::Top { end, .. })) => Some(end.facts()),
                Some(Region::Closed(ClosedRegion::Bottom { end, .. })) => Some(end.facts()),
                Some(Region::OnsetOnly(_)) | None => None,
            };
            admitted.push(IndexProposal {
                opening,
                index,
                opening_facts,
                closing_facts,
            });
        }
        admitted.sort_unstable_by_key(|proposal| proposal.opening_facts.order());
        Ok(Self {
            query,
            proposals: admitted,
        })
    }

    /// No proposal: [`pair`](Self::pair) then answers for the file as
    /// written.
    #[must_use]
    pub const fn none(query: &'q OverlapQuery<'file>) -> Self {
        Self {
            query,
            proposals: Vec::new(),
        }
    }

    /// The query the proposals were admitted against.
    #[must_use]
    pub const fn query(&self) -> &'q OverlapQuery<'file> {
        self.query
    }

    /// The proposals, in document order of their openings.
    #[must_use]
    pub fn proposals(&self) -> &[IndexProposal<'q>] {
        &self.proposals
    }

    /// How Chatter would pair the file with these indices written in: the
    /// relation validation would build from the written result.
    #[must_use]
    pub fn pair(&self) -> PairingAnswer {
        let indices: HashMap<DocumentOrder, OverlapIndex> = self
            .proposals
            .iter()
            .flat_map(|proposal| {
                std::iter::once(proposal.opening_facts)
                    .chain(proposal.closing_facts)
                    .map(|facts| (facts.order(), proposal.index))
            })
            .collect();
        PairingAnswer {
            overlaps: FileOverlaps::with_indices(self.query.file, &indices),
        }
    }
}

/// The relation a file would have with proposed indices written in.
///
/// Its ids are the queried file's (proposals add no point), and its facts
/// carry the queried file's locations with the proposed indices. It is the
/// relation of a file that does not exist yet, so it is its own type rather
/// than a [`FileOverlaps`] that could be taken for the written file's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PairingAnswer {
    overlaps: FileOverlaps,
}

impl PairingAnswer {
    /// The relation: settled sets with their partners, proposals and
    /// unresolved openings with their reasons.
    #[must_use]
    pub const fn overlaps(&self) -> &FileOverlaps {
        &self.overlaps
    }

    /// What validation would report about the written result (E347, W347,
    /// E348), from the same classification validation uses.
    pub fn findings(&self) -> impl Iterator<Item = OverlapFinding<'_>> {
        self.overlaps.findings()
    }
}

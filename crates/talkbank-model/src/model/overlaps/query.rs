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
//! &D: OverlapDocument --OverlapQuery::of--> OverlapQuery<D>
//!     --IndexProposals::new--> IndexProposals --pair--> PairingAnswer
//!     --sound--> SoundPairing (no E347, no E348) | UnsoundPairing
//! ```
//!
//! The query is generic over the document it was built from
//! ([`OverlapDocument`]): a plain [`ChatFile`], or a holder of one, such as
//! an admitted transcript with its source text. Proposals and answers carry
//! the query, so a consumer that writes the proposals (the transform's
//! splice) reaches the very document they were made for through the types,
//! never by comparing two values it was handed separately.
//!
//! An index proposed for an opening applies to its region: when the region
//! is closed, its (bare) end gets the same index, as the closing rule
//! requires of a numbered region.

use std::collections::HashSet;

use super::collect::ProposedIndices;
use super::{
    Bottom, BottomStatus, DocumentOrder, FileOverlaps, Opening, OpeningId, OverlapFinding,
    PointFacts, Region, Top, TopStatus,
};
use crate::model::{ChatFile, OverlapIndex};

/// A document an overlap query can be built from: one that holds exactly
/// one parsed [`ChatFile`].
///
/// The query reads the file once, when it is built, and keeps the document
/// beside the relation, so whatever the document holds besides the model
/// (an admitted transcript's source text) stays tied to that relation. An
/// implementation returns the same file on every call.
pub trait OverlapDocument {
    /// The model the relation is built from.
    fn chat_file(&self) -> &ChatFile;
}

impl OverlapDocument for ChatFile {
    fn chat_file(&self) -> &ChatFile {
        self
    }
}

/// One document and its overlap relation, held together so that a proposal
/// or a region read is always about the file the relation was built from.
#[derive(Debug)]
pub struct OverlapQuery<'file, D: ?Sized = ChatFile> {
    document: &'file D,
    file: &'file ChatFile,
    overlaps: FileOverlaps,
}

impl<'file, D: OverlapDocument + ?Sized> OverlapQuery<'file, D> {
    /// Build the relation of `document`'s file and hold both.
    #[must_use]
    pub fn of(document: &'file D) -> Self {
        let file = document.chat_file();
        Self {
            document,
            file,
            overlaps: FileOverlaps::of(file),
        }
    }

    /// The document asked about.
    #[must_use]
    pub const fn document(&self) -> &'file D {
        self.document
    }

    /// The file asked about: the one the relation was built from.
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
        self.overlaps
            .contains(opening)
            .then(|| self.overlaps.opening_facts(opening))
    }

    /// The region an opening of this file begins, or `None` when the id
    /// names no opening of it.
    #[must_use]
    pub fn region_of(&self, opening: OpeningId) -> Option<&Region> {
        self.overlaps
            .contains(opening)
            .then(|| self.overlaps.region_of(opening))
    }
}

impl FileOverlaps {
    /// The unindexed openings this relation does not settle, in document
    /// order: each is unresolved (W347) or paired only by a preference.
    /// These are the openings an index would have to settle; with
    /// [`UnresolvedReason::Ambiguous`](super::UnresolvedReason::Ambiguous),
    /// the ones Chatter could misread.
    pub fn unsettled_unindexed(&self) -> impl Iterator<Item = OpeningId> {
        self.openings()
            .filter_map(|opening| match (opening, opening.facts().index()) {
                (
                    Opening::Top(
                        _,
                        Top {
                            status: TopStatus::Settled(_),
                            ..
                        },
                    )
                    | Opening::Bottom(
                        _,
                        Bottom {
                            status: BottomStatus::Settled { .. },
                            ..
                        },
                    ),
                    _,
                )
                | (Opening::Top(..) | Opening::Bottom(..), Some(_)) => None,
                (Opening::Top(..) | Opening::Bottom(..), None) => Some(opening.id()),
            })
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
#[derive(Debug)]
pub struct IndexProposals<'q, 'file, D: ?Sized = ChatFile> {
    query: &'q OverlapQuery<'file, D>,
    /// In document order of the opening.
    proposals: Vec<IndexProposal<'q>>,
}

impl<'q, 'file, D: OverlapDocument + ?Sized> IndexProposals<'q, 'file, D> {
    /// Admit proposals against `query`'s file.
    ///
    /// # Errors
    /// [`ProposalError`] for an id that names no opening of the file, an
    /// opening that already carries an index, or one proposed twice.
    pub fn new(
        query: &'q OverlapQuery<'file, D>,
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
            // Admitted above: the id names an opening of this file.
            let closing_facts = query.overlaps.region_of(opening).closing_facts();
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
    pub const fn none(query: &'q OverlapQuery<'file, D>) -> Self {
        Self {
            query,
            proposals: Vec::new(),
        }
    }

    /// The query the proposals were admitted against.
    #[must_use]
    pub const fn query(&self) -> &'q OverlapQuery<'file, D> {
        self.query
    }

    /// The proposals, in document order of their openings.
    #[must_use]
    pub fn proposals(&self) -> &[IndexProposal<'q>] {
        &self.proposals
    }

    /// How Chatter would pair the file with these indices written in: the
    /// relation validation would build from the written result. The answer
    /// keeps the proposals, so a sound one can be written.
    #[must_use]
    pub fn pair(self) -> PairingAnswer<'q, 'file, D> {
        let indices: ProposedIndices = self
            .proposals
            .iter()
            .flat_map(|proposal| {
                std::iter::once(proposal.opening_facts)
                    .chain(proposal.closing_facts)
                    .map(|facts| (facts.order(), proposal.index))
            })
            .collect();
        let overlaps = FileOverlaps::with_indices(self.query.file, &indices);
        PairingAnswer {
            proposals: self,
            overlaps,
        }
    }
}

/// The relation a file would have with proposed indices written in, with
/// the proposals that produce it.
///
/// Its ids are the queried file's (proposals add no point), and its facts
/// carry the queried file's locations with the proposed indices. It is the
/// relation of a file that does not exist yet, so it is its own type rather
/// than a [`FileOverlaps`] that could be taken for the written file's.
#[derive(Debug)]
pub struct PairingAnswer<'q, 'file, D: ?Sized = ChatFile> {
    proposals: IndexProposals<'q, 'file, D>,
    overlaps: FileOverlaps,
}

impl<'q, 'file, D: OverlapDocument + ?Sized> PairingAnswer<'q, 'file, D> {
    /// The relation: settled sets with their partners, proposals and
    /// unresolved openings with their reasons.
    #[must_use]
    pub const fn overlaps(&self) -> &FileOverlaps {
        &self.overlaps
    }

    /// The proposals the answer is about.
    #[must_use]
    pub const fn proposals(&self) -> &IndexProposals<'q, 'file, D> {
        &self.proposals
    }

    /// What validation would report about the written result (E347, W347,
    /// E348), from the same classification validation uses.
    pub fn findings(&self) -> impl Iterator<Item = OverlapFinding<'_>> {
        self.overlaps.findings()
    }

    /// Whether writing the proposals would produce an error finding: sound
    /// when it produces no E347 and no E348 (a W347 warning, an unindexed
    /// opening left unresolved, does not make it unsound). Only a
    /// [`SoundPairing`] can be written.
    ///
    /// # Errors
    /// [`UnsoundPairing`], holding the answer, when a finding is an error.
    pub fn sound(self) -> Result<SoundPairing<'q, 'file, D>, UnsoundPairing<'q, 'file, D>> {
        let has_error = self.findings().any(is_error);
        match has_error {
            false => Ok(SoundPairing {
                proposals: self.proposals,
                overlaps: self.overlaps,
            }),
            true => Err(UnsoundPairing {
                answer: Box::new(self),
            }),
        }
    }
}

/// Whether a finding is an error (E347, E348) rather than a warning (W347).
const fn is_error(finding: OverlapFinding<'_>) -> bool {
    match finding {
        OverlapFinding::UnresolvedIndexed(..) | OverlapFinding::StrayEnd(_) => true,
        OverlapFinding::UnresolvedUnindexed(_) => false,
    }
}

/// Proposals whose written result has no E347 and no E348: the only input
/// a writer of overlap indices accepts. Made only by
/// [`PairingAnswer::sound`].
#[derive(Debug)]
pub struct SoundPairing<'q, 'file, D: ?Sized = ChatFile> {
    proposals: IndexProposals<'q, 'file, D>,
    overlaps: FileOverlaps,
}

impl<'q, 'file, D: OverlapDocument + ?Sized> SoundPairing<'q, 'file, D> {
    /// The proposals to write.
    #[must_use]
    pub const fn proposals(&self) -> &IndexProposals<'q, 'file, D> {
        &self.proposals
    }

    /// The relation the written result would have, with the queried file's
    /// locations.
    #[must_use]
    pub const fn overlaps(&self) -> &FileOverlaps {
        &self.overlaps
    }
}

/// A pairing answer whose written result would have an error finding.
#[derive(Debug)]
pub struct UnsoundPairing<'q, 'file, D: ?Sized = ChatFile> {
    /// Boxed: the refusal stays one pointer wide beside the sound pairing.
    answer: Box<PairingAnswer<'q, 'file, D>>,
}

impl<'q, 'file, D: OverlapDocument + ?Sized> UnsoundPairing<'q, 'file, D> {
    /// The error findings (E347, E348) that make it unsound, in report
    /// order.
    pub fn errors(&self) -> impl Iterator<Item = OverlapFinding<'_>> {
        self.answer.findings().filter(|finding| is_error(*finding))
    }

    /// The answer, with every finding.
    #[must_use]
    pub const fn answer(&self) -> &PairingAnswer<'q, 'file, D> {
        &self.answer
    }

    /// Give the answer back.
    #[must_use]
    pub fn into_answer(self) -> PairingAnswer<'q, 'file, D> {
        *self.answer
    }
}

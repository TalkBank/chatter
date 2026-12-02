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
//!
//! The answer keeps, for every point the proposals number, which proposal's
//! mark it is ([`ProposalMark`]): the same map the pairing wrote the indices
//! from, keyed by the point's place in the one collection. So an unsound
//! answer says what its error findings imply ([`UnsoundPairing::implication`]):
//!
//! - [`Implication::Proposals`]: some error is tied to a proposal: an E347
//!   on a proposed opening, an E348 on the end a proposal's digit closed
//!   nothing with, or an E348 on a written end whose fault names an opening
//!   a proposal numbered. A converter withdraws exactly those proposals and
//!   asks again.
//! - [`Implication::WrittenMarkBroken`]: no error is tied to a proposal,
//!   and at least one is not an error of the file as written, so the
//!   proposals together broke a written mark that none of them numbered.
//! - [`Implication::FileAsWritten`]: every error is an error of the file as
//!   written. No withdrawal makes the answer sound; the file itself is wrong.
//!
//! "As written" is the query's own relation, the answer to no proposals.
//! What the document is decides which of these can happen
//! ([`OverlapDocument::AsWritten`]): over a file validation admitted
//! ([`Admitted`]) there is no error as written, and the answer is an
//! [`AdmittedImplication`], which has no `FileAsWritten`.
//!
//! A [`SoundPairing`] is written into the model by
//! [`SoundPairing::apply`] (see the `apply` module), or into the source
//! text by the transform crate's byte-exact splice.

use std::collections::HashSet;
use std::marker::PhantomData;

use super::collect::{ProposedMarks, ProposedPoint, ProposedRelation};
use super::{
    Bottom, BottomStatus, DocumentOrder, FileOverlaps, Opening, OpeningId, OverlapErrorFinding,
    OverlapFinding, PointFacts, Region, Top, TopStatus,
};
use crate::model::{ChatFile, NonEmptyVec, OverlapIndex};
use crate::validation::ValidChatFile;

/// A document an overlap query can be built from: one that holds exactly
/// one [`ChatFile`], with what is known about that file's relation as
/// written.
///
/// The query reads the file once, when it is built, and keeps the document
/// beside the relation, so whatever the document holds besides the model
/// (an admitted transcript's source text) stays tied to that relation. An
/// implementation returns the same file on every call.
pub trait OverlapDocument {
    /// What is known about the file's relation as written: [`Unchecked`],
    /// or [`Admitted`] when validation admitted the file. It decides what an
    /// unsound answer can imply ([`UnsoundPairing::implication`]).
    type AsWritten: AsWrittenState;

    /// The model the relation is built from, with its state as proof.
    fn overlap_file(&self) -> OverlapFile<'_, Self::AsWritten>;
}

impl OverlapDocument for ChatFile {
    type AsWritten = Unchecked;

    fn overlap_file(&self) -> OverlapFile<'_, Unchecked> {
        OverlapFile::unchecked(self)
    }
}

/// A validated file has no E347 or E348 as written: both are errors, and no
/// rule selection turns them off.
impl OverlapDocument for ValidChatFile {
    type AsWritten = Admitted;

    fn overlap_file(&self) -> OverlapFile<'_, Admitted> {
        OverlapFile::admitted(self)
    }
}

/// Keeps outside crates from adding a third state: the two below are the
/// only things known about a file as written.
mod sealed {
    pub trait Sealed {}
    impl Sealed for super::Unchecked {}
    impl Sealed for super::Admitted {}
}

/// What is known about a queried file's relation as written, and so what
/// an unsound answer about it can imply. Sealed: [`Unchecked`] and
/// [`Admitted`] are the two states.
pub trait AsWrittenState: sealed::Sealed {
    /// What [`UnsoundPairing::implication`] returns for a file in this
    /// state.
    type Implication: Clone + std::fmt::Debug + PartialEq + Eq;

    /// Conclude from the one attribution every state shares: the proposals
    /// the error findings are tied to, in document order, each once
    /// (`implicated`), or none. `all_as_written` answers, when asked,
    /// whether every error is one the file as written already has; a state
    /// that knows the answer does not ask. Called by
    /// [`UnsoundPairing::implication`].
    fn conclude(
        implicated: Option<NonEmptyVec<OpeningId>>,
        all_as_written: impl FnOnce() -> bool,
    ) -> Self::Implication;
}

/// A file nothing is known about as written: it may hold E347 or E348, so
/// an unsound answer can be the file's own fault
/// ([`Implication::FileAsWritten`]). The state of a plain [`ChatFile`].
#[derive(Clone, Copy, Debug)]
pub enum Unchecked {}

/// A file validation admitted: as written it has no E347 and no E348, so
/// an unsound answer is always the proposals' doing
/// ([`AdmittedImplication`]). Proven by the [`ValidChatFile`] an
/// [`OverlapFile`] in this state is made from.
#[derive(Clone, Copy, Debug)]
pub enum Admitted {}

impl AsWrittenState for Unchecked {
    type Implication = Implication;

    fn conclude(
        implicated: Option<NonEmptyVec<OpeningId>>,
        all_as_written: impl FnOnce() -> bool,
    ) -> Implication {
        match implicated {
            Some(proposals) => Implication::Proposals(proposals),
            None => match all_as_written() {
                true => Implication::FileAsWritten,
                false => Implication::WrittenMarkBroken,
            },
        }
    }
}

impl AsWrittenState for Admitted {
    type Implication = AdmittedImplication;

    /// The file as written has no error, so an error no proposal is tied
    /// to is one the proposals caused: `all_as_written` is never asked.
    fn conclude(
        implicated: Option<NonEmptyVec<OpeningId>>,
        _all_as_written: impl FnOnce() -> bool,
    ) -> AdmittedImplication {
        match implicated {
            Some(proposals) => AdmittedImplication::Proposals(proposals),
            None => AdmittedImplication::WrittenMarkBroken,
        }
    }
}

/// A document's file in a known state: the value an [`OverlapDocument`]
/// lends a query. `OverlapFile<'_, Admitted>` is made only from a
/// [`ValidChatFile`], so the state is a proof, not a label a document
/// could claim.
#[derive(Debug)]
pub struct OverlapFile<'file, State: AsWrittenState> {
    file: &'file ChatFile,
    state: PhantomData<State>,
}

impl<'file> OverlapFile<'file, Unchecked> {
    /// A file nothing is known about as written.
    #[must_use]
    pub const fn unchecked(file: &'file ChatFile) -> Self {
        Self {
            file,
            state: PhantomData,
        }
    }
}

impl<'file> OverlapFile<'file, Admitted> {
    /// A file validation admitted.
    #[must_use]
    pub const fn admitted(file: &'file ValidChatFile) -> Self {
        Self {
            file: file.document(),
            state: PhantomData,
        }
    }
}

impl<'file, State: AsWrittenState> OverlapFile<'file, State> {
    /// The model.
    #[must_use]
    pub const fn file(&self) -> &'file ChatFile {
        self.file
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
        let file = document.overlap_file().file();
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

    /// Every mark the proposal numbers, with its facts: its opening, then
    /// the end closing its region when the region is closed. Both carry
    /// [`Self::index`]. The one statement of what a proposal numbers, read
    /// by the pairing and by both writers.
    pub fn marks(&self) -> impl Iterator<Item = (ProposalMark, &'q PointFacts)> + use<'q> {
        let opening = self.opening;
        std::iter::once((ProposalMark::Opening(opening), self.opening_facts)).chain(
            self.closing_facts
                .map(|facts| (ProposalMark::Closing(opening), facts)),
        )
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
        // Every point a proposal numbers, with which mark of which proposal
        // it is. Points are distinct: proposals name distinct openings, and
        // distinct regions close at distinct ends.
        let marks: ProposedMarks = self
            .proposals
            .iter()
            .flat_map(|proposal| {
                proposal.marks().map(|(mark, facts)| {
                    (
                        facts.order(),
                        ProposedPoint {
                            index: proposal.index,
                            mark,
                        },
                    )
                })
            })
            .collect();
        let relation = ProposedRelation::collect(self.query.file, marks);
        PairingAnswer {
            proposals: self,
            relation,
        }
    }
}

/// A mark one proposal numbers: its opening, or the end that closes the
/// opening's region, which carries the same index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProposalMark {
    /// The opening of the proposal for this opening.
    Opening(OpeningId),
    /// The end closing the region of the proposal for this opening.
    Closing(OpeningId),
}

impl ProposalMark {
    /// The proposal's opening: the id the proposal was admitted for.
    #[must_use]
    pub const fn proposal(self) -> OpeningId {
        match self {
            Self::Opening(opening) | Self::Closing(opening) => opening,
        }
    }
}

/// What a finding's mark is in an answer: a mark some proposal numbered,
/// a written end whose fault names a proposal's opening, or a mark the
/// proposals have nothing to do with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindingMark {
    /// A proposal numbered the mark: withdrawing that proposal takes the
    /// digit away.
    Proposed(ProposalMark),
    /// The mark is a written end (an E348) whose fault names this opening,
    /// which a proposal numbered: a bare end whose only candidate is that
    /// numbered region (`EndFault::MissingIndex` with
    /// `RequiredCloseIndex::Unique`), or a numbered end whose side's latest
    /// open region is it (`EndFault::WrongIndex`). The end fails to match
    /// that proposal's digit.
    NamesProposal(OpeningId),
    /// No proposal numbered the mark or the opening its fault names: its
    /// index, or its absence, is the file's own.
    Written,
}

impl FindingMark {
    /// The proposal (its opening) the finding is tied to, if any.
    #[must_use]
    pub const fn proposal(self) -> Option<OpeningId> {
        match self {
            Self::Proposed(mark) => Some(mark.proposal()),
            Self::NamesProposal(opening) => Some(opening),
            Self::Written => None,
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
    /// The relation with the marks it was collected from.
    relation: ProposedRelation,
}

impl<'q, 'file, D: OverlapDocument + ?Sized> PairingAnswer<'q, 'file, D> {
    /// The relation: settled sets with their partners, proposals and
    /// unresolved openings with their reasons.
    #[must_use]
    pub const fn overlaps(&self) -> &FileOverlaps {
        self.relation.overlaps()
    }

    /// The proposals the answer is about.
    #[must_use]
    pub const fn proposals(&self) -> &IndexProposals<'q, 'file, D> {
        &self.proposals
    }

    /// What validation would report about the written result (E347, W347,
    /// E348), from the same classification validation uses.
    pub fn findings(&self) -> impl Iterator<Item = OverlapFinding<'_>> {
        self.overlaps().findings()
    }

    /// Whether writing the proposals would produce an error finding: sound
    /// when it produces no E347 and no E348 (a W347 warning, an unindexed
    /// opening left unresolved, does not make it unsound). Only a
    /// [`SoundPairing`] can be written.
    ///
    /// # Errors
    /// [`UnsoundPairing`], holding the answer, when a finding is an error;
    /// its [`implication`](UnsoundPairing::implication) says what to do.
    pub fn sound(self) -> Result<SoundPairing<'q, 'file, D>, UnsoundPairing<'q, 'file, D>> {
        // Any error finding, on a proposed mark or a written one, makes the
        // answer unsound.
        let has_error = self.overlaps().errors().next().is_some();
        match has_error {
            false => Ok(SoundPairing {
                proposals: self.proposals,
                overlaps: self.relation.into_overlaps(),
            }),
            true => Err(UnsoundPairing {
                answer: Box::new(self),
            }),
        }
    }

    /// The mark an error finding of this answer is on (the point validation
    /// would report: the unresolved opening of an E347, the stray end of an
    /// E348), and for a written end, the proposal its fault names.
    fn mark_of(&self, finding: OverlapErrorFinding<'_>) -> FindingMark {
        if let Some(mark) = self.relation.mark_at(finding.point()) {
            return FindingMark::Proposed(mark);
        }
        // A written mark. Only an end's fault can name an opening, and only
        // one of the end's own side decides whether the end closes a region.
        let named = match finding {
            OverlapErrorFinding::StrayEnd(stray) => stray.fault().own_side_opening(),
            OverlapErrorFinding::UnresolvedIndexed(..) => None,
        };
        // The answer's ids are the queried file's, so `open` names an
        // opening of this relation; it is tied to a proposal when a proposal
        // was admitted for it.
        let proposed = named.filter(|&open| {
            self.proposals
                .proposals()
                .iter()
                .any(|proposal| proposal.opening() == open)
        });
        match proposed {
            Some(open) => FindingMark::NamesProposal(open),
            None => FindingMark::Written,
        }
    }

    /// The error findings (E347, E348), each with the mark it is on, in
    /// report order.
    fn attributed_errors(&self) -> impl Iterator<Item = (OverlapErrorFinding<'_>, FindingMark)> {
        self.overlaps()
            .errors()
            .map(|finding| (finding, self.mark_of(finding)))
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

    /// Both parts, for the typed writer ([`Self::apply`]).
    pub(super) fn into_parts(self) -> (IndexProposals<'q, 'file, D>, FileOverlaps) {
        (self.proposals, self.overlaps)
    }
}

/// What an unsound answer's error findings imply for the proposals: the
/// decision a converter makes next, about a file nothing is known about as
/// written. See the module documentation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Implication {
    /// Some error finding is tied to a proposal ([`FindingMark::proposal`]).
    /// These are the openings of every such proposal, each once, in
    /// document order: withdrawing exactly these removes those findings'
    /// proposed digits. Ask again without them.
    Proposals(NonEmptyVec<OpeningId>),
    /// No error finding is tied to a proposal, and at least one is not an
    /// error of the file as written: the proposals together broke a
    /// written mark (a digit moved a pairing away from it, say). No single
    /// proposal is named; withdraw some and ask again.
    WrittenMarkBroken,
    /// Every error finding is an error of the file as written, on a mark no
    /// proposal numbered. No set of proposals makes the answer sound: the
    /// file itself is wrong.
    FileAsWritten,
}

/// What an unsound answer's error findings imply about a file validation
/// admitted: [`Implication`] without `FileAsWritten`, which such a file
/// cannot have, so a caller has no arm it cannot reach.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AdmittedImplication {
    /// Some error finding is tied to a proposal: as
    /// [`Implication::Proposals`].
    Proposals(NonEmptyVec<OpeningId>),
    /// No error finding is tied to a proposal: the proposals together broke
    /// a written mark, as [`Implication::WrittenMarkBroken`].
    WrittenMarkBroken,
}

/// A pairing answer whose written result would have an error finding.
#[derive(Debug)]
pub struct UnsoundPairing<'q, 'file, D: ?Sized = ChatFile> {
    /// Boxed: the refusal stays small beside the sound pairing.
    answer: Box<PairingAnswer<'q, 'file, D>>,
}

impl<'q, 'file, D: OverlapDocument + ?Sized> UnsoundPairing<'q, 'file, D> {
    /// The error findings (E347, E348) that make it unsound, in report
    /// order.
    pub fn errors(&self) -> impl Iterator<Item = OverlapErrorFinding<'_>> {
        self.answer.overlaps().errors()
    }

    /// The error findings, each with the mark it is on: a proposal's
    /// opening (E347), the end a proposal numbered (E348), a written end
    /// whose fault names a proposal's opening (E348), or a mark no proposal
    /// has to do with.
    pub fn attributed_errors(
        &self,
    ) -> impl Iterator<Item = (OverlapErrorFinding<'_>, FindingMark)> {
        self.answer.attributed_errors()
    }

    /// What the error findings imply: the proposals to withdraw, a written
    /// mark the proposals broke, or (for a file not known to be valid) a
    /// file wrong as written. The type is the document's state's
    /// ([`AsWrittenState::Implication`]): [`Implication`] for a plain
    /// [`ChatFile`], [`AdmittedImplication`] for an admitted file.
    #[must_use]
    pub fn implication(&self) -> <D::AsWritten as AsWrittenState>::Implication {
        let query = self.answer.proposals.query;
        // The one attribution every state shares: the proposal of every
        // error tied to one, put in document order of the proposal's
        // opening (the order proposals are kept in) and each kept once.
        let mut implicated: Vec<OpeningId> = self
            .attributed_errors()
            .filter_map(|(_, mark)| mark.proposal())
            .collect();
        implicated.sort_unstable_by_key(|&opening| query.overlaps.opening_facts(opening).order());
        implicated.dedup();
        // Every error is the file's own when the file as written has an
        // error on the same point: ids and points are the queried file's,
        // as proposals add no point, and a point is an opening (E347) or an
        // end (E348), so the point decides the code too. Asked only by a
        // state that does not already know the answer.
        let all_as_written = || {
            let as_written: Vec<DocumentOrder> = query
                .overlaps
                .errors()
                .map(|finding| finding.point())
                .collect();
            self.errors()
                .all(|finding| as_written.contains(&finding.point()))
        };
        <D::AsWritten as AsWrittenState>::conclude(
            NonEmptyVec::try_from(implicated).ok(),
            all_as_written,
        )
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

//! The file-level CA overlap relation: which bottom openings (`⌊`) answer
//! which top openings (`⌈`), and how every overlap region closes.
//!
//! [`OverlapPoint`](crate::model::OverlapPoint) is a lexical fact about one
//! marker; nothing in a single point says which other point it belongs with.
//! [`FileOverlaps`] is that relation, built once per file by
//! [`FileOverlaps::of`] and read by every consumer: validation (E347, W347,
//! E348), `chatter inspect overlaps` and any later layout or timing work.
//! There is no second cross-utterance matcher (`extract_overlap_info` in
//! `alignment::helpers` remains a within-utterance positional view for onset
//! estimation and pairs nothing across utterances).
//!
//! # The type graph
//!
//! ```text
//! &ChatFile --observe_points_and_turns--> TurnsGrouped --pair--> FileOverlaps
//! ```
//!
//! The observation pass carries its point events and associated turn timeline
//! into pairing. The timeline borrows speakers and keeps each utterance's
//! range of top openings. Pairing needs no second document walk or separate
//! prefix index. The result holds two arenas, one of [`Top`] and one of
//! [`Bottom`], in document order; a [`TopId`] indexes only the first and a
//! [`BottomId`] only the second, so a bottom answering a bottom, or a top
//! answering a top, is unrepresentable.
//!
//! Every opening ends in exactly one status:
//!
//! - **settled**: paired by evidence a reader can check in the text, either an
//!   overlap index on both ends ([`PairingEvidence::Indexed`]) or a rule that
//!   leaves one choice ([`PairingEvidence::Rule`]);
//! - **proposed**: paired only by a preference ([`PreferenceRule`]), "every top
//!   gets its first answer before any top gets a second". A proposal is never
//!   settled: the data can contradict it, and only an index (written by a
//!   person's decision) settles it. Proposals are owed work, not diagnostics;
//! - **unresolved**: with a closed reason ([`UnresolvedTop`],
//!   [`UnresolvedBottom`]). Validation reports one diagnostic per unresolved
//!   opening.
//!
//! Closing marks are a separate, per-speaker relation: each region is
//! [`Region::Closed`] or [`Region::OnsetOnly`] (legal: a start-only overlap
//! asserts nothing about where simultaneous speech stopped), and an end that
//! closes nothing is a [`StrayEnd`] with its [`EndFault`].
//!
//! # Asking about a file that is not written yet
//!
//! [`OverlapQuery`] holds a document (any [`OverlapDocument`]) with its
//! file's relation; [`IndexProposals`] admits indices for some of its
//! unindexed openings, and [`IndexProposals::pair`] answers with the
//! relation the file would have with them written in, through the same
//! collection and pairing. Findings ([`OverlapFinding`]) are classified
//! once, by [`FileOverlaps::findings`], for validation and for that answer;
//! [`PairingAnswer::sound`] turns an answer with no error finding into the
//! [`SoundPairing`] a writer of the indices takes ([`SoundPairing::apply`]
//! writes them into the model), and an answer with one into an
//! [`UnsoundPairing`] whose implication says what to do next: withdraw the
//! proposals the error findings are tied to, or stop because the file
//! itself is wrong, or know that the proposals broke a written mark
//! ([`UnsoundPairing::implication`]). Over a file validation admitted the
//! file cannot be wrong as written, and the implication's type
//! ([`AdmittedImplication`]) has no such case. [`OverlapQuery::region_content`]
//! reads the words and events of one region from the model, finding its
//! marks by the same walk that numbers them for the collection.
//!
//! # The matching rule
//!
//! An indexed bottom considers the latest turn to use that top index,
//! regardless of distance. A new source turn using the index retires the
//! previous one. A turn groups consecutive utterances by the same speaker.
//! An unindexed bottom looks back at most [`OVERLAP_REACH`] utterances and
//! stops at an earlier turn of its own speaker unless that utterance carries
//! bottom marks. A speaker's successive bottoms answer tops in document
//! order. One top may be answered by several speakers (1:N).

mod apply;
mod closings;
mod collect;
mod findings;
mod pair;
mod query;
mod region;
mod segment;
mod turns;

pub use apply::{IndexWriteFailure, IndexedChatFile};
pub use findings::{OverlapErrorFinding, OverlapFinding};
pub use query::{
    Admitted, AdmittedImplication, AsWrittenState, FindingMark, Implication, IndexProposal,
    IndexProposals, OverlapDocument, OverlapFile, OverlapQuery, PairingAnswer, ProposalError,
    ProposalMark, SoundPairing, Unchecked, UnsoundPairing,
};
pub use region::{RegionContent, RegionExtent, RegionItem};
pub use segment::{PartialWord, PointSegment, SegmentEnd, SegmentItem, WordPart};

use itertools::Itertools as _;

use crate::Location;
use crate::indices::UtteranceIdx;
use crate::model::{
    ChatFile, NonEmptyVec, OverlapIndex, OverlapPointKind, SpeakerCode, WrittenTiming,
};

/// How many utterances back an unindexed bottom may look for its top, and
/// how far forward an unindexed top's partner may lie.
pub const OVERLAP_REACH: usize = 30;

/// How far beyond [`OVERLAP_REACH`] a partner is still looked for, only to
/// tell "out of reach" from "no partner at all" in a diagnostic.
const OVERLAP_HORIZON: usize = 2 * OVERLAP_REACH;

/// A point's position among all the file's overlap points: document order,
/// across utterances and across sides.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DocumentOrder(usize);

/// A point's position among its own utterance's overlap points, in the
/// order the shared walk yields them; only that walk numbers one. With the
/// utterance it finds the point again in the model without a source
/// location.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct PointWithin(usize);

/// The facts every overlap point in the relation carries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PointFacts {
    order: DocumentOrder,
    utterance: UtteranceIdx,
    within: PointWithin,
    speaker: SpeakerCode,
    index: Option<OverlapIndex>,
    location: Location,
    utterance_location: Location,
    utterance_timing: Option<WrittenTiming>,
}

impl PointFacts {
    /// Where the walk finds the point: its utterance and its number within
    /// it.
    const fn place(&self) -> (UtteranceIdx, PointWithin) {
        (self.utterance, self.within)
    }

    /// The point's place in document order.
    #[must_use]
    pub const fn order(&self) -> DocumentOrder {
        self.order
    }

    /// Position of the point's utterance among the file's utterances.
    #[must_use]
    pub const fn utterance(&self) -> UtteranceIdx {
        self.utterance
    }

    /// Speaker of the point's utterance.
    #[must_use]
    pub const fn speaker(&self) -> &SpeakerCode {
        &self.speaker
    }

    /// The overlap index written on the marker, if any.
    #[must_use]
    pub const fn index(&self) -> Option<OverlapIndex> {
        self.index
    }

    /// Where a diagnostic about this point points: the marker itself, or its
    /// utterance when the marker carries no position of its own.
    #[must_use]
    pub const fn location(&self) -> Location {
        self.location.or(self.utterance_location)
    }

    /// The marker's own location: where its bytes are in the source, or
    /// [`Location::Unlocated`] for a model with no source (JSON). Unlike
    /// [`location`](Self::location), never the utterance's.
    #[must_use]
    pub const fn mark_location(&self) -> Location {
        self.location
    }

    /// The main tier of the point's utterance.
    #[must_use]
    pub const fn utterance_location(&self) -> Location {
        self.utterance_location
    }

    /// The utterance's main-tier media bullet, when it has a parsed one.
    #[must_use]
    pub const fn utterance_timing(&self) -> Option<WrittenTiming> {
        self.utterance_timing
    }
}

/// Declares one side-typed point wrapper; the wrappers differ only in which
/// side and edge they stand for, and that difference is the type.
macro_rules! point_type {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, Debug, PartialEq, Eq)]
        pub struct $name(PointFacts);

        impl $name {
            /// The point's utterance, speaker, index and location.
            pub const fn facts(&self) -> &PointFacts {
                &self.0
            }
        }
    };
}

point_type!(
    /// A top-begin marker `⌈`: the speaker who was talking when another
    /// started. Built only by the relation's collection phase.
    TopOpening
);
point_type!(
    /// A bottom-begin marker `⌊`: the speaker who started during another's
    /// talk. Built only by the relation's collection phase.
    BottomOpening
);
point_type!(
    /// A top-end marker `⌉`.
    TopEnd
);
point_type!(
    /// A bottom-end marker `⌋`.
    BottomEnd
);

/// A top opening's place in [`FileOverlaps::tops`]. Minted only by the
/// relation; it indexes the file it came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TopId(usize);

/// A bottom opening's place in [`FileOverlaps::bottoms`]. Minted only by the
/// relation; it indexes the file it came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BottomId(usize);

/// Either opening, for relations (regions, stray ends) that hold both kinds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpeningId {
    /// A `⌈`.
    Top(TopId),
    /// A `⌊`.
    Bottom(BottomId),
}

impl OpeningId {
    /// The kind of the opening mark (`⌈` or `⌊`).
    #[must_use]
    pub const fn kind(self) -> OverlapPointKind {
        match self {
            Self::Top(_) => OverlapPointKind::TopOverlapBegin,
            Self::Bottom(_) => OverlapPointKind::BottomOverlapBegin,
        }
    }

    /// The kind of the end that closes its region (`⌉` or `⌋`).
    #[must_use]
    pub const fn closing_kind(self) -> OverlapPointKind {
        match self {
            Self::Top(_) => OverlapPointKind::TopOverlapEnd,
            Self::Bottom(_) => OverlapPointKind::BottomOverlapEnd,
        }
    }
}

/// What makes a pairing settled. There is no preference variant: a
/// preference is a [`PreferenceRule`] on a proposal, never evidence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PairingEvidence {
    /// The same overlap index on the top and on the bottom.
    Indexed(OverlapIndex),
    /// An unindexed pairing that the matching rule leaves no choice about.
    Rule(StrictRule),
}

/// The unindexed pairings the matching rule settles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrictRule {
    /// One candidate turn, and its first top this speaker has not answered
    /// is also the first top nobody has answered.
    SoleTurnNextOpen,
    /// One candidate turn whose every top already has an answer: a further
    /// speaker answering the same onset (1:N).
    FurtherAnswerInSoleTurn,
}

/// The preferences that propose, but never settle, an unindexed pairing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreferenceRule {
    /// One candidate turn; the bottom skips an answered top for the first
    /// unanswered one (INDENT's consumption).
    SkipAnsweredTop,
    /// Several candidate turns, exactly one of which still has an unanswered
    /// top.
    OnlyTurnWithOpenTop,
    /// Several candidate turns, all of whose tops are answered: a further 1:N
    /// answer, given to the nearest turn.
    FurtherAnswerToNearestTurn,
}

impl PairingEvidence {
    /// Stable snake-case name, for reports.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Indexed(_) => "indexed",
            Self::Rule(rule) => rule.as_str(),
        }
    }
}

impl StrictRule {
    /// Stable snake-case name, for reports.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SoleTurnNextOpen => "sole_turn_next_open",
            Self::FurtherAnswerInSoleTurn => "further_answer_in_sole_turn",
        }
    }
}

impl PreferenceRule {
    /// Stable snake-case name, for reports.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SkipAnsweredTop => "skip_answered_top",
            Self::OnlyTurnWithOpenTop => "only_turn_with_open_top",
            Self::FurtherAnswerToNearestTurn => "further_answer_to_nearest_turn",
        }
    }
}

/// A bottom that answers a top, with the evidence that settles it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SettledAnswer {
    bottom: BottomId,
    evidence: PairingEvidence,
}

impl SettledAnswer {
    /// The answering bottom.
    #[must_use]
    pub const fn bottom(&self) -> BottomId {
        self.bottom
    }

    /// Why the pairing is settled.
    #[must_use]
    pub const fn evidence(&self) -> PairingEvidence {
        self.evidence
    }
}

/// A bottom that a preference, and nothing stronger, pairs with a top.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProposedAnswer {
    bottom: BottomId,
    preference: PreferenceRule,
}

impl ProposedAnswer {
    /// The proposed answering bottom.
    #[must_use]
    pub const fn bottom(&self) -> BottomId {
        self.bottom
    }

    /// The preference that proposes it.
    #[must_use]
    pub const fn preference(&self) -> PreferenceRule {
        self.preference
    }
}

/// A settled overlap set: one top and at least one answer (1:N is the type).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OverlapSet {
    answers: NonEmptyVec<SettledAnswer>,
    proposed: Vec<ProposedAnswer>,
}

impl OverlapSet {
    /// The settled answers, in document order.
    #[must_use]
    pub const fn answers(&self) -> &NonEmptyVec<SettledAnswer> {
        &self.answers
    }

    /// Further answers only a preference proposes, in document order.
    #[must_use]
    pub fn proposed(&self) -> &[ProposedAnswer] {
        &self.proposed
    }
}

/// Why a top opening has no answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnresolvedTop {
    /// No compatible bottom follows during this opening's reach.
    NoPartner,
    /// Only the top speaker's own bottoms follow within reach.
    SameSpeaker {
        /// The nearest such bottom.
        own: BottomId,
    },
    /// The nearest other-speaker bottom is beyond [`OVERLAP_REACH`].
    OutOfReach {
        /// That bottom.
        nearest: BottomId,
    },
    /// A bottom within reach could have answered it but went to another top,
    /// or chose among several turns including this one.
    Ambiguous {
        /// The bottom it lost or shares.
        contested: BottomId,
    },
}

/// At least two values: the candidates of an ambiguous choice.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AtLeastTwo<T> {
    first: T,
    second: T,
    rest: Vec<T>,
}

impl<T> AtLeastTwo<T> {
    /// The first value. Total: there always is one.
    pub const fn first(&self) -> &T {
        &self.first
    }

    /// Every value, in order.
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        [&self.first, &self.second].into_iter().chain(&self.rest)
    }
}

/// Why a bottom opening answers no top.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UnresolvedBottom {
    /// No compatible top precedes during this opening's reach.
    NoPartner,
    /// The only tops in reach are ones this speaker already answered: a
    /// second floor mark for one onset.
    Repeated {
        /// The nearest top this speaker already answered.
        already: TopId,
    },
    /// The only top in reach is the bottom speaker's own.
    SameSpeaker {
        /// That top.
        own: TopId,
    },
    /// An available top lies beyond [`OVERLAP_REACH`], behind the speaker's
    /// own earlier turn, or before a top the speaker already answered.
    OutOfReach {
        /// The nearest such top.
        nearest: TopId,
    },
    /// Tops of two or more turns are unanswered and in reach.
    Ambiguous {
        /// The first unanswered top of each candidate turn, nearest first.
        /// The matching proceeds with the first, so later bottoms see the
        /// state CLAN INDENT would.
        candidates: AtLeastTwo<TopId>,
    },
}

/// The reason an opening is unresolved, without its evidence: the closed set
/// reports and diagnostics name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum UnresolvedReason {
    /// No partner within the horizon.
    NoPartner,
    /// A second bottom by one speaker for one onset.
    Repeated,
    /// Only the opening speaker's own markers are in reach.
    SameSpeaker,
    /// The partner is beyond reach.
    OutOfReach,
    /// Several partners are possible.
    Ambiguous,
}

impl UnresolvedReason {
    /// Stable snake-case name, for reports.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NoPartner => "no_partner",
            Self::Repeated => "repeated",
            Self::SameSpeaker => "same_speaker",
            Self::OutOfReach => "out_of_reach",
            Self::Ambiguous => "ambiguous",
        }
    }
}

impl UnresolvedTop {
    /// The reason, without its evidence.
    #[must_use]
    pub const fn reason(&self) -> UnresolvedReason {
        match self {
            Self::NoPartner => UnresolvedReason::NoPartner,
            Self::SameSpeaker { .. } => UnresolvedReason::SameSpeaker,
            Self::OutOfReach { .. } => UnresolvedReason::OutOfReach,
            Self::Ambiguous { .. } => UnresolvedReason::Ambiguous,
        }
    }
}

impl UnresolvedBottom {
    /// The reason, without its evidence.
    #[must_use]
    pub const fn reason(&self) -> UnresolvedReason {
        match self {
            Self::NoPartner => UnresolvedReason::NoPartner,
            Self::Repeated { .. } => UnresolvedReason::Repeated,
            Self::SameSpeaker { .. } => UnresolvedReason::SameSpeaker,
            Self::OutOfReach { .. } => UnresolvedReason::OutOfReach,
            Self::Ambiguous { .. } => UnresolvedReason::Ambiguous,
        }
    }
}

/// Where a top opening stands in the relation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TopStatus {
    /// At least one settled answer.
    Settled(OverlapSet),
    /// Answers proposed by preference only.
    Proposed(NonEmptyVec<ProposedAnswer>),
    /// No answer.
    Unresolved(UnresolvedTop),
}

/// Where a bottom opening stands in the relation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BottomStatus {
    /// It answers this top, with this evidence.
    Settled {
        /// The answered top.
        top: TopId,
        /// Why the pairing is settled.
        evidence: PairingEvidence,
    },
    /// A preference proposes this top.
    Proposed {
        /// The proposed top.
        top: TopId,
        /// The preference.
        preference: PreferenceRule,
    },
    /// It answers no top.
    Unresolved(UnresolvedBottom),
}

/// A top opening and its status.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Top {
    opening: TopOpening,
    status: TopStatus,
}

impl Top {
    /// The marker.
    #[must_use]
    pub const fn opening(&self) -> &TopOpening {
        &self.opening
    }

    /// Its status in the relation.
    #[must_use]
    pub const fn status(&self) -> &TopStatus {
        &self.status
    }
}

/// A bottom opening and its status.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bottom {
    opening: BottomOpening,
    status: BottomStatus,
}

impl Bottom {
    /// The marker.
    #[must_use]
    pub const fn opening(&self) -> &BottomOpening {
        &self.opening
    }

    /// Its status in the relation.
    #[must_use]
    pub const fn status(&self) -> &BottomStatus {
        &self.status
    }
}

/// A region closed by the same speaker, side and overlap index. The
/// variants make a top region closed by a bottom end unrepresentable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClosedRegion {
    /// `⌈ ... ⌉`.
    Top {
        /// The opening.
        begin: TopId,
        /// The closing mark.
        end: TopEnd,
    },
    /// `⌊ ... ⌋`.
    Bottom {
        /// The opening.
        begin: BottomId,
        /// The closing mark.
        end: BottomEnd,
    },
}

/// One overlap region of one speaker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Region {
    /// Opened and closed.
    Closed(ClosedRegion),
    /// Opened and never closed: legal, the end of simultaneous speech is not
    /// asserted.
    OnsetOnly(OpeningId),
}

impl Region {
    /// The opening the region begins at.
    #[must_use]
    pub const fn opening(&self) -> OpeningId {
        match self {
            Self::Closed(ClosedRegion::Top { begin, .. }) => OpeningId::Top(*begin),
            Self::Closed(ClosedRegion::Bottom { begin, .. }) => OpeningId::Bottom(*begin),
            Self::OnsetOnly(opening) => *opening,
        }
    }

    /// The facts of the end that closes the region, or `None` for an
    /// onset-only region.
    #[must_use]
    pub const fn closing_facts(&self) -> Option<&PointFacts> {
        match self {
            Self::Closed(ClosedRegion::Top { end, .. }) => Some(end.facts()),
            Self::Closed(ClosedRegion::Bottom { end, .. }) => Some(end.facts()),
            Self::OnsetOnly(_) => None,
        }
    }
}

/// A closing mark of either side.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Closing {
    /// `⌉`.
    Top(TopEnd),
    /// `⌋`.
    Bottom(BottomEnd),
}

impl Closing {
    /// The point's facts.
    #[must_use]
    pub const fn facts(&self) -> &PointFacts {
        match self {
            Self::Top(end) => end.facts(),
            Self::Bottom(end) => end.facts(),
        }
    }
}

/// Why an end closes nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndFault {
    /// The speaker has no open region of this side.
    NoOpenRegion,
    /// The speaker's open region with this index is of the other side.
    WrongSide {
        /// That region's opening.
        open: OpeningId,
    },
    /// The speaker's open regions of this side carry another index.
    WrongIndex {
        /// The latest such opening.
        open: OpeningId,
    },
    /// The bare close has only numbered candidates on its side.
    MissingIndex(RequiredCloseIndex),
}

/// The evidence available for a bare end that needs a number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RequiredCloseIndex {
    /// Exactly one numbered region can supply the index.
    Unique {
        /// The candidate opening.
        open: OpeningId,
        /// Its written index.
        index: OverlapIndex,
    },
    /// Multiple numbered regions are open. The source must identify one.
    Ambiguous,
}

impl EndFault {
    /// Stable snake-case name, for reports.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NoOpenRegion => "no_open_region",
            Self::WrongSide { .. } => "wrong_side",
            Self::WrongIndex { .. } => "wrong_index",
            Self::MissingIndex(_) => "missing_index",
        }
    }

    /// The opening of the end's own side the end failed to match, when the
    /// evidence names one: the only numbered candidate of a bare end
    /// (`MissingIndex` with `Unique`), or the latest open region of a
    /// numbered end's side (`WrongIndex`). `WrongSide` names a region of the
    /// other side, which decides nothing about whether this end closes one
    /// of its own, so it is not here; [`Self::related_opening`] includes it.
    #[must_use]
    pub const fn own_side_opening(self) -> Option<OpeningId> {
        match self {
            Self::WrongIndex { open }
            | Self::MissingIndex(RequiredCloseIndex::Unique { open, .. }) => Some(open),
            Self::WrongSide { .. }
            | Self::NoOpenRegion
            | Self::MissingIndex(RequiredCloseIndex::Ambiguous) => None,
        }
    }

    /// The associated opening when the evidence names one.
    #[must_use]
    pub const fn related_opening(self) -> Option<OpeningId> {
        match self {
            Self::WrongSide { open }
            | Self::WrongIndex { open }
            | Self::MissingIndex(RequiredCloseIndex::Unique { open, .. }) => Some(open),
            Self::NoOpenRegion | Self::MissingIndex(RequiredCloseIndex::Ambiguous) => None,
        }
    }
}

/// A closing mark that closes no region.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrayEnd {
    end: Closing,
    fault: EndFault,
}

impl StrayEnd {
    /// The mark.
    #[must_use]
    pub const fn end(&self) -> &Closing {
        &self.end
    }

    /// Why it closes nothing.
    #[must_use]
    pub const fn fault(&self) -> EndFault {
        self.fault
    }
}

/// An opening of either side with its id and status: one item of
/// [`FileOverlaps::openings`].
#[derive(Clone, Copy, Debug)]
pub enum Opening<'a> {
    /// A `⌈` and its status.
    Top(TopId, &'a Top),
    /// A `⌊` and its status.
    Bottom(BottomId, &'a Bottom),
}

impl<'a> Opening<'a> {
    /// The opening's id.
    #[must_use]
    pub const fn id(&self) -> OpeningId {
        match self {
            Self::Top(id, _) => OpeningId::Top(*id),
            Self::Bottom(id, _) => OpeningId::Bottom(*id),
        }
    }

    /// The opening's facts.
    #[must_use]
    pub const fn facts(&self) -> &'a PointFacts {
        match self {
            Self::Top(_, top) => top.opening.facts(),
            Self::Bottom(_, bottom) => bottom.opening.facts(),
        }
    }

    /// The opening with its reason, when the relation leaves it unresolved.
    #[must_use]
    pub const fn unresolved(&self) -> Option<Unresolved<'a>> {
        match self {
            Self::Top(_, top) => match &top.status {
                TopStatus::Unresolved(reason) => Some(Unresolved::Top(&top.opening, reason)),
                TopStatus::Settled(_) | TopStatus::Proposed(_) => None,
            },
            Self::Bottom(_, bottom) => match &bottom.status {
                BottomStatus::Unresolved(reason) => {
                    Some(Unresolved::Bottom(&bottom.opening, reason))
                }
                BottomStatus::Settled { .. } | BottomStatus::Proposed { .. } => None,
            },
        }
    }
}

/// An unresolved opening of either side, for document-order iteration.
#[derive(Clone, Copy, Debug)]
pub enum Unresolved<'a> {
    /// A top with no answer.
    Top(&'a TopOpening, &'a UnresolvedTop),
    /// A bottom that answers no top.
    Bottom(&'a BottomOpening, &'a UnresolvedBottom),
}

impl Unresolved<'_> {
    /// The opening's facts.
    #[must_use]
    pub const fn facts(&self) -> &PointFacts {
        match self {
            Self::Top(top, _) => top.facts(),
            Self::Bottom(bottom, _) => bottom.facts(),
        }
    }

    /// The reason, without its evidence.
    #[must_use]
    pub const fn reason(&self) -> UnresolvedReason {
        match self {
            Self::Top(_, reason) => reason.reason(),
            Self::Bottom(_, reason) => reason.reason(),
        }
    }
}

/// The CA overlap relation of one file. See the module documentation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileOverlaps {
    tops: Vec<Top>,
    bottoms: Vec<Bottom>,
    regions: Vec<Region>,
    stray_ends: Vec<StrayEnd>,
}

impl FileOverlaps {
    /// Build the relation for a file: the only way to make one from what
    /// the file says.
    #[must_use]
    pub fn of(file: &ChatFile) -> Self {
        Self::with_marks(file, &collect::ProposedMarks::new())
    }

    /// Build the relation the file would have with these marks' indices
    /// written at their points: the pairing query's route into the one
    /// collection and pairing, through [`collect::ProposedRelation::collect`]
    /// only, which keeps the marks with the relation.
    fn with_marks(file: &ChatFile, proposed: &collect::ProposedMarks) -> Self {
        match turns::TurnsGrouped::collect(file, proposed) {
            Some(grouped) => pair::pair(grouped),
            // A file without a single CA overlap point: the relation is
            // empty, and no speaker turn needs grouping.
            None => Self {
                tops: Vec::new(),
                bottoms: Vec::new(),
                regions: Vec::new(),
                stray_ends: Vec::new(),
            },
        }
    }

    /// Whether the file has no CA overlap point at all.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        // Every opening yields exactly one region, so regions add nothing.
        self.tops.is_empty() && self.bottoms.is_empty() && self.stray_ends.is_empty()
    }

    /// Every top opening, in document order.
    #[must_use]
    pub fn tops(&self) -> &[Top] {
        &self.tops
    }

    /// Every bottom opening, in document order.
    #[must_use]
    pub fn bottoms(&self) -> &[Bottom] {
        &self.bottoms
    }

    /// The top an id names.
    #[must_use]
    pub fn top(&self, id: TopId) -> &Top {
        // In bounds: ids are minted from this arena's positions only.
        &self.tops[id.0]
    }

    /// The bottom an id names.
    #[must_use]
    pub fn bottom(&self, id: BottomId) -> &Bottom {
        // In bounds: ids are minted from this arena's positions only.
        &self.bottoms[id.0]
    }

    /// Ids of the tops, in document order.
    pub fn top_ids(&self) -> impl Iterator<Item = TopId> {
        (0..self.tops.len()).map(TopId)
    }

    /// Ids of the bottoms, in document order.
    pub fn bottom_ids(&self) -> impl Iterator<Item = BottomId> {
        (0..self.bottoms.len()).map(BottomId)
    }

    /// Whether `id` names an opening of this relation. An id minted by
    /// another file's relation may not.
    #[must_use]
    pub const fn contains(&self, id: OpeningId) -> bool {
        match id {
            OpeningId::Top(TopId(position)) => position < self.tops.len(),
            OpeningId::Bottom(BottomId(position)) => position < self.bottoms.len(),
        }
    }

    /// The facts of either opening.
    #[must_use]
    pub fn opening_facts(&self, id: OpeningId) -> &PointFacts {
        match id {
            OpeningId::Top(top) => self.top(top).opening().facts(),
            OpeningId::Bottom(bottom) => self.bottom(bottom).opening().facts(),
        }
    }

    /// The settled sets, one per top that has a settled answer, in document
    /// order.
    pub fn sets(&self) -> impl Iterator<Item = (TopId, &TopOpening, &OverlapSet)> {
        self.top_ids()
            .zip(&self.tops)
            .filter_map(|(id, top)| match &top.status {
                TopStatus::Settled(set) => Some((id, &top.opening, set)),
                TopStatus::Proposed(_) | TopStatus::Unresolved(_) => None,
            })
    }

    /// Every opening with its id and status, tops and bottoms merged in
    /// document order. Each arena is already in document order, so the
    /// merge collects and sorts nothing.
    pub fn openings(&self) -> impl Iterator<Item = Opening<'_>> {
        let tops = self
            .tops
            .iter()
            .enumerate()
            .map(|(position, top)| Opening::Top(TopId(position), top));
        let bottoms = self
            .bottoms
            .iter()
            .enumerate()
            .map(|(position, bottom)| Opening::Bottom(BottomId(position), bottom));
        tops.merge_by(bottoms, |top, bottom| {
            top.facts().order() < bottom.facts().order()
        })
    }

    /// Every unresolved opening, tops and bottoms merged in document order.
    pub fn unresolved(&self) -> impl Iterator<Item = Unresolved<'_>> {
        self.openings().filter_map(|opening| opening.unresolved())
    }

    /// The region `id` begins. Every opening begins exactly one region, and
    /// regions are in document order of their openings, so the region is
    /// found by binary search, not by a scan.
    #[must_use]
    pub fn region_of(&self, id: OpeningId) -> &Region {
        let order = self.opening_facts(id).order();
        let at = self
            .regions
            .partition_point(|region| self.opening_facts(region.opening()).order() < order);
        // In bounds: the opening's own region is at `at`.
        &self.regions[at]
    }

    /// Every region, in document order of its opening.
    #[must_use]
    pub fn regions(&self) -> &[Region] {
        &self.regions
    }

    /// Every end that closes nothing, in document order.
    #[must_use]
    pub fn stray_ends(&self) -> &[StrayEnd] {
        &self.stray_ends
    }
}

//! Attribution results and the machine-readable report.

use talkbank_model::model::SpeakerCode;

use super::{DiarizationTimeline, TrackOwnership};

/// Why an utterance was left unchanged instead of reassigned.
///
/// Serialized as snake_case in [`RediarizeOutcome`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FlagReason {
    /// The utterance carries no media time bullet, so it cannot be placed
    /// on the diarization timeline.
    NoBullet,
    /// The utterance has a bullet but no diarization turn overlaps it.
    NoOverlappingTurn,
    /// The written bullet is empty or backward. This can surface when a
    /// library caller admits the input with E362 disabled.
    NonPositiveBullet,
}

impl std::fmt::Display for FlagReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoBullet => write!(f, "no time bullet"),
            Self::NoOverlappingTurn => write!(f, "no overlapping diarization turn"),
            Self::NonPositiveBullet => write!(f, "empty or backward time bullet"),
        }
    }
}

/// An utterance the transform could not confidently reattribute. Carries
/// the 0-based main-tier position and the speaker it kept, so the caller
/// can review or route it to human adjudication.
///
/// The serde field names (`utterance_index`, `kept_speaker`, `reason`)
/// are the machine-readable summary contract (see [`RediarizeOutcome`]);
/// renaming a field is a breaking change to that contract.
#[derive(Debug, Clone, serde::Serialize)]
pub struct FlaggedUtterance {
    /// 0-based position of the utterance among main-tier lines.
    pub utterance_index: usize,
    /// The speaker the utterance kept (unchanged) because it could not be
    /// confidently reattributed.
    pub kept_speaker: SpeakerCode,
    /// Why the reattribution was declined.
    pub reason: FlagReason,
}

/// The outcome of a completed [`super::rediarize`] pass and the report
/// serialized by `chatter experimental speakers rediarize --summary-json`.
///
/// The report borrows the producer label from the same timeline used for
/// attribution. The `source` field is `null` when no label was supplied.
#[derive(Debug, serde::Serialize)]
pub struct RediarizeOutcome<'timeline> {
    source: Option<&'timeline str>,
    pub(super) reassigned: usize,
    pub(super) unchanged: usize,
    pub(super) flagged: Vec<FlaggedUtterance>,
    pub(super) contested: Vec<ContestedUtterance>,
}

impl<'timeline> RediarizeOutcome<'timeline> {
    pub(super) fn for_timeline(timeline: &'timeline DiarizationTimeline) -> Self {
        Self {
            source: timeline.source(),
            reassigned: 0,
            unchanged: 0,
            flagged: Vec::new(),
            contested: Vec::new(),
        }
    }

    /// Producer provenance from the admitted timeline.
    pub const fn source(&self) -> Option<&'timeline str> {
        self.source
    }

    /// Utterances whose speaker changed.
    pub const fn reassigned(&self) -> usize {
        self.reassigned
    }

    /// Utterances whose speaker stayed the same, including flagged ones.
    pub const fn unchanged(&self) -> usize {
        self.unchanged
    }

    /// Utterances the pass could not reattribute, in source order.
    pub fn flagged(&self) -> &[FlaggedUtterance] {
        &self.flagged
    }

    /// Utterances that met the requested contestation threshold, in source order.
    pub fn contested(&self) -> &[ContestedUtterance] {
        &self.contested
    }
}

/// An utterance whose time was meaningfully split between tracks.
///
/// Reported, not declined: the winner is still the best available answer and
/// the utterance is still reattributed to it. This makes the mixed-utterance
/// population visible in every run rather than only in a separate census.
/// The serde field names (`utterance_index`, `assigned`, `ownership`) are the
/// machine-readable summary contract; renaming one is a breaking change to it.
#[derive(Debug, Clone)]
pub struct ContestedUtterance {
    /// 0-based position of the utterance among main-tier lines.
    pub utterance_index: usize,
    /// The whole distribution, so a reader can see the split rather than
    /// being told a verdict about it.
    pub ownership: TrackOwnership,
}

/// `assigned` is SERIALIZED but not STORED.
///
/// It was a field beside `ownership`, with a doc saying "which is
/// `ownership.winner()`": two representations of one fact held together by a
/// comment, and nothing enforcing the equality. Any future rule that assigns a
/// speaker for a reason other than the winner (a tie-break policy, an operator
/// override) would have set one and left the other describing a different
/// verdict, and the JSON would have said two things.
///
/// Derived at serialization instead, so the documented wire contract is
/// byte-identical and the two cannot drift.
impl serde::Serialize for ContestedUtterance {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut row = serializer.serialize_struct("ContestedUtterance", 3)?;
        row.serialize_field("utterance_index", &self.utterance_index)?;
        row.serialize_field("assigned", self.ownership.winner())?;
        row.serialize_field("ownership", &self.ownership)?;
        row.end()
    }
}

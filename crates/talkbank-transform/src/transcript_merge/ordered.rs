//! Forward-only source admission and assembly. Headers remain source events,
//! and an utterance's dependent tiers never leave their owning AST node.
//!
//! Each source is admitted in its own coordinate space: the reference as
//! [`ReferenceIdx`], the donor as [`DonorIdx`]. A frontier comparison
//! therefore always holds one of each, and the records it produces name a
//! reference and a donor utterance by type rather than by a [`MergeOrigin`]
//! that could be either.

use super::draft_order::DraftOrderPolicy;
use super::gem_exterior::GemMarker;
use super::participants::ParticipantAdditions;
use super::receipt::{
    BulletPreservation, DependentTierPreservation, GuessBasis, InsertedUtterance, OrderDecision,
    OrderGuess, OutputUtterance, RetainedUtterance, SourcePosition, TimedAnchor, UntimedRun,
};
use super::*;
use std::collections::VecDeque;
use std::num::NonZeroUsize;
use talkbank_model::model::{MediaTiming, ParticipantEntries, ParticipantEntry};
use talkbank_model::validation::DeferredTimingChatRef;
use talkbank_model::{ErrorFreeLine, WriteChat};

mod assembly;
mod section_timing;
mod source;

use assembly::AdmittedMerge;
pub(super) use assembly::EmittedReference;
use source::{SourceAdmission, SourceUtterance};

use section_timing::SectionTiming;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Placement {
    Timed,
    SourceOrder,
}

/// One source's utterance coordinate space.
pub(super) trait SourceSide: Copy + Into<MergeOrigin> {
    /// What assembly carries from one of this source's utterances to its
    /// output receipt besides its origin: nothing for a retained reference
    /// utterance (cloned whole), the stripped tier record for a donor one.
    type Carried;
}
impl SourceSide for ReferenceIdx {
    type Carried = ();
}
impl SourceSide for DonorIdx {
    type Carried = DependentTierPreservation;
}

/// Where one item stands relative to another: the answer of every ordering
/// comparison here, read from the first item's side.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Precedence {
    /// The first item goes before the other.
    Before,
    /// The first item goes after the other.
    After,
}

impl Precedence {
    fn reverse(self) -> Self {
        match self {
            Self::Before => Self::After,
            Self::After => Self::Before,
        }
    }
}

/// Bounds are copied only from selected source AST time anchors. Missing bounds
/// remain unknown; neither endpoint is a fabricated utterance timestamp.
#[derive(Clone, Copy)]
struct OrderBounds {
    lower: Option<u64>,
    upper: Option<u64>,
}

impl OrderBounds {
    fn precedes(&self, other: &Self) -> Option<Precedence> {
        if matches!((self.upper, other.lower), (Some(left), Some(right)) if left < right) {
            Some(Precedence::Before)
        } else if matches!((other.upper, self.lower), (Some(left), Some(right)) if left < right) {
            Some(Precedence::After)
        } else {
            None
        }
    }
}

struct HeaderEvent {
    header: Box<Header>,
    location: talkbank_model::Location,
}

impl HeaderEvent {
    fn into_line(self) -> Line {
        // Merging reads only error-free documents, whose headers record no
        // recovery, so the merged line is built new.
        Line::header(self.location, *self.header)
    }
}

/// Position is admitted once while the immutable utterance enters the source.
/// Neither the AST nor its position can be edited through an admitted cursor.
struct PositionedUtterance<I: SourceSide> {
    utterance: Box<Utterance>,
    origin: I,
    position: SourcePosition<I>,
    carried: I::Carried,
    order: OrderBounds,
    // Enclosing observed intervals, used only with explicit correspondence.
    // Unlike start-order bounds, overlap does not establish precedence.
    interval_order: CorrespondenceBounds,
}

impl<I: SourceSide> PositionedUtterance<I> {
    fn start(&self) -> Option<u64> {
        self.position.start()
    }
}

struct CorrespondenceBounds(OrderBounds);

impl CorrespondenceBounds {
    fn precedes(&self, other: &Self) -> Option<Precedence> {
        self.0.precedes(&other.0)
    }
}

enum SourceEvent<'gem, I: SourceSide> {
    Header(HeaderEvent),
    Section(SectionBoundary<'gem>),
    Utterance(PositionedUtterance<I>),
    End(HeaderEvent),
}

/// A section marker's source-supplied timing bracket, never an invented instant.
struct SectionBoundary<'gem> {
    header: HeaderEvent,
    bracket: SectionBracket,
    gem: Option<GemMarker<'gem>>,
}

/// Section ordering evidence from the same two source neighbors.
#[derive(Clone, Copy)]
pub(super) struct SectionBracket {
    previous_start: Option<u64>,
    timing: SectionTiming,
}

impl SectionBracket {
    pub(super) fn admit(previous: Option<MediaTiming>, next: Option<MediaTiming>) -> Self {
        Self {
            previous_start: previous.map(MediaTiming::start_ms),
            timing: SectionTiming::admit(
                previous.map(MediaTiming::end_ms),
                next.map(MediaTiming::start_ms),
            ),
        }
    }
}

impl SectionBoundary<'_> {
    fn source_order(&self) -> OrderBounds {
        OrderBounds {
            lower: self.bracket.previous_start,
            upper: self.bracket.timing.observed_bounds().upper,
        }
    }

    fn precedes<I: SourceSide>(
        &self,
        utterance: &PositionedUtterance<I>,
    ) -> Result<Precedence, DraftOrderReason> {
        self.bracket
            .timing
            .precedes_start(utterance.start())
            .ok_or_else(|| self.ambiguous_utterance(utterance))
    }

    fn ambiguous_utterance<I: SourceSide>(
        &self,
        utterance: &PositionedUtterance<I>,
    ) -> DraftOrderReason {
        let observed = self.bracket.timing.observed_bounds();
        DraftOrderReason::Section {
            header: self.header.header.to_chat_string(),
            previous_end: observed.lower,
            next_start: observed.upper,
            competing: utterance.origin.into(),
        }
    }

    /// Exactly one direction must be supported by the two section brackets.
    fn precedes_section(
        &self,
        other: &SectionBoundary<'_>,
    ) -> Result<Precedence, DraftOrderReason> {
        self.bracket
            .timing
            .unique_precedence(&other.bracket.timing)
            .ok_or_else(|| self.ambiguous_section(other))
    }

    fn ambiguous_section(&self, other: &SectionBoundary<'_>) -> DraftOrderReason {
        DraftOrderReason::Sections {
            reference: self.header.header.to_chat_string(),
            donor: other.header.header.to_chat_string(),
        }
    }
}

/// Only the admission walk can construct this queue. Consumers can inspect the
/// frontier and consume it; there is no sorting or random-access mutation seam.
struct OrderedSource<'gem, I: SourceSide> {
    events: VecDeque<SourceEvent<'gem, I>>,
}

fn copied_header(header: &Header, location: talkbank_model::Location) -> HeaderEvent {
    HeaderEvent {
        header: Box::new(header.clone()),
        location,
    }
}

/// Reconciled donor metadata is an explicit opening-header exception. Body
/// headers are never admitted through this channel.
pub(super) struct OpeningAdditions {
    participants: Vec<ParticipantEntry>,
    events: VecDeque<HeaderEvent>,
}

impl OpeningAdditions {
    pub(super) fn from_donor(participants: ParticipantAdditions<'_>) -> Result<Self, MergeError> {
        let mut events = VecDeque::new();
        let mut comment_seen = false;
        for line in participants
            .opening_source()
            .lines()
            .iter()
            .take_while(|line| !starts_body(line))
        {
            if let Line::Header(header) = line {
                let span = header.location();
                if let Header::ID(id) = header.as_ref() {
                    if comment_seen {
                        return Err(MergeError::DonorMetadataOrder);
                    }
                    // A blank speaker matches no retained one, so it is copied.
                    if id
                        .speaker
                        .written()
                        .is_none_or(|speaker| participants.copy_id(speaker))
                    {
                        events.push_back(copied_header(header.header(), span));
                    }
                } else if matches!(header.as_ref(), Header::Comment { .. }) {
                    comment_seen = true;
                    events.push_back(copied_header(header.header(), span));
                }
            }
        }
        Ok(Self {
            participants: participants.into_inserted(),
            events,
        })
    }
}

fn starts_body(line: &Line) -> bool {
    match line {
        // A refused line may have been a tier, so it ends the opening as one.
        Line::Utterance(_) | Line::Unreadable(_) | Line::Record(_) => true,
        Line::Header(header) => matches!(
            header.as_ref(),
            Header::BeginGem { .. } | Header::EndGem { .. } | Header::LazyGem { .. }
        ),
    }
}

fn is_end(line: &Line) -> bool {
    matches!(line, Line::Header(header) if matches!(header.as_ref(), Header::End))
}

fn inject_headers<I: SourceSide>(
    admission: &mut SourceAdmission<'_, I>,
    additions: &mut VecDeque<HeaderEvent>,
) {
    for event in additions.drain(..) {
        admission.header(event);
    }
}

pub(super) fn merge<R>(
    reference: DeferredTimingChatRef<'_>,
    donor: DeferredTimingChatRef<'_>,
    retain: &[SpeakerCode],
    strip_tiers: &[String],
    mut additions: OpeningAdditions,
    placement: Placement,
    selection: Option<&SourceBoundDonorSelection<'_>>,
) -> Result<Assembled<R>, MergeError> {
    let retained = |speaker: &SpeakerCode| retain.contains(speaker);
    // Where donor opening metadata joins the reference: before the first body
    // line, or before `@End` when the reference has no body (a header-only
    // reference). `None` only for a document with neither, which gets the
    // metadata after its last line. A count of opening lines cannot express the
    // header-only case: it equals the line count, and the injection was skipped.
    let opening_end = reference
        .lines()
        .iter()
        .position(|line| starts_body(line) || is_end(line));
    let last_id = reference
        .lines()
        .iter()
        .take(opening_end.unwrap_or(reference.lines().len()))
        .enumerate()
        .rev()
        .find_map(|(index, line)| {
            matches!(line, Line::Header(header) if matches!(header.as_ref(), Header::ID(_)))
                .then_some(index)
        });
    let mut reference_admission = SourceAdmission::<ReferenceIdx>::new(placement);
    let mut reference_fates = Vec::new();
    let timed_gem = selection.and_then(SourceBoundDonorSelection::timed_gem);
    for (index, line) in reference.error_free_lines().iter().enumerate() {
        if Some(index) == opening_end {
            inject_headers(&mut reference_admission, &mut additions.events);
        }
        match line {
            ErrorFreeLine::Header(header) => {
                let span = header.location();
                let event = if let Header::Participants { entries } = header.as_ref() {
                    let mut combined =
                        Vec::with_capacity(entries.len() + additions.participants.len());
                    combined.extend(entries.iter().cloned());
                    combined.append(&mut additions.participants);
                    HeaderEvent {
                        header: Box::new(Header::Participants {
                            entries: ParticipantEntries::new(combined),
                        }),
                        location: span,
                    }
                } else {
                    copied_header(header.header(), span)
                };
                if let Some(marker) = timed_gem.and_then(|gem| gem.marker_at(header)) {
                    reference_admission.section(event, Some(marker));
                } else {
                    reference_admission.header(event);
                }
            }
            ErrorFreeLine::Utterance(utterance) => {
                let origin = ReferenceIdx::new(UtteranceIdx::new(reference_fates.len()));
                let fate = if retained(&utterance.main.speaker) {
                    reference_admission.utterance(SourceUtterance::retain(utterance, origin)?)?;
                    ReferenceFate::Retained
                } else {
                    ReferenceFate::DroppedNotRetained {
                        speaker: utterance.main.speaker.clone(),
                    }
                };
                reference_fates.push(fate);
            }
        }
        if Some(index) == last_id {
            // Consume only the leading IDs from the one ordered metadata
            // queue. The constructor refuses an ID after a comment, so this
            // preserves donor order while satisfying CHAT's contiguous ID block.
            while additions
                .events
                .front()
                .is_some_and(|event| matches!(event.header.as_ref(), Header::ID(_)))
            {
                if let Some(event) = additions.events.pop_front() {
                    reference_admission.header(event);
                }
            }
        }
    }
    if opening_end.is_none() {
        inject_headers(&mut reference_admission, &mut additions.events);
    }
    let mut donor_admission = SourceAdmission::<DonorIdx>::new(placement);
    let mut donor_fates = Vec::new();
    let donor_opening_end = selection.is_none().then(|| {
        donor
            .lines()
            .iter()
            .take_while(|line| !starts_body(line))
            .count()
    });
    let mut source_headers = selection.map(SourceBoundDonorSelection::headers);
    for (index, line) in donor.error_free_lines().iter().enumerate() {
        match line {
            ErrorFreeLine::Header(header) => {
                if matches!(header.as_ref(), Header::End) {
                    continue;
                }
                let span = header.location();
                // The first utterance ends opening-metadata reconciliation,
                // even when that utterance is excluded by speaker authority.
                if let Some(contexts) = &mut source_headers {
                    let context = contexts.next().ok_or(MergeError::InvalidDonorSelection)?;
                    match context {
                        selection::HeaderContext::Opening => {}
                        selection::HeaderContext::Body(bracket) => {
                            donor_admission
                                .bound_section(copied_header(header.header(), span), bracket);
                        }
                    }
                } else if donor_opening_end.is_some_and(|end| index >= end) {
                    donor_admission.header(copied_header(header.header(), span));
                }
            }
            ErrorFreeLine::Utterance(utterance) => {
                let origin = DonorIdx::new(UtteranceIdx::new(donor_fates.len()));
                let fate = if retained(&utterance.main.speaker) {
                    DonorFate::ExcludedByRetain
                } else {
                    donor_admission.utterance(SourceUtterance::insert(
                        utterance,
                        origin,
                        strip_tiers,
                    )?)?;
                    DonorFate::Inserted
                };
                donor_fates.push(fate);
            }
        }
    }
    AdmittedMerge {
        reference: reference_admission.finish(),
        donor: donor_admission.finish(),
        reference_fates,
        donor_fates,
        placement,
        // The selection's policies were bound against `reference` itself
        // (`SourceBoundDonorSelection::bind`), so they are read, not matched.
        relative_order: selection.and_then(SourceBoundDonorSelection::relative_order),
        draft_order: match selection {
            Some(selected) => selected.draft_order(),
            None => super::draft_order::DraftOrderPolicy::Strict,
        },
    }
    .assemble()
}

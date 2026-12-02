//! Forward-only source admission and assembly. Headers remain source events,
//! and an utterance's dependent tiers never leave their owning AST node.
//!
//! Each source is admitted in its own coordinate space: the reference as
//! [`ReferenceIdx`], the donor as [`DonorIdx`]. A frontier comparison
//! therefore always holds one of each, and the records it produces name a
//! reference and a donor utterance by type rather than by a [`MergeOrigin`]
//! that could be either.

use super::receipt::{
    BulletPreservation, DependentTierPreservation, GuessBasis, OrderDecision, OrderGuess,
    OutputUtterance, Preservation, SourcePosition, TimedAnchor, UntimedRun,
};
use super::*;
use std::collections::{VecDeque, vec_deque::IntoIter};
use std::iter::Peekable;
use std::num::NonZeroUsize;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Placement {
    Timed,
    SourceOrder,
}

/// One source's utterance coordinate space.
pub(super) trait SourceSide: Copy + Into<MergeOrigin> {}
impl SourceSide for ReferenceIdx {}
impl SourceSide for DonorIdx {}

/// Bounds are copied only from selected source AST time anchors. Missing bounds
/// remain unknown; neither endpoint is a fabricated utterance timestamp.
struct OrderBounds {
    lower: Option<u64>,
    upper: Option<u64>,
}

impl OrderBounds {
    fn precedes(&self, other: &Self) -> Option<bool> {
        if matches!((self.upper, other.lower), (Some(left), Some(right)) if left < right) {
            Some(true)
        } else if matches!((other.upper, self.lower), (Some(left), Some(right)) if left < right) {
            Some(false)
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
struct PositionedUtterance<I> {
    utterance: Box<Utterance>,
    origin: I,
    position: SourcePosition<I>,
    dependent_tiers: DependentTierPreservation,
    order: OrderBounds,
    // Enclosing observed intervals, used only with explicit correspondence.
    // Unlike start-order bounds, overlap does not establish precedence.
    interval_order: CorrespondenceBounds,
}

impl<I> PositionedUtterance<I> {
    fn start(&self) -> Option<u64> {
        self.position.start()
    }
}

struct CorrespondenceBounds(OrderBounds);

impl CorrespondenceBounds {
    fn precedes(&self, other: &Self) -> Option<bool> {
        self.0.precedes(&other.0)
    }
}

enum SourceEvent<I> {
    Header(HeaderEvent),
    Section(SectionBoundary),
    Utterance(PositionedUtterance<I>),
    End(HeaderEvent),
}

/// A section marker's source-supplied timing bracket, never an invented instant.
struct SectionBoundary {
    header: HeaderEvent,
    previous_end: Option<u64>,
    next_start: Option<u64>,
    order: OrderBounds,
}

/// Exactly one direction is supported by the two section brackets.
enum SectionOrder {
    Before,
    After,
}

impl SectionBoundary {
    fn has_ordered_neighbors(&self) -> bool {
        !matches!((self.previous_end, self.next_start), (Some(before), Some(after)) if before > after)
    }

    fn precedes<I: SourceSide>(
        &self,
        utterance: &PositionedUtterance<I>,
    ) -> Result<bool, DraftOrderReason> {
        if self.has_ordered_neighbors() {
            if matches!((self.next_start, utterance.start()), (Some(next), Some(start)) if start >= next)
            {
                return Ok(true);
            }
            if self
                .previous_end
                .is_some_and(|previous| utterance.start().is_some_and(|start| start < previous))
            {
                return Ok(false);
            }
        }
        Err(self.ambiguous_utterance(utterance))
    }

    fn ambiguous_utterance<I: SourceSide>(
        &self,
        utterance: &PositionedUtterance<I>,
    ) -> DraftOrderReason {
        DraftOrderReason::Section {
            header: self.header.header.to_chat_string(),
            previous_end: self.previous_end,
            next_start: self.next_start,
            competing: utterance.origin.into(),
        }
    }

    fn precedes_section(&self, other: &Self) -> Result<SectionOrder, DraftOrderReason> {
        let ordered_neighbors = self.has_ordered_neighbors() && other.has_ordered_neighbors();
        let before = ordered_neighbors
            && matches!((self.next_start, other.previous_end), (Some(left), Some(right)) if left <= right);
        let after = ordered_neighbors
            && matches!((other.next_start, self.previous_end), (Some(left), Some(right)) if left <= right);
        match (before, after) {
            (true, false) => return Ok(SectionOrder::Before),
            (false, true) => return Ok(SectionOrder::After),
            // Neither proof, or mutually contradictory proofs at a shared
            // instant. Utterance tie policy does not order section headers.
            (false, false) | (true, true) => {}
        }
        Err(self.ambiguous_section(other))
    }

    fn ambiguous_section(&self, other: &Self) -> DraftOrderReason {
        DraftOrderReason::Sections {
            reference: self.header.header.to_chat_string(),
            donor: other.header.header.to_chat_string(),
        }
    }
}

/// During admission, a section has its preceding neighbor but not yet its
/// following neighbor, and an untimed utterance has the anchor before its run
/// but not the one after. Only `finish` can issue the fully bracketed stream.
enum PendingEvent<I> {
    BoundSection(SectionBoundary),
    Header(HeaderEvent),
    Section {
        header: HeaderEvent,
        previous_end: Option<u64>,
        previous_start: Option<u64>,
    },
    Utterance(PendingUtterance<I>),
    End(HeaderEvent),
}

struct PendingUtterance<I> {
    utterance: Box<Utterance>,
    origin: I,
    timing: PendingTiming<I>,
    dependent_tiers: DependentTierPreservation,
}

/// What admission knows of an utterance's timing before the walk ends.
enum PendingTiming<I> {
    Timed {
        start: u64,
        end: u64,
    },
    Untimed {
        /// The timed utterance before the run, if any.
        previous: Option<TimedAnchor<I>>,
        /// One-based place in the run, so the run's last member knows its
        /// length when `finish` meets it first.
        place: NonZeroUsize,
    },
}

/// Only the admission walk can construct this queue. Consumers can inspect the
/// frontier and consume it; there is no sorting or random-access mutation seam.
struct OrderedSource<I> {
    events: Peekable<IntoIter<SourceEvent<I>>>,
}

struct SourceAdmission<I> {
    events: Vec<PendingEvent<I>>,
    previous: Option<TimedAnchor<I>>,
    previous_end: Option<u64>,
    /// Untimed utterances admitted since the last timed one.
    untimed_run: Option<NonZeroUsize>,
    placement: Placement,
}

impl<I: SourceSide> SourceAdmission<I> {
    fn new(placement: Placement) -> Self {
        Self {
            events: Vec::new(),
            previous: None,
            previous_end: None,
            untimed_run: None,
            placement,
        }
    }

    fn header(&mut self, header: HeaderEvent) {
        let event = if matches!(header.header.as_ref(), Header::End) {
            PendingEvent::End(header)
        } else if matches!(
            header.header.as_ref(),
            Header::BeginGem { .. } | Header::EndGem { .. } | Header::LazyGem { .. }
        ) {
            PendingEvent::Section {
                header,
                previous_end: self.previous_end,
                previous_start: self.previous.map(|anchor| anchor.start_ms),
            }
        } else {
            PendingEvent::Header(header)
        };
        self.events.push(event);
    }

    fn utterance(
        &mut self,
        utterance: Box<Utterance>,
        origin: I,
        dependent_tiers: DependentTierPreservation,
    ) -> Result<(), MergeError> {
        if utterance.main.content.has_unparsed_bullets() {
            return Err(MergeError::UnparsedTiming {
                origin: origin.into(),
            });
        }
        let timing = utterance
            .main
            .content
            .bullet
            .as_ref()
            .and_then(talkbank_model::BulletState::as_parsed)
            .map(|bullet| bullet.timing);
        let timing = match (timing, self.placement) {
            (Some(timing), _) => {
                if let Some(previous) = self.previous
                    && timing.start_ms < previous.start_ms
                {
                    return Err(MergeError::SourceTimelineReversal {
                        previous: previous.utterance.into(),
                        current: origin.into(),
                    });
                }
                self.previous = Some(TimedAnchor {
                    utterance: origin,
                    start_ms: timing.start_ms,
                });
                self.previous_end = Some(timing.end_ms);
                self.untimed_run = None;
                PendingTiming::Timed {
                    start: timing.start_ms,
                    end: timing.end_ms,
                }
            }
            (None, Placement::Timed) => {
                return Err(MergeError::UnpositionedUtterance {
                    origin: origin.into(),
                });
            }
            (None, Placement::SourceOrder) => {
                let place = self
                    .untimed_run
                    .map_or(NonZeroUsize::MIN, |run| run.saturating_add(1));
                self.untimed_run = Some(place);
                PendingTiming::Untimed {
                    previous: self.previous,
                    place,
                }
            }
        };
        self.events.push(PendingEvent::Utterance(PendingUtterance {
            utterance,
            origin,
            timing,
            dependent_tiers,
        }));
        Ok(())
    }

    fn finish(self) -> OrderedSource<I> {
        let mut events = VecDeque::with_capacity(self.events.len());
        // Walking backwards, the nearest later timed utterance, the end of
        // the nearest later timed utterance, and the length of the untimed run
        // being walked (known from its last member, met first).
        let mut next: Option<TimedAnchor<I>> = None;
        let mut next_end = None;
        let mut run_length: Option<NonZeroUsize> = None;
        for event in self.events.into_iter().rev() {
            let next_start = next.map(|anchor| anchor.start_ms);
            let admitted = match event {
                PendingEvent::BoundSection(boundary) => SourceEvent::Section(boundary),
                PendingEvent::Header(header) => SourceEvent::Header(header),
                PendingEvent::End(header) => SourceEvent::End(header),
                PendingEvent::Section {
                    header,
                    previous_end,
                    previous_start,
                } => SourceEvent::Section(SectionBoundary {
                    header,
                    previous_end,
                    next_start,
                    order: OrderBounds {
                        lower: previous_start,
                        upper: next_start,
                    },
                }),
                PendingEvent::Utterance(pending) => {
                    let (position, order, interval) = match pending.timing {
                        PendingTiming::Timed { start, end } => {
                            next = Some(TimedAnchor {
                                utterance: pending.origin,
                                start_ms: start,
                            });
                            next_end = Some(end);
                            run_length = None;
                            (
                                SourcePosition::Timed { start_ms: start },
                                OrderBounds {
                                    lower: Some(start),
                                    upper: Some(start),
                                },
                                OrderBounds {
                                    lower: Some(start),
                                    upper: Some(end),
                                },
                            )
                        }
                        PendingTiming::Untimed { previous, place } => {
                            let length = *run_length.get_or_insert(place);
                            let lower = previous.map(|anchor| anchor.start_ms);
                            (
                                SourcePosition::Untimed(UntimedRun {
                                    previous,
                                    next,
                                    length,
                                }),
                                OrderBounds {
                                    lower,
                                    upper: next_start,
                                },
                                OrderBounds {
                                    lower,
                                    upper: next_end,
                                },
                            )
                        }
                    };
                    SourceEvent::Utterance(PositionedUtterance {
                        utterance: pending.utterance,
                        origin: pending.origin,
                        position,
                        dependent_tiers: pending.dependent_tiers,
                        order,
                        interval_order: CorrespondenceBounds(interval),
                    })
                }
            };
            events.push_front(admitted);
        }
        OrderedSource {
            events: events.into_iter().peekable(),
        }
    }
}

impl<I: SourceSide> OrderedSource<I> {
    /// Emit this source's frontier event. An utterance becomes an output
    /// utterance whose receipt carries `decisions`.
    fn emit<R>(
        &mut self,
        lines: &mut Vec<Line>,
        outputs: &mut Vec<OutputUtterance<R>>,
        decisions: impl FnOnce() -> Vec<OrderDecision>,
    ) {
        let Some(event) = self.events.next() else {
            return;
        };
        match event {
            SourceEvent::Header(header) | SourceEvent::End(header) => {
                lines.push(header.into_line())
            }
            SourceEvent::Section(boundary) => lines.push(boundary.header.into_line()),
            SourceEvent::Utterance(positioned) => {
                lines.push(Line::Utterance(positioned.utterance));
                outputs.push(OutputUtterance {
                    origin: positioned.origin.into(),
                    preservation: Preservation {
                        dependent_tiers: positioned.dependent_tiers,
                        terminal_bullet: BulletPreservation::Source,
                    },
                    order: decisions(),
                });
            }
        }
    }
}

/// Both sources have passed placement admission before this type is born.
/// Assembly consumes only source frontiers, so source-relative order and
/// one-origin-per-utterance survive by construction.
struct AdmittedMerge {
    reference: OrderedSource<ReferenceIdx>,
    donor: OrderedSource<DonorIdx>,
    reference_fates: Vec<ReferenceFate>,
    donor_fates: Vec<DonorFate>,
    placement: Placement,
    relative_order: Option<super::relative_order::OrderConstraints>,
    timed_gem: Option<super::gem_exterior::TimedGem>,
    draft_order: super::draft_order::DraftOrderPolicy,
}

/// Only an unresolved ordering frontier is eligible for draft placement.
enum FrontierRefusal {
    Ambiguous(super::draft_order::Ambiguity),
    Fatal(MergeError),
}

impl From<DraftOrderReason> for FrontierRefusal {
    fn from(reason: DraftOrderReason) -> Self {
        Self::Ambiguous(reason.into())
    }
}

/// Which source's frontier event is emitted next.
#[derive(Clone, Copy)]
enum Next {
    Reference,
    Donor,
}

/// One frontier outcome: the source that advances and, when the record must
/// say so, the decision about the donor frontier utterance that it rests on.
/// Every recorded decision concerns the donor frontier, which stays the
/// frontier until it is emitted, so it is held until then.
struct Step {
    next: Next,
    donor_decision: Option<OrderDecision>,
}

impl Step {
    /// An outcome the sources and the output already show.
    fn evident(reference_first: bool) -> Self {
        Self {
            next: if reference_first {
                Next::Reference
            } else {
                Next::Donor
            },
            donor_decision: None,
        }
    }

    /// The reference first by a guess about the donor frontier.
    fn guessed(guess: OrderGuess) -> Self {
        Self {
            next: Next::Reference,
            donor_decision: Some(OrderDecision::Guess(guess)),
        }
    }
}

impl AdmittedMerge {
    /// Decide which frontier event goes next; `None` once both are spent.
    fn step(&mut self) -> Result<Option<Step>, FrontierRefusal> {
        let Self {
            reference,
            donor,
            placement,
            relative_order,
            timed_gem,
            ..
        } = self;
        let placement = *placement;
        let (reference, donor) = match (reference.events.peek(), donor.events.peek()) {
            (None, None) => return Ok(None),
            (Some(_), None) => return Ok(Some(Step::evident(true))),
            (None, Some(_)) => return Ok(Some(Step::evident(false))),
            (Some(reference), Some(donor)) => (reference, donor),
        };
        Ok(Some(match (reference, donor) {
            // End belongs after the donor's remaining source events.
            (SourceEvent::End(_), _) => Step::evident(false),
            (SourceEvent::Header(_), _) => Step::evident(true),
            (SourceEvent::Section(_), SourceEvent::Header(_) | SourceEvent::End(_)) => {
                Step::evident(false)
            }
            (SourceEvent::Section(reference), SourceEvent::Section(donor)) => {
                Step::evident(match placement {
                    Placement::Timed => {
                        matches!(reference.precedes_section(donor)?, SectionOrder::Before)
                    }
                    Placement::SourceOrder => reference
                        .order
                        .precedes(&donor.order)
                        .ok_or_else(|| reference.ambiguous_section(donor))?,
                })
            }
            (SourceEvent::Section(header), SourceEvent::Utterance(utterance)) => {
                let placed = timed_gem.as_ref().and_then(|gem| {
                    let bullet = utterance
                        .utterance
                        .main
                        .content
                        .bullet
                        .as_ref()
                        .and_then(talkbank_model::BulletState::as_parsed)?;
                    gem.place(&header.header.header, utterance.origin, bullet)
                });
                match placed {
                    Some(placement) => Step {
                        next: match placement.exterior {
                            // Before the gem: the donor precedes its `@Bg`.
                            GemExterior::Before => Next::Donor,
                            // After the gem: its `@Eg` precedes the donor.
                            GemExterior::After => Next::Reference,
                        },
                        donor_decision: Some(OrderDecision::GemExterior(placement)),
                    },
                    None => Step::evident(match placement {
                        Placement::Timed => header.precedes(utterance)?,
                        Placement::SourceOrder => header
                            .order
                            .precedes(&utterance.order)
                            .ok_or_else(|| header.ambiguous_utterance(utterance))?,
                    }),
                }
            }
            (SourceEvent::Utterance(utterance), SourceEvent::Section(header)) => {
                Step::evident(match placement {
                    Placement::Timed => !header.precedes(utterance)?,
                    Placement::SourceOrder => !header
                        .order
                        .precedes(&utterance.order)
                        .ok_or_else(|| header.ambiguous_utterance(utterance))?,
                })
            }
            (SourceEvent::Utterance(_), SourceEvent::Header(_) | SourceEvent::End(_)) => {
                Step::evident(false)
            }
            (SourceEvent::Utterance(reference), SourceEvent::Utterance(donor)) => {
                order_utterances(placement, relative_order.as_ref(), reference, donor)?
            }
        }))
    }
}

/// Order two utterance frontiers, one from each source.
fn order_utterances(
    placement: Placement,
    relative_order: Option<&super::relative_order::OrderConstraints>,
    reference: &PositionedUtterance<ReferenceIdx>,
    donor: &PositionedUtterance<DonorIdx>,
) -> Result<Step, FrontierRefusal> {
    let attested = relative_order.and_then(|order| order.precedes(reference.origin, donor.origin));
    let disjoint = reference.interval_order.precedes(&donor.interval_order);
    if matches!((attested, disjoint), (Some(a), Some(b)) if a != b) {
        return Err(FrontierRefusal::Fatal(
            MergeError::RelativeOrderTimingConflict {
                reference: reference.origin,
                donor: donor.origin,
            },
        ));
    }
    // Equal recorded starts: either order is consistent with the
    // recording, so the reference-first serialization is a guess, not
    // acoustic precedence. Missing starts and header brackets are not
    // time ties.
    let tie = match (reference.start(), donor.start()) {
        (Some(left), Some(right)) if left == right => Some(left),
        (Some(_) | None, Some(_) | None) => None,
    };
    let guess_tie = |start_ms| {
        Step::guessed(OrderGuess {
            reference: reference.origin,
            donor: donor.origin,
            basis: GuessBasis::EqualStart { start_ms },
        })
    };
    Ok(match (placement, attested, tie) {
        // Timed admission gave both a start; distinct starts order them.
        (Placement::Timed, _, Some(start_ms)) => guess_tie(start_ms),
        (Placement::Timed, _, None) => Step::evident(reference.start() < donor.start()),
        (Placement::SourceOrder, Some(reference_first), _) => Step::evident(reference_first),
        (Placement::SourceOrder, None, Some(start_ms)) => guess_tie(start_ms),
        (Placement::SourceOrder, None, None) => {
            Step::evident(reference.order.precedes(&donor.order).ok_or(
                FrontierRefusal::Ambiguous(super::draft_order::Ambiguity::Utterances(Box::new(
                    OrderGuess {
                        reference: reference.origin,
                        donor: donor.origin,
                        basis: GuessBasis::UnresolvedBounds {
                            reference: reference.position,
                            donor: donor.position,
                        },
                    },
                ))),
            )?)
        }
    })
}

impl AdmittedMerge {
    fn assemble<R>(mut self) -> Result<MergeDraft<R>, MergeError> {
        let mut lines = Vec::new();
        let mut outputs: Vec<OutputUtterance<R>> = Vec::new();
        let mut draft_order_reviews = Vec::new();
        // Decisions about the donor frontier utterance, held until it is
        // emitted (see `Step`).
        let mut donor_decisions: Vec<OrderDecision> = Vec::new();
        loop {
            let step = match self.step() {
                Ok(None) => break,
                Ok(Some(step)) => step,
                Err(FrontierRefusal::Fatal(error)) => return Err(error),
                Err(FrontierRefusal::Ambiguous(ambiguity)) => {
                    match self.draft_order.resolve(ambiguity, outputs.len())? {
                        super::draft_order::FlaggedResolution::Guess(guess) => Step::guessed(guess),
                        super::draft_order::FlaggedResolution::Review(review) => {
                            draft_order_reviews.push(review);
                            Step::evident(true)
                        }
                    }
                }
            };
            donor_decisions.extend(step.donor_decision);
            match step.next {
                Next::Reference => self.reference.emit(&mut lines, &mut outputs, Vec::new),
                Next::Donor => self.donor.emit(&mut lines, &mut outputs, || {
                    std::mem::take(&mut donor_decisions)
                }),
            }
        }
        if let Some(order) = &self.relative_order {
            order.verify(outputs.iter().map(OutputUtterance::origin))?;
        }
        let errors = talkbank_model::ErrorCollector::new();
        talkbank_model::model::participant::join::report_participant_diagnostics(&lines, &errors);
        let diagnostics = errors.into_vec();
        if !diagnostics.is_empty() {
            return Err(MergeError::InvalidParticipantJoin { diagnostics });
        }
        // Validation is the draft's own transition (`MergeDraft::validate`), so a
        // caller may repair timing between assembly and validation.
        Ok(MergeDraft {
            file: ChatFile::new(lines),
            receipt: Receipt {
                utterances: outputs,
                reference_fates: self.reference_fates,
                donor_fates: self.donor_fates,
                draft_order_reviews,
            },
        })
    }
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
    pub(super) fn from_donor(
        donor: &ChatFile,
        retain: &[SpeakerCode],
        deduped: &std::collections::HashSet<SpeakerCode>,
        participants: Vec<ParticipantEntry>,
    ) -> Result<Self, MergeError> {
        let mut additions = Self {
            participants,
            events: VecDeque::new(),
        };
        let mut comment_seen = false;
        for line in donor.lines().iter().take_while(|line| !starts_body(line)) {
            if let Line::Header(header) = line {
                let span = header.location();
                if let Header::ID(id) = header.as_ref() {
                    if comment_seen {
                        return Err(MergeError::DonorMetadataOrder);
                    }
                    // A blank speaker matches no retained one, so it is copied.
                    if id.speaker.written().is_none_or(|speaker| {
                        !retain.contains(speaker) && !deduped.contains(speaker)
                    }) {
                        additions
                            .events
                            .push_back(copied_header(header.header(), span));
                    }
                } else if matches!(header.as_ref(), Header::Comment { .. }) {
                    comment_seen = true;
                    additions
                        .events
                        .push_back(copied_header(header.header(), span));
                }
            }
        }
        Ok(additions)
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
    admission: &mut SourceAdmission<I>,
    additions: &mut VecDeque<HeaderEvent>,
) {
    for event in additions.drain(..) {
        admission.header(event);
    }
}

pub(super) fn merge<R>(
    reference: &ChatFile,
    donor: &ChatFile,
    retain: &[SpeakerCode],
    strip_tiers: &[String],
    mut additions: OpeningAdditions,
    placement: Placement,
    selection: Option<&SourceBoundDonorSelection<'_>>,
) -> Result<MergeDraft<R>, MergeError> {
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
    for (index, line) in reference.lines().iter().enumerate() {
        if Some(index) == opening_end {
            inject_headers(&mut reference_admission, &mut additions.events);
        }
        match line {
            Line::Unreadable(_) | Line::Record(_) => return Err(MergeError::UnreadableLine),
            Line::Header(header) => {
                let span = header.location();
                let mut event = copied_header(header.header(), span);
                if let Header::Participants { entries } = event.header.as_mut() {
                    let mut combined: Vec<_> = entries.iter().cloned().collect();
                    combined.extend(additions.participants.iter().cloned());
                    *entries = ParticipantEntries::new(combined);
                }
                reference_admission.header(event);
            }
            Line::Utterance(utterance) => {
                let origin = ReferenceIdx(UtteranceIdx::new(reference_fates.len()));
                let fate = if retained(&utterance.main.speaker) {
                    // Cloned whole: a retained utterance's tiers are the source's.
                    reference_admission.utterance(
                        utterance.clone(),
                        origin,
                        DependentTierPreservation::Verbatim,
                    )?;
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
    let donor_opening_end = donor
        .lines()
        .iter()
        .take_while(|line| !starts_body(line))
        .count();
    let mut source_headers = selection.map(|selection| selection.headers().iter());
    for (index, line) in donor.lines().iter().enumerate() {
        match line {
            Line::Unreadable(_) | Line::Record(_) => return Err(MergeError::UnreadableLine),
            Line::Header(header) => {
                let span = header.location();
                // The first utterance ends opening-metadata reconciliation,
                // even when that utterance is excluded by speaker authority.
                if let Some(contexts) = &mut source_headers {
                    let context = contexts.next().ok_or(MergeError::InvalidDonorSelection)?;
                    match context {
                        selection::HeaderContext::Opening | selection::HeaderContext::End => {}
                        selection::HeaderContext::Body(bracket) => {
                            donor_admission.events.push(PendingEvent::BoundSection(
                                SectionBoundary {
                                    header: copied_header(header.header(), span),
                                    previous_end: bracket.previous_end(),
                                    next_start: bracket.next_start(),
                                    order: OrderBounds {
                                        lower: bracket.previous_start(),
                                        upper: bracket.next_start(),
                                    },
                                },
                            ));
                        }
                    }
                } else if index >= donor_opening_end && !matches!(header.as_ref(), Header::End) {
                    donor_admission.header(copied_header(header.header(), span));
                }
            }
            Line::Utterance(utterance) => {
                let origin = DonorIdx(UtteranceIdx::new(donor_fates.len()));
                let fate = if retained(&utterance.main.speaker) {
                    DonorFate::ExcludedByRetain
                } else {
                    let mut utterance = utterance.clone();
                    let before = utterance.dependent_tiers.len();
                    utterance
                        .edit_tiers()
                        .dependent_tiers
                        .retain(|tier| !strip_tiers.iter().any(|kind| kind == tier.kind()));
                    // The only change assembly makes to a donor utterance.
                    let dependent_tiers =
                        NonZeroUsize::new(before - utterance.dependent_tiers.len())
                            .map_or(DependentTierPreservation::Verbatim, |count| {
                                DependentTierPreservation::Stripped { count }
                            });
                    donor_admission.utterance(utterance, origin, dependent_tiers)?;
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
        relative_order: selection.and_then(|selected| selected.relative_order().cloned()),
        timed_gem: selection.and_then(|selected| selected.timed_gem().cloned()),
        draft_order: match selection {
            Some(selected) => selected.draft_order(),
            None => super::draft_order::DraftOrderPolicy::Strict,
        },
    }
    .assemble()
}

#[cfg(test)]
mod section_order_tests {
    use super::*;

    /// Guards: Section ordering admits only one consistent direction.
    /// Kind: policy
    /// Not a type: SectionBoundary retains ordered bounds and the surrounding timed events after
    ///   source admission. SectionOrder closes Before/After; conflicting raw boundary evidence must
    ///   be refused instead of inventing an order. The supplied earlier/later bounds must order in
    ///   both directions and refuse equal overlapping or contradictory boundary intervals.
    /// State: none
    /// Concurrency: none
    #[test]
    fn section_order_requires_one_direction_not_two() {
        let fixture = crate::parse_and_validate(
            include_str!("../../../../corpus/reference/edge-cases/postcodes-and-gems.cha"),
            Default::default(),
        )
        .unwrap();
        let header = fixture.lines().iter().find(|line| {
            matches!(line, Line::Header(header) if matches!(header.as_ref(), Header::BeginGem { .. }))
        }).unwrap();
        let boundary = |previous_end, next_start| {
            let Line::Header(header) = header else {
                panic!("selected fixture section header");
            };
            SectionBoundary {
                header: copied_header(header.header(), header.location()),
                previous_end: Some(previous_end),
                next_start: Some(next_start),
                order: OrderBounds {
                    lower: Some(0),
                    upper: Some(next_start),
                },
            }
        };
        let earlier = boundary(50, 50);
        let later = boundary(100, 100);
        assert!(matches!(
            earlier.precedes_section(&later),
            Ok(SectionOrder::Before)
        ));
        assert!(matches!(
            later.precedes_section(&earlier),
            Ok(SectionOrder::After)
        ));
        assert!(matches!(
            later.precedes_section(&boundary(100, 100)),
            Err(DraftOrderReason::Sections { .. })
        ));
        assert!(matches!(
            boundary(40, 120).precedes_section(&later),
            Err(DraftOrderReason::Sections { .. })
        ));
        assert!(matches!(
            boundary(120, 80).precedes_section(&later),
            Err(DraftOrderReason::Sections { .. })
        ));
    }
}

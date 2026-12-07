//! Admit source events, preserving original order and neighboring timing evidence.

use super::*;
use talkbank_model::ErrorFreeUtterance;

/// During admission, a section has its preceding neighbor but not yet its
/// following neighbor, and an untimed utterance has the anchor before its run
/// but not the one after. Only `finish` can issue the fully bracketed stream.
enum PendingEvent<'gem, I: SourceSide> {
    BoundSection(SectionBoundary<'gem>),
    Header(HeaderEvent),
    Section {
        header: HeaderEvent,
        gem: Option<GemMarker<'gem>>,
        /// The admitted interval of the timed utterance before the section
        /// marker, if any: its start bounds the marker's order, its end the
        /// marker's bracket.
        previous: Option<MediaTiming>,
    },
    Utterance(SourceUtterance<I, PendingTiming<I>>),
    End(HeaderEvent),
}

/// The copied row and its origin travel with the evidence for its current
/// timing phase. Copying and donor tier stripping cannot replace the main tier.
pub(super) struct SourceUtterance<I: SourceSide, Timing> {
    utterance: Box<Utterance>,
    origin: I,
    timing: Timing,
    carried: I::Carried,
}

fn terminal_interval<I: Into<MergeOrigin>>(
    source: ErrorFreeUtterance<'_>,
    origin: I,
) -> Result<Option<MediaTiming>, MergeError> {
    source
        .terminal_timing()
        .map_err(|reason| MergeError::NonPositiveTiming {
            origin: origin.into(),
            reason,
        })
}

impl SourceUtterance<ReferenceIdx, Option<MediaTiming>> {
    pub(super) fn retain(
        source: ErrorFreeUtterance<'_>,
        origin: ReferenceIdx,
    ) -> Result<Self, MergeError> {
        let timing = terminal_interval(source, origin)?;
        Ok(Self {
            utterance: Box::new(source.utterance().clone()),
            origin,
            timing,
            carried: (),
        })
    }
}

impl SourceUtterance<DonorIdx, Option<MediaTiming>> {
    pub(super) fn insert(
        source: ErrorFreeUtterance<'_>,
        origin: DonorIdx,
        strip_tiers: &[String],
    ) -> Result<Self, MergeError> {
        let timing = terminal_interval(source, origin)?;
        let mut utterance = Box::new(source.utterance().clone());
        let before = utterance.dependent_tiers.len();
        utterance
            .edit_tiers()
            .dependent_tiers
            .retain(|tier| !strip_tiers.iter().any(|kind| kind == tier.kind()));
        let carried = DependentTierPreservation::removed(before - utterance.dependent_tiers.len());
        Ok(Self {
            utterance,
            origin,
            timing,
            carried,
        })
    }
}

/// What admission knows of an utterance's timing before the walk ends.
enum PendingTiming<I> {
    /// The admitted end-of-line bullet's timing, carried to the frontier so
    /// no later step reads the bullet from the AST again.
    Timed(MediaTiming),
    Untimed {
        /// The timed utterance before the run, if any.
        previous: Option<TimedAnchor<I>>,
        /// One-based place in the run, so the run's last member knows its
        /// length when `finish` meets it first.
        place: NonZeroUsize,
    },
}

pub(super) struct SourceAdmission<'gem, I: SourceSide> {
    events: Vec<PendingEvent<'gem, I>>,
    /// The last timed utterance admitted, with its interval.
    previous: Option<TimedAnchor<I>>,
    /// Untimed utterances admitted since the last timed one.
    untimed_run: Option<NonZeroUsize>,
    placement: Placement,
}

impl<'gem, I: SourceSide> SourceAdmission<'gem, I> {
    pub(super) fn new(placement: Placement) -> Self {
        Self {
            events: Vec::new(),
            previous: None,
            untimed_run: None,
            placement,
        }
    }

    pub(super) fn header(&mut self, header: HeaderEvent) {
        if matches!(header.header.as_ref(), Header::End) {
            self.events.push(PendingEvent::End(header));
        } else if matches!(
            header.header.as_ref(),
            Header::BeginGem { .. } | Header::EndGem { .. } | Header::LazyGem { .. }
        ) {
            self.section(header, None);
        } else {
            self.events.push(PendingEvent::Header(header));
        }
    }

    pub(super) fn section(&mut self, header: HeaderEvent, gem: Option<GemMarker<'gem>>) {
        self.events.push(PendingEvent::Section {
            header,
            gem,
            previous: self.previous.map(|anchor| anchor.timing),
        });
    }

    /// Carry a donor section bracket already admitted on the original source.
    pub(super) fn bound_section(&mut self, header: HeaderEvent, bracket: SectionBracket) {
        self.events
            .push(PendingEvent::BoundSection(SectionBoundary {
                header,
                bracket,
                gem: None,
            }));
    }

    pub(super) fn utterance(
        &mut self,
        source: SourceUtterance<I, Option<MediaTiming>>,
    ) -> Result<(), MergeError> {
        let SourceUtterance {
            utterance,
            origin,
            timing,
            carried,
        } = source;
        let timing = match (timing, self.placement) {
            (Some(timing), _) => {
                if let Some(previous) = self.previous
                    && timing.start_ms() < previous.timing.start_ms()
                {
                    return Err(MergeError::SourceTimelineReversal {
                        previous: previous.utterance.into(),
                        current: origin.into(),
                    });
                }
                self.previous = Some(TimedAnchor {
                    utterance: origin,
                    timing,
                });
                self.untimed_run = None;
                PendingTiming::Timed(timing)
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
        self.events.push(PendingEvent::Utterance(SourceUtterance {
            utterance,
            origin,
            timing,
            carried,
        }));
        Ok(())
    }

    pub(super) fn finish(self) -> OrderedSource<'gem, I> {
        let mut events = VecDeque::with_capacity(self.events.len());
        // Walking backwards, the nearest later timed utterance (with its
        // interval) and the length of the untimed run being walked (known
        // from its last member, met first).
        let mut next: Option<TimedAnchor<I>> = None;
        let mut run_length: Option<NonZeroUsize> = None;
        for event in self.events.into_iter().rev() {
            let next_start = next.map(|anchor| anchor.timing.start_ms());
            let admitted = match event {
                PendingEvent::BoundSection(boundary) => SourceEvent::Section(boundary),
                PendingEvent::Header(header) => SourceEvent::Header(header),
                PendingEvent::End(header) => SourceEvent::End(header),
                PendingEvent::Section {
                    header,
                    gem,
                    previous,
                } => SourceEvent::Section(SectionBoundary {
                    header,
                    gem,
                    bracket: SectionBracket::admit(previous, next.map(|anchor| anchor.timing)),
                }),
                PendingEvent::Utterance(pending) => {
                    let (position, order, interval) = match pending.timing {
                        PendingTiming::Timed(timing) => {
                            let (start, end) = (timing.start_ms(), timing.end_ms());
                            next = Some(TimedAnchor {
                                utterance: pending.origin,
                                timing,
                            });
                            run_length = None;
                            (
                                SourcePosition::Timed(timing),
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
                            let lower = previous.map(|anchor| anchor.timing.start_ms());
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
                                    upper: next.map(|anchor| anchor.timing.end_ms()),
                                },
                            )
                        }
                    };
                    SourceEvent::Utterance(PositionedUtterance {
                        utterance: pending.utterance,
                        origin: pending.origin,
                        position,
                        carried: pending.carried,
                        order,
                        interval_order: CorrespondenceBounds(interval),
                    })
                }
            };
            events.push_front(admitted);
        }
        OrderedSource { events }
    }
}

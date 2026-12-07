//! Consume admitted source frontiers and mint output lines with their receipts.

use super::*;

/// Both sources have passed placement admission before this type is born.
/// Assembly consumes only source frontiers, so source-relative order and
/// one-origin-per-utterance survive by construction.
pub(super) struct AdmittedMerge<'policy> {
    pub(super) reference: OrderedSource<'policy, ReferenceIdx>,
    pub(super) donor: OrderedSource<'policy, DonorIdx>,
    pub(super) reference_fates: Vec<ReferenceFate>,
    pub(super) donor_fates: Vec<DonorFate>,
    pub(super) placement: Placement,
    pub(super) relative_order: Option<&'policy super::relative_order::OrderConstraints>,
    pub(super) draft_order: super::draft_order::DraftOrderPolicy,
}

/// The result of emitting one exact reference utterance. The source and
/// output ordinals are minted together by its emission.
pub(in crate::transcript_merge) struct EmittedReference {
    source: ReferenceIdx,
    output: OutputIdx,
}

impl EmittedReference {
    pub(in crate::transcript_merge) fn coordinates(self) -> (ReferenceIdx, OutputIdx) {
        (self.source, self.output)
    }
}

/// Output and pending evidence for the current donor frontier.
struct Assembly<R> {
    lines: Vec<Line>,
    outputs: Vec<OutputUtterance<R>>,
    draft_order_reviews: Vec<DraftOrderReview>,
    donor_decisions: Vec<OrderDecision>,
}

impl<R> Assembly<R> {
    fn next_output(&self) -> OutputIdx {
        OutputIdx::new(UtteranceIdx::new(self.outputs.len()))
    }

    fn emit_retained(&mut self, row: PositionedUtterance<ReferenceIdx>) -> EmittedReference {
        let output = self.next_output();
        self.lines.push(Line::Utterance(row.utterance));
        self.outputs
            .push(OutputUtterance::Retained(RetainedUtterance {
                reference: row.origin,
                terminal_bullet: BulletPreservation::Source,
            }));
        EmittedReference {
            source: row.origin,
            output,
        }
    }

    fn emit_reference(&mut self, event: SourceEvent<'_, ReferenceIdx>) {
        match event {
            SourceEvent::Header(header) | SourceEvent::End(header) => {
                self.lines.push(header.into_line())
            }
            SourceEvent::Section(section) => self.lines.push(section.header.into_line()),
            SourceEvent::Utterance(row) => {
                self.emit_retained(row);
            }
        }
    }

    fn emit_donor(&mut self, event: SourceEvent<'_, DonorIdx>) {
        match event {
            SourceEvent::Header(header) | SourceEvent::End(header) => {
                self.lines.push(header.into_line())
            }
            SourceEvent::Section(section) => self.lines.push(section.header.into_line()),
            SourceEvent::Utterance(row) => {
                self.lines.push(Line::Utterance(row.utterance));
                self.outputs
                    .push(OutputUtterance::Inserted(InsertedUtterance {
                        donor: row.origin,
                        dependent_tiers: row.carried,
                        terminal_bullet: BulletPreservation::Source,
                        order: std::mem::take(&mut self.donor_decisions),
                    }));
            }
        }
    }

    fn review_section(&mut self, reason: DraftOrderReason) {
        self.draft_order_reviews.push(DraftOrderReview {
            before_output_utterance: OutputUtteranceBoundary::before(self.next_output()),
            reason,
        });
    }
}

/// Speech can be ordered by evidence or left to the reference-first convention.
enum SpeechOrder {
    Evident(Precedence),
    ReferenceFirst(GuessBasis),
}

fn order_utterances(
    placement: Placement,
    relative_order: Option<&super::relative_order::OrderConstraints>,
    draft_order: DraftOrderPolicy,
    reference: &PositionedUtterance<ReferenceIdx>,
    donor: &PositionedUtterance<DonorIdx>,
) -> Result<SpeechOrder, MergeError> {
    let attested = relative_order.and_then(|order| order.precedes(reference.origin, donor.origin));
    let disjoint = reference.interval_order.precedes(&donor.interval_order);
    if matches!((attested, disjoint), (Some(a), Some(b)) if a != b) {
        return Err(MergeError::RelativeOrderTimingConflict {
            reference: reference.origin,
            donor: donor.origin,
        });
    }
    let starts = (reference.start(), donor.start());
    let tie = match starts {
        (Some(left), Some(right)) if left == right => Some(left),
        (Some(_) | None, Some(_) | None) => None,
    };
    Ok(match (placement, attested, tie) {
        (Placement::Timed, _, Some(start_ms)) | (Placement::SourceOrder, None, Some(start_ms)) => {
            SpeechOrder::ReferenceFirst(GuessBasis::EqualStart { start_ms })
        }
        (Placement::Timed, _, None) => SpeechOrder::Evident(if starts.0 < starts.1 {
            Precedence::Before
        } else {
            Precedence::After
        }),
        (Placement::SourceOrder, Some(attested), _) => SpeechOrder::Evident(attested),
        (Placement::SourceOrder, None, None) => {
            if let Some(order) = reference.order.precedes(&donor.order) {
                SpeechOrder::Evident(order)
            } else {
                let basis = draft_order.review(
                    GuessBasis::UnresolvedBounds {
                        reference: reference.position,
                        donor: donor.position,
                    },
                    |_| MergeError::AmbiguousUtteranceOrder {
                        reference: reference.origin,
                        donor: donor.origin,
                    },
                )?;
                SpeechOrder::ReferenceFirst(basis)
            }
        }
    })
}

impl<'policy> AdmittedMerge<'policy> {
    // Restore the exact reference event when the donor advances. Its successor
    // is already behind it in the same queue.
    fn emit_by_reference_order<R>(
        &mut self,
        output: &mut Assembly<R>,
        reference: SourceEvent<'policy, ReferenceIdx>,
        order: Result<Precedence, DraftOrderReason>,
    ) -> Result<(), MergeError> {
        match order {
            Ok(Precedence::Before) => output.emit_reference(reference),
            Ok(Precedence::After) => self.advance_donor(output, Some(reference)),
            Err(reason) => {
                output.review_section(self.draft_order.review(reason, MergeError::from)?);
                output.emit_reference(reference);
            }
        }
        Ok(())
    }

    fn advance_donor<R>(
        &mut self,
        output: &mut Assembly<R>,
        held: Option<SourceEvent<'policy, ReferenceIdx>>,
    ) {
        if let Some(event) = held {
            self.reference.events.push_front(event);
        }
        if let Some(event) = self.donor.events.pop_front() {
            output.emit_donor(event);
        }
    }

    /// Inspect the donor while owning the reference event that can advance.
    /// A guessed step takes its exact reference row through typed emission.
    fn advance<R>(&mut self, output: &mut Assembly<R>) -> Result<bool, MergeError> {
        let reference = self.reference.events.pop_front();
        let donor = self.donor.events.front();
        match (reference, donor) {
            (None, None) => return Ok(false),
            (Some(reference), None) => output.emit_reference(reference),
            (None, Some(_)) => self.advance_donor(output, None),
            (Some(reference @ SourceEvent::End(_)), Some(_)) => {
                self.advance_donor(output, Some(reference))
            }
            (Some(reference @ SourceEvent::Header(_)), Some(_)) => output.emit_reference(reference),
            (
                Some(reference @ SourceEvent::Section(_)),
                Some(SourceEvent::Header(_) | SourceEvent::End(_)),
            ) => self.advance_donor(output, Some(reference)),
            (Some(SourceEvent::Section(reference)), Some(SourceEvent::Section(donor))) => {
                let order = match self.placement {
                    Placement::Timed => reference.precedes_section(donor),
                    Placement::SourceOrder => reference
                        .source_order()
                        .precedes(&donor.source_order())
                        .ok_or_else(|| reference.ambiguous_section(donor)),
                };
                self.emit_by_reference_order(output, SourceEvent::Section(reference), order)?;
            }
            (Some(SourceEvent::Section(section)), Some(SourceEvent::Utterance(donor))) => {
                let exterior = match (section.gem, donor.position) {
                    (Some(marker), SourcePosition::Timed(timing)) => {
                        marker.place(donor.origin, timing)
                    }
                    (None, _) | (Some(_), SourcePosition::Untimed(_)) => None,
                };
                if let Some(placement) = exterior {
                    let order = match placement.exterior() {
                        GemExterior::Before => Precedence::After,
                        GemExterior::After => Precedence::Before,
                    };
                    output
                        .donor_decisions
                        .push(OrderDecision::GemExterior(placement));
                    self.emit_by_reference_order(output, SourceEvent::Section(section), Ok(order))?;
                } else {
                    let order = match self.placement {
                        Placement::Timed => section.precedes(donor),
                        Placement::SourceOrder => section
                            .source_order()
                            .precedes(&donor.order)
                            .ok_or_else(|| section.ambiguous_utterance(donor)),
                    };
                    self.emit_by_reference_order(output, SourceEvent::Section(section), order)?;
                }
            }
            (Some(SourceEvent::Utterance(reference)), Some(SourceEvent::Section(section))) => {
                let order = match self.placement {
                    Placement::Timed => section.precedes(&reference).map(Precedence::reverse),
                    Placement::SourceOrder => section
                        .source_order()
                        .precedes(&reference.order)
                        .map(Precedence::reverse)
                        .ok_or_else(|| section.ambiguous_utterance(&reference)),
                };
                self.emit_by_reference_order(output, SourceEvent::Utterance(reference), order)?;
            }
            (
                Some(reference @ SourceEvent::Utterance(_)),
                Some(SourceEvent::Header(_) | SourceEvent::End(_)),
            ) => self.advance_donor(output, Some(reference)),
            (Some(SourceEvent::Utterance(reference)), Some(SourceEvent::Utterance(donor))) => {
                match order_utterances(
                    self.placement,
                    self.relative_order,
                    self.draft_order,
                    &reference,
                    donor,
                )? {
                    SpeechOrder::Evident(Precedence::Before) => {
                        output.emit_retained(reference);
                    }
                    SpeechOrder::Evident(Precedence::After) => {
                        self.advance_donor(output, Some(SourceEvent::Utterance(reference)))
                    }
                    SpeechOrder::ReferenceFirst(basis) => {
                        let emitted = output.emit_retained(reference);
                        output
                            .donor_decisions
                            .push(OrderDecision::Guess(OrderGuess::placed(emitted, basis)));
                    }
                }
            }
        }
        Ok(true)
    }

    pub(super) fn assemble<R>(mut self) -> Result<Assembled<R>, MergeError> {
        let mut output = Assembly {
            lines: Vec::new(),
            outputs: Vec::new(),
            draft_order_reviews: Vec::new(),
            donor_decisions: Vec::new(),
        };
        while self.advance(&mut output)? {}
        if let Some(order) = self.relative_order {
            order.verify(output.outputs.iter().map(OutputUtterance::origin))?;
        }
        let errors = talkbank_model::ErrorCollector::new();
        talkbank_model::model::participant::join::report_participant_diagnostics(
            &output.lines,
            &errors,
        );
        let diagnostics = errors.into_vec();
        if !diagnostics.is_empty() {
            return Err(MergeError::InvalidParticipantJoin { diagnostics });
        }
        Ok(Assembled {
            file: ChatFile::new(output.lines),
            utterances: output.outputs,
            reference_fates: self.reference_fates,
            donor_fates: self.donor_fates,
            draft_order_reviews: output.draft_order_reviews,
        })
    }
}

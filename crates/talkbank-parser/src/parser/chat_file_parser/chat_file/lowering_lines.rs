//! Where document lowering puts each line, by plan phase.
//!
//! A decided plan lowers each utterance as the walk meets it
//! ([`DirectLines`]). A plan that waits for the document's headers has no
//! plan to lower utterances with until the last header is lowered, so the
//! walk holds them ([`HeldLines`]) and lowers them afterwards under the
//! decided plan, in file order.
use super::plan_decision::{HeaderSelection, PlanDecision};
use super::recovered_tier::{AdjacentRecovery, RecoveredTier, UtteranceEnd};
use super::tier_plan::TierRouting;
use crate::generated_views::{SourceBound, UtteranceNode};
use crate::model::{Header, Line};
use crate::parser::chat_file_parser::utterance_parser::parse_utterance_node;
use talkbank_model::model::UnreadableLine;
use talkbank_model::{
    DependentLowering, ParseFunnel, ParseOutcome, RecoveryFinding, Span, UnheldRecovery, Utterance,
};
use talkbank_model::{DocumentLines, FunnelSink};

/// A line of a document whose plan waits for its headers: finished, or an
/// utterance held for lowering once the plan is decided.
enum LoweringLine<'a> {
    Ready(Line),
    Pending {
        node: SourceBound<'a, 'a, UtteranceNode<'a>>,
        recovery: Option<TaintedDependents>,
    },
}

/// Held recovery always taints alignment, even when no tier attached.
struct TaintedDependents {
    /// The recovered tiers that attach to the held utterance, in order.
    adjacent: Vec<AdjacentRecovery>,
    /// Each recovery that gave a finding: its region and the finding.
    unheld: Vec<(Span, RecoveryFinding)>,
}

/// Where the walk puts each lowered line, in the shape the plan's phase
/// allows. A decided plan lowers utterances as they are met
/// ([`DirectLines`]); an undecided one holds them until every header is
/// lowered ([`HeldLines`]), and has no plan to lower them with.
pub(super) trait LineSink<'a> {
    /// Append a header. It separates following recovery from earlier speech.
    fn header(&mut self, span: Span, header: Header);
    /// Lower, or hold, the utterance at this line.
    fn utterance(
        &mut self,
        node: SourceBound<'a, 'a, UtteranceNode<'a>>,
        cursor: &mut tree_sitter::TreeCursor<'a>,
    );
    /// Append an utterance recovered at EOF.
    fn terminal(&mut self, utterance: Utterance);
    /// Retain an adjacent tier when its native extent permits it. The recovery
    /// conservatively taints the most recent utterance either way. Says
    /// whether the recovery's bytes now belong to an utterance.
    /// Take document-level recovery after the last utterance, at `region`;
    /// `reported` is the finding its error gave, which any taint carries.
    fn recover(
        &mut self,
        tier: Option<RecoveredTier>,
        region: Span,
        reported: Option<RecoveryFinding>,
    ) -> RecoveryPlace;
    /// Append a line no production could admit, as written. Like a
    /// header, it closes the last utterance to further attachment.
    fn unreadable(&mut self, line: UnreadableLine);
}

/// Where a document-level recovery's bytes went.
#[must_use]
pub(super) enum RecoveryPlace {
    /// Into the last utterance, as a retained dependent tier.
    Attached,
    /// Nowhere yet: the caller keeps them as an unreadable line.
    Unattached,
}

/// Where a rejected utterance node's bytes stand, captured before the node
/// is consumed and read only when the utterance is rejected, so a parsed
/// utterance copies nothing.
struct RejectedSource<'s> {
    source: &'s str,
    range: std::ops::Range<usize>,
}

impl<'s> RejectedSource<'s> {
    fn of<'tree>(node: &SourceBound<'tree, 's, UtteranceNode<'tree>>) -> Self {
        use crate::generated_views::AsRawNode;
        Self {
            source: node.source(),
            range: node.raw_node().byte_range(),
        }
    }

    /// The rejected utterance, kept as an unreadable line.
    fn into_line(self) -> Option<Line> {
        UnreadableLine::of_lines(self.source, self.range).map(Line::Unreadable)
    }
}

#[derive(Default)]
struct RecoveryTail(Option<LastUtterance>);

struct LastUtterance {
    line: usize,
    /// The producer's endpoint, even if a plan withheld the last concrete
    /// tier. A header or EOF closes the tail to further attachment.
    open_end: Option<UtteranceEnd>,
}

struct UtteranceRecovery {
    line: usize,
    adjacent: Option<AdjacentRecovery>,
}

impl RecoveryTail {
    const fn utterance(&mut self, line: usize, open_end: Option<UtteranceEnd>) {
        self.0 = Some(LastUtterance { line, open_end });
    }

    const fn header(&mut self) {
        if let Some(tail) = &mut self.0 {
            tail.open_end = None;
        }
    }

    fn recover(&mut self, tier: Option<RecoveredTier>) -> Option<UtteranceRecovery> {
        let tail = self.0.as_mut()?;
        let adjacent = tier
            .zip(tail.open_end.as_mut())
            .and_then(|(tier, end)| end.attach(tier));
        Some(UtteranceRecovery {
            line: tail.line,
            adjacent,
        })
    }
}

/// Lines lowered under an already decided plan.
pub(super) struct DirectLines<'e, S, P> {
    lines: DocumentLines,
    errors: &'e S,
    plan: P,
    recovery: RecoveryTail,
}

impl<'e, S: FunnelSink, P: TierRouting> DirectLines<'e, S, P> {
    pub(super) fn new(capacity: crate::parser::ChildCapacity, errors: &'e S, plan: P) -> Self {
        Self {
            lines: DocumentLines::with_capacity(capacity.estimate()),
            errors,
            plan,
            recovery: RecoveryTail::default(),
        }
    }

    /// The lowered lines and the plan that lowered them.
    pub(super) fn into_parts(self) -> (DocumentLines, P) {
        (self.lines, self.plan)
    }
}

impl<'a, S: FunnelSink, P: TierRouting> LineSink<'a> for DirectLines<'_, S, P> {
    fn header(&mut self, span: Span, header: Header) {
        self.lines.push(Line::header(span, header));
        self.recovery.header();
    }

    fn utterance(
        &mut self,
        node: SourceBound<'a, 'a, UtteranceNode<'a>>,
        cursor: &mut tree_sitter::TreeCursor<'a>,
    ) {
        let end = UtteranceEnd::of(&node);
        let rejected = RejectedSource::of(&node);
        match parse_utterance_node(node, self.errors, &mut self.plan, cursor) {
            ParseOutcome::Parsed(utterance) => {
                let line = self.lines.len();
                let utterance = self
                    .plan
                    .finish_utterance(line, utterance, self.errors.funnel());
                self.recovery.utterance(line, Some(end));
                self.lines.push(Line::utterance(utterance));
            }
            ParseOutcome::Rejected => {
                self.recovery.header();
                self.lines.extend(rejected.into_line());
            }
        }
    }

    fn terminal(&mut self, utterance: Utterance) {
        self.recovery.utterance(self.lines.len(), None);
        self.lines.push(Line::utterance(utterance));
    }

    fn recover(
        &mut self,
        tier: Option<RecoveredTier>,
        region: Span,
        reported: Option<RecoveryFinding>,
    ) -> RecoveryPlace {
        let Some(recovery) = self.recovery.recover(tier) else {
            return RecoveryPlace::Unattached;
        };
        if let Some(adjacent) = recovery.adjacent {
            // Only the last line can possess an open native source end, and
            // only an utterance takes a tier: anything else keeps the tier's
            // bytes as an unreadable line instead (`Unattached`).
            if let Some(utterance) = self.lines.take_trailing_utterance() {
                self.lines.push(Line::Utterance(append_to_utterance(
                    utterance,
                    adjacent,
                    region,
                    reported,
                    self.errors.funnel(),
                )));
                return RecoveryPlace::Attached;
            }
        } else if let (Some(utterance), Some(reported)) =
            (self.lines.utterance_mut(recovery.line), reported)
        {
            utterance.record_unheld(UnheldRecovery::Dependents(region), reported);
        }
        RecoveryPlace::Unattached
    }

    fn unreadable(&mut self, line: UnreadableLine) {
        self.lines.push(Line::Unreadable(line));
        self.recovery.header();
    }
}

/// Lines held until the plan is decided from every lowered header.
pub(super) struct HeldLines<'a> {
    lines: Vec<LoweringLine<'a>>,
    recovery: RecoveryTail,
}

impl<'a> LineSink<'a> for HeldLines<'a> {
    fn header(&mut self, span: Span, header: Header) {
        self.lines
            .push(LoweringLine::Ready(Line::header(span, header)));
        self.recovery.header();
    }

    fn utterance(
        &mut self,
        node: SourceBound<'a, 'a, UtteranceNode<'a>>,
        _cursor: &mut tree_sitter::TreeCursor<'a>,
    ) {
        self.recovery
            .utterance(self.lines.len(), Some(UtteranceEnd::of(&node)));
        self.lines.push(LoweringLine::Pending {
            node,
            recovery: None,
        });
    }

    fn terminal(&mut self, utterance: Utterance) {
        self.recovery.utterance(self.lines.len(), None);
        self.lines
            .push(LoweringLine::Ready(Line::utterance(utterance)));
    }

    fn recover(
        &mut self,
        tier: Option<RecoveredTier>,
        region: Span,
        reported: Option<RecoveryFinding>,
    ) -> RecoveryPlace {
        let Some(recovery) = self.recovery.recover(tier) else {
            return RecoveryPlace::Unattached;
        };
        let place = match recovery.adjacent {
            Some(_) => RecoveryPlace::Attached,
            None => RecoveryPlace::Unattached,
        };
        match self.lines.get_mut(recovery.line) {
            Some(LoweringLine::Pending { recovery: held, .. }) => {
                let held = held.get_or_insert_with(|| TaintedDependents {
                    adjacent: Vec::new(),
                    unheld: Vec::new(),
                });
                held.unheld
                    .extend(reported.map(|reported| (region, reported)));
                held.adjacent.extend(recovery.adjacent);
                place
            }
            // A ready utterance was recovered at EOF and has no open end, so
            // nothing attached to it.
            Some(LoweringLine::Ready(Line::Utterance(utterance))) => {
                if let Some(reported) = reported {
                    utterance.record_unheld(UnheldRecovery::Dependents(region), reported);
                }
                RecoveryPlace::Unattached
            }
            Some(LoweringLine::Ready(Line::Header(_) | Line::Unreadable(_) | Line::Record(_)))
            | None => RecoveryPlace::Unattached,
        }
    }

    fn unreadable(&mut self, line: UnreadableLine) {
        self.lines.push(LoweringLine::Ready(Line::Unreadable(line)));
        self.recovery.header();
    }
}

impl<'a> HeldLines<'a> {
    pub(super) fn with_capacity(capacity: crate::parser::ChildCapacity) -> Self {
        Self {
            lines: capacity.into_vec(),
            recovery: RecoveryTail::default(),
        }
    }

    /// Decide the plan from every lowered header, then lower the held
    /// utterances under it, in file order.
    pub(super) fn lower<P: PlanDecision>(
        self,
        errors: &impl FunnelSink,
        select: HeaderSelection<'_, P>,
        cursor: &mut tree_sitter::TreeCursor<'a>,
    ) -> (DocumentLines, P::Lowered) {
        // References into the final header values, not a second header parser
        // or cloned model. Held utterances retain their producer.
        let headers: Vec<_> = self
            .lines
            .iter()
            .filter_map(|line| match line {
                LoweringLine::Ready(Line::Header(header)) => Some(header.as_ref()),
                LoweringLine::Ready(Line::Utterance(_) | Line::Unreadable(_) | Line::Record(_))
                | LoweringLine::Pending { .. } => None,
            })
            .collect();
        let decision = select(&headers);
        decision.lower_selected(self, errors, cursor)
    }

    /// Lower under an already selected route, preserving its deferred type.
    pub(super) fn lower_routed<P: TierRouting>(
        self,
        errors: &impl FunnelSink,
        mut plan: P,
        cursor: &mut tree_sitter::TreeCursor<'a>,
    ) -> (DocumentLines, P) {
        let lines = self.lines;
        let mut completed = DocumentLines::with_capacity(lines.len());
        for line in lines {
            match line {
                LoweringLine::Ready(line) => completed.push(line),
                LoweringLine::Pending { node, recovery } => {
                    let rejected = RejectedSource::of(&node);
                    match parse_utterance_node(node, errors, &mut plan, cursor) {
                        ParseOutcome::Parsed(mut utterance) => {
                            if let Some(TaintedDependents { adjacent, unheld }) = recovery {
                                for (region, reported) in unheld {
                                    utterance.tiers.record_unheld(
                                        UnheldRecovery::Dependents(region),
                                        reported,
                                    );
                                }
                                // An adjacent recovered tier is an unparsed
                                // variant, which withdraws its own domain; its
                                // region's error is the unheld record above.
                                for tier in adjacent {
                                    utterance.tiers.attach_lowered(DependentLowering::Kept {
                                        entry: tier.into_entry(),
                                        parse: talkbank_model::TierParse::Clean,
                                    });
                                }
                            }
                            let utterance =
                                plan.finish_utterance(completed.len(), utterance, errors.funnel());
                            completed.push(Line::utterance(utterance));
                        }
                        // Its bytes stay in the model. Owed: a
                        // recovered tier held for it (`recovery`) has no
                        // utterance to join and is still lost here.
                        ParseOutcome::Rejected => completed.extend(rejected.into_line()),
                    }
                }
            }
        }
        (completed, plan)
    }
}

fn append_to_utterance(
    utterance: Box<Utterance>,
    tier: AdjacentRecovery,
    region: Span,
    reported: Option<RecoveryFinding>,
    funnel: ParseFunnel<'_>,
) -> Box<Utterance> {
    // The tier joins the utterance as this parse lowered it; its recovery
    // (the whole region, which may reach past the tier) is the utterance's,
    // held apart from every tier, and joined to what it records already.
    // The model keeps the utterance's provenance class, so an unknown one
    // is never upgraded.
    let mut utterance = funnel.append_parsed_tier(utterance, tier.into_entry());
    if let Some(reported) = reported {
        utterance.record_unheld(UnheldRecovery::Dependents(region), reported);
    }
    utterance
}

//! Strict linker policy over a complete file, with no per-turn neighbor searches.

use std::collections::{HashMap, hash_map::Entry};

use crate::model::{LinkerKind, Terminator, Utterance};
use crate::{ErrorSink, ParseError};

use super::FileUtterances;

mod findings;
use findings::{OtherCompletionRefusal, QuotationRefusal, SelfCompletionRefusal};

#[derive(Clone, Copy, Default)]
enum Presence {
    #[default]
    Absent,
    Present,
}

impl Presence {
    const fn is_present(self) -> bool {
        matches!(self, Self::Present)
    }
}

/// The strict checks read three endings. Other endings, including absence,
/// provide no relationship under this policy. Trailing off (`+...`) is not one
/// of them: an other-completion (`++`) may follow any other speaker's turn,
/// since `++` also marks latching (maintainer ruling, 2026-12-02).
#[derive(Clone, Copy)]
enum Ending {
    Follows,
    Precedes,
    Interruption,
    Unrelated,
}

impl Ending {
    const fn observe(term: Option<&Terminator>) -> Self {
        match term {
            Some(Terminator::QuotedNewLine { .. }) => Self::Follows,
            Some(Terminator::QuotedPeriodSimple { .. }) => Self::Precedes,
            Some(Terminator::Interruption { .. }) => Self::Interruption,
            Some(
                Terminator::TrailingOff { .. }
                | Terminator::Period { .. }
                | Terminator::Question { .. }
                | Terminator::Exclamation { .. }
                | Terminator::SelfInterruption { .. }
                | Terminator::InterruptedQuestion { .. }
                | Terminator::BrokenQuestion { .. }
                | Terminator::SelfInterruptedQuestion { .. }
                | Terminator::TrailingOffQuestion { .. }
                | Terminator::BreakForCoding { .. },
            )
            | None => Self::Unrelated,
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Linkers {
    quote: Presence,
    own_completion: Presence,
    other_completion: Presence,
}

impl Linkers {
    fn observe(utterance: &Utterance) -> Self {
        let mut linkers = Self::default();
        for linker in &utterance.main.content.linkers {
            match linker.kind {
                LinkerKind::QuotationFollows => linkers.quote = Presence::Present,
                LinkerKind::SelfCompletion => linkers.own_completion = Presence::Present,
                LinkerKind::OtherCompletion => linkers.other_completion = Presence::Present,
                LinkerKind::LazyOverlapPrecedes
                | LinkerKind::QuickUptakeOverlap
                | LinkerKind::TcuContinuation
                | LinkerKind::NoBreakTcuContinuation => {}
            }
        }
        linkers
    }
}

#[derive(Clone, Copy)]
struct Turn<'a> {
    utterance: &'a Utterance,
    ending: Ending,
    linkers: Linkers,
}

impl<'a> Turn<'a> {
    fn observe(utterance: &'a Utterance) -> Self {
        Self {
            utterance,
            ending: Ending::observe(utterance.main.content.terminator.as_ref()),
            linkers: Linkers::observe(utterance),
        }
    }

    fn speaker(self) -> &'a str {
        self.utterance.main.speaker.as_str()
    }
}

/// The same speaker's next turn, as a quotation-follows terminator (`+"/.`)
/// reads it. A mixed ending can only belong to a quoted run.
///
/// No later attribution is tracked: a bare quoted line (`+"` with no `+"/.`
/// before it and no `+".` after it) is legal, as the manual's Quoted Line
/// section allows (maintainer ruling, 2026-12-02, which retired E346).
#[derive(Clone, Copy, Default)]
enum Future<'a> {
    #[default]
    None,
    Ordinary,
    Quoted {
        first_mixed: Option<&'a Utterance>,
    },
}

impl<'a> Future<'a> {
    const fn include(self, turn: Turn<'a>) -> Self {
        match turn.linkers.quote {
            Presence::Absent => Self::Ordinary,
            Presence::Present => Self::Quoted {
                first_mixed: if matches!(turn.ending, Ending::Precedes) {
                    Some(turn.utterance)
                } else {
                    match self {
                        Self::Quoted { first_mixed } => first_mixed,
                        Self::Ordinary | Self::None => None,
                    }
                },
            },
        }
    }

    const fn follows_refusal(self) -> Option<QuotationRefusal<'a>> {
        match self {
            Self::None => Some(QuotationRefusal::MissingFollowingSpeaker),
            Self::Ordinary => Some(QuotationRefusal::MissingFollowingQuote),
            Self::Quoted {
                first_mixed: Some(turn),
            } => Some(QuotationRefusal::Mixed(turn)),
            Self::Quoted { first_mixed: None } => None,
        }
    }
}

/// Whether a speaker has a quoted line (`+"`) that no quotation-precedes
/// terminator (`+".`) has attributed yet.
#[derive(Clone, Copy)]
enum PendingQuotation {
    /// Nothing waits for attribution.
    None,
    /// A `+"` waits for the speaker's next `+".`.
    Pending,
}

struct LookaheadTurn<'a> {
    turn: Turn<'a>,
    future: Future<'a>,
}

/// A speaker's history exists only after their first turn. An interruption
/// token is issued by its terminator and consumed by a later self-completion.
///
/// A quoted line (`+"`) leaves a quotation pending until the same speaker's
/// next quotation-precedes terminator (`+".`) attributes it. The speaker's own
/// ordinary speech in between does not sever it: an aside may stand between a
/// quote and its attribution (maintainer ruling, 2026-12-02). A `+".` with no
/// pending quotation still attributes nothing (E344).
struct SpeakerHistory {
    pending_quotation: PendingQuotation,
    interruptions: Vec<PendingInterruption>,
}

struct PendingInterruption;

impl SpeakerHistory {
    fn first(turn: Turn<'_>) -> Self {
        let mut history = Self {
            pending_quotation: PendingQuotation::None,
            interruptions: Vec::new(),
        };
        history.advance(turn);
        history
    }

    /// Fold one turn in. A `+".` attributes the pending quotation and a
    /// `+"` leaves one pending; a turn with both (a mixed turn, a `+"` line
    /// ending `+".`) attributes the earlier quotation before leaving its own
    /// pending, so it ends with one pending.
    fn advance(&mut self, turn: Turn<'_>) {
        self.pending_quotation = match (turn.ending, turn.linkers.quote) {
            // The mixed turn: its `+".` attributes, then its `+"` is pending.
            (Ending::Precedes, Presence::Present) => PendingQuotation::Pending,
            (Ending::Precedes, Presence::Absent) => PendingQuotation::None,
            (Ending::Follows | Ending::Interruption | Ending::Unrelated, Presence::Present) => {
                PendingQuotation::Pending
            }
            // The speaker's own ordinary speech leaves a quotation pending:
            // an aside may stand between a quote and its attribution.
            (Ending::Follows | Ending::Interruption | Ending::Unrelated, Presence::Absent) => {
                self.pending_quotation
            }
        };
        if matches!(turn.ending, Ending::Interruption) {
            self.interruptions.push(PendingInterruption);
        }
    }
}

pub(super) fn check(utterances: &FileUtterances<'_>, errors: &impl ErrorSink) {
    // The reverse pass observes every mark once and snapshots later evidence
    // before including its owner. Nothing can satisfy its own lookahead.
    let mut future = HashMap::<&str, Future<'_>>::new();
    let mut rows = Vec::new();
    for utterance in utterances.iter().rev() {
        let turn = Turn::observe(utterance);
        let later = future.entry(turn.speaker()).or_default();
        rows.push(LookaheadTurn {
            turn,
            future: *later,
        });
        *later = later.include(turn);
    }
    drop(future);

    let mut histories = HashMap::<&str, SpeakerHistory>::new();
    let mut preceding: Option<Turn<'_>> = None;
    let mut self_findings = Vec::new();
    // The forward pass reads earlier evidence before advancing either
    // history. Self-completion findings keep their final reporting phase.
    for LookaheadTurn { turn, future } in rows.into_iter().rev() {
        let history = histories.entry(turn.speaker());
        let pending_quotation = match &history {
            Entry::Occupied(prior) => prior.get().pending_quotation,
            Entry::Vacant(_) => PendingQuotation::None,
        };
        check_quotations(turn, pending_quotation, future, errors);
        if turn.linkers.other_completion.is_present()
            && let Some(refusal) = other_completion(turn, preceding)
        {
            errors.report(refusal.diagnostic(turn));
        }
        advance_history(turn, history, &mut self_findings);
        preceding = Some(turn);
    }
    errors.report_all(self_findings);
}

fn check_quotations<'a>(
    turn: Turn<'a>,
    pending_quotation: PendingQuotation,
    future: Future<'a>,
    errors: &impl ErrorSink,
) {
    if matches!(turn.ending, Ending::Follows)
        && let Some(refusal) = future.follows_refusal()
    {
        errors.report(refusal.diagnostic(turn));
    }
    match (turn.ending, pending_quotation) {
        // A `+".` with no pending quotation attributes nothing (E344).
        (Ending::Precedes, PendingQuotation::None) => {
            errors.report(QuotationRefusal::MissingPrecedingQuote.diagnostic(turn));
        }
        (Ending::Precedes, PendingQuotation::Pending)
        | (Ending::Follows | Ending::Interruption | Ending::Unrelated, _) => {}
    }
}

/// An other-completion (`++`) needs another speaker's turn just before it.
fn other_completion(turn: Turn<'_>, preceding: Option<Turn<'_>>) -> Option<OtherCompletionRefusal> {
    match preceding {
        None => Some(OtherCompletionRefusal::NoPriorTurn),
        Some(previous) if previous.speaker() == turn.speaker() => {
            Some(OtherCompletionRefusal::SameSpeaker)
        }
        Some(_) => None,
    }
}

fn advance_history<'a>(
    turn: Turn<'a>,
    history: Entry<'_, &'a str, SpeakerHistory>,
    findings: &mut Vec<ParseError>,
) {
    match history {
        Entry::Vacant(first) => {
            if turn.linkers.own_completion.is_present() {
                findings.push(SelfCompletionRefusal::NoPriorTurn.diagnostic(turn));
            }
            first.insert(SpeakerHistory::first(turn));
        }
        Entry::Occupied(mut prior) => {
            let history = prior.get_mut();
            if turn.linkers.own_completion.is_present() && history.interruptions.pop().is_none() {
                findings.push(SelfCompletionRefusal::NoPendingInterruption.diagnostic(turn));
            }
            history.advance(turn);
        }
    }
}

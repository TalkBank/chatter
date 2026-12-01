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

/// The strict checks read four endings. Other endings, including absence,
/// provide no relationship under this policy.
#[derive(Clone, Copy)]
enum Ending {
    Follows,
    Precedes,
    Interruption,
    TrailingOff,
    Unrelated,
}

impl Ending {
    const fn observe(term: Option<&Terminator>) -> Self {
        match term {
            Some(Terminator::QuotedNewLine { .. }) => Self::Follows,
            Some(Terminator::QuotedPeriodSimple { .. }) => Self::Precedes,
            Some(Terminator::Interruption { .. }) => Self::Interruption,
            Some(Terminator::TrailingOff { .. }) => Self::TrailingOff,
            Some(
                Terminator::Period { .. }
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

/// Later same-speaker context. A mixed ending can only belong to a quoted
/// run, and no future turn means there can be no later attribution.
#[derive(Clone, Copy, Default)]
enum Future<'a> {
    #[default]
    None,
    Ordinary {
        attribution: Presence,
    },
    Quoted {
        attribution: Presence,
        first_mixed: Option<&'a Utterance>,
    },
}

impl<'a> Future<'a> {
    const fn attribution(self) -> Presence {
        match self {
            Self::None => Presence::Absent,
            Self::Ordinary { attribution } | Self::Quoted { attribution, .. } => attribution,
        }
    }

    const fn include(self, turn: Turn<'a>) -> Self {
        let attribution = if matches!(turn.ending, Ending::Precedes) {
            Presence::Present
        } else {
            self.attribution()
        };
        match turn.linkers.quote {
            Presence::Absent => Self::Ordinary { attribution },
            Presence::Present => Self::Quoted {
                attribution,
                first_mixed: if matches!(turn.ending, Ending::Precedes) {
                    Some(turn.utterance)
                } else {
                    match self {
                        Self::Quoted { first_mixed, .. } => first_mixed,
                        Self::Ordinary { .. } | Self::None => None,
                    }
                },
            },
        }
    }

    const fn follows_refusal(self) -> Option<QuotationRefusal<'a>> {
        match self {
            Self::None => Some(QuotationRefusal::MissingFollowingSpeaker),
            Self::Ordinary { .. } => Some(QuotationRefusal::MissingFollowingQuote),
            Self::Quoted {
                first_mixed: Some(turn),
                ..
            } => Some(QuotationRefusal::Mixed(turn)),
            Self::Quoted {
                first_mixed: None, ..
            } => None,
        }
    }
}

struct LookaheadTurn<'a> {
    turn: Turn<'a>,
    future: Future<'a>,
}

/// A speaker's history exists only after their first turn. An interruption
/// token is issued by its terminator and consumed by a later self-completion.
struct SpeakerHistory<'a> {
    previous: Turn<'a>,
    interruptions: Vec<PendingInterruption>,
}

struct PendingInterruption;

impl<'a> SpeakerHistory<'a> {
    fn first(turn: Turn<'a>) -> Self {
        let mut history = Self {
            previous: turn,
            interruptions: Vec::new(),
        };
        history.advance(turn);
        history
    }

    fn advance(&mut self, turn: Turn<'a>) {
        self.previous = turn;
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

    let mut histories = HashMap::<&str, SpeakerHistory<'_>>::new();
    let mut preceding: Option<Turn<'_>> = None;
    let mut self_findings = Vec::new();
    // The forward pass reads earlier evidence before advancing either
    // history. Self-completion findings keep their final reporting phase.
    for LookaheadTurn { turn, future } in rows.into_iter().rev() {
        let history = histories.entry(turn.speaker());
        let previous = match &history {
            Entry::Occupied(prior) => Some(prior.get().previous),
            Entry::Vacant(_) => None,
        };
        check_quotations(turn, previous, future, errors);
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
    previous: Option<Turn<'a>>,
    future: Future<'a>,
    errors: &impl ErrorSink,
) {
    if matches!(turn.ending, Ending::Follows)
        && let Some(refusal) = future.follows_refusal()
    {
        errors.report(refusal.diagnostic(turn));
    }
    let previous_quote = previous.is_some_and(|turn| turn.linkers.quote.is_present());
    if matches!(turn.ending, Ending::Precedes) && !previous_quote {
        errors.report(QuotationRefusal::MissingPrecedingQuote.diagnostic(turn));
    }
    let previous_attribution = previous.is_some_and(|turn| matches!(turn.ending, Ending::Follows));
    if turn.linkers.quote.is_present()
        && !(previous_quote || previous_attribution || future.attribution().is_present())
    {
        errors.report(QuotationRefusal::MissingAttribution.diagnostic(turn));
    }
}

fn other_completion<'a>(
    turn: Turn<'a>,
    preceding: Option<Turn<'a>>,
) -> Option<OtherCompletionRefusal<'a>> {
    match preceding {
        None => Some(OtherCompletionRefusal::NoPriorTurn),
        Some(previous) if previous.speaker() == turn.speaker() => {
            Some(OtherCompletionRefusal::SameSpeaker)
        }
        Some(previous) if matches!(previous.ending, Ending::TrailingOff) => None,
        Some(previous) => Some(OtherCompletionRefusal::MissingTrailingOff(
            previous.speaker(),
        )),
    }
}

fn advance_history<'a>(
    turn: Turn<'a>,
    history: Entry<'_, &'a str, SpeakerHistory<'a>>,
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

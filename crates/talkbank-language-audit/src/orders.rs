//! Which `@Languages` order do a transcript's words support?
//!
//! The first code of `@Languages` is the language of every unmarked word,
//! and a bare `@s` means "the other of the first two codes". So reordering
//! the header, and changing nothing else, changes exactly two kinds of
//! computed language: every unmarked run, and every bare-`@s` word. This
//! module asks, for the transcriber's order and for every other choice of
//! first and second code, how many of those computed languages the
//! detector contradicts, and proposes the order with the fewest.
//!
//! # One reading, many labels
//!
//! Nothing here is a second policy. The runs are the audit's one run
//! grouping ([`super::runs`]); each run and each bare-`@s` word is read
//! once by the file's detector ([`detect`], the order-independent half of
//! every reading), and that one detection is judged against the label each
//! order gives it ([`judge`], the label's half), at check 1's bar for
//! unmarked runs ([`VOTE_CONFIDENCE`]) and check 3's for a marked word
//! ([`TAG_MISMATCH_CONFIDENCE`]). A file whose declaration gives the
//! detector fewer than two languages abstains as check 1 does.
//!
//! # Comparable orders, and why abstention never counts as agreement
//!
//! An order can make an item unjudgeable that another order judges: a
//! first code the detector does not model leaves every unmarked run
//! unjudged, and a count of contradicted items would then reward the order
//! for judging less. So each order has a [`Standing`]. An item the detector
//! read confidently is judged under every order unless that order's label
//! blocks it (a code with no model, one of two codes it cannot tell apart);
//! an order that blocks none is [`Standing::Comparable`], and every
//! comparable order judges exactly the same items, so fewer contradicted
//! means more agreed. An order that leaves a bare `@s` with no language at
//! all (a bare `@s` in an utterance precoded with its third or later code)
//! would make the file invalid (E248) and is never proposed.
//!
//! # The proposal: the transcriber's order stands unless wrong and beaten
//!
//! [`OrderProposal::Reorder`] names an order only when the transcriber's
//! order is clearly wrong by check 1 (a default-language mismatch, the same
//! finding `--format json` reports, made from the same readings by
//! [`default_language`]), the comparable orders with the fewest
//! contradicted computed languages have strictly fewer than the
//! transcriber's, and one of them is chosen: the only one,
//! or, among several sharing one first code, the one that promotes that
//! code and keeps every other code in the transcriber's relative order (the
//! model's [`DeclaredLanguage::promote`], the order that moves the least).
//! Too few judged items, a transcriber's order that cannot be compared or
//! that check 1 does not find clearly wrong (mixed unmarked lines are a
//! tagging repair, not a reorder), or best orders that no such rule chooses
//! between leave it standing
//! ([`OrderProposal::Stands`], with the [`StandReason`]); the type says
//! which, so no reader decides it from a flag.
//!
//! [`DeclaredLanguage::promote`]: talkbank_model::model::DeclaredLanguage::promote

use serde::Serialize;
use talkbank_model::UtteranceLanguage;
use talkbank_model::model::{DeclaredLanguagesRef, LanguageCode, NonEmptyVec, Promotion};
use talkbank_transform::language_vetting::SourceDigest;

use super::detector::{Confidence, DetectorFamily};
use super::findings::{
    DefaultLanguageFinding, FileAbstention, NotAMismatch, RunAbstention, Unjudged,
};
use super::plan::{Detected, FilePlan};
use super::policy::{
    Detection, MIN_JUDGED_DEFAULT_RUNS, RunReading, TAG_MISMATCH_CONFIDENCE, VOTE_CONFIDENCE,
    default_language, detect, judge,
};
use super::runs::{Declared, DetectionRun, OrderInputs, ShortcutResolution, ShortcutWord};

/// A permutation of a transcript's declared codes, each once, primary
/// first.
///
/// Made only from the transcript's own [`Declared`] codes
/// ([`Self::transcriber`], [`Self::choosing`]), so every order holds exactly
/// the declared codes; a repeated code in `@Languages` is kept once, at its
/// first place, as everywhere in the audit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct HeaderOrder(NonEmptyVec<LanguageCode>);

impl HeaderOrder {
    /// The transcriber's order.
    fn transcriber(declared: &Declared) -> Self {
        Self(declared.codes().clone())
    }

    /// `first`, then `second`, then every other declared code in the
    /// transcriber's relative order.
    fn choosing(declared: &Declared, first: &LanguageCode, second: &LanguageCode) -> Self {
        let rest = declared
            .iter()
            .filter(|code| *code != first && *code != second)
            .cloned();
        Self(NonEmptyVec::new(
            first.clone(),
            std::iter::once(second.clone()).chain(rest),
        ))
    }

    /// The first code: the language of every unmarked word.
    #[must_use]
    pub fn first(&self) -> &LanguageCode {
        self.0.first()
    }

    /// The codes, in order.
    pub fn iter(&self) -> impl Iterator<Item = &LanguageCode> {
        self.0.iter()
    }

    /// The order as a declaration, for the model's resolution.
    pub(super) fn declaration(&self) -> DeclaredLanguagesRef<'_> {
        DeclaredLanguagesRef::from_non_empty(&self.0)
    }
}

/// The transcriber's order and every other choice of first and second
/// code, each once.
pub(super) struct Orders {
    pub(super) transcriber: HeaderOrder,
    pub(super) alternatives: Vec<HeaderOrder>,
}

impl Orders {
    /// Every order for `declared`: `n * (n - 1)` choices of first and second
    /// code, the transcriber's among them, or the transcriber's alone for a
    /// single code.
    fn of(declared: &Declared) -> Self {
        let transcriber = HeaderOrder::transcriber(declared);
        let alternatives = declared
            .iter()
            .flat_map(|first| {
                declared
                    .iter()
                    .filter(move |second| *second != first)
                    .map(move |second| HeaderOrder::choosing(declared, first, second))
            })
            .filter(|order| *order != transcriber)
            .collect();
        Self {
            transcriber,
            alternatives,
        }
    }
}

/// How the items of one kind fared under one order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Judgements {
    /// Items the detector judged.
    pub judged: usize,
    /// Judged items the detector reads as another language than the one
    /// the order computes for them.
    pub contradicted: usize,
    /// Items not judged, by reason. Never counted as agreeing.
    pub unjudged: Unjudged,
}

/// How the bare-`@s` words fared under one order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct ShortcutJudgements {
    /// The words the order gives a language, judged or not.
    #[serde(flatten)]
    pub judgements: Judgements,
    /// Words the order leaves with no language (E248).
    pub unresolved: usize,
}

/// Whether one order's counts can be compared with another's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "standing", rename_all = "snake_case")]
pub enum Standing {
    /// It judges every item the detector read confidently: the same items
    /// as every other comparable order.
    Comparable,
    /// Its labels block items the detector read confidently (a code it has
    /// no model for, or one of codes it cannot tell apart), so it would
    /// judge fewer items than a comparable order.
    NotComparable {
        /// Unmarked runs blocked.
        blocked_runs: usize,
        /// Bare-`@s` words blocked.
        blocked_words: usize,
    },
    /// It leaves bare-`@s` words with no language: the file would be
    /// invalid under it (E248).
    LeavesShortcutsUnresolved {
        /// The words.
        words: usize,
    },
}

impl Standing {
    /// The standing these counts give; an unresolved word outranks a
    /// blocked item, since it makes the file invalid.
    const fn of(blocked_runs: usize, blocked_words: usize, unresolved: usize) -> Self {
        match (unresolved, blocked_runs, blocked_words) {
            (0, 0, 0) => Self::Comparable,
            (0, _, _) => Self::NotComparable {
                blocked_runs,
                blocked_words,
            },
            (words, _, _) => Self::LeavesShortcutsUnresolved { words },
        }
    }
}

/// What one order makes of a transcript's computed languages.
///
/// Made only by [`OrderReading::of`], so its standing always agrees with
/// its counts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct OrderReading {
    order: HeaderOrder,
    #[serde(flatten)]
    standing: Standing,
    /// Every unmarked run, labelled with the order's first code.
    unmarked_runs: Judgements,
    /// Every bare-`@s` word, labelled with what the order resolves it to.
    shortcut_words: ShortcutJudgements,
}

/// One item's fate under one label.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "judgement", rename_all = "snake_case")]
pub enum Judgement {
    /// The detector reads it as the language the order computes.
    Agrees,
    /// The detector reads it as another language.
    Contradicted,
    /// Not judged.
    Unjudged {
        /// Why.
        reason: RunAbstention,
    },
}

impl Judgement {
    /// Judge `detection` against `label` at `threshold`, and whether the
    /// label blocked an item the detector read confidently.
    pub(super) fn of(
        plan: &FilePlan,
        label: &LanguageCode,
        detection: &Detection,
        threshold: Confidence,
    ) -> (Self, Blocked) {
        match judge(plan, label, detection, threshold) {
            RunReading::Read { detected, .. } => {
                let judgement = match detected {
                    Detected::Language(code) if code == *label => Self::Agrees,
                    Detected::Language(_) | Detected::OneOf(_) | Detected::Outside(_) => {
                        Self::Contradicted
                    }
                };
                (judgement, Blocked::No)
            }
            RunReading::Abstained(reason) => {
                let blocked = match detection {
                    Ok((_, confidence)) if confidence.reaches(threshold) => Blocked::Yes,
                    Ok(_) | Err(_) => Blocked::No,
                };
                (Self::Unjudged { reason }, blocked)
            }
        }
    }
}

/// What one bare-`@s` word is under one order: the utterance's language,
/// and the word's language with its judgement.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct WordUnderOrder {
    /// The utterance's language under the order: its precode, or the
    /// order's first code.
    pub utterance: UtteranceLanguage,
    /// What the word resolves to, and how the detector's reading of it
    /// fares.
    #[serde(flatten)]
    pub word: WordResolution,
}

/// What a bare-`@s` word resolves to under one order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "resolution", rename_all = "snake_case")]
pub enum WordResolution {
    /// No single language: a bare `@s` in an utterance whose language is
    /// the order's third or a later code (E248).
    Unresolved,
    /// One language.
    Resolved(ResolvedWord),
}

/// A bare-`@s` word's language under one order, judged.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ResolvedWord {
    /// The language.
    pub code: LanguageCode,
    /// The detector's reading of the word, against it.
    #[serde(flatten)]
    pub judgement: Judgement,
}

impl WordUnderOrder {
    /// Resolve `word` under `order` by the model, and judge its detection
    /// against the language it resolves to at check 3's bar; with whether
    /// the order blocked a confident reading.
    pub(super) fn of(
        plan: &FilePlan,
        word: &ShortcutWord<'_>,
        detection: &Detection,
        order: &HeaderOrder,
    ) -> (Self, Blocked) {
        let ShortcutResolution { utterance, word } = word.under(order.declaration());
        let (word, blocked) = match word {
            Some(code) => {
                let (judgement, blocked) =
                    Judgement::of(plan, &code, detection, TAG_MISMATCH_CONFIDENCE);
                (
                    WordResolution::Resolved(ResolvedWord { code, judgement }),
                    blocked,
                )
            }
            // An unresolved word counts against the order on its own
            // (`Standing::LeavesShortcutsUnresolved`), not as blocked.
            None => (WordResolution::Unresolved, Blocked::No),
        };
        (Self { utterance, word }, blocked)
    }
}

/// Whether a label kept an item the detector read confidently from being
/// judged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Blocked {
    Yes,
    No,
}

impl Judgements {
    /// Count one judgement.
    fn count(&mut self, judgement: Judgement) {
        match judgement {
            Judgement::Agrees => self.judged += 1,
            Judgement::Contradicted => {
                self.judged += 1;
                self.contradicted += 1;
            }
            Judgement::Unjudged { reason } => self.unjudged.count(reason),
        }
    }
}

impl OrderReading {
    /// Judge every read item under `order`.
    fn of(order: HeaderOrder, read: &ReadInputs<'_>) -> Self {
        let mut unmarked_runs = Judgements::default();
        let mut blocked_runs = 0;
        for (_, detection) in &read.runs {
            let (judgement, blocked) =
                Judgement::of(&read.plan, order.first(), detection, VOTE_CONFIDENCE);
            unmarked_runs.count(judgement);
            blocked_runs += usize::from(blocked == Blocked::Yes);
        }
        let mut shortcut_words = ShortcutJudgements::default();
        let mut blocked_words = 0;
        for (word, detection) in &read.words {
            let (under, blocked) = WordUnderOrder::of(&read.plan, word, detection, &order);
            match under.word {
                WordResolution::Resolved(ResolvedWord { judgement, .. }) => {
                    shortcut_words.judgements.count(judgement);
                }
                WordResolution::Unresolved => shortcut_words.unresolved += 1,
            }
            blocked_words += usize::from(blocked == Blocked::Yes);
        }
        Self {
            standing: Standing::of(blocked_runs, blocked_words, shortcut_words.unresolved),
            order,
            unmarked_runs,
            shortcut_words,
        }
    }

    /// The order.
    #[must_use]
    pub const fn order(&self) -> &HeaderOrder {
        &self.order
    }

    /// Whether its counts can be compared.
    #[must_use]
    pub const fn standing(&self) -> Standing {
        self.standing
    }

    /// The unmarked runs, labelled with its first code.
    #[must_use]
    pub const fn unmarked_runs(&self) -> &Judgements {
        &self.unmarked_runs
    }

    /// The bare-`@s` words, labelled with what it resolves them to.
    #[must_use]
    pub const fn shortcut_words(&self) -> &ShortcutJudgements {
        &self.shortcut_words
    }

    /// Computed languages the detector contradicts: unmarked runs and
    /// bare-`@s` words together.
    #[must_use]
    pub const fn contradicted(&self) -> usize {
        self.unmarked_runs.contradicted + self.shortcut_words.judgements.contradicted
    }

    /// Items judged: unmarked runs and bare-`@s` words together.
    #[must_use]
    pub const fn judged(&self) -> usize {
        self.unmarked_runs.judged + self.shortcut_words.judgements.judged
    }
}

/// Why the transcriber's order stands.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum StandReason {
    /// The transcriber's order blocks items or leaves words unresolved, so
    /// its count cannot be compared with another order's.
    TranscriberNotComparable,
    /// Too few items were judged for a count to mean anything: check 1's
    /// minimum ([`MIN_JUDGED_DEFAULT_RUNS`]), over runs and words together.
    /// No evidence at all is the smallest case.
    TooFewJudged {
        /// Items judged.
        judged: usize,
        /// The minimum.
        required: usize,
    },
    /// No comparable order has fewer contradicted computed languages: the
    /// transcriber's is among the fewest, alone or tied.
    Fewest {
        /// Its contradicted computed languages.
        contradicted: usize,
    },
    /// Another order has fewer contradicted computed languages, but check 1
    /// does not find the transcriber's order clearly wrong: its unmarked
    /// lines are consistent with the first code, mixed (a tagging repair,
    /// not a reorder), or not judged.
    NotClearlyWrong {
        /// Check 1's finding, as `--format json` reports it.
        default_language: NotAMismatch,
    },
    /// Several orders share the fewest, all fewer than the transcriber's,
    /// and neither the evidence nor the least move chooses among them:
    /// their first codes differ, or none of them is the promotion of their
    /// shared first code.
    Tied {
        /// Their contradicted computed languages.
        contradicted: usize,
        /// The transcriber's.
        transcriber_contradicted: usize,
        /// The tied orders; at least two.
        orders: NonEmptyVec<HeaderOrder>,
    },
}

/// Which `@Languages` order a transcript's words support.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum OrderProposal {
    /// Check 1 finds the transcriber's order clearly wrong, and this is the
    /// order with the fewest contradicted computed languages, fewer than
    /// the transcriber's: the only one, or the one of several that
    /// promotes their shared first code ([`least_move`]).
    Reorder {
        /// The order.
        order: HeaderOrder,
        /// Its contradicted computed languages.
        contradicted: usize,
        /// The transcriber's.
        transcriber_contradicted: usize,
        /// Items judged, the same under both.
        judged: usize,
    },
    /// The transcriber's order stands.
    Stands(StandReason),
}

impl OrderProposal {
    /// The proposal from the transcriber's reading, check 1's finding on
    /// it, and the alternatives' readings.
    fn of(
        transcriber: &OrderReading,
        default_language: DefaultLanguageFinding,
        alternatives: &[OrderReading],
    ) -> Self {
        let transcriber_contradicted = match transcriber.standing {
            Standing::Comparable => transcriber.contradicted(),
            Standing::NotComparable { .. } | Standing::LeavesShortcutsUnresolved { .. } => {
                return Self::Stands(StandReason::TranscriberNotComparable);
            }
        };
        let judged = transcriber.judged();
        if judged < MIN_JUDGED_DEFAULT_RUNS {
            return Self::Stands(StandReason::TooFewJudged {
                judged,
                required: MIN_JUDGED_DEFAULT_RUNS,
            });
        }
        // The comparable alternatives with the fewest contradicted, in order.
        let mut fewest: Option<(usize, NonEmptyVec<HeaderOrder>)> = None;
        for reading in alternatives {
            match reading.standing {
                Standing::Comparable => {}
                Standing::NotComparable { .. } | Standing::LeavesShortcutsUnresolved { .. } => {
                    continue;
                }
            }
            let contradicted = reading.contradicted();
            match &mut fewest {
                Some((least, orders)) if contradicted == *least => {
                    orders.push(reading.order.clone());
                }
                Some((least, _)) if contradicted > *least => {}
                Some(_) | None => {
                    fewest = Some((contradicted, NonEmptyVec::new(reading.order.clone(), [])));
                }
            }
        }
        match fewest {
            Some((contradicted, orders)) if contradicted < transcriber_contradicted => {
                if let Err(default_language) = default_language.clearly_wrong() {
                    return Self::Stands(StandReason::NotClearlyWrong { default_language });
                }
                match least_move(&transcriber.order, &orders) {
                    Some(order) => Self::Reorder {
                        order: order.clone(),
                        contradicted,
                        transcriber_contradicted,
                        judged,
                    },
                    None => Self::Stands(StandReason::Tied {
                        contradicted,
                        transcriber_contradicted,
                        orders,
                    }),
                }
            }
            Some(_) | None => Self::Stands(StandReason::Fewest {
                contradicted: transcriber_contradicted,
            }),
        }
    }

    /// The order this proposal leaves the file in: the proposed one, or the
    /// transcriber's.
    #[must_use]
    pub const fn order_or<'o>(&'o self, transcriber: &'o HeaderOrder) -> &'o HeaderOrder {
        match self {
            Self::Reorder { order, .. } => order,
            Self::Stands(_) => transcriber,
        }
    }
}

/// The one of the `best` orders to propose: the only one, or, when several
/// share one first code, the one that promotes that code over the
/// `transcriber`'s and keeps every other code in its relative order (the
/// model's [`DeclaredLanguage::promote`]): the least move that relabels the
/// same unmarked runs. `None` when that rule chooses nothing: the best
/// orders differ in their first code (they disagree about every unmarked
/// run), or the promotion is not among them (a tie on bare-`@s` words alone,
/// possible with four or more codes).
///
/// [`DeclaredLanguage::promote`]: talkbank_model::model::DeclaredLanguage::promote
fn least_move<'o>(
    transcriber: &HeaderOrder,
    best: &'o NonEmptyVec<HeaderOrder>,
) -> Option<&'o HeaderOrder> {
    let first = best.first().first();
    if best.rest().is_empty() {
        return Some(best.first());
    }
    if best.iter().any(|order| order.first() != first) {
        return None;
    }
    // Every order holds the transcriber's codes, so `first` is a member; a
    // promotion of the transcriber's own first code is the transcriber's
    // order, which is not among the alternatives.
    match transcriber.declaration().member(first)?.promote() {
        Promotion::Promoted(promoted) => best
            .iter()
            .find(|order| order.iter().eq(promoted.as_ref().iter())),
        Promotion::AlreadyPrimary => None,
    }
}

/// Every order of one transcript, read and compared.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct OrdersCompared {
    /// Unmarked runs in the file.
    pub unmarked_runs: usize,
    /// Bare-`@s` words in the file.
    pub shortcut_words: usize,
    /// The transcriber's order.
    pub transcriber: OrderReading,
    /// Every other choice of first and second code, the codes not chosen
    /// in the transcriber's relative order.
    pub alternatives: Vec<OrderReading>,
    /// Which order the words support.
    pub proposal: OrderProposal,
}

/// The orders compared for one transcript.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum OrderAssessment {
    /// Every order was read.
    Assessed(Box<OrdersCompared>),
    /// The file's declaration gives the detector fewer than two languages,
    /// so no order can be told from another (check 1's abstention).
    Abstained(FileAbstention),
}

/// One file's order assessment, bound to the bytes judged: the `orders`
/// evidence record.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct OrderVetting {
    /// The transcript's path, for a person; never a lookup key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// The digest of the bytes judged.
    pub source: SourceDigest,
    /// The transcriber's `@Languages`, each code once.
    pub declared: Declared,
    /// The assessment.
    #[serde(flatten)]
    pub assessment: OrderAssessment,
}

/// A transcript's order inputs, each item read once by the file's
/// detector, with the orders to judge them under.
pub(super) struct ReadInputs<'f> {
    pub(super) plan: FilePlan,
    pub(super) orders: Orders,
    pub(super) runs: Vec<(DetectionRun, Detection)>,
    pub(super) words: Vec<(ShortcutWord<'f>, Detection)>,
}

impl<'f> ReadInputs<'f> {
    /// Read every unmarked run and bare-`@s` word of `inputs` once, or say
    /// why no order can be told from another (check 1's abstentions).
    pub(super) fn of(
        inputs: OrderInputs<'f>,
        detectors: &dyn DetectorFamily,
    ) -> Result<Self, FileAbstention> {
        let OrderInputs {
            declared,
            unmarked_runs,
            shortcut_words,
        } = inputs;
        let orders = Orders::of(&declared);
        let plan = FilePlan::of(declared);
        let detector = match plan.candidates() {
            Some(candidates) if plan.detectable_count() >= 2 => detectors.among(&candidates),
            Some(_) => return Err(FileAbstention::OneDetectableLanguage),
            None => return Err(FileAbstention::NoDetectableLanguage),
        };
        let runs = unmarked_runs
            .into_iter()
            .map(|run| {
                let detection = detect(&plan, detector.as_ref(), run.text());
                (run, detection)
            })
            .collect();
        let words = shortcut_words
            .into_iter()
            .map(|word| {
                let detection = detect(&plan, detector.as_ref(), &word.text);
                (word, detection)
            })
            .collect();
        Ok(Self {
            plan,
            orders,
            runs,
            words,
        })
    }

    /// Judge every item under every order, and propose.
    pub(super) fn assess(&self) -> (OrderReading, Vec<OrderReading>, OrderProposal) {
        let transcriber = OrderReading::of(self.orders.transcriber.clone(), self);
        let alternatives: Vec<OrderReading> = self
            .orders
            .alternatives
            .iter()
            .map(|order| OrderReading::of(order.clone(), self))
            .collect();
        let default_language = default_language(
            &self.plan,
            self.runs.iter().map(|(run, detection)| (run, detection)),
        );
        let proposal = OrderProposal::of(&transcriber, default_language, &alternatives);
        (transcriber, alternatives, proposal)
    }
}

/// Assess every order of one transcript.
pub(super) fn assess_orders(
    inputs: OrderInputs<'_>,
    source: SourceDigest,
    detectors: &dyn DetectorFamily,
) -> OrderVetting {
    let declared = inputs.declared.clone();
    let assessment = match ReadInputs::of(inputs, detectors) {
        Ok(read) => {
            let (transcriber, alternatives, proposal) = read.assess();
            OrderAssessment::Assessed(Box::new(OrdersCompared {
                unmarked_runs: read.runs.len(),
                shortcut_words: read.words.len(),
                transcriber,
                alternatives,
                proposal,
            }))
        }
        Err(abstention) => OrderAssessment::Abstained(abstention),
    };
    OrderVetting {
        file: None,
        source,
        declared,
        assessment,
    }
}

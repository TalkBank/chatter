//! Temporal validation for media bullets
//!
//! Implements the speaker-scoped timing constraints:
//! - E701: Per-speaker start-time monotonicity. The retained CHECK Error 83
//!   specimen corresponds to the separate document-order E362 check.
//! - E704 (Error 133): Per-speaker overlap with 500ms tolerance
//! - E362, document order: a terminal bullet starting before the previous
//!   terminal bullet, whoever spoke either.
//!
//! # One walk, two readers
//!
//! The three rules are decided in one walk over the file's utterances, which
//! yields each violation as a typed [`SpeakerTimingFinding`]. Two readers
//! consume that same walk:
//!
//! - [`ChatFile::speaker_timing_findings`] hands the findings to a library
//!   caller as values.
//! - Validation turns each finding into its diagnostic and attaches the
//!   finding to it ([`ParseError::speaker_timing`]), so the JSON output
//!   carries it too. Admission that defers timing
//!   ([`crate::validation::InvalidModel::into_deferred_timing`]) instead
//!   hands the same findings back as obligations, reporting none of them.
//!
//! Neither reader decides anything itself, so the findings a caller reads and
//! the diagnostics validation reports cannot disagree. Each rule is one public
//! predicate over [`WrittenTiming`] ([`starts_before`], read on a speaker's
//! timeline for E701 and on the document's for E362, and
//! [`same_speaker_overlap`]), and the walk calls those predicates, so a
//! caller that compares two intervals of its own uses the validator's rule
//! rather than a copy of it. The bounds [`same_speaker_start_floor`] and
//! [`same_speaker_end_ceiling`] state the same rules for a tool that chooses
//! a time rather than judging one.
//!
//! ```mermaid
//! flowchart LR
//!     U[utterances in file order] --> S[selected bullet per utterance]
//!     S --> W[walk: previous turn per speaker, previous terminal turn]
//!     W --> P[predicates over WrittenTiming]
//!     P --> F[SpeakerTimingFinding]
//!     F --> A[ChatFile::speaker_timing_findings]
//!     F --> D[diagnostic carrying the finding]
//! ```
//!
//! Cross-speaker overlap (CLAN Error 84, the `+c0` strict-timeline mode) is
//! deliberately NOT implemented here: CLAN only fires error 84 when the user
//! passes `+c0` to CHECK, and in normal conversational transcripts
//! cross-speaker overlap is ubiquitous and expected.
//!
//! Note: E702/E703 (strict timeline mode) are reserved for future use.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Bullets>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Working_with_Media>
//! - <https://talkbank.org/0info/manuals/CHAT.html#CA_Option>

// Design rule 3, enforced by the compiler rather than by prose: a `_` arm over
// a content enum means a future variant compiles clean and answers wrong.
// Added per file as each is cleaned; `audit_content_catch_alls` lists the rest.
#![deny(clippy::wildcard_enum_match_arm)]
use crate::model::{
    ChatFile, SelectedMedia, SelectedMediaBullet, SelectedMediaTiming, SpeakerCode, Utterance,
    UtteranceContent, Word, WrittenTiming,
};
use crate::{
    DiagnosticLocation, ErrorCode, ErrorContext, ErrorSink, Location, ParseError, Span,
    UtteranceIdx,
};
use schemars::JsonSchema;
use serde::Serialize;
use std::collections::HashMap;

// Import error codes
use crate::codes::temporal::{E701, E704};

/// CLAN Error 133 tolerance for same-speaker overlap in milliseconds.
///
/// Small overlaps are common around annotation boundaries; this threshold mirrors
/// CHECK behavior before issuing `E704`.
///
/// An overlap of exactly 500 ms is accepted. The authored temporal cases
/// exercise it alongside a 501-ms overlap, which produces E704.
pub const SPEAKER_OVERLAP_TOLERANCE_MS: u64 = 500;

/// Whether `current` starts before `previous` starts.
///
/// The one start-order comparison. Two rules read it, each on its own
/// timeline:
///
/// - E701 ([`TimingRule::BackwardStart`]) reads it on a speaker's timeline:
///   `previous` is the same speaker's immediately previous selected
///   interval, terminal or internal.
/// - The E362 document order inversion
///   ([`TimingRule::BackwardDocumentStart`]) reads it on the document's
///   timeline: both are terminal bullets, and `previous` is the immediately
///   previous terminal bullet in the file, whoever spoke it.
///
/// Only starts are compared; an interval that starts at the same moment as
/// its predecessor does not start before it.
#[must_use]
pub const fn starts_before(previous: &WrittenTiming, current: &WrittenTiming) -> bool {
    current.start_ms < previous.start_ms
}

/// How far `previous` runs past the start of `current`, when that is more
/// than [`SPEAKER_OVERLAP_TOLERANCE_MS`]: E704, when `previous` is the same
/// speaker's immediately previous selected interval.
///
/// The overlap is `previous.end_ms - current.start_ms`. An overlap of at most
/// the tolerance, and an interval that starts at or after its predecessor's
/// end, give `None`. The tolerance is the one constant; no caller chooses
/// another.
///
/// ```
/// use talkbank_model::WrittenTiming;
/// use talkbank_model::validation::same_speaker_overlap;
///
/// let previous = WrittenTiming::new(0, 2_000);
/// assert!(same_speaker_overlap(&previous, &WrittenTiming::new(1_500, 3_000)).is_none());
/// let overlap = same_speaker_overlap(&previous, &WrittenTiming::new(1_499, 3_000));
/// assert_eq!(overlap.map(|overlap| overlap.milliseconds()), Some(501));
/// ```
#[must_use]
pub const fn same_speaker_overlap(
    previous: &WrittenTiming,
    current: &WrittenTiming,
) -> Option<SpeakerOverlap> {
    let milliseconds = previous.end_ms.saturating_sub(current.start_ms);
    if milliseconds > SPEAKER_OVERLAP_TOLERANCE_MS {
        Some(SpeakerOverlap(milliseconds))
    } else {
        None
    }
}

/// The earliest start a same-speaker turn following `previous` may have
/// without either rule firing: neither [`starts_before`] on the speaker's
/// timeline (start before `previous` starts, E701) nor
/// [`same_speaker_overlap`] (more than the tolerance before `previous` ends,
/// E704).
///
/// A tool that chooses or moves a start, rather than judging one, reads this
/// bound instead of restating the two rules: for every `current`,
/// `current.start_ms < floor.milliseconds()` exactly when one of the two
/// predicates fires.
///
/// ```
/// use talkbank_model::WrittenTiming;
/// use talkbank_model::validation::{same_speaker_overlap, same_speaker_start_floor, starts_before};
///
/// let previous = WrittenTiming::new(1_000, 4_000);
/// let floor = same_speaker_start_floor(&previous).milliseconds();
/// assert_eq!(floor, 3_500);
/// for start in [0, 999, 1_000, 3_499, 3_500, 9_000] {
///     let current = WrittenTiming::new(start, start + 100);
///     let fires = starts_before(&previous, &current)
///         || same_speaker_overlap(&previous, &current).is_some();
///     assert_eq!(start < floor, fires);
/// }
/// // A short interval: its start is the binding bound.
/// let short = WrittenTiming::new(1_000, 1_200);
/// assert_eq!(same_speaker_start_floor(&short).milliseconds(), 1_000);
/// // Clamping a proposed start is one `max`.
/// assert_eq!(800.max(same_speaker_start_floor(&short).milliseconds()), 1_000);
/// ```
#[must_use]
pub const fn same_speaker_start_floor(previous: &WrittenTiming) -> StartFloor {
    let overlap_floor = previous.end_ms.saturating_sub(SPEAKER_OVERLAP_TOLERANCE_MS);
    StartFloor(if overlap_floor > previous.start_ms {
        overlap_floor
    } else {
        previous.start_ms
    })
}

/// The latest end the same speaker's immediately previous turn may have
/// without [`same_speaker_overlap`] firing against `current`.
///
/// For every `previous`, `previous.end_ms > ceiling.milliseconds()` exactly
/// when [`same_speaker_overlap`] returns a value. It bounds the overlap rule
/// only: whether `previous` starts after `current` is [`starts_before`]'s
/// question, about starts.
///
/// ```
/// use talkbank_model::WrittenTiming;
/// use talkbank_model::validation::{same_speaker_end_ceiling, same_speaker_overlap};
///
/// let current = WrittenTiming::new(3_000, 5_000);
/// let ceiling = same_speaker_end_ceiling(&current).milliseconds();
/// assert_eq!(ceiling, 3_500);
/// for end in [2_000, 3_500, 3_501, 6_000] {
///     let previous = WrittenTiming::new(1_000, end);
///     assert_eq!(end > ceiling, same_speaker_overlap(&previous, &current).is_some());
/// }
/// ```
#[must_use]
pub const fn same_speaker_end_ceiling(current: &WrittenTiming) -> EndCeiling {
    EndCeiling(
        current
            .start_ms
            .saturating_add(SPEAKER_OVERLAP_TOLERANCE_MS),
    )
}

/// The earliest start, in milliseconds, a same-speaker turn may have after a
/// given turn without E701 or E704. Only [`same_speaker_start_floor`] makes
/// one, so a value is always that rule's bound for some interval, never a
/// time from elsewhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StartFloor(u64);

impl StartFloor {
    /// The bound in milliseconds: a start below it fires a rule.
    #[must_use]
    pub const fn milliseconds(self) -> u64 {
        self.0
    }
}

/// The latest end, in milliseconds, the same speaker's previous turn may have
/// without E704 against a given turn. Only [`same_speaker_end_ceiling`]
/// makes one, so a value is always that rule's bound for some interval,
/// never a time from elsewhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EndCeiling(u64);

impl EndCeiling {
    /// The bound in milliseconds: an end above it fires E704.
    #[must_use]
    pub const fn milliseconds(self) -> u64 {
        self.0
    }
}

/// A same-speaker overlap above [`SPEAKER_OVERLAP_TOLERANCE_MS`], in
/// milliseconds. Only [`same_speaker_overlap`] makes one, so a value always
/// exceeds the tolerance. Serialized as the bare number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, JsonSchema)]
#[serde(transparent)]
pub struct SpeakerOverlap(u64);

impl SpeakerOverlap {
    /// The overlap in milliseconds, always above the tolerance.
    #[must_use]
    pub const fn milliseconds(self) -> u64 {
        self.0
    }
}

/// One timed utterance in a speaker timing finding: its position among the
/// file's utterances, its speaker and its selected interval with the role
/// that supplied it ([`Utterance::selected_media_bullet`]).
///
/// Only the walk over a parsed file makes one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct TimedTurn {
    /// The utterance's 0-based position among the file's utterances
    /// (diagnostic messages number utterances from 1).
    #[serde(rename = "utterance_index")]
    idx: UtteranceIdx,
    /// The utterance's speaker.
    speaker: SpeakerCode,
    /// The selected interval and the bullet that supplied it.
    selection: SelectedMediaTiming,
}

impl TimedTurn {
    /// The utterance's 0-based position among the file's utterances.
    #[must_use]
    pub const fn idx(&self) -> UtteranceIdx {
        self.idx
    }

    /// The utterance's speaker.
    #[must_use]
    pub const fn speaker(&self) -> &SpeakerCode {
        &self.speaker
    }

    /// The selected interval and the bullet that supplied it.
    #[must_use]
    pub const fn selection(&self) -> SelectedMediaTiming {
        self.selection
    }

    /// The selected interval, whichever bullet supplied it.
    #[must_use]
    pub fn timing(&self) -> WrittenTiming {
        self.selection.into_inner()
    }

    /// The 1-based utterance number diagnostic messages use.
    fn number(&self) -> usize {
        self.idx.raw() + 1
    }
}

/// One speaker timing violation, as validation reports it: the two turns a
/// rule compared and the rule that fired.
///
/// "Previous" is the immediately previous turn on the timeline the rule
/// reads, in file order, never the latest end or start seen so far;
/// [`TimingRule`] says which timeline each rule reads.
///
/// A turn that violates a rule still becomes the previous turn for the next
/// comparison. One turn can produce several findings; the walk yields them in
/// file order and, for one turn, in the order document order, backward start,
/// overlap.
///
/// The fields are private, so only the walk makes one. On the wire it is one
/// object: the `finding` tag (`backward_start`, `excess_overlap` or
/// `backward_document_start`), `previous`, `current` and, for an overlap,
/// `overlap_ms`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpeakerTimingFinding {
    /// The earlier turn the rule compared against.
    previous: TimedTurn,
    /// The turn that violates the rule.
    current: TimedTurn,
    /// The rule that fired.
    rule: TimingRule,
}

impl SpeakerTimingFinding {
    /// Compare findings from the same transcript in the timing walk's order.
    /// Validation diagnostics can group findings from different turns by rule.
    #[must_use]
    pub fn cmp_file_order(&self, other: &Self) -> std::cmp::Ordering {
        (self.current.idx, self.rule.report_order())
            .cmp(&(other.current.idx, other.rule.report_order()))
    }

    /// The earlier turn the rule compared against.
    #[must_use]
    pub const fn previous(&self) -> &TimedTurn {
        &self.previous
    }

    /// The turn that violates the rule; its diagnostic points at its bullet.
    #[must_use]
    pub const fn current(&self) -> &TimedTurn {
        &self.current
    }

    /// The rule that fired, with what it measured.
    #[must_use]
    pub const fn rule(&self) -> TimingRule {
        self.rule
    }

    /// The code of the diagnostic validation reports for this finding.
    #[must_use]
    pub const fn code(&self) -> ErrorCode {
        self.rule.code()
    }

    /// The finding's identity: which rule, between which two turns, whatever
    /// the turns' timings or the measured overlap are.
    ///
    /// Two findings with the same key are the same violation observed at two
    /// moments, for instance before and after a repair edit that moved one
    /// turn but not far enough. Comparing whole findings would call those
    /// different, because the timings and the overlap are part of a finding.
    #[must_use]
    pub const fn key(&self) -> FindingKey {
        FindingKey {
            kind: self.rule.kind(),
            previous: self.previous.idx,
            current: self.current.idx,
        }
    }
}

/// The identity of a [`SpeakerTimingFinding`]: its rule's kind and the
/// positions of its two turns. Only [`SpeakerTimingFinding::key`] makes one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FindingKey {
    kind: TimingRuleKind,
    previous: UtteranceIdx,
    current: UtteranceIdx,
}

impl FindingKey {
    /// Which rule fired.
    #[must_use]
    pub const fn kind(self) -> TimingRuleKind {
        self.kind
    }

    /// The position of the earlier turn among the file's utterances.
    #[must_use]
    pub const fn previous(self) -> UtteranceIdx {
        self.previous
    }

    /// The position of the turn that violates the rule.
    #[must_use]
    pub const fn current(self) -> UtteranceIdx {
        self.current
    }

    /// Observe whether this comparison still fails among a document's
    /// utterances, starting at its first utterance and walking in file order.
    /// Later utterances cannot affect the comparison at `current()`.
    pub fn holds_among<'file>(self, utterances: impl Iterator<Item = &'file Utterance>) -> bool {
        let through_current = utterances.take(self.current.raw().saturating_add(1));
        speaker_timing_walk(through_current, |_| {}).any(|located| located.finding.key() == self)
    }
}

/// Which speaker timing rule fired, without what it measured: the payload-free
/// counterpart of [`TimingRule`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TimingRuleKind {
    /// E701; see [`TimingRule::BackwardStart`].
    BackwardStart,
    /// E704; see [`TimingRule::ExcessOverlap`].
    ExcessOverlap,
    /// E362 document order; see [`TimingRule::BackwardDocumentStart`].
    BackwardDocumentStart,
}

impl TimingRuleKind {
    /// A stable name for this rule, for a caller that stores it (a database
    /// column, a receipt) and queries it later.
    ///
    /// The names match the `finding` tags of the JSON form today, but they are
    /// their own contract: renaming a variant never changes one, and a stored
    /// name is never reused for a different rule. Exhaustive, so a new rule
    /// cannot compile without one.
    #[must_use]
    pub const fn stored_name(self) -> &'static str {
        match self {
            Self::BackwardStart => "backward_start",
            Self::ExcessOverlap => "excess_overlap",
            Self::BackwardDocumentStart => "backward_document_start",
        }
    }
}

/// Which speaker timing rule a [`SpeakerTimingFinding`] reports, and so which
/// timeline its `previous` turn comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimingRule {
    /// E701: `current` starts before the same speaker's immediately previous
    /// timed turn started ([`starts_before`] on the speaker's timeline).
    /// Terminal and internal selections alike are on that timeline; untimed
    /// utterances in between are skipped.
    BackwardStart,
    /// E704: the same speaker's immediately previous timed turn runs past the
    /// start of `current` by this much, more than the tolerance
    /// ([`same_speaker_overlap`]). Same timeline as `BackwardStart`.
    ExcessOverlap(SpeakerOverlap),
    /// E362: a terminal selection starts before the immediately previous
    /// terminal selection of any speaker ([`starts_before`] on the
    /// document's timeline). Internal selections are not on that timeline.
    BackwardDocumentStart,
}

impl TimingRule {
    /// The code of the diagnostic validation reports for this rule.
    #[must_use]
    pub const fn code(self) -> ErrorCode {
        match self {
            Self::BackwardStart => E701,
            Self::ExcessOverlap(_) => E704,
            Self::BackwardDocumentStart => ErrorCode::TimestampBackwards,
        }
    }

    /// Which rule this is, without what it measured. Its
    /// [`TimingRuleKind::stored_name`] is the name to store.
    #[must_use]
    pub const fn kind(self) -> TimingRuleKind {
        match self {
            Self::BackwardStart => TimingRuleKind::BackwardStart,
            Self::ExcessOverlap(_) => TimingRuleKind::ExcessOverlap,
            Self::BackwardDocumentStart => TimingRuleKind::BackwardDocumentStart,
        }
    }

    /// Where validation reports this rule's findings among the file's
    /// document-wide diagnostics.
    const fn report_order(self) -> ReportOrder {
        match self {
            Self::BackwardDocumentStart => ReportOrder::DuringPass,
            Self::BackwardStart => ReportOrder::BackwardStart,
            Self::ExcessOverlap(_) => ReportOrder::Overlap,
        }
    }
}

/// When validation reports a speaker timing finding. Declaration order is
/// reporting order; within one value, findings keep file order.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum ReportOrder {
    /// Document order inversions: as the pass ends, before the media linkage
    /// and precode findings.
    DuringPass,
    /// Same-speaker backward starts, after the precode findings.
    BackwardStart,
    /// Same-speaker overlaps, last.
    Overlap,
}

impl Serialize for SpeakerTimingFinding {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        SpeakerTimingFindingWire::of(self).serialize(serializer)
    }
}

/// The schema of a [`SpeakerTimingFinding`] is the schema of its JSON form.
impl JsonSchema for SpeakerTimingFinding {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        SpeakerTimingFindingWire::schema_name()
    }

    fn schema_id() -> std::borrow::Cow<'static, str> {
        SpeakerTimingFindingWire::schema_id()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        SpeakerTimingFindingWire::json_schema(generator)
    }
}

/// One speaker timing violation, as validation reports it: the two turns a
/// rule compared and, as the `finding` tag, the rule that fired.
///
/// "Previous" is the immediately previous turn on the timeline the rule
/// reads, in file order, never the latest end or start seen so far:
/// `backward_start` and `excess_overlap` compare a turn with the same
/// speaker's immediately previous timed turn (terminal or internal
/// selection alike); `backward_document_start` compares a terminal selection
/// with the immediately previous terminal selection of any speaker.
// The JSON form, borrowed from the finding: one object per finding with the
// tag first, as the finding was written when it was an enum of three struct
// variants.
#[derive(Serialize, JsonSchema)]
#[serde(tag = "finding", rename_all = "snake_case")]
#[schemars(rename = "SpeakerTimingFinding")]
enum SpeakerTimingFindingWire<'a> {
    /// E701: `current` starts before the same speaker's immediately previous
    /// timed turn started.
    BackwardStart {
        /// The same speaker's immediately previous timed turn.
        previous: &'a TimedTurn,
        /// The turn that starts too early.
        current: &'a TimedTurn,
    },
    /// E704: the same speaker's immediately previous timed turn runs past the
    /// start of `current` by more than the tolerance.
    ExcessOverlap {
        /// The same speaker's immediately previous timed turn.
        previous: &'a TimedTurn,
        /// The turn that starts inside it.
        current: &'a TimedTurn,
        /// How far `previous` runs past the start of `current`.
        #[serde(rename = "overlap_ms")]
        overlap: SpeakerOverlap,
    },
    /// E362: a terminal selection starts before the immediately previous
    /// terminal selection of any speaker.
    BackwardDocumentStart {
        /// The immediately previous terminal selection in the file.
        previous: &'a TimedTurn,
        /// The terminal selection that starts too early.
        current: &'a TimedTurn,
    },
}

impl<'a> SpeakerTimingFindingWire<'a> {
    /// Borrow `finding`. Exhaustive destructuring, so a field added to the
    /// finding fails to compile here until it is written.
    const fn of(finding: &'a SpeakerTimingFinding) -> Self {
        let SpeakerTimingFinding {
            previous,
            current,
            rule,
        } = finding;
        match *rule {
            TimingRule::BackwardStart => Self::BackwardStart { previous, current },
            TimingRule::ExcessOverlap(overlap) => Self::ExcessOverlap {
                previous,
                current,
                overlap,
            },
            TimingRule::BackwardDocumentStart => Self::BackwardDocumentStart { previous, current },
        }
    }
}

impl ChatFile {
    /// Every speaker timing violation in this file, in file order: the
    /// findings behind its E701, E704 and E362 document order diagnostics.
    ///
    /// Validation reads the same walk and turns each finding into its
    /// diagnostic, so these are exactly the diagnostics validation reports
    /// for those three rules, as values. Any parsed file can be asked,
    /// including one with other errors. See [`SpeakerTimingFinding`] for what
    /// "previous" means for each rule.
    pub fn speaker_timing_findings(&self) -> impl Iterator<Item = SpeakerTimingFinding> + '_ {
        speaker_timing_walk(self.utterances(), |_| {}).map(|located| located.finding)
    }
}

/// The one walk: each timed utterance advances the timelines it belongs to,
/// and each comparison that fails yields its finding with the location its
/// diagnostic points at. `observe_turn` sees every utterance, timed or not,
/// before its findings, so validation can bind other per-utterance scans to
/// this pass.
fn speaker_timing_walk<'file>(
    utterances: impl Iterator<Item = &'file Utterance>,
    mut observe_turn: impl FnMut(&'file Utterance),
) -> impl Iterator<Item = LocatedFinding> {
    let mut timelines = Timelines::default();
    utterances.enumerate().flat_map(move |(index, utterance)| {
        observe_turn(utterance);
        TurnView::observe(UtteranceIdx::new(index), utterance)
            .map(|current| timelines.advance(current))
            .into_iter()
            .flatten()
            .flatten()
    })
}

/// Observe the document in one pass, retaining every speaker timing finding,
/// in walk order, for the validation phase to settle: reported as
/// diagnostics, or handed back as values.
pub(crate) fn observe_temporal_constraints<'file>(
    file: &'file ChatFile,
    observe_turn: impl FnMut(&'file Utterance),
) -> SpeakerTimingFindings {
    SpeakerTimingFindings(speaker_timing_walk(file.utterances(), observe_turn).collect())
}

/// Every speaker timing finding of one walk, in walk order, not yet settled.
/// Settling consumes it, so a finding is either reported or handed back,
/// never both and never neither.
pub(crate) struct SpeakerTimingFindings(Vec<LocatedFinding>);

impl SpeakerTimingFindings {
    /// Report every finding in reporting order: document order inversions,
    /// then `between` (the document checks reported at that point, whose
    /// result is returned), then backward starts and overlaps, each rule's
    /// findings in file order.
    pub(crate) fn report<T>(self, errors: &impl ErrorSink, between: impl FnOnce() -> T) -> T {
        let mut ordered = self.0;
        // A stable sort, so each rule's findings keep file order.
        ordered.sort_by_key(LocatedFinding::report_order);
        let during_pass =
            ordered.partition_point(|located| located.report_order() == ReportOrder::DuringPass);
        let mut findings = ordered.into_iter();
        for located in findings.by_ref().take(during_pass) {
            errors.report(located.into_diagnostic());
        }
        let between = between();
        for located in findings {
            errors.report(located.into_diagnostic());
        }
        between
    }

    /// The findings as values, in walk order (the order
    /// [`ChatFile::speaker_timing_findings`] yields), reporting none.
    pub(crate) fn into_findings(self) -> Vec<SpeakerTimingFinding> {
        self.0.into_iter().map(|located| located.finding).collect()
    }
}

/// One timed utterance as the walk holds it: borrowed, with the selected
/// bullet still in hand for its location.
#[derive(Clone, Copy)]
struct TurnView<'file> {
    idx: UtteranceIdx,
    speaker: &'file SpeakerCode,
    selected: SelectedMediaBullet<'file>,
}

impl<'file> TurnView<'file> {
    fn observe(idx: UtteranceIdx, utterance: &'file Utterance) -> Option<Self> {
        Some(Self {
            idx,
            speaker: &utterance.main.speaker,
            selected: utterance.selected_media_bullet()?,
        })
    }

    fn timing(self) -> WrittenTiming {
        self.selected.into_inner().timing
    }

    /// The owned turn a finding carries.
    fn turn(self) -> TimedTurn {
        TimedTurn {
            idx: self.idx,
            speaker: self.speaker.clone(),
            selection: self.selected.timing(),
        }
    }
}

/// The two timelines a selected interval can join: its speaker's, and, for a
/// terminal selection, the document's. Each holds its immediately previous
/// turn, which every new turn replaces whether or not it violated a rule.
#[derive(Default)]
struct Timelines<'file> {
    previous_terminal: Option<TurnView<'file>>,
    by_speaker: HashMap<&'file SpeakerCode, TurnView<'file>>,
}

impl<'file> Timelines<'file> {
    /// Advance both timelines past `current`, and return its findings in
    /// walk order: document order, backward start, overlap.
    fn advance(&mut self, current: TurnView<'file>) -> [Option<LocatedFinding>; 3] {
        let previous_terminal = match current.selected {
            SelectedMedia::Terminal(_) => self.previous_terminal.replace(current),
            SelectedMedia::Internal(_) => None,
        };
        let previous_speaker = self.by_speaker.insert(current.speaker, current);

        // The document's timeline.
        let document = previous_terminal
            .filter(|previous| starts_before(&previous.timing(), &current.timing()))
            .map(|previous| {
                LocatedFinding::new(previous, current, TimingRule::BackwardDocumentStart)
            });
        // The speaker's timeline.
        let Some(previous) = previous_speaker else {
            return [document, None, None];
        };
        let backward = starts_before(&previous.timing(), &current.timing())
            .then(|| LocatedFinding::new(previous, current, TimingRule::BackwardStart));
        let overlap = same_speaker_overlap(&previous.timing(), &current.timing()).map(|overlap| {
            LocatedFinding::new(previous, current, TimingRule::ExcessOverlap(overlap))
        });
        [document, backward, overlap]
    }
}

/// A finding and the location of its current turn's selected bullet, where
/// its diagnostic points. The location stays here, out of the public
/// finding: it is a source span, and the finding names utterances by
/// position.
struct LocatedFinding {
    finding: SpeakerTimingFinding,
    at: Location,
}

impl LocatedFinding {
    /// The finding `rule` makes of `current` against `previous`, located at
    /// `current`'s selected bullet.
    fn new(previous: TurnView<'_>, current: TurnView<'_>, rule: TimingRule) -> Self {
        Self {
            finding: SpeakerTimingFinding {
                previous: previous.turn(),
                current: current.turn(),
                rule,
            },
            at: current.selected.into_inner().location,
        }
    }

    const fn report_order(&self) -> ReportOrder {
        self.finding.rule.report_order()
    }

    /// The diagnostic validation reports for this finding, carrying it.
    fn into_diagnostic(self) -> ParseError {
        let Self { finding, at } = self;
        let code = finding.code();
        let (previous, current) = (finding.previous(), finding.current());
        let diagnostic = match finding.rule() {
            TimingRule::BackwardStart => {
                let speaker = current.speaker.as_str();
                let previous_number = previous.number();
                let current_number = current.number();
                let previous_start = previous.timing().start_ms;
                let current_start = current.timing().start_ms;
                ParseError::new(
                    code,
                    DiagnosticLocation::from(at),
                    bullet_context(current.timing()),
                    format!(
                        "Same-speaker start time not monotonic: speaker '{speaker}' utterance {current_number} \
                         starts at {current_start}ms but their utterance {previous_number} started at {previous_start}ms",
                    ),
                )
                .with_suggestion(format!(
                    "Adjust bullet to start at or after {previous_start}ms"
                ))
            }
            TimingRule::ExcessOverlap(overlap) => {
                let speaker = current.speaker.as_str();
                let previous_number = previous.number();
                let current_number = current.number();
                let previous_end = previous.timing().end_ms;
                let current_start = current.timing().start_ms;
                let overlap = overlap.milliseconds();
                let floor = same_speaker_start_floor(&previous.timing()).milliseconds();
                ParseError::new(
                    code,
                    DiagnosticLocation::from(at),
                    bullet_context(current.timing()),
                    format!(
                        "Speaker '{speaker}' overlaps with self: utterance {previous_number} ends at {previous_end}ms \
                         but utterance {current_number} starts at {current_start}ms ({overlap}ms overlap exceeds {SPEAKER_OVERLAP_TOLERANCE_MS}ms tolerance)",
                    ),
                )
                .with_suggestion(format!(
                    "Adjust bullet to start at or after {floor}ms (tolerating {SPEAKER_OVERLAP_TOLERANCE_MS}ms overlap)"
                ))
            }
            TimingRule::BackwardDocumentStart => {
                ParseError::at_location(
                    code,
                    at,
                    format!(
                        "Media bullet timestamp {}ms comes before previous timestamp {}ms (timestamps must increase monotonically)",
                        current.timing().start_ms,
                        previous.timing().start_ms
                    ),
                )
                .with_suggestion("Ensure media bullets are in chronological order within the same media file")
            }
        };
        diagnostic.with_speaker_timing(finding)
    }
}

fn bullet_context(timing: WrittenTiming) -> ErrorContext {
    let text = format!("{}_{}", timing.start_ms, timing.end_ms);
    let span = Span::new(0, text.len());
    ErrorContext::new(text.clone(), span, text)
}

/// Returns whether utterance content includes at least one transcribed word,
/// at any depth.
///
/// Untranscribed placeholders (`xxx`, `yyy`, `www`) and words with empty
/// cleaned text do not supply lexical transcription. This is not a timing
/// eligibility predicate: untranscribed speech still occupies time, and every
/// collected bullet participates in same-speaker temporal validation.
///
/// Classifying through [`ContentStructure`](crate::model::content::ContentStructure) means this predicate cannot hold a
/// different opinion about which variants are containers than the traversals
/// around it, which is the drift that produced both bugs.
///
/// Public library API for downstream tools. Chatter's own validators do not
/// call it, so coverage of Chatter's paths does not decide whether it stays.
#[must_use]
pub fn has_transcribed_content(content: &[UtteranceContent]) -> bool {
    content
        .iter()
        .any(|item| item.structure().any_word(&word_is_transcribed))
}

/// Returns `true` for a lexical word token with usable transcription.
fn word_is_transcribed(word: &Word) -> bool {
    word.untranscribed().is_none() && !word.cleaned_text().is_empty()
}

#[cfg(test)]
mod tests {
    use super::has_transcribed_content;
    use crate::model::{
        BracketedContent, BracketedItem, Group, Retrace, RetraceContent, RetraceKind,
        UtteranceContent, Word, WordCategory,
    };

    // Canonical timing integration contracts live in talkbank-parser-tests.

    /// Guards: Filler-category words count as lexical transcription for timing.
    /// Kind: policy
    /// Not a type: Closed content variants preserve lexical category and nested ownership during
    ///   classification. Timing policy deliberately includes the typed `you_know` filler category.
    /// State: none
    /// Concurrency: none
    #[test]
    fn fillers_count_as_transcribed_content() -> Result<(), Box<dyn std::error::Error>> {
        let content = vec![UtteranceContent::Word(Box::new(Word::from_marked_content(
            crate::Location::Unlocated,
            crate::WordContents::new([
                crate::WordContent::Text(crate::WordText::from(crate::word_text!("you"))),
                crate::WordContent::LinkageMarker(crate::WordLinkageMarker::new(
                    crate::Location::Unlocated,
                )),
                crate::WordContent::Text(crate::WordText::from(crate::word_text!("know"))),
            ])?,
            Some(WordCategory::Filler),
            None,
        )?))];

        assert!(has_transcribed_content(&content));
        Ok(())
    }

    /// Guards: The xxx-only content population supplies no lexical transcription.
    /// Kind: policy
    /// Not a type: Closed content variants preserve lexical category and nested ownership during
    ///   classification. CHAT placeholder spelling must be excluded by the transcription
    ///   classifier.
    /// State: none
    /// Concurrency: none
    #[test]
    fn untranscribed_only_content_has_no_lexical_transcription() {
        let content = vec![UtteranceContent::Word(Box::new(Word::new(
            crate::Location::Unlocated,
            crate::WordText::from(crate::word_text!("xxx")),
        )))];

        assert!(!has_transcribed_content(&content));
    }

    /// Retraced lexical words remain transcribed content. This classification
    /// is independent of the timing obligation shared by all timed speech.
    /// Guards: Lexical words inside a retrace still supply transcription.
    /// Kind: policy
    /// Not a type: Closed content variants preserve lexical category and nested ownership during
    ///   classification. A retrace containing dog must survive classification when all exterior
    ///   content is xxx.
    /// State: none
    /// Concurrency: none
    #[test]
    fn retraced_words_are_transcribed_content() {
        let retraced = Retrace {
            content: RetraceContent::Group(BracketedContent::new(crate::model::NonEmptyVec::new(
                BracketedItem::Word(Box::new(Word::new(
                    crate::Location::Unlocated,
                    crate::WordText::from(crate::word_text!("dog")),
                ))),
                [],
            ))),
            kind: RetraceKind::Retracing,
            location: crate::Location::Unlocated,
            marker_location: crate::Location::Unlocated,
        };
        let content = vec![
            UtteranceContent::Retrace(Box::new(retraced)),
            // Everything OUTSIDE the retrace is untranscribed, so the retrace
            // is the only thing that supplies lexical transcription.
            UtteranceContent::Word(Box::new(Word::new(
                crate::Location::Unlocated,
                crate::WordText::from(crate::word_text!("xxx")),
            ))),
        ];

        assert!(has_transcribed_content(&content));
    }

    /// The bracketed half recursed into nothing at all, so a word one level
    /// down inside a group was invisible to it.
    /// Guards: Nested unannotated groups preserve their lexical transcription contribution.
    /// Kind: policy
    /// Not a type: Closed content variants preserve lexical category and nested ownership during
    ///   classification. The traversal must reach dog through two Group payloads without requiring
    ///   annotations.
    /// State: none
    /// Concurrency: none
    #[test]
    fn words_nested_inside_a_bracketed_group_are_transcribed_content() {
        let inner = Group {
            content: BracketedContent::new(crate::model::NonEmptyVec::new(
                BracketedItem::Word(Box::new(Word::new(
                    crate::Location::Unlocated,
                    crate::WordText::from(crate::word_text!("dog")),
                ))),
                [],
            )),
            location: crate::Location::Unlocated,
            trailing_space: None,
        };
        let outer = Group {
            // A nested group carrying no annotations, which is what this test
            // means and could not say until `BracketedItem::Group` existed: it
            // used to build an ANNOTATED group with an empty list.
            content: BracketedContent::new(crate::model::NonEmptyVec::new(
                BracketedItem::Group(inner),
                [],
            )),
            location: crate::Location::Unlocated,
            trailing_space: None,
        };
        let content = vec![UtteranceContent::Group(outer)];

        assert!(has_transcribed_content(&content));
    }
}

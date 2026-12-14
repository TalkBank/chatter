//! Reference-mode identification: pick the donor speaker matching a
//! reference anchor by multiset-Jaccard text similarity.

use std::collections::{BTreeMap, HashMap};

use serde::Serialize;
use talkbank_model::SpeakerCode;
use talkbank_model::alignment::helpers::{WordItem, walk_words};
use talkbank_model::chars::CharacterClass;
use talkbank_model::model::{ChatFile, LexicalKey, Word};

use crate::PipelineError;

use super::error::SpeakerIdError;
use super::types::{ConfidenceMargin, ConfidenceThreshold, JaccardScore};

/// Default confidence threshold for reference mode: the
/// winner→runner-up Jaccard margin must be at least 2.0× for the
/// auto-decision to stand. Below threshold the operator is asked to
/// adjudicate.
///
/// Hand-set and uncalibrated. The only record behind it is a pilot sweep
/// over 20 two-speaker sessions that printed margins without knowing the
/// true speakers: 15 of 20 at 2.0× or more, five between 1.6× and 1.9×.
/// That is coverage, not accuracy; how often an automatic decision at
/// 2.0× names the wrong speaker has never been measured. Calibrating it
/// needs sessions whose speakers a person identified independently.
pub const DEFAULT_CONFIDENCE_THRESHOLD: ConfidenceThreshold = ConfidenceThreshold::DEFAULT;

/// Lexical-ranking outcome produced before the confidence policy accepts or
/// refuses an automatic speaker decision.
///
/// Carries the per-speaker support that derives every score, plus the
/// winner→runner-up margin. Fields are private so a winner, evidence map, and
/// margin from different ranking runs cannot be recombined into a report that
/// never existed.
#[derive(Debug, Clone)]
pub struct DonorMatchReport {
    /// Donor speaker whose token bag best matched the reference
    /// anchor. In the eventual mapping this speaker is marked for
    /// `Drop`, the reference covers them authoritatively, so the
    /// downstream merge will pull their utterances from the reference
    /// rather than the donor.
    winner: SpeakerCode,

    /// Absolute lexical evidence for every donor speaker against the
    /// reference anchor bag. The Jaccard score is derived from these
    /// counts, so callers cannot receive a score whose support has been
    /// discarded or drifted.
    evidence: HashMap<SpeakerCode, LexicalMatchEvidence>,

    /// Winner-to-runner-up ratio, retained before any confidence admission.
    margin: ConfidenceMargin,
}

impl DonorMatchReport {
    /// Consume completed lexical evidence into admission at one concrete threshold.
    /// Refusal retains the same report for review or a different policy.
    pub fn assess(
        self,
        threshold: ConfidenceThreshold,
    ) -> Result<ConfidenceMatch<AcceptedConfidence>, SpeakerIdError> {
        if self.margin.meets(threshold) {
            Ok(ConfidenceMatch {
                report: self,
                threshold,
                state: std::marker::PhantomData,
            })
        } else {
            Err(SpeakerIdError::LowConfidence(ConfidenceMatch {
                report: self,
                threshold,
                state: std::marker::PhantomData,
            }))
        }
    }

    /// Donor speaker selected by the ranking step.
    pub fn winner(&self) -> &SpeakerCode {
        &self.winner
    }

    /// Winner-to-runner-up confidence state derived from this report's scores.
    pub fn margin(&self) -> ConfidenceMargin {
        self.margin
    }

    /// Lexical evidence for one donor speaker, when that speaker participated
    /// in the ranking.
    pub fn evidence_for(&self, speaker: &SpeakerCode) -> Option<LexicalMatchEvidence> {
        self.evidence.get(speaker).copied()
    }

    /// Iterate over every donor speaker's lexical support without exposing a
    /// mutable report representation.
    pub fn lexical_evidence(
        &self,
    ) -> impl ExactSizeIterator<Item = (&SpeakerCode, LexicalMatchEvidence)> + '_ {
        self.evidence
            .iter()
            .map(|(speaker, evidence)| (speaker, *evidence))
    }

    /// Render the typed Jaccard scores into the on-disk override-file
    /// shape (deterministic `BTreeMap<String, f64>`, sorted by
    /// speaker code).
    pub fn scores_to_serializable(&self) -> BTreeMap<String, f64> {
        self.evidence
            .iter()
            .map(|(speaker, evidence)| (speaker.as_str().to_string(), evidence.score().value()))
            .collect()
    }

    /// Render the typed margin into the on-disk override-file shape.
    /// `None` when the runner-up scored zero AND the winner also
    /// scored zero (no information); `Some(INFINITY)` when the
    /// winner alone took everything.
    pub fn margin_to_serializable(&self) -> Option<f64> {
        match self.margin {
            ConfidenceMargin::NoInformation => None,
            ConfidenceMargin::Finite(ratio) => Some(ratio.value()),
            ConfidenceMargin::Unbounded => Some(f64::INFINITY),
        }
    }

    /// Produce the stable, serialization-ready evidence view used by CLI and
    /// experiment tooling.
    pub fn record(&self) -> RecordedDonorMatchReport {
        RecordedDonorMatchReport {
            schema_version: 1,
            winner: self.winner.as_str().to_owned(),
            margin: RecordedConfidenceMargin::from(self.margin),
            speakers: self
                .evidence
                .iter()
                .map(|(speaker, evidence)| {
                    (
                        speaker.as_str().to_owned(),
                        RecordedLexicalMatchEvidence::from(*evidence),
                    )
                })
                .collect(),
        }
    }
}

/// The retained threshold was met by the completed lexical evidence.
#[derive(Debug, Clone)]
pub enum AcceptedConfidence {}

/// The retained threshold refused the completed lexical evidence.
#[derive(Debug, Clone)]
pub enum RefusedConfidence {}

/// A completed report classified at one retained confidence threshold.
/// Only DonorMatchReport::assess constructs these owners after its actual comparison.
#[derive(Debug, Clone)]
pub struct ConfidenceMatch<State> {
    report: DonorMatchReport,
    threshold: ConfidenceThreshold,
    state: std::marker::PhantomData<State>,
}

impl<State> ConfidenceMatch<State> {
    /// The threshold established by this admission.
    pub fn threshold(&self) -> ConfidenceThreshold {
        self.threshold
    }

    /// Consume the policy judgment while retaining completed lexical evidence.
    pub fn into_report(self) -> DonorMatchReport {
        self.report
    }

    /// Reassess another policy without rebuilding or ranking token bags.
    pub fn reassess(
        self,
        threshold: ConfidenceThreshold,
    ) -> Result<ConfidenceMatch<AcceptedConfidence>, SpeakerIdError> {
        self.report.assess(threshold)
    }
}

impl<State> std::ops::Deref for ConfidenceMatch<State> {
    type Target = DonorMatchReport;

    fn deref(&self) -> &Self::Target {
        &self.report
    }
}

/// Stable serialization boundary for one reference-mode match report.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RecordedDonorMatchReport {
    /// Wire schema for this report shape.
    pub schema_version: u8,
    /// Donor speaker selected by the ranking step.
    pub winner: String,
    /// Typed winner-to-runner-up comparison.
    pub margin: RecordedConfidenceMargin,
    /// Per-speaker support keyed in deterministic speaker-code order.
    pub speakers: BTreeMap<String, RecordedLexicalMatchEvidence>,
}

/// Stable evidence boundary for every outcome reached after both CHAT files
/// have parsed successfully.
///
/// The tagged outcome keeps matched evidence, structural refusals, and their
/// outcome-specific fields from being combined into impossible records.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RecordedSpeakerIdentificationAttempt {
    /// Wire schema for the complete attempt record.
    pub schema_version: u8,
    /// Outcome-specific evidence.
    #[serde(flatten)]
    pub outcome: RecordedSpeakerIdentificationOutcome,
}

impl RecordedSpeakerIdentificationAttempt {
    /// Record an accepted lexical match.
    pub fn accepted(report: &ConfidenceMatch<AcceptedConfidence>) -> Self {
        Self {
            schema_version: 1,
            outcome: RecordedSpeakerIdentificationOutcome::Accepted {
                threshold: report.threshold().value(),
                match_report: report.record(),
            },
        }
    }

    /// Record a match that was observed but refused by its threshold.
    pub fn low_confidence(report: &ConfidenceMatch<RefusedConfidence>) -> Self {
        Self {
            schema_version: 1,
            outcome: RecordedSpeakerIdentificationOutcome::LowConfidence {
                threshold: report.threshold().value(),
                match_report: report.record(),
            },
        }
    }

    /// Record that the requested reference anchor had no utterances.
    pub fn reference_missing_anchor(anchor: &SpeakerCode) -> Self {
        Self {
            schema_version: 1,
            outcome: RecordedSpeakerIdentificationOutcome::ReferenceMissingAnchor {
                anchor: anchor.as_str().to_owned(),
            },
        }
    }

    /// Record that the donor did not offer at least two speaker tracks.
    pub fn donor_too_few_speakers(speakers: &[SpeakerCode]) -> Self {
        Self {
            schema_version: 1,
            outcome: RecordedSpeakerIdentificationOutcome::DonorTooFewSpeakers {
                speakers: speakers
                    .iter()
                    .map(|speaker| speaker.as_str().to_owned())
                    .collect(),
            },
        }
    }

    /// Record that a parsed-input precondition failed before lexical matching
    /// could begin.
    pub fn input_rejected(
        input: RecordedSpeakerIdentificationInput,
        error: &PipelineError,
    ) -> Self {
        let failure_kind = match error {
            PipelineError::SpeakerRewrite(reason) => match reason {
                // An entry with extra words (E554) is a declaration that
                // cannot be read, recorded as such.
                crate::SpeakerRewriteError::Declaration(_)
                | crate::SpeakerRewriteError::ExtraWords { .. } => {
                    RecordedInputFailureKind::ParticipantDeclaration
                }
            },
            PipelineError::InternalFailure(_) => RecordedInputFailureKind::InternalFailure,
            PipelineError::Io(_) => RecordedInputFailureKind::Io,
            PipelineError::ParserCreation(_) => RecordedInputFailureKind::ParserCreation,
            PipelineError::Parse(_) => RecordedInputFailureKind::Parse,
            PipelineError::Validation(_) => RecordedInputFailureKind::Validation,
            PipelineError::IncompleteValidation(_) => {
                RecordedInputFailureKind::IncompleteValidation
            }
            PipelineError::JsonSerialization(_) => RecordedInputFailureKind::JsonSerialization,
            PipelineError::DroppedContent(_) => RecordedInputFailureKind::DroppedContent,
            PipelineError::UnreportedRecovery(_) => RecordedInputFailureKind::UnreportedRecovery,
        };
        // A failure without located diagnostics records no codes.
        let diagnostic_codes = error.diagnostics().map_or_else(Vec::new, |diagnostics| {
            diagnostics
                .iter()
                .map(|error| error.code.to_string())
                .collect()
        });
        Self {
            schema_version: 1,
            outcome: RecordedSpeakerIdentificationOutcome::InputRejected {
                input,
                failure_kind,
                diagnostic_codes,
            },
        }
    }
}

/// Which CHAT input failed before reference-mode matching.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RecordedSpeakerIdentificationInput {
    /// Transcript whose anonymous speakers would be identified.
    Donor,
    /// Transcript providing the known anchor speaker.
    Reference,
}

/// Typed pipeline failure category retained by a rejected input attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RecordedInputFailureKind {
    /// The input has no single admitted participant declaration.
    ParticipantDeclaration,
    /// The tool failed without establishing input validity.
    InternalFailure,
    /// An I/O operation inside the typed pipeline failed.
    Io,
    /// The selected parser backend could not be created.
    ParserCreation,
    /// CHAT parsing emitted one or more diagnostics.
    Parse,
    /// The parsed CHAT model failed validation.
    Validation,
    /// Missing or recovered parser provenance prevented complete validation.
    /// This is not a determination that the CHAT model is invalid.
    IncompleteValidation,
    /// An internal JSON serialization boundary failed.
    JsonSerialization,
    /// A rewrite-safety check found content that would be lost.
    DroppedContent,
    /// The parser kept a line it could not read without reporting an error.
    UnreportedRecovery,
}

/// Closed set of reference-mode attempt outcomes.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum RecordedSpeakerIdentificationOutcome {
    /// The match met its threshold.
    Accepted {
        /// Threshold applied to this observation.
        threshold: f64,
        /// Complete lexical evidence.
        match_report: RecordedDonorMatchReport,
    },
    /// The match was observed but fell below its threshold.
    LowConfidence {
        /// Threshold applied to this observation.
        threshold: f64,
        /// Complete lexical evidence.
        match_report: RecordedDonorMatchReport,
    },
    /// The requested anchor had no reference utterances.
    ReferenceMissingAnchor {
        /// Requested reference speaker code.
        anchor: String,
    },
    /// The donor had fewer than two speaker tracks.
    DonorTooFewSpeakers {
        /// Donor speaker codes encountered in document order.
        speakers: Vec<String>,
    },
    /// A donor or reference CHAT input did not pass parsing and validation.
    InputRejected {
        /// Which input was rejected.
        input: RecordedSpeakerIdentificationInput,
        /// Stable pipeline failure category.
        failure_kind: RecordedInputFailureKind,
        /// Machine-readable TalkBank diagnostic codes, when available.
        diagnostic_codes: Vec<String>,
    },
}

/// Serialization-safe form of the confidence-margin typestate.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RecordedConfidenceMargin {
    /// Both leading speakers had zero lexical overlap.
    NoInformation,
    /// Both leading speakers had positive scores.
    Finite {
        /// Winner score divided by runner-up score.
        ratio: f64,
    },
    /// The winner had positive overlap and the runner-up had none.
    Unbounded,
}

impl From<ConfidenceMargin> for RecordedConfidenceMargin {
    fn from(value: ConfidenceMargin) -> Self {
        match value {
            ConfidenceMargin::NoInformation => Self::NoInformation,
            ConfidenceMargin::Finite(ratio) => Self::Finite {
                ratio: ratio.value(),
            },
            ConfidenceMargin::Unbounded => Self::Unbounded,
        }
    }
}

/// Serialization-ready lexical support for one donor speaker.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct RecordedLexicalMatchEvidence {
    /// Qualifying tokens in the reference anchor bag.
    pub reference_tokens: u64,
    /// Qualifying tokens in this donor speaker's bag.
    pub donor_tokens: u64,
    /// Multiset intersection size.
    pub shared_tokens: u64,
    /// Multiset union size.
    pub union_tokens: u64,
    /// Jaccard score derived from `shared_tokens / union_tokens`.
    pub score: f64,
}

impl From<LexicalMatchEvidence> for RecordedLexicalMatchEvidence {
    fn from(value: LexicalMatchEvidence) -> Self {
        Self {
            reference_tokens: value.reference_tokens(),
            donor_tokens: value.donor_tokens(),
            shared_tokens: value.shared_tokens(),
            union_tokens: value.union_tokens(),
            score: value.score().value(),
        }
    }
}

/// Token multiplicities and their completed total are updated through one edge.
#[derive(Default)]
struct TokenBag {
    counts: HashMap<SpeakerToken, u64>,
    total: u64,
}

impl TokenBag {
    fn record(&mut self, token: SpeakerToken) {
        *self.counts.entry(token).or_insert(0) += 1;
        self.total += 1;
    }

    /// A bag from authored spellings, each admitted through the token
    /// policy as an outside word would be.
    #[cfg(test)]
    fn from_counts(counts: &[(&str, u64)]) -> Self {
        let counts: HashMap<SpeakerToken, u64> = counts
            .iter()
            .map(|(spelling, count)| {
                let token =
                    SpeakerToken::spelled(spelling).expect("authored token passes the policy");
                (token, *count)
            })
            .collect();
        let total = counts.values().copied().sum();
        Self { counts, total }
    }
}

/// The multiset counts from which one donor speaker's Jaccard score is
/// derived.
///
/// Construction is private to the bag-comparison boundary. Consumers can
/// inspect support and derive the score, but cannot pair an arbitrary score
/// with unrelated counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LexicalMatchEvidence {
    reference_tokens: u64,
    donor_tokens: u64,
    shared_tokens: u64,
}

impl LexicalMatchEvidence {
    fn from_bags(a: &TokenBag, b: &TokenBag) -> Self {
        let (smaller, other) = if a.counts.len() <= b.counts.len() {
            (&a.counts, &b.counts)
        } else {
            (&b.counts, &a.counts)
        };
        let shared_tokens = smaller
            .iter()
            .filter_map(|(token, count)| {
                other
                    .get(token)
                    .map(|other_count| (*count).min(*other_count))
            })
            .sum();
        Self {
            reference_tokens: a.total,
            donor_tokens: b.total,
            shared_tokens,
        }
    }

    /// Number of qualifying reference-anchor tokens, including repetitions.
    pub fn reference_tokens(self) -> u64 {
        self.reference_tokens
    }

    /// Number of qualifying tokens attributed to this donor speaker.
    pub fn donor_tokens(self) -> u64 {
        self.donor_tokens
    }

    /// Multiset intersection size.
    pub fn shared_tokens(self) -> u64 {
        self.shared_tokens
    }

    /// Multiset union size, derived from the three retained observations.
    pub fn union_tokens(self) -> u64 {
        self.reference_tokens + self.donor_tokens - self.shared_tokens
    }

    /// Multiset-Jaccard score derived from the retained counts.
    pub fn score(self) -> JaccardScore {
        JaccardScore::from_ratio(self.shared_tokens, self.union_tokens())
    }
}

/// Multiset Jaccard similarity over two token-count maps:
/// |A ∩ B| / |A ∪ B| where ∩ and ∪ use per-token min and max counts.
///
/// The returned evidence derives a `0.0` score when both bags are empty or
/// when their vocabularies are disjoint. Retaining both bag sizes keeps those
/// two semantically different states distinguishable to evidence consumers.
fn jaccard(a: &TokenBag, b: &TokenBag) -> LexicalMatchEvidence {
    LexicalMatchEvidence::from_bags(a, b)
}

/// Build the content-token bag for `speaker` across `chat`. Uses
/// `walk_words` to traverse each utterance's AST and collect Word
/// leaves' cleaned text. A replaced word contributes its spoken original,
/// never the annotation's replacement targets. Separators carry no lexical
/// content. Each word passes through [`SpeakerToken::admit`]. This lexical
/// policy is not an empirical identity guarantee.
///
/// A present reference speaker can have no eligible tokens. Absence and an
/// empty observed bag have distinct meanings at this admission edge.
fn speaker_bag(chat: &ChatFile, speaker: &SpeakerCode) -> Option<TokenBag> {
    let mut utterances = chat
        .utterances()
        .filter(|utterance| &utterance.main.speaker == speaker);
    let first = utterances.next()?;
    let mut bag = TokenBag::default();
    for utterance in std::iter::once(first).chain(utterances) {
        extend_bag(&mut bag, utterance);
    }
    Some(bag)
}

fn extend_bag(bag: &mut TokenBag, utterance: &talkbank_model::Utterance) {
    walk_words(&utterance.main.content.content, None, &mut |item| {
        let word = match item {
            WordItem::Word(word) => word,
            WordItem::ReplacedWord(replaced) => &replaced.word,
            WordItem::Separator(_) => return,
        };
        if let Some(token) = SpeakerToken::admit(word) {
            bag.record(token);
        }
    });
}

struct ObservedBag {
    first_utterance: usize,
    tokens: TokenBag,
}

/// A score keeps the speaker and its source-order tie key with the counted
/// evidence throughout sorting. Comparators require no map/index lookups.
struct ScoredSpeaker {
    code: SpeakerCode,
    first_utterance: usize,
    evidence: LexicalMatchEvidence,
}

/// Only a ranking with two actual speakers can construct a report. The
/// winner and runner-up are owned payloads, eliminating indexed assumptions.
struct RankedDonors {
    winner: ScoredSpeaker,
    runner_up: ScoredSpeaker,
    remaining: std::vec::IntoIter<ScoredSpeaker>,
}

impl RankedDonors {
    fn observe(donor: &ChatFile, reference: &TokenBag) -> Result<Self, SpeakerIdError> {
        let mut bags: HashMap<&SpeakerCode, ObservedBag> = HashMap::new();
        for (first_utterance, utterance) in donor.utterances().enumerate() {
            let bag = bags
                .entry(&utterance.main.speaker)
                .or_insert_with(|| ObservedBag {
                    first_utterance,
                    tokens: TokenBag::default(),
                });
            extend_bag(&mut bag.tokens, utterance);
        }
        Self::rank(
            bags.into_iter()
                .map(|(code, bag)| ScoredSpeaker {
                    code: code.clone(),
                    first_utterance: bag.first_utterance,
                    evidence: jaccard(reference, &bag.tokens),
                })
                .collect(),
        )
    }

    fn rank(mut speakers: Vec<ScoredSpeaker>) -> Result<Self, SpeakerIdError> {
        speakers.sort_by(|a, b| {
            b.evidence
                .score()
                .value()
                .total_cmp(&a.evidence.score().value())
                .then_with(|| a.first_utterance.cmp(&b.first_utterance))
        });
        let mut remaining = speakers.into_iter();
        let winner = remaining
            .next()
            .ok_or_else(|| SpeakerIdError::DonorTooFewSpeakers {
                speakers: Vec::new(),
            })?;
        let runner_up = remaining
            .next()
            .ok_or_else(|| SpeakerIdError::DonorTooFewSpeakers {
                speakers: vec![winner.code.clone()],
            })?;
        Ok(Self {
            winner,
            runner_up,
            remaining,
        })
    }

    fn into_report(self) -> DonorMatchReport {
        let margin = ConfidenceMargin::from_scores(
            self.winner.evidence.score(),
            self.runner_up.evidence.score(),
        );
        let winner = self.winner.code.clone();
        let evidence = [self.winner, self.runner_up]
            .into_iter()
            .chain(self.remaining)
            .map(|speaker| (speaker.code, speaker.evidence))
            .collect();
        DonorMatchReport {
            winner,
            evidence,
            margin,
        }
    }
}

/// The fewest characters a token may have. Hand-set, inherited from the
/// Python prototype and never measured: it drops one-letter English words
/// (`a`, `I`) and, equally, one-character words in any script (`这`).
const MIN_TOKEN_CHARS: usize = 2;

/// One word's contribution to a speaker's bag: its [`LexicalKey`] (the
/// model's one answer to "same word?": Unicode case folding, NFC, no key for
/// `xxx`, `yyy` or `www`), admitted only when every character is a letter or
/// a combining mark, at least one is a letter, and there are at least
/// [`MIN_TOKEN_CHARS`] of them. Any script qualifies; digits, apostrophes and
/// other punctuation do not.
///
/// Made only by [`SpeakerToken::admit`], so a bag never holds text that
/// skipped the policy. Until 2026-12-09 the policy read the raw cleaned text
/// and admitted ASCII letters only, which silently emptied the bags of every
/// accented or non-Latin transcript and counted `xxx` as a word.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct SpeakerToken(LexicalKey);

impl SpeakerToken {
    /// The token for `word`, or none when the word has no key or its key
    /// fails the policy.
    fn admit(word: &Word) -> Option<Self> {
        word.lexical_key().ok().and_then(Self::from_key)
    }

    /// Apply the character and length policy to a key.
    fn from_key(key: LexicalKey) -> Option<Self> {
        let mut length = 0;
        let mut has_letter = false;
        for character in key.as_str().chars() {
            length += 1;
            match CharacterClass::of(character) {
                CharacterClass::Letter => has_letter = true,
                CharacterClass::Mark => {}
                CharacterClass::Number | CharacterClass::Other => return None,
            }
        }
        (length >= MIN_TOKEN_CHARS && has_letter).then_some(Self(key))
    }

    /// An authored spelling admitted as a word from outside CHAT would be.
    #[cfg(test)]
    fn spelled(spelling: &str) -> Option<Self> {
        let text = talkbank_model::model::NonEmptyStr::new(spelling).ok()?;
        LexicalKey::from_external_token(text)
            .ok()
            .and_then(Self::from_key)
    }
}

/// Reference-mode identification: pick the donor speaker whose token
/// bag best matches the reference anchor's bag, refusing when the
/// winner→runner-up margin is below `threshold`.
///
/// On success returns a [`ConfidenceMatch<AcceptedConfidence>`] carrying its admitted threshold, winner,
/// per-speaker lexical support, derived scores, and the margin (always ≥
/// `threshold` on the success path). On `margin < threshold` returns
/// [`SpeakerIdError::LowConfidence`] with the same evidence and computed
/// margin so the operator can adjudicate.
///
/// Callers using the empirically-picked default should pass
/// [`DEFAULT_CONFIDENCE_THRESHOLD`]; the CLI layer surfaces this as
/// `--confidence-threshold` so operators can override per-corpus.
pub fn identify_mapping(
    reference: &ChatFile,
    anchor: &SpeakerCode,
    donor: &ChatFile,
    threshold: ConfidenceThreshold,
) -> Result<ConfidenceMatch<AcceptedConfidence>, SpeakerIdError> {
    let reference =
        speaker_bag(reference, anchor).ok_or_else(|| SpeakerIdError::ReferenceMissingAnchor {
            anchor: anchor.clone(),
        })?;
    RankedDonors::observe(donor, &reference)?
        .into_report()
        .assess(threshold)
}

#[cfg(test)]
mod tests {

    use super::jaccard;

    // Test state speaker-id-identify-state: in-memory authored token bags, counted evidence and
    // local JSON values. No external resources.

    /// Guards: the token policy admits words of any script through the model's lexical key, and
    ///   rejects digits, apostrophes, untranscribed markers and one-character words
    /// Kind: policy
    /// Not a type: SpeakerToken already makes "passed the policy" a type; which characters are
    ///   letters or marks is Unicode data read at run time, so each class is checked on an
    ///   authored word.
    /// State: [speaker-id-identify-state]
    /// Concurrency: none
    #[test]
    fn tokens_follow_unicode_letters_in_any_script() {
        let admitted = [
            ("Niño", "niño"),
            // NFD spelling (n + combining tilde) composes to the same token.
            ("nin\u{303}o", "niño"),
            ("Straße", "strasse"),
            ("ΠΑΙΔΙ", "παιδι"),
            ("动物", "动物"),
            ("ничего", "ничего"),
            ("frog", "frog"),
        ];
        for (raw, token) in admitted {
            let admitted = super::SpeakerToken::spelled(raw);
            assert_eq!(
                admitted.as_ref().map(|t| t.0.as_str()),
                Some(token),
                "{raw}"
            );
        }
        for rejected in ["a", "这", "don't", "2nd", "4", "xxx", "\u{303}\u{303}", ""] {
            assert_eq!(super::SpeakerToken::spelled(rejected), None, "{rejected}");
        }
    }

    ///
    /// Guards: Multiset overlap retains exact counted support in both size directions
    /// Kind: policy
    /// Not a type: RankedDonors admits an actual winner/runner-up pair and LexicalMatchEvidence
    ///   privately retains the counts deriving each score. ConfidenceMatch uses phantom acceptance
    ///   states with the actual report and compared threshold as payload. Shared read methods
    ///   preserve that evidence while state-specific record builders require the correct admission.
    ///   The authored frog jumped pond grass bags require totals three, shared one, union five and
    ///   score one fifth in both directions. Iterating the smaller map removes the union HashSet
    ///   allocation while this exact arithmetic oracle remains semantic evidence.
    /// State: [speaker-id-identify-state]
    /// Concurrency: none
    #[test]
    fn lexical_match_retains_the_counts_that_produce_its_score() {
        let reference = super::TokenBag::from_counts(&[("frog", 2), ("jumped", 1)]);
        let donor = super::TokenBag::from_counts(&[("frog", 1), ("pond", 1), ("grass", 1)]);

        for (left, right) in [(&reference, &donor), (&donor, &reference)] {
            let evidence = jaccard(left, right);

            assert_eq!(evidence.reference_tokens(), 3);
            assert_eq!(evidence.donor_tokens(), 3);
            assert_eq!(evidence.shared_tokens(), 1);
            assert_eq!(evidence.union_tokens(), 5);
            assert_eq!(evidence.score().value(), 0.2);
        }
    }

    ///
    /// Guards: Recorded ranking retains support and explicit unbounded margin
    /// Kind: wire
    /// Not a type: RankedDonors admits an actual winner/runner-up pair and LexicalMatchEvidence
    ///   privately retains the counts deriving each score. ConfidenceMatch uses phantom acceptance
    ///   states with the actual report and compared threshold as payload. Shared read methods
    ///   preserve that evidence while state-specific record builders require the correct admission.
    ///   The actual JSON representation of a privately ranked frog-versus-pond report must retain
    ///   PAR0, one shared token, zero runner-up support and the explicit unbounded margin tag.
    /// State: [speaker-id-identify-state]
    /// Concurrency: none
    #[test]
    fn recorded_report_preserves_support_and_margin_state() {
        let reference = super::TokenBag::from_counts(&[("frog", 2)]);
        let winner_bag = super::TokenBag::from_counts(&[("frog", 1)]);
        let runner_up_bag = super::TokenBag::from_counts(&[("pond", 1)]);
        let winner = talkbank_model::SpeakerCode::new("PAR0");
        let runner_up = talkbank_model::SpeakerCode::new("PAR1");
        let winner_evidence = jaccard(&reference, &winner_bag);
        let runner_up_evidence = jaccard(&reference, &runner_up_bag);
        let report = super::RankedDonors::rank(vec![
            super::ScoredSpeaker {
                code: winner,
                first_utterance: 0,
                evidence: winner_evidence,
            },
            super::ScoredSpeaker {
                code: runner_up,
                first_utterance: 1,
                evidence: runner_up_evidence,
            },
        ])
        .expect("two ranked source observations")
        .into_report();
        let recorded = report.record();

        assert_eq!(recorded.schema_version, 1);
        assert_eq!(recorded.winner, "PAR0");
        assert_eq!(recorded.margin, super::RecordedConfidenceMargin::Unbounded);
        assert_eq!(recorded.speakers["PAR0"].shared_tokens, 1);
        assert_eq!(recorded.speakers["PAR1"].shared_tokens, 0);
    }

    ///
    /// Guards: Recorded refusals expose only their outcome-specific wire fields
    /// Kind: wire
    /// Not a type: RankedDonors admits an actual winner/runner-up pair and LexicalMatchEvidence
    ///   privately retains the counts deriving each score. ConfidenceMatch uses phantom acceptance
    ///   states with the actual report and compared threshold as payload. Shared read methods
    ///   preserve that evidence while state-specific record builders require the correct admission.
    ///   Missing-anchor, too-few-speakers and input-rejected records must serialize their exact
    ///   tags and fields and omit unrelated success payloads. Closed result variants cannot
    ///   establish these serializer bytes.
    /// State: [speaker-id-identify-state]
    /// Concurrency: none
    #[test]
    fn recorded_attempt_uses_outcome_specific_shapes() {
        let missing = super::RecordedSpeakerIdentificationAttempt::reference_missing_anchor(
            &talkbank_model::SpeakerCode::new("CHI"),
        );
        let too_few = super::RecordedSpeakerIdentificationAttempt::donor_too_few_speakers(&[
            talkbank_model::SpeakerCode::new("PAR0"),
        ]);

        let missing_json =
            serde_json::to_value(missing).expect("missing-anchor attempt serializes");
        let too_few_json = serde_json::to_value(too_few).expect("too-few attempt serializes");

        assert_eq!(missing_json["outcome"], "reference_missing_anchor");
        assert_eq!(missing_json["anchor"], "CHI");
        assert!(missing_json.get("match_report").is_none());
        assert_eq!(too_few_json["outcome"], "donor_too_few_speakers");
        assert_eq!(too_few_json["speakers"][0], "PAR0");
        assert!(too_few_json.get("threshold").is_none());

        let rejected = super::RecordedSpeakerIdentificationAttempt::input_rejected(
            super::RecordedSpeakerIdentificationInput::Reference,
            &crate::PipelineError::ParserCreation("unavailable".to_owned()),
        );
        let rejected_json =
            serde_json::to_value(rejected).expect("input-rejected attempt serializes");
        assert_eq!(rejected_json["outcome"], "input_rejected");
        assert_eq!(rejected_json["input"], "reference");
        assert_eq!(rejected_json["failure_kind"], "parser_creation");
        assert_eq!(rejected_json["diagnostic_codes"], serde_json::json!([]));
    }
}

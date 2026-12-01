//! Temporal validation for media bullets
//!
//! Implements the speaker-scoped timing constraints:
//! - E701: Per-speaker start-time monotonicity. The retained CHECK Error 83
//!   specimen corresponds to the separate document-order E362 check.
//! - E704 (Error 133): Per-speaker overlap with 500ms tolerance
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
use crate::model::file::SelectedMediaBullet;
use crate::model::{Bullet, ChatFile, SpeakerCode, Utterance, UtteranceContent, Word};
use crate::{DiagnosticLocation, ErrorContext, ErrorSink, ParseError, Span};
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

/// Observe the document in one pass, reporting terminal start inversions
/// immediately and retaining the speaker findings for their reporting phase.
pub(crate) fn observe_temporal_constraints<'file>(
    file: &'file ChatFile,
    errors: &impl ErrorSink,
    mut observe_turn: impl FnMut(&'file Utterance),
) -> SpeakerTimingFindings<'file> {
    let mut timelines = Timelines::default();
    for (index, utterance) in file.utterances().enumerate() {
        observe_turn(utterance);
        if let Some(timed) = TimedTurn::observe(index, utterance) {
            timelines.advance(timed, errors);
        }
    }
    timelines.findings
}

/// One utterance's speaker, document position and selected interval.
/// Admit these together while the original utterance is available.
struct TimedTurn<'file> {
    speaker: &'file SpeakerCode,
    utterance_number: usize,
    selected: SelectedMediaBullet<'file>,
}

impl<'file> TimedTurn<'file> {
    fn observe(index: usize, utterance: &'file Utterance) -> Option<Self> {
        Some(Self {
            speaker: &utterance.main.speaker,
            utterance_number: index + 1,
            selected: utterance.selected_media_bullet()?,
        })
    }
}

/// One selected utterance bullet. Its number includes intervening untimed
/// utterances, and is used in diagnostics.
#[derive(Clone, Copy)]
struct BulletOccurrence<'file> {
    utterance_number: usize,
    bullet: &'file Bullet,
}

/// Each selected interval advances its applicable sequences before the
/// comparisons. The retained speaker pair is independent of document order.
#[derive(Default)]
struct Timelines<'file> {
    previous_terminal: Option<&'file Bullet>,
    by_speaker: HashMap<&'file SpeakerCode, BulletOccurrence<'file>>,
    findings: SpeakerTimingFindings<'file>,
}

/// Measured violations from the same document, ready for ordered reporting.
#[derive(Default)]
pub(crate) struct SpeakerTimingFindings<'file> {
    backward: Vec<BackwardStart<'file>>,
    overlaps: Vec<TimingOverlap<'file>>,
}

impl<'file> Timelines<'file> {
    fn advance(&mut self, timed: TimedTurn<'file>, errors: &impl ErrorSink) {
        let TimedTurn {
            speaker,
            utterance_number,
            selected,
        } = timed;
        let (bullet, previous_terminal) = match selected {
            SelectedMediaBullet::Terminal(bullet) => {
                (bullet, self.previous_terminal.replace(bullet))
            }
            SelectedMediaBullet::Internal(bullet) => (bullet, None),
        };
        let current = BulletOccurrence {
            utterance_number,
            bullet,
        };
        let previous_speaker = self.by_speaker.insert(speaker, current);

        if let Some(previous) = previous_terminal {
            super::bullet::check_document_order(previous, bullet, errors);
        }
        if let Some(previous) = previous_speaker {
            let comparison = SpeakerComparison {
                speaker,
                previous,
                current,
            };
            if let Some(backward) = comparison.backward_start() {
                self.findings.backward.push(backward);
            }
            if let Some(overlap) = comparison.excess_overlap() {
                self.findings.overlaps.push(overlap);
            }
        }
    }
}

impl SpeakerTimingFindings<'_> {
    /// Report backward starts before overlaps, preserving the order in each group.
    pub(crate) fn report(self, errors: &impl ErrorSink) {
        for backward in self.backward {
            errors.report(backward.into_diagnostic());
        }
        for overlap in self.overlaps {
            errors.report(overlap.into_diagnostic());
        }
    }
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

/// Inserting the current selection returned the prior one for this speaker.
#[derive(Clone, Copy)]
struct SpeakerComparison<'file> {
    speaker: &'file SpeakerCode,
    previous: BulletOccurrence<'file>,
    current: BulletOccurrence<'file>,
}

impl<'file> SpeakerComparison<'file> {
    const fn backward_start(self) -> Option<BackwardStart<'file>> {
        if self.current.bullet.timing.start_ms < self.previous.bullet.timing.start_ms {
            Some(BackwardStart(self))
        } else {
            None
        }
    }

    const fn excess_overlap(self) -> Option<TimingOverlap<'file>> {
        let milliseconds = self
            .previous
            .bullet
            .timing
            .end_ms
            .saturating_sub(self.current.bullet.timing.start_ms);
        if milliseconds > SPEAKER_OVERLAP_TOLERANCE_MS {
            Some(TimingOverlap {
                comparison: self,
                milliseconds,
            })
        } else {
            None
        }
    }
}

/// A selected speaker interval starts before that speaker's predecessor.
struct BackwardStart<'file>(SpeakerComparison<'file>);

impl BackwardStart<'_> {
    fn into_diagnostic(self) -> ParseError {
        let SpeakerComparison {
            speaker,
            previous,
            current,
        } = self.0;
        let speaker = speaker.as_ref();
        let previous_number = previous.utterance_number;
        let current_number = current.utterance_number;
        let previous_start = previous.bullet.timing.start_ms;
        let current_start = current.bullet.timing.start_ms;
        ParseError::new(
            E701,
            DiagnosticLocation::from(current.bullet.location),
            bullet_context(current.bullet),
            format!(
                "Same-speaker start time not monotonic: speaker '{speaker}' utterance {current_number} \
                 starts at {current_start}ms but their utterance {previous_number} started at {previous_start}ms",
            ),
        )
        .with_suggestion(format!(
            "Adjust bullet to start at or after {previous_start}ms"
        ))
    }
}

/// The measured overlap exceeded the tolerance. This proves that the
/// previous end can be reduced by that tolerance when forming a suggestion.
struct TimingOverlap<'file> {
    comparison: SpeakerComparison<'file>,
    milliseconds: u64,
}

impl TimingOverlap<'_> {
    fn into_diagnostic(self) -> ParseError {
        let SpeakerComparison {
            speaker,
            previous,
            current,
        } = self.comparison;
        let speaker = speaker.as_ref();
        let previous_number = previous.utterance_number;
        let current_number = current.utterance_number;
        let previous_end = previous.bullet.timing.end_ms;
        let current_start = current.bullet.timing.start_ms;
        let overlap = self.milliseconds;
        ParseError::new(
            E704,
            DiagnosticLocation::from(current.bullet.location),
            bullet_context(current.bullet),
            format!(
                "Speaker '{speaker}' overlaps with self: utterance {previous_number} ends at {previous_end}ms \
                 but utterance {current_number} starts at {current_start}ms ({overlap}ms overlap exceeds {SPEAKER_OVERLAP_TOLERANCE_MS}ms tolerance)",
            ),
        )
        .with_suggestion(format!(
            "Adjust bullet to start at or after {}ms (tolerating {}ms overlap)",
            previous_end - SPEAKER_OVERLAP_TOLERANCE_MS,
            SPEAKER_OVERLAP_TOLERANCE_MS
        ))
    }
}

fn bullet_context(bullet: &Bullet) -> ErrorContext {
    let text = format!("{}_{}", bullet.timing.start_ms, bullet.timing.end_ms);
    let span = Span::new(0, text.len());
    ErrorContext::new(text.clone(), span, text)
}

#[cfg(test)]
mod tests {
    use super::has_transcribed_content;
    use crate::model::{
        BracketedContent, BracketedItem, Group, Retrace, RetraceKind, UtteranceContent, Word,
        WordCategory,
    };

    // Canonical timing integration contracts live in talkbank-parser-tests.

    /// Guards: Filler-category words count as lexical transcription for timing.
    /// Kind: policy
    /// Not a type: Closed content variants preserve lexical category and nested ownership during
    ///   classification. Timing policy deliberately includes the typed `you_know` filler category.
    /// State: none
    /// Concurrency: none
    #[test]
    fn fillers_count_as_transcribed_content() -> Result<(), crate::model::AdjacentRunLeaves> {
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
        )))];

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
            content: BracketedContent::new(vec![BracketedItem::Word(Box::new(Word::new(
                crate::Location::Unlocated,
                crate::WordText::from(crate::word_text!("dog")),
            )))]),
            kind: RetraceKind::Retracing,
            is_group: true,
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
            content: BracketedContent::new(vec![BracketedItem::Word(Box::new(Word::new(
                crate::Location::Unlocated,
                crate::WordText::from(crate::word_text!("dog")),
            )))]),
            location: crate::Location::Unlocated,
            trailing_space: None,
        };
        let outer = Group {
            // A nested group carrying no annotations, which is what this test
            // means and could not say until `BracketedItem::Group` existed: it
            // used to build an ANNOTATED group with an empty list.
            content: BracketedContent::new(vec![BracketedItem::Group(inner)]),
            location: crate::Location::Unlocated,
            trailing_space: None,
        };
        let content = vec![UtteranceContent::Group(outer)];

        assert!(has_transcribed_content(&content));
    }
}

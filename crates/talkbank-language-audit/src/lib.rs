#![deny(missing_docs)]
// Test code is exempt from the workspace's deny-level panic lints (assertions
// and fixture unwraps are the testing idiom), as in talkbank-transform.
#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::unreachable,
        clippy::todo,
        clippy::unimplemented
    )
)]
//! The language audit: are a transcript's language labels what its words
//! are?
//!
//! Every word of a CHAT transcript has a resolved language: its own `@s`
//! mark, an enclosing `<...> [@s:code]` span, a `[- code]` precode, or, with
//! no mark at all, the primary (first) language of `@Languages`. When the
//! `@Languages` order is reversed, every unmarked line carries the wrong
//! label, and every tool downstream (`%mor` above all) analyzes it as the
//! wrong language. This crate compares the labels with what a language
//! detector says the words are, and reports where they disagree. It reads;
//! it never edits.
//!
//! # Pipeline
//!
//! ```mermaid
//! flowchart LR
//!     F["ErrorFreeSourceChat"] -->|"TranscriptRuns::of"| R["runs: label + text"]
//!     R --> P["FilePlan: declared codes to detector languages"]
//!     P --> D1["check 1: default runs vote among declared languages"]
//!     P --> D2["check 2: default text, open detector"]
//!     P --> D3["check 3: marked runs against their marks"]
//!     D1 --> A["LanguageAudit"]
//!     D2 --> A
//!     D3 --> A
//! ```
//!
//! - `runs`: words come from the `%mor` extraction and their languages from
//!   the model's one resolution; consecutive words with the same language and
//!   the same reason for it form a run.
//! - `plan`: each declared code is mapped once to the detector language it
//!   is judged by (with the Sinitic and alias rules).
//! - `policy`: the three checks, with their thresholds as named constants.
//! - `orders`: on request, every choice of the first two `@Languages`
//!   codes judged by how many computed languages (unmarked runs, bare-`@s`
//!   words) the detector contradicts under it ([`assess_orders`]), with the
//!   order the words support.
//! - `shortcuts`: on request, every bare-`@s` word under the transcriber's
//!   order and the order its words support, with the detector's reading
//!   ([`read_shortcuts`]).
//! - `readings`: check 4, on request: a reading of each `[- code]`
//!   precoded utterance against its code ([`vet_precodes`], for the
//!   redundant-precode repair) and of each unmarked utterance against the
//!   primary language ([`vet_unmarked`], for the tagging repair).
//! - `detector`: the seam. The policy sees only [`LanguageDetector`] and
//!   [`DetectorFamily`]; [`LinguaDetectors`] is the real implementation.
//!
//! Every check ends in a finding or a typed abstention that says why it
//! could not judge. Nothing is dropped silently.

mod detectable;
mod detector;
mod findings;
mod lingua_adapter;
mod orders;
mod plan;
mod policy;
mod readings;
mod runs;
mod shortcuts;
mod sinitic;
mod text;

pub use detectable::{Coverage, Detectable, Kinship, coverage};
pub use detector::{
    Candidates, Confidence, DetectorFamily, LanguageDetector, NotAProbability, Scored, Scores,
};
pub use findings::{
    DefaultLanguageFinding, FileAbstention, LanguageAudit, NotAMismatch, ReadingAbstention,
    RunAbstention, RunExample, RunTally, TagFinding, TagMismatch, UndeclaredFinding, Unjudged,
    Verdict, Votes,
};
pub use lingua_adapter::LinguaDetectors;
pub use orders::{
    HeaderOrder, Judgement, Judgements, OrderAssessment, OrderProposal, OrderReading, OrderVetting,
    OrdersCompared, ResolvedWord, ShortcutJudgements, StandReason, Standing, WordResolution,
    WordUnderOrder,
};
pub use plan::{Detected, InseparableLanguages};
pub use policy::{
    MAX_EXAMPLES, MIN_JUDGED_DEFAULT_RUNS, MIN_OPEN_LETTERS, MIN_RUN_LETTERS, MISMATCH_SHARE,
    OPEN_TEXT_CAP, TAG_MISMATCH_CONFIDENCE, UNDECLARED_CONFIDENCE, VOTE_CONFIDENCE,
};
pub use readings::{
    LabelReading, PrecodeVerdict, PrecodeVetting, READING_CONFIDENCE, UnmarkedVerdict,
    UnmarkedVetting,
};
pub use runs::{
    DeclarationProblem, Declared, DetectionRun, OrderInputs, PrecodedUtterance, PrecodedUtterances,
    Provenance, RunLabel, RunsRefusal, ShortcutWord, TranscriptRuns, UnmarkedUtterance,
    UnmarkedUtterances,
};
pub use shortcuts::{
    ShortcutReadings, ShortcutVerdict, ShortcutVetting, ShortcutsRead, WordDetection,
};
pub use sinitic::CantoneseEvidence;
pub use text::{JudgeableText, LetterCount, LetterMinimum, RunText, TooShort};

use talkbank_transform::ErrorFreeSourceChat;
use talkbank_transform::language_vetting::SourceDigest;

/// Audit one transcript's language labels with `detectors`.
///
/// # Errors
/// [`RunsRefusal::Declaration`] when the transcript has no usable
/// `@Languages` declaration, so no word has a language to check;
/// [`RunsRefusal::Unlocated`] for a parse that left an utterance without a
/// position (a parser defect).
pub fn audit_transcript(
    file: &ErrorFreeSourceChat<'_>,
    detectors: &dyn DetectorFamily,
) -> Result<LanguageAudit, RunsRefusal> {
    Ok(policy::audit(runs::TranscriptRuns::of(file)?, detectors))
}

/// Read every `[- code]` precoded utterance of one transcript with
/// `detectors`, bound to the transcript's bytes by their digest.
///
/// # Errors
/// As [`audit_transcript`].
pub fn vet_precodes(
    file: &ErrorFreeSourceChat<'_>,
    detectors: &dyn DetectorFamily,
) -> Result<PrecodeVetting, RunsRefusal> {
    Ok(readings::vet_precodes(
        runs::PrecodedUtterances::of(file)?,
        SourceDigest::of(file.source()),
        detectors,
    ))
}

/// Read every unmarked utterance (no `[- code]` precode) of one transcript
/// against the primary language with `detectors`, bound to the transcript's
/// bytes by their digest.
///
/// # Errors
/// As [`audit_transcript`].
pub fn vet_unmarked(
    file: &ErrorFreeSourceChat<'_>,
    detectors: &dyn DetectorFamily,
) -> Result<UnmarkedVetting, RunsRefusal> {
    Ok(readings::vet_unmarked(
        runs::UnmarkedUtterances::of(file)?,
        SourceDigest::of(file.source()),
        detectors,
    ))
}

/// Compare every choice of the first two `@Languages` codes of one
/// transcript by how many of its computed languages (unmarked runs, bare-`@s`
/// words) `detectors` contradict, and propose the order its words support,
/// bound to the transcript's bytes by their digest.
///
/// # Errors
/// As [`audit_transcript`].
pub fn assess_orders(
    file: &ErrorFreeSourceChat<'_>,
    detectors: &dyn DetectorFamily,
) -> Result<OrderVetting, RunsRefusal> {
    Ok(orders::assess_orders(
        runs::OrderInputs::of(file)?,
        SourceDigest::of(file.source()),
        detectors,
    ))
}

/// Read every bare-`@s` word of one transcript under the transcriber's
/// `@Languages` order and under the order [`assess_orders`] proposes, with
/// what `detectors` read, bound to the transcript's bytes by their digest.
///
/// # Errors
/// As [`audit_transcript`].
pub fn read_shortcuts(
    file: &ErrorFreeSourceChat<'_>,
    detectors: &dyn DetectorFamily,
) -> Result<ShortcutVetting, RunsRefusal> {
    Ok(shortcuts::read_shortcuts(
        runs::OrderInputs::of(file)?,
        SourceDigest::of(file.source()),
        detectors,
    ))
}

#[cfg(test)]
mod tests;

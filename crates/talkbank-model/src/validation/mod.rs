//! Validation module for CHAT data model
//!
//! A verdict comes from a proof; a report only lists diagnostics:
//!
//! ```
//! use talkbank_model::{ChatFile, ErrorCollector, RuleSelection};
//! use talkbank_model::model::TranscriptName;
//! use talkbank_model::validation::ReportCoverage;
//! # fn inspect(mut chat_file: ChatFile) {
//!
//! // A report: every diagnostic of the complete check, no verdict.
//! let errors = ErrorCollector::new();
//! chat_file.report(ReportCoverage::complete(), &errors, TranscriptName::Anonymous);
//! // A verdict: construction admission, alignment, then validation.
//! let verdict = chat_file.validate_construction(
//!     RuleSelection::new(),
//!     &errors,
//!     TranscriptName::Anonymous,
//! );
//! # drop(verdict);
//! # }
//! ```
//!
//! ## Public API
//!
//! - **`ChatFile::report()`** - The one report on a raw model
//! - **`ErrorFreeChatFile::align()`**, then `validate` - The proof route for a parse
//! - **`ChatFile::validate_construction()`** - The proof route for a constructed model
//! - **`Validate` trait** - Implemented by model types below the file for uniform validation
//! - **`ValidationContext`** - File-level context passed down validation hierarchy
//!
//! ## Source Locations
//!
//! Parsers attach byte spans to model nodes where source provenance is known.
//! Lexical checks retain the original source and exact character offsets before
//! parsing. Programmatic and recovered nodes may lack locations; validation must
//! not fabricate positions for them. Diagnostic enrichment uses a source-bound
//! index to turn available spans into line and column coordinates.
//!
//! ## Design Principles
//!
//! - Validation is separate from parsing (parse, do not validate)
//! - Add new errors using TDD with focused tests
//! - Stream diagnostics via `ErrorSink` without early returns
//!
//! ## Validation Diagnostics Rules
//!
//! - Do not rely on fabricated values from parser recovery when validating semantics
//! - If source context is unknown, represent that explicitly instead of fake sentinel spans/content
//! - Keep validation errors structured and miette-friendly for consistent source-located rendering
//! - Alignment-related validation must honor parse-taint and skip mismatches for tainted domains
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Headers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

// Module declarations
#[cfg(feature = "async")]
pub mod async_runtime;
mod bullet;
mod chat_file;
mod config;
mod context;
#[doc(hidden)]
pub mod cross_utterance;
pub(crate) mod header;
mod inspection;
mod lexical;
#[doc(hidden)]
pub mod main_tier;
pub(crate) mod retrace;
mod shared;
mod speaker;
mod state;
pub(crate) mod temporal;
mod r#trait;
mod unparsed_tier;
pub(crate) mod utterance;
pub(crate) mod word;

// Re-export public API
pub use config::RuleSelection;
pub use context::{
    ConversationMode, MainTierParse, SharedValidationData, ValidationContext,
    ValidationContextBuilder, language_allows_numbers,
};
pub use header::participant::is_allowed_participant_role;
pub use inspection::ModelReview;
pub(crate) use lexical::report_written_control_characters;
pub use lexical::{ControlAdmittedText, ForbiddenControls, report_control_characters};
pub use shared::{
    AcceptedValidation, RejectedValidation, SharedValidChatFile, SharedValidationFailure,
    SharedValidationRecord,
};
pub use state::{
    AlignedChatFile, AlignedUtterance, AlignmentValidation, ClassifiedFailure, FailureOutcome,
    FailureVerdict, InvalidModel, JsonImportRefusal, PlannedChatRepair, RejectedChatFile,
    ReportCoverage, ValidChatFile, ValidationFailure,
};
pub use state::{
    DeferredMedia, DeferredTiming, DeferredTimingChatFile, DeferredTimingChatRef,
    DeferredTimingDocument, MediaTimingObligation, PendingTimingChatFile,
    TimingRegenerationAdmission, TimingRegenerationEdit, TimingRegenerationFailure,
};
pub use temporal::{
    EndCeiling, FindingKey, SPEAKER_OVERLAP_TOLERANCE_MS, SpeakerOverlap, SpeakerTimingFinding,
    StartFloor, TimedTurn, TimingRule, TimingRuleKind, has_transcribed_content,
    same_speaker_end_ceiling, same_speaker_overlap, same_speaker_start_floor, starts_before,
};
pub use r#trait::Validate;

// Re-export async helpers when feature is enabled
#[cfg(feature = "async")]
pub use crate::AsyncChannelErrorSink;
#[cfg(feature = "async")]
pub use async_runtime::{
    AsyncValidationError, ValidationInput, validate_async, validate_with_rules_async,
};
pub use word::language::LanguageResolution;
pub use word::{GoverningMark, GoverningMarkKind, LanguageResolutionOutcome};

pub(crate) use bullet::{check_bullet, check_word_interval};
pub use speaker::{
    InvalidMainTierSpeaker, MAX_MAIN_TIER_SPEAKER_LEN, MainTierSpeaker, ReservedSpeakerCharacter,
    SpeakerSpelling, SpeakerTooLongForAMainTier, UnspellableSpeaker, report_invalid_speaker,
};
pub(crate) use unparsed_tier::{check_commented_standard_tier, check_dependent_tier_content};

// Re-export tests if they exist
#[cfg(test)]
mod tests {
    use super::*;
    use crate::ErrorCollector;
    use crate::model::{Annotated, ContentAnnotation, Word};
    use crate::validation::Validate;

    /// An unrecognised annotation on a word is reported, EXACTLY ONCE.
    ///
    /// Drives a real `MainTier`, not a bare `Annotated<Word>`, because the
    /// rule moved there; see `main_tier::report_unknown_annotations`.
    ///
    /// The COUNT is the assertion, in both directions. A second emitter left
    /// standing shows up here as two, and that is not hypothetical: deleting
    /// the first one missed `ReplacedWordAnnotations`, which doubled E207 on
    /// a replaced word until an integration test counted it.
    /// Guards: Unknown annotations receive one finding naming the authored marker.
    /// Kind: boundary
    /// Not a type: Validation traverses raw model content while validated production phases retain
    ///   completed findings. Traversal ownership must prevent two emitters from reporting the same
    ///   unknown annotation.
    /// State: none
    /// Concurrency: none
    #[test]
    fn an_unknown_annotation_on_a_word_is_reported_exactly_once() {
        use crate::ErrorCode;
        use crate::model::{MainTier, Terminator, UtteranceContent};

        let word = Annotated::with_one(
            crate::Location::Unlocated,
            Word::new(
                crate::Location::Unlocated,
                crate::WordText::from(crate::word_text!("hello")),
            ),
            ContentAnnotation::Unknown(crate::model::ScopedUnknown {
                marker: ":::".into(),
                text: "stuff".into(),
            }),
        );
        // No terminator: the missing-terminator diagnostic is filtered out
        // below, and building one here would test the terminator model rather
        // than this rule.
        let main = MainTier::new(
            crate::MainTierLocations::UNLOCATED,
            "CHI",
            vec![UtteranceContent::AnnotatedWord(Box::new(word))],
            Option::<Terminator>::None,
        );

        let errors = ErrorCollector::new();
        let context = ValidationContext::builder()
            .with_participant_ids(std::iter::once(crate::model::SpeakerCode::new("CHI")).collect())
            .build();
        main.validate(&context, &errors);

        let reported: Vec<_> = errors
            .into_vec()
            .into_iter()
            .filter(|e| e.code == ErrorCode::UnknownAnnotation)
            .collect();
        assert_eq!(
            reported.len(),
            1,
            "exactly one E207, not zero (unreported) and not two (reported by \
             both the old impl and the new traversal); got {reported:?}"
        );
        assert!(
            reported[0].message.contains(":::"),
            "the message must name the marker as written. Got: {}",
            reported[0].message
        );
    }

    /// Verifies word validation no errors.
    /// Guards: A plain constructed lexical word produces no validation findings.
    /// Kind: policy
    /// Not a type: Validation traverses raw model content while validated production phases retain
    ///   completed findings. The current default language and word-structure policies must accept
    ///   the hello input.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_word_validation_no_errors() {
        // Build valid word programmatically
        // Note: Don't wrap in Annotated unless there are actual annotations,
        let word = Word::new(
            crate::Location::Unlocated,
            crate::WordText::from(crate::word_text!("hello")),
        );

        let errors = ErrorCollector::new();
        let context = ValidationContext::new();
        word.validate(&context, &errors);
        let error_vec = errors.into_vec();

        // Should have no errors
        assert_eq!(error_vec.len(), 0);
    }
}

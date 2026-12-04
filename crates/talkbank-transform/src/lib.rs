#![deny(missing_docs)]
// Test code is exempt from this crate's `deny`-level panic lints,
// see `docs/panic-audit/talkbank-transform.md`.
#![cfg_attr(docsrs, feature(doc_cfg, doc_auto_cfg))]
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
//! Focused transform building blocks for CHAT file processing.
//!
//! This crate exposes many leaf modules, but the crate root keeps a smaller
//! convenience surface for the most common pipeline entry points. Specialized
//! behavior continues to live in its owning module namespace (`json`,
//! `validation_runner`, and so on).
//!
//! # Start here
//!
//! - [`parse_and_validate`] is the one-shot entry point for parse + validation
//! - [`parse_and_validate_with_parser`] is the same pipeline when you already
//!   have a reusable [`talkbank_parser::TreeSitterParser`]
//! - [`normalize_chat`] is the common root helper for normalized CHAT output
//! - [`json`] owns the format-conversion APIs
//! - [`validation_runner`] owns caching and directory-scale validation
//!
//! If you need a specialized transform (redaction, transcript merge, speaker ID,
//! adjudication, and so on), go directly to that module rather than expecting
//! the crate root to re-export every leaf API.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#File_Format>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Headers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>
//!
//! ## Top-level entry points
//!
//! - Root re-exports such as [`parse_and_validate`] and [`normalize_chat`] are
//!   the common one-shot pipeline helpers.
//! - [`json`] owns the format-conversion surfaces.
//! - [`validation_runner`] owns caching and directory-scale validation
//!   workflows.
//!
//! # Design Principles
//!
//! - Streaming entry points require `ErrorSink` for diagnostics
//! - Cache paths are shared across tools for consistency
//!
//! # Examples
//!
//! ```no_run
//! use talkbank_transform::{parse_and_validate, PipelineError};
//! use talkbank_model::ParseValidateOptions;
//!
//! let content = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Child\n\
//!     @ID:\teng|corpus|CHI|||||Child|||\n*CHI:\thello .\n@End\n";
//! let options = ParseValidateOptions::default().with_validation();
//! let chat_file = parse_and_validate(content, options).unwrap();
//! assert_eq!(chat_file.utterances().count(), 1);
//! ```

// CHAT-format core: parse, serialize, validate, convert/normalize,
// dependent-tier handling, field extraction, redaction.
pub mod build_chat;
mod cst_source;
pub mod dependent_tiers;
pub mod diagnostics_wire;
pub mod extract;
pub mod file_replacement;
pub mod fix_s;
pub mod join_retrace;
pub mod json_lines;
pub mod language_order;
pub mod language_tagging;
pub mod language_vetting;
pub mod media_timing;
pub mod num_words;
pub mod overlap_indices;
pub mod parse;
pub mod primary_language;
pub mod pseudonymize;
pub mod redact;
pub mod rediarize;
pub mod redundant_precode;
pub mod report_destination;
pub mod retag_language;
pub mod source_edit;
mod speaker_headers;
mod speaker_token;
#[cfg(test)]
mod test_support;
pub use speaker_headers::SpeakerRewriteError;
pub mod splice;
pub mod utterance_split;
pub mod vetted_repair;
pub mod word_tagging;

// Transcript merge / adjudication surface (corpus-agnostic workflow).
pub mod adjudication;
mod decision_schema;
pub mod recorded_time;
pub mod sanity_scan;
pub mod speaker_id;
pub mod transcript_merge;

// Format bridges and serialization boundaries.
pub mod json;

// CHAT transcript path classification (feature-independent; the corpus walk
// and CLI walks need it even when the validation runner is compiled out).
pub mod paths;

// Corpus-scale orchestration namespaces. The validation runner (and its
// SQLite result cache, which pulls sqlx via talkbank-cache) is behind the
// default-on `validation-runner` feature so consumers that only want the
// transform surface can opt out with `default-features = false`.
#[cfg(feature = "validation-runner")]
pub mod validation_runner;

// The one bounded worker pool corpus-scale commands fan files out through.
// Rides the `validation-runner` feature with the crossbeam channel it uses.
#[cfg(feature = "validation-runner")]
pub mod worker_pool;

// How computed diagnostics are shown. Deliberately in THIS crate rather than
// in `talkbank-model`: `talkbank-transform` depends on `talkbank-cache`, so the
// cache crate cannot name a presentation policy, and folding a display
// preference into the validation cache key (the v0.6.0 regression) is a
// dependency cycle rather than a judgement call.
pub mod presentation;

// Internal crate-root wiring for the convenience APIs below.
mod pipeline;
mod rendering;

// Common convenience re-exports. Detailed APIs continue to live in their
// owning modules above.
pub use self::json::{
    JsonError, JsonLayout, JsonResult, SCHEMA_JSON, is_schema_validation_available,
    schema_load_error, to_json, validate_json_string,
};
pub use self::pipeline::{
    AdmittedSourceChat, DeferredTimingSourceChat, DroppedContent, ErrorFreeSourceChat,
    IndexedConstruct, IndexedFreecode, IndexedHeader, IndexedLine, IndexedRetrace,
    IndexedSourceChat, IndexedUtterance, InternalCause, JsonRefusal, ModelLineIdx,
    NormalizationSource, ParsedSourceChat, PipelineError, RetraceNesting, Rewrite, SourceChat,
    SourceIndexRefusal, SourceText, Standing, StreamedChatFile, TimedBullet, ValidatedParseError,
    chat_to_json, normalize_chat, parse_and_validate, parse_and_validate_named,
    parse_and_validate_streaming, parse_and_validate_streaming_for_path,
    parse_and_validate_streaming_named, parse_and_validate_streaming_with_parser,
    parse_and_validate_with_parser, parse_error_free_validated, parse_file_and_validate,
    parse_source_with_parser, parse_valid, parse_validated_with_parser,
};
pub use self::presentation::SuppressedCodes;
pub use self::rendering::{
    RenderedDiagnostic, render_error_with_miette, render_text_and_ansi_diagnostics,
    render_text_diagnostics,
};
#[cfg(feature = "validation-runner")]
pub use self::validation_runner::{
    AbortReason, CacheIdentityMismatch, CacheOutcome, CacheUse, CancelReason, Canceller,
    CompleteStats, ErrorLimit, FailedAttempt, FileCompleteEvent, FileDiagnostics, FileStatus,
    InvalidDiagnostics, ParserKind, PartialStats, RoundtripCheck, RoundtripOutcome,
    RoundtripVerdict, RunCache, RunEnding, ShownDiagnostics, ValidationCache, ValidationConfig,
    ValidationEvent, ValidationRun, ValidationStatsSnapshot, VerdictReader,
    validate_directory_streaming,
};
#[cfg(feature = "validation-runner")]
pub use talkbank_cache::{
    CACHE_DIR_ENV, CacheError, CacheIdentity, CacheLookup, CacheOnDisk, CachePool, CacheScope,
    CacheStats, ContentHash, DatabaseFile, InspectionCache, MaintenanceCache, NoDatabase,
    OlderSchema, ReadOnlyCache, ResolvedPath, ResolvedPrefix, RulesVersion, SpaceReclaimed,
    StorageStats, VacuumSkipped, VersionPruneOutcome, VersionPruneReport, cache_db_path,
    default_cache_dir,
};
/// Grammar-only fingerprint, retained for consumers inspecting grammar changes.
/// Validation caches use [`parser_behavior_fingerprint`] instead.
#[cfg(feature = "validation-runner")]
pub use talkbank_parser::GRAMMAR_FINGERPRINT;

/// One build generation covering the grammar and both parser implementations.
///
/// Backend selection belongs in the row namespace, not the generation: keeping
/// both fingerprints together avoids exhausting retention by alternating parsers.
/// Each source digest was computed inside its own packaged crate at build time.
#[cfg(feature = "validation-runner")]
pub fn parser_behavior_fingerprint() -> &'static str {
    static FINGERPRINT: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
        format!(
            "grammar.{}-tree-sitter.{}-re2c.{}",
            talkbank_parser::GRAMMAR_FINGERPRINT,
            talkbank_parser::SOURCE_FINGERPRINT,
            talkbank_parser_re2c::SOURCE_FINGERPRINT
        )
    });
    FINGERPRINT.as_str()
}

/// Compiles this crate's README so its examples cannot rot.
///
/// `#[cfg(doctest)]`, so the README is not duplicated into the rendered crate
/// docs; it exists only to make `cargo test --doc` typecheck every ```rust
/// block in it. Until 2026-08-27 no crate here did this, and every README
/// example in the workspace was unchecked prose. One was already wrong:
/// this crate's own README imported `ParseValidateOptions` from here, and
/// it lives in `talkbank_model`, which this crate does not re-export it from.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;

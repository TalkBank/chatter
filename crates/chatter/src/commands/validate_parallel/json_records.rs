//! The `chatter validate --format json` wire records: one typed model,
//! serialized once where a record is written.
//!
//! A file's own outcome, [`FileRecord`], is the library's diagnostics wire
//! (`talkbank_transform::diagnostics_wire`), shared with `convert to-json`;
//! this module adds the stream envelope and the run-level records.
//!
//! Every record is a [`JsonRecord`], tagged by `type`; a record with
//! variants carries its own second tag (`status`, `reason`, `action`,
//! `notice`). The model is what the diagnostic contract documents, so a
//! field cannot be added, renamed or spelled differently in one place and
//! not another, and no value on the wire is a `Debug` rendering.

use std::borrow::Cow;
use std::path::Path;

use serde::Serialize;
pub(crate) use talkbank_transform::diagnostics_wire::{FileRecord, WireDiagnostic, WireFinding};

/// One JSONL record.
#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum JsonRecord<'a> {
    /// A file's outcome (`status` says which).
    File(FileRecord<'a>),
    /// The run's totals, last.
    Summary(SummaryRecord<'a>),
    /// The run stopped with files left (`reason` says why); before the
    /// summary.
    Stop(StopRecord),
    /// The run lost files nobody asked to skip; before the summary.
    Incomplete {
        /// Files never accounted for.
        lost_files: usize,
        /// Files discovered.
        total_files: usize,
        /// What kind of loss it was.
        cause: WireLossCause,
        /// The cause as a sentence for a person.
        detail: String,
    },
    /// The run died before producing totals; replaces the summary.
    Aborted {
        /// Why, as a sentence for a person.
        reason: String,
    },
    /// What cache maintenance did (`action` says what).
    Cache(CacheRecord<'a>),
    /// A fact about the run, said before it starts (`notice` says which).
    Notice(NoticeRecord<'a>),
}

/// The summary record.
#[derive(Debug, Serialize)]
pub(crate) struct SummaryRecord<'a> {
    /// The run's label (its first argument).
    pub(super) directory: Cow<'a, str>,
    /// How the run ended.
    pub(super) outcome: SummaryOutcome,
    /// The counts, absent for a run that found nothing to validate.
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    pub(super) counts: Option<SummaryCounts>,
}

/// A summary's counts.
#[derive(Debug, Serialize)]
pub(crate) struct SummaryCounts {
    /// Files discovered.
    pub(super) total_files: usize,
    /// Files with no diagnostic.
    pub(super) valid: usize,
    /// Invalid or unreadable files.
    pub(super) invalid: usize,
    /// Files the tool failed on.
    pub(super) internal_failures: usize,
    /// Verdicts served from the cache.
    pub(super) cache_hits: usize,
    /// Cache consultations with no usable verdict.
    pub(super) cache_misses: usize,
    /// Hits over consultations, a percentage; `null` when nothing consulted
    /// the cache.
    pub(super) cache_hit_rate: Option<f64>,
    /// Cache reads or writes that failed.
    pub(super) cache_errors: usize,
    /// Roundtrip totals, present when `--roundtrip` was set.
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    pub(super) roundtrip: Option<RoundtripTotals>,
}

/// How a summarized run ended.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum SummaryOutcome {
    /// Every discovered file was accounted for.
    Complete,
    /// The input named no transcript; the summary has no counts.
    NothingFound,
    /// A stop record precedes the summary.
    Stopped,
    /// An incomplete record precedes the summary.
    Incomplete,
}

/// The summary's roundtrip totals.
#[derive(Debug, Serialize)]
pub(crate) struct RoundtripTotals {
    /// Files whose roundtrip passed.
    pub(super) roundtrip_passed: usize,
    /// Files whose roundtrip failed.
    pub(super) roundtrip_failed: usize,
}

/// A stop record, tagged by `reason`.
#[derive(Debug, Serialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub(crate) enum StopRecord {
    /// The errors found reached `--max-errors`.
    MaxErrors {
        /// The limit.
        limit: usize,
        /// Files never validated.
        unprocessed_files: usize,
    },
    /// The run was cancelled.
    Cancelled {
        /// Files never validated.
        unprocessed_files: usize,
    },
}

/// A cache record, tagged by `action`.
#[derive(Debug, Serialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub(crate) enum CacheRecord<'a> {
    /// Unreachable rows were reclaimed on open.
    Prune {
        /// Rows deleted.
        rows_deleted: u64,
        /// Distinct versions they belonged to.
        versions_deleted: usize,
    },
    /// `--force` cleared the run's rows.
    Clear {
        /// Rows cleared.
        entries_cleared: usize,
    },
    /// A cache operation failed; the run continued without the cache.
    Warning {
        /// Which operation.
        operation: crate::commands::validate::cache::CacheOperation,
        /// Why, as a sentence for a person.
        error: &'a str,
    },
}

/// An incomplete record's `cause`: the kind of a run's loss, from the
/// runner's `LossCause`.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum WireLossCause {
    /// Workers failed; `detail` lists each failure.
    WorkerFaults,
    /// No worker failed and no stop was asked for: a validator defect.
    Unexplained,
}

impl WireLossCause {
    /// The wire kind of `cause`.
    pub(super) fn of(cause: &talkbank_transform::validation_runner::LossCause) -> Self {
        use talkbank_transform::validation_runner::LossCause;
        match cause {
            LossCause::WorkerFaults(_) => Self::WorkerFaults,
            LossCause::Unexplained => Self::Unexplained,
        }
    }
}

/// A notice record, tagged by `notice`.
#[derive(Debug, Serialize)]
#[serde(tag = "notice", rename_all = "snake_case")]
pub(crate) enum NoticeRecord<'a> {
    /// These codes are suppressed.
    Suppressing {
        /// The codes, sorted.
        codes: Vec<&'static str>,
    },
    /// The Ctrl-C handler could not be installed.
    InterruptUnavailable {
        /// Why, as a sentence for a person.
        error: &'a str,
    },
}

/// The `note` of an invalid file's record: present when its errors are
/// structural only, so alignment checks may not have run. One wording for
/// every command that writes the record.
pub(crate) fn cascading_note(errors: &[talkbank_model::ParseError]) -> Option<&'static str> {
    match crate::output::should_show_cascading_hint(errors) {
        true => Some(
            "Some additional checks may not have run because of structural errors. \
             Fix the structural errors first, then re-validate.",
        ),
        false => None,
    }
}

/// The record of a transcript `convert to-json` refused: the same file
/// record `validate --format json` writes for it, every diagnostic of the
/// attempt included.
pub(crate) fn refusal_record<'a>(
    path: &'a Path,
    refusal: &'a talkbank_transform::JsonRefusal,
) -> JsonRecord<'a> {
    use talkbank_transform::JsonRefusal;
    let file = wire_path(path);
    JsonRecord::File(match refusal {
        JsonRefusal::Invalid(diagnostics) => FileRecord::Invalid {
            file,
            error_count: diagnostics
                .iter()
                .filter(|diagnostic| diagnostic.is_error())
                .count(),
            errors: WireDiagnostic::all(diagnostics),
            note: cascading_note(diagnostics),
        },
        JsonRefusal::InternalFailure { cause, diagnostics } => FileRecord::InternalFailure {
            file,
            error: cause.to_string(),
            errors: diagnostics.iter().map(WireFinding::of).collect(),
        },
    })
}

/// A path as the records carry it.
// Reason: the JSON records carry the host path as text for the reader, never as a key.
#[allow(clippy::disallowed_methods)]
pub(crate) fn wire_path(path: &Path) -> Cow<'_, str> {
    path.to_string_lossy()
}

impl JsonRecord<'_> {
    /// Write the record as one line to `out`, serialized straight into it
    /// (no intermediate string). The records have no non-string map key, so
    /// serialization cannot fail; a write can, and is returned.
    pub(crate) fn write_line(&self, out: &mut impl std::io::Write) -> std::io::Result<()> {
        serde_json::to_writer(&mut *out, self).map_err(std::io::Error::from)?;
        out.write_all(b"\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(record: &JsonRecord<'_>) -> serde_json::Value {
        serde_json::to_value(record).expect("records serialize")
    }

    /// The nested tags land in one flat object, as the contract shows.
    /// Guards: record tags and variant payloads flatten into the exact JSON object
    /// Kind: wire
    /// Not a type: Closed JsonRecord and variant-specific payloads prevent mixing file stop cache
    ///   notice and summary fields before serialization. Serde attribute behavior and external
    ///   field spelling remain wire semantics.
    /// State: none
    /// Concurrency: none
    #[test]
    fn records_flatten_their_tags_into_one_object() {
        assert_eq!(
            value(&JsonRecord::File(FileRecord::Valid {
                file: Cow::Borrowed("a.cha"),
                cache_hit: true,
                warnings: Vec::new(),
            })),
            serde_json::json!({"type": "file", "status": "valid", "file": "a.cha", "cache_hit": true})
        );
        assert_eq!(
            value(&JsonRecord::Stop(StopRecord::MaxErrors {
                limit: 5,
                unprocessed_files: 2,
            })),
            serde_json::json!({"type": "stop", "reason": "max_errors", "limit": 5, "unprocessed_files": 2})
        );
        assert_eq!(
            value(&JsonRecord::Cache(CacheRecord::Warning {
                operation: crate::commands::validate::cache::CacheOperation::Initialize,
                error: "locked",
            })),
            serde_json::json!({"type": "cache", "action": "warning", "operation": "initialize", "error": "locked"})
        );
        assert_eq!(
            value(&JsonRecord::Notice(NoticeRecord::Suppressing {
                codes: vec!["E736"]
            })),
            serde_json::json!({"type": "notice", "notice": "suppressing", "codes": ["E736"]})
        );
    }

    /// The roundtrip totals appear only when present, a hit rate with
    /// nothing consulted is `null`, and a run that found nothing has an
    /// outcome and no counts.
    /// Guards: summary JSON distinguishes absent counts and unrequested roundtrip totals
    /// Kind: wire
    /// Not a type: Closed JsonRecord and variant-specific payloads prevent mixing file stop cache
    ///   notice and summary fields before serialization. Omission versus null versus numeric totals
    ///   is deliberate current wire policy.
    /// State: none
    /// Concurrency: none
    #[test]
    fn the_summary_carries_counts_and_roundtrip_totals_only_when_present() {
        let summary = |roundtrip| {
            value(&JsonRecord::Summary(SummaryRecord {
                directory: Cow::Borrowed("corpus"),
                outcome: SummaryOutcome::Complete,
                counts: Some(SummaryCounts {
                    total_files: 1,
                    valid: 1,
                    invalid: 0,
                    internal_failures: 0,
                    cache_hits: 0,
                    cache_misses: 0,
                    cache_hit_rate: None,
                    cache_errors: 0,
                    roundtrip,
                }),
            }))
        };
        let plain = summary(None);
        assert_eq!(plain["type"], "summary");
        assert_eq!(plain["outcome"], "complete");
        assert_eq!(plain["cache_hit_rate"], serde_json::Value::Null);
        assert!(plain.get("roundtrip_passed").is_none());
        let checked = summary(Some(RoundtripTotals {
            roundtrip_passed: 1,
            roundtrip_failed: 0,
        }));
        assert_eq!(checked["roundtrip_passed"], 1);
        assert_eq!(checked["roundtrip_failed"], 0);
        assert_eq!(
            value(&JsonRecord::Summary(SummaryRecord {
                directory: Cow::Borrowed("empty"),
                outcome: SummaryOutcome::NothingFound,
                counts: None,
            })),
            serde_json::json!({"type": "summary", "directory": "empty", "outcome": "nothing_found"})
        );
    }
}

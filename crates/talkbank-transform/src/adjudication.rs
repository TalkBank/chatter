//! Adjudication core: drive operator decisions over pending
//! adjudications, write resolved entries to the override file.
//!
//! This module is the testability-seam-bearing substrate for the
//! `chatter adjudicate` CLI subcommand. The CLI shim is a thin
//! wrapper around [`run_adjudication`]; the L4 test harness drives
//! the same core with a [`ScriptedPrompter`] standing in for human
//! input.
//!
//! Authoritative design: `book/src/architecture/adjudication-workflow.md`.
//! Speaker suggestions and sanity-scan corrections accept or override mappings;
//! parent-role lookups accept an explicit role choice. Incompatible decisions
//! refuse without consuming the pending entry or its successors.

use std::collections::{BTreeMap, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::recorded_time::RecordedTime;
use crate::speaker_id::{
    DecisionEngine, InsertedRoleSpec, JudgmentProvenance, MergeOverride, OverrideFile,
    SpeakerAction, SpeakerIdError,
};

mod prompting;
pub use prompting::{OperatorDecision, Prompter, ScriptedPrompter};

/// Errors arising from the adjudication core.
#[derive(Debug, thiserror::Error)]
pub enum AdjudicationError {
    /// The prompter failed to produce a decision for the given
    /// session. For `ScriptedPrompter` this means the scripted
    /// decision sheet had no matching `(session_id, kind)` pair;
    /// for `TerminalPrompter` it means the operator entered an
    /// unparseable response.
    #[error("prompter could not produce a decision for session {session_id:?}: {detail}")]
    PrompterFailed {
        /// The session for which no decision was produced.
        session_id: String,
        /// Operator-facing detail from the prompter implementation.
        detail: String,
    },

    /// The pending queue ended before the scripted decisions did.
    #[error("unconsumed scripted decision for session {session_id:?}")]
    UnconsumedScriptedDecision {
        /// First scripted session that had no pending request to consume it.
        session_id: String,
    },

    /// The operator's decision shape does not match the adjudication
    /// `kind` of the pending entry. Example: `AcceptSuggested` on a
    /// kind that has no `suggested` field, or `OverrideMapping` on a
    /// non-speaker-id kind.
    #[error(
        "decision kind {decision:?} does not match pending kind {pending:?} for session {session_id:?}"
    )]
    DecisionKindMismatch {
        /// The session being adjudicated.
        session_id: String,
        /// The pending entry's `kind` field.
        pending: AdjudicationKind,
        /// A short description of the decision shape supplied.
        decision: String,
    },

    /// The decision cannot be converted to the mapping consumed downstream.
    /// No override is recorded and the request remains pending.
    #[error("invalid decision mapping for session {session_id:?}: {source}")]
    InvalidDecisionMapping {
        /// Session whose proposed override failed mapping admission.
        session_id: String,
        /// The mapping owner's specific refusal, preserving its typed cause.
        #[source]
        source: SpeakerIdError,
    },

    /// I/O error reading or writing one of the adjudication files
    /// (pending-adjudications or scripted-decisions). The `path`
    /// field makes the error self-diagnosing without depending on
    /// the CLI shim to re-prefix.
    #[error("adjudication file I/O error at {}: {source}", path.display())]
    FileIo {
        /// The file path that failed.
        path: PathBuf,
        /// Underlying OS error.
        #[source]
        source: std::io::Error,
    },

    /// I/O error on stdin/stdout used by interactive prompters.
    /// No path because the failure is on the terminal stream itself.
    #[error("adjudication terminal I/O error: {0}")]
    TerminalIo(#[from] std::io::Error),

    /// TOML parse / serialize error.
    #[error("adjudication TOML error: {0}")]
    Toml(String),

    /// The file's `schema_version` is missing or not equal to
    /// [`PendingAdjudications::CURRENT_SCHEMA_VERSION`]. Refuses rather
    /// than risk silently reinterpreting an old-shape file under the new
    /// types.
    #[error(
        "unsupported pending-adjudications schema_version {found:?}; this binary supports {supported}"
    )]
    UnsupportedSchemaVersion {
        /// The schema version as read from the file.
        found: Option<u32>,
        /// The schema version this binary supports.
        supported: u32,
    },
}

/// Discriminator over the adjudication points the pipeline has.
/// See `adjudication-workflow.md` §"The known adjudication points"
/// for the full list of intended kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AdjudicationKind {
    /// `chatter speaker-id` reference-mode Jaccard margin below
    /// threshold. The operator supplies a per-speaker mapping +
    /// inserted role.
    SpeakerIdLowConfidence,
    /// Parent-sample session needs a role tag (`MOT` vs `FAT` etc.)
    /// for an already-identified parent speaker. No Jaccard work; the
    /// operator picks based on external evidence (contributor data
    /// sheet, audio).
    ParentRoleLookup,
    /// A post-merge sanity scan detected evidence that the pass-1
    /// auto-decision was likely wrong despite passing the confidence
    /// threshold (e.g., utterance-length asymmetry inverted between
    /// anchor and inserted speakers). Carries the scan's corrected
    /// mapping suggestion + a diagnostic reason string.
    SanityScanMisclassification,
}

/// The algorithm's "would-have-chosen" mapping for a
/// speaker-id-low-confidence pending entry. The operator can accept
/// this verbatim via [`OperatorDecision::AcceptSuggested`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SuggestedSpeakerIdMapping {
    /// Per-speaker action map the algorithm would have applied had
    /// the confidence threshold been lower.
    pub mapping: BTreeMap<String, SpeakerAction>,
    /// Per-donor-speaker-code role assignment, for every speaker whose
    /// `mapping` action is `Rename`. Empty when the mapping is all-Drop
    /// (no adult to assign a role to; there is no placeholder entry, an
    /// empty map is the correct representation of "no adult").
    pub adult_roles: BTreeMap<String, InsertedRoleSpec>,
}

/// One pending adjudication, carrying the inputs + evidence the
/// adjudication tool needs to prompt the operator.
///
/// Kind-specific data lives inside [`PendingKindData`]; the
/// serde-flattened tag puts the `kind = "..."` discriminator at the
/// entry's top level in the TOML wire format, matching the
/// authoritative format spec at
/// `book/src/architecture/adjudication-workflow.md`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingEntry {
    /// The session ID this adjudication is for. Must match the
    /// session ID under which the resolved decision will be written
    /// in the override file.
    pub session_id: String,
    /// When the pending entry was created (by the orchestrator's
    /// pass 1).
    pub created_at: RecordedTime,
    /// Kind-specific payload. The kind itself is encoded as a serde
    /// tag on the enum, flattened into the entry-level TOML.
    #[serde(flatten)]
    pub data: PendingKindData,
    /// Per-speaker Jaccard scores recorded at decision time. Empty
    /// when scores are not applicable to the kind.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub scores: BTreeMap<String, f64>,
    /// Winner→runner-up margin. `None` when not applicable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub margin: Option<f64>,
    /// The confidence threshold the orchestrator used. `None` when
    /// the kind has no threshold (e.g., parent-role-lookup).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub threshold_used: Option<f64>,
    /// Which engine produced the suggestion; required on every pending entry.
    pub engine: DecisionEngine,
    /// LLM audit trail; present only when `engine = Llm`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub judgment: Option<JudgmentProvenance>,
}

impl PendingEntry {
    /// Discriminator of the kind-specific payload, useful for
    /// log messages and audit-trail summaries that don't need to
    /// destructure the data.
    pub fn kind(&self) -> AdjudicationKind {
        self.data.kind()
    }
}

/// Per-kind payload carried by [`PendingEntry`]. Each variant's
/// fields are the inputs + algorithmically-derived defaults the
/// operator needs to make the decision.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum PendingKindData {
    /// `chatter speaker-id` reference-mode Jaccard margin below
    /// threshold. The operator either accepts the algorithm's
    /// suggested mapping or supplies an override.
    SpeakerIdLowConfidence {
        /// The algorithm's would-have-applied choice, operator
        /// can `AcceptSuggested` to apply verbatim.
        suggested: SuggestedSpeakerIdMapping,
    },
    /// Parent-sample session needs a role tag (`MOT` vs `FAT` etc.)
    /// for an already-identified parent speaker. No Jaccard
    /// inference; the operator picks the role based on external
    /// evidence (contributor data sheet, audio review).
    ParentRoleLookup {
        /// The donor speaker code that needs role assignment.
        /// Captured so the operator can see which speaker the
        /// decision applies to.
        donor_speaker: String,
        /// Pre-recorded per-speaker mapping for the eventual
        /// override entry. The operator's chosen role gets
        /// paired with this mapping; the mapping itself is
        /// already determined by the orchestrator.
        speaker_mapping: BTreeMap<String, SpeakerAction>,
    },
    /// A post-merge sanity scan detected evidence that the pass-1
    /// auto-decision was likely wrong despite passing the confidence
    /// threshold. The operator either accepts the scan's corrected
    /// mapping (`AcceptSuggested`) or supplies their own
    /// (`OverrideMapping`); accepting yields a new override entry
    /// that, on pass-2 re-merge with `--override-file`, produces a
    /// corrected merged file.
    SanityScanMisclassification {
        /// The mapping the scan thinks is correct (the swap, etc.).
        /// Mirrors the speaker-id-low-confidence `suggested` shape so
        /// the adjudication apply-path can be shared.
        suggested: SuggestedSpeakerIdMapping,
        /// Diagnostic text from the scan explaining what triggered
        /// the flag. Surfaced to the operator (terminal prompt, audit
        /// trail) so they can decide whether to trust the scan.
        reason: String,
    },
}

impl PendingKindData {
    /// The [`AdjudicationKind`] discriminator for this payload.
    pub fn kind(&self) -> AdjudicationKind {
        match self {
            Self::SpeakerIdLowConfidence { .. } => AdjudicationKind::SpeakerIdLowConfidence,
            Self::ParentRoleLookup { .. } => AdjudicationKind::ParentRoleLookup,
            Self::SanityScanMisclassification { .. } => {
                AdjudicationKind::SanityScanMisclassification
            }
        }
    }
}

impl From<crate::decision_schema::DecisionReadError> for AdjudicationError {
    fn from(error: crate::decision_schema::DecisionReadError) -> Self {
        use crate::decision_schema::DecisionReadError;
        match error {
            DecisionReadError::UnsupportedSchemaVersion { found, supported } => {
                Self::UnsupportedSchemaVersion { found, supported }
            }
            DecisionReadError::Toml(message) => Self::Toml(message),
        }
    }
}

/// Pending work uses the current schema by construction. Version is wire metadata.
///
/// Unsupported metadata cannot be assigned to an in-memory queue:
/// ```compile_fail
/// use talkbank_transform::adjudication::PendingAdjudications;
/// let mut pending = PendingAdjudications::default();
/// pending.schema_version = 0;
/// ```
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(try_from = "PendingWire")]
pub struct PendingAdjudications {
    /// In-flight entries; ordered, may be empty.
    pub entries: Vec<PendingEntry>,
}

#[derive(Deserialize)]
struct PendingWire {
    schema_version: u32,
    entries: Vec<PendingEntry>,
}

/// Used only after the file reader admits the version of this exact table.
#[derive(Deserialize)]
struct PendingBody {
    entries: Vec<PendingEntry>,
}

impl crate::decision_schema::VersionedDecision for PendingBody {
    const SCHEMA_VERSION: u32 = PendingAdjudications::CURRENT_SCHEMA_VERSION;
}

impl TryFrom<PendingWire> for PendingAdjudications {
    type Error = String;

    fn try_from(raw: PendingWire) -> Result<Self, Self::Error> {
        if raw.schema_version != Self::CURRENT_SCHEMA_VERSION {
            return Err(format!(
                "unsupported pending-adjudications schema_version {}; supported version is {}",
                raw.schema_version,
                Self::CURRENT_SCHEMA_VERSION
            ));
        }
        Ok(Self {
            entries: raw.entries,
        })
    }
}

impl Serialize for PendingAdjudications {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut document = serializer.serialize_struct("PendingAdjudications", 2)?;
        document.serialize_field("schema_version", &Self::CURRENT_SCHEMA_VERSION)?;
        document.serialize_field("entries", &self.entries)?;
        document.end()
    }
}

impl PendingAdjudications {
    /// Current schema version supported by this binary. Version 2 introduced
    /// the `adult_roles` map (was `inserted_role`, a single field). Version 3
    /// requires every entry to record its `engine`; version 2 files omitted
    /// it for deterministic decisions. Readers refuse any other value, by
    /// name, before interpreting the body.
    pub const CURRENT_SCHEMA_VERSION: u32 = 3;

    /// Read a pending-adjudications file from disk. Refuses
    /// unknown schema versions; uses `default()` only when the
    /// caller supplies a path that does not exist via
    /// [`Self::read_or_default`].
    pub fn read(path: &Path) -> Result<Self, AdjudicationError> {
        let bytes = fs::read_to_string(path).map_err(|e| AdjudicationError::FileIo {
            path: path.to_path_buf(),
            source: e,
        })?;
        Self::parse(&bytes)
    }

    /// The one reader of pending-adjudications text: version envelope first,
    /// then the body that version defines. An older file is refused for its
    /// version even when its body no longer has the current shape.
    fn parse(text: &str) -> Result<Self, AdjudicationError> {
        let body: PendingBody = crate::decision_schema::admit::<PendingBody>(text)?.body()?;
        Ok(Self {
            entries: body.entries,
        })
    }

    /// Read the file or return an empty default if the path doesn't
    /// exist. Matches the `OverrideFile::read_or_default` ergonomics
    /// so first-run batches don't need a pre-created file.
    pub fn read_or_default(path: &Path) -> Result<Self, AdjudicationError> {
        match fs::read_to_string(path) {
            Ok(s) => Self::parse(&s),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(AdjudicationError::FileIo {
                path: path.to_path_buf(),
                source: e,
            }),
        }
    }

    /// Serialize completely into an exclusively owned sibling, then replace
    /// the destination. Existing temporary siblings are never reused.
    pub fn write(&self, path: &Path) -> Result<(), AdjudicationError> {
        use crate::file_replacement::{FileReplacement, Overwrite};
        let serialized =
            toml::to_string_pretty(self).map_err(|e| AdjudicationError::Toml(e.to_string()))?;
        FileReplacement::with_contents(Overwrite::new(path.to_owned()), serialized.as_bytes())
            .and_then(FileReplacement::<Overwrite>::publish)
            .map(drop)
            .map_err(|source| AdjudicationError::FileIo {
                path: path.to_path_buf(),
                source,
            })
    }
}

/// Result of running adjudication over a pending-adjudications set.
#[derive(Debug, Clone)]
pub struct AdjudicationOutcome {
    /// Session IDs of resolved entries, in the order they were
    /// resolved.
    resolved: Vec<String>,
}

impl AdjudicationOutcome {
    /// Resolved session IDs in application order, after prompter completion.
    pub fn resolved(&self) -> &[String] {
        &self.resolved
    }

    /// Number of pending entries that were resolved into override
    /// entries on this run.
    pub fn resolved_count(&self) -> usize {
        self.resolved.len()
    }
}

/// Walk every pending entry, ask the prompter for an operator
/// decision, apply each decision to the override file. Resolved
/// pending entries are removed in place; the returned outcome lists
/// the resolved session IDs.
///
/// Stops at the first unrecoverable error (mismatched kind,
/// exhausted prompter, etc.); already-applied decisions remain in
/// the in-memory override document so a re-run can pick up where this one left
/// off. The prompter is consumed; successful completion requires its final
/// admission. A trailing-script refusal leaves already-applied in-memory
/// decisions intact. This function does not persist either document to disk.
pub fn run_adjudication(
    pending: &mut PendingAdjudications,
    overrides: &mut OverrideFile,
    prompter: impl Prompter,
    operator: String,
) -> Result<AdjudicationOutcome, AdjudicationError> {
    run_with_clock(pending, overrides, prompter, operator, RecordedTime::now)
}

/// Run a decision batch at an explicitly admitted recorded instant.
/// All decisions completed by this call carry that same instant. The ordinary
/// [`run_adjudication`] adapter continues observing its clock per decision.
pub fn run_adjudication_at(
    pending: &mut PendingAdjudications,
    overrides: &mut OverrideFile,
    prompter: impl Prompter,
    operator: String,
    recorded_at: RecordedTime,
) -> Result<AdjudicationOutcome, AdjudicationError> {
    run_with_clock(pending, overrides, prompter, operator, || recorded_at)
}

/// The decision engine consumes observed timestamps. The public adapter supplies
/// the system clock; pure policy scenarios supply a fixed admitted instant.
fn run_with_clock(
    pending: &mut PendingAdjudications,
    overrides: &mut OverrideFile,
    mut prompter: impl Prompter,
    operator: String,
    mut clock: impl FnMut() -> RecordedTime,
) -> Result<AdjudicationOutcome, AdjudicationError> {
    let mut resolved: Vec<String> = Vec::new();
    let mut run = PendingRun::new(&mut pending.entries);
    while let Some(session) = run.resolve_next(overrides, &mut prompter, &operator, &mut clock)? {
        resolved.push(session);
    }
    prompter.finish()?;
    Ok(AdjudicationOutcome { resolved })
}

/// Own uncommitted entries until a successful decision advances the queue.
/// The destination remains borrowed for the run, and every exit restores the
/// untouched suffix. Neither prompting nor decision validation can consume it.
struct PendingRun<'a> {
    destination: &'a mut Vec<PendingEntry>,
    uncommitted: VecDeque<PendingEntry>,
}

impl<'a> PendingRun<'a> {
    fn new(destination: &'a mut Vec<PendingEntry>) -> Self {
        let uncommitted = std::mem::take(destination).into();
        Self {
            destination,
            uncommitted,
        }
    }

    /// The sole queue-advance transition: an applied override yields a resolved
    /// session; either refusal leaves the front entry and all successors owned.
    fn resolve_next(
        &mut self,
        overrides: &mut OverrideFile,
        prompter: &mut impl Prompter,
        operator: &str,
        clock: &mut impl FnMut() -> RecordedTime,
    ) -> Result<Option<String>, AdjudicationError> {
        let Some(entry) = self.uncommitted.front() else {
            return Ok(None);
        };
        let decision = prompter.ask(entry)?;
        apply_decision(entry, &decision, operator, overrides, clock())?;
        let session = entry.session_id.clone();
        self.uncommitted.pop_front();
        Ok(Some(session))
    }
}

impl Drop for PendingRun<'_> {
    fn drop(&mut self) {
        *self.destination = std::mem::take(&mut self.uncommitted).into();
    }
}

/// Apply one operator decision to the override file. Dispatches on
/// the pending entry's `kind` and the decision's variant; mismatches
/// are surfaced as
/// [`AdjudicationError::DecisionKindMismatch`].
fn apply_decision(
    entry: &PendingEntry,
    decision: &OperatorDecision,
    operator: &str,
    overrides: &mut OverrideFile,
    now: RecordedTime,
) -> Result<(), AdjudicationError> {
    let merge_override = match (&entry.data, decision) {
        (
            PendingKindData::SpeakerIdLowConfidence { suggested },
            OperatorDecision::AcceptSuggested { note },
        ) => MergeOverride::operator_decision(
            suggested.mapping.clone(),
            suggested.adult_roles.clone(),
            entry.scores.clone(),
            entry.margin,
            operator.to_string(),
            now,
            note.clone(),
        ),
        (
            PendingKindData::SpeakerIdLowConfidence { .. },
            OperatorDecision::OverrideMapping {
                mapping,
                adult_roles,
                note,
            },
        ) => MergeOverride::operator_decision(
            // Operator's mapping replaces the algorithm's suggestion;
            // the pending entry's scores+margin ride through for audit.
            mapping.clone(),
            adult_roles.clone(),
            entry.scores.clone(),
            entry.margin,
            operator.to_string(),
            now,
            note.clone(),
        ),
        (
            PendingKindData::ParentRoleLookup {
                speaker_mapping, ..
            },
            OperatorDecision::ChooseRole { adult_roles, note },
        ) => MergeOverride::operator_decision(
            // Parent-role-lookup has no Jaccard inputs, scores+margin
            // intentionally empty/None.
            speaker_mapping.clone(),
            adult_roles.clone(),
            BTreeMap::new(),
            None,
            operator.to_string(),
            now,
            note.clone(),
        ),
        (
            PendingKindData::SanityScanMisclassification { suggested, .. },
            OperatorDecision::AcceptSuggested { note },
        ) => MergeOverride::operator_decision(
            // The scan's suggested mapping rides through verbatim. The
            // diagnostic `reason` string lives in the pending entry; it
            // is intentionally NOT copied into the override entry,
            // the override is a forward-looking decision, not a log of
            // why the decision was needed.
            suggested.mapping.clone(),
            suggested.adult_roles.clone(),
            entry.scores.clone(),
            entry.margin,
            operator.to_string(),
            now,
            note.clone(),
        ),
        (
            PendingKindData::SanityScanMisclassification { .. },
            OperatorDecision::OverrideMapping {
                mapping,
                adult_roles,
                note,
            },
        ) => MergeOverride::operator_decision(
            mapping.clone(),
            adult_roles.clone(),
            entry.scores.clone(),
            entry.margin,
            operator.to_string(),
            now,
            note.clone(),
        ),
        (kind_data, decision) => {
            return Err(AdjudicationError::DecisionKindMismatch {
                session_id: entry.session_id.clone(),
                pending: kind_data.kind(),
                decision: format!("{decision:?}"),
            });
        }
    };
    PreparedDecision::admit(entry.session_id.clone(), merge_override)?.commit(overrides);
    Ok(())
}

/// A decision whose rename actions all have the role data required by the
/// mapping consumer. This is conversion readiness, not full CHAT validity.
/// The private payload cannot be changed between admission and commit.
struct PreparedDecision {
    session_id: String,
    record: MergeOverride,
}

impl PreparedDecision {
    fn admit(session_id: String, record: MergeOverride) -> Result<Self, AdjudicationError> {
        record
            .to_mapping_spec()
            .map_err(|source| AdjudicationError::InvalidDecisionMapping {
                session_id: session_id.clone(),
                source,
            })?;
        Ok(Self { session_id, record })
    }

    fn commit(self, overrides: &mut OverrideFile) {
        overrides.upsert(self.session_id, self.record);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pending TOML at the current schema version with no `engine` key is
    /// refused as malformed TOML. Since version 3 every entry records its
    /// engine: `engine` has no serde default, so a missing one is never read
    /// as `Deterministic`.
    /// Guards: Current pending files require an explicit engine field.
    /// Kind: boundary
    /// Not a type: PendingAdjudications parses through version admission and PendingKindData closes
    ///   the available review kinds. OperatorDecision selects explicit human policy before
    ///   producing an override record. The supplied schema-version-3 TOML without engine must fail
    ///   body decoding instead of receiving a default origin.
    /// State: none
    /// Concurrency: none
    #[test]
    fn pending_toml_without_engine_is_rejected() {
        // A pending TOML that claims the current schema version but has no
        // `engine` key. The version admits it; the body then refuses it. The
        // `adult_roles` map is an inline table of inline tables; the
        // speaker-id-low-confidence kind tag must be present for the
        // flattened enum to parse.
        let toml = r#"
schema_version = 3

[[entries]]
session_id = "legacy-session-1"
created_at = "2026-01-01T00:00:00Z"
kind = "speaker-id-low-confidence"

[entries.suggested]

[entries.suggested.mapping]
PAR0 = "drop"
PAR1 = "rename"

[entries.suggested.adult_roles]
PAR1 = { code = "INV", tag = "Investigator" }
"#;

        assert!(matches!(
            PendingAdjudications::parse(toml),
            Err(AdjudicationError::Toml(_))
        ));
    }

    /// A file written by a version 2 binary for a deterministic decision has
    /// no `engine` key. It must be refused for its version, by name, not for
    /// the field the new shape requires.
    /// Guards: An unsupported pending schema is refused before engine-body decoding.
    /// Kind: boundary
    /// Not a type: PendingAdjudications parses through version admission and PendingKindData closes
    ///   the available review kinds. OperatorDecision selects explicit human policy before
    ///   producing an override record. Version 2 without engine must retain its
    ///   UnsupportedSchemaVersion outcome against the current pending version.
    /// State: none
    /// Concurrency: none
    #[test]
    fn version_2_file_without_engine_is_refused_for_its_version() {
        let toml = r#"
schema_version = 2

[[entries]]
session_id = "legacy-session-1"
created_at = "2026-01-01T00:00:00Z"
kind = "speaker-id-low-confidence"

[entries.suggested]

[entries.suggested.mapping]
PAR0 = "drop"
"#;
        assert!(matches!(
            PendingAdjudications::parse(toml),
            Err(AdjudicationError::UnsupportedSchemaVersion {
                found: Some(2),
                supported: PendingAdjudications::CURRENT_SCHEMA_VERSION,
            })
        ));
    }

    /// Every deterministic entry records its engine explicitly.
    /// Guards: Deterministic pending entries serialize their origin and omit absent judgment
    ///   evidence.
    /// Kind: boundary
    /// Not a type: PendingAdjudications parses through version admission and PendingKindData closes
    ///   the available review kinds. OperatorDecision selects explicit human policy before
    ///   producing an override record. Actual TOML output must contain deterministic engine and
    ///   exclude the judgment key for the fixed in-memory record. The model has no writable
    ///   version property. Direct serde admission must refuse the otherwise valid table after
    ///   only its external schema_version changes to zero.
    /// State: none
    /// Concurrency: none
    #[test]
    fn deterministic_entry_records_engine_on_serialize() {
        let entry = PendingEntry {
            session_id: "sess-check".to_string(),
            created_at: "2026-01-01T00:00:00Z".parse().expect("fixed recorded time"),
            data: PendingKindData::SpeakerIdLowConfidence {
                suggested: SuggestedSpeakerIdMapping {
                    mapping: {
                        let mut m = std::collections::BTreeMap::new();
                        m.insert("PAR0".to_string(), SpeakerAction::Drop);
                        m
                    },
                    adult_roles: std::collections::BTreeMap::new(),
                },
            },
            scores: std::collections::BTreeMap::new(),
            margin: None,
            threshold_used: None,
            engine: DecisionEngine::Deterministic,
            judgment: None,
        };
        let doc = PendingAdjudications {
            entries: vec![entry],
        };

        let toml_str = toml::to_string_pretty(&doc).expect("must serialize");
        let mut wire: toml::Table = toml::from_str(&toml_str).expect("current wire table");
        wire.insert("schema_version".into(), toml::Value::Integer(0));
        let refused = wire
            .try_into::<PendingAdjudications>()
            .expect_err("unsupported raw version");
        assert!(
            refused
                .to_string()
                .contains("unsupported pending-adjudications schema_version 0")
        );

        assert!(
            toml_str.contains("engine = \"deterministic\""),
            "Deterministic entries must write their engine; got:\n{toml_str}"
        );
        assert!(
            !toml_str.contains("judgment"),
            "Deterministic entries must NOT write a 'judgment' field; got:\n{toml_str}"
        );
    }

    /// apply_decision on AcceptSuggested must carry the pending entry's
    /// FULL adult_roles map into the resulting MergeOverride, not a
    /// single value, so a multi-adult suggestion survives acceptance.
    /// Guards: Accepting a multi-adult suggestion records each supplied role in the override.
    /// Kind: boundary
    /// Not a type: PendingAdjudications parses through version admission and PendingKindData closes
    ///   the available review kinds. OperatorDecision selects explicit human policy before
    ///   producing an override record. The explicit INV and FAT operator-approved mapping must
    ///   preserve both adult role codes in its recorded session.
    /// State: none
    /// Concurrency: none
    #[test]
    fn apply_decision_accept_suggested_preserves_full_adult_roles_map() {
        let mut adult_roles = BTreeMap::new();
        adult_roles.insert(
            "PAR0".to_string(),
            InsertedRoleSpec {
                code: "INV".to_string(),
                tag: talkbank_model::StandardRole::Investigator,
                specific_role: None,
            },
        );
        adult_roles.insert(
            "PAR1".to_string(),
            InsertedRoleSpec {
                code: "FAT".to_string(),
                tag: talkbank_model::StandardRole::Father,
                specific_role: None,
            },
        );
        let mut mapping = BTreeMap::new();
        mapping.insert("PAR0".to_string(), SpeakerAction::Rename);
        mapping.insert("PAR1".to_string(), SpeakerAction::Rename);
        let entry = PendingEntry {
            session_id: "sess-accept-multi".to_string(),
            created_at: "2026-01-01T00:00:00Z".parse().expect("fixed recorded time"),
            data: PendingKindData::SpeakerIdLowConfidence {
                suggested: SuggestedSpeakerIdMapping {
                    mapping,
                    adult_roles,
                },
            },
            scores: BTreeMap::new(),
            margin: None,
            threshold_used: None,
            engine: DecisionEngine::Deterministic,
            judgment: None,
        };
        let mut overrides = OverrideFile::default();
        apply_decision(
            &entry,
            &OperatorDecision::AcceptSuggested { note: None },
            "tester",
            &mut overrides,
            "2026-01-15T17:30:00Z".parse().unwrap(),
        )
        .expect("apply_decision must succeed");

        let recorded = overrides
            .get("sess-accept-multi")
            .expect("entry must be recorded");
        assert_eq!(
            recorded.adult_roles.len(),
            2,
            "both adults must survive into the override entry"
        );
        assert_eq!(recorded.adult_roles.get("PAR0").unwrap().code, "INV");
        assert_eq!(recorded.adult_roles.get("PAR1").unwrap().code, "FAT");
    }
}

#[cfg(test)]
#[path = "adjudication_scenarios.rs"]
mod scenarios;

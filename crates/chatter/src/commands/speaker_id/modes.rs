//! The operation modes of `chatter speaker-id`: explicit-mapping
//! (manual `--mapping`), reference-mode (text-similarity), override-file
//! replay, and holistic-LLM (`--judgment holistic`). The first three
//! produce relabeled CHAT text; the holistic mode produces a
//! review-gated pending entry instead. Each returns its result or
//! a typed failure to the program boundary.

use std::fs;
use std::path::Path;
use tracing::{info, warn};

use talkbank_model::model::TranscriptName;
use talkbank_model::{ParseValidateOptions, SpeakerCode, StandardRole};
use talkbank_transform::speaker_id::{CURRENT_PROMPT_VERSION, JudgmentProvider, PromptVersion};
use talkbank_transform::speaker_id::{
    ConfidenceThreshold, EndpointUrl, JudgmentRequest, MappingSpec, MergeOverride, ModelId,
    OverrideFile, ProvenanceMeta, RecordedSpeakerIdentificationAttempt,
    RecordedSpeakerIdentificationInput, SampleBudget, SessionContextFile, SessionId,
    SpeakerAssignment, SpeakerIdError, apply_mapping, apply_mapping_chat, identify_mapping,
    judgment_to_pending, parse_mapping_spec, sample_session, session_context,
};
use talkbank_transform::{PipelineError, parse_and_validate, parse_valid};

use talkbank_llm::{
    ApiKey, CachePath, HttpJudgmentProvider, HttpProviderConfig, ResponseCache, RetryCount,
    TimeoutSecs,
};

use super::support::{
    derive_session_id, parse_inserted_role, report_override_file_error, report_speaker_id_error,
};
use super::writes::{append_pending_entry, write_match_report, write_pending_entry};

/// Carries the relabeled CHAT plus everything an override-file entry
/// needs to record about the decision.
pub(crate) struct ReferenceModeOutcome {
    pub(crate) relabeled: String,
    pub(crate) report: talkbank_transform::speaker_id::ConfidenceMatch<
        talkbank_transform::speaker_id::AcceptedConfidence,
    >,
    pub(crate) mapping: MappingSpec,
    pub(crate) inserted_code: SpeakerCode,
    pub(crate) inserted_role_tag: StandardRole,
}

/// Explicit-mapping mode: parse the `--mapping` spec, apply it,
/// return the relabeled CHAT text.
pub(super) fn run_explicit_mode(
    content: &str,
    name: TranscriptName<'_>,
    spec: &str,
) -> crate::exit_codes::CommandResult<String> {
    let mapping = match parse_mapping_spec(spec) {
        Ok(m) => m,
        Err(e) => {
            warn!("mapping parse failed: {}", e);
            eprintln!("Error: {}", e);
            return Err(crate::exit_codes::ReportedFailure::Precondition.into());
        }
    };
    apply_mapping(content, name, &mapping).map_err(report_speaker_id_error)
}

/// Reference mode: identify the donor speaker matching the reference
/// anchor, build a mapping (winner → drop; non-winner → inserted
/// role), apply. The returned outcome carries both the relabeled
/// text and the data needed to write an override-file entry.
///
/// If `write_pending_path` is `Some` and `identify_mapping` returns
/// `SpeakerIdError::LowConfidence`, a pending-adjudication entry is
/// appended to the named file before exiting with code 4. The pending
/// entry's `suggested` field carries the algorithm's would-have-been
/// decision so the operator can accept-as-is in `chatter adjudicate`.
/// All inputs to one reference-mode invocation. Constructed by the
/// `speaker-id` handler from its clap arguments.
pub(crate) struct ReferenceModeArgs<'a> {
    /// Already-loaded donor CHAT text (the caller's `fs::read_to_string`
    /// result).
    pub donor_content: &'a str,
    /// Reference CHAT file to load + parse.
    pub reference_path: &'a Path,
    /// Reference anchor speaker code (typically `CHI`).
    pub anchor: &'a str,
    /// Inserted-role spec for non-anchor donor speakers.
    pub inserted_role_spec: &'a str,
    /// Jaccard winner→runner-up margin threshold.
    pub threshold: ConfidenceThreshold,
    /// New JSON report that receives the complete lexical support before an
    /// auto-decision succeeds or refuses.
    pub write_match_report_path: Option<&'a Path>,
    /// If set, low-confidence refusals append a pending entry here
    /// before exit 4.
    pub write_pending_path: Option<&'a Path>,
    /// Donor input path, needed for the pending entry's session ID
    /// derivation.
    pub input_path: &'a Path,
    /// The donor's name, under which it and its relabeling are validated.
    pub name: TranscriptName<'a>,
}

pub(crate) fn run_reference_mode(
    args: ReferenceModeArgs<'_>,
) -> crate::exit_codes::CommandResult<ReferenceModeOutcome> {
    let ReferenceModeArgs {
        donor_content,
        reference_path,
        anchor,
        inserted_role_spec,
        threshold,
        write_match_report_path,
        write_pending_path,
        input_path,
        name,
    } = args;
    let reference_content = match fs::read_to_string(reference_path) {
        Ok(s) => s,
        Err(e) => {
            let message = e.to_string();
            if let Some(path) = write_match_report_path {
                let error = PipelineError::Io(e);
                write_match_report(
                    path,
                    &RecordedSpeakerIdentificationAttempt::input_rejected(
                        RecordedSpeakerIdentificationInput::Reference,
                        &error,
                    ),
                )?;
            }
            warn!("failed to read {}: {}", reference_path.display(), message);
            eprintln!("Error reading {}: {}", reference_path.display(), message);
            return Err(crate::exit_codes::ReportedFailure::Input.into());
        }
    };

    // The donor is relabeled and written, so it must be a valid transcript.
    let donor_chat = match parse_valid(donor_content, name) {
        Ok(c) => c,
        Err(e) => {
            if let Some(path) = write_match_report_path {
                write_match_report(
                    path,
                    &RecordedSpeakerIdentificationAttempt::input_rejected(
                        RecordedSpeakerIdentificationInput::Donor,
                        &e,
                    ),
                )?;
            }
            warn!("donor parse failed: {}", e);
            eprintln!("Error parsing donor: {}", e);
            if let Some(diagnostics) = e.diagnostics() {
                eprintln!(
                    "{}",
                    talkbank_model::ParseErrors::from(diagnostics.to_vec())
                );
            }
            return Err(crate::exit_codes::ReportedFailure::Input.into());
        }
    };
    // The reference is only read, for identification.
    let reference_chat =
        match parse_and_validate(&reference_content, ParseValidateOptions::default()) {
            Ok(c) => c,
            Err(e) => {
                if let Some(path) = write_match_report_path {
                    write_match_report(
                        path,
                        &RecordedSpeakerIdentificationAttempt::input_rejected(
                            RecordedSpeakerIdentificationInput::Reference,
                            &e,
                        ),
                    )?;
                }
                warn!("reference parse failed: {}", e);
                eprintln!("Error parsing reference: {}", e);
                if let Some(diagnostics) = e.diagnostics() {
                    eprintln!(
                        "{}",
                        talkbank_model::ParseErrors::from(diagnostics.to_vec())
                    );
                }
                return Err(crate::exit_codes::ReportedFailure::Input.into());
            }
        };

    // Parse `--inserted-role` upfront so it's available on both the
    // happy path AND the low-confidence path that writes the pending
    // entry's `suggested.adult_roles` map.
    let (inserted_code, inserted_role) = match parse_inserted_role(inserted_role_spec) {
        Ok(pair) => pair,
        Err(e) => {
            eprintln!("Error: {e}");
            return Err(crate::exit_codes::ReportedFailure::Precondition.into());
        }
    };

    let anchor_code = SpeakerCode::new(anchor);
    let report = match identify_mapping(
        &reference_chat,
        &anchor_code,
        donor_chat.document(),
        threshold,
    ) {
        Ok(report) => {
            if let Some(path) = write_match_report_path {
                write_match_report(
                    path,
                    &RecordedSpeakerIdentificationAttempt::accepted(&report),
                )?;
            }
            report
        }
        Err(SpeakerIdError::LowConfidence(report)) => {
            if let Some(path) = write_match_report_path {
                write_match_report(
                    path,
                    &RecordedSpeakerIdentificationAttempt::low_confidence(&report),
                )?;
            }
            if let Some(pending_path) = write_pending_path {
                write_pending_entry(
                    pending_path,
                    input_path,
                    &report,
                    donor_chat.document(),
                    &inserted_code,
                    inserted_role,
                )?;
            }
            return Err(report_speaker_id_error(SpeakerIdError::LowConfidence(
                report,
            )));
        }
        Err(SpeakerIdError::ReferenceMissingAnchor { anchor }) => {
            if let Some(path) = write_match_report_path {
                write_match_report(
                    path,
                    &RecordedSpeakerIdentificationAttempt::reference_missing_anchor(&anchor),
                )?;
            }
            return Err(report_speaker_id_error(
                SpeakerIdError::ReferenceMissingAnchor { anchor },
            ));
        }
        Err(SpeakerIdError::DonorTooFewSpeakers { speakers }) => {
            if let Some(path) = write_match_report_path {
                write_match_report(
                    path,
                    &RecordedSpeakerIdentificationAttempt::donor_too_few_speakers(&speakers),
                )?;
            }
            return Err(report_speaker_id_error(
                SpeakerIdError::DonorTooFewSpeakers { speakers },
            ));
        }
        Err(error) => return Err(report_speaker_id_error(error)),
    };

    let mut mapping = MappingSpec::new();
    mapping.insert(report.winner().clone(), SpeakerAssignment::Drop);
    for spk in donor_chat.document().unique_utterance_speakers() {
        if &spk != report.winner() {
            mapping.insert(
                spk,
                SpeakerAssignment::Rename {
                    code: inserted_code.clone(),
                    role: inserted_role,
                    specific_role: None,
                },
            );
        }
    }

    // Reuse the already-parsed donor AST, `apply_mapping_chat`
    // skips the redundant second `parse_and_validate` that the
    // string-entry `apply_mapping` would otherwise do.
    let relabeled = match apply_mapping_chat(&donor_chat, &mapping) {
        Ok(output) => output,
        Err(reason) => return Err(report_speaker_id_error(reason)),
    };

    Ok(ReferenceModeOutcome {
        relabeled,
        report,
        mapping,
        inserted_code,
        inserted_role_tag: inserted_role,
    })
}

/// Override-file replay mode: load the file, look up the recorded
/// entry by session ID, apply it. Standalone-CLI entry point.
pub(crate) fn run_override_file_mode(
    input_content: &str,
    override_path: &Path,
    session_id: &str,
    name: TranscriptName<'_>,
) -> crate::exit_codes::CommandResult<String> {
    let file = match OverrideFile::read(override_path) {
        Ok(f) => f,
        Err(e) => return Err(report_override_file_error(override_path, e)),
    };
    let entry = match file.get(session_id) {
        Some(e) => e,
        None => {
            let available: Vec<String> = file.session_ids().map(str::to_string).collect();
            return Err(report_speaker_id_error(SpeakerIdError::SessionIdNotFound {
                session_id: session_id.to_string(),
                available,
            }));
        }
    };
    apply_override_entry(input_content, entry, name)
}

/// Apply an already-loaded override entry to donor content. Pipeline
/// callers that have already parsed the override file once skip the
/// re-read by going through this function directly.
pub(crate) fn apply_override_entry(
    input_content: &str,
    entry: &MergeOverride,
    name: TranscriptName<'_>,
) -> crate::exit_codes::CommandResult<String> {
    let mapping = match entry.to_mapping_spec() {
        Ok(m) => m,
        Err(e) => return Err(report_speaker_id_error(e)),
    };
    apply_mapping(input_content, name, &mapping).map_err(report_speaker_id_error)
}

// ---------------------------------------------------------------------------
// Holistic-LLM mode (`--judgment holistic`)
// ---------------------------------------------------------------------------

/// Environment-variable fallback for the session-context JSON path.
/// Consulted only when `--session-context` is absent, matching the
/// `CHATTER_LLM_*` fallback style below. `pub(crate)` so the batch
/// driver can strip it from deterministic per-session subprocesses
/// after warning once itself.
pub(crate) const ENV_SESSION_CONTEXT: &str = "CHATTER_SESSION_CONTEXT";

/// Where a configured session-context path came from. Carried alongside
/// the resolved path so error and warning messages name the surface the
/// operator actually used, naming `--session-context` when the path in
/// fact came from the env fallback would send them hunting for a flag
/// that is not in their command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SessionContextSource {
    /// The `--session-context` CLI flag.
    Flag,
    /// The `CHATTER_SESSION_CONTEXT` environment-variable fallback.
    Env,
}

impl SessionContextSource {
    /// Operator-facing name of the configuration surface.
    fn operator_name(self) -> &'static str {
        match self {
            Self::Flag => "--session-context",
            Self::Env => ENV_SESSION_CONTEXT,
        }
    }
}

/// Resolve the configured session-context path and its provenance.
/// The `--session-context` flag value wins; when absent, the
/// `CHATTER_SESSION_CONTEXT` environment variable supplies the path
/// (empty values count as unset). `None` when neither names a file.
fn resolve_session_context(
    flag_path: Option<&Path>,
) -> Option<(std::path::PathBuf, SessionContextSource)> {
    match flag_path {
        Some(p) => Some((p.to_path_buf(), SessionContextSource::Flag)),
        None => std::env::var_os(ENV_SESSION_CONTEXT)
            .filter(|v| !v.is_empty())
            .map(|v| (std::path::PathBuf::from(v), SessionContextSource::Env)),
    }
}

/// Resolve and load the session-context JSON file if one is configured
/// (see [`resolve_session_context`] for the flag-then-env resolution).
///
/// A configured-but-unreadable or malformed file is a hard error
/// (exit input failure) naming the surface the path came from:
/// the operator named a file they intended to use, so silently falling
/// back to all-unknown context would silently corrupt the judgment.
fn load_session_context(
    flag_path: Option<&Path>,
) -> crate::exit_codes::CommandResult<Option<SessionContextFile>> {
    let Some((resolved, source)) = resolve_session_context(flag_path) else {
        return Ok(None);
    };
    match SessionContextFile::read_json(&resolved) {
        Ok(file) => Ok(Some(file)),
        Err(e) => {
            eprintln!(
                "Error reading session context from {}: {e}",
                source.operator_name()
            );
            Err(crate::exit_codes::ReportedFailure::Input.into())
        }
    }
}

/// Environment-variable fallback for the LLM endpoint base URL. Consulted
/// only when `--llm-endpoint` is absent.
const ENV_LLM_ENDPOINT: &str = "CHATTER_LLM_ENDPOINT";

/// Environment-variable fallback for the LLM model id. Consulted only when
/// `--llm-model` is absent.
const ENV_LLM_MODEL: &str = "CHATTER_LLM_MODEL";

/// Environment-variable fallback for the LLM Bearer API key. Consulted only
/// when `--llm-api-key` is absent. The key remains optional.
const ENV_LLM_API_KEY: &str = "CHATTER_LLM_API_KEY";

/// Environment-variable fallback for the LLM response-cache file path.
/// Consulted only when `--llm-cache` is absent. Absent flag and env means
/// uncached (today's behavior).
const ENV_LLM_CACHE: &str = "CHATTER_LLM_CACHE";

/// All inputs to one holistic-LLM `chatter speaker-id` invocation.
///
/// Holistic mode produces a single LLM judgment per session and lands it in
/// the `--write-pending` file as a review-gated suggestion; it never writes
/// relabeled CHAT to `--output`. The LLM config fields mirror the `--llm-*`
/// flags; each missing flag falls back to the matching `CHATTER_LLM_*`
/// environment variable (endpoint and model are required after that
/// fallback; the API key stays optional).
///
/// Used by the `speaker-id` handler.
pub(crate) struct HolisticModeArgs<'a> {
    /// Donor input path, needed for session-ID derivation and messages.
    pub(crate) input: &'a Path,
    /// Already-loaded donor CHAT text (the caller's `fs::read_to_string`).
    pub(crate) input_content: &'a str,
    /// Anchor (child) speaker code; required in holistic mode.
    pub(crate) anchor: Option<&'a str>,
    /// Pending-file destination for the review-gated suggestion; required.
    pub(crate) write_pending_path: Option<&'a Path>,
    /// `--llm-endpoint` flag value (falls back to `CHATTER_LLM_ENDPOINT`).
    pub(crate) llm_endpoint: Option<&'a str>,
    /// `--llm-model` flag value (falls back to `CHATTER_LLM_MODEL`).
    pub(crate) llm_model: Option<&'a str>,
    /// `--llm-api-key` flag value (falls back to `CHATTER_LLM_API_KEY`).
    pub(crate) llm_api_key: Option<&'a str>,
    /// `--llm-timeout-secs` flag value; provider default when `None`.
    pub(crate) llm_timeout_secs: Option<u64>,
    /// `--llm-max-retries` flag value; provider default when `None`.
    pub(crate) llm_max_retries: Option<u32>,
    /// `--llm-cache` flag value (falls back to `CHATTER_LLM_CACHE`). Absent
    /// means uncached: every call is a live HTTP request.
    pub(crate) llm_cache_path: Option<&'a Path>,
    /// `--session-context` flag value (falls back to
    /// `CHATTER_SESSION_CONTEXT`). When neither names a file, context
    /// fields fall back to the donor's `@ID` age or unknown.
    pub(crate) session_context_path: Option<&'a Path>,
}

/// Holistic-LLM mode: build a deterministic judgment request from the donor,
/// ask the configured endpoint for one holistic judgment, and append the
/// result to `--write-pending` as an `engine = "llm"` review-gated entry.
///
/// Fail-loud contract (no silent fallback to the deterministic path):
/// - missing `--write-pending`: exit precondition failure (2).
/// - missing `--anchor`: exit precondition failure (2).
/// - missing endpoint or model after the `CHATTER_LLM_*` fallback: exit
///   precondition failure (2).
/// - donor parse/validate failure: exit input failure (1).
/// - LLM/provider runtime failure: exit input failure (1).
/// - judgment-to-pending consume failure (multiple adults, missing adult
///   role, self-contradictory merge): exit input failure (1), failing
///   closed rather than writing a misleading entry.
///
/// On success the suggestion is appended and the process exits 0 via a normal
/// return.
///
/// Invoked by the `speaker-id` handler for `--judgment holistic`.
pub(crate) fn run_holistic_mode(args: HolisticModeArgs<'_>) -> crate::exit_codes::CommandResult {
    let HolisticModeArgs {
        input,
        input_content,
        anchor,
        write_pending_path,
        llm_endpoint,
        llm_model,
        llm_api_key,
        llm_timeout_secs,
        llm_max_retries,
        llm_cache_path,
        session_context_path,
    } = args;

    // 1. Holistic mode is review-gated: its only output is a pending entry, so
    //    `--write-pending` is mandatory.
    let pending_path = match write_pending_path {
        Some(p) => p,
        None => {
            eprintln!(
                "Error: --judgment holistic requires --write-pending FILE (the holistic \
                 suggestion is review-gated and written there, not to --output)"
            );
            return Err(crate::exit_codes::ReportedFailure::Precondition.into());
        }
    };

    // 2. The anchor (child) speaker code identifies which donor speaker is the
    //    child; required to build the judgment request.
    let anchor = match anchor {
        Some(a) => a,
        None => {
            eprintln!("Error: --judgment holistic requires --anchor CODE (e.g. --anchor CHI)");
            return Err(crate::exit_codes::ReportedFailure::Precondition.into());
        }
    };
    let anchor_code = SpeakerCode::new(anchor);

    // 3. Resolve endpoint / model / api_key from flags, falling back to the
    //    CHATTER_LLM_* environment variables. NO silent fallback to the
    //    deterministic path: a missing endpoint or model is a hard error.
    let endpoint = resolve_required(llm_endpoint, ENV_LLM_ENDPOINT);
    let model = resolve_required(llm_model, ENV_LLM_MODEL);
    let (endpoint, model) = match (endpoint, model) {
        (Some(e), Some(m)) => (e, m),
        _ => {
            eprintln!(
                "Error: holistic mode requires --llm-endpoint and --llm-model (or \
                 CHATTER_LLM_ENDPOINT / CHATTER_LLM_MODEL)"
            );
            return Err(crate::exit_codes::ReportedFailure::Precondition.into());
        }
    };
    let api_key = llm_api_key
        .map(str::to_string)
        .or_else(|| std::env::var(ENV_LLM_API_KEY).ok());

    // 3b. Load the session-context file (flag, else CHATTER_SESSION_CONTEXT
    //     env var). A configured-but-malformed file exits here; no file at
    //     all means every context field resolves to @ID-age or unknown.
    let context_file = load_session_context(session_context_path)?;

    // 4. Parse + validate the donor, mirroring reference mode's donor handling.
    let options = ParseValidateOptions::default();
    let donor_chat = match parse_and_validate(input_content, options) {
        Ok(c) => c,
        Err(e) => {
            warn!("donor parse failed: {}", e);
            eprintln!("Error parsing donor: {}", e);
            if let Some(diagnostics) = e.diagnostics() {
                eprintln!(
                    "{}",
                    talkbank_model::ParseErrors::from(diagnostics.to_vec())
                );
            }
            return Err(crate::exit_codes::ReportedFailure::Input.into());
        }
    };

    // 5. Session ID: the donor file's basename stem (same as every other mode).
    let session_id = derive_session_id(input);

    // 6. Build the deterministic judgment request, with session-context
    //    record fields (sample type, declared roles, consent tier, age)
    //    when a context file is configured; age falls back to the donor's
    //    @ID header. Absent -> unknown.
    let ctx = session_context(context_file.as_ref(), &session_id, &donor_chat);
    let request = JudgmentRequest {
        session_id: SessionId(session_id.clone()),
        sample_type: ctx.sample_type,
        declared_roles: ctx.declared_roles,
        consent_tier: ctx.consent_tier,
        age_months: ctx.age_months,
        anchor: anchor_code.clone(),
        samples: sample_session(&donor_chat, &anchor_code, SampleBudget::default()),
    };

    // 7. Build the HTTP provider config; flags override the provider's built-in
    //    timeout / retry defaults only when supplied.
    let mut config = HttpProviderConfig::new(EndpointUrl(endpoint.clone()), ModelId(model.clone()));
    config.api_key = api_key.map(ApiKey::new);
    // Logging is off by default, and a retry can wait two minutes: say so.
    config.notify = |notice| eprintln!("Note: {notice}");
    if let Some(secs) = llm_timeout_secs {
        config.timeout = TimeoutSecs(secs);
    }
    if let Some(retries) = llm_max_retries {
        config.max_retries = RetryCount(retries);
    }

    // 7b. Optional response cache (flag, else CHATTER_LLM_CACHE env var).
    //     A configured-but-corrupt cache file is a hard error: fail closed
    //     rather than silently bypassing the cache the operator asked for.
    let provider = match resolve_cache_path(llm_cache_path, || {
        std::env::var_os(ENV_LLM_CACHE)
            .filter(|v| !v.is_empty())
            .map(std::path::PathBuf::from)
    }) {
        Some(cache_path) => match ResponseCache::open(CachePath(cache_path.clone())) {
            Ok(cache) => HttpJudgmentProvider::with_cache(config, cache),
            Err(e) => {
                eprintln!(
                    "Error: LLM response cache {} is unusable: {e}",
                    cache_path.display()
                );
                return Err(crate::exit_codes::ReportedFailure::Input.into());
            }
        },
        None => HttpJudgmentProvider::new(config),
    };

    // 8. Ask the endpoint for one holistic judgment. Any provider/transport/
    //    parse failure is fatal in this cut (no silent swallow).
    let judgment = match provider.judge(&request) {
        Ok(j) => j,
        Err(e) => {
            warn!("holistic judgment failed: {}", e);
            eprintln!("Error: holistic judgment failed: {}", e);
            return Err(crate::exit_codes::ReportedFailure::Input.into());
        }
    };

    // 9. Stamp model / endpoint / prompt-version provenance onto the entry.
    let meta = ProvenanceMeta {
        model: ModelId(model),
        endpoint: EndpointUrl(endpoint),
        prompt_version: PromptVersion(CURRENT_PROMPT_VERSION.to_string()),
    };

    // 10. Convert the judgment into a pending entry. A self-contradictory
    //     judgment (an adult without a role, a role for a non-adult, or a
    //     merge with no adult) was already refused as a malformed response
    //     in step 8, so this conversion cannot fail.
    let entry = judgment_to_pending(
        &session_id,
        &judgment,
        &meta,
        talkbank_transform::recorded_time::RecordedTime::now(),
    );

    // 11. Append the review-gated suggestion to the pending file and report.
    append_pending_entry(pending_path, entry)?;
    info!(
        "holistic suggestion for session {} written to {}",
        session_id,
        pending_path.display()
    );
    outln!(
        "Wrote holistic speaker-id suggestion for session {} to {}",
        session_id,
        pending_path.display()
    );
    Ok(())
}

/// Resolve a required LLM config value: the flag value if present, else the
/// named environment variable. Returns `None` only when both are absent (the
/// caller turns that into a fail-loud precondition error). Empty-string
/// values (flag or env) are rejected as missing so a blank `--llm-endpoint`
/// cannot masquerade as configured.
fn resolve_required(flag: Option<&str>, env_var: &str) -> Option<String> {
    flag.map(str::to_string)
        .or_else(|| std::env::var(env_var).ok())
        .filter(|s| !s.trim().is_empty())
}

/// Resolve the optional LLM response-cache path: the flag value if present,
/// else the named environment variable. `None` when neither names a file
/// (uncached, today's behavior unchanged). Empty-string env values are
/// rejected as unset, mirroring [`resolve_required`].
fn resolve_cache_path(
    flag: Option<&Path>,
    environment: impl FnOnce() -> Option<std::path::PathBuf>,
) -> Option<std::path::PathBuf> {
    flag.map(Path::to_path_buf).or_else(environment)
}

#[cfg(test)]
mod tests {
    use super::*;

    ///
    /// Guards: explicit cache path wins without consulting environment
    /// Kind: policy
    /// Not a type: Optional cache selection consumes a lazy FnOnce environment observation, so an
    ///   explicit flag never observes ambient fallback state. Precedence and lazy effect
    ///   suppression are command policy, exercised by a failing fallback double.
    /// State: none
    /// Concurrency: none
    #[test]
    fn llm_cache_flag_wins_over_absent_env() {
        let flag = Path::new("/tmp/from-flag.json");
        assert_eq!(
            resolve_cache_path(Some(flag), || panic!(
                "explicit flag must not observe environment"
            )),
            Some(flag.to_path_buf())
        );
    }

    ///
    /// Guards: absent flag uses the supplied environment path or genuine absence
    /// Kind: policy
    /// Not a type: Optional cache selection consumes a lazy FnOnce environment observation, so an
    ///   explicit flag never observes ambient fallback state. Fallback selection semantics remain a
    ///   policy over an admitted optional path.
    /// State: none
    /// Concurrency: none
    #[test]
    fn llm_cache_absent_flag_and_env_resolves_to_none() {
        assert_eq!(resolve_cache_path(None, || None), None);
        assert_eq!(
            resolve_cache_path(None, || Some("from-env.json".into())),
            Some("from-env.json".into())
        );
    }
}

//! `chatter adjudicate`, apply operator decisions to pending
//! adjudications, write resolved entries to the override file.
//!
//! Thin CLI shim around `talkbank_transform::adjudication`. The
//! scripted-TOML format and the `--interactive` terminal prompter
//! are the operator-facing seams; everything else is library code
//! with its own test coverage.

use std::collections::BTreeMap;
use std::io::{BufRead, IsTerminal, Write};
use std::path::Path;

use tracing::{Level, info, span, warn};

mod paths;
use paths::AdjudicationPaths;

use crate::exit_codes::ReportedFailure;

use talkbank_transform::adjudication::{
    AdjudicationError, OperatorDecision, PendingAdjudications, PendingEntry, PendingKindData,
    Prompter, ScriptedPrompter, run_adjudication,
};
use talkbank_transform::speaker_id::{InsertedRoleSpec, OverrideFile, SpeakerAction};

/// The source of operator decisions; absence and conflicting sources cannot occur.
pub enum ReviewSource<'a> {
    Scripted(&'a Path),
    Interactive,
}

/// Top-level entry for `chatter adjudicate`.
///
/// Exit-code contract (matches `adjudication-workflow.md`):
/// - 0: all pending entries decided; both files rewritten on disk.
/// - 1: aliased file roles, or I/O/TOML error on one of the three files.
/// - 2: operator-supplied decision rejected, or mode required and
///   neither `--scripted` nor `--interactive` supplied.
pub fn run_adjudicate(
    pending_path: &Path,
    override_path: &Path,
    source: ReviewSource<'_>,
    operator: &str,
) -> crate::exit_codes::CommandResult {
    let _span = span!(
        Level::INFO,
        "chatter_adjudicate",
        pending = %pending_path.display(),
    )
    .entered();

    let scripted_path = match source {
        ReviewSource::Scripted(path) => Some(path),
        ReviewSource::Interactive => None,
    };
    let paths = match AdjudicationPaths::admit(pending_path, override_path, scripted_path) {
        Ok(paths) => paths,
        Err(error) => {
            eprintln!("Error: {error}");
            return Err(crate::exit_codes::ReportedFailure::Input.into());
        }
    };
    let prompter = match source {
        ReviewSource::Scripted(path) => CommandPrompter::Scripted(
            ScriptedPrompter::read_toml(path)
                .map_err(|error| report_adjudication_failure(path, "scripted-decisions", error))?,
        ),
        ReviewSource::Interactive => {
            if !std::io::stdin().is_terminal() || !std::io::stderr().is_terminal() {
                eprintln!(
                    "Error: interactive review requires a terminal; use review scripted for automation"
                );
                return Err(crate::exit_codes::ReportedFailure::Precondition.into());
            }
            CommandPrompter::Terminal(TerminalPrompter)
        }
    };
    run_admitted(paths, prompter, operator)?;
    Ok(())
}

fn run_admitted(
    paths: AdjudicationPaths<'_>,
    prompter: CommandPrompter,
    operator: &str,
) -> crate::exit_codes::CommandResult {
    let pending_path = paths.pending();
    let override_path = paths.overrides();
    let mut pending = match PendingAdjudications::read(pending_path) {
        Ok(p) => p,
        Err(e) => {
            return Err(report_adjudication_failure(
                pending_path,
                "pending-adjudications",
                e,
            ));
        }
    };
    let mut overrides = match OverrideFile::read_or_default(override_path) {
        Ok(o) => o,
        Err(e) => {
            warn!(
                "failed to read override-file {}: {}",
                override_path.display(),
                e
            );
            eprintln!("Error: override-file {}: {}", override_path.display(), e);
            return Err(crate::exit_codes::ReportedFailure::Input.into());
        }
    };

    let outcome =
        match run_adjudication(&mut pending, &mut overrides, prompter, operator.to_owned()) {
            Ok(o) => o,
            Err(e) => return Err(report_adjudication_failure(pending_path, "adjudication", e)),
        };
    info!("resolved {} adjudication(s)", outcome.resolved_count());

    if let Err(error) = paths.publish(&pending, &overrides) {
        warn!("failed to publish adjudication: {error}");
        eprintln!("Error: {error}");
        return Err(crate::exit_codes::ReportedFailure::Input.into());
    }
    Ok(())
}

/// The selected input source is consumed when adjudication finishes.
enum CommandPrompter {
    Terminal(TerminalPrompter),
    Scripted(ScriptedPrompter),
}

impl Prompter for CommandPrompter {
    fn ask(&mut self, entry: &PendingEntry) -> Result<OperatorDecision, AdjudicationError> {
        match self {
            Self::Terminal(prompter) => prompter.ask(entry),
            Self::Scripted(prompter) => prompter.ask(entry),
        }
    }

    fn finish(self) -> Result<(), AdjudicationError> {
        match self {
            Self::Terminal(prompter) => prompter.finish(),
            Self::Scripted(prompter) => prompter.finish(),
        }
    }
}

/// `Prompter` implementation that reads one line per pending entry
/// from stdin. The terminal layer is intentionally dumb: it
/// `Display`-formats the pending entry's context to stdout, reads
/// the operator's response, and parses it into an
/// [`OperatorDecision`]. No business logic; per the design doc, all
/// apply-logic lives in the adjudication core, not the UI.
///
/// Supports `accept` / `a` (accept the suggestion), `choose
/// SPK:CODE:TAG ...` (operator-picked mapping), and `override
/// SPK:CODE:TAG ... SPK=action ...` (full mapping plus per-speaker
/// actions), each with an optional trailing note. Future extensions
/// (`defer` / `skip`) ride the same trait.
struct TerminalPrompter;

impl Prompter for TerminalPrompter {
    fn finish(self) -> Result<(), AdjudicationError> {
        Ok(())
    }

    fn ask(&mut self, entry: &PendingEntry) -> Result<OperatorDecision, AdjudicationError> {
        let stdout = std::io::stdout();
        let mut out = stdout.lock();
        writeln!(out, "─────────────────────────────────────────────")?;
        writeln!(out, "Session: {}", entry.session_id)?;
        writeln!(out, "Kind: {:?}", entry.kind())?;
        match &entry.data {
            PendingKindData::SpeakerIdLowConfidence { suggested } => {
                writeln!(
                    out,
                    "Suggested mapping (the algorithm would have applied this):"
                )?;
                for (spk, action) in &suggested.mapping {
                    writeln!(out, "  {spk} = {action:?}")?;
                }
                writeln!(out, "Suggested roles:")?;
                for (spk, role) in &suggested.adult_roles {
                    match &role.specific_role {
                        Some(label) => {
                            writeln!(out, "  {spk} -> {} ({label}, {})", role.code, role.tag)?
                        }
                        None => writeln!(out, "  {spk} -> {} ({})", role.code, role.tag)?,
                    }
                }
            }
            PendingKindData::ParentRoleLookup {
                donor_speaker,
                speaker_mapping,
            } => {
                writeln!(
                    out,
                    "Parent-role lookup: donor speaker {donor_speaker:?} needs a role tag (MOT/FAT/etc.)"
                )?;
                writeln!(out, "Pre-recorded speaker mapping:")?;
                for (spk, action) in speaker_mapping {
                    writeln!(out, "  {spk} = {action:?}")?;
                }
            }
            PendingKindData::SanityScanMisclassification { suggested, reason } => {
                writeln!(out, "Sanity-scan flagged this session, reason:")?;
                writeln!(out, "  {reason}")?;
                writeln!(out, "Scan's suggested corrected mapping:")?;
                for (spk, action) in &suggested.mapping {
                    writeln!(out, "  {spk} = {action:?}")?;
                }
                writeln!(out, "Suggested roles:")?;
                for (spk, role) in &suggested.adult_roles {
                    match &role.specific_role {
                        Some(label) => {
                            writeln!(out, "  {spk} -> {} ({label}, {})", role.code, role.tag)?
                        }
                        None => writeln!(out, "  {spk} -> {} ({})", role.code, role.tag)?,
                    }
                }
            }
        }
        if let (Some(margin), Some(threshold)) = (entry.margin, entry.threshold_used) {
            writeln!(out, "Margin: {margin:.2}× (threshold {threshold:.2}×)")?;
        }
        if !entry.scores.is_empty() {
            writeln!(out, "Per-speaker Jaccard scores:")?;
            for (spk, score) in &entry.scores {
                writeln!(out, "  {spk} = {score:.4}")?;
            }
        }
        // Kind-specific prompt syntax, different decisions are valid
        // for different kinds.
        let prompt_hint = match &entry.data {
            PendingKindData::SpeakerIdLowConfidence { .. } => {
                "Decision [accept | override SPK:CODE:TAG [SPK:CODE:TAG ...] SPK=action [SPK=action ...] [note...]]: "
            }
            PendingKindData::ParentRoleLookup { .. } => {
                "Decision [choose SPK:CODE:TAG [SPK:CODE:TAG ...] [note...]]: "
            }
            // Sanity-scan accepts the same decisions as
            // speaker-id-low-confidence: `accept` the scan's
            // suggested swap, or `override` with the operator's own.
            PendingKindData::SanityScanMisclassification { .. } => {
                "Decision [accept | override SPK:CODE:TAG [SPK:CODE:TAG ...] SPK=action [SPK=action ...] [note...]]: "
            }
        };
        write!(out, "{prompt_hint}")?;
        out.flush()?;
        drop(out);

        let stdin = std::io::stdin();
        let mut line = String::new();
        stdin.lock().read_line(&mut line)?;
        let trimmed = line.trim();
        parse_operator_response(trimmed, entry)
    }
}

/// Parse one operator-response line into an [`OperatorDecision`].
/// Whitespace-tokenize first; the leading keyword selects the
/// decision variant. CODE and TAG tokens are preserved
/// case-sensitively (unlike the keyword); everything after them is
/// the optional note.
fn parse_operator_response(
    line: &str,
    entry: &PendingEntry,
) -> Result<OperatorDecision, AdjudicationError> {
    let tokens: Vec<&str> = line.split_whitespace().collect();
    let keyword = tokens.first().map(|t| t.to_ascii_lowercase());
    match keyword.as_deref() {
        Some("a" | "accept" | "accept-suggested") => {
            Ok(OperatorDecision::AcceptSuggested { note: None })
        }
        Some("choose") => match tokens.as_slice() {
            [_, rest @ ..] if !rest.is_empty() => {
                let (adult_roles, note_start) = parse_role_groups(rest, entry)?;
                let note = if note_start >= rest.len() {
                    None
                } else {
                    Some(rest[note_start..].join(" "))
                };
                Ok(OperatorDecision::ChooseRole { adult_roles, note })
            }
            _ => Err(AdjudicationError::PrompterFailed {
                session_id: entry.session_id.clone(),
                detail: "choose decision requires at least one SPK:CODE:TAG group (e.g., \"choose PAR1:MOT:Mother\")".to_string(),
            }),
        },
        Some("override") => parse_override_mapping(&tokens, entry),
        Some(_) | None => Err(AdjudicationError::PrompterFailed {
            session_id: entry.session_id.clone(),
            detail: format!(
                "unrecognized operator input {line:?}; supported: \"accept\" / \"a\" / \"choose SPK:CODE:TAG [SPK:CODE:TAG ...] [note...]\" / \"override SPK:CODE:TAG [SPK:CODE:TAG ...] SPK=action [SPK=action ...] [note...]\""
            ),
        }),
    }
}

/// Parse a run of leading `SPK:CODE:TAG` tokens into an `adult_roles`
/// map, stopping at the first token that doesn't match that shape (the
/// caller treats everything from there on as the optional trailing
/// note or the assignment list). Returns the map and the index into
/// `tokens` where parsing stopped.
fn parse_role_groups(
    tokens: &[&str],
    entry: &PendingEntry,
) -> Result<(BTreeMap<String, InsertedRoleSpec>, usize), AdjudicationError> {
    let mut adult_roles: BTreeMap<String, InsertedRoleSpec> = BTreeMap::new();
    let mut i = 0;
    while i < tokens.len() {
        let parts: Vec<&str> = tokens[i].splitn(3, ':').collect();
        match parts.as_slice() {
            [spk, code, tag] if !spk.is_empty() && !code.is_empty() && !tag.is_empty() => {
                // A group of this shape names a role, so a name outside
                // CHAT's vocabulary is refused here, not taken for a note.
                let tag = tag
                    .parse::<talkbank_model::StandardRole>()
                    .map_err(|refusal| AdjudicationError::PrompterFailed {
                        session_id: entry.session_id.clone(),
                        detail: format!("{refusal} (in {:?})", tokens[i]),
                    })?;
                adult_roles.insert(
                    (*spk).to_string(),
                    InsertedRoleSpec {
                        code: (*code).to_string(),
                        tag,
                        specific_role: None,
                    },
                );
                i += 1;
            }
            _ => break,
        }
    }
    if adult_roles.is_empty() {
        return Err(AdjudicationError::PrompterFailed {
            session_id: entry.session_id.clone(),
            detail: "expected at least one SPK:CODE:TAG group (e.g., PAR1:INV:Investigator)"
                .to_string(),
        });
    }
    Ok((adult_roles, i))
}

/// Parse `override SPK:CODE:TAG [SPK:CODE:TAG ...] SPK=action
/// [SPK=action ...] [note...]` into [`OperatorDecision::OverrideMapping`].
/// A run of leading `SPK:CODE:TAG` groups supplies the per-speaker
/// roles; the `SPK=action` assignment list follows and is consumed
/// greedily; the first non-assignment token starts the optional
/// trailing note.
fn parse_override_mapping(
    tokens: &[&str],
    entry: &PendingEntry,
) -> Result<OperatorDecision, AdjudicationError> {
    let [_, rest @ ..] = tokens else {
        return Err(AdjudicationError::PrompterFailed {
            session_id: entry.session_id.clone(),
            detail: "override decision requires at least one SPK:CODE:TAG group (e.g., \"override PAR1:INV:Investigator PAR0=drop\")".to_string(),
        });
    };
    let (adult_roles, role_end) = parse_role_groups(rest, entry)?;
    let assignment_and_note = &rest[role_end..];

    let mut mapping: BTreeMap<String, SpeakerAction> = BTreeMap::new();
    let mut split_idx = assignment_and_note.len();
    for (i, token) in assignment_and_note.iter().enumerate() {
        match parse_speaker_assignment(token) {
            AssignmentParse::Valid(spk, action) => {
                mapping.insert(spk, action);
            }
            AssignmentParse::Malformed => {
                // The token has an `=` (looks like an assignment)
                // but the action keyword is unrecognized. Surfacing
                // this as an error, rather than silently demoting
                // to note text, prevents the operator's
                // intended mapping from being lost to a typo.
                return Err(AdjudicationError::PrompterFailed {
                    session_id: entry.session_id.clone(),
                    detail: format!(
                        "malformed assignment {token:?}; expected SPK=rename or SPK=drop"
                    ),
                });
            }
            AssignmentParse::NotAnAssignment => {
                split_idx = i;
                break;
            }
        }
    }
    if mapping.is_empty() {
        return Err(AdjudicationError::PrompterFailed {
            session_id: entry.session_id.clone(),
            detail:
                "override decision requires at least one SPK=action assignment (e.g., PAR0=rename)"
                    .to_string(),
        });
    }
    let note_words = &assignment_and_note[split_idx..];
    let note = if note_words.is_empty() {
        None
    } else {
        Some(note_words.join(" "))
    };

    Ok(OperatorDecision::OverrideMapping {
        mapping,
        adult_roles,
        note,
    })
}

/// Outcome of parsing one token of the override-mapping
/// assignment list. The three-arm split (rather than `Option`)
/// lets the caller distinguish a typo'd-action token (`PAR0=dropp`)
/// from a not-an-assignment token (`audio`), the typo is a hard
/// error, the latter starts the trailing note.
enum AssignmentParse {
    /// Token parsed as a valid `SPK=action` assignment.
    Valid(String, SpeakerAction),
    /// Token has `=` (looks like an assignment) but the action
    /// keyword is unrecognized, or the SPK token is empty.
    Malformed,
    /// Token has no `=`, caller treats this as the first note
    /// word.
    NotAnAssignment,
}

/// Parse one `SPK=action` token into an [`AssignmentParse`].
fn parse_speaker_assignment(token: &str) -> AssignmentParse {
    let Some((spk, action)) = token.split_once('=') else {
        return AssignmentParse::NotAnAssignment;
    };
    if spk.is_empty() {
        return AssignmentParse::Malformed;
    }
    match action.to_ascii_lowercase().as_str() {
        "rename" => AssignmentParse::Valid(spk.to_string(), SpeakerAction::Rename),
        "drop" => AssignmentParse::Valid(spk.to_string(), SpeakerAction::Drop),
        _ => AssignmentParse::Malformed,
    }
}

/// Render an `AdjudicationError` to stderr and exit with the
/// contract-defined code. `Io` / `Toml` exit 1 (file-level issues),
/// Prompt, decision-kind, and mapping refusals exit 2 (operator-supplied
/// decision rejected).
fn report_adjudication_failure(
    path: &Path,
    label: &str,
    e: AdjudicationError,
) -> crate::exit_codes::CommandStop {
    warn!("adjudication failed on {} {}: {}", label, path.display(), e);
    eprintln!("Error: {} {}: {}", label, path.display(), e);
    let code = match e {
        AdjudicationError::FileIo { .. }
        | AdjudicationError::TerminalIo(_)
        | AdjudicationError::Toml(_)
        | AdjudicationError::UnsupportedSchemaVersion { .. } => ReportedFailure::Input,
        AdjudicationError::UnconsumedScriptedDecision { .. }
        | AdjudicationError::PrompterFailed { .. }
        | AdjudicationError::DecisionKindMismatch { .. }
        | AdjudicationError::InvalidDecisionMapping { .. } => ReportedFailure::Precondition,
    };
    crate::exit_codes::CommandStop::Reported(code)
}

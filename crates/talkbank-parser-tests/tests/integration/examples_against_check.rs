//! Every committed example held to the newest real CLAN CHECK, in both
//! directions, in one CHECK pass (`just examples-check`).
//!
//! CHECK is not authoritative, but it is the first approximation every change
//! is held to. Each example falls into one [`Standing`], decided by an
//! exhaustive match over three facts: Chatter's verdict (read from its own
//! run, never from the page's claim), CHECK's verdict, and what
//! `spec/check-divergences.toml` records for the example.
//!
//! - Chatter accepting what CHECK rejects is the worst direction (accepting
//!   invalid CHAT), so it must carry a reason under `[[divergence]]`.
//! - Chatter rejecting what CHECK accepts is allowed, since Chatter may be
//!   stricter, but each stricter choice needs the maintainer's ruling under
//!   `[[stricter]]`. The examples that had no ruling when this direction was
//!   first enforced are listed in `spec/check-stricter-baseline.txt`, a
//!   ratchet that only shrinks: a new unruled example fails, and so does a
//!   listed one that is no longer an unruled stricter example.
//!
//! ```mermaid
//! flowchart LR
//!     run[Chatter run] --> chatter[ChatterVerdict]
//!     check[CLAN CHECK] --> checkv[CheckVerdict]
//!     toml[check-divergences.toml] --> recorded[Recorded]
//!     chatter & checkv & recorded --> standing[Standing]
//!     standing -->|UnruledStricter| ratchet[baseline ratchet]
//!     standing -->|UnrecordedAcceptance or StaleRecord| problem[problem]
//! ```

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write as _;
use std::path::{Path, PathBuf};

use talkbank_model::{ErrorCode, ParserKind};
use talkbank_parser_tests::example_claims::{Claim, ExampleName, Reported};
use talkbank_parser_tests::repo_paths::workspace_root;
use talkbank_spec_vocabulary::rule_profile::RuleProfile;

/// The recorded departures from CHECK, relative to the repository root.
const DIVERGENCES: &str = "spec/check-divergences.toml";

/// The unruled stricter-than-CHECK examples, relative to the repository root.
const BASELINE: &str = "spec/check-stricter-baseline.txt";

/// The environment variable that selects [`BaselineMode`].
const BASELINE_MODE_VARIABLE: &str = "CHATTER_STRICTER_BASELINE";

/// A recorded reason, refused when blank where the file is read, so no reader
/// re-checks it.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(try_from = "String")]
struct Reason(String);

impl TryFrom<String> for Reason {
    type Error = &'static str;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        match text.trim().is_empty() {
            true => Err("a recorded divergence needs a reason: the ruling or the parity entry"),
            false => Ok(Self(text)),
        }
    }
}

impl std::fmt::Display for Reason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// One entry of `spec/check-divergences.toml`, in either table.
#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct RecordedEntry {
    /// The example, relative to `spec/`.
    example: ExampleName,
    /// The ruling, or the CHECK parity manifest entry, that decides it.
    reason: Reason,
}

/// The divergence file: one table per direction.
#[derive(Debug, Default, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct DivergenceFile {
    /// Examples Chatter accepts although CHECK rejects them.
    #[serde(default)]
    divergence: Vec<RecordedEntry>,
    /// Examples Chatter rejects although CHECK accepts them, by ruling.
    #[serde(default)]
    stricter: Vec<RecordedEntry>,
}

/// What `spec/check-divergences.toml` records for one example: the
/// direction in which Chatter departs from CHECK, and why.
#[derive(Debug)]
enum Recorded {
    /// `[[divergence]]`: Chatter accepts it although CHECK rejects it.
    Acceptance(Reason),
    /// `[[stricter]]`: Chatter rejects it although CHECK accepts it.
    Stricter(Reason),
}

/// Read the divergence file into one record per example, refusing an example
/// recorded twice (in one table or across both).
fn recorded_divergences(root: &Path) -> Result<BTreeMap<ExampleName, Recorded>, String> {
    let path = root.join(DIVERGENCES);
    let text = std::fs::read_to_string(&path).map_err(|error| format!("{DIVERGENCES}: {error}"))?;
    let parsed: DivergenceFile =
        toml::from_str(&text).map_err(|error| format!("{DIVERGENCES}: {error}"))?;
    let acceptances = parsed
        .divergence
        .into_iter()
        .map(|entry| (entry.example, Recorded::Acceptance(entry.reason)));
    let stricter = parsed
        .stricter
        .into_iter()
        .map(|entry| (entry.example, Recorded::Stricter(entry.reason)));
    let mut recorded = BTreeMap::new();
    for (example, record) in acceptances.chain(stricter) {
        let display = example.display().to_string();
        if recorded.insert(example, record).is_some() {
            return Err(format!("{DIVERGENCES}: {display} is recorded twice"));
        }
    }
    Ok(recorded)
}

/// Chatter's verdict on an example, read from its own run.
#[derive(Debug)]
enum ChatterVerdict {
    /// No error-severity diagnostic.
    Accepts,
    /// At least one error. `code` is what the example is rejected for: the
    /// first invalidating code its page claims, or, where the page claims
    /// none, the first error Chatter reported.
    Rejects { code: ErrorCode },
}

impl ChatterVerdict {
    /// The verdict `reports` amount to for an example claiming `claim`.
    fn of(claim: &Claim, reports: &[Reported]) -> Self {
        let Some(first_error) = reports.iter().find(|report| report.is_error()) else {
            return Self::Accepts;
        };
        let claimed = claim
            .decided()
            .find(|decided| decided.invalidates())
            .map(|decided| decided.code);
        Self::Rejects {
            code: claimed.unwrap_or(first_error.code),
        }
    }
}

/// CLAN CHECK's verdict on an example.
#[derive(Debug)]
enum CheckVerdict {
    /// "ALL FILES CHECKED OUT OK!"
    Accepts,
    /// Anything else, with the CHECK error numbers it printed.
    Rejects { emitted: Vec<u16> },
}

impl From<crate::check_validity_parity::CheckObservation> for CheckVerdict {
    fn from(observation: crate::check_validity_parity::CheckObservation) -> Self {
        match observation.accepted() {
            true => Self::Accepts,
            false => Self::Rejects {
                emitted: observation.emitted().to_vec(),
            },
        }
    }
}

/// Where one example stands against CHECK. The variants are closed: every
/// combination of the three facts lands in exactly one.
#[derive(Debug)]
enum Standing {
    /// Chatter and CHECK reach the same verdict, and nothing is recorded.
    Agree,
    /// Chatter accepts what CHECK rejects, for the recorded reason.
    RecordedAcceptance,
    /// Chatter rejects what CHECK accepts, by the recorded ruling.
    RecordedStricter,
    /// Chatter rejects what CHECK accepts (`code`, see
    /// [`ChatterVerdict::Rejects`]) and no ruling is recorded: allowed only
    /// while the baseline lists it.
    UnruledStricter { code: ErrorCode },
    /// Chatter accepts what CHECK rejects and no reason is recorded: always a
    /// problem.
    UnrecordedAcceptance { emitted: Vec<u16> },
    /// A record for a departure the run does not show: always a problem.
    StaleRecord(Recorded),
}

impl Standing {
    /// Classify one example. Exhaustive, with no catch-all, so a new verdict
    /// or record kind fails to compile here rather than falling through.
    fn classify(chatter: ChatterVerdict, check: CheckVerdict, recorded: Option<Recorded>) -> Self {
        use ChatterVerdict as Chatter;
        use CheckVerdict as Check;
        match (chatter, check, recorded) {
            (Chatter::Accepts, Check::Accepts, None)
            | (Chatter::Rejects { .. }, Check::Rejects { .. }, None) => Self::Agree,
            (Chatter::Accepts, Check::Rejects { .. }, Some(Recorded::Acceptance(_))) => {
                Self::RecordedAcceptance
            }
            (Chatter::Rejects { .. }, Check::Accepts, Some(Recorded::Stricter(_))) => {
                Self::RecordedStricter
            }
            (Chatter::Rejects { code }, Check::Accepts, None) => Self::UnruledStricter { code },
            (Chatter::Accepts, Check::Rejects { emitted }, None) => {
                Self::UnrecordedAcceptance { emitted }
            }
            (Chatter::Accepts, Check::Accepts, Some(record))
            | (Chatter::Rejects { .. }, Check::Rejects { .. }, Some(record))
            | (Chatter::Accepts, Check::Rejects { .. }, Some(record @ Recorded::Stricter(_)))
            | (Chatter::Rejects { .. }, Check::Accepts, Some(record @ Recorded::Acceptance(_))) => {
                Self::StaleRecord(record)
            }
        }
    }
}

/// What the run learned about one example.
#[derive(Debug)]
enum Judgement {
    /// Chatter reached a verdict and CHECK ran.
    Judged(Standing),
    /// Chatter reached no verdict; already a problem, and its baseline line,
    /// if any, is neither kept nor dropped on this run.
    Unjudged,
}

/// What the run does with the baseline, chosen by
/// [`BASELINE_MODE_VARIABLE`]; an unknown value is refused.
#[derive(Debug, Clone, Copy)]
enum BaselineMode {
    /// Unset: a stale line fails, and the file must be in the written form.
    Hold,
    /// `shrink`: rewrite the file from the lines that still hold, dropping
    /// stale ones. Never adds a line.
    Shrink,
}

impl BaselineMode {
    fn from_environment() -> Result<Self, String> {
        match std::env::var(BASELINE_MODE_VARIABLE).as_deref() {
            Err(std::env::VarError::NotPresent) => Ok(Self::Hold),
            Ok("shrink") => Ok(Self::Shrink),
            Ok(other) => Err(format!(
                "{BASELINE_MODE_VARIABLE}={other:?}: the only value is `shrink`"
            )),
            Err(std::env::VarError::NotUnicode(_)) => Err(format!(
                "{BASELINE_MODE_VARIABLE} is not Unicode; the only value is `shrink`"
            )),
        }
    }
}

/// The baseline's fixed header; the summary table and the grouped lines
/// follow it, written by [`render_baseline`].
const BASELINE_HEADER: &str = "\
# Error examples Chatter rejects although CLAN CHECK accepts them, with no
# recorded ruling: the inventory of unruled stricter-than-CHECK choices.
#
# Chatter may be stricter than CHECK, but each stricter choice needs the
# maintainer's ruling with its reason, recorded under [[stricter]] in
# spec/check-divergences.toml. `just examples-check` classifies every example
# in the same CHECK pass that holds Chatter's acceptances to CHECK.
#
# THIS LIST IS A RATCHET THAT ONLY SHRINKS. An example Chatter rejects and
# CHECK accepts that is neither recorded nor listed here fails the check, and
# so does a listed example whose ruling is now recorded, that CHECK now
# rejects, that Chatter now accepts, or that is no longer an example. Never
# add a line: record the ruling, or make the example one CHECK rejects too.
#
# The harness writes this file. To drop stale lines, run
# `CHATTER_STRICTER_BASELINE=shrink just examples-check`, which rewrites it
# from the lines that still hold and never adds one.
#
# One example per line, named relative to spec/, grouped under the code it is
# rejected for: the first invalidating code its page claims, or, where the page
# claims none, the first error Chatter reports.
#
";

/// Read the baseline's example names, refusing a malformed or repeated line.
fn read_baseline(text: &str) -> Result<BTreeSet<ExampleName>, String> {
    let mut listed = BTreeSet::new();
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let name = ExampleName::parse(line)
            .map_err(|error| format!("{BASELINE}:{}: {error}", index + 1))?;
        if !listed.insert(name) {
            return Err(format!("{BASELINE}:{}: {line} is listed twice", index + 1));
        }
    }
    Ok(listed)
}

/// The baseline file for `entries`: the header, the count per code, then the
/// examples grouped by code, codes and names in order.
fn render_baseline(entries: &BTreeMap<ExampleName, ErrorCode>) -> String {
    let mut groups: BTreeMap<&'static str, Vec<&ExampleName>> = BTreeMap::new();
    for (name, code) in entries {
        groups.entry(code.as_str()).or_default().push(name);
    }
    let mut text = String::from(BASELINE_HEADER);
    text.push_str("# Code   Examples\n");
    for (code, names) in &groups {
        text.push_str(&format!("# {code:<6} {:>8}\n", names.len()));
    }
    text.push_str(&format!("# {:<6} {:>8}\n", "Total", entries.len()));
    for (code, names) in &groups {
        text.push_str(&format!("\n# {code}\n"));
        for name in names {
            text.push_str(&format!("{name}\n"));
        }
    }
    text
}

/// Write `text` over `path` through a temporary file in the same directory.
fn replace_file(path: &Path, text: &str) -> Result<(), String> {
    let directory = path.parent().ok_or("the baseline has a directory")?;
    let mut file = tempfile::NamedTempFile::new_in(directory).map_err(|error| error.to_string())?;
    file.write_all(text.as_bytes())
        .map_err(|error| error.to_string())?;
    file.persist(path).map_err(|error| error.to_string())?;
    Ok(())
}

/// Every example agrees with CLAN CHECK, or departs from it only as recorded.
/// Guards: For each example, Chatter's own run verdict (not the page's claim)
///   and the newest real CLAN CHECK's verdict agree, or the departure is
///   recorded in `spec/check-divergences.toml`: an acceptance CHECK disputes
///   under `[[divergence]]`, a stricter rejection under `[[stricter]]`. A
///   stricter rejection with no ruling passes only while
///   `spec/check-stricter-baseline.txt` lists it; an unlisted one fails, and so
///   does a listed example that is ruled, agreed on, accepted or gone, and a
///   record the run does not bear out. The baseline must be in the form the
///   harness writes, so its per-code summary is true.
/// Kind: contract
/// Not a type: What an external CLAN release decides about committed bytes is
///   observable only by running it. The three facts meet in the closed
///   `Standing` match and blank reasons are refused by `Reason` when the file
///   is read; whether CHECK still agrees is a fact about running it.
/// State: [example-specification-files] plus the external CLAN executable and
///   wrapper named by CHATTER_CLAN_RUN; with CHATTER_STRICTER_BASELINE=shrink
///   it also rewrites spec/check-stricter-baseline.txt, through a temporary
///   file in spec/ renamed over it.
/// Concurrency: [example-specification-runs]
#[test]
#[ignore = "requires real CLAN CHECK via CHATTER_CLAN_RUN; run with `just examples-check`"]
fn every_example_agrees_with_check_or_records_why() -> Result<(), String> {
    let wrapper = std::env::var_os("CHATTER_CLAN_RUN").ok_or_else(|| {
        "CHATTER_CLAN_RUN must name the file-mode CLAN CHECK wrapper; CHECK is the first \
         approximation every example is held to"
            .to_owned()
    })?;
    let mode = BaselineMode::from_environment()?;
    let root = workspace_root();
    let mut recorded = recorded_divergences(root)?;
    let baseline_path = root.join(BASELINE);
    let baseline_text =
        std::fs::read_to_string(&baseline_path).map_err(|error| format!("{BASELINE}: {error}"))?;
    let listed = read_baseline(&baseline_text)?;

    // CHECK, too, reads a transcript-named example under its name.
    let named_scratch = tempfile::tempdir().map_err(|error| error.to_string())?;
    let examples = talkbank_parser_tests::example_claims::every_committed_example()
        .map_err(|error| error.to_string())?;
    let files = examples
        .iter()
        .map(|example| {
            Ok((
                example
                    .example()
                    .subject(
                        &example
                            .page()
                            .as_rel_path()
                            .on_disk_under(named_scratch.path()),
                    )
                    .map_err(|error| error.to_string())?,
                example.profile(),
            ))
        })
        .collect::<Result<Vec<(PathBuf, RuleProfile)>, String>>()?;
    // Whether Chatter accepts each file is read from Chatter's own verdict on
    // it, not from the page's claim: the claim is what the harness holds
    // Chatter to, and a CHECK comparison against the claim would agree with a
    // Chatter that wrongly accepts.
    let verdicts = crate::example_specification::run_by_profile(&files, ParserKind::TreeSitter);

    let mut problems = Vec::new();
    let mut judgements: BTreeMap<ExampleName, Judgement> = BTreeMap::new();
    for (example, (file, _)) in examples.iter().zip(&files) {
        let named = example.name();
        let chatter = match verdicts.get(file) {
            Some(Ok(reports)) => ChatterVerdict::of(example.example().claim(), reports),
            Some(Err(no_verdict)) => {
                problems.push(format!(
                    "{}: Chatter reached no verdict: {no_verdict}",
                    named.display()
                ));
                judgements.insert(named.clone(), Judgement::Unjudged);
                continue;
            }
            None => {
                problems.push(format!(
                    "{}: the runner reported no result for it",
                    named.display()
                ));
                judgements.insert(named.clone(), Judgement::Unjudged);
                continue;
            }
        };
        let check: CheckVerdict = crate::check_validity_parity::run_check_on(&wrapper, &[], file)
            .map_err(|error| format!("{}: {error}", named.display()))?
            .into();
        let standing = Standing::classify(chatter, check, recorded.remove(named));
        match &standing {
            Standing::Agree
            | Standing::RecordedAcceptance
            | Standing::RecordedStricter
            | Standing::UnruledStricter { .. } => {}
            Standing::UnrecordedAcceptance { emitted } => problems.push(format!(
                "{}: Chatter accepts it but CHECK rejects it (CHECK {emitted:?}); add the \
                 missing rule, or record the reason under [[divergence]] in {DIVERGENCES}",
                named.display()
            )),
            Standing::StaleRecord(Recorded::Acceptance(reason)) => problems.push(format!(
                "{}: recorded under [[divergence]] in {DIVERGENCES} but is no longer a case of \
                 Chatter accepting what CHECK rejects; remove it (it said: {reason})",
                named.display()
            )),
            Standing::StaleRecord(Recorded::Stricter(reason)) => problems.push(format!(
                "{}: recorded under [[stricter]] in {DIVERGENCES} but is no longer a case of \
                 Chatter rejecting what CHECK accepts; remove it (it said: {reason})",
                named.display()
            )),
        }
        judgements.insert(named.clone(), Judgement::Judged(standing));
    }
    problems.extend(recorded.keys().map(|example| {
        format!(
            "{DIVERGENCES} records {}, which is not an example",
            example.display()
        )
    }));

    // The ratchet: every unruled stricter example is listed, and every listed
    // example is still one.
    let mut counts: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut unruled: BTreeMap<ExampleName, ErrorCode> = BTreeMap::new();
    for (name, judgement) in &judgements {
        let label = match judgement {
            Judgement::Unjudged => "unjudged",
            Judgement::Judged(Standing::Agree) => "agree",
            Judgement::Judged(Standing::RecordedAcceptance) => "recorded acceptances",
            Judgement::Judged(Standing::RecordedStricter) => "ruled stricter",
            Judgement::Judged(Standing::UnruledStricter { code }) => {
                unruled.insert(name.clone(), *code);
                "unruled stricter"
            }
            Judgement::Judged(Standing::UnrecordedAcceptance { .. } | Standing::StaleRecord(_)) => {
                "in problems"
            }
        };
        *counts.entry(label).or_default() += 1;
    }
    for (name, code) in &unruled {
        if !listed.contains(name) {
            problems.push(format!(
                "{}: Chatter rejects it ({code}) but CHECK accepts it, and no ruling records \
                 that stricter choice. Record the maintainer's ruling and its reason under \
                 [[stricter]] in {DIVERGENCES}, or remove the stricter claim so the example is \
                 one CHECK rejects too. Never add it to {BASELINE}.",
                name.display()
            ));
        }
    }
    let mut survivors: BTreeMap<ExampleName, ErrorCode> = BTreeMap::new();
    let mut stale = Vec::new();
    let mut unjudged_listed = false;
    for name in &listed {
        match judgements.get(name) {
            Some(Judgement::Judged(Standing::UnruledStricter { code })) => {
                survivors.insert(name.clone(), *code);
            }
            Some(Judgement::Unjudged) => unjudged_listed = true,
            Some(Judgement::Judged(Standing::RecordedStricter)) => {
                stale.push((name, "its ruling is recorded under [[stricter]] now"));
            }
            Some(Judgement::Judged(Standing::Agree)) => {
                stale.push((name, "Chatter and CHECK reach the same verdict on it now"));
            }
            Some(Judgement::Judged(
                Standing::RecordedAcceptance | Standing::UnrecordedAcceptance { .. },
            )) => stale.push((name, "Chatter accepts it now")),
            Some(Judgement::Judged(Standing::StaleRecord(_))) => {
                stale.push((
                    name,
                    "its record in the divergence file does not hold either",
                ));
            }
            None => stale.push((name, "it is not an example")),
        }
    }
    let written = render_baseline(&survivors);
    match (mode, unjudged_listed) {
        // A listed example with no verdict cannot be kept or dropped by this
        // run; its problem is already reported.
        (_, true) => {}
        (BaselineMode::Hold, false) => {
            problems.extend(stale.iter().map(|(name, why)| {
                format!(
                    "{}: listed in {BASELINE} but {why}; remove its line, or run with \
                     {BASELINE_MODE_VARIABLE}=shrink (the list only shrinks)",
                    name.display()
                )
            }));
            if stale.is_empty() && written != baseline_text {
                problems.push(format!(
                    "{BASELINE} is not in the form the harness writes (its summary or grouping \
                     is out of date); run with {BASELINE_MODE_VARIABLE}=shrink to rewrite it"
                ));
            }
        }
        (BaselineMode::Shrink, false) => {
            if written != baseline_text {
                replace_file(&baseline_path, &written)?;
                eprintln!(
                    "{BASELINE}: rewritten, {} stale lines dropped, {} kept",
                    stale.len(),
                    survivors.len()
                );
            }
        }
    }

    eprintln!(
        "examples against CHECK: {}; {} problems",
        counts
            .iter()
            .map(|(label, count)| format!("{count} {label}"))
            .collect::<Vec<_>>()
            .join(", "),
        problems.len()
    );
    match problems.is_empty() {
        true => Ok(()),
        false => Err(problems.join("\n")),
    }
}

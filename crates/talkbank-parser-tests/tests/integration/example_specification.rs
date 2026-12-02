//! The example-file specification, checked with both parsers.
//!
//! Every directory under `spec/rules/`, `spec/notation/` and `spec/gallery/`
//! holds standalone CHAT files and a `README.md` whose table claims what
//! Chatter must report for each one. This harness discovers them when it
//! runs (adding or editing an example recompiles nothing), validates every
//! file through the same runner `chatter validate` uses, once per parser, and
//! judges each report against its claim with
//! [`talkbank_parser_tests::example_claims::judge`].
//!
//! Every example claimed `nothing` must also survive the CHAT roundtrip (the
//! runner's own check) and a JSON roundtrip (CHAT to JSON to a validated
//! transcript to CHAT to JSON, the two JSON texts identical), and every
//! example must be judged the same when its lines end in CRLF or CR instead
//! of LF. None of these stores any output.
//!
//! An example a parser does not yet satisfy may be listed in
//! `spec/known-failures.toml` with the reason and an owner. A listed example
//! that passes fails the run until its entry is removed, so the list only
//! shrinks by being kept true.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use talkbank_model::model::{TranscriptName, WriteChat};
use talkbank_model::validation::ValidChatFile;
use talkbank_model::{ParserKind, Severity, SourceDiagnostic};
use talkbank_parser_tests::example_claims::known_failures::{
    KnownFailure, KnownFailures, spelling,
};
use talkbank_parser_tests::example_claims::{
    Claim, EndingJudgment, ExampleName, Place, ProfiledExample, Reported, Shortfall, judge,
};
use talkbank_parser_tests::repo_paths::workspace_root;
use talkbank_spec_vocabulary::rule_profile::RuleProfile;
use talkbank_transform::validation_runner::{
    FileStatus, ValidationConfig, ValidationEvent, validate_files_streaming,
};

use talkbank_transform::{JsonLayout, JsonRefusal, chat_to_json};

// Test state example-specification-files: reads the committed `spec/` example directories and
// `spec/known-failures.toml`, never writes them; validation runs uncached, so no cache is read or
// written.

// Test concurrency example-specification-runs: each parser's run owns its runner, channel and
// workers; the two runs share only the read-only committed files.

// Test concurrency example-specification-serial-parsers: one thread parses each committed example
// in turn with each parser; nothing is shared but the read-only files.

/// Both parsers, in the order they are reported.
const PARSERS: [ParserKind; 2] = [ParserKind::TreeSitter, ParserKind::Re2c];

/// Load the known failures, keyed by example and parser.
fn known_failures(spec: &Path) -> Result<HashMap<(ExampleName, ParserKind), KnownFailure>, String> {
    let path = spec.join("known-failures.toml");
    let text =
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(KnownFailures::parse(&path.display().to_string(), &text)?.into_entries())
}

/// Guards: The console and desktop forms of an authored malformed MOR tier keep its finding
/// on source line 7. Desktop output also receives the original producing CHAT.
/// Kind: contract
/// Not a type: The file owns the diagnostic positions and text from which both renderers borrow.
///   The authored CHAT and the miette formatter still determine the displayed source line.
/// State: [example-specification-files]
/// Concurrency: [example-specification-runs]
#[test]
fn example_specification_renders_the_authored_diagnostic_line() {
    use talkbank_model::{ParseValidateOptions, SourceDiagnostics};
    use talkbank_transform::{
        parse_and_validate, render_text_and_ansi_diagnostics, render_text_diagnostics,
    };

    let source = include_str!("../../../../spec/rules/E601/malformed-mor.cha");
    let failure = parse_and_validate(source, ParseValidateOptions::default().with_validation())
        .expect_err("the authored example is invalid");
    let finding = failure
        .diagnostics()
        .expect("transcript diagnostics")
        .iter()
        .find(|finding| finding.is_error())
        .expect("the authored tier triggers a finding");
    let shown = SourceDiagnostics::new(vec![finding.clone()], source.to_owned());
    let console = render_text_diagnostics(shown.display())
        .next()
        .expect("console rendered the finding");
    let expected = shown.positioned()[0].clone();
    let mut display = shown.into_display();
    let desktop = render_text_and_ansi_diagnostics(display.by_ref())
        .next()
        .expect("desktop rendered the finding");

    assert_eq!(display.into_source(), source);
    assert_eq!(desktop.error.original(), &expected);
    assert_eq!(desktop.text, console);
    for shown in [&console, &desktop.ansi] {
        assert!(
            shown.contains(finding.code.as_str()) && shown.contains(":7:"),
            "{shown}"
        );
    }
}

/// Consume a completed file's report, checking display and recording its
/// authored claim locations in the same pass.
fn reported(status: FileStatus) -> Result<Vec<Reported>, String> {
    match &status {
        FileStatus::Valid { .. } | FileStatus::Invalid { .. } => {}
        FileStatus::InternalFailure { failure, .. } => {
            return Err(format!("the tool failed: {failure}"));
        }
        FileStatus::Unverified { .. } => return Err("only a partial check ran".to_owned()),
        FileStatus::RoundtripFailed { reason, .. } => return Err(format!("roundtrip: {reason}")),
        FileStatus::ReadError { message } => return Err(format!("unreadable: {message}")),
    }
    let Some(shown) = status.into_shown() else {
        return Ok(Vec::new());
    };
    let display = shown.into_display();
    let file_end = display.source().len();
    let mut reports = Vec::with_capacity(display.len());
    let mut unshown = Vec::new();
    for diagnostic in display {
        let finding = diagnostic.original();
        if let Some(reason) = unreadable_presentation(&diagnostic, file_end) {
            unshown.push(reason);
            continue;
        }
        let place = match finding.location.span() {
            Some(span) if span.start() == file_end => Some(Place::EndOfFile),
            _ => finding
                .location
                .position()
                .map(|position| Place::Line(position.line)),
        };
        reports.push(Reported {
            code: finding.code,
            place,
        });
    }
    if unshown.is_empty() {
        Ok(reports)
    } else {
        Err(unshown.join("; "))
    }
}

/// Every located diagnostic must admit the primary and secondary spans
/// which miette reads for console and desktop presentation.
fn unreadable_presentation(diagnostic: &SourceDiagnostic, file_end: usize) -> Option<String> {
    use talkbank_model::{DiagnosticLocation, DiagnosticSourceError};

    let finding = diagnostic.original();
    match (finding.location, diagnostic.presentation()) {
        (DiagnosticLocation::Known { .. }, Err(DiagnosticSourceError::EmptySource))
            if file_end == 0 =>
        {
            None
        }
        (DiagnosticLocation::Unlocated, _) => None,
        (DiagnosticLocation::Known { .. }, Err(reason)) => {
            Some(format!("{} cannot be shown: {reason}", finding.code))
        }
        (DiagnosticLocation::Known { .. }, Ok(_)) => {
            let source_code = miette::Diagnostic::source_code(diagnostic);
            let labels = miette::Diagnostic::labels(diagnostic);
            let (Some(source), Some(mut labels)) = (source_code, labels) else {
                return Some(format!(
                    "{} has no projected source or labels",
                    finding.code
                ));
            };
            labels
                .find_map(|label| source.read_span(label.inner(), 0, 0).err())
                .map(|error| format!("{} has an unreadable display label: {error}", finding.code))
        }
    }
}

/// Validate every file once with `parser`, keyed by path, roundtrip-checking
/// each file that validates.
fn run(
    files: Vec<PathBuf>,
    parser: ParserKind,
    profile: RuleProfile,
) -> BTreeMap<PathBuf, Result<Vec<Reported>, String>> {
    let config = ValidationConfig {
        parser_kind: parser,
        roundtrip: talkbank_transform::validation_runner::RoundtripCheck::Run,
        rules: profile.selection(),
        ..ValidationConfig::default()
    };
    let (events, _cancel) =
        validate_files_streaming(files, &talkbank_transform::ValidationRun::uncached(config));
    let mut results = BTreeMap::new();
    for event in events {
        if let ValidationEvent::FileComplete(event) = event {
            results.insert(event.path, reported(event.status));
        }
    }
    results
}

/// An authored positive claim requests a roundtrip. A default-profile
/// runner verdict can independently request comparison with the same export.
enum JsonExpectation<'reports> {
    Roundtrip {
        verdict: Option<&'reports [Reported]>,
    },
    Verdict(&'reports [Reported]),
}

/// One export from an example's bytes, carrying the transcript identity that
/// must also govern import and export of the resulting document.
struct FirstJsonExport<'name> {
    name: TranscriptName<'name>,
    layout: JsonLayout,
    result: Result<String, JsonRefusal>,
}

impl<'name> FirstJsonExport<'name> {
    fn read(path: &'name Path, layout: JsonLayout) -> Result<Self, std::io::Error> {
        let source = std::fs::read_to_string(path)?;
        let name = TranscriptName::for_path(path);
        let result = chat_to_json(&source, name, layout);
        Ok(Self {
            name,
            layout,
            result,
        })
    }

    /// Import the first export as a validated transcript, write CHAT, then
    /// export that CHAT. The complete JSON texts must agree.
    fn roundtrip(self) -> Result<(), String> {
        let first = self
            .result
            .map_err(|refusal| format!("to JSON: {refusal}"))?;
        let chat = ValidChatFile::from_json(&first, self.name)
            .map_err(|refusal| format!("from JSON: {refusal}"))?
            .to_chat_string();
        let second = chat_to_json(&chat, self.name, self.layout)
            .map_err(|refusal| format!("to JSON again: {refusal}"))?;
        if first == second {
            Ok(())
        } else {
            Err("JSON roundtrip: the second JSON differs from the first".to_owned())
        }
    }

    /// Compare the first export's verdict with the real runner's findings.
    fn verdict(&self, reports: &[Reported]) -> Result<(), String> {
        let invalid = reports
            .iter()
            .any(|report| matches!(report.severity(), Severity::Error));
        match (invalid, &self.result) {
            (false, Ok(_)) | (true, Err(JsonRefusal::Invalid(_))) => Ok(()),
            (false, Err(refusal)) => Err(format!(
                "to JSON refused a file the runner reports no error for: {refusal}"
            )),
            (true, Ok(_)) => Err("to JSON wrote a file the runner reports an error for".to_owned()),
            (true, Err(refusal @ JsonRefusal::InternalFailure { .. })) => Err(format!(
                "to JSON failed internally on an invalid file: {refusal}"
            )),
        }
    }
}

/// The line endings every example is also judged under (`EndingJudgment`).
const OTHER_ENDINGS: [(&str, &str); 2] = [("CRLF", "\r\n"), ("CR", "\r")];

/// One admitted example and the file validated for it.
struct ExampleRow {
    /// The file validated: the example itself, or a copy written under its
    /// transcript name (`transcript-names.toml`).
    path: PathBuf,
    /// The example: its name, claim and rule profile.
    example: &'static ProfiledExample,
}

/// Validate each file under its own profile, one run per profile, and merge
/// the results by path.
fn run_by_profile(
    files: &[(PathBuf, RuleProfile)],
    parser: ParserKind,
) -> BTreeMap<PathBuf, Result<Vec<Reported>, String>> {
    let mut grouped: BTreeMap<RuleProfile, Vec<PathBuf>> = BTreeMap::new();
    for (path, profile) in files {
        grouped.entry(*profile).or_default().push(path.clone());
    }
    grouped
        .into_iter()
        .flat_map(|(profile, paths)| run(paths, parser, profile))
        .collect()
}

/// Copy every example into `scratch`, one directory per example, under the
/// file name it is validated as, with each line ending `ending`.
fn with_ending(
    rows: &[ExampleRow],
    scratch: &Path,
    ending: &str,
) -> Result<Vec<(PathBuf, RuleProfile)>, String> {
    rows.iter()
        .map(|ExampleRow { path, example }| {
            let source = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
            // One directory per example, holding the file under the name it
            // is validated as, so a transcript name survives the copy.
            let file_name = path.file_name().ok_or("an example path has a file name")?;
            let copy = example.name().on_disk_under(scratch).join(file_name);
            if let Some(parent) = copy.parent() {
                std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
            }
            std::fs::write(
                &copy,
                talkbank_parser_tests::line_ending::re_ended(&source, ending),
            )
            .map_err(|error| error.to_string())?;
            Ok((copy, example.profile()))
        })
        .collect()
}

/// Render one report for the failure message.
fn describe(reports: &[Reported]) -> String {
    if reports.is_empty() {
        return "nothing".to_owned();
    }
    reports
        .iter()
        .map(|report| {
            let severity = match report.severity() {
                Severity::Error => "",
                Severity::Warning => " (warning)",
            };
            match report.place {
                Some(place) => format!("{}{severity} at {place}", report.code),
                None => format!("{}{severity} with no place", report.code),
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Every example in the specification satisfies its claim on both parsers.
/// Guards: For each row of every `spec/rules`, `spec/notation` and
///   `spec/gallery` page, what `chatter validate`'s runner reports with each
///   parser satisfies the page's claim (Tree-sitter by an error at each
///   claimed place, any code, and a claimed warning by its code; re2c by
///   verdict only; see `example_claims::judge`), or the example is listed as a known
///   failure with a reason and an owner, and no listed example passes; every
///   valid example survives the CHAT and JSON roundtrips; every located
///   diagnostic can be shown in its file; CHAT to JSON gives
///   every default-profile example the runner's verdict; and with CRLF and
///   CR line endings an invalid example still reports some error and any
///   other reports exactly what it reports with LF (`EndingJudgment`).
/// Kind: contract
/// Not a type: The claims are authored decisions about real CHAT files, and
///   whether the validator's actual output satisfies them is a fact about
///   running it. Typed claims and one named JSON export keep the two JSON
///   observations together. The produced JSON and the verdict from the
///   real validation runner can still disagree, and serializing from imported
///   JSON can still change the original model.
///   The original finding and readable miette labels are observed in one
///   consuming display pass over the producing report.
/// State: [example-specification-files]
/// Concurrency: [example-specification-runs]
#[test]
fn every_example_satisfies_its_claim_on_both_parsers() -> Result<(), String> {
    let spec = workspace_root().join("spec");
    // Copies of examples validated under a transcript name live here for
    // the whole run.
    let named_scratch = tempfile::tempdir().map_err(|error| error.to_string())?;
    let rows = talkbank_parser_tests::example_claims::every_committed_example()
        .map_err(|error| error.to_string())?
        .iter()
        .map(|example| {
            Ok(ExampleRow {
                path: example
                    .example()
                    .subject(
                        &example
                            .page()
                            .as_rel_path()
                            .on_disk_under(named_scratch.path()),
                    )
                    .map_err(|error| error.to_string())?,
                example,
            })
        })
        .collect::<Result<Vec<ExampleRow>, String>>()?;
    let mut known = known_failures(&spec)?;
    let files: Vec<(PathBuf, RuleProfile)> = rows
        .iter()
        .map(|row| (row.path.clone(), row.example.profile()))
        .collect();
    let mut problems = Vec::new();
    let mut listed = 0usize;
    let mut lf_results = HashMap::new();
    for parser in PARSERS {
        let results = lf_results
            .entry(parser)
            .or_insert_with(|| run_by_profile(&files, parser));
        for ExampleRow { path, example } in &rows {
            let named = example.name();
            let outcome = match results.get(path) {
                Some(Ok(reports)) => {
                    let shortfalls = judge(example.example().claim(), parser, reports);
                    match shortfalls.is_empty() {
                        true => Ok(()),
                        false => Err(format!(
                            "{}; reported {}",
                            shortfalls
                                .iter()
                                .map(Shortfall::to_string)
                                .collect::<Vec<_>>()
                                .join(", "),
                            describe(reports)
                        )),
                    }
                }
                Some(Err(no_verdict)) => Err(no_verdict.clone()),
                None => Err("the runner reported no result for it".to_owned()),
            };
            let entry = known.remove(&(named.clone(), parser));
            match (outcome, entry) {
                (Ok(()), None) => {}
                (Err(_), Some(_)) => listed += 1,
                (Err(problem), None) => problems.push(format!(
                    "{} [{}]: {problem}",
                    named.display(),
                    spelling(parser)
                )),
                (Ok(()), Some(entry)) => problems.push(format!(
                    "{} [{}]: passes now; remove it from spec/known-failures.toml (it said: {})",
                    named.display(),
                    spelling(parser),
                    entry.reason
                )),
            }
        }
    }
    let mut stale: Vec<_> = known.keys().collect();
    stale.sort_by(|left, right| left.0.cmp(&right.0));
    let mut json_roundtrips = 0usize;
    let mut json_verdicts = 0usize;
    let mut shared_json_exports = 0usize;
    // Exercise the CLI's default layout once. Keep the remaining exports
    // compact and carry the selected layout through their roundtrips.
    let mut next_roundtrip_layout = JsonLayout::Pretty;
    for ExampleRow { path, example } in &rows {
        // The converter applies the default rules. Compare its verdict only
        // when the runner reached a result with those same rules.
        let verdict = match (
            example.profile(),
            lf_results[&ParserKind::TreeSitter].get(path),
        ) {
            (RuleProfile::Default, Some(Ok(reports))) => Some(reports.as_slice()),
            _ => None,
        };
        let expectation = match (example.example().claim(), verdict) {
            (Claim::Nothing, verdict) => JsonExpectation::Roundtrip { verdict },
            (_, Some(verdict)) => JsonExpectation::Verdict(verdict),
            (_, None) => continue,
        };
        let named = example.name();
        let layout = match expectation {
            JsonExpectation::Roundtrip { .. } => {
                std::mem::replace(&mut next_roundtrip_layout, JsonLayout::Compact)
            }
            JsonExpectation::Verdict(_) => JsonLayout::Compact,
        };
        let export = match FirstJsonExport::read(path, layout) {
            Ok(export) => export,
            Err(error) => {
                problems.push(format!(
                    "{}: cannot read for JSON export: {error}",
                    named.display()
                ));
                continue;
            }
        };
        let mut report = |result: Result<(), String>| {
            if let Err(problem) = result {
                problems.push(format!("{}: {problem}", named.display()));
            }
        };
        match expectation {
            JsonExpectation::Roundtrip { verdict } => {
                if let Some(verdict) = verdict {
                    json_verdicts += 1;
                    shared_json_exports += 1;
                    report(export.verdict(verdict));
                }
                json_roundtrips += 1;
                report(export.roundtrip());
            }
            JsonExpectation::Verdict(verdict) => {
                json_verdicts += 1;
                report(export.verdict(verdict));
            }
        }
    }
    let mut ending_checks = 0usize;
    let scratch = tempfile::tempdir().map_err(|error| error.to_string())?;
    for (label, ending) in OTHER_ENDINGS {
        let directory = scratch.path().join(label);
        let copies = with_ending(&rows, &directory, ending)?;
        for parser in PARSERS {
            let lf = &lf_results[&parser];
            let other = run_by_profile(&copies, parser);
            for (ExampleRow { path, example }, (copy, _)) in rows.iter().zip(&copies) {
                let named = example.name();
                let (Some(Ok(expected)), Some(Ok(found))) = (lf.get(path), other.get(copy)) else {
                    if !matches!(other.get(copy), Some(Ok(_))) {
                        problems.push(format!(
                            "{} [{}, {label}]: no verdict with {label} line endings",
                            named.display(),
                            spelling(parser)
                        ));
                    }
                    continue;
                };
                ending_checks += 1;
                let judgment = EndingJudgment::for_claim(example.example().claim());
                if !judgment.holds(expected, found) {
                    let wanted = match judgment {
                        EndingJudgment::Verdict => "an error",
                        EndingJudgment::Identical => "what LF reports",
                    };
                    problems.push(format!(
                        "{} [{}, {label}]: reported {} with {label} line endings, \
                         {} with LF; wanted {wanted}",
                        named.display(),
                        spelling(parser),
                        describe(found),
                        describe(expected)
                    ));
                }
            }
        }
    }
    problems.extend(stale.into_iter().map(|(example, parser)| {
        format!(
            "spec/known-failures.toml lists {} [{}], which is not an example",
            example.display(),
            spelling(*parser)
        )
    }));
    eprintln!(
        "example specification: {} examples, {} parser checks, {json_roundtrips} JSON roundtrips, \
         {json_verdicts} JSON verdicts ({shared_json_exports} first exports reused), {ending_checks} line-ending checks, {listed} known failures, {} problems",
        rows.len(),
        rows.len() * PARSERS.len(),
        problems.len()
    );
    match problems.is_empty() {
        true => Ok(()),
        false => Err(problems.join("\n")),
    }
}

/// Guards: Default validation completes a clean and a warning-bearing
///   transcript without doing a CHAT roundtrip. The warning still retains
///   its source place and the file still counts as valid.
/// Kind: journey
/// Not a type: FileStatus keeps validation and roundtrip outcomes disjoint.
///   Authored overlap input still decides whether the default worker reports
///   a warning and accounts for the file as valid.
/// State: [example-specification-files]
/// Concurrency: [example-specification-runs]
#[test]
fn example_specification_default_validation_keeps_warnings() -> Result<(), String> {
    use talkbank_transform::validation_runner::{RoundtripVerdict, RunEnding};

    let rule = workspace_root().join("spec/rules/W347");
    let cases = [
        (rule.join("one-onset-answered-once.cha"), Vec::new()),
        (
            rule.join("a-top-with-no-answer.cha"),
            vec![Reported {
                code: talkbank_model::ErrorCode::UnresolvedOverlapStart,
                place: std::num::NonZeroUsize::new(7).map(Place::Line),
            }],
        ),
    ];
    for parser in PARSERS {
        let config = ValidationConfig {
            parser_kind: parser,
            ..ValidationConfig::default()
        };
        let mut expected: BTreeMap<_, _> = cases
            .iter()
            .map(|(path, want)| (path.clone(), want))
            .collect();
        let (events, _cancel) = validate_files_streaming(
            expected.keys().cloned().collect(),
            &talkbank_transform::ValidationRun::uncached(config),
        );
        let mut ending = None;
        for event in events {
            match event {
                ValidationEvent::FileComplete(file) => {
                    let want = expected.remove(&file.path).ok_or_else(|| {
                        format!(
                            "{parser:?}: unexpected completion for {}",
                            file.path.display()
                        )
                    })?;
                    if !matches!(
                        &file.status,
                        FileStatus::Valid {
                            roundtrip: RoundtripVerdict::NotRequested,
                            ..
                        }
                    ) || reported(file.status)? != *want
                    {
                        return Err(format!(
                            "{parser:?}: unexpected default verdict for {}",
                            file.path.display()
                        ));
                    }
                }
                ValidationEvent::Finished(finished) => ending = Some(finished),
                ValidationEvent::Started { .. } | ValidationEvent::Discovering => {}
            }
        }
        let Some(RunEnding::Complete(stats)) = ending else {
            return Err(format!("{parser:?}: default validation did not complete"));
        };
        if stats.snapshot().valid_files() != cases.len()
            || stats.snapshot().roundtrip_passed() != 0
            || !expected.is_empty()
        {
            return Err(format!(
                "{parser:?}: default validation lost a verdict or ran a roundtrip"
            ));
        }
    }
    Ok(())
}

/// One recorded case where Chatter accepts an example that CLAN CHECK rejects.
#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct CheckDivergence {
    /// The example, relative to `spec/`.
    example: ExampleName,
    /// Why accepting it is right although CHECK rejects it: the ruling, or
    /// the CHECK parity manifest entry that records the divergence.
    reason: String,
}

/// The divergence file.
#[derive(Debug, Default, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct CheckDivergences {
    #[serde(default)]
    divergence: Vec<CheckDivergence>,
}

/// Every example Chatter accepts, CLAN CHECK accepts too, unless the
/// acceptance is a recorded divergence with its reason.
/// Guards: For each example Chatter's own run accepts (no error-severity
///   diagnostic, read from the run rather than from the page's claim), the
///   newest real CLAN CHECK accepts it, or
///   `spec/check-divergences.toml` gives the reason Chatter accepts it anyway;
///   a listed example CHECK now accepts fails until it is delisted. Examples
///   Chatter rejects and CHECK accepts are reported, not failed: Chatter may be
///   stricter than CHECK.
/// Kind: contract
/// Not a type: What an external CLAN release decides about committed bytes is
///   observable only by running it; accepting invalid CHAT is the worst outcome,
///   so every acceptance CHECK disputes must carry a stated reason.
/// State: [example-specification-files] plus the external CLAN executable and
///   wrapper named by CHATTER_CLAN_RUN.
/// Concurrency: [example-specification-runs]
#[test]
#[ignore = "requires real CLAN CHECK via CHATTER_CLAN_RUN; run with `just examples-check`"]
fn every_example_chatter_accepts_is_accepted_by_check() -> Result<(), String> {
    let wrapper = std::env::var_os("CHATTER_CLAN_RUN").ok_or_else(|| {
        "CHATTER_CLAN_RUN must name the file-mode CLAN CHECK wrapper; CHECK is the first \
         approximation every example is held to"
            .to_owned()
    })?;
    let spec = workspace_root().join("spec");
    let path = spec.join("check-divergences.toml");
    let text =
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let parsed: CheckDivergences =
        toml::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut divergences = BTreeMap::new();
    for entry in parsed.divergence {
        if entry.reason.trim().is_empty() {
            return Err(format!(
                "{}: {} needs a reason",
                path.display(),
                entry.example.display()
            ));
        }
        divergences.insert(entry.example.clone(), entry);
    }
    let mut problems = Vec::new();
    let (mut agreed, mut stricter, mut recorded) = (0usize, 0usize, 0usize);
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
    let verdicts = run_by_profile(&files, ParserKind::TreeSitter);
    for (example, (file, _)) in examples.iter().zip(&files) {
        let named = example.name();
        let chatter_accepts = match verdicts.get(file) {
            Some(Ok(reports)) => reports.iter().all(|report| !report.is_error()),
            Some(Err(no_verdict)) => {
                problems.push(format!(
                    "{}: Chatter reached no verdict: {no_verdict}",
                    named.display()
                ));
                continue;
            }
            None => {
                problems.push(format!(
                    "{}: the runner reported no result for it",
                    named.display()
                ));
                continue;
            }
        };
        let check = crate::check_validity_parity::run_check_on(&wrapper, &[], file)
            .map_err(|error| format!("{}: {error}", named.display()))?;
        let listed = divergences.remove(named);
        match (chatter_accepts, check.accepted(), listed) {
            (true, true, None) | (false, false, None) => agreed += 1,
            (false, true, None) => stricter += 1,
            (true, false, Some(_)) => recorded += 1,
            (true, false, None) => problems.push(format!(
                "{}: Chatter accepts it but CHECK rejects it (CHECK {:?}); add the missing \
                 rule, or record the reason in spec/check-divergences.toml",
                named.display(),
                check.emitted()
            )),
            (_, _, Some(entry)) => problems.push(format!(
                "{}: listed in spec/check-divergences.toml but is no longer a case of \
                 Chatter accepting what CHECK rejects; remove it (it said: {})",
                named.display(),
                entry.reason
            )),
        }
    }
    problems.extend(divergences.keys().map(|example| {
        format!(
            "spec/check-divergences.toml lists {}, which is not an example",
            example.display()
        )
    }));
    eprintln!(
        "examples against CHECK: {agreed} agree, {stricter} rejected only by Chatter (stricter), \
         {recorded} recorded divergences, {} problems",
        problems.len()
    );
    match problems.is_empty() {
        true => Ok(()),
        false => Err(problems.join("\n")),
    }
}

/// Main tiers holding a kept stretch that still lose or reorder a byte when
/// written back, each with why: the examples, relative to `spec/`, and the
/// reason. An entry that writes back whole fails the check until removed.
/// The parser a kept-stretch residual is listed for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum StretchParser {
    TreeSitter,
    Re2c,
}

/// The fewest main tiers holding a kept stretch the write-back check must
/// see, so a change that stops parsers keeping stretches (or the examples
/// reaching them) fails instead of passing over fewer tiers. Raise it when
/// more are kept; lower it only with the reason in the commit.
const KEPT_STRETCH_TIER_FLOOR: usize = 275;

const STRETCH_WRITE_BACK_RESIDUALS: [(&str, StretchParser, &str); 5] = [
    (
        "rules/E316/a-glued-replacement-lacks-required-whitespace.cha",
        StretchParser::TreeSitter,
        "Tree-sitter reads `hello[:` as the word `hello:`, dropping the `[` its word body could \
         not read; owed: a word whose body holds an ERROR is an unreadable stretch",
    ),
    (
        "rules/E375/a-replacement-glued-to-its-word.cha",
        StretchParser::TreeSitter,
        "as the glued replacement above: Tree-sitter's word `word:` drops the `[`",
    ),
    (
        "rules/E370/a-quotation-precode-after-linkers.cha",
        StretchParser::Re2c,
        "re2c's kept stretch over `[\" zho] bamboo` is written back without the `+<` after \
         it, a linker in a refused tier that no model item holds; recovery fidelity on an \
         invalid file, so a residual rather than a verdict fault",
    ),
    (
        "rules/E370/a-sign-group-opener-on-the-main-tier.cha",
        StretchParser::TreeSitter,
        "Tree-sitter's stretch over a main tier opening with `〔` runs on through the `%sin` \
         line and is written back with a `〕` the source does not hold; recovery fidelity on \
         an invalid file",
    ),
    (
        "rules/E375/a-language-scope-on-a-group-holding-a-comma.cha",
        StretchParser::TreeSitter,
        "Tree-sitter writes the scope `[@s#:eng]` after a group back as `#:eng]`, dropping \
         the `[@s` its recovery read as a MISSING node; recovery fidelity on an invalid file",
    ),
];

/// The bytes of `text` that are not whitespace, in order: what the author
/// wrote, without the spacing the writer decides for itself.
fn written_bytes(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

/// Guards: Every main tier that keeps an unreadable stretch, on either parser,
///   writes back with the CHAT writer holding every non-whitespace byte the
///   author wrote, in source order. Until 2026-11-26 a byte
///   between a word and a stretch that neither held was lost (the bell of
///   `hel\u{7}lo`), and Tree-sitter wrote a stretch ahead of a precode after
///   it (`0 [- spa] .` as `[- spa] 0 .`), and Tree-sitter reported a stretch
///   past a tier's ending only, so it was not in the model. Spacing is
///   not compared: a stretch glued to a readable word is still written with a
///   space between them until gluing is recorded as a typed attachment.
/// Kind: contract
/// Not a type: which bytes a parser's recovery leaves unread, and where, is a
///   fact about the two grammars on committed bytes; `Place` and
///   `TierContent::close_unreadable_gaps` make a stretch's place and the bytes
///   beside it one decision each, and only writing the model back shows they
///   match the source.
/// State: [example-specification-files]; each parse and its writing are local.
/// Concurrency: [example-specification-serial-parsers]
#[test]
fn every_kept_stretch_writes_back_as_written_on_both_parsers() -> Result<(), String> {
    use talkbank_model::model::WriteChat;
    use talkbank_model::{ChatParser, NullErrorSink, ParseOutcome};
    let named_scratch = tempfile::tempdir().map_err(|error| error.to_string())?;
    let tree_sitter =
        talkbank_parser::TreeSitterParser::new().map_err(|error| error.to_string())?;
    let re2c = talkbank_parser_re2c::Re2cParser::new();
    let mut residuals: HashMap<(PathBuf, StretchParser), &str> = STRETCH_WRITE_BACK_RESIDUALS
        .iter()
        .map(|(example, parser, reason)| ((PathBuf::from(example), *parser), *reason))
        .collect();
    let mut rejected = 0usize;
    let mut still_residual = std::collections::HashSet::new();
    let mut problems = Vec::new();
    let mut checked = 0usize;
    for example in talkbank_parser_tests::example_claims::every_committed_example()
        .map_err(|error| error.to_string())?
    {
        let path = example
            .example()
            .subject(
                &example
                    .page()
                    .as_rel_path()
                    .on_disk_under(named_scratch.path()),
            )
            .map_err(|error| error.to_string())?;
        let source = std::fs::read_to_string(&path).map_err(|error| error.to_string())?;
        let named = example.name().display().to_string();
        let models = [
            (
                StretchParser::TreeSitter,
                ChatParser::parse_chat_file(&tree_sitter, &source, 0, &NullErrorSink),
            ),
            (
                StretchParser::Re2c,
                ChatParser::parse_chat_file(&re2c, &source, 0, &NullErrorSink),
            ),
        ];
        for (parser, outcome) in models {
            // A refused file has no model to write back; counted, so a
            // change that refuses more files shows in the summary.
            let ParseOutcome::Parsed(file) = outcome else {
                rejected += 1;
                continue;
            };
            for utterance in file.utterances() {
                let main = &utterance.main;
                if main.unreadable_ending.is_none()
                    && !main
                        .content
                        .content
                        .iter()
                        .any(|item| item.structure().holds_unreadable())
                {
                    continue;
                }
                checked += 1;
                let Some(span) = main.location.span() else {
                    problems.push(format!("{named} [{parser:?}]: an unlocated main tier"));
                    continue;
                };
                let written_source =
                    written_bytes(source.get(span.start()..span.end()).unwrap_or_default());
                let mut written = String::new();
                main.write_chat(&mut written)
                    .map_err(|error| error.to_string())?;
                let written = written_bytes(&written);
                let key = (PathBuf::from(&named), parser);
                match (written == written_source, residuals.contains_key(&key)) {
                    (true, _) => {}
                    (false, true) => {
                        still_residual.insert(key);
                    }
                    (false, false) => problems.push(format!(
                        "{named} [{parser:?}]: wrote {written:?}, the source is {written_source:?}"
                    )),
                }
            }
        }
    }
    residuals.retain(|key, _| !still_residual.contains(key));
    for ((example, parser), reason) in residuals {
        problems.push(format!(
            "{} [{parser:?}] writes back as written now; remove it from \
             STRETCH_WRITE_BACK_RESIDUALS (it said: {reason})",
            example.display()
        ));
    }
    if checked < KEPT_STRETCH_TIER_FLOOR {
        problems.push(format!(
            "only {checked} main tiers keep a stretch, below the floor of \
             {KEPT_STRETCH_TIER_FLOOR}: a parser stopped keeping stretches"
        ));
    }
    eprintln!(
        "kept stretches: {checked} main tiers written back, {} listed residuals, {rejected} \
         refused parses, {} problems",
        still_residual.len(),
        problems.len()
    );
    match problems.is_empty() {
        true => Ok(()),
        false => Err(problems.join("\n")),
    }
}

/// The fewest probes (lenient parses that reported an Error and still produced a model) each
/// parser must yield over the committed examples and the reference corpus, so a change that
/// refuses more parses outright, or stops reaching the examples, fails instead of passing over
/// fewer probes. Raise a floor when more probes appear; lower one only with the reason in the
/// commit.
const RECORDED_ERROR_PROBE_FLOOR_TREE_SITTER: usize = 430;
/// See [`RECORDED_ERROR_PROBE_FLOOR_TREE_SITTER`].
const RECORDED_ERROR_PROBE_FLOOR_RE2C: usize = 430;

/// Guards: a lenient parse that reported an Error never serializes to JSON that model JSON
///   import admits, and the refusal is always `JsonImportRefusal::Recovered`: the model itself
///   records the recovery, on both parsers, for every committed example and every reference
///   corpus file. A refusal by validation alone (`Rejected`) is a failure too: it means the
///   record was dropped and a validation rule happened to catch the damage, which a different
///   damage would not. Every authored example is a probe, and each parser must yield at least
///   its floor of probes.
/// Kind: contract
/// Not a type: the parsers' recovery records are typed and every record refuses admission,
///   but whether a reported error reaches a record at all is a fact about each parser's
///   handling of committed bytes; only parsing them shows it.
/// State: [example-specification-files] and [reference-corpus-files]; each parse, its JSON
///   text and the import are local.
/// Concurrency: none: the inputs are probed one after another on this test's thread, each
///   parse owning its collector and model.
#[test]
fn a_reported_parse_error_never_imports_as_valid_json_on_either_parser() -> Result<(), String> {
    use talkbank_model::model::TranscriptName;
    use talkbank_model::validation::{JsonImportRefusal, ValidChatFile};
    use talkbank_model::{ChatParser, ErrorCollector, ParseOutcome};
    let named_scratch = tempfile::tempdir().map_err(|error| error.to_string())?;
    let tree_sitter =
        talkbank_parser::TreeSitterParser::new().map_err(|error| error.to_string())?;
    let re2c = talkbank_parser_re2c::Re2cParser::new();
    let mut inputs: Vec<(String, String)> = Vec::new();
    for example in talkbank_parser_tests::example_claims::every_committed_example()
        .map_err(|error| error.to_string())?
    {
        let path = example
            .example()
            .subject(
                &example
                    .page()
                    .as_rel_path()
                    .on_disk_under(named_scratch.path()),
            )
            .map_err(|error| error.to_string())?;
        let source = std::fs::read_to_string(&path).map_err(|error| error.to_string())?;
        inputs.push((example.name().display().to_string(), source));
    }
    for fixture in talkbank_parser_tests::chat_corpus::ChatCorpus::reference()
        .map_err(|error| error.to_string())?
        .fixtures()
    {
        inputs.push((
            fixture.path().display().to_string(),
            fixture.source().to_owned(),
        ));
    }
    let mut problems = Vec::new();
    let mut probed_tree_sitter = 0usize;
    let mut probed_re2c = 0usize;
    for (named, source) in &inputs {
        for parser in [StretchParser::TreeSitter, StretchParser::Re2c] {
            let errors = ErrorCollector::new();
            let outcome = match parser {
                StretchParser::TreeSitter => {
                    ChatParser::parse_chat_file(&tree_sitter, source, 0, &errors)
                }
                StretchParser::Re2c => ChatParser::parse_chat_file(&re2c, source, 0, &errors),
            };
            let reported: Vec<_> = errors
                .into_vec()
                .into_iter()
                .filter(|diagnostic| diagnostic.severity() == Severity::Error)
                .map(|diagnostic| diagnostic.code.as_str())
                .collect();
            // A refused parse has no model to serialize; a clean one is
            // outside the property.
            let ParseOutcome::Parsed(file) = outcome else {
                continue;
            };
            if reported.is_empty() {
                continue;
            }
            match parser {
                StretchParser::TreeSitter => probed_tree_sitter += 1,
                StretchParser::Re2c => probed_re2c += 1,
            }
            let json = serde_json::to_string(&file).map_err(|error| error.to_string())?;
            match ValidChatFile::from_json(&json, TranscriptName::Anonymous) {
                Err(JsonImportRefusal::Recovered(_)) => {}
                Ok(_) => problems.push(format!(
                    "{named} [{parser:?}]: reported {reported:?}, yet its JSON imports as valid"
                )),
                Err(other) => problems.push(format!(
                    "{named} [{parser:?}]: reported {reported:?}, yet the model records no \
                     recovery (import refused only as: {other})"
                )),
            }
        }
    }
    eprintln!(
        "recorded-error probes: Tree-sitter {probed_tree_sitter}, re2c {probed_re2c}, \
         {} problems",
        problems.len()
    );
    for (parser, probed, floor) in [
        (
            "Tree-sitter",
            probed_tree_sitter,
            RECORDED_ERROR_PROBE_FLOOR_TREE_SITTER,
        ),
        ("re2c", probed_re2c, RECORDED_ERROR_PROBE_FLOOR_RE2C),
    ] {
        if probed < floor {
            problems.push(format!(
                "only {probed} {parser} probes, below the floor of {floor}: a parser refuses \
                 more parses outright, or the inputs stopped reaching it"
            ));
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "{} problems over {} Tree-sitter and {} re2c probes:\n{}",
            problems.len(),
            probed_tree_sitter,
            probed_re2c,
            problems.join("\n")
        ))
    }
}

/// What one parser's lenient parse of an example comes to at JSON admission:
/// the first recovery JSON admission names (its place and label), or one of
/// the other outcomes.
#[derive(Clone, Debug, PartialEq, Eq)]
enum FirstRecovery {
    /// The parse built no model.
    NoModel,
    /// JSON admission refused it as recovered, naming this place.
    At(String),
    /// JSON admission refused it, but by a rule, not as recovered: the
    /// parser read the damage cleanly and validation names it.
    RejectedByRule,
    /// JSON admission admitted it as valid CHAT.
    Admitted,
}

/// Where each parser's first recovery is, for every committed example both
/// parse with any recovery, so a difference in recovery placement shows.
/// `semantic_eq` skips the tiers' records, so the parity tests cannot see it.
fn first_recovery_on_both_parsers() -> Result<Vec<(String, FirstRecovery, FirstRecovery)>, String> {
    use talkbank_model::validation::{JsonImportRefusal, ValidChatFile};
    use talkbank_model::{ChatParser, NullErrorSink, ParseOutcome, TranscriptName};
    fn first(parser: &impl ChatParser, source: &str) -> Result<FirstRecovery, String> {
        let ParseOutcome::Parsed(file) = parser.parse_chat_file(source, 0, &NullErrorSink) else {
            return Ok(FirstRecovery::NoModel);
        };
        let json = serde_json::to_string(&file).map_err(|error| error.to_string())?;
        Ok(
            match ValidChatFile::from_json(&json, TranscriptName::Anonymous) {
                Err(JsonImportRefusal::Recovered(content)) => {
                    FirstRecovery::At(content.to_string())
                }
                Err(JsonImportRefusal::Rejected(_)) => FirstRecovery::RejectedByRule,
                Ok(_) => FirstRecovery::Admitted,
                Err(JsonImportRefusal::Malformed(error)) => {
                    return Err(format!("the model's own JSON does not read back: {error}"));
                }
            },
        )
    }
    let named_scratch = tempfile::tempdir().map_err(|error| error.to_string())?;
    let tree_sitter =
        talkbank_parser::TreeSitterParser::new().map_err(|error| error.to_string())?;
    let re2c = talkbank_parser_re2c::Re2cParser::new();
    let mut compared = Vec::new();
    for example in talkbank_parser_tests::example_claims::every_committed_example()
        .map_err(|error| error.to_string())?
    {
        let path = example
            .example()
            .subject(
                &example
                    .page()
                    .as_rel_path()
                    .on_disk_under(named_scratch.path()),
            )
            .map_err(|error| error.to_string())?;
        let source = std::fs::read_to_string(&path).map_err(|error| error.to_string())?;
        compared.push((
            example.name().display().to_string(),
            first(&tree_sitter, &source)?,
            first(&re2c, &source)?,
        ));
    }
    Ok(compared)
}

/// Guards: for every committed example, a lenient parse taken through JSON admission is
///   admitted by one parser only if the other admits it too, and every parse builds a model,
///   so neither backend lets through JSON a file the other refuses. Where each refuses may
///   differ; identical recovery across the backends is a non-goal.
/// Kind: contract
/// Not a type: the two parsers are separate implementations of one grammar; whether their
///   lenient models reach the same admission verdict is a fact about committed bytes, and
///   the record placement that would show it is skipped by `semantic_eq`.
/// State: [example-specification-files]; each lenient model and its JSON live only for one
///   verdict.
/// Concurrency: [example-specification-serial-parsers]
#[test]
fn no_example_is_admitted_through_json_by_one_parser_only() -> Result<(), String> {
    let compared = first_recovery_on_both_parsers()?;
    let problems: Vec<String> = compared
        .iter()
        .filter(|(_, tree_sitter, re2c)| {
            matches!(tree_sitter, FirstRecovery::NoModel)
                || matches!(re2c, FirstRecovery::NoModel)
                || matches!(tree_sitter, FirstRecovery::Admitted)
                    != matches!(re2c, FirstRecovery::Admitted)
        })
        .map(|(name, tree_sitter, re2c)| {
            format!("{name}: tree-sitter {tree_sitter:?}, re2c {re2c:?}")
        })
        .collect();
    match problems.is_empty() {
        true => Ok(()),
        false => Err(problems.join("\n")),
    }
}

/// The later error the parse-continues check adds to every error example: a
/// line that is no header, tier or continuation, which both parsers refuse
/// where it stands whatever came before it.
const LATER_ERROR_LINE: &str = "this line is no tier";

/// One error example with the later error added, and the line it is on.
struct WithLaterError {
    /// The copy validated: the example with [`LATER_ERROR_LINE`] added.
    copy: PathBuf,
    /// The line holding the added error.
    line: std::num::NonZeroUsize,
}

/// `source` cut into lines, each keeping its ending (LF, CRLF or CR), the
/// last without one when the file does not end in one.
fn lines_with_endings(source: &str) -> Vec<&str> {
    let bytes = source.as_bytes();
    let mut lines = Vec::new();
    let mut start = 0;
    let mut index = 0;
    while index < bytes.len() {
        let end = match (bytes[index], bytes.get(index + 1)) {
            (b'\r', Some(b'\n')) => Some(index + 2),
            (b'\r' | b'\n', _) => Some(index + 1),
            _ => None,
        };
        match end {
            Some(end) => {
                lines.push(&source[start..end]);
                start = end;
                index = end;
            }
            None => index += 1,
        }
    }
    if start < source.len() {
        lines.push(&source[start..]);
    }
    lines
}

/// How the parse-continues report names whether an error was flagged.
fn flagged(found: bool) -> &'static str {
    match found {
        true => "is flagged",
        false => "is not flagged",
    }
}

/// Copy `path` into `scratch` under its own file name with
/// [`LATER_ERROR_LINE`] added before its closing `@End`, or at its end when
/// its last line is not `@End`, so the added line follows the example's own
/// error.
fn with_later_error(path: &Path, scratch: &Path) -> Result<WithLaterError, String> {
    let source = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
    let lines = lines_with_endings(&source);
    // The added line ends as the file's lines do, so a file written with CR
    // or CRLF endings keeps one convention.
    let ending = match lines.first() {
        Some(line) if line.ends_with("\r\n") => "\r\n",
        Some(line) if line.ends_with('\r') => "\r",
        Some(_) | None => "\n",
    };
    let (before, after) = match lines.split_last() {
        Some((last, before)) if last.trim_end().starts_with("@End") => (before, Some(*last)),
        _ => (lines.as_slice(), None),
    };
    let mut text: String = before.concat();
    if !text.is_empty() && !text.ends_with(['\r', '\n']) {
        text.push_str(ending);
    }
    text.push_str(LATER_ERROR_LINE);
    text.push_str(ending);
    text.extend(after);
    let file_name = path.file_name().ok_or("an example path has a file name")?;
    let copy = scratch.join(file_name);
    if let Some(parent) = copy.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    std::fs::write(&copy, text).map_err(|error| error.to_string())?;
    Ok(WithLaterError {
        copy,
        line: std::num::NonZeroUsize::MIN.saturating_add(before.len()),
    })
}

/// Parsing continues past an error on both parsers: every error example,
/// with one independent later error added, is flagged at that later line
/// and somewhere else too.
/// Guards: A parser that fails fast, or whose recovery swallows the rest of
///   a file, leaves every later error in that file unflagged, so an invalid
///   transcript is reported with only its first fault. Each committed error
///   example, with a line that is no tier added before its `@End`, must
///   report an error on that line and an error elsewhere, on each parser.
///   Only that both are flagged is claimed, never the code, the message or
///   what recovery made of the file.
/// Kind: contract
/// Not a type: Whether recovery after one fault reaches a later line is a
///   fact about running each parser over real text; no type over the model
///   can state that a parse went on.
/// State: [example-specification-files]; writes each copy into its own
///   temporary directory, removed when the test ends.
/// Concurrency: [example-specification-runs]
#[test]
fn parsing_continues_past_every_example_error_on_both_parsers() -> Result<(), String> {
    let named_scratch = tempfile::tempdir().map_err(|error| error.to_string())?;
    let scratch = tempfile::tempdir().map_err(|error| error.to_string())?;
    let mut cases = Vec::new();
    for example in talkbank_parser_tests::example_claims::every_committed_example()
        .map_err(|error| error.to_string())?
    {
        // An example claiming only warnings is valid: it has no error for
        // the parse to continue past.
        if !example.example().claim().invalidates() {
            continue;
        }
        let path = example
            .example()
            .subject(
                &example
                    .page()
                    .as_rel_path()
                    .on_disk_under(named_scratch.path()),
            )
            .map_err(|error| error.to_string())?;
        let added = with_later_error(&path, &example.name().on_disk_under(scratch.path()))?;
        cases.push((example, added));
    }
    let files: Vec<(PathBuf, RuleProfile)> = cases
        .iter()
        .map(|(example, added)| (added.copy.clone(), example.profile()))
        .collect();
    let mut problems = Vec::new();
    for parser in PARSERS {
        let results = run_by_profile(&files, parser);
        for (example, WithLaterError { copy, line }) in &cases {
            let errors: Vec<&Reported> = match results.get(copy) {
                Some(Ok(reports)) => reports.iter().filter(|report| report.is_error()).collect(),
                Some(Err(no_verdict)) => {
                    problems.push(format!(
                        "{} [{}]: {no_verdict}",
                        example.name().display(),
                        spelling(parser)
                    ));
                    continue;
                }
                None => {
                    problems.push(format!(
                        "{} [{}]: the runner reported no result for it",
                        example.name().display(),
                        spelling(parser)
                    ));
                    continue;
                }
            };
            let at_added = |report: &&Reported| report.place == Some(Place::Line(*line));
            let later = errors.iter().any(at_added);
            let original = errors.iter().any(|report| !at_added(report));
            if !(later && original) {
                problems.push(format!(
                    "{} [{}]: the added error at line {line} {}, the example's own {}",
                    example.name().display(),
                    spelling(parser),
                    flagged(later),
                    flagged(original),
                ));
            }
        }
    }
    eprintln!(
        "parsing continues: {} error examples, {} parser checks, {} problems",
        cases.len(),
        cases.len() * PARSERS.len(),
        problems.len()
    );
    match problems.is_empty() {
        true => Ok(()),
        false => Err(problems.join("\n")),
    }
}

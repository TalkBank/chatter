//! Native join-retrace publication and preview over source-derived controls.

use crate::common::{CliHarness, combined_output, stdout_string};
use std::{fs, process::Output};
use talkbank_parser_tests::test_error::TestError;

/// Each control mutates only the speech region of the complete basic reference.
/// Both declared speakers and all original header bytes come from that source.
enum JoinCase {
    Repetition,
    Dependents,
    Correction,
    NonRepeat,
    DifferentSpeaker,
    Chain,
    HeaderBarrier,
}
impl JoinCase {
    fn source(self) -> String {
        let original = include_str!("../../../../corpus/reference/core/basic-conversation.cha");
        let (header, speech) = original
            .split_once("*CHI:\t")
            .expect("first authored child speech anchor");
        assert!(speech.ends_with("@End\n"), "authored terminal End");
        let body = match self {
            Self::Repetition => "*CHI:\tI want and [/] .\n*CHI:\tand the cat .\n",
            Self::Dependents => {
                "*CHI:\t<the dog> [/] .\n%mor:\tdet:art|the noun|dog .\n%gra:\t1|2|DET 2|0|ROOT 3|2|PUNCT\n*CHI:\tthe dog runs .\n%mor:\tdet:art|the noun|dog verb|run-3S .\n%gra:\t1|2|DET 2|3|NSUBJ 3|0|ROOT 4|3|PUNCT\n"
            }
            Self::Correction => "*CHI:\tthe cat [//] .\n*CHI:\tthe dog runs .\n",
            Self::NonRepeat => "*CHI:\t要 去 [/] .\n*CHI:\t我 要 去 公 園 .\n",
            Self::DifferentSpeaker => "*CHI:\t要 去 [/] .\n*MOT:\t要 去 公 園 .\n",
            Self::Chain => "*CHI:\tthe [/] .\n*CHI:\tthe dog [/] .\n*CHI:\tthe dog runs .\n",
            Self::HeaderBarrier => {
                "*CHI:\tthe dog [/] .\n@Comment:\tchild paused\n*CHI:\tthe dog runs .\n"
            }
        };
        format!("{header}{body}@End\n")
    }
}

enum Scope {
    Default,
    Corrections,
    All,
}
struct Apply;
struct Preview;
trait JoinMode {
    fn configure(&self, command: &mut assert_cmd::Command);
}
impl JoinMode for Apply {
    fn configure(&self, command: &mut assert_cmd::Command) {
        command.arg("--apply");
    }
}
impl JoinMode for Preview {
    fn configure(&self, _command: &mut assert_cmd::Command) {}
}

/// Native effects retain the actual request and its complete source expectation.
struct PreparedJoin<'adapter> {
    harness: &'adapter CliHarness,
    directory: tempfile::TempDir,
    source: String,
}
struct ObservedJoin<'adapter, Mode> {
    request: PreparedJoin<'adapter>,
    output: Output,
    _mode: Mode,
}
struct PublishedJoin<'adapter> {
    observed: ObservedJoin<'adapter, Apply>,
    text: String,
}
impl<'adapter> PreparedJoin<'adapter> {
    fn run<Mode: JoinMode>(
        self,
        scope: Scope,
        mode: Mode,
    ) -> Result<ObservedJoin<'adapter, Mode>, TestError> {
        let mut command = self.harness.chatter_cmd();
        command.args(["experimental", "transform", "join-retrace"]);
        mode.configure(&mut command);
        match scope {
            Scope::Default => {}
            Scope::Corrections => {
                command.args(["--scope", "corrections"]);
            }
            Scope::All => {
                command.args(["--scope", "all"]);
            }
        }
        let output = command
            .arg(self.directory.path().join("input.cha"))
            .output()?;
        Ok(ObservedJoin {
            request: self,
            output,
            _mode: mode,
        })
    }
}
impl<Mode> ObservedJoin<'_, Mode> {
    fn qualify(&self) {
        assert_eq!(
            self.output.status.code(),
            Some(0),
            "{}",
            combined_output(&self.output)
        );
    }
    fn unchanged(self) -> Output {
        self.qualify();
        assert_eq!(
            fs::read_to_string(self.request.directory.path().join("input.cha")).unwrap(),
            self.request.source
        );
        self.output
    }
}
impl<'adapter> ObservedJoin<'adapter, Apply> {
    fn published(self, expected_main: &str) -> PublishedJoin<'adapter> {
        self.qualify();
        let text = fs::read_to_string(self.request.directory.path().join("input.cha")).unwrap();
        assert_eq!(
            text.lines()
                .filter(|line| line.starts_with('*'))
                .collect::<Vec<_>>(),
            [expected_main]
        );
        PublishedJoin {
            observed: self,
            text,
        }
    }
}
impl PublishedJoin<'_> {
    fn validate(self) -> Result<(), TestError> {
        let output = self.observed.request.harness.run_validate(
            &self.observed.request.directory.path().join("input.cha"),
            &["--refresh-cache"],
        )?;
        assert_eq!(
            output.status.code(),
            Some(0),
            "{}",
            combined_output(&output)
        );
        Ok(())
    }
}
fn prepare(harness: &CliHarness, case: JoinCase) -> Result<PreparedJoin<'_>, TestError> {
    let source = case.source();
    let directory = tempfile::tempdir()?;
    fs::write(directory.path().join("input.cha"), &source)?;
    Ok(PreparedJoin {
        harness,
        directory,
        source,
    })
}

// Test concurrency chatter-join-retrace-tests-isolation: each test owns its source directory and
// isolated child configuration. Native completion precedes readback and validation. No process-
// wide environment or cache is mutated.

// Test state chatter-join-retrace-tests-state: one isolated CliHarness and owned directory hold
// the actual source and native child. Closed JoinCase controls replace only the full basic
// reference speech region while retaining its actual speaker declarations and headers. Published
// states read the actual file and five journeys invoke native validation on that same path. No
// network or live clock is required.

/// Guards: Default CLI join writes the exact single repeated main line and validates it
/// Kind: journey
/// Not a type: The scope requirement carries retrace material only for repeated-word admission.
///   EligibleJoin owns its successor and exclusively borrows its actual target until consuming
///   apply. Native PreparedJoin consumes into an observation retaining its source directory and
///   isolated adapter. Exact status and main-line readback alone create PublishedJoin whose
///   validation uses that same native path.  The actual default argument route must publish one
///   complete main line from the derived source and actual native validation must accept its
///   on-disk result.
/// State: [chatter-join-retrace-tests-state]
/// Concurrency: [chatter-join-retrace-tests-isolation]
#[test]
fn joins_obvious_dangling_retrace_no_dependent_tiers() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    prepare(&harness, JoinCase::Repetition)?
        .run(Scope::Default, Apply)?
        .published("*CHI:\tI want and [/] and the cat .")
        .validate()
}
/// Guards: Native join drops and reports exactly four dependent tiers while preserving main speech
/// Kind: journey
/// Not a type: The scope requirement carries retrace material only for repeated-word admission.
///   EligibleJoin owns its successor and exclusively borrows its actual target until consuming
///   apply. Native PreparedJoin consumes into an observation retaining its source directory and
///   isolated adapter. Exact status and main-line readback alone create PublishedJoin whose
///   validation uses that same native path.  The actual command must remove both mor and gra sets
///   emit the four-tier loss receipt and publish CHAT accepted by native validation.
/// State: [chatter-join-retrace-tests-state]
/// Concurrency: [chatter-join-retrace-tests-isolation]
#[test]
fn joins_obvious_case_dropping_dependent_tiers() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let joined = prepare(&harness, JoinCase::Dependents)?
        .run(Scope::Default, Apply)?
        .published("*CHI:\t<the dog> [/] the dog runs .");
    assert!(!joined.text.contains("%mor:") && !joined.text.contains("%gra:"));
    let report = stdout_string(&joined.observed.output);
    assert!(report.contains("re-morphotag"), "{report}");
    assert!(report.contains("4 tier(s) dropped total"), "{report}");
    joined.validate()
}
/// Guards: Default CLI scope preserves the complete correction source and reports no join
/// Kind: contract
/// Not a type: The scope requirement carries retrace material only for repeated-word admission.
///   EligibleJoin owns its successor and exclusively borrows its actual target until consuming
///   apply. Native PreparedJoin consumes into an observation retaining its source directory and
///   isolated adapter. Exact status and main-line readback alone create PublishedJoin whose
///   validation uses that same native path.  Omitted scope argument must choose repetition-only
///   admission. Actual file bytes and no-join output qualify its native no-effect route.
/// State: [chatter-join-retrace-tests-state]
/// Concurrency: [chatter-join-retrace-tests-isolation]
#[test]
fn does_not_join_correction_retrace() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let output = prepare(&harness, JoinCase::Correction)?
        .run(Scope::Default, Apply)?
        .unchanged();
    assert!(stdout_string(&output).contains("No OBVIOUS dangling-retrace"));
    Ok(())
}
/// Guards: Explicit corrections option publishes the complete corrected main line
/// Kind: journey
/// Not a type: The scope requirement carries retrace material only for repeated-word admission.
///   EligibleJoin owns its successor and exclusively borrows its actual target until consuming
///   apply. Native PreparedJoin consumes into an observation retaining its source directory and
///   isolated adapter. Exact status and main-line readback alone create PublishedJoin whose
///   validation uses that same native path.  Raw corrections option must select its typed scope and
///   actual in-place publication must retain the correction marker and successor accepted by native
///   validation.
/// State: [chatter-join-retrace-tests-state]
/// Concurrency: [chatter-join-retrace-tests-isolation]
#[test]
fn scope_corrections_joins_full_correction_retrace() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    prepare(&harness, JoinCase::Correction)?
        .run(Scope::Corrections, Apply)?
        .published("*CHI:\tthe cat [//] the dog runs .")
        .validate()
}
/// Guards: Native correction preview reports one proposed join and preserves every source byte
/// Kind: contract
/// Not a type: The scope requirement carries retrace material only for repeated-word admission.
///   EligibleJoin owns its successor and exclusively borrows its actual target until consuming
///   apply. Native PreparedJoin consumes into an observation retaining its source directory and
///   isolated adapter. Exact status and main-line readback alone create PublishedJoin whose
///   validation uses that same native path.  Actual omitted apply must select preview and report
///   exactly one proposed join before complete native source readback establishes its no-write
///   effect.
/// State: [chatter-join-retrace-tests-state]
/// Concurrency: [chatter-join-retrace-tests-isolation]
#[test]
fn scope_corrections_dry_run_reports_without_modifying() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let output = prepare(&harness, JoinCase::Correction)?
        .run(Scope::Corrections, Preview)?
        .unchanged();
    let report = stdout_string(&output);
    assert!(
        report.contains("[dry-run]") && report.contains("would join 1 utterance(s)"),
        "{report}"
    );
    Ok(())
}
/// Guards: Explicit all option publishes the nonrepeating Unicode continuation
/// Kind: journey
/// Not a type: The scope requirement carries retrace material only for repeated-word admission.
///   EligibleJoin owns its successor and exclusively borrows its actual target until consuming
///   apply. Native PreparedJoin consumes into an observation retaining its source directory and
///   isolated adapter. Exact status and main-line readback alone create PublishedJoin whose
///   validation uses that same native path.  Actual all option must choose the broad typed scope
///   and publish the precise Unicode line accepted by native validation. The existing in-memory
///   scope ladder covers conservative choices.
/// State: [chatter-join-retrace-tests-state]
/// Concurrency: [chatter-join-retrace-tests-isolation]
#[test]
fn scope_all_joins_nonrepeat_partial_retrace() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    prepare(&harness, JoinCase::NonRepeat)?
        .run(Scope::All, Apply)?
        .published("*CHI:\t要 去 [/] 我 要 去 公 園 .")
        .validate()
}
/// Guards: Broad CLI scope preserves the complete differently spoken source
/// Kind: contract
/// Not a type: The scope requirement carries retrace material only for repeated-word admission.
///   EligibleJoin owns its successor and exclusively borrows its actual target until consuming
///   apply. Native PreparedJoin consumes into an observation retaining its source directory and
///   isolated adapter. Exact status and main-line readback alone create PublishedJoin whose
///   validation uses that same native path.  The derived reference retains both actual CHI and MOT
///   declarations. Their distinct source codes must prevent native publication despite broad
///   material policy.
/// State: [chatter-join-retrace-tests-state]
/// Concurrency: [chatter-join-retrace-tests-isolation]
#[test]
fn scope_all_does_not_join_different_speaker() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    prepare(&harness, JoinCase::DifferentSpeaker)?
        .run(Scope::All, Apply)?
        .unchanged();
    Ok(())
}
/// Guards: One native invocation collapses the entire retrace chain and reports two joins
/// Kind: journey
/// Not a type: The scope requirement carries retrace material only for repeated-word admission.
///   EligibleJoin owns its successor and exclusively borrows its actual target until consuming
///   apply. Native PreparedJoin consumes into an observation retaining its source directory and
///   isolated adapter. Exact status and main-line readback alone create PublishedJoin whose
///   validation uses that same native path.  The three-turn byte control must publish exactly one
///   complete main line and its two-join receipt with native validation accepting the actual
///   result.
/// State: [chatter-join-retrace-tests-state]
/// Concurrency: [chatter-join-retrace-tests-isolation]
#[test]
fn chain_of_dangling_retraces_collapses_and_validates() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let joined = prepare(&harness, JoinCase::Chain)?
        .run(Scope::All, Apply)?
        .published("*CHI:\tthe [/] the dog [/] the dog runs .");
    assert!(stdout_string(&joined.observed.output).contains("Joined 2 utterance(s)"));
    joined.validate()
}
/// Guards: Intervening header blocks native joining and preserves every original byte
/// Kind: contract
/// Not a type: The scope requirement carries retrace material only for repeated-word admission.
///   EligibleJoin owns its successor and exclusively borrows its actual target until consuming
///   apply. Native PreparedJoin consumes into an observation retaining its source directory and
///   isolated adapter. Exact status and main-line readback alone create PublishedJoin whose
///   validation uses that same native path.  The anchored Comment insertion must keep both speech
///   lines and the complete header in their original positions. Actual whole-file readback
///   qualifies that policy at the native command boundary.
/// State: [chatter-join-retrace-tests-state]
/// Concurrency: [chatter-join-retrace-tests-isolation]
#[test]
fn does_not_join_across_intervening_header() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    prepare(&harness, JoinCase::HeaderBarrier)?
        .run(Scope::All, Apply)?
        .unchanged();
    Ok(())
}

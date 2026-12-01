// Test code: the panic-family clippy lints are relaxed by policy
// (assertions and fixture unwraps are the testing idiom); the
// workspace [lints] table holds production code to deny.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::todo,
    clippy::unimplemented
)]

//! Integration tests for the streaming validation runner, config and stats.

use talkbank_model::validation::AlignmentValidation;
use talkbank_transform::{
    ParserKind, RoundtripCheck, RunEnding, ValidationConfig, ValidationEvent,
    validate_directory_streaming,
};

/// Minimal valid CHAT file content for temp directory tests.
const VALID_CHAT: &str = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Child\n@ID:\teng|corpus|CHI|||||Child|||\n*CHI:\thello world .\n%mor:\tn|hello n|world .\n@End\n";

/// Invalid CHAT content (missing @End).
const INVALID_CHAT: &str =
    "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Child\n*CHI:\thello .\n";

// ===== Config (3 tests) =====

/// Guards: Default validation policy selects alignment tree-sitter and skipped roundtrip.
/// Kind: policy
/// Not a type: ValidationConfig uses closed alignment roundtrip and parser selectors, whose initial
///   selection remains a public semantic default. The public default constructor must select
///   IncludeTierAlignment TreeSitter and Skip rather than another legal configuration.
/// State: none
/// Concurrency: none
#[test]
fn default_config_values() {
    let config = ValidationConfig::default();
    assert_eq!(config.parser_kind, ParserKind::TreeSitter);
    assert_eq!(
        config.alignment,
        AlignmentValidation::IncludeTierAlignment,
        "Default should enable alignment checking"
    );
    assert_eq!(
        config.roundtrip,
        RoundtripCheck::Skip,
        "Default should disable roundtrip"
    );
}

/// An admitted complete event transcript. Only capture constructs it, after
/// consuming discovery/start, all file outcomes, terminal ending and channel EOF.
struct ObservedRun {
    discovered: usize,
    files: Vec<talkbank_transform::FileCompleteEvent>,
    ending: RunEnding,
}

impl ObservedRun {
    fn capture(events: impl IntoIterator<Item = ValidationEvent>) -> Self {
        let mut events = events.into_iter();
        assert!(matches!(events.next(), Some(ValidationEvent::Discovering)));
        let Some(ValidationEvent::Started { total_files }) = events.next() else {
            panic!("discovery must produce Started");
        };
        let mut files = Vec::new();
        for event in events.by_ref() {
            match event {
                ValidationEvent::FileComplete(file) => files.push(file),
                ValidationEvent::Finished(ending) => {
                    assert!(
                        events.next().is_none(),
                        "terminal event must close the stream"
                    );
                    return Self {
                        discovered: total_files,
                        files,
                        ending,
                    };
                }
                ValidationEvent::Discovering | ValidationEvent::Started { .. } => {
                    panic!("discovery repeated after start")
                }
            }
        }
        panic!("event stream closed before its terminal outcome")
    }
}

fn run_directory(path: &std::path::Path) -> ObservedRun {
    let config = ValidationConfig {
        alignment: AlignmentValidation::Structure,
        jobs: Some(std::num::NonZeroUsize::MIN),
        ..ValidationConfig::default()
    };
    let (events, _cancel) =
        validate_directory_streaming(path, &talkbank_transform::ValidationRun::uncached(config));
    ObservedRun::capture(events)
}

/// Helper: write a .cha file into a directory.
fn write_cha_file(dir: &std::path::Path, name: &str, content: &str) -> std::io::Result<()> {
    let path = dir.join(name);
    std::fs::write(path, content)
}

// Test concurrency talkbank-transform-validation-runner-tests-isolation: a single configured
// worker processes each owned population. The canceller remains alive until stream capture
// completes; no shared cache global settings or sleeps are used.

// Test state talkbank-transform-validation-runner-tests-state: each journey owns a unique TempDir
// and the literal files it scans, plus the actual discovery/worker threads and event channel.
// ObservedRun retains the resulting typed observations after channel completion.

/// Guards: Directory validation discovers and completes every supplied valid file.
/// Kind: journey
/// Not a type: The runner owns its terminal transition and typed file outcomes. ObservedRun
///   consumes the real event stream and admits discovery start outcomes terminal ending and EOF
///   once, replacing independent saw flags and duplicated event loops. The actual two-file
///   directory must produce two completed outcomes and a complete two-file zero-invalid snapshot.
/// State: [talkbank-transform-validation-runner-tests-state]
/// Concurrency: [talkbank-transform-validation-runner-tests-isolation]
#[test]
fn validate_directory_with_valid_files() -> Result<(), Box<dyn std::error::Error>> {
    let directory = tempfile::tempdir()?;
    write_cha_file(directory.path(), "valid1.cha", VALID_CHAT)?;
    write_cha_file(directory.path(), "valid2.cha", VALID_CHAT)?;
    let observed = run_directory(directory.path());
    assert_eq!(observed.discovered, 2);
    assert_eq!(observed.files.len(), 2);
    let RunEnding::Complete(completed) = observed.ending else {
        panic!("complete run");
    };
    assert_eq!(completed.snapshot().total_files().get(), 2);
    assert_eq!(completed.snapshot().invalid_files(), 0);
    Ok(())
}

/// Guards: Directory validation retains diagnostics and invalid counts for rejected content.
/// Kind: journey
/// Not a type: The runner owns its terminal transition and typed file outcomes. ObservedRun
///   consumes the real event stream and admits discovery start outcomes terminal ending and EOF
///   once, replacing independent saw flags and duplicated event loops. The actual missing-End file
///   must produce one diagnostic-bearing file outcome and exactly one invalid completed file.
/// State: [talkbank-transform-validation-runner-tests-state]
/// Concurrency: [talkbank-transform-validation-runner-tests-isolation]
#[test]
fn validate_directory_with_invalid_file() -> Result<(), Box<dyn std::error::Error>> {
    let directory = tempfile::tempdir()?;
    write_cha_file(directory.path(), "bad.cha", INVALID_CHAT)?;
    let observed = run_directory(directory.path());
    assert_eq!(observed.discovered, 1);
    let [file] = observed.files.as_slice() else {
        panic!("one actual file outcome");
    };
    assert!(file.status.shown().is_some());
    let RunEnding::Complete(completed) = observed.ending else {
        panic!("complete run");
    };
    assert_eq!(completed.snapshot().invalid_files(), 1);
    Ok(())
}

/// Guards: An empty directory produces its explicit no-input ending.
/// Kind: journey
/// Not a type: The runner owns its terminal transition and typed file outcomes. ObservedRun
///   consumes the real event stream and admits discovery start outcomes terminal ending and EOF
///   once, replacing independent saw flags and duplicated event loops. The actual empty directory
///   must discover zero files emit no file outcome and terminate with NothingFound.
/// State: [talkbank-transform-validation-runner-tests-state]
/// Concurrency: [talkbank-transform-validation-runner-tests-isolation]
#[test]
fn validate_directory_empty() -> Result<(), Box<dyn std::error::Error>> {
    let directory = tempfile::tempdir()?;
    let observed = run_directory(directory.path());
    assert_eq!(observed.discovered, 0);
    assert!(observed.files.is_empty());
    assert_eq!(observed.ending, RunEnding::NothingFound);
    Ok(())
}

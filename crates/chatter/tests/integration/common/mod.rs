#![allow(dead_code)]

//! Shared CLI integration-test harness for `chatter`.

pub mod closed_stdout;
pub mod command_surface;
pub mod json_output;
#[cfg(unix)]
pub mod terminal;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;

use serde_json::Value;
use talkbank_parser_tests::test_error::TestError;
use tempfile::{TempDir, tempdir};

/// Cache root shared by every CLI subprocess that does not stand up its own
/// [`CliHarness`].
///
/// Created once per test binary and kept alive for its whole run.
static SHARED_CACHE_DIR: std::sync::OnceLock<TempDir> = std::sync::OnceLock::new();

/// An explicitly selected program path, admitted before constructing a command.
/// Admission is a filesystem observation; spawning still checks executability.
struct TestProgram(PathBuf);

impl TestProgram {
    fn admit(
        path: PathBuf,
        observe_regular_file: impl FnOnce(&Path) -> std::io::Result<()>,
    ) -> std::io::Result<Self> {
        if !path.is_absolute() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "the test program must be an absolute regular-file path",
            ));
        }
        observe_regular_file(&path)?;
        Ok(Self(path))
    }

    fn at(path: PathBuf) -> std::io::Result<Self> {
        Self::admit(path, |path| {
            if fs::metadata(path)?.is_file() {
                Ok(())
            } else {
                Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "the test program must be a regular file",
                ))
            }
        })
    }

    fn selected() -> std::io::Result<Self> {
        let path = match std::env::var_os("TALKBANK_CHATTER_TEST_BINARY") {
            Some(path) => {
                let path = PathBuf::from(path);
                eprintln!("CLI test program: {}", path.display());
                path
            }
            None => PathBuf::from(env!("CARGO_BIN_EXE_chatter")),
        };
        Self::at(path)
    }

    fn command(&self) -> assert_cmd::Command {
        assert_cmd::Command::new(&self.0)
    }
}

/// Guards: Program admission refuses relative inputs and preserves exact observation errors.
/// Kind: contract
/// Not a type: TestProgram admits an absolute selected path through one regular-file observation.
///   CliHarness and the shared command owner retain that admitted selection across commands;
///   spawning still observes actual execution failure. Scripted metadata outcomes pin
///   InvalidInput/NotFound propagation without directories. One actual Cargo-binary metadata
///   observation qualifies the filesystem adapter.
/// State: The negative matrix uses a pure observation closure. One read-only metadata probe of the
///   actual Cargo-built binary qualifies the real adapter. No scratch directories or child
///   processes are needed.
/// Concurrency: none
#[test]
fn native_program_selection_refuses_relative_directory_and_missing_paths() {
    assert!(matches!(
        TestProgram::admit(PathBuf::from("chatter"), |_| panic!("relative paths cannot probe")),
        Err(error) if error.kind() == std::io::ErrorKind::InvalidInput
    ));
    let program = PathBuf::from(env!("CARGO_BIN_EXE_chatter"));
    for kind in [
        std::io::ErrorKind::InvalidInput,
        std::io::ErrorKind::NotFound,
    ] {
        let result = TestProgram::admit(program.clone(), |observed| {
            assert_eq!(observed, program);
            Err(std::io::Error::new(kind, "scripted metadata outcome"))
        });
        assert!(matches!(result, Err(error) if error.kind() == kind));
    }
    assert!(
        TestProgram::at(program).is_ok(),
        "actual Cargo program metadata adapter"
    );
}

/// A supplied missing program must fail the real child contract, never silently
/// substitute the otherwise working Cargo-produced executable.
/// Guards: An explicitly missing executable fails the actual test child without fallback.
/// Kind: journey
/// Not a type: The admitted program owner retains its selected path and cannot substitute another
///   executable on failure. A child receives a unique missing program path and must fail with the
///   admitted-program diagnostic instead of using the Cargo executable.
/// State: An owned TempDir guarantees an absent program path. A real child integration-test process
///   exercises environment selection and its startup error.
/// Concurrency: The override is set only on the child. The parent process environment and unrelated
///   test selections remain untouched.
#[test]
fn native_program_selection_missing_override_never_falls_back() {
    let directory = tempdir().expect("isolated missing program");
    let output = std::process::Command::new(std::env::current_exe().expect("test executable"))
        .args([
            "cache_identity_recovery::file_identity_recovery_cli_file_ancestor_refusal_preserves_cache",
            "--exact",
            "--nocapture",
        ])
        .env("TALKBANK_CHATTER_TEST_BINARY", directory.path().join("missing-program"))
        .output()
        .expect("actual test subprocess");
    assert!(
        !output.status.success(),
        "missing override must not fall back"
    );
    let output = combined_output(&output);
    assert!(output.contains("admitted CLI test program"), "{output}");
}

/// Build a `chatter` command whose cache CANNOT be the developer's real one.
///
/// # Why this exists rather than `cargo_bin_cmd!` at each call site
///
/// A spawned `chatter validate` writes to, and now prunes, whatever cache
/// `TALKBANK_CHAT_CACHE_DIR` (or the platform default) resolves to. Tests that
/// spawned the binary directly therefore ran against the machine's real cache:
/// their verdicts depended on state no test wrote, and they mutated a
/// user-owned artifact as a side effect. That was invisible until reachability
/// pruning landed, at which point one `cargo test` run deleted a real corpus
/// cache. Isolation is not something each test should have to remember, so the
/// only builder tests reach for provides it.
pub fn chatter_cmd() -> assert_cmd::Command {
    let cache_dir = SHARED_CACHE_DIR
        .get_or_init(|| tempdir().expect("create shared test cache dir"))
        .path();
    static PROGRAM: std::sync::OnceLock<TestProgram> = std::sync::OnceLock::new();
    let mut cmd = PROGRAM
        .get_or_init(|| TestProgram::selected().expect("admitted CLI test program"))
        .command();
    cmd.env("TALKBANK_CHAT_CACHE_DIR", cache_dir);
    cmd
}

/// Isolated integration-test harness for running the `chatter` binary.
#[allow(dead_code)]
pub struct CliHarness {
    program: TestProgram,
    _scratch: TempDir,
    home_dir: PathBuf,
    xdg_cache_home: PathBuf,
}

#[allow(dead_code)]
impl CliHarness {
    /// Create a new harness with isolated HOME and XDG cache roots.
    pub fn new() -> Result<Self, TestError> {
        let program = TestProgram::selected().expect("admitted CLI test program");
        let scratch = tempdir()?;
        let home_dir = scratch.path().join("home");
        let xdg_cache_home = home_dir.join(".cache");
        fs::create_dir_all(&xdg_cache_home)?;

        Ok(Self {
            program,
            _scratch: scratch,
            home_dir,
            xdg_cache_home,
        })
    }

    /// Build a `chatter` command configured to avoid user-machine cache state.
    ///
    /// `HOME` / `XDG_CACHE_HOME` isolate the cache on macOS and Linux,
    /// but Windows resolves the platform cache root through the Known
    /// Folder API and ignores both, so all tests shared one real cache
    /// there (racy entry counts, cross-platform CI 2026-06-12).
    /// `TALKBANK_CHAT_CACHE_DIR` is the explicit override that makes
    /// the isolation deterministic on every platform.
    pub fn chatter_cmd(&self) -> assert_cmd::Command {
        assert_cmd::Command::from_std(self.streaming_command())
    }

    /// Build an isolated command for tests that interact with a running child.
    pub fn streaming_command(&self) -> std::process::Command {
        let mut cmd = std::process::Command::new(&self.program.0);
        cmd.env("HOME", self.home_dir());
        cmd.env("XDG_CACHE_HOME", self.xdg_cache_home());
        cmd.env("TALKBANK_CHAT_CACHE_DIR", self.cache_dir());
        cmd
    }

    /// The cache directory the CLI process is pointed at. Nothing creates it
    /// until a command that writes the cache runs.
    pub fn cache_dir(&self) -> PathBuf {
        self.xdg_cache_home().join("talkbank-chat")
    }

    /// Run `chatter` and capture the subprocess output.
    pub fn run_output(&self, args: &[&str]) -> Result<Output, TestError> {
        Ok(self.chatter_cmd().args(args).output()?)
    }

    /// Run `chatter validate` for a file or directory path.
    pub fn run_validate(&self, path: &Path, extra_args: &[&str]) -> Result<Output, TestError> {
        let mut cmd = self.chatter_cmd();
        cmd.arg("validate");
        cmd.args(extra_args);
        cmd.arg(path);
        Ok(cmd.output()?)
    }

    /// HOME directory injected into the CLI process.
    pub fn home_dir(&self) -> &Path {
        &self.home_dir
    }

    /// XDG cache root injected into the CLI process.
    pub fn xdg_cache_home(&self) -> &Path {
        &self.xdg_cache_home
    }
}

/// Resolve a workspace-relative path (such as a `corpus/reference/...`
/// fixture) to an absolute path.
///
/// The shared root is admitted at runtime, so a reused test binary reads the
/// selected checkout rather than the checkout where it was compiled.
pub fn reference_fixture(relative: &str) -> PathBuf {
    talkbank_repo::root()
        .expect("runtime chatter checkout")
        .join(relative)
}

#[cfg(test)]
mod fixture_root_tests {
    use super::*;

    // Test concurrency chatter-common-isolation: fixture-root and binary overrides are set only on
    // children. Temporary roots isolate parallel tests, and the ignored child probe is explicitly
    // selected by exact name.

    // Test state chatter-common-state: the JSONL decision matrix uses in-memory process Output
    // doubles. The relocation journey alone requires temporary checkout markers, copied fixture
    // bytes and its actual child executable.

    /// Guards: Reused binaries bind fixtures to the actual runtime checkout
    /// Kind: journey
    /// Not a type: TestProgram admits an absolute executable observation, and CliHarness retains
    ///   that path and isolated roots. Runtime fixture discovery admits an actual checkout instead
    ///   of relying on the build path. CompletedValidation now owns parsed stream roles, and its
    ///   consuming singleton transition withholds file access from zero/multiple populations. Real
    ///   child environment and working-directory selection must resolve the relocated fixture tree
    ///   and refuse an explicitly invalid checkout. An admitted root type cannot establish process
    ///   environment routing.
    /// State: [chatter-common-state]
    /// Concurrency: [chatter-common-isolation]
    #[test]
    fn reused_test_binary_reads_the_runtime_checkout() -> std::io::Result<()> {
        let relocated = tempdir()?;
        for directory in ["spec/rules", "crates", "corpus/reference/core"] {
            fs::create_dir_all(relocated.path().join(directory))?;
        }
        fs::write(relocated.path().join("Cargo.toml"), "[workspace]\n")?;
        let fixture = "corpus/reference/core/basic-conversation.cha";
        fs::copy(reference_fixture(fixture), relocated.path().join(fixture))?;
        let mut probe = std::process::Command::new(std::env::current_exe()?);
        probe
            .args([
                "--exact",
                "common::fixture_root_tests::runtime_fixture_probe",
                "--ignored",
                "--nocapture",
            ])
            .current_dir(relocated.path());
        assert_success(
            &probe.env("CHATTER_REPO_ROOT", relocated.path()).output()?,
            "explicit runtime fixture root",
        );
        assert_success(
            &probe.env_remove("CHATTER_REPO_ROOT").output()?,
            "runtime fixture root discovered from working directory",
        );
        let invalid = tempdir()?;
        let rejected = probe.env("CHATTER_REPO_ROOT", invalid.path()).output()?;
        assert!(
            !rejected.status.success(),
            "invalid explicit checkout was accepted"
        );
        assert!(stderr_string(&rejected).contains("NotAChatterCheckout"));
        Ok(())
    }

    /// Guards: Relocated child probe reads its admitted runtime fixture
    /// Kind: contract
    /// Not a type: TestProgram admits an absolute executable observation, and CliHarness retains
    ///   that path and isolated roots. Runtime fixture discovery admits an actual checkout instead
    ///   of relying on the build path. CompletedValidation now owns parsed stream roles, and its
    ///   consuming singleton transition withholds file access from zero/multiple populations. The
    ///   real reused test executable must resolve and read the nonempty fixture under its current
    ///   directory. This explicitly ignored child probe is selected only by its owning relocation
    ///   journey.
    /// State: [chatter-common-state]
    /// Concurrency: [chatter-common-isolation]
    #[test]
    #[ignore = "subprocess probe selected by reused_test_binary_reads_the_runtime_checkout"]
    fn runtime_fixture_probe() -> std::io::Result<()> {
        let root = std::env::current_dir()?;
        let fixture = "corpus/reference/core/basic-conversation.cha";
        assert_eq!(
            reference_fixture(fixture).canonicalize()?,
            root.join(fixture).canonicalize()?,
        );
        assert!(!fs::read_to_string(reference_fixture(fixture))?.is_empty());
        Ok(())
    }
}

/// Write one test fixture relative to a temp root, creating parent dirs first.
pub fn write_fixture(path: &Path, relative: &str, content: &str) -> Result<PathBuf, TestError> {
    let file_path = path.join(relative);
    if let Some(parent) = file_path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&file_path, content)?;
    Ok(file_path)
}

/// Decode one subprocess stdout payload as UTF-8 lossily.
pub fn stdout_string(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// Decode one subprocess stderr payload as UTF-8 lossily.
pub fn stderr_string(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// Decode stdout and stderr together, for assertions that must match a
/// diagnostic regardless of which stream it lands on (the target stream varies
/// with `--format` / `--quiet`).
pub fn combined_output(output: &Output) -> String {
    format!("{}{}", stdout_string(output), stderr_string(output))
}

/// Assert a CLI subprocess succeeded and print captured output on failure.
pub fn assert_success(output: &Output, context: &str) {
    assert!(
        output.status.success(),
        "{context} failed\nstatus: {}\nstdout:\n{}\nstderr:\n{}",
        output.status,
        stdout_string(output),
        stderr_string(output)
    );
}

/// Assert a CLI subprocess failed and print captured output if it unexpectedly passed.
pub fn assert_failure(output: &Output, context: &str) {
    assert!(
        !output.status.success(),
        "{context} unexpectedly succeeded\nstdout:\n{}\nstderr:\n{}",
        stdout_string(output),
        stderr_string(output)
    );
}

/// Parse one subprocess stdout payload as JSON.
pub fn parse_json(output: &Output) -> Result<Value, TestError> {
    serde_json::from_slice(&output.stdout)
        .map_err(|error| TestError::Failure(format!("expected JSON output: {error}")))
}

/// Admit an entire UTF-8 JSONL stream before any record selection.
/// Empty streams are allowed (for example, an audit with no findings), but
/// blank lines, malformed JSON and invalid UTF-8 are not discarded or repaired.
pub fn parse_json_lines(bytes: &[u8]) -> Result<Vec<Value>, TestError> {
    let text = std::str::from_utf8(bytes)
        .map_err(|error| TestError::Failure(format!("expected UTF-8 JSONL: {error}")))?;
    text.lines()
        .enumerate()
        .map(|(index, line)| {
            serde_json::from_str(line).map_err(|error| {
                TestError::Failure(format!(
                    "expected JSONL record at line {}: {error}",
                    index + 1
                ))
            })
        })
        .collect()
}

/// Guards: Whole JSONL streams refuse corruption before selecting typed observations
/// Kind: wire
/// Not a type: TestProgram admits an absolute executable observation, and CliHarness retains that
///   path and isolated roots. Runtime fixture discovery admits an actual checkout instead of
///   relying on the build path. CompletedValidation now owns parsed stream roles, and its consuming
///   singleton transition withholds file access from zero/multiple populations. Exact CRLF, LF,
///   empty, malformed JSON and invalid UTF-8 bytes must be admitted as a complete stream. Pure
///   Output values additionally exercise missing/duplicate summary rejection and zero/multiple file
///   refusal before singleton access.
/// State: [chatter-common-state]
/// Concurrency: [chatter-common-isolation]
#[test]
fn json_lines_admission_rejects_corruption_before_record_selection() -> Result<(), TestError> {
    let records = parse_json_lines(b"{\"type\":\"file\"}\r\n{\"type\":\"summary\"}\n")?;
    assert_eq!(
        records,
        [
            serde_json::json!({"type": "file"}),
            serde_json::json!({"type": "summary"})
        ]
    );
    assert!(parse_json_lines(b"")?.is_empty());
    assert_eq!(parse_json_lines(b"{}")?, [serde_json::json!({})]);
    for bytes in [
        &b"{}\nprogress message\n{}\n"[..],
        &b"{}\n{broken\n"[..],
        &b"{}\n\n{}\n"[..],
        &b"{}\n  \n{}\n"[..],
        &b"{\"text\":\"\xff\"}\n"[..],
    ] {
        assert!(
            parse_json_lines(bytes).is_err(),
            "corrupt stream admitted: {bytes:?}"
        );
    }
    fn output(bytes: &[u8]) -> Output {
        #[cfg(unix)]
        use std::os::unix::process::ExitStatusExt;
        #[cfg(windows)]
        use std::os::windows::process::ExitStatusExt;
        Output {
            status: std::process::ExitStatus::from_raw(0),
            stdout: bytes.to_vec(),
            stderr: Vec::new(),
        }
    }
    use json_output::CompletedValidation;
    for bytes in [
        b"".as_slice(),
        b"{\"type\":\"file\"}\n",
        b"{\"type\":\"summary\"}\n{\"type\":\"summary\"}\n",
    ] {
        assert!(CompletedValidation::admit(output(bytes)).is_err());
    }
    let empty = CompletedValidation::admit(output(b"{\"type\":\"summary\"}\n"))?;
    assert!(empty.into_single().is_err());
    let multiple = CompletedValidation::admit(output(
        b"{\"type\":\"file\"}\n{\"type\":\"file\"}\n{\"type\":\"summary\"}\n",
    ))?;
    assert!(multiple.into_single().is_err());
    let one = CompletedValidation::admit(output(b"{\"type\":\"file\"}\n{\"type\":\"summary\"}\n"))?
        .into_single()?;
    assert_eq!(one.file()["type"], "file");
    assert_eq!(one.summary()["type"], "summary");
    Ok(())
}

/// What `chatter validate` must say about a fixture.
///
/// This replaces a bare `valid: bool` that three integration modules each
/// carried a copy of. `false` asserted only that SOMETHING was reported, so a
/// test written for one rule passed when a different rule fired instead, and
/// nothing in the source said which rule the test was actually about.
///
/// There is deliberately no "invalid, code unchecked" variant. One existed for
/// a few hours as a migration staging post while the 11 inherited `false` call
/// sites were converted; each one's real code was then determined by running
/// the fixture (E220 for digit-bearing words, E762 and E763 for the two
/// prefix-marker rules), and the variant was deleted. A weak assertion nothing
/// can express is better than one that is merely discouraged.
pub enum Verdict {
    Valid,
    /// Invalid, and this specific code must appear. Naming the code by VARIANT
    /// rather than by a string means retiring or renaming it breaks the test at
    /// compile time instead of silently matching nothing.
    Rejected(talkbank_model::ErrorCode),
}

/// Observe a source-only semantic policy through the shared native admission
/// pipeline. CompletedDiagnostics carries the one parse/review result, so a
/// policy matrix needs no filesystem, process, cache or invented effect double.
pub fn assert_source_validation(
    name: &str,
    content: &str,
    expected: Verdict,
) -> Result<(), TestError> {
    let observed = talkbank_parser_tests::from_source::diagnostics_of(
        content,
        talkbank_parser_tests::from_source::Rules::Default,
    )?;
    let errors = observed.diagnostics();
    match expected {
        Verdict::Valid => assert!(
            errors.iter().all(|error| !error.is_error()),
            "{name}: {errors:?}",
        ),
        Verdict::Rejected(code) => {
            assert!(
                errors.iter().any(|error| error.code == code),
                "{name}: expected {code}, observed {errors:?}",
            )
        }
    }
    Ok(())
}

/// Write `content` to a temp file and assert `chatter validate`'s verdict.
///
/// The count is on stdout and the diagnostic on stderr, so a specific-code
/// expectation asserts on both streams: `Invalid: 1` pins that the file was
/// rejected at invalidity severity, and `error[CODE]` pins which rule did it.
/// Neither implies the other.
pub fn assert_validation(name: &str, content: &str, expected: Verdict) -> Result<(), TestError> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join(name);
    std::fs::write(&path, content)?;

    let assertion = chatter_cmd().arg("validate").arg(&path).assert();
    match expected {
        Verdict::Valid => {
            assertion
                .success()
                .stdout(predicates::str::contains("Invalid: 0"));
        }
        Verdict::Rejected(code) => {
            assertion
                .failure()
                .stdout(predicates::str::contains("Invalid: 1"))
                .stderr(predicates::str::contains(format!(
                    "error[{}]",
                    code.as_str()
                )));
        }
    }
    Ok(())
}

//! Exercise the actual executable with the editor's stdin pipe kept open.

use std::fmt::Display;
use std::io::{self, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

mod completion;
mod diagnostics;
mod execute_commands;
mod gem_navigation;
mod line_endings;
mod protocol;
mod scoped_find;
mod speakers;
mod workspace_symbols;

const DEADLINE: Duration = Duration::from_secs(10);

use protocol::{Inbox, StdoutReader};

/// A native program path admitted before process construction. The operating
/// system still decides whether the observed file can actually be executed.
struct TestProgram(PathBuf);

impl TestProgram {
    fn at(path: PathBuf) -> std::io::Result<Self> {
        if !path.is_absolute() || !std::fs::metadata(&path)?.is_file() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "the test program must be an absolute regular-file path",
            ));
        }
        Ok(Self(path))
    }

    fn selected() -> std::io::Result<Self> {
        let path = match std::env::var_os("TALKBANK_LSP_TEST_BINARY") {
            Some(path) => {
                let path = PathBuf::from(path);
                eprintln!("LSP test program: {}", path.display());
                path
            }
            None => PathBuf::from(env!("CARGO_BIN_EXE_talkbank-lsp")),
        };
        Self::at(path)
    }

    fn command(self) -> Command {
        Command::new(self.0)
    }
}

/// Guards: Test-program admission distinguishes relative, directory, missing and selected
///   executable inputs, including the packaged executable selected on another machine.
/// Kind: boundary
/// Not a type: TestProgram privately admits an absolute regular file before process construction.
///   The operating system retains authority over executable availability, and an explicit override
///   cannot silently select another program. The supplied relative name directory owned missing
///   child and runtime-selected program must produce the exact InvalidInput, NotFound or admitted
///   outcome on the executing filesystem.
/// State: An owned temporary missing-path namespace and filesystem metadata for the selected
///   executable.
/// Concurrency: Each test owns its temporary namespace and reads the process's existing selection.
#[test]
fn native_program_selection_refuses_relative_directory_and_missing_paths() {
    assert!(matches!(
        TestProgram::at(PathBuf::from("talkbank-lsp")),
        Err(error) if error.kind() == std::io::ErrorKind::InvalidInput
    ));
    let directory = std::env::temp_dir();
    assert!(matches!(
        TestProgram::at(directory),
        Err(error) if error.kind() == std::io::ErrorKind::InvalidInput
    ));
    let directory = tempfile::tempdir().expect("owned missing-program namespace");
    let missing = directory.path().join("missing-program");
    assert!(matches!(
        TestProgram::at(missing),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound
    ));
    TestProgram::selected().expect("runtime-selected test program");
}

/// Guards: A refused explicit executable override cannot launch the default server.
/// Kind: boundary
/// Not a type: TestProgram privately admits an absolute regular file before process construction.
///   The operating system retains authority over executable availability, and an explicit override
///   cannot silently select another program. The real nested test process with an owned
///   missing-program override must fail at program admission and retain that failure text.
/// State: Each contract owns a temporary missing-path namespace and inspects actual filesystem
///   metadata. The override contract also owns one real test subprocess with its scoped environment
///   override.
/// Concurrency: Unique temporary paths and child-only environment changes isolate parallel tests
///   without mutating the parent environment or installed programs.
#[test]
fn native_program_selection_missing_override_never_falls_back() {
    let executable = std::env::current_exe().expect("test executable");
    let directory = tempfile::tempdir().expect("owned missing-program namespace");
    let missing = directory.path().join("missing-program");
    let output = Command::new(executable)
        .args([
            "stdio_lifecycle::shutdown_then_exit_does_not_require_stdin_eof",
            "--exact",
            "--nocapture",
        ])
        .env("TALKBANK_LSP_TEST_BINARY", missing)
        .output()
        .expect("actual test subprocess");
    assert!(
        !output.status.success(),
        "missing override must not fall back"
    );
    let output = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.contains("admitted LSP test program"), "{output}");
}

struct EditorProcess {
    child: Child,
    reader: Option<StdoutReader>,
}

impl EditorProcess {
    fn finish_reader(&mut self) -> io::Result<()> {
        self.reader
            .take()
            .expect("owned stdout reader")
            .join()
            .expect("stdout reader thread completed")
    }

    fn require_message(
        &mut self,
        result: Result<Value, RecvTimeoutError>,
        expected: impl Display,
    ) -> Value {
        match result {
            Ok(message) => message,
            Err(RecvTimeoutError::Timeout) => panic!("deadline elapsed waiting for {expected}"),
            Err(RecvTimeoutError::Disconnected) => {
                let output = self.finish_reader();
                let status = self.child.try_wait();
                match output {
                    Ok(()) => {
                        panic!("LSP stdout closed before {expected}; child status: {status:?}")
                    }
                    Err(error) => panic!(
                        "LSP stdout failed before {expected}: {error}; child status: {status:?}"
                    ),
                }
            }
        }
    }
}

struct StdinClosed;

struct Editor<Input = ChildStdin> {
    process: EditorProcess,
    input: Input,
    inbox: Inbox,
}

impl Editor {
    fn start() -> Self {
        let child = TestProgram::selected()
            .expect("admitted LSP test program")
            .command()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap();
        let mut process = EditorProcess {
            child,
            reader: None,
        };
        let input = process
            .child
            .stdin
            .take()
            .expect("spawned process has piped stdin");
        let output = BufReader::new(process.child.stdout.take().expect("piped stdout"));
        let (reader, inbox) = Inbox::read_from(output);
        process.reader = Some(reader);
        Self {
            process,
            input,
            inbox,
        }
    }

    fn send(&mut self, message: Value) {
        let payload = serde_json::to_vec(&message).unwrap();
        let input = &mut self.input;
        write!(input, "Content-Length: {}\r\n\r\n", payload.len()).unwrap();
        input.write_all(&payload).unwrap();
        input.flush().unwrap();
    }

    fn notification_matching(&mut self, matches: impl Fn(&Value) -> bool) -> Value {
        let result = self.inbox.notification(matches);
        self.process.require_message(result, "notification")
    }

    fn response(&mut self, id: u64) -> Value {
        let result = self.inbox.reply(id);
        self.process
            .require_message(result, format_args!("reply {id}"))
    }

    fn initialize(&mut self) {
        self.initialize_with_capabilities(json!({
            "workspace":{"workspaceEdit":{"documentChanges":true}}
        }));
    }

    fn initialize_with_capabilities(&mut self, capabilities: Value) -> Value {
        self.send(json!({"jsonrpc":"2.0", "id":1, "method":"initialize",
            "params":{"processId":null,"rootUri":null,"capabilities":capabilities}}));
        let response = self.response(1);
        assert!(response["result"]["capabilities"].is_object());
        self.send(json!({"jsonrpc":"2.0","method":"initialized","params":{}}));
        response
    }

    fn close_stdin(self) -> Editor<StdinClosed> {
        let Self {
            process,
            input,
            inbox,
        } = self;
        drop(input);
        Editor {
            process,
            input: StdinClosed,
            inbox,
        }
    }
}

impl<Input> Editor<Input> {
    fn expect_exit(mut self, code: i32) {
        let deadline = Instant::now() + DEADLINE;
        loop {
            if let Some(status) = self.process.child.try_wait().unwrap() {
                assert_eq!(status.code(), Some(code));
                self.process
                    .finish_reader()
                    .expect("stdout reader completed without malformed frames");
                return;
            }
            assert!(
                Instant::now() < deadline,
                "LSP failed to exit while editor retained stdin"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

impl Drop for EditorProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
    }
}

/// Guards: Successful shutdown waits for exit and then terminates while stdin remains open.
/// Kind: boundary
/// Not a type: Editor owns an admitted native executable and open stdin. Closing stdin consumes it
///   into Editor<StdinClosed>, which has no send method. Exit observation consumes either editor
///   state and joins the owned stdout reader; process cleanup also covers failed setup and
///   unwinding. A real null success consumes the live editor into ShutdownEditor. The child must
///   still be alive in that state and return code zero after exit while stdin is held open.
/// State: [lsp-server-child]
/// Concurrency: [lsp-trace-isolation]
#[test]
fn shutdown_then_exit_does_not_require_stdin_eof() {
    let mut editor = Editor::start();
    editor.initialize();
    let mut stopped = editor.shutdown(2);
    stopped.assert_running();
    stopped.exit();
}

/// Guards: Exit after initialization without accepted shutdown returns failure.
/// Kind: boundary
/// Not a type: Editor owns an admitted native executable and open stdin. Closing stdin consumes it
///   into Editor<StdinClosed>, which has no send method. Exit observation consumes either editor
///   state and joins the owned stdout reader; process cleanup also covers failed setup and
///   unwinding. The actual framed exit notification must terminate the child with status one.
/// State: [lsp-server-child]
/// Concurrency: [lsp-trace-isolation]
#[test]
fn exit_without_shutdown_is_unsuccessful() {
    let mut editor = Editor::start();
    editor.initialize();
    editor.send(json!({"jsonrpc":"2.0","method":"exit"}));
    editor.expect_exit(1);
}

/// Guards: Exit before protocol initialization returns failure.
/// Kind: boundary
/// Not a type: Editor owns an admitted native executable and open stdin. Closing stdin consumes it
///   into Editor<StdinClosed>, which has no send method. Exit observation consumes either editor
///   state and joins the owned stdout reader; process cleanup also covers failed setup and
///   unwinding. The actual child must terminate with status one when exit is the first supplied
///   notification.
/// State: [lsp-server-child]
/// Concurrency: [lsp-trace-isolation]
#[test]
fn exit_before_initialize_is_unsuccessful() {
    let mut editor = Editor::start();
    editor.send(json!({"jsonrpc":"2.0","method":"exit"}));
    editor.expect_exit(1);
}

/// Guards: Malformed shutdown cannot grant the successful-exit protocol state.
/// Kind: boundary
/// Not a type: Editor owns an admitted native executable and open stdin. Closing stdin consumes it
///   into Editor<StdinClosed>, which has no send method. Exit observation consumes either editor
///   state and joins the owned stdout reader; process cleanup also covers failed setup and
///   unwinding. The actual null-params shutdown must return an error and the following exit must
///   retain status one.
/// State: [lsp-server-child]
/// Concurrency: [lsp-trace-isolation]
#[test]
fn rejected_shutdown_does_not_authorize_successful_exit() {
    let mut editor = Editor::start();
    editor.initialize();
    editor.send(json!({"jsonrpc":"2.0","id":2,"method":"shutdown","params":null}));
    assert!(editor.response(2)["error"].is_object());
    editor.send(json!({"jsonrpc":"2.0","method":"exit"}));
    editor.expect_exit(1);
}

/// Guards: Closing the input capability stops the initialized server through real EOF.
/// Kind: boundary
/// Not a type: Editor owns an admitted native executable and open stdin. Closing stdin consumes it
///   into Editor<StdinClosed>, which has no send method. Exit observation consumes either editor
///   state and joins the owned stdout reader; process cleanup also covers failed setup and
///   unwinding. Consuming the actual stdin pipe must allow the child to terminate with zero status
///   through the closed-input editor state.
/// State: [lsp-server-child]
/// Concurrency: [lsp-trace-isolation]
#[test]
fn stdin_eof_still_stops_the_server() {
    let mut editor = Editor::start();
    editor.initialize();
    editor.close_stdin().expect_exit(0);
}

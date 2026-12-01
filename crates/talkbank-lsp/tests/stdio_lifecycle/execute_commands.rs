//! A command failure must never masquerade as a successful replacement string.

use super::Editor;
use serde_json::{Value, json};

const URI: &str = "file:///command-admission.cha";
const SOURCE: &str = include_str!("../../../../corpus/reference/tiers/mor-gra.cha");

fn execute(editor: &mut Editor, id: u64, command: &str, arguments: Value) -> Value {
    editor.send(
        json!({"jsonrpc":"2.0","id":id,"method":"workspace/executeCommand",
        "params":{"command":command,"arguments":arguments}}),
    );
    editor.response(id)
}

fn error(response: &Value, code: i64) -> bool {
    response.get("result").is_none()
        && response["error"]["code"] == code
        && response["error"]["message"]
            .as_str()
            .is_some_and(|s| !s.is_empty())
}

/// Guards: Every actual advertised command enforces its typed wire argument admission.
/// Kind: boundary
/// Not a type: Revision snapshots and prepared edits carry model/source/session admission inside
///   the server. The raw framed client deliberately supplies external messages; publication
///   matching names the exact URI and producer version before any result comparison. The native
///   initialization inventory must be nonempty and every empty-argument request plus the unknown
///   command must return invalid-params.
/// State: [lsp-server-child]
/// Concurrency: [lsp-trace-isolation]
#[test]
fn every_advertised_command_refuses_malformed_arguments() {
    let mut editor = Editor::start();
    let initialized = editor.initialize_with_capabilities(json!({}));
    let commands = initialized["result"]["capabilities"]["executeCommandProvider"]["commands"]
        .as_array()
        .expect("advertised command list");
    assert!(!commands.is_empty());
    let mut failures = Vec::new();
    for (index, command) in commands.iter().enumerate() {
        let command = command.as_str().unwrap();
        let response = execute(&mut editor, index as u64 + 10, command, json!([]));
        if !error(&response, -32602) {
            failures.push(format!("{command}: {response}"));
        }
    }
    let unknown = execute(&mut editor, 100, "talkbank/unknownCommand", json!([]));
    if !error(&unknown, -32602) {
        failures.push(format!("unknown command: {unknown}"));
    }
    editor.shutdown(999).exit();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[derive(Clone, Copy)]
enum Payload {
    Array,
    Object,
    Transcript,
}

/// Guards: execute-command failures remain errors, successes retain their payload role, and dependency graphs reuse completed output then follow an unsaved edit and same-version reopen.
/// Kind: journey
/// Not a type: immutable graph owners retain completed output and current-session admission. Actual JSON-RPC messages must still return the expected DOT labels after a changed MOR/GRA buffer and after close/reopen, alongside the existing command-envelope and payload contracts.
/// State: one isolated server exercises seven real commands before and after open, field refusal and closed-document behavior. Four graph requests observe original, repeated, edited and reopened MOR/GRA input through that same native child.
/// Concurrency: [lsp-stdio-editor]
#[test]
fn command_failures_remain_errors_and_later_successes_keep_their_payloads() {
    let mut editor = Editor::start();
    editor.initialize();
    let line = SOURCE
        .lines()
        .position(|line| line.starts_with("*CHI:"))
        .unwrap();
    let cases = [
        (
            "talkbank/showDependencyGraph",
            json!([URI, {"line":line,"character":0}]),
            Payload::Object,
        ),
        (
            "talkbank/getAlignmentSidecar",
            json!([URI]),
            Payload::Object,
        ),
        ("talkbank/getParticipants", json!([URI]), Payload::Array),
        ("talkbank/getSpeakers", json!([URI]), Payload::Array),
        (
            "talkbank/filterDocument",
            json!([{"uri":URI,"speakers":["CHI"]}]),
            Payload::Transcript,
        ),
        ("talkbank/getUtterances", json!([URI]), Payload::Array),
        (
            "talkbank/scopedFind",
            json!([{"uri":URI,"query":"cookies","scope":"main"}]),
            Payload::Array,
        ),
    ];
    let mut failures = Vec::new();
    for (index, (command, arguments, _)) in cases.iter().enumerate() {
        let response = execute(&mut editor, index as u64 + 10, command, arguments.clone());
        if !error(&response, -32001) {
            failures.push(format!("unopened {command}: {response}"));
        }
    }
    editor.send(
        json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{
        "textDocument":{"uri":URI,"languageId":"chat","version":1,"text":SOURCE}}}),
    );
    for (index, (command, arguments, payload)) in cases.iter().enumerate() {
        let response = execute(&mut editor, index as u64 + 30, command, arguments.clone());
        let value = &response["result"];
        let valid = match payload {
            Payload::Array => value.is_array(),
            Payload::Object => value.is_object(),
            Payload::Transcript => value.as_str().is_some_and(|text| {
                text.starts_with("@UTF8") && text.contains("*CHI:") && !text.contains("*MOT:")
            }),
        };
        if response.get("error").is_some() || !valid {
            failures.push(format!("opened {command}: {response}"));
        }
    }
    let no_utterance = execute(
        &mut editor,
        50,
        "talkbank/showDependencyGraph",
        json!([URI, {"line":0,"character":0}]),
    );
    if !error(&no_utterance, -32001) {
        failures.push(format!("no utterance: {no_utterance}"));
    }
    let mut fields = json!({"language":"","corpus":"sample","speaker":"CHI",
        "age":"","sex":"","group":"","ses":"","role":"Child","education":"","custom":""});
    let refused = execute(&mut editor, 51, "talkbank/formatIdLine", json!([fields]));
    if !error(&refused, -32001) {
        failures.push(format!("invalid ID fields: {refused}"));
    }
    fields["language"] = json!("eng");
    let formatted = execute(&mut editor, 52, "talkbank/formatIdLine", json!([fields]));
    if formatted.get("error").is_some()
        || !formatted["result"]
            .as_str()
            .is_some_and(|line| line.starts_with("@ID:\teng|sample|CHI|"))
    {
        failures.push(format!("valid ID fields: {formatted}"));
    }
    let bullet = execute(
        &mut editor,
        53,
        "talkbank/formatBulletLine",
        json!([{"prev_ms":100,"current_ms":200,"speaker":"CHI"}]),
    );
    if bullet.get("error").is_some()
        || bullet["result"] != json!({"bullet":"•100_200•","new_line":"*CHI:\t"})
    {
        failures.push(format!("bullet: {bullet}"));
    }
    let graph_arguments = json!([URI, {"line":line,"character":0}]);
    let first = execute(
        &mut editor,
        60,
        "talkbank/showDependencyGraph",
        graph_arguments.clone(),
    );
    assert_eq!(first["result"]["kind"], "dot", "{first}");
    let original_dot = first["result"]["source"].as_str().expect("native DOT");
    assert!(original_dot.contains("cookie"), "{first}");
    let repeated = execute(
        &mut editor,
        61,
        "talkbank/showDependencyGraph",
        graph_arguments.clone(),
    );
    assert_eq!(first["result"], repeated["result"]);

    let changed = SOURCE
        .replace("cookies", "biscuits")
        .replace("noun|cookie", "noun|biscuit");
    assert_ne!(changed, SOURCE);
    editor.send(json!({"jsonrpc":"2.0","method":"textDocument/didChange",
        "params":{"textDocument":{"uri":URI,"version":2},"contentChanges":[{"text":changed}]}}));
    let edited = execute(
        &mut editor,
        62,
        "talkbank/showDependencyGraph",
        graph_arguments.clone(),
    );
    assert_eq!(edited["result"]["kind"], "dot", "{edited}");
    let edited_dot = edited["result"]["source"].as_str().expect("edited DOT");
    assert!(edited_dot.contains("biscuit"), "{edited}");
    assert!(!edited_dot.contains("cookie"), "{edited}");

    editor.send(json!({"jsonrpc":"2.0","method":"textDocument/didClose",
        "params":{"textDocument":{"uri":URI}}}));
    editor.send(
        json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{
        "textDocument":{"uri":URI,"languageId":"chat","version":1,"text":SOURCE}}}),
    );
    let reopened = execute(
        &mut editor,
        63,
        "talkbank/showDependencyGraph",
        graph_arguments,
    );
    assert_eq!(first["result"], reopened["result"]);

    editor.send(json!({"jsonrpc":"2.0","method":"textDocument/didClose",
        "params":{"textDocument":{"uri":URI}}}));
    let closed = execute(
        &mut editor,
        54,
        "talkbank/filterDocument",
        json!([{"uri":URI,"speakers":["CHI"]}]),
    );
    if !error(&closed, -32001) {
        failures.push(format!("closed document: {closed}"));
    }
    editor.shutdown(999).exit();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// `talkbank/filterDocument` returns replacement transcript text, so it is a
/// writer and takes only an error-free model. A document whose `%com` body
/// cannot be read (a U+0015 that opens no media bullet), as the last tier
/// after a readable `%eng`, is refused at admission instead of being
/// returned without that tier; the same document repaired filters as before,
/// every kept line copied from source.
/// Guards: an unreadable final tier causes JSON-RPC writer refusal, repair preserves exact source lines, and semantic E514 rejection retains the writer parse capability.
/// Kind: wire
/// Not a type: source-bound parse admission and current-session projection cannot establish transport error codes, native refusal for U+0015 bytes, or the client's real didChange payload.
/// State: one real stdio server consumes the existing damaged transcript, its repair and the authored E514 fixture. Readable dependent tiers and the syntactically admitted invalid model keep their exact source blocks.
/// Concurrency: one isolated child process follows ordered requests and has bounded lifecycle cleanup.
#[test]
fn filter_document_refuses_a_document_with_parse_errors() {
    const DAMAGED: &str = "@UTF8\n@Begin\n@Languages:\teng\n\
        @Participants:\tCHI Target_Child, MOT Mother\n\
        @ID:\teng|corpus|CHI|||||Target_Child|||\n@ID:\teng|corpus|MOT|||||Mother|||\n\
        *CHI:\thello .\n%eng:\tgreeting\n%com:\t\u{15} oops\n*MOT:\tbye .\n@End\n";
    let clean = DAMAGED.replace("%com:\t\u{15} oops", "%com:\tfine");
    let mut editor = Editor::start();
    editor.initialize();
    let filter = |editor: &mut Editor, id: u64| {
        execute(
            editor,
            id,
            "talkbank/filterDocument",
            json!([{"uri": URI, "speakers": ["CHI"]}]),
        )
    };
    editor.send(json!({"jsonrpc":"2.0","method":"textDocument/didOpen",
        "params":{"textDocument":{"uri":URI,"languageId":"chat","version":1,"text":DAMAGED}}}));
    let refused = filter(&mut editor, 2);
    assert!(error(&refused, -32602), "{refused}");
    assert!(
        refused["error"]["message"]
            .as_str()
            .is_some_and(|message| message.contains("parse errors and must be fixed first")),
        "{refused}"
    );
    editor.send(json!({"jsonrpc":"2.0","method":"textDocument/didChange",
        "params":{"textDocument":{"uri":URI,"version":2},
            "contentChanges":[{"text":clean}]}}));
    let filtered = filter(&mut editor, 3);
    assert_eq!(
        filtered["result"],
        json!(
            "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Target_Child, MOT Mother\n\
             @ID:\teng|corpus|CHI|||||Target_Child|||\n@ID:\teng|corpus|MOT|||||Mother|||\n\
             *CHI:\thello .\n%eng:\tgreeting\n%com:\tfine\n@End"
        ),
        "{filtered}"
    );
    let invalid = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../spec/rules/E514/empty-corpus.cha"
    ));
    editor.send(json!({"jsonrpc":"2.0","method":"textDocument/didChange",
        "params":{"textDocument":{"uri":URI,"version":3},
            "contentChanges":[{"text":invalid}]}}));
    let semantically_rejected = filter(&mut editor, 4);
    assert_eq!(
        semantically_rejected["result"],
        invalid.trim_end_matches('\n'),
        "{semantically_rejected}"
    );
    editor.shutdown(999).exit();
}

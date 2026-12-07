//! Hover Markdown and sidecar plain text preserve the same CHAT annotations.
use super::{Editor, URI};
use serde_json::json;

const SOURCE: &str = include_str!("../../../../corpus/reference/annotation/groups-regular.cha");

// Test state lsp-server-child: each trace owns a real language-server child, its stdin pipe, a
// stdout reader thread and a framed-message queue, because process exit and real JSON-RPC
// transport are what is observed.

// Test concurrency lsp-trace-isolation: children and message queues are independent per trace;
// deadline-bounded matching keeps interleaved messages, exit consumes the session, and cleanup
// reaps the child before joining its reader; no global configuration changes.

/// Guards: Alignment sidecars and hover retain current annotation spelling after an edit.
/// Kind: boundary
/// Not a type: Revision snapshots and prepared edits carry model/source/session admission inside
///   the server. The raw framed client deliberately supplies external messages; publication
///   matching names the exact URI and producer version before any result comparison. The actual
///   annotation edit must update the sidecar and escaped hover Markdown. Changing its length
///   also shifts the later authored utterance past the old cursor ranges.
/// State: [lsp-server-child]
/// Concurrency: [lsp-trace-isolation]
#[test]
fn alignment_snippets_preserve_chat_in_hover_and_sidecar_after_edit() {
    let mut editor = Editor::start();
    editor.initialize();
    editor.open(SOURCE);
    editor.diagnostics(1);
    let longer_annotation = "an extended annotation before the following utterance";
    for (version, source, annotation) in [
        (1, SOURCE.to_owned(), "foo"),
        (
            2,
            SOURCE.replace("hey [= foo]", &format!("hey [= {longer_annotation}]")),
            longer_annotation,
        ),
    ] {
        if version > 1 {
            editor.send(
                json!({"jsonrpc":"2.0","method":"textDocument/didChange","params":{
                "textDocument":{"uri":URI,"version":version},"contentChanges":[{"text":source}]}}),
            );
            editor.diagnostics(version);
        }
        let id = 10 * version as u64;
        editor.send(
            json!({"jsonrpc":"2.0","id":id,"method":"workspace/executeCommand",
            "params":{"command":"talkbank/getAlignmentSidecar","arguments":[URI]}}),
        );
        let sidecar = editor.response(id);
        assert!(sidecar["error"].is_null(), "{sidecar}");
        assert_eq!(
            sidecar["result"]["utterances"][0]["main_units"][0]["text"],
            format!("hey [= {annotation}]")
        );
        let (line, text) = source
            .lines()
            .enumerate()
            .find(|(_, text)| text.starts_with("*CHI:"))
            .unwrap();
        let offset = text.find("hey").unwrap();
        editor.send(json!({"jsonrpc":"2.0","id":id+1,"method":"textDocument/hover","params":{
            "textDocument":{"uri":URI},"position":{"line":line,"character":text[..offset].encode_utf16().count()+1}}}));
        let hover = editor.response(id + 1);
        assert!(hover["error"].is_null(), "{hover}");
        let markdown = hover["result"]["contents"]["value"].as_str().unwrap();
        assert!(
            markdown.contains(&format!(r"hey \[\= {annotation}\]")),
            "{markdown}"
        );

        let (line, text) = source
            .lines()
            .enumerate()
            .find(|(_, text)| text.contains("small dog"))
            .unwrap();
        let offset = text.find("small").unwrap();
        editor.send(json!({"jsonrpc":"2.0","id":id+2,"method":"textDocument/hover","params":{
            "textDocument":{"uri":URI},"position":{"line":line,"character":text[..offset].encode_utf16().count()+1}}}));
        let hover = editor.response(id + 2);
        assert!(hover["error"].is_null(), "{hover}");
        let markdown = hover["result"]["contents"]["value"].as_str().unwrap();
        assert!(markdown.contains("small"), "{markdown}");
    }
    editor.shutdown(99).exit();
}

/// Guards: Post-clitic main and MOR hover publish the selected word's actual relation.
/// Kind: boundary
/// Not a type: Revision snapshots and prepared edits carry model/source/session admission inside
///   the server. The raw framed client deliberately supplies external messages; publication
///   matching names the exact URI and producer version before any result comparison. The real
///   reference cookie requests in both source domains must show ROOT rather than reuse the
///   preceding clitic relationship.
/// State: [lsp-server-child]
/// Concurrency: [lsp-trace-isolation]
#[test]
fn main_and_mor_hover_after_clitic_report_the_words_own_gra_relation() {
    let source = include_str!("../../../../corpus/reference/edge-cases/clitics-and-compounds.cha");
    let mut editor = Editor::start();
    editor.initialize();
    editor.open(source);
    editor.diagnostics(1);
    for (id, prefix, token) in [
        (10, "*CHI:\tit's", "cookie"),
        (11, "%mor:\tpron|it~", "noun|cookie"),
    ] {
        let (line, text) = source
            .lines()
            .enumerate()
            .find(|(_, text)| text.starts_with(prefix))
            .unwrap();
        let offset = text.find(token).unwrap();
        editor.send(json!({"jsonrpc":"2.0","id":id,"method":"textDocument/hover","params":{
            "textDocument":{"uri":URI},"position":{"line":line,"character":text[..offset].encode_utf16().count()+1}}}));
        let response = editor.response(id);
        assert!(response["error"].is_null(), "{response}");
        let markdown = response["result"]["contents"]["value"].as_str().unwrap();
        assert!(
            markdown.contains(r"| %gra | ROOT → ROOT \(root of sentence\) |"),
            "{markdown}"
        );
    }
    editor.shutdown(99).exit();
}

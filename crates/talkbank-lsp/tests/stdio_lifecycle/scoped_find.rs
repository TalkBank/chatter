//! Unicode search results retain source coordinates over the real protocol.

use super::Editor;
use serde_json::{Value, json};

const SOURCE: &str = include_str!("../../../../corpus/reference/core/basic-conversation.cha");
const URI: &str = "file:///scoped-search.cha";
const COMMENT: &str = "%com:\t😀 İ K café 😀 éé banana .";

fn search(editor: &mut Editor, id: u64, query: &str, regex: bool, scope: &str) -> Value {
    editor.send(
        json!({"jsonrpc":"2.0","id":id,"method":"workspace/executeCommand",
        "params":{"command":"talkbank/scopedFind","arguments":[{
            "uri":URI,"query":query,"regex":regex,"scope":scope,"speakers":["CHI"]}]}}),
    );
    editor.response(id)
}

/// Guards: scoped search retains original UTF-16 coordinates for Unicode matching, overlapping literal hits tier scopes, invalid patterns and ranged editor changes.
/// Kind: journey
/// Not a type: source/index ownership prevents mixed buffers, while Unicode regex equivalence, overlapping-hit policy, serialized columns and applied protocol edits remain dynamic.
/// State: real servers exercise LF, CRLF and CR using one reference-derived comment payload and its explicit ranged edit.
/// Concurrency: [lsp-stdio-editor]
#[test]
fn scoped_find_unicode_results_follow_source_and_ranged_edits() {
    let main_line = SOURCE
        .lines()
        .position(|line| line.starts_with("*CHI:"))
        .unwrap();
    let mut source: Vec<_> = SOURCE.lines().collect();
    source.insert(main_line + 1, COMMENT);
    let line = main_line + 1;
    for ending in ["\n", "\r\n", "\r"] {
        let mut editor = Editor::start();
        editor.initialize();
        let text = source.join(ending) + ending;
        editor.send(
            json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{
            "textDocument":{"uri":URI,"languageId":"chat","version":1,"text":text}}}),
        );
        for (index, (query, regex, columns)) in [
            ("CAFÉ", false, vec![(13, 4)]),
            ("😀", false, vec![(6, 2), (18, 2)]),
            ("😀", true, vec![(6, 2), (18, 2)]),
            ("k", false, vec![(11, 1)]),
            ("é", false, vec![(16, 1), (21, 1), (22, 1)]),
            ("ana", false, vec![(25, 3), (27, 3)]),
            (".", false, vec![(31, 1)]),
            ("", false, vec![]),
        ]
        .into_iter()
        .enumerate()
        {
            let response = search(&mut editor, index as u64 + 2, query, regex, "com");
            assert!(response.get("error").is_none(), "{response}");
            let expected: Vec<_> = columns
                .into_iter()
                .map(|(character, length)| {
                    json!({
                        "range":{"start":{"line":line,"character":character},
                                 "end":{"line":line,"character":character+length}},
                        "tier":"com","speaker":"CHI","line_text":COMMENT
                    })
                })
                .collect();
            assert_eq!(
                response["result"],
                json!(expected),
                "{ending:?} query={query:?}"
            );
        }
        let invalid = search(&mut editor, 20, "[", true, "com");
        assert!(
            invalid["error"]["message"]
                .as_str()
                .is_some_and(|text| text.contains("Invalid regex:")),
            "{invalid}"
        );
        assert!(invalid.get("result").is_none(), "{invalid}");
        let main = search(&mut editor, 23, "CAFÉ", false, "main");
        let all = search(&mut editor, 24, "CAFÉ", false, "all");
        assert_eq!(main["result"], json!([]));
        assert_eq!(
            all["result"],
            json!([{
                "range":{"start":{"line":line,"character":13},"end":{"line":line,"character":17}},
                "tier":"com","speaker":"CHI","line_text":COMMENT
            }])
        );
        editor.send(
            json!({"jsonrpc":"2.0","method":"textDocument/didChange","params":{
            "textDocument":{"uri":URI,"version":2},"contentChanges":[{
            "range":{"start":{"line":line,"character":13},"end":{"line":line,"character":17}},
            "text":"cafe"}]}}),
        );
        assert_eq!(
            search(&mut editor, 21, "CAFÉ", false, "com")["result"],
            json!([])
        );
        let changed = search(&mut editor, 22, "CAFE", false, "com");
        assert!(changed.get("error").is_none(), "{changed}");
        assert_eq!(
            changed["result"],
            json!([{
                "range":{"start":{"line":line,"character":13},"end":{"line":line,"character":17}},
                "tier":"com","speaker":"CHI",
                "line_text":COMMENT.replace("café", "cafe")
            }])
        );
        editor.shutdown(99).exit();
    }
}

/// Guards: multiline literal and regex hits produce source-owned edits and refuse matches splitting CRLF.
/// Kind: journey
/// Not a type: the source owner binds the model and index, while regex match boundaries, complete-line-ending policy and actual JSON-RPC edit application remain external observations.
/// State: real servers use the multiline reference with explicit non-BMP comment substitutions under three newline transports.
/// Concurrency: [lsp-stdio-editor]
#[test]
fn scoped_find_multiline_ranges_apply_to_the_original_source() {
    let reference = include_str!("../../../../corpus/reference/core/multiline-continuation.cha");
    let source = reference.replace("gesturing\n\ttoward", "😀 gesturing\n\t😀 toward");
    assert_ne!(
        source, reference,
        "the source-owned continuation witness moved"
    );
    let line = source
        .lines()
        .position(|line| line.starts_with("%com:"))
        .unwrap();
    let comment = source.lines().nth(line).unwrap().to_owned();
    let prefix = comment.split_once("gesturing").unwrap().0;
    let column = prefix.encode_utf16().count();
    let expected_range = json!({
        "start":{"line":line,"character":column},
        "end":{"line":line+1,"character":10}
    });
    for ending in ["\n", "\r\n", "\r"] {
        let mut editor = Editor::start();
        editor.initialize();
        editor.send(
            json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{
            "textDocument":{"uri":URI,"languageId":"chat","version":1,
            "text":source.replace('\n', ending)}}}),
        );
        let pattern = r"gesturing\s+😀 toward";
        let expected = json!([{"range":expected_range,"tier":"com","speaker":"CHI",
            "line_text":comment}]);
        let found = search(&mut editor, 2, pattern, true, "com");
        assert_eq!(found["result"], expected, "{ending:?}: {found}");
        let literal = format!("gesturing{ending}\t😀 toward");
        assert_eq!(
            search(&mut editor, 3, &literal, false, "com")["result"],
            expected
        );
        let zero = search(&mut editor, 4, "^", true, "com");
        assert_eq!(
            zero["result"][0]["range"],
            json!({
            "start":{"line":line,"character":0},"end":{"line":line,"character":0}})
        );
        if ending == "\r\n" {
            for (id, partial) in [(5, r"gesturing\r"), (6, r"\n\t😀 toward")] {
                let refused = search(&mut editor, id, partial, true, "com");
                assert!(refused.get("error").is_some(), "{refused}");
                assert!(
                    refused["error"]["message"]
                        .as_str()
                        .unwrap()
                        .contains("complete line endings"),
                    "{refused}"
                );
                assert!(refused.get("result").is_none(), "{refused}");
            }
        }
        editor.send(
            json!({"jsonrpc":"2.0","method":"textDocument/didChange","params":{
            "textDocument":{"uri":URI,"version":2},"contentChanges":[{
            "range":found["result"][0]["range"],"text":"gesturing toward"}]}}),
        );
        assert_eq!(
            search(&mut editor, 7, pattern, true, "com")["result"],
            json!([])
        );
        assert_eq!(
            search(&mut editor, 8, "gesturing toward", false, "com")["result"],
            json!([{
                "range":{"start":{"line":line,"character":column},
                         "end":{"line":line,"character":column+16}},
                "tier":"com","speaker":"CHI","line_text":format!("{prefix}gesturing toward the door")
            }])
        );
        editor.shutdown(99).exit();
    }
}

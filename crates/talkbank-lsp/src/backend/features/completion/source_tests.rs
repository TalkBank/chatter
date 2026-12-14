//! Native completion and edit-boundary contracts.

use super::*;
use crate::test_fixtures::{QuietAnalysis, anonymous_analysis as analyze};

// Test state completion-source-tests-state: each native source is parsed once into
// DocumentAnalysis, retaining its model, CST, findings and computed alignment. Legal controls
// consume QuietAnalysis admission. Catalog controls use pure site values.

/// Guards: Header-position completion returns explicit keyword edits and ordinary speech has
///   no structural-prefix suggestions.
/// Kind: boundary
/// Not a type: HeaderTemplate admits nonempty catalog fields during compilation. Completion sites
///   distinguish drafts and existing identifiers. The actual End-line position must still offer
///   Languages and Begin with the precise fieldless edit, keyword kinds and serialized detail,
///   while the hello word from that same source yields no completion.
/// State: [completion-source-tests-state]
/// Concurrency: [lsp-completion-owned-strings]
#[test]
fn header_completion_at_line_start() {
    let content = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Child\n@ID:\teng|corpus|CHI|||||Child|||\n*CHI:\thello .\n@End\n";
    let analysis = analyze(content);
    let syntax = analysis.syntax().expect("native syntax");
    // Position cursor on @End line at character 1 (inside the '@')
    let pos = Position {
        line: 6,
        character: 1,
    };
    assert!(
        completion(&syntax, Position::new(5, 8)).is_none(),
        "ordinary hello word offers no structural prefix"
    );
    let result = completion(&syntax, pos);
    let Some(CompletionResponse::Array(items)) = result else {
        panic!("header completion array");
    };
    {
        assert!(
            items.iter().any(|i| i.label == "@Languages:\t"),
            "Expected @Languages in completions"
        );
        let language = items
            .iter()
            .find(|item| item.label == "@Languages:\t")
            .expect("language template");
        let wire = serde_json::to_value(language).expect("native completion payload");
        assert_eq!(wire["detail"], "Language(s) of the transcript");
        let Some(CompletionTextEdit::Edit(edit)) = &language.text_edit else {
            panic!("explicit fieldless-header edit");
        };
        assert_eq!(edit.new_text, "@Languages:\t");
        assert_eq!(
            edit.range,
            Range::new(Position::new(6, 0), Position::new(6, 4))
        );
        assert!(
            items.iter().any(|i| i.label == "@Begin"),
            "Expected @Begin in completions"
        );
        assert!(
            items
                .iter()
                .all(|i| i.kind == Some(CompletionItemKind::KEYWORD)),
            "All header completions should be KEYWORD kind"
        );
    }
}

/// Guards: Header-name edits preserve values and restore partial End drafts.
/// Kind: boundary
/// Not a type: Completion sites distinguish header drafts existing identifiers and postcode
///   ranges. QuietAnalysis fixture admission establishes legal controls, while draft
///   controls retain actual parser recovery instead of pretending to be valid. LF and CRLF
///   reference bytes must retain Comment values and allow only the actual header-name range to
///   change. The actual unfinished End draft must refuse quiet admission while retaining the
///   same source and native recovery tree for completion.
/// State: [completion-source-tests-state]
/// Concurrency: [lsp-completion-owned-strings]
#[test]
fn header_completion_edits_names_without_touching_values() {
    let reference = include_str!("../../../../../../corpus/reference/content/split-metadata.cha");
    for source in [reference.to_owned(), reference.replace('\n', "\r\n")] {
        let analysis = QuietAnalysis::admit(analyze(&source))
            .unwrap_or_else(|refused| panic!("valid reference: {:?}", refused.diagnostics()));
        let syntax = analysis.syntax().expect("native syntax");
        let start = source.find("@Comment:").expect("comment header");
        let pos = utils::offset_to_position(&source, start + 3);
        let Some(CompletionResponse::Array(items)) = completion(&syntax, pos) else {
            panic!("header completions");
        };
        let item = items
            .iter()
            .find(|item| item.label == "@Comment:\t")
            .expect("comment suggestion");
        let Some(CompletionTextEdit::Edit(edit)) = &item.text_edit else {
            panic!("explicit header edit");
        };
        assert_eq!(utils::position_to_offset(&source, edit.range.start), start);
        assert_eq!(
            utils::position_to_offset(&source, edit.range.end),
            start + "@Comment".len()
        );
        assert_eq!(edit.new_text, "@Comment");
        let mut changed = source.clone();
        changed.replace_range(start..start + "@Comment".len(), &edit.new_text);
        assert_eq!(changed, source);
        let value_pos = utils::offset_to_position(&source, start + "@Comment:\tAuthored".len());
        assert!(
            completion(&syntax, value_pos).is_none(),
            "no header-name edits in a value"
        );

        let partial = source.replace("@End", "@E");
        let draft_start = partial.rfind("@E").expect("partial header");
        let partial_analysis = match QuietAnalysis::admit(analyze(&partial)) {
            Ok(_) => panic!("unfinished header must retain findings"),
            Err(refused) => refused,
        };
        let partial_syntax = partial_analysis.syntax().expect("native draft syntax");
        let pos = utils::offset_to_position(&partial, draft_start + 2);
        let Some(CompletionResponse::Array(items)) = completion(&partial_syntax, pos) else {
            panic!("partial header completion");
        };
        let item = items
            .iter()
            .find(|item| item.label == "@End")
            .expect("end suggestion");
        let Some(CompletionTextEdit::Edit(edit)) = &item.text_edit else {
            panic!("explicit draft edit");
        };
        let mut restored = partial.clone();
        restored.replace_range(
            utils::position_to_offset(&partial, edit.range.start)
                ..utils::position_to_offset(&partial, edit.range.end),
            &edit.new_text,
        );
        assert_eq!(restored, source);
    }
}

/// Guards: Bracket completion targets the unfinished annotation after an existing emoji
///   annotation.
/// Kind: boundary
/// Not a type: Completion sites distinguish header drafts existing identifiers and postcode
///   ranges. QuietAnalysis fixture admission establishes legal controls, while draft
///   controls retain actual parser recovery instead of pretending to be valid. The LF and CRLF
///   source edits must preserve both surrounding byte regions and admit the completed comment
///   annotation.
/// State: [completion-source-tests-state]
/// Concurrency: [lsp-completion-owned-strings]
#[test]
fn bracket_completion_replaces_the_current_draft_not_earlier_annotations() {
    let reference =
        include_str!("../../../../../../corpus/reference/content/postcodes-and-freecodes.cha");
    for source in [
        reference.replace("hello . [+ bch] [+ foo]", "hello [= 😀] [ ."),
        reference
            .replace("hello . [+ bch] [+ foo]", "hello [= 😀] [ .")
            .replace('\n', "\r\n"),
    ] {
        let start = source.find("[ .").expect("draft annotation");
        let analysis = analyze(&source);
        let syntax = analysis.syntax().expect("native syntax");
        let position = utils::offset_to_position(&source, start + 1);
        let Some(CompletionResponse::Array(items)) = completion(&syntax, position) else {
            panic!("completion after a prior closed annotation");
        };
        let item = items
            .iter()
            .find(|item| item.label == "[% comment]")
            .expect("comment annotation");
        let Some(CompletionTextEdit::Edit(edit)) = &item.text_edit else {
            panic!("explicit annotation edit");
        };
        assert_eq!(utils::position_to_offset(&source, edit.range.start), start);
        assert_eq!(
            utils::position_to_offset(&source, edit.range.end),
            start + 1
        );
        let mut changed = source.clone();
        changed.replace_range(start..start + 1, &edit.new_text);
        assert_eq!(&changed[..start], &source[..start]);
        assert_eq!(
            &changed[start + edit.new_text.len()..],
            &source[start + 1..]
        );
        crate::test_fixtures::valid_chat(&changed).expect("completed annotation is valid");
    }
}

/// Guards: Bracket-looking prose and closed annotations do not trigger annotation-draft edits.
/// Kind: boundary
/// Not a type: Completion sites distinguish header drafts existing identifiers and postcode
///   ranges. QuietAnalysis fixture admission establishes legal controls, while draft
///   controls retain actual parser recovery instead of pretending to be valid. Actual Comment
///   COM and ready-question controls must return no completion at their bracket positions.
/// State: [completion-source-tests-state]
/// Concurrency: [lsp-completion-owned-strings]
#[test]
fn bracket_drafts_do_not_reinterpret_header_tier_text_or_complete_annotations() {
    let reference = include_str!("../../../../../../corpus/reference/content/split-metadata.cha");
    for (source, needle) in [
        (
            reference.replace("Authored split control:", "["),
            "@Comment:\t[",
        ),
        (reference.replace("first-child comment", "["), "%com:\t["),
        (reference.replace("ready .", "ready [?] ."), "ready ["),
    ] {
        let offset = source.find(needle).expect("control location") + needle.len();
        let analysis = QuietAnalysis::admit(analyze(&source))
            .unwrap_or_else(|refused| panic!("valid control: {:?}", refused.diagnostics()));
        let syntax = analysis.syntax().expect("native syntax");
        let position = utils::offset_to_position(&source, offset);
        assert!(
            completion(&syntax, position).is_none(),
            "not an annotation draft: {needle}"
        );
    }
}

/// Guards: Speaker and tier completion replace only their selected CST identifiers.
/// Kind: boundary
/// Not a type: Completion sites distinguish header drafts existing identifiers and postcode
///   ranges. QuietAnalysis fixture admission establishes legal controls, while draft
///   controls retain actual parser recovery instead of pretending to be valid. LF and CRLF
///   reference edits must preserve colon separators surrounding bytes and valid CHI or EXP
///   replacements.
/// State: [completion-source-tests-state]
/// Concurrency: [lsp-completion-owned-strings]
#[test]
fn cst_completion_edits_preserve_speaker_and_tier_delimiters() {
    let reference = include_str!("../../../../../../corpus/reference/content/split-metadata.cha");
    for source in [reference.to_owned(), reference.replace('\n', "\r\n")] {
        let analysis = QuietAnalysis::admit(analyze(&source))
            .unwrap_or_else(|refused| panic!("valid reference: {:?}", refused.diagnostics()));
        let syntax = analysis.syntax().expect("native syntax");
        for (needle, skip, label, replacement) in
            [("*MOT", 1, "CHI", "CHI"), ("%com", 0, "exp", "%exp")]
        {
            let start = source.find(needle).expect("reference prefix") + skip;
            let end = start + needle.len() - skip;
            let pos = utils::offset_to_position(&source, start + 1);
            let Some(CompletionResponse::Array(items)) = completion(&syntax, pos) else {
                panic!("expected prefix completion");
            };
            let matches: Vec<_> = items.iter().filter(|item| item.label == label).collect();
            assert_eq!(matches.len(), 1, "one suggestion per identifier");
            let Some(CompletionTextEdit::Edit(edit)) = &matches[0].text_edit else {
                panic!("prefix completion needs an explicit edit");
            };
            assert_eq!(utils::position_to_offset(&source, edit.range.start), start);
            assert_eq!(utils::position_to_offset(&source, edit.range.end), end);
            assert_eq!(edit.new_text, replacement);
            let mut changed = source.clone();
            changed.replace_range(start..end, &edit.new_text);
            assert_eq!(&changed[..start], &source[..start]);
            assert_eq!(&changed[start + edit.new_text.len()..], &source[end..]);
            crate::test_fixtures::valid_chat(&changed).expect("valid compatible edit");
        }
    }
}

/// Guards: An unfinished bracket offers supported annotation snippets.
/// Kind: boundary
/// Not a type: Completion sites distinguish header drafts existing identifiers and postcode
///   ranges. QuietAnalysis fixture admission establishes legal controls, while draft
///   controls retain actual parser recovery instead of pretending to be valid. The actual
///   recovered hello-open-bracket draft must offer retracing and error markers with SNIPPET
///   kinds.
/// State: [completion-source-tests-state]
/// Concurrency: [lsp-completion-owned-strings]
#[test]
fn bracket_annotation_completion_inside_bracket() {
    let reference =
        include_str!("../../../../../../corpus/reference/content/postcodes-and-freecodes.cha");
    // Incomplete editor input intentionally enters recovery. Exercise the
    // request handler, not just the candidate-list helper.
    let content = reference.replace("hello . [+ bch] [+ foo]", "hello [");
    let analysis = analyze(&content);
    let syntax = analysis.syntax().expect("native syntax");
    let offset = content.find("hello [").expect("edited utterance") + "hello [".len();
    let position = utils::offset_to_position(&content, offset);
    let Some(CompletionResponse::Array(annotations)) = completion(&syntax, position) else {
        panic!("expected bracket completions for incomplete editor input");
    };
    assert!(
        annotations.iter().any(|i| i.label == "[//]"),
        "Expected [//] retracing in completions"
    );
    assert!(
        annotations.iter().any(|i| i.label == "[*]"),
        "Expected [*] error marker in completions"
    );
    assert!(
        annotations
            .iter()
            .all(|i| i.kind == Some(CompletionItemKind::SNIPPET)),
        "All bracket annotations should be SNIPPET kind"
    );
}

/// Guards: Postcode edits retain the other postcode across Unicode and line-ending variants.
/// Kind: boundary
/// Not a type: Completion sites distinguish header drafts existing identifiers and postcode
///   ranges. QuietAnalysis fixture admission establishes legal controls, while draft
///   controls retain actual parser recovery instead of pretending to be valid. Each bch or foo
///   selection must produce exactly the four supported replacements while preserving prefix
///   suffix and the independently expected ordered code list.
/// State: [completion-source-tests-state]
/// Concurrency: [lsp-completion-owned-strings]
#[test]
fn postcode_completion_replaces_only_the_selected_cst_postcode() {
    let reference =
        include_str!("../../../../../../corpus/reference/content/postcodes-and-freecodes.cha");
    for source in [
        reference.to_owned(),
        reference.replace('\n', "\r\n"),
        reference.replace("hello .", "hello [= 😀] ."),
    ] {
        let analysis = QuietAnalysis::admit(analyze(&source))
            .unwrap_or_else(|refused| panic!("valid reference: {:?}", refused.diagnostics()));
        let syntax = analysis.syntax().expect("native syntax");
        for original in ["[+ bch]", "[+ foo]"] {
            let start = source.find(original).expect("reference postcode");
            let end = start + original.len();
            let position = utils::offset_to_position(&source, start + 4);
            let Some(CompletionResponse::Array(items)) = completion(&syntax, position) else {
                panic!("expected postcode completion response");
            };
            assert_eq!(items.len(), 4);
            for (item, expected) in items.iter().zip(["bch", "exc", "gram", "trn"]) {
                let Some(CompletionTextEdit::Edit(edit)) = &item.text_edit else {
                    panic!("postcode completion must carry an explicit replacement range");
                };
                assert_eq!(utils::position_to_offset(&source, edit.range.start), start);
                assert_eq!(utils::position_to_offset(&source, edit.range.end), end);
                assert_eq!(edit.new_text, format!("[+ {expected}]"));
                let mut changed = source.clone();
                changed.replace_range(start..end, &edit.new_text);
                assert_eq!(&changed[..start], &source[..start]);
                assert_eq!(&changed[start + edit.new_text.len()..], &source[end..]);
                let parsed = crate::test_fixtures::valid_chat(&changed).expect("valid edit");
                let codes: Vec<_> = parsed
                    .utterances()
                    .next()
                    .expect("first utterance")
                    .main
                    .content
                    .ending
                    .postcodes()
                    .iter()
                    .map(|code| code.text().expect("admitted postcode"))
                    .collect();
                let expected_codes = if original == "[+ bch]" {
                    vec![expected, "foo"]
                } else {
                    vec!["bch", expected]
                };
                assert_eq!(codes, expected_codes);
            }
        }
    }
}

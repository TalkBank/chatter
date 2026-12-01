//! Authored multiline labels exercise normalization, not production provenance.
use talkbank_model::ReadChatFile as _;
use talkbank_model::model::{Header, SemanticEq, TranscriptName};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::repo_paths::workspace_root;
use talkbank_parser_tests::test_error::strict_parse;

/// Guards: multiline gem labels retain their source order and CHAT roundtrip.
/// Kind: wire
/// Not a type: A nonempty label type cannot determine how wrapped external label bytes are joined, ordered and emitted through the CHAT serializer.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn multiline_reference_gem_labels_preserve_order_and_roundtrip() {
    let parser = TreeSitterParser::new().expect("parser");
    for (name, expected) in [
        (
            "multiline-paired-gems.cha",
            [("@Bg", "morning café play"), ("@Eg", "morning café play")],
        ),
        (
            "multiline-lazy-gems.cha",
            [("@G", "morning café play"), ("@G", "reading time")],
        ),
    ] {
        let source = std::fs::read_to_string(
            workspace_root()
                .join("corpus/reference/edge-cases")
                .join(name),
        )
        .expect("authored reference");
        let file = strict_parse(parser.parse_chat_file(&source)).expect("clean parse");
        let file = file.align().observe_validation(
            talkbank_model::RuleSelection::new(),
            &talkbank_model::NullErrorSink,
            TranscriptName::Anonymous,
        );
        let errors = file.validation_diagnostics();
        assert!(errors.is_empty(), "{name}: {:?}", errors);
        let labels: Vec<_> = file
            .headers()
            .filter_map(|header| {
                if let Header::BeginGem { label } = header {
                    Some(("@Bg", label))
                } else if let Header::EndGem { label } = header {
                    Some(("@Eg", label))
                } else if let Header::LazyGem { label } = header {
                    Some(("@G", label))
                } else {
                    None
                }
            })
            .map(|(kind, label)| (kind, label.as_ref().expect("nonempty label").as_str()))
            .collect();
        assert_eq!(labels, expected, "{name}: exact logical labels");
        let serialized = file.unvalidated_text().into_unvalidated_string();
        let reparsed = strict_parse(parser.parse_chat_file(&serialized)).expect("roundtrip parse");
        assert!(file.semantic_eq(&reparsed), "{name}: semantic roundtrip");
        assert_eq!(
            serialized,
            reparsed.unvalidated_text().into_unvalidated_string(),
            "{name}: stable output"
        );
    }
}

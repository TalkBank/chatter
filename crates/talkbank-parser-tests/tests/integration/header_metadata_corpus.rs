//! Mutable header lines remain the sole authority for file metadata policies.

use talkbank_model::model::{ChatOptionFlag, ChatOptionFlags, KnownChatOptionFlag};
use talkbank_model::{
    ChatFile, ChatParser, CompletedDiagnostics, ErrorCode, ErrorCollector, Header, Line,
    TranscriptName,
};
use talkbank_parser_tests::repo_paths::workspace_root;
use talkbank_transform::parse::{is_ca, is_no_align};

fn reference(parser: &impl ChatParser, path: &str) -> ChatFile {
    let source = std::fs::read_to_string(workspace_root().join(path)).unwrap();
    let errors = ErrorCollector::new();
    let file = parser
        .parse_chat_file(&source, 0, &errors)
        .into_option()
        .unwrap();
    assert!(
        CompletedDiagnostics::admit(errors.into_vec())
            .expect("reference parse completed")
            .diagnostics()
            .is_empty()
    );
    file.into_editable().expect("clean fixture")
}

fn terminator_findings(file: &ChatFile) -> Vec<talkbank_model::ParseError> {
    let errors = ErrorCollector::new();
    file.clone().report(
        talkbank_model::validation::ReportCoverage::new(
            talkbank_model::RuleSelection::new(),
            talkbank_model::validation::AlignmentValidation::Structure,
        ),
        &errors,
        TranscriptName::Anonymous,
    );
    CompletedDiagnostics::admit(errors.into_vec())
        .expect("current model validation completed")
        .into_diagnostics()
        .into_iter()
        .filter(|finding| finding.code == ErrorCode::MissingTerminator)
        .collect()
}

fn edited_option_policy(parser: &impl ChatParser) {
    let mut file = reference(parser, "corpus/reference/core/headers-time-and-types.cha");
    assert!(is_ca(&file));
    for line in file.lines_mut() {
        if let Line::Utterance(utterance) = line {
            utterance.edit_tiers().main.content.ending =
                talkbank_model::model::TierEnding::Unterminated;
            utterance.forget_parse_provenance();
        }
    }
    assert!(terminator_findings(&file).is_empty());
    let index = file
        .lines()
        .iter()
        .position(|line| matches!(line.as_header(), Some(Header::Options { .. })))
        .unwrap();
    let header = file.lines_mut().remove(index);
    assert!(!is_ca(&file), "removed CA header must stop waiving policy");
    assert_eq!(terminator_findings(&file).len(), file.utterances().count());
    file.lines_mut().insert(index, header);
    assert!(is_ca(&file), "restored header restores policy");
    assert!(terminator_findings(&file).is_empty());
    for line in file.lines_mut() {
        if let Line::Header(header) = line
            && let Header::Options { options } = header.header_mut()
        {
            *options =
                ChatOptionFlags::from_flag(ChatOptionFlag::Known(KnownChatOptionFlag::NoAlign));
        }
    }
    assert!(!is_ca(&file));
    assert!(
        is_no_align(&file),
        "in-place header edits drive pipeline selection"
    );
}

// Test concurrency talkbank-parser-tests-header-metadata-corpus-isolation: all mutation is local
// to each owned model. Native peers use separate instances, with no workers or provider state.

// Test state talkbank-parser-tests-header-metadata-corpus-state: read-only canonical sources and
// per-backend raw edited models, completed findings and independently decoded JSON. No source file
// is modified.

/// Guards: Current option headers immediately govern CA and no-align policy
/// Kind: policy
/// Not a type: Header lines own current metadata. ErrorFree source admission and completed
///   raw-model observations keep the phase distinction explicit when test edits withdraw
///   provenance. The obsolete partial-validation module is removed. Terminator controls now use
///   CompletedDiagnostics from the current model validator and typed MissingTerminator findings.
///   Actual removal, restoration and replacement of the source @Options line must change current
///   CA/no-align queries, waive E305 only while CA is present and produce E305 after removal. Those
///   source-dependent semantic choices remain observable after header-owned metadata eliminates
///   detached caches.
/// State: [talkbank-parser-tests-header-metadata-corpus-state]
/// Concurrency: [talkbank-parser-tests-header-metadata-corpus-isolation]
#[test]
fn header_metadata_option_policy_follows_edits_in_both_backends() {
    edited_option_policy(&talkbank_parser::TreeSitterParser::new().unwrap());
    edited_option_policy(&talkbank_parser_re2c::Re2cParser::new());
}

fn wire_metadata(parser: &impl ChatParser) {
    use talkbank_model::validation::{JsonImportRefusal, ValidChatFile};

    let file = reference(parser, "corpus/reference/core/headers-time-and-types.cha");
    let mut wire = serde_json::to_value(&file).unwrap();
    let imported = ValidChatFile::from_json(&wire.to_string(), TranscriptName::Anonymous).unwrap();
    assert!(is_ca(imported.document()));

    wire["options"] = serde_json::json!([]);
    assert!(matches!(
        ValidChatFile::from_json(&wire.to_string(), TranscriptName::Anonymous),
        Err(JsonImportRefusal::Malformed(_))
    ));

    let file = reference(parser, "corpus/reference/audio/english-child-speech.cha");
    let expected = file.media_header().unwrap();
    let mut wire = serde_json::to_value(&file).unwrap();
    let imported = ValidChatFile::from_json(&wire.to_string(), TranscriptName::Anonymous).unwrap();
    assert_eq!(imported.document().media_header(), Some(expected));

    wire["media"] = serde_json::to_value(expected).unwrap();
    assert!(matches!(
        ValidChatFile::from_json(&wire.to_string(), TranscriptName::Anonymous),
        Err(JsonImportRefusal::Malformed(_))
    ));
}

/// Guards: JSON imports preserve authored CA and media headers and refuse root overrides.
/// Kind: wire
/// Not a type: The closed wire envelope keeps header authority in typed lines after decoding.
///   Both parsers' authored CA and media declarations must cross JSON intact. JSON supplied by an
///   external producer can still contain obsolete root keys, so decoding must refuse those bytes.
/// State: [talkbank-parser-tests-header-metadata-corpus-state]
/// Concurrency: [talkbank-parser-tests-header-metadata-corpus-isolation]
#[test]
fn header_metadata_wire_uses_lines_without_independent_overrides() {
    wire_metadata(&talkbank_parser::TreeSitterParser::new().unwrap());
    wire_metadata(&talkbank_parser_re2c::Re2cParser::new());
}

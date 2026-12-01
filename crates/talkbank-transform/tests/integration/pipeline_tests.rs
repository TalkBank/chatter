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

//! Integration tests for the parse/validate/convert pipeline.
//!
//! Tests cover: parse_and_validate, streaming parse, file I/O, and conversion.

use std::io::Write as _;
use talkbank_model::model::TranscriptName;
use talkbank_model::{ErrorCollector, ParseValidateOptions};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::test_error::ParseProductTestExt;
use talkbank_transform::{
    JsonLayout, NormalizationSource, PipelineError, chat_to_json, normalize_chat,
    parse_and_validate, parse_and_validate_streaming, parse_and_validate_streaming_with_parser,
    parse_file_and_validate,
};

/// Minimal valid CHAT file with one utterance and a %mor tier.
const VALID_CHAT: &str = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Child\n@ID:\teng|corpus|CHI|||||Child|||\n*CHI:\thello world .\n%mor:\tn|hello n|world .\n@End\n";

/// Minimal valid CHAT file without utterances.
const MINIMAL_CHAT: &str = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Child\n@ID:\teng|corpus|CHI|||||Child|||\n@End\n";

// ===== Rewrite admission =====

/// A completed model edit, validated: `Rewrite` takes only a valid transcript.
fn valid_edit(
    edit: talkbank_model::ChatFileEdit,
) -> talkbank_model::ErrorFreeChatFile<talkbank_model::validation::ValidChatFile> {
    edit.admit()
        .expect("recovery-free edit")
        .validated(
            talkbank_model::RuleSelection::new(),
            &talkbank_model::NullErrorSink,
            TranscriptName::Anonymous,
        )
        .expect("the edited control is valid")
}

// Test state talkbank-transform-pipeline-tests-state: an embedded canonical transcript supplies
// repeated utterances. Each model edit consumes its optional validation state.

/// The public rewrite boundary must not reuse one surviving occurrence as
/// evidence for two source lines. Mutate an authored model, not CHAT syntax.
/// Guards: rewrite admission cannot reuse a surviving repeated utterance as evidence for a deleted occurrence.
/// Kind: boundary
/// Not a type: the valid proof has no source-loss authority, which requires ordered disjoint witnesses against the exact authored source bytes.
/// State: [talkbank-transform-pipeline-tests-state]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn rewrite_refuses_a_deleted_duplicate_utterance() {
    use talkbank_model::{Line, WriteChat};

    let source =
        include_str!("../../../../corpus/reference/word-features/currency-number-spelling.cha");
    let model = TreeSitterParser::new()
        .unwrap()
        .parse_chat_file(source)
        .expect_valid();
    let repeated: Vec<_> = model
        .lines()
        .iter()
        .enumerate()
        .filter_map(|(index, line)| match line {
            Line::Record(record) => panic!("a test fixture holds a file record: {record:?}"),
            Line::Unreadable(line) => {
                panic!(
                    "a test fixture holds an unreadable line: {:?}",
                    line.bytes()
                )
            }
            Line::Utterance(utterance)
                if utterance.main.to_chat_string().trim_end() == "*CHI:\ttwelve euros ." =>
            {
                Some(index)
            }
            Line::Utterance(_) | Line::Header(_) => None,
        })
        .collect();
    assert_eq!(repeated.len(), 2, "authored repeated-utterance control");
    assert!(talkbank_transform::Rewrite::of(&model, source).is_ok());
    let mut model = model.into_editable();
    model.lines_mut().remove(repeated[0]);
    let model = valid_edit(model);
    assert!(
        talkbank_transform::Rewrite::of(&model, source).is_err(),
        "one surviving occurrence must not certify the deleted duplicate"
    );
}

/// Preserving every line's spelling does not permit changing their order.
/// Guards: rewrite admission rejects source utterances whose spelling survives but whose order changes.
/// Kind: boundary
/// Not a type: the original byte sequence and edited model must be compared before a private Rewrite can be issued.
/// State: [talkbank-transform-pipeline-tests-state]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn rewrite_refuses_reordered_utterances() {
    use talkbank_model::Line;

    let source =
        include_str!("../../../../corpus/reference/word-features/currency-number-spelling.cha");
    let mut model = TreeSitterParser::new()
        .unwrap()
        .parse_chat_file(source)
        .expect_valid()
        .into_editable();
    let first = model
        .lines()
        .iter()
        .position(|line| matches!(line, Line::Utterance(_)))
        .unwrap();
    assert!(matches!(model.lines()[first + 1], Line::Utterance(_)));
    let moved = model.lines_mut().remove(first);
    model.lines_mut().insert(first + 1, moved);
    let model = valid_edit(model);
    assert!(
        talkbank_transform::Rewrite::of(&model, source).is_err(),
        "normalization cannot reorder the authored utterances"
    );
}

// ===== Parse & validate (5 tests) =====

/// Guards: optional validation retains its selected phase, policy and name, and the validated phase writes the canonical bytes.
/// Kind: wire
/// Not a type: the phase variants carry completed evidence, while runtime options select the policy, and the valid transcript's writer must preserve the canonical bytes.
/// State: an embedded canonical English transcript is parsed with one locally owned parser under three explicit policies.
/// Concurrency: none, models and parser belong to this test.
#[test]
fn optional_validation_retains_the_selected_phase_and_chat_wire() -> Result<(), PipelineError> {
    let source = include_str!("../../../../corpus/reference/languages/eng-conversation.cha");
    let parser = TreeSitterParser::new().unwrap();
    for options in [
        ParseValidateOptions::default(),
        ParseValidateOptions::default().with_validation(),
        ParseValidateOptions::default().with_alignment(),
    ] {
        let expected_rules = options.validation_policy().map(|coverage| coverage.rules());
        let file = talkbank_transform::parse_and_validate_with_parser(&parser, source, options)?;
        assert_eq!(file.validation().map(|proof| proof.rules()), expected_rules);
        // Only the validated phase holds the canonical writer.
        if let Some(proof) = file.validation() {
            assert_eq!(proof.name(), TranscriptName::Anonymous);
            assert_eq!(talkbank_model::WriteChat::to_chat_string(proof), source);
        }
    }
    Ok(())
}

// Test concurrency talkbank-transform-pipeline-tests-isolation: all inputs collectors and Rewrite
// owners are independent. No filesystem or process settings are changed by these in-memory
// contracts.

// Test state talkbank-transform-pipeline-tests-state-2: every case owns its real parser attempts
// and source models. Rendering layout may share immutable schema initialization; normalization
// retains its source/name owner without runtime fixture reads.

/// Guards: Required pipeline admission refuses a transcript missing End.
/// Kind: boundary
/// Not a type: ParsedChatFile carries parse or validated admission, NormalizationSource binds a
///   transcript name to source and Rewrite privately retains the ordered preservation decision.
///   Streaming controls observe actual sink delivery. Actual complete metadata and speech without
///   the closing header must yield a refusal.
/// State: [talkbank-transform-pipeline-tests-state-2]
/// Concurrency: [talkbank-transform-pipeline-tests-isolation]
#[test]
fn parse_invalid_missing_end() {
    // Missing @End triggers parse error
    let content = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Child\n@ID:\teng|corpus|CHI|||||Child|||\n*CHI:\thello .\n";
    let options = ParseValidateOptions::default().with_validation();
    let result = parse_and_validate(content, options);
    assert!(result.is_err(), "Missing @End should produce an error");
}

/// Guards: Required pipeline admission refuses a transcript missing Begin.
/// Kind: boundary
/// Not a type: ParsedChatFile carries parse or validated admission, NormalizationSource binds a
///   transcript name to source and Rewrite privately retains the ordered preservation decision.
///   Streaming controls observe actual sink delivery. The UTF8 Languages Participants End bytes
///   cannot silently gain a complete-document proof.
/// State: [talkbank-transform-pipeline-tests-state-2]
/// Concurrency: [talkbank-transform-pipeline-tests-isolation]
#[test]
fn parse_invalid_missing_begin() {
    // Missing @Begin triggers parse/validation error
    let content = "@UTF8\n@Languages:\teng\n@Participants:\tCHI Child\n@End\n";
    let options = ParseValidateOptions::default().with_validation();
    let result = parse_and_validate(content, options);
    assert!(result.is_err(), "Missing @Begin should produce an error");
}

/// Guards: Empty source cannot acquire parse-only document admission.
/// Kind: boundary
/// Not a type: ParsedChatFile carries parse or validated admission, NormalizationSource binds a
///   transcript name to source and Rewrite privately retains the ordered preservation decision.
///   Streaming controls observe actual sink delivery. The zero-byte input must return a refusal
///   through the public convenience entry.
/// State: [talkbank-transform-pipeline-tests-state-2]
/// Concurrency: [talkbank-transform-pipeline-tests-isolation]
#[test]
fn parse_empty_content() {
    let options = ParseValidateOptions::default();
    let result = parse_and_validate("", options);
    assert!(result.is_err(), "Empty content should produce an error");
}

// ===== Streaming parse (3 tests) =====

/// Guards: Required streaming rejection delivers its actual diagnostics.
/// Kind: boundary
/// Not a type: ParsedChatFile carries parse or validated admission, NormalizationSource binds a
///   transcript name to source and Rewrite privately retains the ordered preservation decision.
///   Streaming controls observe actual sink delivery. The incomplete hello source must both fail
///   admission and populate the supplied collector.
/// State: [talkbank-transform-pipeline-tests-state-2]
/// Concurrency: [talkbank-transform-pipeline-tests-isolation]
#[test]
fn streaming_parse_collects_errors() -> Result<(), PipelineError> {
    // Invalid content: missing @End
    let content = "@UTF8\n@Begin\n*CHI:\thello .\n";
    let options = ParseValidateOptions::default().with_validation();
    let errors = ErrorCollector::new();
    let result = parse_and_validate_streaming(content, options, &errors);
    assert!(
        result.is_err(),
        "required validation must reject invalid input"
    );
    // Errors should be collected in the sink
    let error_vec = errors.into_vec();
    assert!(
        !error_vec.is_empty(),
        "Streaming parse of invalid content should collect errors"
    );
    Ok(())
}

/// Guards: Required streaming validation returns actual speech without error findings.
/// Kind: boundary
/// Not a type: ParsedChatFile carries parse or validated admission, NormalizationSource binds a
///   transcript name to source and Rewrite privately retains the ordered preservation decision.
///   Streaming controls observe actual sink delivery. The supplied MOR-bearing source must yield
///   one utterance and no error-severity collector records.
/// State: [talkbank-transform-pipeline-tests-state-2]
/// Concurrency: [talkbank-transform-pipeline-tests-isolation]
#[test]
fn streaming_parse_valid_no_errors() -> Result<(), PipelineError> {
    let options = ParseValidateOptions::default().with_validation();
    let errors = ErrorCollector::new();
    let chat_file = parse_and_validate_streaming(VALID_CHAT, options, &errors)?;
    let error_vec = errors.into_vec();
    // Filter to actual errors (not warnings)
    let actual_errors: Vec<_> = error_vec.iter().filter(|e| e.is_error()).collect();
    assert!(
        actual_errors.is_empty(),
        "Valid CHAT should produce no errors, got: {:?}",
        actual_errors
    );
    assert_eq!(chat_file.document().utterances().count(), 1);
    Ok(())
}

/// Guards: Reusing a native parser keeps successive document results and findings independent.
/// Kind: boundary
/// Not a type: ParsedChatFile carries parse or validated admission, NormalizationSource binds a
///   transcript name to source and Rewrite privately retains the ordered preservation decision.
///   Streaming controls observe actual sink delivery. The speech source then header-only source
///   must yield counts one and zero with both actual collectors empty.
/// State: [talkbank-transform-pipeline-tests-state-2]
/// Concurrency: [talkbank-transform-pipeline-tests-isolation]
#[test]
fn streaming_parse_with_parser_reuse() -> Result<(), PipelineError> {
    let parser =
        TreeSitterParser::new().map_err(|e| PipelineError::ParserCreation(format!("{e}")))?;
    let options = ParseValidateOptions::default();

    // Parse two different inputs with the same parser instance
    let errors1 = ErrorCollector::new();
    let file1 =
        parse_and_validate_streaming_with_parser(&parser, VALID_CHAT, options.clone(), &errors1)?;
    assert_eq!(file1.document().utterances().count(), 1);

    let errors2 = ErrorCollector::new();
    let file2 = parse_and_validate_streaming_with_parser(&parser, MINIMAL_CHAT, options, &errors2)?;
    assert_eq!(file2.document().utterances().count(), 0);
    assert!(errors1.into_vec().is_empty());
    assert!(errors2.into_vec().is_empty());

    Ok(())
}

// ===== File I/O (3 tests) =====

// Test concurrency talkbank-transform-pipeline-tests-isolation-2: temporary namespace ownership
// isolates parallel cases and removes the former globally guessed missing path.

// Test state talkbank-transform-pipeline-tests-state-3: each contract owns a unique temporary
// directory and either a written CHAT file or an intentionally absent child for the exact file-
// adapter effect.

/// Guards: The named file adapter reads validates and returns the stored speech turn.
/// Kind: boundary
/// Not a type: The file pipeline resolves stored identity and admits read source before model
///   access. Owning a temporary directory fixes the namespace while read and missing-child outcomes
///   remain external observations. The actual temporary test.cha bytes must traverse disk parsing
///   and required validation into one utterance.
/// State: [talkbank-transform-pipeline-tests-state-3]
/// Concurrency: [talkbank-transform-pipeline-tests-isolation-2]
#[test]
fn parse_file_valid() -> Result<(), PipelineError> {
    let dir = tempfile::tempdir().map_err(PipelineError::Io)?;
    let file_path = dir.path().join("test.cha");
    {
        let mut f = std::fs::File::create(&file_path).map_err(PipelineError::Io)?;
        f.write_all(VALID_CHAT.as_bytes())
            .map_err(PipelineError::Io)?;
    }
    let options = ParseValidateOptions::default().with_validation();
    let chat_file = parse_file_and_validate(&file_path, options)?;
    assert_eq!(chat_file.document().utterances().count(), 1);
    Ok(())
}

/// Guards: A missing stored path is reported as an I/O refusal.
/// Kind: boundary
/// Not a type: The file pipeline resolves stored identity and admits read source before model
///   access. Owning a temporary directory fixes the namespace while read and missing-child outcomes
///   remain external observations. The uncreated missing.cha child inside an owned directory must
///   fail before parser admission.
/// State: [talkbank-transform-pipeline-tests-state-3]
/// Concurrency: [talkbank-transform-pipeline-tests-isolation-2]
#[test]
fn parse_file_not_found() {
    let dir = tempfile::tempdir().expect("owned missing-file namespace");
    let path = dir.path().join("missing.cha");
    let options = ParseValidateOptions::default();
    let result = parse_file_and_validate(&path, options);
    assert!(
        matches!(result, Err(PipelineError::Io(_))),
        "Nonexistent file should return IO error, got: {:?}",
        result.err()
    );
}

/// An empty file that exists is refused by parsing, not by I/O. Setup
/// failures fail the test: it used to skip its assertion when the temporary
/// directory could not be made, and to ignore a failed write, which left no
/// file and so "passed" on the not-found error.
/// Guards: A readable empty file is refused by parsing rather than treated as an I/O error.
/// Kind: boundary
/// Not a type: The file pipeline resolves stored identity and admits read source before model
///   access. Owning a temporary directory fixes the namespace while read and missing-child outcomes
///   remain external observations. The actual zero-byte empty.cha must pass reading and fail at its
///   input admission boundary.
/// State: [talkbank-transform-pipeline-tests-state-3]
/// Concurrency: [talkbank-transform-pipeline-tests-isolation-2]
#[test]
fn parse_file_empty() -> Result<(), PipelineError> {
    let dir = tempfile::tempdir().map_err(PipelineError::Io)?;
    let file_path = dir.path().join("empty.cha");
    std::fs::write(&file_path, "").map_err(PipelineError::Io)?;
    let options = ParseValidateOptions::default();
    let result = parse_file_and_validate(&file_path, options);
    assert!(
        matches!(&result, Err(error) if !matches!(error, PipelineError::Io(_))),
        "an existing empty file must be refused by parsing, got: {:?}",
        result.err()
    );
    Ok(())
}

// ===== Conversion (4 tests) =====

/// Guards: JSON layout changes whitespace while preserving decoded document content.
/// Kind: boundary
/// Not a type: JsonLayout is a closed choice of serializer, but that serde's pretty and
///   compact writers emit the same object is a fact of their bytes. The same valid CHAT source
///   must produce a shorter compact form and equal decoded objects under both layouts.
/// State: [talkbank-transform-pipeline-tests-state-2]
/// Concurrency: [talkbank-transform-pipeline-tests-isolation]
#[test]
fn chat_to_json_compact_vs_pretty() -> Result<(), talkbank_transform::JsonRefusal> {
    let pretty = chat_to_json(VALID_CHAT, TranscriptName::Anonymous, JsonLayout::Pretty)?;
    let compact = chat_to_json(VALID_CHAT, TranscriptName::Anonymous, JsonLayout::Compact)?;

    assert!(
        compact.len() < pretty.len(),
        "Compact JSON ({} bytes) should be shorter than pretty ({} bytes)",
        compact.len(),
        pretty.len()
    );
    // Both should be valid JSON
    let pretty_value: serde_json::Value = serde_json::from_str(&pretty).expect("pretty JSON");
    let compact_value: serde_json::Value = serde_json::from_str(&compact).expect("compact JSON");
    assert!(pretty_value.is_object());
    assert_eq!(pretty_value, compact_value);
    Ok(())
}

/// Guards: Canonical normalized CHAT is stable under a second full normalization.
/// Kind: boundary
/// Not a type: normalization validates fully before writing, NormalizationSource binds a
///   transcript name to source and Rewrite privately retains the ordered preservation decision.
///   The first checked Rewrite bytes must become an admitted second source with exactly equal
///   output.
/// State: [talkbank-transform-pipeline-tests-state-2]
/// Concurrency: [talkbank-transform-pipeline-tests-isolation]
#[test]
fn normalize_chat_idempotent() -> Result<(), PipelineError> {
    // `normalize_chat` returns the proof, not a bare `String`: holding it is
    // the point, so the text comes through `text()`.
    let first = normalize_chat(NormalizationSource::new(
        VALID_CHAT,
        TranscriptName::Anonymous,
    ))?;
    let second = normalize_chat(NormalizationSource::new(
        first.text(),
        TranscriptName::Anonymous,
    ))?;
    assert_eq!(
        first.text(),
        second.text(),
        "Normalizing twice should produce the same output"
    );
    Ok(())
}

/// Guards: Normalization carries the selected filename into its validation, and an invalid
///   transcript is refused with its diagnostics instead of rewritten.
/// Kind: boundary
/// Not a type: normalization validates fully before writing, NormalizationSource binds a
///   transcript name to source and Rewrite privately retains the ordered preservation decision.
///   The authored E531 specimen must admit matching or anonymous names and refuse other_sample
///   with MediaFilenameMismatch.
/// State: [talkbank-transform-pipeline-tests-state-2]
/// Concurrency: [talkbank-transform-pipeline-tests-isolation]
#[test]
fn normalize_chat_preserves_explicit_transcript_identity() {
    use std::path::Path;
    use talkbank_model::ErrorCode;

    let content = include_str!("../../../../spec/rules/E531/media_sample.cha");

    // The same source is admissible under its actual name or when genuinely
    // anonymous, but a different supplied name must survive to E531.
    for name in [
        TranscriptName::for_path(Path::new("media_sample.cha")),
        TranscriptName::Anonymous,
    ] {
        let source = NormalizationSource::new(content, name);
        normalize_chat(source).expect("matching or explicitly anonymous source");
    }

    let source = NormalizationSource::new(
        content,
        TranscriptName::for_path(Path::new("other_sample.cha")),
    );
    let failure =
        normalize_chat(source).expect_err("named mismatch must fail before normalization");
    let diagnostics = failure.diagnostics().expect("validation diagnostics");
    assert!(
        diagnostics
            .iter()
            .any(|error| error.code == ErrorCode::MediaFilenameMismatch),
        "{diagnostics:?}"
    );
}

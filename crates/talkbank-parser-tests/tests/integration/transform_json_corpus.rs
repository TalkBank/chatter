//! JSON conversion must not bypass authored CHAT admission requirements.

use talkbank_model::ReadChatFile as _;
use talkbank_model::model::{ChatFile, SemanticEq, TranscriptName};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::repo_paths::workspace_root;
use talkbank_parser_tests::test_error::strict_parse;
use talkbank_transform::{JsonLayout, JsonRefusal, chat_to_json};

#[path = "ca_omission_import_corpus.rs"]
mod ca_omission_import_corpus;

/// Guards: Detached CHAT written by imported JSON reports every forbidden
///   control in both header and tier text, with no original source location.
/// Kind: wire
/// Not a type: The inspection state recognizes a split underline pair, but
///   free-text JSON can carry arbitrary Unicode. These actual imported bytes
///   must supply diagnostic text and exact excerpts without inventing spans.
/// State: A committed CHAT example is exported once and modified in memory.
/// Concurrency: The model, name and edited JSON are local to this test.
#[test]
fn detached_json_reports_all_written_control_characters() {
    use std::path::Path;
    use talkbank_model::validation::{JsonImportRefusal, ValidChatFile};
    use talkbank_model::{DiagnosticLocation, ErrorCode};
    use talkbank_parser_tests::repo_paths::spec_example;

    let filename = "underline-controls-across-transcript-payloads.cha";
    let source = spec_example(&format!("rules/E315/{filename}"));
    let name = TranscriptName::for_path(Path::new(filename));
    let wire = chat_to_json(&source, name, JsonLayout::Compact).expect("authored CHAT");
    let damaged = wire
        .replace(r"\u0002\u0001café", r"\u0002\u0003café")
        .replace(r"softly\u0002\u0002", r"softly\u0002\u007f");
    let Err(JsonImportRefusal::Rejected(refused)) = ValidChatFile::from_json(&damaged, name) else {
        panic!("detached JSON with forbidden controls should fail model validation");
    };
    let JsonRefusal::Invalid(diagnostics) = JsonRefusal::of_validation_failure(*refused) else {
        panic!("the conversion adapter should retain the invalidity verdict");
    };
    let contexts: Vec<_> = diagnostics
        .iter()
        .filter(|finding| finding.code == ErrorCode::InvalidControlCharacter)
        .map(|finding| {
            assert_eq!(finding.location, DiagnosticLocation::Unlocated);
            let context = finding.context.as_ref().expect("written diagnostic text");
            context
                .source_text
                .get(context.span.start()..context.span.end())
                .expect("the exact forbidden scalar")
        })
        .collect();
    assert_eq!(contexts, ["\u{2}", "\u{3}", "\u{2}", "\u{7f}"]);
}

/// Unknown imported annotations retain their payload and owning source span;
/// deserialization is not validation, even for a nonempty annotation list.
/// Guards: unknown annotation JSON is refused without silent repair.
/// Kind: wire
/// Not a type: External JSON can supply unknown annotation tags, and deserialization must reject their actual wire values without substituting a plausible model entry.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn reference_unknown_annotation_imports_fail_admission_without_repair() {
    use talkbank_model::model::{ContentAnnotation, Line, UtteranceContent};
    use talkbank_model::{ErrorCode, ErrorCollector};

    let path = workspace_root().join("corpus/reference/annotation/groups-regular.cha");
    let source = std::fs::read_to_string(&path).expect("authored annotated words and groups");
    let parser = TreeSitterParser::new().expect("parser");
    let original = strict_parse(parser.parse_chat_file(&source)).expect("control syntax");
    let control_errors = ErrorCollector::new();
    original
        .document()
        .clone()
        .validate_construction(
            talkbank_model::RuleSelection::new(),
            &control_errors,
            TranscriptName::Anonymous,
        )
        .expect("unchanged control is valid");

    for text in ["", "imported detail"] {
        let wire = serde_json::json!({"type": "unknown", "marker": "qq", "text": text});
        let imported: ContentAnnotation = serde_json::from_value(wire.clone())
            .expect("unknown annotations are retained by the wire model");
        assert_eq!(
            serde_json::to_value(&imported).expect("retained annotation"),
            wire
        );
        // Lossless output is not admission: an imported unknown annotation
        // remains invalid even when its spelling can be preserved for an editor.
        let spelling = if text.is_empty() {
            "[qq]"
        } else {
            "[qq imported detail]"
        };
        assert_eq!(imported.to_string(), spelling);
        assert!(
            super::serialization_sink_contracts::assert_output_refusals(
                |mut writer| imported.write_chat(&mut writer),
                &path,
            ) > 0
        );
        let mut file = original.edit_copy();
        let mut expected_spans = Vec::new();
        let mut word_hosts = 0;
        let mut group_hosts = 0;
        for line in file.lines_mut() {
            let Line::Utterance(utterance) = line else {
                continue;
            };
            for item in &mut utterance.edit_tiers().main.content.content {
                let (annotations, span) = if let UtteranceContent::AnnotatedWord(word) = item {
                    word_hosts += 1;
                    (&mut word.scoped_annotations, word.location)
                } else if let UtteranceContent::AnnotatedGroup(group) = item {
                    group_hosts += 1;
                    (&mut group.scoped_annotations, group.location)
                } else {
                    continue;
                };
                // Mutate a payload through the nonempty owner's public iterator;
                // no empty annotated wrapper or parser recovery is fabricated.
                *annotations
                    .into_iter()
                    .next()
                    .expect("nonempty by construction") = imported.clone();
                expected_spans.push(span);
            }
        }
        assert!(word_hosts > 0 && group_hosts > 0);
        let before = serde_json::to_value(file.document()).expect("imported document");
        let errors = ErrorCollector::new();
        let refusal = file
            .admit()
            .expect("recovery-free imported annotation")
            .validated(
                talkbank_model::RuleSelection::new(),
                &errors,
                TranscriptName::Anonymous,
            )
            .expect_err("unknown annotation cannot acquire a valid-document proof");
        assert!(!refusal.has_internal_failure());
        let findings = errors.into_vec();
        let unknown: Vec<_> = findings
            .iter()
            .filter(|error| error.code == ErrorCode::UnknownAnnotation)
            .collect();
        assert_eq!(unknown.len(), expected_spans.len(), "{findings:?}");
        let message = if text.is_empty() {
            "could not read [qq] as a scoped annotation"
        } else {
            "could not read [qq imported detail] as a scoped annotation"
        };
        for (finding, span) in unknown.into_iter().zip(expected_spans) {
            assert_eq!(
                finding.location.span().expect("located diagnostic"),
                span.span().expect("located")
            );
            assert_eq!(finding.message, message);
        }
        assert_eq!(
            serde_json::to_value(refusal.into_unchecked()).expect("rejected model payload"),
            before
        );
    }
}

// Test concurrency talkbank-parser-tests-transform-json-corpus-isolation: each import mutation
// owns its JSON and decoded model. No external mutable state is shared.

// Test state talkbank-parser-tests-transform-json-corpus-state: read-only committed reference,
// specification and manifest bytes supply actual wire controls. Parser, JSON mutations and
// diagnostics are local.

/// Guards: External JSON deletion cannot fabricate admitted CHAT content
/// Kind: wire
/// Not a type: Typed parser provenance is withdrawn by JSON transport. Raw imported drafts retain
///   unsupported lexical content until consuming validation grants or refuses admission. Validated
///   owners keep original findings and prohibit a decoded model from inventing parser health or
///   source locations. Truncated JSON, null or scalar main content and an empty array must
///   distinguish wire syntax, schema and semantic refusal, including incomplete speaker-ID receipt
///   JSON.
/// State: [talkbank-parser-tests-transform-json-corpus-state]
/// Concurrency: [talkbank-parser-tests-transform-json-corpus-isolation]
#[test]
fn reference_json_content_deletion_requires_model_admission() {
    use talkbank_model::{ErrorCode, ErrorCollector};
    let path = workspace_root().join("corpus/reference/core/basic-conversation.cha");
    let source = std::fs::read_to_string(&path).expect("reference source");
    let parser = TreeSitterParser::new().expect("parser");
    let original = talkbank_transform::parse_validated_with_parser(
        &parser,
        &source,
        talkbank_model::RuleSelection::new(),
        TranscriptName::Anonymous,
        &talkbank_model::NullErrorSink,
    )
    .expect("admit reference transcript");
    let wire = serde_json::to_value(&original).expect("admitted wire shape");
    use talkbank_transform::json::{
        JsonError, is_schema_validation_available, schema_load_error, validate_json_string,
    };
    assert!(
        is_schema_validation_available(),
        "embedded schema must load for import"
    );
    assert_eq!(schema_load_error(), None);
    let encoded = serde_json::to_string(&wire).expect("reference JSON text");
    validate_json_string(&encoded).expect("unchanged reference satisfies the wire schema");
    let mut truncated = encoded;
    assert_eq!(truncated.pop(), Some('}'), "document JSON is an object");
    let error = validate_json_string(&truncated).expect_err("truncated external JSON");
    assert!(
        matches!(error, JsonError::SerializationError(_)),
        "JSON syntax failure is not schema drift or CHAT invalidity"
    );
    assert!(error.to_string().starts_with("JSON serialization failed: "));
    let control: ChatFile =
        talkbank_parser_tests::test_error::json_import(&wire.to_string()).expect("unchanged JSON");
    assert!(control.semantic_eq(original.document()));
    let mut empty = wire.clone();
    let turn = empty["lines"]
        .as_array_mut()
        .expect("document lines")
        .iter_mut()
        .find(|line| line["line_type"] == "utterance")
        .expect("actual reference turn");
    let content = &mut turn["main"]["content"]["content"];
    assert!(
        !content
            .as_array()
            .expect("reference content items")
            .is_empty()
    );
    *content = serde_json::json!([]);
    // This is deliberately malformed external JSON, not a parser-produced
    // empty tier and not permission to clear recovery provenance on an AST.
    let imported: ChatFile = talkbank_parser_tests::test_error::json_import(&(empty).to_string())
        .expect("JSON shape alone admits an array");
    let errors = ErrorCollector::new();
    assert!(
        imported
            .validate_construction(
                talkbank_model::RuleSelection::new(),
                &errors,
                TranscriptName::Anonymous
            )
            .is_err(),
        "deserialization must not certify empty main-tier content"
    );
    let diagnostics = errors.into_vec();
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert_eq!(diagnostics[0].code, ErrorCode::EmptyUtterance);
    assert!(diagnostics[0].message.contains("no content after speaker"));

    for malformed in [
        serde_json::Value::Null,
        serde_json::json!({}),
        serde_json::json!(42),
    ] {
        let mut invalid_shape = wire.clone();
        let turn = invalid_shape["lines"]
            .as_array_mut()
            .expect("lines")
            .iter_mut()
            .find(|line| line["line_type"] == "utterance")
            .expect("reference turn");
        turn["main"]["content"]["content"] = malformed;
        let invalid_text = serde_json::to_string(&invalid_shape).expect("syntactically valid JSON");
        let error = validate_json_string(&invalid_text).expect_err("wrong content shape");
        let JsonError::SchemaValidationError { message } = &error else {
            panic!("wrong wire shape must not masquerade as schema-load failure: {error}");
        };
        assert!(!message.is_empty());
        assert!(
            error
                .to_string()
                .starts_with("JSON schema validation failed: ")
        );
        assert!(
            talkbank_parser_tests::test_error::json_import(&(invalid_shape).to_string()).is_err(),
            "non-array content must fail structural admission"
        );
    }
}

/// Guards: Header vocabulary imports require original string shapes
/// Kind: wire
/// Not a type: Typed parser provenance is withdrawn by JSON transport. Raw imported drafts retain
///   unsupported lexical content until consuming validation grants or refuses admission. Validated
///   owners keep original findings and prohibit a decoded model from inventing parser health or
///   source locations. All six source-derived vocabulary families must preserve exact strings and
///   refuse external null, integer, array and wrapper object payloads.
/// State: [talkbank-parser-tests-transform-json-corpus-state]
/// Concurrency: [talkbank-parser-tests-transform-json-corpus-isolation]
#[test]
fn canonical_header_vocabularies_require_string_shaped_json() {
    use std::collections::BTreeSet;
    use talkbank_model::model::Header;
    use talkbank_parser_tests::chat_corpus::ChatCorpus;

    fn check<T>(value: &T, seen: &mut BTreeSet<String>)
    where
        T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug,
    {
        let wire = serde_json::to_value(value).expect("header vocabulary wire");
        let text = wire
            .as_str()
            .expect("header vocabularies are string-valued");
        if !seen.insert(text.to_owned()) {
            return;
        }
        let restored: T = serde_json::from_value(wire.clone()).expect("string admission");
        assert_eq!(
            &restored, value,
            "recognized and unsupported tokens remain distinct"
        );
        // Mutate only the external JSON shape, not CHAT text or parser state.
        for malformed in [
            serde_json::Value::Null,
            serde_json::json!(42),
            serde_json::json!([wire.clone()]),
            serde_json::json!({"value": wire}),
        ] {
            assert!(
                serde_json::from_value::<T>(malformed).is_err(),
                "a wrapper or scalar cannot masquerade as a header token"
            );
        }
    }

    let parser = TreeSitterParser::new().expect("parser");
    let mut seen: [BTreeSet<String>; 6] = std::array::from_fn(|_| BTreeSet::new());
    for corpus in [ChatCorpus::reference(), ChatCorpus::specification()] {
        let corpus = corpus.expect("canonical corpus");
        for fixture in corpus.fixtures() {
            let errors = talkbank_model::ErrorCollector::new();
            let file = parser.parse_chat_file_streaming(fixture.source(), &errors);
            // Recovered models supply preserved token values, not validity proof.
            for header in file.headers() {
                if let Header::ID(id) = header {
                    if let Some(value) = &id.sex {
                        check(value, &mut seen[0]);
                    }
                } else if let Header::RecordingQuality { quality } = header {
                    check(quality, &mut seen[1]);
                } else if let Header::Transcription { transcription } = header {
                    check(transcription, &mut seen[2]);
                } else if let Header::Media(media) = header {
                    check(&media.media_type, &mut seen[3]);
                    if let Some(value) = &media.status {
                        check(value, &mut seen[4]);
                    }
                } else if let Header::Number { number } = header {
                    check(number, &mut seen[5]);
                }
            }
        }
    }
    assert!(
        seen.iter().all(|tokens| !tokens.is_empty()),
        "each of the six vocabulary families needs a canonical witness"
    );
}

/// External imports may preserve unsupported lexical values for diagnosis;
/// deleting a required participant field must never become valid metadata.
/// Guards: Participant imports retain invalid required-field evidence
/// Kind: wire
/// Not a type: Typed parser provenance is withdrawn by JSON transport. Raw imported drafts retain
///   unsupported lexical content until consuming validation grants or refuses admission. Validated
///   owners keep original findings and prohibit a decoded model from inventing parser health or
///   source locations. An empty speaker_code in an actual participant wire payload must retain its
///   validation code and original rejected payload. An empty role is refused by the JSON reader
///   itself, since a `ParticipantRole` is nonempty by type.
/// State: [talkbank-parser-tests-transform-json-corpus-state]
/// Concurrency: [talkbank-parser-tests-transform-json-corpus-isolation]
#[test]
fn reference_participant_imports_reject_empty_required_fields_without_repair() {
    use talkbank_model::model::{Header, ParticipantEntry};
    use talkbank_model::validation::{Validate, ValidationContext};
    use talkbank_model::{ErrorCode, ErrorCollector};

    let source = std::fs::read_to_string(
        workspace_root().join("corpus/reference/core/headers-speaker-info.cha"),
    )
    .expect("participant reference");
    let parser = TreeSitterParser::new().expect("parser");
    let file = strict_parse(parser.parse_chat_file(&source)).expect("reference syntax");
    let (header, participant) = file
        .headers()
        .find_map(|header| {
            let Header::Participants { entries } = header else {
                return None;
            };
            entries.iter().next().map(|entry| (header, entry))
        })
        .expect("reference participant");
    let context = ValidationContext::default();
    let errors = ErrorCollector::new();
    header.validate(&context, &errors);
    participant.validate(&context, &errors);
    assert!(
        errors.is_empty(),
        "unmodified metadata is the legal control"
    );

    let wire = serde_json::to_value(participant).expect("participant wire payload");
    let mut empty_role = wire.clone();
    *empty_role
        .pointer_mut("/details/role")
        .expect("required wire field") = serde_json::Value::String(String::new());
    assert!(
        serde_json::from_value::<ParticipantEntry>(empty_role).is_err(),
        "an empty role is refused where the JSON is read"
    );
    let mut mutated = wire;
    *mutated
        .pointer_mut("/speaker_code")
        .expect("required wire field") = serde_json::Value::String(String::new());
    let imported: ParticipantEntry = serde_json::from_value(mutated.clone())
        .expect("lexical import retains unsupported strings for validation");
    let errors = ErrorCollector::new();
    imported.validate(&context, &errors);
    let findings = errors.into_vec();
    assert!(
        findings
            .iter()
            .any(|error| error.code == ErrorCode::EmptyParticipantCode),
        "{findings:?}"
    );
    assert!(
        findings
            .iter()
            .all(|error| error.code != ErrorCode::InternalError)
    );
    assert_eq!(
        serde_json::to_value(&imported).expect("retained refused payload"),
        mutated
    );
}

/// Characterize the current lexical import boundary, not a commitment to keep
/// unchecked deserialization in a future checked-payload API.
/// Guards: Lexical draft imports require explicit nonempty validation
/// Kind: wire
/// Not a type: Typed parser provenance is withdrawn by JSON transport. Raw imported drafts retain
///   unsupported lexical content until consuming validation grants or refuses admission. Validated
///   owners keep original findings and prohibit a decoded model from inventing parser health or
///   source locations. External empty content arrays and RecoveryText strings must retain
///   EmptyWordContent or EmptyString with exact located and unlocated diagnostic policy.
/// State: [talkbank-parser-tests-transform-json-corpus-state]
/// Concurrency: [talkbank-parser-tests-transform-json-corpus-isolation]
#[test]
fn reference_lexical_text_imports_require_nonempty_validation() {
    use talkbank_model::alignment::helpers::{WordItem, walk_words};
    use talkbank_model::model::{RecoveryText, WordContents};
    use talkbank_model::validation::{Validate, ValidationContext};
    use talkbank_model::{DiagnosticLocation, ErrorCode, ErrorCollector};

    let source = std::fs::read_to_string(
        workspace_root().join("corpus/reference/core/basic-conversation.cha"),
    )
    .expect("reference conversation");
    let parser = TreeSitterParser::new().expect("parser");
    let file = strict_parse(parser.parse_chat_file(&source)).expect("reference syntax");
    let mut seed = None;
    for utterance in file.utterances() {
        walk_words(&utterance.main.content.content, None, &mut |item| {
            if let WordItem::Word(word) = item
                && word.raw_text() == "cookies"
            {
                seed = Some(word);
            }
        });
    }
    let word = seed.expect("reference lexical witness");
    // The content collection is an importable draft, not a nonempty-word
    // certificate. Delete its external payload without fabricating a Word or
    // choosing how inconsistent raw text should be repaired.
    let mut content_wire = serde_json::to_value(word.content()).expect("source content wire");
    let control_content: WordContents =
        serde_json::from_value(content_wire.clone()).expect("reference content import");
    let control_errors = ErrorCollector::new();
    control_content.validate(&ValidationContext::default(), &control_errors);
    assert!(control_errors.is_empty());
    let serde_json::Value::Array(items) = &mut content_wire else {
        panic!("word content wire must be an array")
    };
    assert!(!items.is_empty());
    items.clear();
    let imported_content: WordContents = serde_json::from_value(content_wire.clone())
        .expect("content imports retain draft state until validation");
    // Without a field span the finding has no source position, and says so
    // rather than claiming the start of the file.
    for (context, location) in [
        (ValidationContext::default(), DiagnosticLocation::Unlocated),
        (
            ValidationContext::default()
                .with_field_location(word.location)
                .with_field_text(word.raw_text())
                .with_field_label("word content"),
            DiagnosticLocation::from(word.location),
        ),
    ] {
        let errors = ErrorCollector::new();
        imported_content.validate(&context, &errors);
        let findings = errors.into_vec();
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].code, ErrorCode::EmptyWordContent);
        assert_eq!(findings[0].location, location);
        assert_eq!(
            serde_json::to_value(&imported_content).expect("unchanged rejected draft"),
            content_wire
        );
    }
    let admitted = RecoveryText::try_from(word.raw_text().as_str()).expect("nonempty derived text");
    assert_eq!(AsRef::<str>::as_ref(&admitted), word.raw_text());
    assert_eq!(admitted.clone().into_inner(), word.raw_text());
    let errors = ErrorCollector::new();
    admitted.validate(&ValidationContext::default(), &errors);
    assert!(errors.is_empty());

    let mut wire = serde_json::to_value(&admitted).expect("lexical wire payload");
    let serde_json::Value::String(text) = &mut wire else {
        panic!("lexical wire must be a string")
    };
    text.clear();
    assert!(
        RecoveryText::try_from(text.as_str()).is_err(),
        "constructor admission refuses deletion"
    );
    let imported: RecoveryText =
        serde_json::from_value(wire.clone()).expect("wire policy retains emptiness for validation");
    assert_eq!(imported, RecoveryText::Empty);
    for (context, location) in [
        (ValidationContext::default(), DiagnosticLocation::Unlocated),
        (
            ValidationContext::default()
                .with_field_location(word.location)
                .with_field_text(word.raw_text())
                .with_field_label("word text")
                .with_field_error_code(ErrorCode::EmptyString),
            DiagnosticLocation::from(word.location),
        ),
    ] {
        let errors = ErrorCollector::new();
        imported.validate(&context, &errors);
        let findings = errors.into_vec();
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].code, ErrorCode::EmptyString);
        assert_eq!(findings[0].location, location);
        assert_eq!(
            serde_json::to_value(&imported).expect("preserved refusal payload"),
            wire
        );
    }
}

/// Checked construction and JSON import are distinct admission boundaries.
/// Imported strings remain inspectable, but unrepresentable names must reach
/// the header-only validator used by editors, not just whole-file validation.
/// Guards: media filename mutations preserve constructor and JSON refusal evidence.
/// Kind: wire
/// Not a type: Filename admission must evaluate the supplied altered string and preserve the same refusal through JSON, including spelling that later basename reduction could hide.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn media_filename_mutations_retain_constructor_and_json_refusal_evidence() {
    use talkbank_model::model::{Header, Line, MediaFilename, MediaFilenameProblem};
    use talkbank_model::{ErrorCode, ErrorCollector};

    fn filename(file: &ChatFile) -> &MediaFilename {
        file.media_header()
            .map(|media| &media.filename)
            .expect("authored media header")
    }

    let parser = TreeSitterParser::new().expect("parser");
    for (path, noncanonical, remote) in [
        ("corpus/reference/core/headers-media.cha", false, false),
        ("corpus/reference/core/headers-media-url.cha", false, true),
        (
            "corpus/reference/core/headers-media-http-url.cha",
            false,
            true,
        ),
        ("spec/rules/W109/decomposed-media-name.cha", true, false),
    ] {
        let source =
            std::fs::read_to_string(workspace_root().join(path)).expect("canonical media control");
        let file = strict_parse(parser.parse_chat_file(&source)).expect("media syntax");
        let name = filename(&file);
        assert_eq!(
            MediaFilename::parse(name.as_str()).expect("checked admission"),
            *name
        );
        assert_eq!(name.needs_unicode_normalization(), noncanonical);
        assert_eq!(name.is_remote_url(), remote);
        assert_eq!(
            file.unvalidated_text().into_unvalidated_string(),
            source,
            "media inspection preserves source spelling"
        );
        if remote {
            let errors = ErrorCollector::new();
            file.validate_headers_only(&errors, TranscriptName::Anonymous);
            assert!(
                errors.into_vec().is_empty(),
                "opaque URLs need no local-filename repair"
            );
        }
    }

    let source =
        std::fs::read_to_string(workspace_root().join("corpus/reference/core/headers-media.cha"))
            .expect("media seed");
    let original = strict_parse(parser.parse_chat_file(&source)).expect("seed syntax");
    let seed = filename(&original).as_str();
    for (text, reason) in [
        (String::new(), MediaFilenameProblem::Empty),
        (
            format!(" {seed}"),
            MediaFilenameProblem::SurroundingWhitespace,
        ),
        (format!("{seed}\npart"), MediaFilenameProblem::LineBreak),
        (format!("{seed},part"), MediaFilenameProblem::UnquotedComma),
        (format!("{seed}\"part"), MediaFilenameProblem::StrayQuote),
    ] {
        let rejected = MediaFilename::parse(&text).expect_err("unrepresentable edit");
        assert_eq!(rejected.reason, reason);
        assert_eq!(rejected.value, text, "refusal retains the attempted input");
        let imported: MediaFilename = serde_json::from_value(serde_json::json!(text))
            .expect("JSON preserves lexical input for validation");
        let mut file = original.edit_copy();
        let mut replacements = 0;
        for line in file.lines_mut() {
            if let Line::Header(header) = line
                && let Header::Media(media) = header.header_mut()
            {
                media.filename = imported.clone();
                replacements += 1;
            }
        }
        assert_eq!(replacements, 1);
        let errors = ErrorCollector::new();
        file.validate_headers_only(&errors, TranscriptName::Anonymous);
        let findings = errors.into_vec();
        let representability: Vec<_> = findings
            .iter()
            .filter(|error| error.code == ErrorCode::MediaFilenameNotRepresentable)
            .collect();
        assert_eq!(representability.len(), 1, "{reason}: {findings:?}");
        assert_eq!(representability[0].message, reason.to_string());
        let admission_errors = ErrorCollector::new();
        assert!(
            file.document()
                .clone()
                .validate_construction(
                    talkbank_model::RuleSelection::new(),
                    &admission_errors,
                    TranscriptName::Anonymous
                )
                .is_err()
        );
        assert_eq!(
            admission_errors
                .into_vec()
                .iter()
                .filter(|error| error.code == ErrorCode::MediaFilenameNotRepresentable)
                .count(),
            1,
            "whole-file admission retains the same header refusal",
        );
        assert_eq!(
            filename(&file).as_str(),
            text,
            "validation must not repair imported content"
        );
    }
}

/// Guards: Underline imports preserve semantics while withdrawing source provenance
/// Kind: wire
/// Not a type: The valid export view requires admitted content. These authored E356 and E357
///   fixtures exercise raw marker transport, where their exact claims must survive JSON.
///   The original native markers have located spans and decoded markers are unlocated.
/// State: [talkbank-parser-tests-transform-json-corpus-state]
/// Concurrency: [talkbank-parser-tests-transform-json-corpus-isolation]
#[test]
fn underline_specs_keep_semantics_without_fabricating_wire_locations() {
    use talkbank_model::ErrorCode;
    use talkbank_model::alignment::helpers::{ContentItem, walk_content};
    use talkbank_model::model::{UnderlineMarker, Word, WordContent};

    fn inspect_word(word: &Word, inspect: &mut impl FnMut(&UnderlineMarker)) {
        for piece in word.content() {
            if let WordContent::UnderlineBegin(marker) | WordContent::UnderlineEnd(marker) = piece {
                inspect(marker);
            }
        }
    }

    let parser = TreeSitterParser::new().expect("parser");
    let mut examples = 0usize;
    for code in [
        ErrorCode::UnmatchedUnderlineBegin,
        ErrorCode::UnmatchedUnderlineEnd,
    ] {
        let page = talkbank_parser_tests::example_claims::ExampleDirectory::rule(code)
            .expect("underline rule page");
        for (entry, source) in page
            .sources()
            .map(|loaded| loaded.expect("underline example"))
        {
            examples += 1;
            let original =
                strict_parse(parser.parse_chat_file(&source)).expect("underline syntax parses");
            let wire = serde_json::to_string(original.document()).expect("model wire");
            let restored: ChatFile =
                talkbank_parser_tests::test_error::json_import(&wire).expect("typed wire model");
            assert!(
                original.semantic_eq(&restored),
                "source locations are not semantics"
            );
            for (file, located) in [(original.document(), true), (&restored, false)] {
                let mut markers = 0;
                let mut inspect = |marker: &UnderlineMarker| {
                    assert_eq!(
                        marker.location().span().is_some(),
                        located,
                        "{}",
                        entry.file().display()
                    );
                    markers += 1;
                };
                for utterance in file.utterances() {
                    walk_content(
                        &utterance.main.content.content,
                        None,
                        &mut |item| match item {
                            ContentItem::UnderlineBegin(marker)
                            | ContentItem::UnderlineEnd(marker) => inspect(marker),
                            ContentItem::Word(word) => inspect_word(word, &mut inspect),
                            ContentItem::ReplacedWord(replaced) => {
                                inspect_word(&replaced.word, &mut inspect);
                                for word in &replaced.replacement.words {
                                    inspect_word(word, &mut inspect);
                                }
                            }
                            ContentItem::Separator(_)
                            | ContentItem::Event(_)
                            | ContentItem::Pause(_)
                            | ContentItem::Action(_)
                            | ContentItem::OverlapPoint(_)
                            | ContentItem::OtherSpokenEvent(_)
                            | ContentItem::OrphanAnnotation(_)
                            | ContentItem::Unreadable(_)
                            | ContentItem::Freecode(_)
                            | ContentItem::InternalBullet(_)
                            | ContentItem::LongFeatureBegin(_)
                            | ContentItem::LongFeatureEnd(_)
                            | ContentItem::NonvocalBegin(_)
                            | ContentItem::NonvocalEnd(_)
                            | ContentItem::NonvocalSimple(_) => {}
                        },
                    );
                }
                assert!(
                    markers > 0,
                    "spec must witness markers: {}",
                    entry.file().display()
                );
                let errors = talkbank_model::ErrorCollector::new();
                file.clone().report(
                    talkbank_model::validation::ReportCoverage::new(
                        talkbank_model::RuleSelection::new(),
                        talkbank_model::validation::AlignmentValidation::Structure,
                    ),
                    &errors,
                    TranscriptName::Anonymous,
                );
                let diagnostics = errors.to_vec();
                // The page's claim holds after the wire transition: `nothing`
                // means no diagnostic at all, a list means each listed code.
                assert!(
                    entry
                        .claim()
                        .holds_of_reported(diagnostics.iter().map(|error| error.code)),
                    "underline claim after wire transition: {} {diagnostics:?}",
                    entry.file().display()
                );
            }
        }
    }
    assert!(examples > 0, "the underline rule pages hold examples");
}

/// Guards: CHAT-to-JSON conversion runs the named media checks (E531), which it once skipped
///   by validating every transcript anonymously
/// Kind: wire
/// Not a type: TranscriptName is required by the one conversion entry point, so no caller can
///   omit the name; whether a given stem matches the media header is a fact of the fixture
///   bytes, and each manifest claim must produce the admitted model or the E531 refusal under
///   both JSON layouts.
/// State: [talkbank-parser-tests-transform-json-corpus-state]
/// Concurrency: [talkbank-parser-tests-transform-json-corpus-isolation]
#[test]
fn media_name_spec_claims_survive_json_conversion() {
    let page = talkbank_parser_tests::example_claims::ExampleDirectory::rule(
        talkbank_model::ErrorCode::MediaFilenameMismatch,
    )
    .expect("the E531 rule page");
    let parser = TreeSitterParser::new().expect("parser");
    let mut outcomes = [0; 2];
    for row in page.examples() {
        let fixture = row.file().display();
        let source = row.read().expect("media-name example");
        let original =
            strict_parse(parser.parse_chat_file(&source)).expect("name examples parse cleanly");
        // The transcript name E531 compares the `@Media` name with.
        let name = row.transcript_name();
        {
            for layout in [JsonLayout::Compact, JsonLayout::Pretty] {
                match chat_to_json(&source, name, layout) {
                    Ok(wire) => {
                        assert!(
                            !row.claim().invalidates(),
                            "conversion admitted a violation: {fixture}"
                        );
                        let restored: ChatFile =
                            talkbank_parser_tests::test_error::json_import(&wire)
                                .expect("typed wire model");
                        assert!(original.semantic_eq(&restored));
                        outcomes[0] += 1;
                    }
                    Err(JsonRefusal::Invalid(errors)) => {
                        assert!(
                            row.claim()
                                .holds_for(|code| errors.iter().any(|error| error.code == code)),
                            "authored name claim: {fixture} {errors:?}"
                        );
                        assert!(
                            errors.iter().any(|error| error.code.as_str() == "E531"),
                            "name mismatch must survive conversion: {fixture}"
                        );
                        outcomes[1] += 1;
                    }
                    other => {
                        panic!("unexpected conversion outcome: {fixture} {layout:?} {other:?}")
                    }
                }
            }
        }
    }
    assert!(
        outcomes.iter().all(|count| *count > 0),
        "must witness accepted and refused name mutations: {outcomes:?}"
    );
}

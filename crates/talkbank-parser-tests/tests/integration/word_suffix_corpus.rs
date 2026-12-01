//! Word suffix admission and recovery over authored CHAT sources.

use talkbank_model::ReadChatFile as _;
use talkbank_model::alignment::helpers::{WordItem, walk_words};
use talkbank_model::{
    ChatParser, CompletedDiagnostics, ErrorCode, ErrorCollector, FormType, TranscriptName, Word,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WirePresence {
    Absent,
    Null,
    Present,
}

impl WirePresence {
    fn put(self, object: &mut serde_json::Value, field: &str, payload: &serde_json::Value) {
        match self {
            Self::Absent => {
                object.as_object_mut().expect("word object").remove(field);
            }
            Self::Null => object[field] = serde_json::Value::Null,
            Self::Present => object[field] = payload.clone(),
        }
    }
}

/// Guards: Conflicting suffix fields are refused by schema and decoder
/// Kind: wire
/// Not a type: WordSuffix is a closed alternative between form and language markers. Native
///   completion is admitted before inspecting parsed words; serde and schema admission exercise raw
///   external combinations. Missing, null and present JSON fields must agree across both actual
///   decoders after native reference parsing.
/// State: none
/// Concurrency: none
#[test]
fn reference_word_suffixes_keep_wire_spelling_and_refuse_conflicting_fields() {
    fn check(parser: &impl ChatParser, validator: &jsonschema::Validator) {
        let source = include_str!("../../../../corpus/reference/content/words-special-forms.cha");
        let errors = ErrorCollector::new();
        let file = parser
            .parse_chat_file(source, 0, &errors)
            .into_option()
            .expect("reference");
        let parsed =
            CompletedDiagnostics::admit(errors.into_vec()).expect("suffix parse completed");
        assert!(parsed.diagnostics().is_empty(), "{parsed:?}");
        let mut originals = Vec::new();
        let mut form = None;
        let mut language = None;
        for utterance in file.utterances() {
            walk_words(&utterance.main.content.content, None, &mut |item| {
                let word = match item {
                    WordItem::Word(word) => word,
                    WordItem::ReplacedWord(replaced) => &replaced.word,
                    WordItem::Separator(_) => return,
                };
                let wire = serde_json::to_value(word).expect("word JSON");
                assert!(validator.is_valid(&wire), "{wire}");
                let readback: Word = serde_json::from_value(wire.clone()).expect("readback");
                assert_eq!(readback.to_chat(), word.to_chat());
                assert_eq!(serde_json::to_value(readback).expect("readback wire"), wire);
                if word.form_type().is_some() {
                    form = Some(wire["form_type"].clone());
                }
                if word.language_marker().is_some() {
                    language = Some(wire["lang"].clone());
                }
                originals.push(wire);
            });
        }
        let form = form.expect("authored form marker");
        let language = language.expect("authored language marker");
        let mut full_wire = serde_json::to_value(&file).expect("file JSON");
        let word = full_wire["lines"]
            .as_array_mut()
            .expect("lines")
            .iter_mut()
            .filter_map(|line| line.pointer_mut("/main/content/content/0"))
            .find(|word| word.get("form_type").is_some())
            .expect("authored form word");
        word["lang"] = language.clone();
        assert!(
            talkbank_transform::validate_json_string(
                &serde_json::to_string(&full_wire).expect("file wire")
            )
            .is_err()
        );
        assert!(talkbank_parser_tests::test_error::json_import(&(full_wire).to_string()).is_err());
        assert!(!originals.is_empty());
        for original in originals {
            for form_presence in [
                WirePresence::Absent,
                WirePresence::Null,
                WirePresence::Present,
            ] {
                for language_presence in [
                    WirePresence::Absent,
                    WirePresence::Null,
                    WirePresence::Present,
                ] {
                    let mut wire = original.clone();
                    form_presence.put(&mut wire, "form_type", &form);
                    language_presence.put(&mut wire, "lang", &language);
                    let admitted = !(form_presence == WirePresence::Present
                        && language_presence == WirePresence::Present);
                    assert_eq!(validator.is_valid(&wire), admitted, "{wire}");
                    let readback = serde_json::from_value::<Word>(wire.clone());
                    assert_eq!(readback.is_ok(), admitted, "{wire}");
                    if let Ok(word) = readback {
                        assert_eq!(
                            word.form_type().is_some(),
                            form_presence == WirePresence::Present
                        );
                        assert_eq!(
                            word.language_marker().is_some(),
                            language_presence == WirePresence::Present
                        );
                    }
                }
            }
        }
    }
    let schema = serde_json::to_value(schemars::schema_for!(Word)).expect("word schema");
    let validator = jsonschema::validator_for(&schema).expect("word schema validator");
    check(
        &talkbank_parser::TreeSitterParser::new().expect("parser"),
        &validator,
    );
    check(&talkbank_parser_re2c::Re2cParser::new(), &validator);
}

/// Guards: Repeated suffix source retains its validation refusal through JSON
/// Kind: wire
/// Not a type: WordSuffix is a closed alternative between form and language markers. Native
///   completion is admitted before inspecting parsed words; serde and schema admission exercise raw
///   external combinations. The two E203 spec transcripts must retain exactly one InvalidFormType
///   finding before and after coordinate-free import.
/// State: none
/// Concurrency: none
#[test]
fn authored_repeated_suffix_recovery_stays_invalid_after_json() {
    let parser = talkbank_parser::TreeSitterParser::new().expect("parser");
    for source in [
        include_str!("../../../../spec/rules/E203/two-form-markers-on-one-word.cha"),
        include_str!("../../../../spec/rules/E203/a-form-marker-before-a-language-suffix.cha"),
    ] {
        let parse_errors = ErrorCollector::new();
        let file = ChatParser::parse_chat_file(&parser, source, 0, &parse_errors)
            .into_option()
            .expect("recovery model");
        let parsed = CompletedDiagnostics::admit(parse_errors.into_vec())
            .expect("repeated suffix producer completed");
        assert!(parsed.diagnostics().is_empty(), "{parsed:?}");
        assert_eq!(file.unvalidated_text().into_unvalidated_string(), source);
        let wire = serde_json::to_value(&file).expect("recovery JSON");
        let readback: talkbank_model::ChatFile =
            talkbank_parser_tests::test_error::json_import(&(wire).to_string())
                .expect("recovery readback");
        assert_eq!(
            readback.unvalidated_text().into_unvalidated_string(),
            source
        );
        let mut unlocated_recoveries = 0;
        for utterance in readback.utterances() {
            walk_words(&utterance.main.content.content, None, &mut |item| {
                if let WordItem::Word(word) = item
                    && matches!(word.form_type(), Some(FormType::Undeclared(_)))
                {
                    assert!(word.location.span().is_none());
                    unlocated_recoveries += 1;
                }
            });
        }
        assert_eq!(unlocated_recoveries, 1);
        for document in [file.into_editable().expect("clean fixture"), readback] {
            let errors = ErrorCollector::new();
            assert!(
                document
                    .validate_construction(
                        talkbank_model::RuleSelection::new(),
                        &errors,
                        TranscriptName::Anonymous
                    )
                    .is_err()
            );
            let completed = CompletedDiagnostics::admit(errors.into_vec())
                .expect("suffix validation completed");
            assert_eq!(
                completed
                    .diagnostics()
                    .iter()
                    .filter(|error| error.code == ErrorCode::InvalidFormType)
                    .count(),
                1
            );
        }
    }
}

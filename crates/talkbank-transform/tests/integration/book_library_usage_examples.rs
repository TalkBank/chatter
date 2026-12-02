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

//! Compile + run the code examples shown in
//! `book/src/chatter/integrating/library-usage.md`.
//!
//! The book includes the anchored source below in `rust,ignore` fences because
//! mdbook test can't disambiguate among the workspace's many compiled
//! `libtalkbank_transform-HASH.rlib` candidates in the shared
//! `target/debug/deps/` directory (it lacks Cargo's per-dep `--extern`
//! machinery). Cargo compiles and runs this single source owner with the
//! correct extern wiring; the book does not carry manually mirrored bodies.
//!
//! Keep the book's surrounding explanations consistent when changing these
//! examples. Each test is a library recipe, not an application entrypoint.

// ANCHOR: book_imports
use talkbank_model::model::TranscriptName;
use talkbank_model::{ChatParser, ErrorCollector, ParseRefusal, RuleSelection, SemanticEq};
use talkbank_model::{ErrorSink, ParseError, ParseValidateOptions, WriteChat};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_re2c::Re2cParser;
use talkbank_transform::JsonLayout;
use talkbank_transform::json::to_json;
use talkbank_transform::{
    PipelineError, ValidatedParseError, parse_and_validate, parse_and_validate_with_parser,
    parse_source_with_parser, parse_validated_with_parser,
};
// ANCHOR_END: book_imports

// ANCHOR: book_samples
const SAMPLE_MINIMAL: &str = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Target_Child\n@ID:\teng|test|CHI|||||Target_Child|||\n*CHI:\thello .\n@End\n";

const SAMPLE_WITH_MOR: &str = "\
@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Target_Child
@ID:\teng|test|CHI|||||Target_Child|||
*CHI:\thello world .
%mor:\tco|hello n|world .
@End
";
// ANCHOR_END: book_samples

/// Book example: "Parsing and Validating a CHAT File" (simplest entry).
// ANCHOR: book_parse
/// Guards: The basic published recipe admits exactly its supplied CHI utterance.
/// Kind: contract
/// Not a type: The book includes these exact compiled recipe anchors. Parsed/validated/source-bound
///   owners retain admission and computed evidence, so recipes borrow those results instead of
///   repeating validation. The interface-only ErrorSink recipe is a const compile-time contract
///   without a runtime test. The literal minimal transcript must produce one CHI turn through the
///   ordinary validation entry point.
/// State: none
/// Concurrency: none
#[test]
fn book_parsing_and_validating_simplest() -> Result<(), PipelineError> {
    let options = ParseValidateOptions::default().with_validation();
    let chat_file = parse_and_validate(SAMPLE_MINIMAL, options)?;
    let mut utterances = chat_file.utterances();
    let utterance = utterances.next().expect("minimal sample has speech");
    assert_eq!(utterance.main.speaker.as_str(), "CHI");
    assert!(utterances.next().is_none());
    Ok(())
}
// ANCHOR_END: book_parse

/// Book example: "Parsing and Validating a CHAT File" (batch with reused parser).
// ANCHOR: book_reuse_parser
/// Guards: The reused-parser recipe admits both supplied transcript forms through each supported
///   backend.
/// Kind: contract
/// Not a type: The book includes these exact compiled recipe anchors. Parsed/validated/source-bound
///   owners retain admission and computed evidence, so recipes borrow those results instead of
///   repeating validation. The interface-only ErrorSink recipe is a const compile-time contract
///   without a runtime test. The literal minimal and MOR-bearing transcripts must retain actual
///   utterances when one parser instance processes the batch.
/// State: none
/// Concurrency: none
#[test]
fn book_parsing_and_validating_with_parser() -> Result<(), Box<dyn std::error::Error>> {
    fn batch(parser: &impl ChatParser) -> Result<(), PipelineError> {
        let options = ParseValidateOptions::default().with_validation();
        for source in [SAMPLE_MINIMAL, SAMPLE_WITH_MOR] {
            let chat_file = parse_and_validate_with_parser(parser, source, options.clone())?;
            assert!(chat_file.utterances().next().is_some());
        }
        Ok(())
    }
    batch(&TreeSitterParser::new()?)?;
    batch(&Re2cParser::new())?;
    Ok(())
}
// ANCHOR_END: book_reuse_parser

/// Book example: "Working with the Model", top-level participants,
/// dependent-tier iteration, MorTier::items() accessor.
// ANCHOR: book_model
/// Guards: The model recipe exposes actual participant and morphology values.
/// Kind: contract
/// Not a type: The book includes these exact compiled recipe anchors. Parsed/validated/source-bound
///   owners retain admission and computed evidence, so recipes borrow those results instead of
///   repeating validation. The interface-only ErrorSink recipe is a const compile-time contract
///   without a runtime test. The MOR-bearing sample must produce participant metadata and exactly
///   co/hello and n/world lexical pairs.
/// State: none
/// Concurrency: none
#[test]
fn book_working_with_the_model() -> Result<(), PipelineError> {
    let chat_file = parse_and_validate(
        SAMPLE_WITH_MOR,
        ParseValidateOptions::default().with_validation(),
    )?;

    assert!(!chat_file.all_participants().is_empty());
    let morphology: Vec<_> = chat_file
        .utterances()
        .flat_map(|utterance| {
            utterance.mor_tier().into_iter().flat_map(|mor| {
                mor.items()
                    .iter()
                    .map(|item| (item.main.pos.to_string(), item.main.lemma.to_string()))
            })
        })
        .collect();
    assert_eq!(
        morphology,
        [("co".into(), "hello".into()), ("n".into(), "world".into())]
    );
    Ok(())
}
// ANCHOR_END: book_model

/// Book example: "Serializing to CHAT", `WriteChat::to_chat_string()`
/// convenience + the streaming `write_chat(&mut output)` form.
// ANCHOR: book_chat
/// Guards: The writer recipes emit consistent CHAT bytes from their retained model.
/// Kind: wire
/// Not a type: The book includes these exact compiled recipe anchors. Parsed/validated/source-bound
///   owners retain admission and computed evidence, so recipes borrow those results instead of
///   repeating validation. The interface-only ErrorSink recipe is a const compile-time contract
///   without a runtime test. The owned-string and borrowed-output writer entry points must emit
///   identical bytes containing the supplied CHI hello turn.
/// State: none
/// Concurrency: none
#[test]
fn book_serializing_to_chat() -> Result<(), Box<dyn std::error::Error>> {
    // Only a valid transcript is written: parse and validate first.
    let chat_file = talkbank_transform::parse_valid(
        SAMPLE_MINIMAL,
        talkbank_model::model::TranscriptName::Anonymous,
    )?;

    let chat_text = chat_file.to_chat_string();
    assert!(chat_text.starts_with("@UTF8"));

    let mut output = String::new();
    chat_file.write_chat(&mut output)?;
    assert_eq!(output, chat_text);
    assert!(output.contains("*CHI:\thello .\n"));
    Ok(())
}
// ANCHOR_END: book_chat

/// Book example: "Building a transcript from model nodes".
// ANCHOR: book_build_typed
/// Guards: The typed-construction recipe writes the nodes it was given and the comment where
///   the body placed it, with no CHAT text before the writer.
/// Kind: wire
/// Not a type: The book includes this exact compiled recipe. The description's types hold the
///   nodes and their order; only the writer's bytes show where the builder put the comment
///   line and that the nodes are written as the CHAT the recipe promises.
/// State: none
/// Concurrency: none
#[test]
fn book_building_from_model_nodes() -> Result<(), Box<dyn std::error::Error>> {
    use talkbank_model::model::{
        CommentContent, LanguageCode, NonEmptyVec, SpeakerCode, Terminator, UtteranceContent, Word,
    };
    use talkbank_model::validation::{MainTierSpeaker, SpeakerSpelling};
    use talkbank_model::{Location, word_text};
    use talkbank_transform::build_chat::{
        BodyItem, MainTierInput, ParticipantDesc, StatedCorpus, TranscriptDescription,
        TypedMainTier, UtteranceDesc, build_chat,
    };

    // Each node comes from the model's admitting constructors, the speaker
    // included.
    let chi = MainTierSpeaker::admit(SpeakerCode::new("CHI"))?;
    let word = |text| UtteranceContent::Word(Box::new(Word::new(Location::Unlocated, text)));
    let main = TypedMainTier::new(
        NonEmptyVec::new(
            word(word_text!("hello").into()),
            [word(word_text!("world").into())],
        ),
        Some(Terminator::Period {
            location: Location::Unlocated,
        }),
    );
    let desc = TranscriptDescription {
        langs: NonEmptyVec::new(LanguageCode::new("eng")?, []),
        participants: NonEmptyVec::new(
            ParticipantDesc::new(
                SpeakerSpelling::admit(SpeakerCode::new("CHI"))?,
                "Target_Child",
                StatedCorpus::new("corpus")?,
            ),
            [],
        ),
        media_name: None,
        media_type: None,
        pid: None,
        media_status: None,
        date: None,
        situation: None,
        options: None,
        transcriber: None,
        body: vec![
            BodyItem::Comment(CommentContent::try_from_text("converted from XML")?),
            BodyItem::Utterance(UtteranceDesc::new(chi, MainTierInput::Typed(main))),
        ],
    };

    // Build, admit by full validation, then write: the only text is the
    // writer's.
    let valid = build_chat(desc)?.validate_construction(
        RuleSelection::new(),
        &talkbank_model::NullErrorSink,
        TranscriptName::Anonymous,
    )?;
    let text = valid.to_chat_string();
    assert!(text.contains("@Comment:\tconverted from XML\n*CHI:\thello world .\n"));
    Ok(())
}
// ANCHOR_END: book_build_typed

/// Book example: "Serializing to JSON" from a validity proof.
// ANCHOR: book_json
/// Guards: The book's JSON recipe writes the valid transcript it was given, and only a valid one
/// Kind: wire
/// Not a type: The book includes these exact compiled recipe anchors. `to_json` takes the
///   ValidChatFile that source admission returns, so the recipe cannot serialize an unvalidated
///   model; that `ValidChatFile::from_json` reads the sample back, validated, to a semantically
///   equal model is a fact of serde's bytes.
/// State: none
/// Concurrency: none
#[test]
fn book_serializing_to_json() -> Result<(), Box<dyn std::error::Error>> {
    let parser = TreeSitterParser::new()?;
    let valid = parse_source_with_parser(&parser, SAMPLE_MINIMAL)
        .admit(TranscriptName::Anonymous, &talkbank_model::NullErrorSink)?
        .into_valid_file();
    let json = to_json(&valid, JsonLayout::Pretty)?;
    let imported =
        talkbank_model::validation::ValidChatFile::from_json(&json, TranscriptName::Anonymous)?;
    assert!(imported.document().semantic_eq(valid.document()));
    Ok(())
}
// ANCHOR_END: book_json

// ANCHOR: book_sink
// This interface-only recipe is a compile-time contract. It needs no runtime test.
const _: () = {
    struct MyErrorHandler;
    impl ErrorSink for MyErrorHandler {
        fn report(&self, _error: ParseError) {}
    }
    let _: &dyn ErrorSink = &MyErrorHandler;
};
// ANCHOR_END: book_sink

/// Both backends produce the same retained admission capability.
// ANCHOR: book_peer_admission
/// Guards: The checked recipe retains exactly its admitted speech and empty finding batch.
/// Kind: contract
/// Not a type: The book includes these exact compiled recipe anchors. Parsed/validated/source-bound
///   owners retain admission and computed evidence, so recipes borrow those results instead of
///   repeating validation. The interface-only ErrorSink recipe is a const compile-time contract
///   without a runtime test. Both supported backends must admit the literal minimal transcript
///   under full alignment policy with exactly one utterance and no emitted finding.
/// State: none
/// Concurrency: none
#[test]
fn book_checked_admission_with_either_backend() -> Result<(), Box<dyn std::error::Error>> {
    fn check(parser: &impl ChatParser) -> Result<(), ValidatedParseError> {
        let errors = ErrorCollector::new();
        let admitted = parse_validated_with_parser(
            parser,
            SAMPLE_MINIMAL,
            RuleSelection::new(),
            TranscriptName::Anonymous,
            &errors,
        )?;
        assert_eq!(admitted.document().utterances().count(), 1);
        // Keep this capability while validity is required. Editing requires
        // consuming it with into_unchecked() and validating again.
        assert!(errors.into_vec().is_empty());
        Ok(())
    }
    check(&TreeSitterParser::new()?)?;
    check(&Re2cParser::new())?;
    Ok(())
}
// ANCHOR_END: book_peer_admission

/// Source admission preserves bytes; malformed source stays explicit refusal.
// ANCHOR: book_source_admission
/// Guards: The source recipe preserves admitted bytes and retains the full rejected finding batch.
/// Kind: contract
/// Not a type: The book includes these exact compiled recipe anchors. Parsed/validated/source-bound
///   owners retain admission and computed evidence, so recipes borrow those results instead of
///   repeating validation. The interface-only ErrorSink recipe is a const compile-time contract
///   without a runtime test. Both supported backends must retain the literal source on success and
///   reject its missing-star derivative with the same emitted/owned parse diagnostics.
/// State: none
/// Concurrency: none
#[test]
fn book_source_admission_and_refusal() -> Result<(), Box<dyn std::error::Error>> {
    fn check(parser: &impl ChatParser) -> Result<(), ValidatedParseError> {
        let diagnostics = ErrorCollector::new();
        let admitted = parse_source_with_parser(parser, SAMPLE_MINIMAL)
            .admit(TranscriptName::Anonymous, &diagnostics)?;
        assert_eq!(admitted.source(), SAMPLE_MINIMAL);

        let malformed = SAMPLE_MINIMAL.replace("*CHI:", "CHI:");
        let rejected_diagnostics = ErrorCollector::new();
        let outcome = parse_source_with_parser(parser, &malformed)
            .admit(TranscriptName::Anonymous, &rejected_diagnostics);
        match outcome {
            Err(ValidatedParseError::Refused(ParseRefusal::ParseErrors(product))) => {
                assert!(product.has_error_diagnostics());
                assert_eq!(product.diagnostics(), rejected_diagnostics.into_vec());
            }
            Err(other) => return Err(other),
            Ok(_) => panic!("malformed source must not gain admission"),
        }
        Ok(())
    }
    check(&TreeSitterParser::new()?)?;
    check(&Re2cParser::new())?;
    Ok(())
}
// ANCHOR_END: book_source_admission

/// Book example: "Extracting `%mor` words in runs".
// ANCHOR: book_mor_runs
/// Guards: The extraction recipe retains positional run boundaries and replacement policy.
/// Kind: policy
/// Not a type: The book includes these exact compiled recipe anchors. Parsed/validated/source-bound
///   owners retain admission and computed evidence, so recipes borrow those results instead of
///   repeating validation. The interface-only ErrorSink recipe is a const compile-time contract
///   without a runtime test. The supplied emphasis replacement pause and plain-word source must
///   produce its four exact MOR runs and the same flattened MOR word sequence.
/// State: none
/// Concurrency: none
#[test]
fn book_extracting_mor_words_in_runs() -> Result<(), PipelineError> {
    use talkbank_model::alignment::helpers::PositionalDomain;
    use talkbank_transform::extract::{extract_mor_runs, extract_words};

    let source = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Target_Child\n@ID:\teng|test|CHI|||||Target_Child|||\n*CHI:\tI want <the big> [!] cookie [: cookies] (.) now please .\n@End\n";
    let chat_file = parse_and_validate(source, ParseValidateOptions::default().with_validation())?;

    let utterances = extract_mor_runs(&chat_file);
    let runs = utterances[0].runs();
    let texts: Vec<Vec<&str>> = runs
        .runs()
        .iter()
        .map(|run| run.words().iter().map(|word| word.text.as_str()).collect())
        .collect();
    // `I want` runs together; the annotated group is its own scope; each
    // replacement word stands alone; the pause ends a run.
    assert_eq!(
        texts,
        [
            vec!["I", "want"],
            vec!["the", "big"],
            vec!["cookies"],
            vec!["now", "please"]
        ]
    );

    // Flattened, the runs are exactly the flat `%mor` extraction.
    let flat = extract_words(&chat_file, PositionalDomain::Mor);
    assert!(runs.words().eq(flat[0].words.iter()));
    Ok(())
}
// ANCHOR_END: book_mor_runs

//! Sanitizer wire contracts over the canonical reference population.
#![allow(clippy::expect_used)]

use talkbank_model::model::{Header, SemanticEq};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::{chat_corpus::ChatCorpus, test_error::strict_parse};
use talkbank_transform::redact::{SanitizationPolicy, sanitize};

#[derive(Debug, PartialEq, Eq)]
enum SinkError {
    Closed,
}

struct ClosedSink;

impl talkbank_model::ChatWriter for ClosedSink {
    type Error = SinkError;

    fn write_str(&mut self, _: &str) -> Result<(), Self::Error> {
        Err(SinkError::Closed)
    }
}

/// A parse with no diagnostic at all, admitted and validated as the
/// sanitizer's input (it takes only a valid transcript).
fn admit_clean(parser: &impl talkbank_model::ChatParser, source: &str) -> ValidInput {
    let product = talkbank_model::ParseProduct::parse(parser, source);
    assert!(
        product.diagnostics().is_empty(),
        "{:?}",
        product.diagnostics()
    );
    valid(talkbank_model::ErrorFreeChatFile::admit(product).unwrap())
}

type ValidInput = talkbank_model::ErrorFreeChatFile<talkbank_model::validation::ValidChatFile>;

/// Validate an admitted fixture: the sanitizer's input.
fn valid(file: talkbank_model::ErrorFreeChatFile) -> ValidInput {
    file.align()
        .validated(
            talkbank_model::RuleSelection::new(),
            &talkbank_model::NullErrorSink,
            talkbank_model::model::TranscriptName::Anonymous,
        )
        .unwrap_or_else(|failure| panic!("fixture is not valid: {:?}", failure.diagnostics()))
}

fn lexical_runs(parser: &impl talkbank_model::ChatParser) {
    let source =
        include_str!("../../../../corpus/reference/word-features/registry-lexical-boundaries.cha");
    let original = admit_clean(parser, source);
    let policy = SanitizationPolicy::strict();
    let sanitized = sanitize(original, &policy, &talkbank_model::NullErrorSink).unwrap();
    let output = talkbank_model::ChatString::render(|sink| sanitized.write_chat(sink));
    let mut formatted = String::new();
    sanitized.write_chat(&mut formatted).unwrap();
    assert_eq!(formatted, output);
    assert_eq!(
        sanitized.write_chat(&mut ClosedSink),
        Err(SinkError::Closed)
    );
    assert!(
        output.contains("*CHI:\tworda wordb^wordb .\n"),
        "one placeholder per word, repeated in each of its segments: {output}"
    );
    let parsed = admit_clean(parser, &output);
    assert_eq!(
        sanitize(parsed, &policy, &talkbank_model::NullErrorSink)
            .unwrap()
            .to_chat_string(),
        output
    );
}

// Test concurrency talkbank-parser-tests-sanitize-corpus-isolation: each native parser and
// sanitizer result is locally owned. The shared reference inventory is immutable and each
// idempotence pass consumes its own reparsed model.

// Test state talkbank-parser-tests-sanitize-corpus-state: immutable canonical source bytes, local
// admitted models, String writers and a stateless refusing ChatWriter double. No output files,
// service calls or shared mutable inputs.

/// Guards: Registry lexical segments sanitize to one placeholder per word through both backends
/// Kind: wire
/// Not a type: ErrorFreeChatFile is the consuming sanitizer input capability. SanitizedChatFile
///   carries its completed immutable transformation and writing interface. Source sanitation admits
///   parser provenance and source fidelity before intentional redaction. CompletedDiagnostics now
///   admits both accepted and rejected source observations before interpreting severity. The actual
///   registry boundary source must give each word one placeholder, repeated in every text segment
///   of a word split by a pause (worda wordb^wordb), agree through String
///   ChatString and the direct writer interface, propagate ClosedSink refusal and retain the
///   reparsed fixed point.
/// State: [talkbank-parser-tests-sanitize-corpus-state]
/// Concurrency: [talkbank-parser-tests-sanitize-corpus-isolation]
#[test]
fn registry_lexical_runs_sanitize_once_in_both_backends() {
    lexical_runs(&TreeSitterParser::new().unwrap());
    lexical_runs(&talkbank_parser_re2c::Re2cParser::new());
}

/// Guards: Canonical sanitation preserves declared policy and reparsed fixed point
/// Kind: contract
/// Not a type: ErrorFreeChatFile is the consuming sanitizer input capability. SanitizedChatFile
///   carries its completed immutable transformation and writing interface. Source sanitation admits
///   parser provenance and source fidelity before intentional redaction. CompletedDiagnostics now
///   admits both accepted and rejected source observations before interpreting severity. All 167
///   actual reference inputs must preserve nine redacted header roles, retained identity fields,
///   utterance order/timing and grammatical relations while emitted CHAT reparses and sanitizes to
///   the same bytes. One repeated same-input sanitization and two model clones per source are
///   removed. Changed-input idempotence remains observed.
/// State: [talkbank-parser-tests-sanitize-corpus-state]
/// Concurrency: [talkbank-parser-tests-sanitize-corpus-isolation]
#[test]
fn reference_sanitization_is_parseable_deterministic_and_idempotent() {
    let parser = TreeSitterParser::new().expect("parser");
    let policy = SanitizationPolicy::strict();
    let corpus = ChatCorpus::reference().expect("reference corpus");
    eprintln!(
        "sanitization source population: {}",
        corpus.fixtures().len()
    );
    let mut failures = Vec::new();
    let mut redacted_headers = std::collections::BTreeSet::new();
    for fixture in corpus.fixtures() {
        let original =
            strict_parse(parser.parse_chat_file(fixture.source())).expect("reference parses");
        let output = sanitize(
            valid(original.clone()),
            &policy,
            &talkbank_model::NullErrorSink,
        )
        .expect("sanitize reference")
        .to_chat_string();
        let parsed = match strict_parse(parser.parse_chat_file(&output)) {
            Ok(parsed) => parsed,
            Err(error) => {
                failures.push(format!(
                    "{}: sanitized output does not parse: {error:?}",
                    fixture.path().display()
                ));
                continue;
            }
        };
        assert_eq!(
            original.headers_with_locations().count(),
            parsed.headers_with_locations().count()
        );
        for ((before, _), (after, _)) in original
            .headers_with_locations()
            .zip(parsed.headers_with_locations())
        {
            assert_eq!(before.name(), after.name(), "header kind must survive");
            // Each redacted header with the placeholder it must hold. A free
            // description takes no bracket (E556), so its placeholder is a
            // plain word; @Warning and @Birthplace keep `[redacted]`.
            const DESCRIPTION: &str = "redacted";
            const NOTE: &str = "[redacted]";
            let redacted = if let Header::Situation { text } = after {
                Some((text.as_str(), DESCRIPTION))
            } else if let Header::TapeLocation { location } = after {
                Some((location.as_str(), DESCRIPTION))
            } else if let Header::Location { location } = after {
                Some((location.as_str(), DESCRIPTION))
            } else if let Header::RoomLayout { layout } = after {
                Some((layout.as_str(), DESCRIPTION))
            } else if let Header::Birthplace { place, .. } = after {
                Some((place.as_str(), NOTE))
            } else if let Header::Transcriber { transcriber } = after {
                Some((transcriber.as_str(), DESCRIPTION))
            } else if let Header::Warning { text } = after {
                Some((text.as_str(), NOTE))
            } else if let Header::Activities { activities } = after {
                Some((activities.as_str(), DESCRIPTION))
            } else if let Header::Bck { bck } = after {
                Some((bck.as_str(), DESCRIPTION))
            } else {
                None
            };
            if let Some((text, expected)) = redacted {
                assert_eq!(
                    text,
                    expected,
                    "free-text header {}: {}",
                    after.name(),
                    fixture.path().display()
                );
                redacted_headers.insert(after.name().to_owned());
                if let (
                    Header::Birthplace {
                        participant: before,
                        ..
                    },
                    Header::Birthplace {
                        participant: after, ..
                    },
                ) = (before, after)
                {
                    assert_eq!(
                        before, after,
                        "redacting birthplace must not rename its speaker"
                    );
                }
            } else if !matches!(
                before,
                Header::Participants { .. } | Header::ID(_) | Header::Comment { .. }
            ) {
                assert!(
                    before.semantic_eq(after),
                    "preserved header {}: {}",
                    before.name(),
                    fixture.path().display()
                );
            }
        }
        assert_eq!(parsed.utterances().count(), original.utterances().count());
        for (before, after) in original.utterances().zip(parsed.utterances()) {
            assert_eq!(before.main.speaker, after.main.speaker);
            assert!(
                before
                    .main
                    .content
                    .bullet
                    .semantic_eq(&after.main.content.bullet),
                "main timing: {}",
                fixture.path().display()
            );
            assert!(
                match (before.gra_tier(), after.gra_tier()) {
                    (Some(before), Some(after)) => before.semantic_eq(after),
                    (None, None) => true,
                    _ => false,
                },
                "grammatical relations: {}",
                fixture.path().display()
            );
        }
        let again = sanitize(valid(parsed), &policy, &talkbank_model::NullErrorSink)
            .expect("sanitize parsed output")
            .to_chat_string();
        if output != again {
            failures.push(format!(
                "{}: sanitization is not idempotent\nfirst pass:\n{output}\nsecond pass:\n{again}",
                fixture.path().display()
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "canonical sanitizer failures:\n{}",
        failures.join("\n")
    );
    assert_eq!(
        redacted_headers.len(),
        9,
        "every promised free-text header needs a reference witness: {redacted_headers:?}"
    );
}

/// Guards: Source sanitation refuses parse errors before applying intentional redaction
/// Kind: boundary
/// Not a type: ErrorFreeChatFile is the consuming sanitizer input capability. SanitizedChatFile
///   carries its completed immutable transformation and writing interface. Source sanitation admits
///   parser provenance and source fidelity before intentional redaction. CompletedDiagnostics now
///   admits both accepted and rejected source observations before interpreting severity. Three
///   authored rejected-MOR edits across LF CRLF and CR must retain forwarded ordinary parse errors
///   and refuse output. Three transports of the actual healthy source must produce nonempty
///   sanitized CHAT. SourceSanitizationError distinguishes parser refusal from the source-fidelity
///   stage.
/// State: [talkbank-parser-tests-sanitize-corpus-state]
/// Concurrency: [talkbank-parser-tests-sanitize-corpus-isolation]
#[test]
fn source_sanitization_checks_loss_before_intentional_redaction() {
    use talkbank_model::ErrorCollector;
    use talkbank_transform::{parse_source_with_parser, redact::SourceSanitizationError};
    let parser = TreeSitterParser::new().unwrap();
    let policy = SanitizationPolicy::strict();
    let authored = include_str!("../../../../spec/rules/E601/malformed-mor.cha");
    // Each input keeps the spec's rejected `%mor` line, so its parse has an
    // error, and sanitization refuses it at admission, before the loss check:
    // a source with parse errors must be fixed first. An error-free parse
    // drops no line, so no CHAT input reaches the loss check itself; it is
    // exercised directly through `Rewrite::of` in talkbank-transform's
    // pipeline tests.
    for original in [
        authored.replace("%mor:\t|||", "%mor:\t|||\n%mor:\t|||"),
        authored.replace("*CHI:\thello .\n", ""),
        authored.replace("%mor:", "@Comment:\tintervening\n%mor:"),
    ] {
        for ending in ["\n", "\r\n", "\r"] {
            let source = original.replace('\n', ending);
            let errors = ErrorCollector::new();
            assert!(matches!(
                parse_source_with_parser(&parser, &source).sanitize(
                    talkbank_model::model::TranscriptName::Anonymous,
                    &policy,
                    &errors,
                ),
                Err(SourceSanitizationError::ParseErrors)
            ));
            // Every parse diagnostic is forwarded, so the caller sees why.
            let findings = talkbank_model::CompletedDiagnostics::admit(errors.into_vec())
                .expect("rejected sanitization completed");
            assert!(
                findings
                    .diagnostics()
                    .iter()
                    .any(|finding| finding.is_error())
            );
        }
    }
    // A reference source can legitimately change whitespace and lexical text.
    let source = include_str!("../../../../corpus/reference/core/basic-conversation.cha");
    for ending in ["\n", "\r\n", "\r"] {
        let source = source.replace('\n', ending);
        let errors = ErrorCollector::new();
        let result = parse_source_with_parser(&parser, &source)
            .sanitize(
                talkbank_model::model::TranscriptName::Anonymous,
                &policy,
                &errors,
            )
            .unwrap_or_else(|error| panic!("reference refused: {error}"));
        let findings = talkbank_model::CompletedDiagnostics::admit(errors.into_vec())
            .expect("source sanitization completed");
        assert!(
            !findings
                .diagnostics()
                .iter()
                .any(|finding| finding.is_error())
        );
        assert!(!result.to_chat_string().is_empty());
    }
}

//! User-facing diagnostic rendering over canonical spec inputs.

#![allow(clippy::unwrap_used)] // Fixture assertions may fail loudly; production remains panic-free.

use talkbank_model::ReadChatFile as _;
use talkbank_model::model::TranscriptName;
use talkbank_model::{CompletedDiagnostics, ErrorCollector, ErrorSink, RuleSelection, SourceIndex};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::chat_corpus::ChatCorpus;
use talkbank_parser_tests::repo_paths::workspace_root;

#[path = "presentation_corpus.rs"]
mod presentation_contracts;

#[path = "duration_admission_corpus.rs"]
mod duration_admission_contracts;

#[path = "mor_preview_corpus.rs"]
mod mor_preview_contracts;

/// Completion evidence remains immutable while semantic assertions inspect it.
#[derive(Debug)]
struct CompletedFindings(CompletedDiagnostics);

impl CompletedFindings {
    fn observe(errors: ErrorCollector) -> Self {
        Self(CompletedDiagnostics::admit(errors.into_vec()).expect("native producer completed"))
    }
}

impl std::ops::Deref for CompletedFindings {
    type Target = [talkbank_model::ParseError];
    fn deref(&self) -> &Self::Target {
        self.0.diagnostics()
    }
}

impl<'a> IntoIterator for &'a CompletedFindings {
    type Item = &'a talkbank_model::ParseError;
    type IntoIter = std::slice::Iter<'a, talkbank_model::ParseError>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl IntoIterator for CompletedFindings {
    type Item = talkbank_model::ParseError;
    type IntoIter = std::vec::IntoIter<talkbank_model::ParseError>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.into_diagnostics().into_iter()
    }
}

// Test state diagnostic-corpus-sources: reads committed source bytes from the checkout, read-
// only: spec-generated fixtures, the reference corpus, include_str! controls or canonical
// source files. Parsers, models, edits, imports and diagnostic collectors are owned by the
// test in memory; nothing is written and no process, cache or network is used.

// Test concurrency diagnostic-corpus-isolation: the sources are immutable and every test owns
// its parser, models and collectors; the file has no mutable static, environment change or
// timing assumption.

/// Guards: An unfinished document retains a complete final tier or one located rejection for it.
/// Kind: transcript
/// Not a type: The flattened tier retains admitted grammar slots and the rejected physical line
///   has an exact span. Actual LF, CRLF and CR bytes determine which shape Tree-sitter exposes.
///   Both peers must retain the café precode, postcode and timing together, or preserve the
///   preceding turn and report the malformed terminal line once. Header validation reports the
///   missing End independently, at actual EOF in both recovery outcomes.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [diagnostic-corpus-isolation]
#[test]
fn unfinished_documents_keep_a_complete_terminal_tier_or_one_rejection() {
    use talkbank_model::validation::{AlignmentValidation, ReportCoverage};
    use talkbank_model::{ChatParser, ErrorCode, SourceParseAttempt, WriteChat};

    const COMPLETE: &str = include_str!("../../../../spec/rules/E502/authored-terminal-tail.cha");
    const REJECTED: &str = include_str!("../../../../spec/rules/E321/unparsable-last-line.cha");

    fn check(parser: &impl ChatParser) {
        for ending in ["\n", "\r\n", "\r"] {
            for (fixture, expected_turn, rejected_line) in [
                (
                    COMPLETE,
                    "*CHI:\t[- eng] café . [+ bch] \u{15}0_100\u{15}",
                    None,
                ),
                (
                    REJECTED,
                    "*MOT:\tkeep this turn .",
                    Some("*CHI:\tcafé &*MOT: ."),
                ),
            ] {
                let mut source = fixture.replace('\n', ending);
                if rejected_line.is_none() {
                    source.push_str("  ");
                }
                let (outcome, diagnostics) =
                    SourceParseAttempt::parse(parser, &source).into_report();
                let mut file = outcome.into_option().expect("partial document");
                let sink = ErrorCollector::new();
                sink.report_all(diagnostics);
                {
                    let mut turns = file.document().utterances();
                    let turn = turns.next().expect("retained utterance").to_chat_string();
                    assert_eq!(turn.trim_end(), expected_turn);
                    assert!(turns.next().is_none());
                }
                file.report(
                    ReportCoverage::new(RuleSelection::new(), AlignmentValidation::Structure),
                    &sink,
                    TranscriptName::Anonymous,
                );
                let findings = CompletedFindings::observe(sink);
                let end = talkbank_model::Span::new(source.len(), source.len());
                let missing_end = match (rejected_line, &*findings) {
                    (Some(expected_line), [utterance, missing_end]) => {
                        assert_eq!(utterance.code, ErrorCode::UnparsableUtterance);
                        let span = utterance.location.span().expect("located terminal line");
                        assert_eq!(source.get(span.to_range()), Some(expected_line));
                        missing_end
                    }
                    (None, [missing_end]) => missing_end,
                    _ => panic!("unexpected terminal or End findings: {findings:?}"),
                };
                assert_eq!(missing_end.code, ErrorCode::MissingEndHeader);
                assert_eq!(missing_end.location.span(), Some(end));
            }
        }
    }

    check(&TreeSitterParser::new().expect("pinned grammar"));
    check(&talkbank_parser_re2c::Re2cParser::new());
}

/// Imported age values preserve unsupported text without claiming source provenance.
/// Guards: Both native backends preserve admitted age components unsupported text and string JSON
/// Kind: wire
/// Not a type: Private model states retain source-admitted components and genuine recovery/absence.
///   Parsed source locations and imported unknown provenance have distinct authority; complete
///   validation artifacts do not manufacture missing source evidence. The E517 bytes independently
///   distinguish absent month/day from zero, preserve unsupported spellings, and refuse
///   null/numeric/container JSON at the string boundary.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [diagnostic-corpus-isolation]
#[test]
fn age_spec_values_preserve_the_string_wire_contract() {
    use talkbank_model::model::{AgeValue, Header, WriteChat};
    let parser = TreeSitterParser::new().expect("parser");
    let corpus = ChatCorpus::specification().expect("canonical error corpus");
    fn check(parser: &impl talkbank_model::ChatParser, corpus: &ChatCorpus) {
        let mut supported = 0;
        let mut unsupported = 0;
        let mut projected_controls = std::collections::BTreeSet::new();
        // E517's examples: the files of its rule directory.
        for fixture in corpus.fixtures().iter().filter(|fixture| {
            fixture
                .path()
                .parent()
                .is_some_and(|dir| dir.ends_with("spec/rules/E517"))
        }) {
            let errors = ErrorCollector::new();
            let file = parser
                .parse_chat_file(fixture.source(), 0, &errors)
                .into_option()
                .expect("age specimen syntax");
            assert!(
                CompletedFindings::observe(errors).is_empty(),
                "age syntax must survive for validation"
            );
            for header in file.headers() {
                let Header::ID(id) = header else {
                    continue;
                };
                let Some(age) = &id.age else {
                    continue;
                };
                match age.components() {
                    Some(_) => supported += 1,
                    None => unsupported += 1,
                }
                // These authored E517 controls distinguish absent components
                // from numeric zero; no projection is inferred from a raw parse.
                let expected = match age.as_str() {
                    "2;06.05" => Some((2, Some(6), Some(5))),
                    "2;06." => Some((2, Some(6), None)),
                    "2;" => Some((2, None, None)),
                    _ => None,
                };
                if let Some(expected) = expected {
                    let components = age.components().expect("authored numeric control");
                    assert_eq!(
                        (
                            components.years(),
                            components.months().map(|months| months.get()),
                            components.days().map(|days| days.get()),
                        ),
                        expected
                    );
                    projected_controls.insert(age.as_str().to_owned());
                }
                assert_eq!(AgeValue::from(age.as_str()), *age);
                assert_eq!(AgeValue::from(age.as_str().to_owned()), *age);
                assert_eq!(age.to_string(), age.as_str());
                assert_eq!(age.to_chat_string(), age.as_str());
                let wire = serde_json::to_string(age).expect("age JSON");
                assert_eq!(
                    wire,
                    serde_json::to_string(age.as_str()).expect("string JSON")
                );
                assert_eq!(
                    serde_json::from_str::<AgeValue>(&wire).expect("age admission"),
                    *age
                );
            }
        }
        assert_eq!(
            projected_controls.len(),
            3,
            "all numeric controls must be present"
        );
        assert!(
            supported > 0 && unsupported > 0,
            "both preserved states need canonical witnesses: {supported}/{unsupported}"
        );
    }
    check(&parser, &corpus);
    check(&talkbank_parser_re2c::Re2cParser::new(), &corpus);
    for wire in ["null", "0", "[]", "{}"] {
        assert!(serde_json::from_str::<AgeValue>(wire).is_err(), "{wire}");
    }
}

/// RC3 grammar admission reports the first malformed word before semantics.
/// Guards: syllable grammar refusal takes priority while the authored pause control remains accepted.
/// Kind: wire
/// Not a type: A typed grammar rejection does not prove that the parser selects it for these malformed syllable bytes or preserves acceptance of the separate authored pause control.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [diagnostic-corpus-isolation]
#[test]
fn syllable_spec_grammar_priority_preserves_the_pause_control() {
    let parser = TreeSitterParser::new().expect("parser");
    for (fixture, expected_count) in [
        ("rules/E735/complete-units-control.cha", 0),
        ("rules/E735/separators-and-code-missing.cha", 1),
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(fixture);
        let file = talkbank_parser_tests::test_error::strict_parse(parser.parse_chat_file(&source))
            .expect("tier body parses without recovery");
        let file = file.align().observe_validation(
            talkbank_model::RuleSelection::new(),
            &talkbank_model::NullErrorSink,
            TranscriptName::Anonymous,
        );
        let errors = file.validation_diagnostics();
        assert_eq!(errors.len(), expected_count, "{fixture}: {errors:?}");
        for (index, error) in errors.iter().enumerate() {
            assert_eq!(error.code, talkbank_model::ErrorCode::SylUnitMalformed);
            assert!(
                error.message.contains(&format!("word {}", index + 1)),
                "the first grammar failure retains its position: {error:?}"
            );
        }
    }
}

/// Imported raw spelling remains subject to suffix validation after decoding.
/// Guards: Word import derives spelling from structure and validates actual illegal lexical bytes
/// Kind: wire
/// Not a type: Private model states retain source-admitted components and genuine recovery/absence.
///   Parsed source locations and imported unknown provenance have distinct authority; complete
///   validation artifacts do not manufacture missing source evidence. Extraneous raw/cleaned
///   display fields must never override structured content, while malformed lexical content must
///   still emit IllegalCharactersInWord after decoding.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [diagnostic-corpus-isolation]
#[test]
fn reference_word_wire_spelling_does_not_bypass_form_marker_validation() {
    use talkbank_model::ErrorCode;
    use talkbank_model::alignment::helpers::{WordItem, walk_words};
    use talkbank_model::model::Word;
    use talkbank_model::validation::{Validate, ValidationContext};
    let parser = TreeSitterParser::new().expect("parser");
    for (fixture, token) in [
        ("corpus/reference/core/basic-conversation.cha", "cookies"),
        (
            "spec/rules/E203/moving-the-form-marker-to-the-word-suffix-is-legal.cha",
            "c(a)t@b",
        ),
    ] {
        let source =
            std::fs::read_to_string(workspace_root().join(fixture)).expect("canonical source");
        let file = talkbank_parser_tests::test_error::strict_parse(parser.parse_chat_file(&source))
            .expect("reference parses");
        let mut seed = None;
        for utterance in file.utterances() {
            walk_words(&utterance.main.content.content, None, &mut |item| {
                if let WordItem::Word(word) = item
                    && word.raw_text() == token
                {
                    seed = Some(serde_json::to_value(word).expect("reference wire"));
                }
            });
        }
        let seed = seed.expect("reference lexical control");
        // Display fields supplied by importers have no authority over structure.
        for spelling in [
            "cookies@",
            "cookies@@",
            "cookies)(",
            "c(a)t@bx",
            "c(a)t@b$n",
        ] {
            let mut wire = seed.clone();
            wire["raw_text"] = spelling.into();
            wire["cleaned_text"] = "stale".into();
            let word: Word = serde_json::from_value(wire)
                .expect("extraneous display fields do not override structure");
            assert!(word.location.span().is_none());
            assert_eq!(word.raw_text(), token);
            assert_eq!(serde_json::to_value(&word).expect("derived wire"), seed);
        }
        let mut without_display = seed.clone();
        without_display
            .as_object_mut()
            .expect("word object")
            .remove("raw_text");
        let word: Word = serde_json::from_value(without_display).expect("structure alone suffices");
        assert_eq!(word.raw_text(), token);
        if token == "cookies" {
            // Word text admits only the parsers' word-segment class, so `@`,
            // `(`, `)` and a bullet are refused on import; a character inside
            // the class that validation still flags (DEL) imports and is
            // reported.
            for spelling in [
                "cookies@",
                "cookies@@",
                "co(ok)ies",
                "cookies)(",
                "co\u{15}okies",
            ] {
                let mut wire = seed.clone();
                wire["content"][0]["content"] = spelling.into();
                assert!(
                    serde_json::from_value::<Word>(wire).is_err(),
                    "{spelling:?}"
                );
            }
            for spelling in ["cookies", "co\u{7F}okies"] {
                let mut wire = seed.clone();
                wire["content"][0]["content"] = spelling.into();
                let word: Word =
                    serde_json::from_value(wire).expect("unvalidated structured import");
                assert_eq!(word.raw_text(), spelling);
                let errors = ErrorCollector::new();
                word.validate(&ValidationContext::default(), &errors);
                assert_eq!(
                    CompletedFindings::observe(errors)
                        .iter()
                        .any(|error| error.code == ErrorCode::IllegalCharactersInWord),
                    spelling != "cookies",
                    "{spelling:?}",
                );
            }
        }
    }
}

/// Retrace model import preserves the violation but cannot restore source labels.
/// Guards: imported retrace diagnostics retain honest source-label availability.
/// Kind: wire
/// Not a type: JSON import cannot recover original source text, and the diagnostic adapter must preserve that absence while retaining the supplied retrace structure.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [diagnostic-corpus-isolation]
#[test]
fn retrace_specs_import_without_fabricating_source_labels() {
    use talkbank_model::ErrorCode;
    use talkbank_model::model::ChatFile;
    let parser = TreeSitterParser::new().expect("parser");
    // Paths relative to the workspace root.
    for (fixture, code) in [
        (
            "spec/rules/E370/a-repetition-followed-only-by-the-terminator.cha",
            ErrorCode::StructuralOrderError,
        ),
        (
            "spec/rules/E370/a-correction-followed-only-by-the-terminator.cha",
            ErrorCode::StructuralOrderError,
        ),
        (
            "spec/rules/E377/a-second-marker-right-after-the-first.cha",
            ErrorCode::RetraceWithNoMaterial,
        ),
        (
            "spec/rules/E378/a-retraced-laugh.cha",
            ErrorCode::RetraceWithoutWords,
        ),
    ] {
        let source = std::fs::read_to_string(workspace_root().join(fixture))
            .expect("canonical retrace spec");
        let located =
            talkbank_parser_tests::test_error::strict_parse(parser.parse_chat_file(&source))
                .expect("retrace specimen has clean syntax");
        let imported: ChatFile = talkbank_parser_tests::test_error::json_import(
            &(serde_json::to_value(located.document()).expect("encode spec model")).to_string(),
        )
        .expect("decode spec model");
        fn select(
            errors: &[talkbank_model::ParseError],
            code: ErrorCode,
        ) -> Vec<&talkbank_model::ParseError> {
            errors.iter().filter(|error| error.code == code).collect()
        }
        let located = located.align().observe_validation(
            talkbank_model::RuleSelection::new(),
            &talkbank_model::NullErrorSink,
            TranscriptName::Anonymous,
        );
        let before = select(located.validation_diagnostics(), code);
        let imported = imported
            .validate_construction(
                talkbank_model::RuleSelection::new(),
                &talkbank_model::NullErrorSink,
                TranscriptName::Anonymous,
            )
            .expect_err("imported model retains unknown provenance and its findings");
        let after = select(imported.diagnostics(), code);
        assert!(located.validation_result().is_err());
        assert!(!before.is_empty(), "{fixture}: declared violation");
        assert_eq!(before.len(), after.len());
        for (located, imported) in before.iter().zip(&after) {
            assert!(matches!(
                located.location,
                talkbank_model::DiagnosticLocation::Known { .. }
            ));
            assert!(!located.labels.is_empty());
            assert!(imported.location == talkbank_model::DiagnosticLocation::Unlocated);
            assert!(imported.labels.is_empty(), "no byte-zero source label");
            assert_eq!(located.message, imported.message);
            assert_eq!(located.suggestion, imported.suggestion);
            assert!(located.context.is_none() && imported.context.is_none());
        }
    }
}

/// Optional recovery metadata survives import without inventing parser evidence.
/// Guards: Imported unknown headers retain actual reason advice and documented default suggestions
/// Kind: wire
/// Not a type: Private model states retain source-admitted components and genuine recovery/absence.
///   Parsed source locations and imported unknown provenance have distinct authority; complete
///   validation artifacts do not manufacture missing source evidence. The four raw reason/advice
///   combinations in the E525 model import determine exact message and suggestion without claiming
///   parser provenance.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [diagnostic-corpus-isolation]
#[test]
fn unknown_header_spec_import_preserves_optional_recovery_metadata() {
    use talkbank_model::ErrorCode;
    use talkbank_model::model::{ChatFile, Header, Line};
    let parser = TreeSitterParser::new().expect("parser");
    let source =
        std::fs::read_to_string(workspace_root().join("spec/rules/E525/unknown-header.cha"))
            .expect("unknown-header spec");
    let parse_errors = ErrorCollector::new();
    let seed = parser.parse_chat_file_streaming(&source, &parse_errors);
    // This recovery producer retains Header::Unknown and delegates E525 to
    // model validation; it does not emit a separate parse diagnostic.
    assert!(CompletedFindings::observe(parse_errors).is_empty());
    for retain_reason in [true, false] {
        for supplied_fix in [None, Some("Use @Comment for free text")] {
            let mut imported: ChatFile = talkbank_parser_tests::test_error::json_import(
                &(serde_json::to_value(&seed).expect("spec model wire")).to_string(),
            )
            .expect("spec model import");
            let mut expected = None;
            for line in imported.lines_mut() {
                if let Line::Header(header) = line
                    && let Header::Unknown {
                        text,
                        parse_reason,
                        suggested_fix,
                    } = header.header_mut()
                {
                    assert!(expected.is_none(), "one unknown header in specimen");
                    assert!(parse_reason.is_some());
                    assert!(
                        suggested_fix.is_none(),
                        "unsupported-header producer has no fix"
                    );
                    if !retain_reason {
                        *parse_reason = None;
                    }
                    // Authored import advice follows E525's documented policy;
                    // it is not presented as advice emitted by this parser.
                    *suggested_fix = supplied_fix.map(str::to_owned);
                    let message = match parse_reason {
                        Some(reason) => {
                            format!("Unknown or malformed header: {} ({reason})", text.as_str())
                        }
                        None => format!("Unknown or malformed header: {}", text.as_str()),
                    };
                    expected = Some((message, suggested_fix.clone()));
                }
            }
            let (message, fix) = expected.expect("recovered unknown header");
            let errors = ErrorCollector::new();
            imported.report(
                talkbank_model::validation::ReportCoverage::complete(),
                &errors,
                TranscriptName::Anonymous,
            );
            let errors: Vec<_> = CompletedFindings::observe(errors)
                .into_iter()
                .filter(|error| error.code == ErrorCode::UnknownHeader)
                .collect();
            assert_eq!(errors.len(), 1);
            assert_eq!(errors[0].message, message);
            match fix {
                Some(fix) => assert_eq!(errors[0].suggestion.as_deref(), Some(fix.as_str())),
                None => assert_eq!(
                    errors[0].suggestion.as_deref(),
                    Some(
                        "Check the CHAT manual for valid header types: https://talkbank.org/0info/manuals/CHAT.html#Headers",
                    )
                ),
            }
        }
    }
}

/// Editor lookup must select the actual owning turn, including continuation
/// and dependent-tier bytes, without swallowing headers or the next turn.
/// Guards: Editor offsets select the actual owning turn while excluding headers and exclusive ends
/// Kind: contract
/// Not a type: Private model states retain source-admitted components and genuine recovery/absence.
///   Parsed source locations and imported unknown provenance have distinct authority; complete
///   validation artifacts do not manufacture missing source evidence. Every native reference-tier
///   marker and boundary byte must resolve to its exact utterance object; location admission alone
///   does not establish lookup correctness.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [diagnostic-corpus-isolation]
#[test]
fn reference_editor_offsets_preserve_tier_ownership_and_half_open_boundaries() {
    let parser = TreeSitterParser::new().expect("parser");
    let corpus = ChatCorpus::reference().expect("reference corpus");
    let mut main_tiers = 0;
    let mut dependent_tiers = 0;
    for fixture in corpus.fixtures() {
        let file = talkbank_parser_tests::test_error::strict_parse(
            parser.parse_chat_file(fixture.source()),
        )
        .expect("reference syntax");
        assert_eq!(file.header_count(), file.headers().count());
        assert_eq!(file.utterance_count(), file.utterances().count());
        for utterance in file.utterances() {
            let mut end = utterance.main.location.span().expect("located").end();
            for (span, marker) in std::iter::once((utterance.main.location, b'*')).chain(
                utterance
                    .dependent_tiers
                    .iter()
                    .map(|entry| (entry.tier.location(), b'%')),
            ) {
                let span = span.span().expect("reference tier has source coordinates");
                assert!(span.start() < span.end(), "reference tier is nonempty");
                assert_eq!(
                    fixture.source().as_bytes()[span.start()],
                    marker,
                    "tier span begins at its source marker: {}",
                    fixture.path().display()
                );
                for offset in [span.start(), span.start() + 1, span.end() - 1] {
                    let selected = file
                        .utterance_containing(offset)
                        .expect("tier byte has an owner");
                    assert!(
                        std::ptr::eq(selected, utterance),
                        "lookup returns the owning object, not a similar turn"
                    );
                }
                end = end.max(span.end());
                if marker == b'*' {
                    main_tiers += 1;
                } else {
                    dependent_tiers += 1;
                }
            }
            if let Some(selected) = file.utterance_containing(end) {
                assert!(
                    !std::ptr::eq(selected, utterance),
                    "exclusive end cannot select the finished turn"
                );
            }
        }
        for (_, span) in file.headers_with_locations() {
            if let Some(span) = span.span() {
                assert!(
                    file.utterance_containing(span.start()).is_none(),
                    "header is not speech"
                );
            }
        }
        assert!(file.utterance_containing(fixture.source().len()).is_none());
    }
    assert!(
        main_tiers > 0 && dependent_tiers > 0,
        "both editor lookup routes are witnessed"
    );
}

/// An invalid ID join does not erase the declaration or create missing data.
/// Guards: Missing ID metadata preserves declared speaker name role and distinct absence
/// Kind: contract
/// Not a type: Private model states retain source-admitted components and genuine recovery/absence.
///   Parsed source locations and imported unknown provenance have distinct authority; complete
///   validation artifacts do not manufacture missing source evidence. The actual E522 two-speaker
///   source must retain CHI Ruth Target_Child without metadata, while MOT remains a complete
///   participant and validation still rejects.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [diagnostic-corpus-isolation]
#[test]
fn missing_id_spec_keeps_declared_speaker_visible_without_metadata() {
    let parser = TreeSitterParser::new().expect("parser");
    let source = std::fs::read_to_string(
        workspace_root().join("spec/rules/E522/participant-without-id.cha"),
    )
    .expect("canonical missing-ID spec");
    let errors = ErrorCollector::new();
    let mut file = parser.parse_chat_file_streaming(&source, &errors);
    file.report(
        talkbank_model::validation::ReportCoverage::complete(),
        &errors,
        TranscriptName::Anonymous,
    );
    assert!(
        errors
            .to_vec()
            .iter()
            .any(|error| error.code.to_string() == "E522"),
        "usable declaration access must not certify invalid CHAT"
    );
    let declared: Vec<_> = file.declared_speakers().collect();
    assert_eq!(declared.len(), 2);
    assert_eq!(declared[0].code().as_str(), "CHI");
    assert_eq!(declared[0].name().map(|name| name.as_str()), Some("Ruth"));
    assert_eq!(
        declared[0].role().expect("authored role").as_str(),
        "Target_Child"
    );
    assert!(declared[0].id_metadata().is_none());
    assert_eq!(declared[1].code().as_str(), "MOT");
    assert_eq!(
        declared[1].role().expect("authored role").as_str(),
        "Mother"
    );
    assert!(declared[1].id_metadata().is_some());
    assert!(file.get_participant("CHI").is_none());
    assert!(file.get_participant("MOT").is_some());
    assert_eq!(file.participant_count(), 1);
    assert_eq!(file.all_participants().len(), 1);
}

type SpacingFinding = (talkbank_model::ErrorCode, talkbank_model::Span);

fn after(source: &str, anchor: &str, spelling: &str) -> talkbank_model::Span {
    let start = source.find(anchor).expect("authored diagnostic anchor") + anchor.len();
    let end = start + spelling.len();
    assert_eq!(source.get(start..end), Some(spelling));
    talkbank_model::Span::new(start, end)
}

fn spacing_findings(checked: &crate::source_capture::AdmittedReview<'_>) -> Vec<SpacingFinding> {
    checked
        .findings()
        .map(|(finding, _)| {
            (
                finding.code,
                finding.location.span().expect("located finding"),
            )
        })
        .collect()
}

fn check_spacing_specs(parser: &impl talkbank_model::ChatParser) {
    use crate::source_capture::AdmittedReview;
    use talkbank_model::ErrorCode::*;

    use talkbank_parser_tests::repo_paths::spec_example;
    /// Which file of a pair: the control with its space, or the same with
    /// the space after `]` deleted.
    enum Spacing {
        Separated,
        Glued,
    }
    // Each pair, and the word written after the code's `]`.
    for (separated, glued, following) in [
        (
            "rules/E757/annotated-event-separated-from-the-following-annotated-word.cha",
            "rules/E757/annotated-event-glued-to-the-following-annotated-word.cha",
            "hello",
        ),
        (
            "rules/E757/annotated-action-separated-from-the-following-replaced-word.cha",
            "rules/E757/annotated-action-glued-to-the-following-replaced-word.cha",
            "dat",
        ),
        (
            "rules/E757/annotated-quotation-separated-from-the-following-word.cha",
            "rules/E757/annotated-quotation-glued-to-the-following-word.cha",
            "again",
        ),
        (
            "rules/E757/separated-annotations-inside-a-retraced-group.cha",
            "rules/E757/glued-annotation-inside-a-retraced-group.cha",
            "there",
        ),
        (
            "rules/E757/separated-event-annotation-inside-a-quotation.cha",
            "rules/E757/glued-event-annotation-inside-a-quotation.cha",
            "hello",
        ),
        (
            "rules/E757/separated-annotations-inside-a-phonology-group.cha",
            "rules/E757/glued-annotation-inside-a-phonology-group.cha",
            "there",
        ),
        (
            "rules/E757/separated-annotations-inside-a-sign-group.cha",
            "rules/E757/glued-annotation-inside-a-sign-group.cha",
            "there",
        ),
        (
            "rules/E757/replacement-code-separated-from-the-following-word.cha",
            "rules/E757/replacement-code-glued-to-the-following-word.cha",
            "again",
        ),
        (
            "rules/E757/annotated-replacement-separated-inside-a-retraced-group.cha",
            "rules/E757/annotated-replacement-glued-inside-a-retraced-group.cha",
            "again",
        ),
    ] {
        let clean_source = spec_example(separated);
        for (example, spacing) in [(separated, Spacing::Separated), (glued, Spacing::Glued)] {
            let source = spec_example(example);
            let checked = AdmittedReview::parse(parser, &source, RuleSelection::new());
            let diagnostics = spacing_findings(&checked);
            match spacing {
                Spacing::Separated => assert!(diagnostics.is_empty(), "{example}: {diagnostics:?}"),
                Spacing::Glued => {
                    let start = source
                        .find(&format!("]{following}"))
                        .expect("deleted separator")
                        + 1;
                    assert_eq!(
                        diagnostics,
                        [(
                            CodeGluedToFollowingContent,
                            talkbank_model::Span::new(start, start)
                        )]
                    );
                }
            }
            assert_eq!(
                checked
                    .document()
                    .unvalidated_text()
                    .into_unvalidated_string(),
                clean_source,
                "{example}: canonical spacing"
            );
        }
    }

    let mixed = include_str!(
        "../../../../spec/rules/E258/consecutive-commas-beside-independent-punctuation-and-spacin.cha"
    );
    let expectations = [
        (ConsecutiveCommas, "&-um ,", ","),
        (SemicolonOnMainTier, ",,dog ", ";"),
        (CommaAfterNonSpokenContent, "&-um ", ","),
        (CommaAfterNonSpokenContent, "&-um ,", ","),
        (CommaGluedToNextWord, "&-um ,", ","),
        (PauseGluedToWord, "café", "(.)"),
        (CodeGluedToFollowingContent, "there [!]", ""),
        (PrefixedFormGluedToPrecedingWord, "today dog", "&+fr"),
        (SeparatorGluedToFollowingContent, "<(.)", ""),
        (PlusTerminatorGluedToWord, "hill", "+/."),
    ];
    let expected = expectations.map(|(code, anchor, text)| (code, after(mixed, anchor, text)));
    let checked = AdmittedReview::parse(parser, mixed, RuleSelection::new());
    assert_eq!(
        spacing_findings(&checked),
        expected,
        "{}",
        parser.parser_name()
    );

    let pauses = include_str!("../../../../spec/rules/E751/every-pause-form-glued.cha");
    let mut expected = Vec::new();
    for pause in ["(.)", "(..)", "(...)", "(1:02.5)"] {
        // The following text identifies the exact occurrence even when the
        // same pause appears at both adjacency boundaries and both depths.
        let left = format!("café{pause} there");
        let start = pauses.find(&left).expect("word touching pause") + "café".len();
        expected.push((
            PauseGluedToWord,
            talkbank_model::Span::new(start, start + pause.len()),
        ));
        for prefix in ["\tcafé ", "\t<café "] {
            expected.push((
                SeparatorGluedToFollowingContent,
                after(pauses, &format!("{prefix}{pause}"), ""),
            ));
        }
    }
    let checked = AdmittedReview::parse(parser, pauses, RuleSelection::new());
    assert_eq!(
        spacing_findings(&checked),
        expected,
        "{}",
        parser.parser_name()
    );
}

/// Guards: Both backends keep rule and occurrence order across mixed spacing
///   diagnostics. Unicode pause spans and nested code gaps stay source-relative,
///   and repairing code spacing by serialization preserves every other byte.
/// Kind: contract
/// Not a type: The predecessor types restrict which leaf pairs can issue a finding.
///   Authored spaces, nested siblings, pause extents, and Unicode byte offsets
///   still determine actual matches and the exact diagnostic order.
/// State: Reads immutable generated E757 controls and deletions from disk and
///   embeds the mixed and pause fixtures. Source owners retain each parse.
/// Concurrency: [diagnostic-corpus-isolation]
#[test]
fn code_spacing_specs_preserve_nested_sibling_boundaries() {
    check_spacing_specs(&TreeSitterParser::new().expect("parser"));
    check_spacing_specs(&talkbank_parser_re2c::Re2cParser::new());
}

/// Role suggestions are advice, never aliases or silent normalization of the
/// participant/ID vocabulary. Canonical source supplies every model here.
/// Guards: Role validation suggests canonical labels while preserving every original spelling
/// Kind: contract
/// Not a type: Private model states retain source-admitted components and genuine recovery/absence.
///   Parsed source locations and imported unknown provenance have distinct authority; complete
///   validation artifacts do not manufacture missing source evidence. E532 canonical, misspelled
///   and lowercase roles must produce the exact paired header findings and advice without changing
///   CHAT bytes.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [diagnostic-corpus-isolation]
#[test]
fn role_specs_preserve_spelling_and_suggest_canonical_labels() {
    use talkbank_model::ErrorCode;

    enum Spelling<'a> {
        Canonical,
        Invalid(&'a [(&'a str, &'a str)]),
    }
    let parser = TreeSitterParser::new().expect("parser");
    for (example, spelling) in [
        (
            "rules/E532/family-and-education-roles.cha",
            Spelling::Canonical,
        ),
        (
            "rules/E532/misspelled-and-colloquial-roles.cha",
            Spelling::Invalid(&[
                ("Target_child", "Child or Target_Child"),
                ("Mom", "Mother"),
                ("Dad", "Father"),
                ("Adul", "Adult or Target_Adult"),
                ("Teachr", "Teacher"),
                ("Studnt", "Student"),
            ]),
        ),
        (
            "rules/E532/lowercase-roles.cha",
            Spelling::Invalid(&[
                ("target_child", "Child or Target_Child"),
                ("mother", "Mother"),
                ("father", "Father"),
                ("adult", "Adult or Target_Adult"),
                ("teacher", "Teacher"),
                ("student", "Student"),
            ]),
        ),
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(example);
        let errors = ErrorCollector::new();
        let mut file = parser.parse_chat_file_streaming(&source, &errors);
        assert!(
            CompletedFindings::observe(errors).is_empty(),
            "{example}: clean syntax"
        );
        let errors = ErrorCollector::new();
        file.report(
            talkbank_model::validation::ReportCoverage::complete(),
            &errors,
            TranscriptName::Anonymous,
        );
        let diagnostics = CompletedFindings::observe(errors);
        match spelling {
            Spelling::Canonical => assert!(diagnostics.is_empty(), "{diagnostics:?}"),
            Spelling::Invalid(expected) => {
                assert_eq!(
                    diagnostics.len(),
                    2 * expected.len(),
                    "both header occurrences: {diagnostics:?}"
                );
                assert!(
                    diagnostics
                        .iter()
                        .all(|error| error.code == ErrorCode::InvalidParticipantRole)
                );
                for (role, suggested) in expected {
                    let matching: Vec<_> = diagnostics
                        .iter()
                        .filter(|error| {
                            error.message == format!("Invalid participant role: '{role}'")
                        })
                        .collect();
                    assert_eq!(matching.len(), 2, "{role}: both headers");
                    let advice = format!("Use a valid CHAT role such as: {suggested}");
                    assert!(
                        matching
                            .iter()
                            .all(|error| error.suggestion.as_deref() == Some(advice.as_str()))
                    );
                }
            }
        }
        assert_eq!(
            file.unvalidated_text().into_unvalidated_string(),
            source,
            "validation must preserve original spelling"
        );
    }
}

/// Header policy survives model serialization without treating an empty public
/// constructor value as proof that an empty raw CHAT header is valid.
/// Guards: Duration semantics survive string JSON while empty duration values refuse admission
/// Kind: wire
/// Not a type: Private model states retain source-admitted components and genuine recovery/absence.
///   Parsed source locations and imported unknown provenance have distinct authority; complete
///   validation artifacts do not manufacture missing source evidence. The authored E540
///   and E541 cases specify legal or rejected clock spellings and identical header-only
///   findings after import.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [diagnostic-corpus-isolation]
#[test]
fn clock_specs_preserve_assessment_across_header_and_json_boundaries() {
    use talkbank_model::ErrorCode;
    use talkbank_model::model::ChatFile;
    use talkbank_parser_tests::test_error::strict_parse;
    let parser = TreeSitterParser::new().expect("parser");
    // Each page states its examples' verdicts: `nothing` is legal and a
    // claim of the page's own code is rejected. An example claiming another
    // code (the empty header, E553) is that rule's, not a clock case.
    let mut cases: Vec<(String, String, bool, ErrorCode)> = Vec::new();
    for rule in [ErrorCode::InvalidTimeDuration, ErrorCode::InvalidTimeStart] {
        let code = rule.as_str();
        let page = talkbank_parser_tests::example_claims::ExampleDirectory::rule(rule)
            .expect("a clock rule page");
        for row in page.examples() {
            if !row.claim().decided().all(|decided| decided.code == rule) {
                continue;
            }
            cases.push((
                format!("rules/{code}/{}", row.file().display()),
                row.read().expect("clock example"),
                !row.claim().invalidates(),
                rule,
            ));
        }
    }
    for (name, source, legal, code) in cases {
        let file = strict_parse(parser.parse_chat_file(&source)).expect("duration spec parses");
        let errors = ErrorCollector::new();
        file.validate_headers_only(&errors, TranscriptName::Anonymous);
        let findings = CompletedFindings::observe(errors);
        assert_eq!(findings.len(), usize::from(!legal), "{name}: {findings:?}");
        assert!(
            findings.iter().all(|error| error.code == code),
            "{name}: {findings:?}"
        );
        assert_eq!(file.unvalidated_text().into_unvalidated_string(), source);

        let wire = serde_json::to_string(file.document()).expect("serialize original duration");
        let decoded: ChatFile = talkbank_parser_tests::test_error::json_import(&wire)
            .expect("restore original duration");
        assert_eq!(
            decoded.unvalidated_text().into_unvalidated_string(),
            source,
            "{name}"
        );
        let errors = ErrorCollector::new();
        decoded.validate_headers_only(&errors, TranscriptName::Anonymous);
        let restored_findings = CompletedFindings::observe(errors);
        assert!(
            restored_findings
                .iter()
                .map(|error| (error.code, &error.message))
                .eq(findings.iter().map(|error| (error.code, &error.message))),
            "JSON must not change duration assessment: {name}"
        );
    }
}

/// Lexical transcription and occupancy of a timed speech interval are distinct.
/// Guards: E704 points to the authored following bullet after timed xxx, yyy,
///   www or transcribed speech, and the transcript retains the original bytes.
/// Kind: policy
/// Not a type: Bullet selection borrows an occupied state before projecting
///   numeric timing. The source intervals still determine overlap, and the
///   diagnostic must point to the written following bullet.
/// State: Four compiled specification fixtures and a local parser and model.
/// Concurrency: The sources are immutable and findings belong to this test.
#[test]
fn untranscribed_timing_specs_constrain_following_speech() -> Result<(), Box<dyn std::error::Error>>
{
    use talkbank_model::{ErrorCode, Span};
    use talkbank_parser_tests::test_error::strict_parse;
    let parser = TreeSitterParser::new()?;
    let sources = [
        include_str!("../../../../spec/rules/E704/www-turn-overlaps-the-next.cha"),
        include_str!("../../../../spec/rules/E704/xxx-turn-overlaps-the-next.cha"),
        include_str!("../../../../spec/rules/E704/yyy-turn-overlaps-the-next.cha"),
        include_str!("../../../../spec/rules/E704/word-turn-overlaps-the-next.cha"),
    ];
    for source in sources {
        let following_bullet = "\u{15}2000_3000\u{15}";
        let start = source
            .find(following_bullet)
            .ok_or("missing following source bullet")?;
        let expected_span = Span::new(start, start + following_bullet.len());
        let file = strict_parse(parser.parse_chat_file(source))?;
        let file = file.align().observe_validation(
            talkbank_model::RuleSelection::new(),
            &talkbank_model::NullErrorSink,
            TranscriptName::Anonymous,
        );
        let errors = file.validation_diagnostics();
        let mut overlaps = errors
            .iter()
            .filter(|error| error.code == ErrorCode::SpeakerSelfOverlap);
        let diagnostic = overlaps.next().ok_or("missing E704 on following speech")?;
        assert_eq!(diagnostic.location.span(), Some(expected_span));
        assert!(overlaps.next().is_none(), "unexpected additional E704");
        assert_eq!(
            file.unvalidated_text().into_unvalidated_string(),
            source,
            "timing validation never changes transcription"
        );
    }
    Ok(())
}

/// Grammar admission does not promise that a bounded numeric projection exists.
/// Guards: Timed pauses preserve accepted spelling even when bounded milliseconds cannot project
/// Kind: wire
/// Not a type: Admitted model values retain typed component or explicit refusal states, while
///   validation observations retain their source-associated computations. External source bytes and
///   independent semantic expectations still determine the correct findings. The E316 near-limit
///   and overflowing numeric spellings must remain grammar-accepted with exact Some/None projection
///   and wire roundtrip states.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [diagnostic-corpus-isolation]
#[test]
fn timed_pause_specs_preserve_unrepresentable_numeric_projections() {
    use talkbank_model::model::{PauseDuration, PauseTimedDuration, UtteranceContent};
    let parser = TreeSitterParser::new().expect("parser");
    for (example, millis) in [
        (
            "rules/E316/timed-pause-projection-at-the-whole-seconds-model-boundary.cha",
            Some(4_294_967_295_123u64),
        ),
        (
            "rules/E316/one-second-beyond-the-numeric-projection-boundary-remains-re.cha",
            None,
        ),
        (
            "rules/E316/minute-multiplication-beyond-the-numeric-projection-boundary.cha",
            None,
        ),
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(example);
        let errors = ErrorCollector::new();
        let mut file = parser.parse_chat_file_streaming(&source, &errors);
        assert!(
            CompletedFindings::observe(errors).is_empty(),
            "{example}: clean syntax"
        );
        let pauses: Vec<_> = file
            .utterances()
            .flat_map(|utterance| {
                utterance.main.content.content.iter().filter_map(|item| {
                    let UtteranceContent::Pause(pause) = item else {
                        return None;
                    };
                    Some(pause)
                })
            })
            .collect();
        assert_eq!(pauses.len(), 1);
        let PauseDuration::Timed(duration) = &pauses[0].duration else {
            panic!("numeric pause in canonical example");
        };
        assert_eq!(duration.total_millis(), millis);
        assert_eq!(
            matches!(duration.projection(), PauseTimedDuration::Parsed(_)),
            millis.is_some()
        );
        let encoded = serde_json::to_string(duration).expect("pause JSON");
        let decoded: talkbank_model::model::TimedPause =
            serde_json::from_str(&encoded).expect("pause JSON admission");
        assert_eq!(
            &decoded, duration,
            "wire admission retains projection state and spelling"
        );
        let errors = ErrorCollector::new();
        file.report(
            talkbank_model::validation::ReportCoverage::complete(),
            &errors,
            TranscriptName::Anonymous,
        );
        assert!(
            CompletedFindings::observe(errors).is_empty(),
            "numeric range is not a CHAT syntax restriction"
        );
        assert_eq!(file.unvalidated_text().into_unvalidated_string(), source);
    }
}

/// Nested commas depend on preceding speech, not later content in the group.
/// Guards: Nested comma validity uses preceding speech and diagnoses the actual comma span
/// Kind: contract
/// Not a type: Admitted model values retain typed component or explicit refusal states, while
///   validation observations retain their source-associated computations. External source bytes and
///   independent semantic expectations still determine the correct findings. The four nested-comma E259
///   examples distinguish prior speech from later group content and require exact one-byte
///   diagnostic coordinates.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [diagnostic-corpus-isolation]
#[test]
fn nested_comma_specs_require_prior_spoken_content_at_the_actual_comma() {
    use talkbank_model::{ErrorCode, Span};
    let parser = TreeSitterParser::new().expect("parser");
    /// Whether speech comes before the comma in document order.
    enum Comma {
        Licensed,
        Unlicensed,
    }
    for (example, comma) in [
        (
            "rules/E259/spoken-word-before-a-comma-inside-an-annotated-group.cha",
            Comma::Licensed,
        ),
        (
            "rules/E259/replace-the-only-preceding-spoken-word-with-an-event-inside.cha",
            Comma::Unlicensed,
        ),
        (
            "rules/E259/original-spoken-form-licenses-a-comma-after-a-nested-replace.cha",
            Comma::Licensed,
        ),
        (
            "rules/E259/mark-the-original-replacement-form-as-omitted.cha",
            Comma::Unlicensed,
        ),
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(example);
        let errors = ErrorCollector::new();
        let mut file = parser.parse_chat_file_streaming(&source, &errors);
        assert!(
            CompletedFindings::observe(errors).is_empty(),
            "{example}: clean syntax"
        );
        let errors = ErrorCollector::new();
        file.report(
            talkbank_model::validation::ReportCoverage::complete(),
            &errors,
            TranscriptName::Anonymous,
        );
        let diagnostics = CompletedFindings::observe(errors);
        if let Comma::Licensed = comma {
            assert!(diagnostics.is_empty(), "{example}: {diagnostics:?}");
        } else {
            assert_eq!(diagnostics.len(), 1, "{example}: {diagnostics:?}");
            assert_eq!(diagnostics[0].code, ErrorCode::CommaAfterNonSpokenContent);
            let comma = source.find(" , ").expect("canonical comma") + 1;
            assert_eq!(
                diagnostics[0].location.span().expect("located diagnostic"),
                Span::new(comma, comma + 1)
            );
        }
        assert_eq!(
            file.unvalidated_text().into_unvalidated_string(),
            source,
            "validation does not rewrite commas"
        );
    }
}

/// Month spelling and unsigned numeric admission retain canonical source text.
/// Guards: Date admission preserves all month spellings and rejects signed numeric components
/// Kind: wire
/// Not a type: Admitted model values retain typed component or explicit refusal states, while
///   validation observations retain their source-associated computations. External source bytes and
///   independent semantic expectations still determine the correct findings. E518/E545 controls
///   independently determine valid/refused date states, contextual codes/advice and exact string
///   serialization without normalization.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [diagnostic-corpus-isolation]
#[test]
fn date_specs_reject_signed_components_without_rewriting_source() {
    use talkbank_model::ErrorCode;
    use talkbank_model::model::{ChatDate, Header, WriteChat};

    fn check_date(date: &ChatDate, valid: bool, months: &mut std::collections::BTreeSet<String>) {
        assert_eq!(matches!(date, ChatDate::Valid(_)), valid);
        let encoded = serde_json::to_string(date).expect("date wire value");
        assert_eq!(encoded, serde_json::to_string(date.as_str()).unwrap());
        assert_eq!(ChatDate::try_new(date.as_str()).as_ref(), Ok(date));
        assert_eq!(ChatDate::try_from(date.as_str()).as_ref(), Ok(date));
        assert_eq!(
            ChatDate::try_from(date.as_str().to_owned()).as_ref(),
            Ok(date)
        );
        assert_eq!(date.to_chat_string(), date.as_str());
        if let ChatDate::Valid(checked) = date {
            assert_eq!(checked.as_str(), date.as_str());
            assert_eq!(
                format!(
                    "{:02}-{}-{:04}",
                    checked.day().get(),
                    checked.month().as_str(),
                    checked.year().get()
                ),
                date.as_str(),
                "admitted components and preserved text agree"
            );
            months.insert(checked.month().as_str().to_owned());
        }
        let decoded: ChatDate = serde_json::from_str(&encoded).expect("date wire decoding");
        assert_eq!(&decoded, date, "wire admission and spelling");
        // A standalone imported value has no header role, so no code: the
        // model's refusal travels with it, and full-file validation below
        // renders it with the header's code and coordinates.
        assert_eq!(decoded.invalidity().is_none(), valid);
        if let Some(invalid) = decoded.invalidity() {
            assert_eq!(invalid.as_str(), date.as_str());
            assert!(invalid.refusals().next().is_some());
        }
    }

    let mut months = std::collections::BTreeSet::new();
    let parser = TreeSitterParser::new().expect("parser");
    for (spec, controls, invalid, code) in [
        (
            "E518",
            &[
                "rules/E518/january.cha",
                "rules/E518/may.cha",
                "rules/E518/august.cha",
                "rules/E518/september.cha",
                "rules/E518/october.cha",
                "rules/E518/february.cha",
                "rules/E518/april.cha",
                "rules/E518/november.cha",
                "rules/E518/december.cha",
            ][..],
            &[
                "rules/E518/letters-for-day.cha",
                "rules/E518/letter-in-year.cha",
                "rules/E518/plus-sign-on-day.cha",
                "rules/E518/plus-sign-on-year.cha",
            ][..],
            ErrorCode::InvalidDateFormat,
        ),
        (
            "E545",
            &["rules/E545/day-month-year.cha"][..],
            &[
                "rules/E545/plus-sign-on-day.cha",
                "rules/E545/plus-sign-on-year.cha",
            ][..],
            ErrorCode::InvalidBirthDateFormat,
        ),
    ] {
        for &example in controls.iter().chain(invalid) {
            let is_control = controls.contains(&example);
            let source = talkbank_parser_tests::repo_paths::spec_example(example);
            let errors = ErrorCollector::new();
            let mut file = parser.parse_chat_file_streaming(&source, &errors);
            assert!(
                CompletedFindings::observe(errors).is_empty(),
                "{example}: clean syntax"
            );
            let dates: Vec<_> = file
                .headers()
                .filter_map(|header| {
                    if spec == "E518"
                        && let Header::Date { date } = header
                    {
                        Some(date)
                    } else if spec == "E545"
                        && let Header::Birth { date, .. } = header
                    {
                        Some(date)
                    } else {
                        None
                    }
                })
                .collect();
            assert_eq!(dates.len(), 1, "{example}: date-bearing header");
            for date in dates {
                check_date(date, is_control, &mut months);
            }
            let errors = ErrorCollector::new();
            file.report(
                talkbank_model::validation::ReportCoverage::complete(),
                &errors,
                TranscriptName::Anonymous,
            );
            let diagnostics = CompletedFindings::observe(errors);
            if is_control {
                assert!(diagnostics.is_empty(), "{example}: {diagnostics:?}");
            } else {
                assert_eq!(diagnostics.len(), 1, "{example}: {diagnostics:?}");
                assert_eq!(diagnostics[0].code, code);
                assert!(diagnostics[0].message.contains("ASCII digits"));
                assert!(
                    diagnostics[0]
                        .suggestion
                        .as_deref()
                        .unwrap()
                        .contains("without a sign")
                );
            }
            assert_eq!(
                file.unvalidated_text().into_unvalidated_string(),
                source,
                "date validation does not normalize input"
            );
        }
    }
    for (name, expected_dates) in [("headers-metadata", 1), ("headers-speaker-info", 2)] {
        let source = std::fs::read_to_string(
            workspace_root().join(format!("corpus/reference/core/{name}.cha")),
        )
        .expect("canonical date-bearing reference");
        let errors = ErrorCollector::new();
        let mut file = parser.parse_chat_file_streaming(&source, &errors);
        assert!(
            CompletedFindings::observe(errors).is_empty(),
            "{name}: clean syntax"
        );
        let mut dates = 0;
        for header in file.headers() {
            if let Header::Date { date } | Header::Birth { date, .. } = header {
                check_date(date, true, &mut months);
                dates += 1;
            }
        }
        assert_eq!(dates, expected_dates, "{name}: date-bearing headers");
        let errors = ErrorCollector::new();
        file.report(
            talkbank_model::validation::ReportCoverage::complete(),
            &errors,
            TranscriptName::Anonymous,
        );
        assert!(
            CompletedFindings::observe(errors).is_empty(),
            "{name}: clean validation"
        );
        assert_eq!(
            file.unvalidated_text().into_unvalidated_string(),
            source,
            "{name}: preserved source"
        );
    }
    assert_eq!(
        months.len(),
        12,
        "all month spellings have canonical witnesses"
    );
    for invalid_wire in ["null", "0", "[]", "{}"] {
        assert!(
            serde_json::from_str::<ChatDate>(invalid_wire).is_err(),
            "date wire admission requires a string: {invalid_wire}"
        );
    }
}

/// D5 binds a pause on both tiers, and the words after it, by position;
/// counts and reconstruction are judged from those slots. A pause on one tier
/// only stops `%phoaln` at rule 2.8 (E774): no other alignment rule is
/// reported and no binding is recorded. The main-to-IPA count finding that
/// CHAT reports for such a pause stays separate and explicit.
/// Guards: Phon pause binding preserves positional slots and first-rule refusal priority
/// Kind: contract
/// Not a type: Admitted model values retain typed component or explicit refusal states, while
///   validation observations retain their source-associated computations. External source bytes and
///   independent semantic expectations still determine the correct findings. Nine
///   E740/E741/E727/E774 cases independently require exact binding rows, reconstruction/count
///   findings or one-sided-pause refusal while retaining separate main-to-IPA policy findings.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [diagnostic-corpus-isolation]
#[test]
fn phoaln_pause_specs_bind_pauses_by_position() {
    use crate::phon_rc3_conformance::PHON_TIER_FINDINGS;
    use talkbank_model::ErrorCode;
    enum Expected {
        PhonClean,
        Reconstruction(ErrorCode),
        Count,
        OneSidedPause,
    }
    enum MainAlignment {
        Matching,
        ModelHasExtraWord,
        ActualHasExtraWord,
    }
    impl MainAlignment {
        fn code(self) -> Option<ErrorCode> {
            match self {
                Self::Matching => None,
                Self::ModelHasExtraWord => Some(ErrorCode::ModCountMismatchTooMany),
                Self::ActualHasExtraWord => Some(ErrorCode::PhoCountMismatchTooMany),
            }
        }
    }
    let parser = TreeSitterParser::new().expect("parser");
    use talkbank_parser_tests::repo_paths::spec_example;
    for (name, expected, main_alignment) in [
        (
            "rules/E740/pause-on-both-tiers-control.cha",
            Expected::PhonClean,
            MainAlignment::Matching,
        ),
        (
            "rules/E741/pause-on-both-tiers-control.cha",
            Expected::PhonClean,
            MainAlignment::Matching,
        ),
        (
            "rules/E740/wrong-model-phone-after-a-pause.cha",
            Expected::Reconstruction(ErrorCode::PhoalnModReconstructionMismatch),
            MainAlignment::Matching,
        ),
        (
            "rules/E741/wrong-actual-phone-after-a-pause.cha",
            Expected::Reconstruction(ErrorCode::PhoalnPhoReconstructionMismatch),
            MainAlignment::Matching,
        ),
        (
            "rules/E727/alignment-word-missing-after-a-pause.cha",
            Expected::Count,
            MainAlignment::Matching,
        ),
        (
            "rules/E774/a-pause-on-pho-alone-before-the-first-word.cha",
            Expected::OneSidedPause,
            MainAlignment::ActualHasExtraWord,
        ),
        (
            "rules/E774/a-pause-on-mod-alone-before-the-first-word.cha",
            Expected::OneSidedPause,
            MainAlignment::ModelHasExtraWord,
        ),
        (
            "rules/E774/a-one-sided-pause-precedes-the-slot-count.cha",
            Expected::OneSidedPause,
            MainAlignment::ActualHasExtraWord,
        ),
        (
            "rules/E774/a-one-sided-pause-precedes-a-wrong-actual-segment.cha",
            Expected::OneSidedPause,
            MainAlignment::ModelHasExtraWord,
        ),
    ] {
        let source = spec_example(name);
        let errors = ErrorCollector::new();
        let mut file = parser.parse_chat_file_streaming(&source, &errors);
        assert!(
            CompletedFindings::observe(errors).is_empty(),
            "{name}: clean syntax"
        );
        let errors = ErrorCollector::new();
        file.report(
            talkbank_model::validation::ReportCoverage::complete(),
            &errors,
            TranscriptName::Anonymous,
        );
        let diagnostics = CompletedFindings::observe(errors);
        let (phon, main): (Vec<_>, Vec<_>) = diagnostics
            .iter()
            .partition(|error| PHON_TIER_FINDINGS.contains(&error.code));
        assert!(
            main.iter()
                .map(|error| error.code)
                .eq(main_alignment.code()),
            "{name}: preserve the separate main-to-IPA policy finding: {diagnostics:?}"
        );
        let phoaln = &file
            .utterances()
            .next()
            .unwrap()
            .alignments()
            .unwrap()
            .phon
            .phoaln;
        match expected {
            Expected::PhonClean => {
                assert!(phon.is_empty(), "{name}: {diagnostics:?}");
                let actual: Vec<_> = phoaln
                    .as_ref()
                    .unwrap()
                    .aligned()
                    .unwrap()
                    .rows()
                    .map(|row| {
                        (
                            row.model().map(|i| i.as_usize()),
                            row.actual().map(|i| i.as_usize()),
                        )
                    })
                    .collect();
                assert_eq!(
                    actual,
                    [(Some(0), Some(0)), (Some(1), Some(1)), (Some(2), Some(2))],
                    "{name}: positions"
                );
            }
            Expected::Reconstruction(code) => {
                assert_eq!(phon.len(), 1, "{name}: {diagnostics:?}");
                assert_eq!(phon[0].code, code);
                assert!(
                    phon[0].message.contains("word 3"),
                    "{name}: {diagnostics:?}"
                );
            }
            Expected::Count => {
                assert_eq!(phon.len(), 1, "{name}: {diagnostics:?}");
                assert_eq!(phon[0].code, ErrorCode::PhoalnSlotCountMismatch);
                assert!(
                    phon[0].message.contains("has 2 words")
                        && phon[0].message.contains("define 3 source slots"),
                    "{name}: {diagnostics:?}"
                );
            }
            Expected::OneSidedPause => {
                assert_eq!(phon.len(), 1, "{name}: {diagnostics:?}");
                assert_eq!(phon[0].code, ErrorCode::PhoalnOneSidedPause);
                assert!(
                    phon[0].message.contains("word 1") && phon[0].message.contains("Phon rule 2.8"),
                    "{name}: {diagnostics:?}"
                );
                assert!(
                    matches!(
                        phoaln,
                        Some(talkbank_model::alignment::PhonAlignmentOutcome::Refused {})
                    ),
                    "{name}: present pause companion is refused"
                );
            }
        }
    }
}

/// Canonical scoped-overlap boundaries survive CHAT and JSON serialization.
/// Guards: Scoped overlap indices retain meaning through CHAT JSON and both native backends
/// Kind: wire
/// Not a type: Admitted model values retain typed component or explicit refusal states, while
///   validation observations retain their source-associated computations. External source bytes and
///   independent semantic expectations still determine the correct findings. The three E373
///   scoped-index controls (both bounds, unindexed, padded) must retain semantic equality
///   after real serialization, reparse and independent re2c production.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [diagnostic-corpus-isolation]
#[test]
fn scoped_overlap_specs_preserve_admitted_indices_across_boundaries() {
    use talkbank_model::model::ChatFile;
    use talkbank_model::{ChatParser, ParseOutcome, SemanticEq};
    use talkbank_parser_re2c::Re2cParser;
    use talkbank_parser_tests::test_error::strict_parse;
    let parser = TreeSitterParser::new().expect("parser");
    for example in [
        "rules/E373/scoped-overlap-indices-include-the-lower-and-upper-boundary.cha",
        "rules/E373/unindexed-scoped-overlaps-remain-distinct-from-numeric-indic.cha",
        "rules/E373/ascii-spaces-may-surround-a-valid-scoped-overlap-index.cha",
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(example);
        let file = strict_parse(parser.parse_chat_file(&source)).expect("valid control");
        let reparsed = strict_parse(
            parser.parse_chat_file(&file.unvalidated_text().into_unvalidated_string()),
        )
        .expect("serialized overlap control");
        assert!(file.semantic_eq(&reparsed), "{example}: CHAT roundtrip");
        let wire = serde_json::to_string(file.document()).expect("encode overlap control");
        let decoded: ChatFile =
            talkbank_parser_tests::test_error::json_import(&wire).expect("decode admitted indices");
        assert!(file.semantic_eq(&decoded), "{example}: JSON roundtrip");
        let errors = ErrorCollector::new();
        let ParseOutcome::Parsed(other) = Re2cParser::new().parse_chat_file(&source, 0, &errors)
        else {
            panic!("{example}: re2c parser rejected control")
        };
        assert!(
            CompletedFindings::observe(errors).is_empty(),
            "{example}: re2c diagnostics"
        );
        assert!(
            file.lines().semantic_eq(other.lines()),
            "{example}: admitted indices differ by producer"
        );
    }
}

/// Registry policy applies to every candidate and retains the word's location.
/// Guards: Invalid language candidates diagnose the complete marked word once
/// Kind: contract
/// Not a type: Admitted model values retain typed component or explicit refusal states, while
///   validation observations retain their source-associated computations. External source bytes and
///   independent semantic expectations still determine the correct findings. Five E519 alternatives
///   require real registry-based acceptance or the precise invalid marked-word span for qzz in
///   mixed candidates.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [diagnostic-corpus-isolation]
#[test]
fn language_candidate_specs_report_at_the_marked_word() {
    use talkbank_model::ErrorCode;
    enum Claim {
        Valid,
        Invalid(&'static str),
    }
    let parser = TreeSitterParser::new().expect("parser");
    for (example, claim) in [
        ("rules/E519/ambiguous-word-real-codes.cha", Claim::Valid),
        (
            "rules/E519/ambiguous-word-second-unknown.cha",
            Claim::Invalid("hola@s:spa&qzz"),
        ),
        (
            "rules/E519/ambiguous-word-first-unknown.cha",
            Claim::Invalid("hola@s:qzz&fra"),
        ),
        ("rules/E519/mixed-word-real-codes.cha", Claim::Valid),
        (
            "rules/E519/mixed-word-unknown-code.cha",
            Claim::Invalid("hola@s:spa+qzz"),
        ),
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(example);
        let errors = ErrorCollector::new();
        let mut file = parser.parse_chat_file_streaming(&source, &errors);
        assert!(CompletedFindings::observe(errors).is_empty(), "{example}");
        let errors = ErrorCollector::new();
        file.report(
            talkbank_model::validation::ReportCoverage::new(
                talkbank_model::RuleSelection::new(),
                talkbank_model::validation::AlignmentValidation::Structure,
            ),
            &errors,
            TranscriptName::Anonymous,
        );
        let diagnostics = CompletedFindings::observe(errors);
        match claim {
            Claim::Valid => assert!(diagnostics.is_empty(), "{example}: {diagnostics:?}"),
            Claim::Invalid(word) => {
                assert_eq!(diagnostics.len(), 1, "{example}: {diagnostics:?}");
                assert_eq!(diagnostics[0].code, ErrorCode::InvalidLanguageCode);
                let span = diagnostics[0].location.span().expect("located diagnostic");
                assert_eq!(&source[span.start()..span.end()], word);
            }
        }
    }
}

/// Postcode spelling cannot change its typed role into quotation syntax.
/// Guards: Quotation-like postcode labels retain their opaque namespace and period terminator
/// Kind: contract
/// Not a type: Admitted model values retain typed component or explicit refusal states, while
///   validation observations retain their source-associated computations. External source bytes and
///   independent semantic expectations still determine the correct findings. E242 labels containing
///   quote-slash spellings must remain postcodes, preserve their exact text and produce clean
///   semantic validation.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [diagnostic-corpus-isolation]
#[test]
fn postcode_specs_retain_opaque_labels_and_the_real_terminator() {
    use talkbank_model::model::Terminator;
    let parser = TreeSitterParser::new().expect("parser");
    for (example, labels) in [
        (
            "rules/E242/opening-like-postcode-is-not-a-quotation-delimiter.cha",
            vec!["\"/"],
        ),
        (
            "rules/E242/closing-like-postcode-is-not-a-quotation-terminator.cha",
            vec!["\"/."],
        ),
        (
            "rules/E242/postcode-labels-do-not-establish-quotation-nesting.cha",
            vec!["\"/", "\"/."],
        ),
        (
            "rules/E242/near-matching-postcode-text-is-still-an-opaque-label.cha",
            vec!["\"/", "\"/. x"],
        ),
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(example);
        let errors = ErrorCollector::new();
        let mut file = parser.parse_chat_file_streaming(&source, &errors);
        assert!(errors.to_vec().is_empty());
        let utterance = file.utterances().next().expect("source utterance");
        assert!(matches!(
            utterance.main.content.terminator.as_ref(),
            Some(Terminator::Period { .. })
        ));
        let actual: Vec<_> = utterance
            .main
            .content
            .postcodes
            .iter()
            .map(|postcode| postcode.text().expect("admitted postcode"))
            .collect();
        assert_eq!(actual, labels);
        file.report(
            talkbank_model::validation::ReportCoverage::complete(),
            &errors,
            TranscriptName::Anonymous,
        );
        assert!(CompletedFindings::observe(errors).is_empty(), "{example}");
    }
}

/// CLAN removes editor metadata from its displayed document. Verify the
/// source-coordinate boundary on actual reference lines, including all five
/// canonical hidden headers, rather than fabricated diagnostic objects.
/// Guards: CLAN coordinate projection hides only canonical metadata headers across newline
///   transports
/// Kind: contract
/// Not a type: Admitted model values retain typed component or explicit refusal states, while
///   validation observations retain their source-associated computations. External source bytes and
///   independent semantic expectations still determine the correct findings. Actual reference lines
///   under LF/CRLF/CR must yield the exact visible line number or HiddenLine refusal for both
///   span-only and admitted cached positions.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [diagnostic-corpus-isolation]
#[test]
fn reference_clan_coordinates_skip_and_refuse_hidden_headers() {
    use talkbank_model::{DiagnosticLocation, Span, resolve_clan_location};
    let corpus = ChatCorpus::reference().expect("canonical references");
    let mut hidden_witnesses = [0; 5];
    let mut visible_witnesses = 0;
    for fixture in corpus.fixtures() {
        for ending in ["\n", "\r\n", "\r"] {
            let source = fixture.source().replace("\r\n", "\n").replace('\n', ending);
            let mut offset = 0;
            let mut visible = 0;
            for (index, line) in source.split_inclusive(ending).enumerate() {
                let content = line.trim_end_matches(['\r', '\n']);
                let name = content.split_once(':').map_or(content, |(name, _)| name);
                let hidden = ["@UTF8", "@PID", "@Font", "@Color words", "@Window"]
                    .iter()
                    .position(|candidate| *candidate == name)
                    .filter(|kind| {
                        *kind != 2
                            || content
                                .split_once(':')
                                .is_some_and(|(_, value)| value.trim_start().starts_with("CAfont:"))
                    });
                match hidden {
                    Some(kind) => hidden_witnesses[kind] += 1,
                    None => {
                        visible += 1;
                        visible_witnesses += 1;
                    }
                }
                let span = Span::new(offset, offset + content.len());
                let position = talkbank_model::LineColumn::one_based(index + 1, 1)
                    .expect("physical source lines are one-based");
                for location in [
                    DiagnosticLocation::new(span),
                    DiagnosticLocation::known_at(span, position),
                ] {
                    let mapped = resolve_clan_location(&location, &source);
                    if hidden.is_some() {
                        let error = mapped.expect_err("hidden header has no editor location");
                        assert_eq!(
                            error,
                            talkbank_model::ClanLocationError::HiddenLine {
                                source_line: index + 1
                            }
                        );
                        assert!(error.to_string().contains("hidden"));
                    } else {
                        let mapped = mapped.expect("visible reference line");
                        assert_eq!(
                            (mapped.line, mapped.column),
                            (visible, 1),
                            "{} source line {}",
                            fixture.path().display(),
                            index + 1
                        );
                    }
                }
                offset += line.len();
            }
        }
    }
    assert!(hidden_witnesses.iter().all(|count| *count > 0));
    assert!(visible_witnesses > 0);
}

/// Mutation claims are independent of observed output; check retained words
/// and every diagnostic, not just whether a set contains E243 once.
/// Guards: Unicode lexical policy preserves each scalar and locates every rejected word
/// Kind: contract
/// Not a type: CompletedFindings admits native diagnostic batches before semantic predicates and
///   lends immutable evidence. The source-bound model keeps admitted syntax separate from explicit
///   recovery, unknown imported provenance and contextual validation policy. Six E243 decks cover
///   accepted boundaries, private-use scalars and all noncharacters; exact source words,
///   multiplicity and category text are independent policy expectations.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [diagnostic-corpus-isolation]
#[test]
fn unicode_boundary_specs_preserve_words_and_locate_each_rejection() {
    use talkbank_model::alignment::helpers::{WordItem, walk_words};
    use talkbank_model::{ErrorCode, Span};
    enum Expectation {
        Accepted,
        PrivateUse,
        Noncharacter,
    }
    let parser = TreeSitterParser::new().expect("parser");
    for (example, characters, expectation) in [
        (
            "rules/E243/ordinary-and-below-surrogate-lexical-controls.cha",
            &['\u{61}', '\u{b7}', '\u{d7ff}'][..],
            Expectation::Accepted,
        ),
        (
            "rules/E243/all-private-use-endpoints-and-former-clan-exemption-endpoint.cha",
            &[
                '\u{e000}',
                '\u{f170}',
                '\u{f264}',
                '\u{f8ff}',
                '\u{f0000}',
                '\u{ffffd}',
                '\u{100000}',
                '\u{10fffd}',
            ][..],
            Expectation::PrivateUse,
        ),
        (
            "rules/E243/every-unicode-noncharacter.cha",
            &[
                '\u{fdd0}',
                '\u{fdd1}',
                '\u{fdd2}',
                '\u{fdd3}',
                '\u{fdd4}',
                '\u{fdd5}',
                '\u{fdd6}',
                '\u{fdd7}',
                '\u{fdd8}',
                '\u{fdd9}',
                '\u{fdda}',
                '\u{fddb}',
                '\u{fddc}',
                '\u{fddd}',
                '\u{fdde}',
                '\u{fddf}',
                '\u{fde0}',
                '\u{fde1}',
                '\u{fde2}',
                '\u{fde3}',
                '\u{fde4}',
                '\u{fde5}',
                '\u{fde6}',
                '\u{fde7}',
                '\u{fde8}',
                '\u{fde9}',
                '\u{fdea}',
                '\u{fdeb}',
                '\u{fdec}',
                '\u{fded}',
                '\u{fdee}',
                '\u{fdef}',
                '\u{fffe}',
                '\u{ffff}',
                '\u{1fffe}',
                '\u{1ffff}',
                '\u{2fffe}',
                '\u{2ffff}',
                '\u{3fffe}',
                '\u{3ffff}',
                '\u{4fffe}',
                '\u{4ffff}',
                '\u{5fffe}',
                '\u{5ffff}',
                '\u{6fffe}',
                '\u{6ffff}',
                '\u{7fffe}',
                '\u{7ffff}',
                '\u{8fffe}',
                '\u{8ffff}',
                '\u{9fffe}',
                '\u{9ffff}',
                '\u{afffe}',
                '\u{affff}',
                '\u{bfffe}',
                '\u{bffff}',
                '\u{cfffe}',
                '\u{cffff}',
                '\u{dfffe}',
                '\u{dffff}',
                '\u{efffe}',
                '\u{effff}',
                '\u{ffffe}',
                '\u{fffff}',
                '\u{10fffe}',
                '\u{10ffff}',
            ][..],
            Expectation::Noncharacter,
        ),
        (
            "rules/E243/standard-supplementary-plane-scalar.cha",
            &['\u{10000}'][..],
            Expectation::Accepted,
        ),
        (
            "rules/E243/assigned-high-bmp-letters-and-symbols-are-not-a-forbidden-bl.cha",
            &[
                '\u{f900}', '\u{fb00}', '\u{fd50}', '\u{fdf0}', '\u{fe70}', '\u{ff01}', '\u{ff5e}',
                '\u{ff5f}', '\u{fffd}',
            ][..],
            Expectation::Accepted,
        ),
        (
            "rules/E243/neighbors-outside-private-use-and-noncharacter-ranges.cha",
            &['\u{f900}', '\u{fdcf}', '\u{fdf0}', '\u{1fffd}', '\u{efffd}'][..],
            Expectation::Accepted,
        ),
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(example);
        let errors = ErrorCollector::new();
        let mut file = parser.parse_chat_file_streaming(&source, &errors);
        assert!(
            errors.to_vec().is_empty(),
            "clean syntax in Unicode example {example}"
        );
        let expected: Vec<_> = characters
            .iter()
            .map(|character| {
                let text = format!("a{character}b");
                let start = source.find(&text).expect("authored word");
                let span = Span::new(start, start + text.len());
                (text, span)
            })
            .collect();
        let mut observed_words = Vec::new();
        for utterance in file.utterances() {
            walk_words(&utterance.main.content.content, None, &mut |item| {
                let WordItem::Word(word) = item else {
                    panic!("ordinary word required");
                };
                assert_eq!(
                    word.raw_text(),
                    word.cleaned_text(),
                    "retain the tested scalar"
                );
                observed_words.push((
                    word.cleaned_text().to_owned(),
                    word.location.span().expect("located word"),
                ));
            });
        }
        assert_eq!(observed_words, expected, "Unicode example {example}");

        assert_eq!(
            file.unvalidated_text().into_unvalidated_string(),
            source,
            "byte-exact Unicode preservation"
        );
        file.report(
            talkbank_model::validation::ReportCoverage::complete(),
            &errors,
            TranscriptName::Anonymous,
        );
        let observed = CompletedFindings::observe(errors);
        assert!(
            observed
                .iter()
                .all(|error| error.code == ErrorCode::IllegalCharactersInWord),
            "no unrelated errors: {observed:?}"
        );
        let category = match expectation {
            Expectation::Accepted => None,
            Expectation::PrivateUse => Some("Unicode private-use character"),
            Expectation::Noncharacter => Some("Unicode noncharacter"),
        };
        if let Some(category) = category {
            assert!(
                observed
                    .iter()
                    .all(|error| error.message.contains(category))
            );
        }
        let expected_spans: Vec<_> = match expectation {
            Expectation::Accepted => Vec::new(),
            Expectation::PrivateUse | Expectation::Noncharacter => {
                expected.iter().map(|(_, span)| *span).collect()
            }
        };
        assert_eq!(
            observed
                .iter()
                .map(|error| error.location.span().expect("located diagnostic"))
                .collect::<Vec<_>>(),
            expected_spans,
            "one located error per rejected word in example {example}"
        );
    }
}

/// Lexical deletions cannot turn stress into a compound constituent. This is
/// a source-bound policy check over parsed words, including retained invalidity.
/// Guards: Every compound constituent requires spoken material beyond stress notation
/// Kind: contract
/// Not a type: CompletedFindings admits native diagnostic batches before semantic predicates and
///   lends immutable evidence. The source-bound model keeps admitted syntax separate from explicit
///   recovery, unknown imported provenance and contextual validation policy. E232/E233 legal
///   controls and stress-only deletions require precise code sequences and complete word spans
///   while preserving authored source spelling.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [diagnostic-corpus-isolation]
#[test]
fn compound_specs_require_spoken_material_in_every_part() {
    use talkbank_model::{ErrorCode, Span};
    enum Admission {
        Valid,
        Invalid {
            word: &'static str,
            codes: &'static [ErrorCode],
        },
    }
    let parser = TreeSitterParser::new().expect("parser");
    for (fixture, admission) in [
        (
            "rules/E232/stress-before-a-nonempty-first-compound-part.cha",
            Admission::Valid,
        ),
        (
            "rules/E232/deleting-the-first-lexical-part-leaves-only-stress-before-th.cha",
            Admission::Invalid {
                word: "ˈ+cream",
                codes: &[ErrorCode::InvalidCompoundMarkerPosition],
            },
        ),
        (
            "rules/E233/stress-introduces-a-nonempty-middle-compound-part.cha",
            Admission::Valid,
        ),
        (
            "rules/E233/deleting-the-middle-lexical-part-leaves-stress-between-joins.cha",
            Admission::Invalid {
                word: "ice+ˈ+cone",
                codes: &[ErrorCode::EmptyCompoundPart],
            },
        ),
        (
            "rules/E233/stress-introduces-a-nonempty-final-compound-part.cha",
            Admission::Valid,
        ),
        (
            "rules/E233/deleting-the-final-lexical-part-leaves-stress-after-the-join.cha",
            Admission::Invalid {
                word: "ice+ˈ",
                codes: &[
                    ErrorCode::EmptyCompoundPart,
                    ErrorCode::StressNotBeforeSpokenMaterial,
                ],
            },
        ),
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(fixture);
        let errors = ErrorCollector::new();
        let mut file = parser.parse_chat_file_streaming(&source, &errors);
        assert!(
            CompletedFindings::observe(errors).is_empty(),
            "clean syntax: {fixture}"
        );
        let errors = ErrorCollector::new();
        file.report(
            talkbank_model::validation::ReportCoverage::complete(),
            &errors,
            TranscriptName::Anonymous,
        );
        let diagnostics = CompletedFindings::observe(errors);
        match admission {
            Admission::Valid => assert!(diagnostics.is_empty(), "{fixture}: {diagnostics:?}"),
            Admission::Invalid { word, codes } => {
                assert_eq!(
                    diagnostics
                        .iter()
                        .map(|error| error.code)
                        .collect::<Vec<_>>(),
                    codes,
                    "{fixture}: {diagnostics:?}"
                );
                let start = source.find(word).expect("authored compound word");
                let span = Span::new(start, start + word.len());
                assert!(
                    diagnostics.iter().all(|error| error
                        .location
                        .span()
                        .expect("located diagnostic")
                        == span)
                );
            }
        }
        assert_eq!(
            file.unvalidated_text().into_unvalidated_string(),
            source,
            "validation does not repair compound parts"
        );
    }
}

/// Parsed invalid words retain their source identity through validation;
/// neither Unicode punctuation nor replacement content is silently repaired.
/// Guards: Unicode ellipses and standalone slashes preserve source and E243 diagnoses each offending word
/// Kind: contract
/// Not a type: CompletedFindings admits native diagnostic batches before semantic predicates and
///   lends immutable evidence. The source-bound model keeps admitted syntax separate from explicit
///   recovery, unknown imported provenance and contextual validation policy. E243 single/repeated
///   punctuation cases determine the exact ordered occurrences, including duplicate slash words and
///   nested replacement content.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [diagnostic-corpus-isolation]
#[test]
fn punctuation_specs_preserve_source_and_locate_every_word() {
    use talkbank_model::{ErrorCode, Span};
    enum Admission {
        Valid,
        Invalid(&'static [&'static str]),
    }
    let parser = TreeSitterParser::new().expect("parser");
    for (example, admission) in [
        (
            "rules/E243/trailing-off-without-an-ellipsis-character.cha",
            Admission::Valid,
        ),
        (
            "rules/E243/an-ellipsis-character-in-a-word.cha",
            Admission::Invalid(&["hello…"]),
        ),
        (
            "rules/E243/a-group-and-replacement-without-an-ellipsis-character.cha",
            Admission::Valid,
        ),
        (
            "rules/E243/ellipsis-characters-in-a-group-and-a-replacement.cha",
            Admission::Invalid(&["one…", "children…"]),
        ),
        (
            "rules/E243/a-retrace-marker-is-not-a-standalone-slash.cha",
            Admission::Valid,
        ),
        (
            "rules/E243/a-standalone-slash-as-a-word.cha",
            Admission::Invalid(&["/"]),
        ),
        (
            "rules/E243/a-group-and-replacement-without-a-slash.cha",
            Admission::Valid,
        ),
        (
            "rules/E243/standalone-slashes-in-a-group-and-a-replacement.cha",
            Admission::Invalid(&["/", "/"]),
        ),
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(example);
        let errors = ErrorCollector::new();
        let mut file = parser.parse_chat_file_streaming(&source, &errors);
        assert!(
            CompletedFindings::observe(errors).is_empty(),
            "clean syntax: {example}"
        );
        let errors = ErrorCollector::new();
        file.report(
            talkbank_model::validation::ReportCoverage::complete(),
            &errors,
            TranscriptName::Anonymous,
        );
        let diagnostics = CompletedFindings::observe(errors);
        match admission {
            Admission::Valid => assert!(diagnostics.is_empty(), "{diagnostics:?}"),
            Admission::Invalid(words) => {
                // A standalone slash also has no letter, number or mark, so
                // E245 reports it too; this contract is E243's placement.
                let illegal: Vec<_> = diagnostics
                    .iter()
                    .filter(|error| error.code == ErrorCode::IllegalCharactersInWord)
                    .collect();
                assert_eq!(illegal.len(), words.len(), "{diagnostics:?}");
                let mut previous_end = 0;
                for (error, word) in illegal.into_iter().zip(words) {
                    let start = previous_end
                        + source[previous_end..]
                            .find(word)
                            .expect("authored invalid word");
                    assert_eq!(
                        error.location.span().expect("located diagnostic"),
                        Span::new(start, start + word.len())
                    );
                    previous_end = start + word.len();
                }
            }
        }
        assert_eq!(
            file.unvalidated_text().into_unvalidated_string(),
            source,
            "validation is not repair"
        );
    }
}

/// Lexical rejection locates every byte of forbidden attribute pairs in both
/// structured speech and free text; legal underline pairs are not rejected.
/// Guards: Italic control bytes reject individually while underline pairs admit complete markers
/// Kind: contract
/// Not a type: CompletedFindings admits native diagnostic batches before semantic predicates and
///   lends immutable evidence. The source-bound model keeps admitted syntax separate from explicit
///   recovery, unknown imported provenance and contextual validation policy. E315 speech/free-text
///   bytes and prefixes cut inside each legal pair require exact lexical spans and different
///   incomplete/complete EOF outcomes.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [diagnostic-corpus-isolation]
#[test]
fn attribute_specs_preserve_the_source_bound_lexical_boundary() {
    use talkbank_model::{ErrorCode, Span};
    enum Attribute {
        Italic,
        Underline,
    }
    let parser = TreeSitterParser::new().expect("parser");
    for (example, attribute) in [
        (
            "rules/E315/legacy-italic-markers-are-forbidden-in-main-tier-words.cha",
            Attribute::Italic,
        ),
        (
            "rules/E315/underline-markers-remain-legal-in-main-tier-words.cha",
            Attribute::Underline,
        ),
        (
            "rules/E315/free-text-tiers-do-not-exempt-legacy-italic-markers.cha",
            Attribute::Italic,
        ),
        (
            "rules/E315/permitted-underline-pairs-remain-legal-in-free-text-tiers.cha",
            Attribute::Underline,
        ),
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(example);
        let errors = ErrorCollector::new();
        let mut file = parser.parse_chat_file_streaming(&source, &errors);
        let parsed = CompletedFindings::observe(errors);
        let lexical: Vec<_> = parsed
            .iter()
            .filter(|error| error.code == ErrorCode::InvalidControlCharacter)
            .collect();
        match attribute {
            Attribute::Italic => {
                let begin = source.find("\u{0002}\u{0003}").expect("italic start");
                let end = source.find("\u{0002}\u{0004}").expect("italic end");
                let expected =
                    [begin, begin + 1, end, end + 1].map(|offset| Span::new(offset, offset + 1));
                assert_eq!(
                    lexical
                        .iter()
                        .map(|error| error.location.span().expect("located diagnostic"))
                        .collect::<Vec<_>>(),
                    expected
                );
                assert!(
                    lexical
                        .iter()
                        .all(|error| error.message.contains("underline marker"))
                );
            }
            Attribute::Underline => {
                assert!(parsed.is_empty());
                let validation = ErrorCollector::new();
                file.report(
                    talkbank_model::validation::ReportCoverage::complete(),
                    &validation,
                    TranscriptName::Anonymous,
                );
                assert!(CompletedFindings::observe(validation).is_empty());
                // Editor buffers can end inside either attribute pair. Use
                // exact prefixes of the legal source; do not fabricate CHAT
                // scaffolding or infer whole-document validity from E315.
                for marker in ["\u{0002}\u{0001}", "\u{0002}\u{0002}"] {
                    let start = source.find(marker).expect("canonical underline marker");
                    for length in [1, marker.len()] {
                        let prefix = source.get(..start + length).expect("ASCII marker boundary");
                        let errors = ErrorCollector::new();
                        let _recovered = parser.parse_chat_file_streaming(prefix, &errors);
                        let lexical: Vec<_> = CompletedFindings::observe(errors)
                            .into_iter()
                            .filter(|error| error.code == ErrorCode::InvalidControlCharacter)
                            .collect();
                        match length {
                            1 => {
                                assert_eq!(lexical.len(), 1, "incomplete pair at EOF");
                                assert_eq!(
                                    lexical[0].location.span().expect("located diagnostic"),
                                    Span::new(start, start + 1)
                                );
                                assert!(lexical[0].message.contains("U+0002"));
                            }
                            _ => assert!(lexical.is_empty(), "complete pair is lexically admitted"),
                        }
                    }
                }
            }
        }
    }
}

/// Generated repeat slots preserve option order and unsupported payloads;
/// recovery must not manufacture an empty unsupported option.
/// Guards: Options preserve authored order unsupported text and explicit empty-slot recovery
/// Kind: contract
/// Not a type: CompletedFindings admits native diagnostic batches before semantic predicates and
///   lends immutable evidence. The source-bound model keeps admitted syntax separate from explicit
///   recovery, unknown imported provenance and contextual validation policy. E534 CA/NoAlign/IPA
///   source order must survive projection, while E316 CA-empty-NoAlign must preserve Unknown
///   recovery without fabricating an empty option.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [diagnostic-corpus-isolation]
#[test]
fn option_specs_preserve_typed_flags_through_recovery() {
    use talkbank_model::model::{ChatOptionFlag, Header, KnownChatOptionFlag};
    let ca = ChatOptionFlag::from(KnownChatOptionFlag::Ca);
    let no_align = ChatOptionFlag::from(KnownChatOptionFlag::NoAlign);
    let parser = TreeSitterParser::new().expect("parser");
    for (fixture, expected) in [
        (
            "rules/E534/unsupported-after-supported.cha",
            vec![
                ca.clone(),
                ChatOptionFlag::try_new("IPA").expect("nonblank"),
            ],
        ),
        (
            "rules/E534/two-supported-options.cha",
            vec![ca.clone(), no_align.clone()],
        ),
        (
            "rules/E534/two-supported-options-reversed.cha",
            vec![no_align, ca],
        ),
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(fixture);
        let errors = ErrorCollector::new();
        let file = parser.parse_chat_file_streaming(&source, &errors);
        let mut headers = file.headers().filter_map(|header| {
            let Header::Options { options } = header else {
                return None;
            };
            Some(options)
        });
        let actual = headers.next().expect("options header retained");
        assert!(actual.iter().eq(&expected), "{fixture}: {actual:?}");
        assert!(headers.next().is_none());
    }
    // An empty position in the list (`CA, , NoAlign`) is recovery: no option
    // list is admitted, so no flag is dropped silently and no unsupported
    // flag named "" is invented; the line is kept as an unknown header.
    let source = talkbank_parser_tests::repo_paths::spec_example(
        "rules/E316/an-empty-slot-between-option-separators-requires-recovery.cha",
    );
    let errors = ErrorCollector::new();
    let file = parser.parse_chat_file_streaming(&source, &errors);
    assert!(
        file.headers()
            .all(|header| !matches!(header, Header::Options { .. })),
        "a list with an empty position admits no options"
    );
    assert!(
        file.headers()
            .any(|header| matches!(header, Header::Unknown { .. }))
    );
}

/// Malformed brackets do not establish any maximum legal nesting depth.
/// Keep rejection and valid controls while forbidding unsupported repair advice.
/// Guards: Malformed bracket rejection retains legal nested controls without guessed nesting advice
/// Kind: contract
/// Not a type: CompletedFindings admits native diagnostic batches before semantic predicates and
///   lends immutable evidence. The source-bound model keeps admitted syntax separate from explicit
///   recovery, unknown imported provenance and contextual validation policy. E375 malformed
///   examples must reject while legal controls admit, and no message or suggestion may invent
///   quadruple/triple nesting restrictions.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [diagnostic-corpus-isolation]
#[test]
fn malformed_bracket_specs_do_not_invent_a_nesting_limit() {
    let parser = TreeSitterParser::new().expect("parser");
    for example in [
        "stray-brackets-around-a-word.cha",
        "four-unmatched-closing-brackets-on-the-main-tier.cha",
        "four-unmatched-closing-brackets-inside-a-scoped-group.cha",
    ] {
        let source =
            talkbank_parser_tests::repo_paths::spec_example(&format!("rules/E375/{example}"));
        let errors = ErrorCollector::new();
        let _file = parser.parse_chat_file_streaming(&source, &errors);
        let observed = CompletedFindings::observe(errors);
        assert!(
            observed.iter().any(|e| e.is_error()),
            "{example} must remain rejected"
        );
        for error in &observed {
            assert!(!error.message.contains("Quadruple nested"), "{error:?}");
            assert!(
                error
                    .suggestion
                    .as_deref()
                    .is_none_or(|s| !s.contains("triple nested")),
                "{error:?}"
            );
        }
    }
    for example in [
        "plain-words-before-unmatched-closing-bracket-mutation.cha",
        "grouped-words-before-unmatched-closing-bracket-mutation.cha",
    ] {
        let source =
            talkbank_parser_tests::repo_paths::spec_example(&format!("rules/E375/{example}"));
        let errors = ErrorCollector::new();
        let mut file = parser.parse_chat_file_streaming(&source, &errors);
        assert!(CompletedFindings::observe(errors).is_empty(), "{example}");
        let validation = ErrorCollector::new();
        file.report(
            talkbank_model::validation::ReportCoverage::new(
                talkbank_model::RuleSelection::new(),
                talkbank_model::validation::AlignmentValidation::Structure,
            ),
            &validation,
            TranscriptName::Anonymous,
        );
        assert!(
            CompletedFindings::observe(validation).is_empty(),
            "{example}"
        );
    }
}

/// Recovery must reject malformed annotations without reconstructing their
/// syntax from a text prefix and the preceding character.
/// Guards: Malformed annotation recovery avoids unsupported spacing advice and admits legal
///   boundaries
/// Kind: contract
/// Not a type: CompletedFindings admits native diagnostic batches before semantic predicates and
///   lends immutable evidence. The source-bound model keeps admitted syntax separate from explicit
///   recovery, unknown imported provenance and contextual validation policy. The three glued
///   annotations and their three spaced controls require rejection versus acceptance without reconstructing a space repair from raw
///   prefix guesses.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [diagnostic-corpus-isolation]
#[test]
fn annotation_specs_require_source_evidence_for_spacing_advice() {
    enum Boundary {
        Invalid,
        Valid,
    }
    let parser = TreeSitterParser::new().expect("parser");
    for (example, boundary) in [
        (
            "an-error-marker-cannot-be-glued-to-its-preceding-word.cha",
            Boundary::Invalid,
        ),
        (
            "a-paralinguistic-annotation-cannot-stand-without-its-host.cha",
            Boundary::Invalid,
        ),
        (
            "legacy-per-line-font-instructions-are-not-scoped-comments.cha",
            Boundary::Invalid,
        ),
        ("a-space-admits-the-word-error-marker.cha", Boundary::Valid),
        (
            "a-paralinguistic-annotation-attached-to-speech.cha",
            Boundary::Valid,
        ),
        (
            "an-ordinary-scoped-comment-has-a-separated-payload.cha",
            Boundary::Valid,
        ),
    ] {
        let source =
            talkbank_parser_tests::repo_paths::spec_example(&format!("rules/E375/{example}"));
        let errors = ErrorCollector::new();
        let mut file = parser.parse_chat_file_streaming(&source, &errors);
        let parsed = CompletedFindings::observe(errors);
        match boundary {
            Boundary::Invalid => {
                assert!(
                    parsed.iter().any(|error| error.is_error()),
                    "{example} must remain rejected"
                );
                for error in &parsed {
                    assert!(!error.message.contains("Space required"), "{error:?}");
                    assert!(
                        error
                            .suggestion
                            .as_deref()
                            .is_none_or(|s| !s.contains("Add a space")),
                        "{error:?}"
                    );
                }
            }
            Boundary::Valid => {
                assert!(parsed.is_empty(), "{example}: {parsed:?}");
                let validation = ErrorCollector::new();
                file.report(
                    talkbank_model::validation::ReportCoverage::new(
                        talkbank_model::RuleSelection::new(),
                        talkbank_model::validation::AlignmentValidation::Structure,
                    ),
                    &validation,
                    TranscriptName::Anonymous,
                );
                assert!(
                    CompletedFindings::observe(validation).is_empty(),
                    "{example}"
                );
            }
        }
    }
}

/// Non-ASCII syntax findings retain the speaker bytes, not a participant-join fault.
/// Guards: Non-ASCII speaker syntax locates original bytes without substituting join errors
/// Kind: contract
/// Not a type: CompletedFindings admits native diagnostic batches before semantic predicates and
///   lends immutable evidence. The source-bound model keeps admitted syntax separate from explicit
///   recovery, unknown imported provenance and contextual validation policy. The CHÎ and 子 E307
///   sources must yield actual UnparsableContent plus ASCII speaker findings whose source spans
///   retain the supplied code.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [diagnostic-corpus-isolation]
#[test]
fn speaker_specs_reject_non_ascii_at_the_source_boundary() {
    use talkbank_model::ErrorCode;
    let parser = TreeSitterParser::new().expect("parser");
    for (example, code) in [
        ("rules/E307/accented-speaker-code-is-invalid.cha", "CHÎ"),
        ("rules/E307/non-latin-speaker-code-is-invalid.cha", "子"),
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(example);
        let errors = ErrorCollector::new();
        let mut file = parser.parse_chat_file_streaming(&source, &errors);
        let parsed = errors.to_vec();
        assert!(
            parsed
                .iter()
                .any(|error| error.code == ErrorCode::UnparsableContent)
        );
        assert!(
            parsed
                .iter()
                .all(|error| error.code != ErrorCode::SpeakerNotDefined)
        );
        // Typed ID fields retain E307; recovery may also leave incomplete
        // participant declarations, whose subsequent join checks are separate.
        file.report(
            talkbank_model::validation::ReportCoverage::new(
                talkbank_model::RuleSelection::new(),
                talkbank_model::validation::AlignmentValidation::Structure,
            ),
            &errors,
            TranscriptName::Anonymous,
        );
        let diagnostics = CompletedFindings::observe(errors);
        let syntax: Vec<_> = diagnostics
            .iter()
            .filter(|error| error.code == ErrorCode::InvalidSpeaker)
            .collect();
        assert!(!syntax.is_empty(), "{example}: {diagnostics:?}");
        for error in syntax {
            let span = error.location.span().expect("located diagnostic");
            assert!(source[span.start()..span.end()].contains(code));
            assert!(error.message.contains("ASCII"));
        }
    }
}

/// Legacy count syntax must not be offered as the repair for its own error.
/// The modern explicit repetition is admitted through the same public parser.
/// Guards: Obsolete repetition count syntax rejects while explicit repetition remains accepted
/// Kind: contract
/// Not a type: CompletedFindings admits native diagnostic batches before semantic predicates and
///   lends immutable evidence. The source-bound model keeps admitted syntax separate from explicit
///   recovery, unknown imported provenance and contextual validation policy. E375
///   complete/fragmented count spellings must reject without suggesting the same obsolete notation,
///   and the authored explicit control must validate cleanly.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [diagnostic-corpus-isolation]
#[test]
fn repetition_specs_reject_legacy_counts_without_guessing_repairs() {
    use talkbank_model::ErrorCode;
    enum Notation {
        LegacyComplete,
        LegacyFragmented,
        Explicit,
    }
    let parser = TreeSitterParser::new().expect("parser");
    for (example, notation) in [
        (
            "a-repetition-count-cannot-precede-the-material-it-counts.cha",
            Notation::LegacyComplete,
        ),
        (
            "legacy-repetition-counts-remain-unsupported-after-a-word.cha",
            Notation::LegacyFragmented,
        ),
        ("a-space-admits-the-word-retrace.cha", Notation::Explicit),
    ] {
        let source =
            talkbank_parser_tests::repo_paths::spec_example(&format!("rules/E375/{example}"));
        let errors = ErrorCollector::new();
        let mut file = parser.parse_chat_file_streaming(&source, &errors);
        let parsed = CompletedFindings::observe(errors);
        match notation {
            Notation::LegacyComplete | Notation::LegacyFragmented => {
                assert!(
                    parsed
                        .iter()
                        .any(|error| error.code == ErrorCode::UnparsableContent)
                );
                assert!(parsed.iter().all(|error| {
                    error
                        .suggestion
                        .as_ref()
                        .is_none_or(|text| !text.contains("[x N]"))
                }));
            }
            Notation::Explicit => {
                assert!(parsed.is_empty());
                let validation = ErrorCollector::new();
                file.report(
                    talkbank_model::validation::ReportCoverage::complete(),
                    &validation,
                    TranscriptName::Anonymous,
                );
                assert!(CompletedFindings::observe(validation).is_empty());
            }
        }
    }
}

/// A marker inside shortening is not admitted as a valid word suffix. Its
/// recovery remains visible; moving the marker to the suffix admits its type.
/// Guards: Shortening recovery cannot manufacture a form type from an embedded marker
/// Kind: contract
/// Not a type: CompletedFindings admits native diagnostic batches before semantic predicates and
///   lends immutable evidence. The source-bound model keeps admitted syntax separate from explicit
///   recovery, unknown imported provenance and contextual validation policy. E203 embedded, absent
///   and suffix marker controls must produce exact form projections and separate parser rejection
///   from later semantic findings.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [diagnostic-corpus-isolation]
#[test]
fn shortening_specs_distinguish_embedded_markers_from_admitted_suffixes() {
    use talkbank_model::ErrorCode;
    use talkbank_model::alignment::helpers::{WordItem, walk_words};
    enum Placement {
        Embedded,
        Absent,
        Suffix,
    }
    let parser = TreeSitterParser::new().expect("parser");
    for (example, placement) in [
        (
            "rules/E203/a-form-marker-cannot-be-embedded-inside-a-shortening.cha",
            Placement::Embedded,
        ),
        (
            "rules/E203/removing-the-embedded-marker-leaves-a-legal-shortening.cha",
            Placement::Absent,
        ),
        (
            "rules/E203/moving-the-form-marker-to-the-word-suffix-is-legal.cha",
            Placement::Suffix,
        ),
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(example);
        let errors = ErrorCollector::new();
        let mut file = parser.parse_chat_file_streaming(&source, &errors);
        let parsed = CompletedFindings::observe(errors);
        let mut forms = Vec::new();
        for utterance in file.utterances() {
            walk_words(&utterance.main.content.content, None, &mut |item| {
                let WordItem::Word(word) = item else {
                    panic!("ordinary shortened word");
                };
                forms.push(
                    word.form_type()
                        .map(|form| form.to_chat_marker().to_string()),
                );
            });
        }
        let validation = ErrorCollector::new();
        file.report(
            talkbank_model::validation::ReportCoverage::complete(),
            &validation,
            TranscriptName::Anonymous,
        );
        let validated = CompletedFindings::observe(validation);
        match placement {
            Placement::Embedded => {
                assert!(!parsed.is_empty());
                assert!(
                    parsed
                        .iter()
                        .all(|error| error.code == ErrorCode::UnparsableContent)
                );
                assert_eq!(forms, [None]);
                assert!(
                    validated.is_empty(),
                    "parser rejection needs no raw-text rescan"
                );
            }
            Placement::Absent => {
                assert!(parsed.is_empty() && validated.is_empty());
                assert_eq!(forms, [None]);
            }
            Placement::Suffix => {
                assert!(parsed.is_empty() && validated.is_empty());
                assert_eq!(forms, [Some("b".to_string())]);
            }
        }
    }
}

/// A trailing marker is actually retained in the typed word. This witness
/// prevents treating the validator arm as unreachable from canonical CHAT.
/// Guards: Trailing compound markers remain represented and diagnosed at the complete word span
/// Kind: contract
/// Not a type: CompletedFindings admits native diagnostic batches before semantic predicates and
///   lends immutable evidence. The source-bound model keeps admitted syntax separate from explicit
///   recovery, unknown imported provenance and contextual validation policy. The hey+, hey and
///   un+do sources independently distinguish trailing, absent and internal marker shapes and exact
///   EmptyCompoundPart behavior.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [diagnostic-corpus-isolation]
#[test]
fn compound_specs_preserve_typed_marker_placement_and_error_span() {
    use talkbank_model::alignment::helpers::{WordItem, walk_words};
    use talkbank_model::{ErrorCode, model::WordContent};
    enum Shape {
        Trailing,
        Plain,
        Internal,
    }
    let parser = TreeSitterParser::new().expect("parser");
    for (example, text, shape) in [
        (
            "rules/E233/a-trailing-compound-marker-has-no-right-hand-part.cha",
            "hey+",
            Shape::Trailing,
        ),
        (
            "rules/E233/removing-the-trailing-marker-leaves-an-ordinary-word.cha",
            "hey",
            Shape::Plain,
        ),
        (
            "rules/E233/a-compound-with-material-on-both-sides-is-legal.cha",
            "un+do",
            Shape::Internal,
        ),
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(example);
        let errors = ErrorCollector::new();
        let mut file = parser.parse_chat_file_streaming(&source, &errors);
        assert!(errors.to_vec().is_empty());
        let mut words = Vec::new();
        for utterance in file.utterances() {
            walk_words(&utterance.main.content.content, None, &mut |item| {
                let WordItem::Word(word) = item else {
                    panic!("ordinary compound word");
                };
                assert_eq!(word.raw_text(), text);
                words.push(word);
            });
        }
        assert_eq!(words.len(), 1);
        let word = words[0];
        let expected_span = match shape {
            Shape::Trailing => {
                assert!(matches!(
                    word.content().last(),
                    Some(WordContent::CompoundMarker(_))
                ));
                Some(word.location)
            }
            Shape::Plain => {
                assert!(
                    !word
                        .content()
                        .iter()
                        .any(|part| matches!(part, WordContent::CompoundMarker(_)))
                );
                None
            }
            Shape::Internal => {
                assert!(
                    word.content()
                        .iter()
                        .any(|part| matches!(part, WordContent::CompoundMarker(_)))
                );
                assert!(!matches!(
                    word.content().last(),
                    Some(WordContent::CompoundMarker(_))
                ));
                None
            }
        };
        file.report(
            talkbank_model::validation::ReportCoverage::complete(),
            &errors,
            TranscriptName::Anonymous,
        );
        let observed = CompletedFindings::observe(errors);
        if let Some(span) = expected_span {
            assert_eq!(observed.len(), 1);
            assert_eq!(observed[0].code, ErrorCode::EmptyCompoundPart);
            assert_eq!(
                observed[0].location.span().expect("located diagnostic"),
                span.span().expect("located")
            );
        } else {
            assert!(observed.is_empty());
        }
    }
}

/// Cross-header checks must identify the offending ID occurrence, not an
/// earlier identical header or a registry-valid language elsewhere in the file.
/// Guards: Cross-header findings select the offending ID occurrence and preserve legal declarations
/// Kind: contract
/// Not a type: CompletedFindings admits native diagnostic batches before semantic predicates and
///   lends immutable evidence. The source-bound model keeps admitted syntax separate from explicit
///   recovery, unknown imported provenance and contextual validation policy. E549/E519 controls
///   distinguish duplicate second IDs from undeclared first-ID languages and require the exact
///   authored header start offset.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [diagnostic-corpus-isolation]
#[test]
fn header_specs_locate_duplicate_ids_and_undeclared_id_languages() {
    use talkbank_model::ErrorCode;
    enum Expectation {
        Accepted,
        DuplicateId,
        UndeclaredIdLanguage,
    }
    let parser = TreeSitterParser::new().expect("parser");
    use talkbank_parser_tests::repo_paths::spec_example;
    for (name, source, expectation) in [
        (
            "rules/E549/two-ids-for-one-speaker",
            spec_example("rules/E549/two-ids-for-one-speaker.cha"),
            Expectation::DuplicateId,
        ),
        (
            "rules/E549/one-id-per-speaker",
            spec_example("rules/E549/one-id-per-speaker.cha"),
            Expectation::Accepted,
        ),
        (
            "rules/E549/two-speakers-two-ids",
            spec_example("rules/E549/two-speakers-two-ids.cha"),
            Expectation::Accepted,
        ),
        (
            "rules/E519/id-language-not-declared",
            spec_example("rules/E519/id-language-not-declared.cha"),
            Expectation::UndeclaredIdLanguage,
        ),
        (
            "rules/E519/id-language-declared",
            spec_example("rules/E519/id-language-declared.cha"),
            Expectation::Accepted,
        ),
        (
            "rules/E519/id-language-among-several",
            spec_example("rules/E519/id-language-among-several.cha"),
            Expectation::Accepted,
        ),
    ] {
        let errors = ErrorCollector::new();
        let mut file = parser.parse_chat_file_streaming(&source, &errors);
        assert!(errors.to_vec().is_empty(), "clean header syntax");
        file.report(
            talkbank_model::validation::ReportCoverage::complete(),
            &errors,
            TranscriptName::Anonymous,
        );
        let observed = CompletedFindings::observe(errors);
        let expected = match expectation {
            Expectation::Accepted => None,
            Expectation::DuplicateId => Some((ErrorCode::DuplicateSpeakerDeclaration, 1)),
            Expectation::UndeclaredIdLanguage => Some((ErrorCode::InvalidLanguageCode, 0)),
        };
        if let Some((code, occurrence)) = expected {
            assert_eq!(observed.len(), 1, "{name}: {observed:?}");
            assert_eq!(observed[0].code, code);
            let start = source
                .match_indices("@ID:")
                .nth(occurrence)
                .expect("authored ID occurrence")
                .0;
            assert_eq!(
                observed[0]
                    .location
                    .span()
                    .expect("located diagnostic")
                    .start(),
                start
            );
        } else {
            assert!(observed.is_empty(), "{name}: {observed:?}");
        }
    }
}

/// A continuation tab preserves speech semantics; a mid-tier tab is a
/// structural parse error, not a failed retrace despite sharing E370.
/// Guards: Continuation tabs preserve speech while mid-tier tabs retain structural parse rejection
/// Kind: contract
/// Not a type: CompletedFindings admits native diagnostic batches before semantic predicates and
///   lends immutable evidence. The source-bound model keeps admitted syntax separate from explicit
///   recovery, unknown imported provenance and contextual validation policy. E370 examples 3
///   through 5 require one located structural tab finding or clean semantic equality of
///   continuation versus inter-word spacing.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [diagnostic-corpus-isolation]
#[test]
fn tab_specs_distinguish_continuations_from_mid_tier_recovery() {
    use talkbank_model::{ErrorCode, SemanticEq};
    enum TabRole {
        MidTier,
        Continuation,
        InterWordSpace,
    }
    let parser = TreeSitterParser::new().expect("parser");
    let mut accepted = Vec::new();
    for (example, role) in [
        (
            "rules/E370/a-tab-inside-main-tier-speech-is-a-structural-error.cha",
            TabRole::MidTier,
        ),
        (
            "rules/E370/a-continuation-line-tab-is-legal.cha",
            TabRole::Continuation,
        ),
        (
            "rules/E370/a-space-between-the-same-words-is-legal.cha",
            TabRole::InterWordSpace,
        ),
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(example);
        let errors = ErrorCollector::new();
        let mut file = parser.parse_chat_file_streaming(&source, &errors);
        let parsed = CompletedFindings::observe(errors);
        match role {
            TabRole::MidTier => {
                assert_eq!(parsed.len(), 1);
                assert_eq!(parsed[0].code, ErrorCode::StructuralOrderError);
                let span = parsed[0].location.span().expect("located diagnostic");
                let fragment = source
                    .get(span.start()..span.end())
                    .expect("diagnostic remains source-bound");
                assert!(fragment.contains('\t'), "locate the structural tab");
            }
            TabRole::Continuation | TabRole::InterWordSpace => {
                assert!(parsed.is_empty(), "{example}: {parsed:?}");
                let errors = ErrorCollector::new();
                file.report(
                    talkbank_model::validation::ReportCoverage::complete(),
                    &errors,
                    TranscriptName::Anonymous,
                );
                assert!(CompletedFindings::observe(errors).is_empty());
                accepted.push(file);
            }
        }
    }
    assert_eq!(accepted.len(), 2);
    assert!(
        accepted[0].semantic_eq(&accepted[1]),
        "continuation and space preserve the same speech"
    );
}

/// CHECK 36 controls remain invalid even though their E202 claim is negative.
/// This closes the gap between "no false form error" and actual rejection.
/// Guards: Misplaced delimiter controls reject without fabricated form or terminator findings
/// Kind: contract
/// Not a type: CompletedFindings admits native diagnostic batches before semantic predicates and
///   lends immutable evidence. The source-bound model keeps admitted syntax separate from explicit
///   recovery, unknown imported provenance and contextual validation policy. E202 CHECK 36 examples
///   must produce actual grammar findings even though their normative form-marker claim is
///   negative.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [diagnostic-corpus-isolation]
#[test]
fn delimiter_specs_reject_syntax_without_inventing_form_markers() {
    use talkbank_model::ErrorCode;
    let parser = TreeSitterParser::new().expect("parser");
    for example in [
        "an-extra-question-delimiter-does-not-imply-a-missing-form-su.cha",
        "an-extra-exclamation-delimiter-does-not-imply-a-missing-form.cha",
        "a-question-delimiter-inside-a-retraced-scope-is-not-a-form-m.cha",
    ] {
        let source =
            talkbank_parser_tests::repo_paths::spec_example(&format!("rules/E202/{example}"));
        let errors = ErrorCollector::new();
        let mut file = parser.parse_chat_file_streaming(&source, &errors);
        let parsed = errors.to_vec();
        assert!(
            !parsed.is_empty(),
            "misplaced delimiter must remain rejected"
        );
        assert!(
            parsed
                .iter()
                .all(|error| error.code == ErrorCode::UnparsableContent),
            "delimiter example {example}: {parsed:?}"
        );
        let validation = ErrorCollector::new();
        file.report(
            talkbank_model::validation::ReportCoverage::complete(),
            &validation,
            TranscriptName::Anonymous,
        );
        assert!(
            CompletedFindings::observe(validation).is_empty(),
            "no invented missing-form or missing-terminator errors"
        );
    }
}

/// E258 requires typed main-tier separator items. Dependent recovery remains
/// invalid, but raw punctuation cannot establish that semantic state.
/// Guards: Main-tier commas and dependent recovery retain distinct diagnostic phases
/// Kind: contract
/// Not a type: CompletedFindings admits native diagnostic batches before semantic predicates and
///   lends immutable evidence. The source-bound model keeps admitted syntax separate from explicit
///   recovery, unknown imported provenance and contextual validation policy. E258 sources
///   independently require no finding, one semantic ConsecutiveCommas, or explicit
///   parser-plus-recovery findings without reclassifying raw punctuation.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [diagnostic-corpus-isolation]
#[test]
fn comma_specs_keep_main_tier_semantics_separate_from_dependent_recovery() {
    use talkbank_model::ErrorCode;
    enum Expectation {
        Accepted,
        ConsecutiveSeparators,
        DependentRecovery,
    }
    let parser = TreeSitterParser::new().expect("parser");
    for (example, expectation) in [
        (
            "rules/E258/two-adjacent-commas.cha",
            Expectation::ConsecutiveSeparators,
        ),
        (
            "rules/E258/a-single-syntactic-break-comma-is-legal.cha",
            Expectation::Accepted,
        ),
        (
            "rules/E258/opaque-comment-text-does-not-contain-main-tier-separators.cha",
            Expectation::Accepted,
        ),
        (
            "rules/E258/malformed-grammar-tier-content-is-not-a-main-tier-comma-sequ.cha",
            Expectation::DependentRecovery,
        ),
        (
            "rules/E258/user-defined-tier-punctuation-remains-opaque.cha",
            Expectation::Accepted,
        ),
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(example);
        let errors = ErrorCollector::new();
        let mut file = parser.parse_chat_file_streaming(&source, &errors);
        let parse_codes: Vec<_> = errors.to_vec().iter().map(|error| error.code).collect();
        file.report(
            talkbank_model::validation::ReportCoverage::complete(),
            &errors,
            TranscriptName::Anonymous,
        );
        let all_codes: Vec<_> = CompletedFindings::observe(errors)
            .iter()
            .map(|error| error.code)
            .collect();
        match expectation {
            Expectation::Accepted => assert!(all_codes.is_empty(), "{example}: {all_codes:?}"),
            Expectation::ConsecutiveSeparators => {
                assert!(parse_codes.is_empty());
                assert_eq!(all_codes, [ErrorCode::ConsecutiveCommas]);
            }
            Expectation::DependentRecovery => {
                assert_eq!(parse_codes, [ErrorCode::UnparsableContent]);
                assert_eq!(
                    all_codes,
                    [ErrorCode::UnparsableContent, ErrorCode::UnparsableContent]
                );
            }
        }
    }
}

/// Grammar-rejected morphology stays rejected without reparsing recovery text
/// to distinguish empty POS from split tails; valid controls remain clean.
/// Guards: Malformed morphology remains grammar rejection while legal POS and tail controls admit
/// Kind: contract
/// Not a type: CompletedFindings admits native diagnostic batches before semantic predicates and
///   lends immutable evidence. The source-bound model keeps admitted syntax separate from explicit
///   recovery, unknown imported provenance and contextual validation policy. Nine E702 source
///   cases must preserve InvalidMorphologyFormat for split/empty syntax and clean native output for
///   the legal controls.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [diagnostic-corpus-isolation]
#[test]
fn morphology_specs_distinguish_empty_pos_from_split_tails() {
    use talkbank_model::ErrorCode;
    enum Expectation {
        Accepted,
        Malformed,
    }
    let parser = TreeSitterParser::new().expect("parser");
    use talkbank_parser_tests::repo_paths::spec_example;
    for (example, expectation) in [
        (
            "rules/E702/first-item-without-pos.cha",
            Expectation::Malformed,
        ),
        (
            "rules/E702/later-item-without-pos.cha",
            Expectation::Malformed,
        ),
        (
            "rules/E702/pos-on-every-item-control.cha",
            Expectation::Accepted,
        ),
        (
            "rules/E702/item-without-pos-on-a-continuation.cha",
            Expectation::Malformed,
        ),
        ("rules/E702/utf-8-lemma-control.cha", Expectation::Accepted),
        (
            "rules/E702/utf-8-lemma-without-pos.cha",
            Expectation::Malformed,
        ),
        ("rules/E702/single-lemma-control.cha", Expectation::Accepted),
        (
            "rules/E702/second-pipe-in-an-item.cha",
            Expectation::Malformed,
        ),
        (
            "rules/E702/compound-without-its-leading-pos.cha",
            Expectation::Malformed,
        ),
    ] {
        let source = spec_example(example);
        let errors = ErrorCollector::new();
        let _file = parser.parse_chat_file_streaming(&source, &errors);
        let observed = CompletedFindings::observe(errors);
        match expectation {
            Expectation::Accepted => assert!(observed.is_empty(), "{example}: {observed:?}"),
            Expectation::Malformed => {
                assert!(!observed.is_empty(), "{example} must be rejected");
                assert!(
                    observed
                        .iter()
                        .all(|error| error.code == ErrorCode::InvalidMorphologyFormat),
                    "split tails must not become empty-POS errors: {observed:?}"
                );
            }
        }
    }
}

/// Namespace expectations stay distinct while sharing read-only tier projections.
#[derive(Clone, Copy)]
enum LabelNamespace {
    Unsupported,
    UserDefined,
}

impl LabelNamespace {
    fn unsupported_diagnostic_count(self) -> usize {
        match self {
            Self::Unsupported => 1,
            Self::UserDefined => 0,
        }
    }

    fn content(self, tier: &talkbank_model::DependentTier) -> Option<&str> {
        use talkbank_model::DependentTier;
        match (self, tier) {
            (Self::Unsupported, DependentTier::Unsupported(payload)) => payload.content.as_deref(),
            (Self::UserDefined, DependentTier::UserDefined(payload)) => payload.content.as_deref(),
            _ => panic!("wrong tier namespace: {tier:?}"),
        }
    }
}

/// The CHECK short-name exemption applies to the user-defined namespace,
/// not arbitrary long labels. Preserve full labels and payloads at this boundary.
/// Guards: User tier namespace preserves complete labels while unsupported labels diagnose their
///   source
/// Kind: contract
/// Not a type: CompletedFindings admits native diagnostic batches before semantic predicates and
///   lends immutable evidence. The source-bound model keeps admitted syntax separate from explicit
///   recovery, unknown imported provenance and contextual validation policy. Six E605 x/non-x label
///   controls require exact text, content and zero/one UnsupportedDependentTier finding at the tier
///   span.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [diagnostic-corpus-isolation]
#[test]
fn tier_namespace_specs_preserve_complete_labels_and_diagnostics() {
    use talkbank_model::ErrorCode;
    let parser = TreeSitterParser::new().expect("parser");
    for (example, label, namespace) in [
        (
            "rules/E605/unknown-tier.cha",
            "foo",
            LabelNamespace::Unsupported,
        ),
        (
            "rules/E605/x-prefixed-tier.cha",
            "xfoo",
            LabelNamespace::UserDefined,
        ),
        (
            "rules/E605/x-tier-eight-letters.cha",
            "xabcdefg",
            LabelNamespace::UserDefined,
        ),
        (
            "rules/E605/x-tier-nine-letters.cha",
            "xabcdefgh",
            LabelNamespace::UserDefined,
        ),
        (
            "rules/E605/x-tier-with-digit.cha",
            "xtrial2",
            LabelNamespace::UserDefined,
        ),
        (
            "rules/E605/long-unknown-tier.cha",
            "zabcdefgh",
            LabelNamespace::Unsupported,
        ),
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(example);
        let errors = ErrorCollector::new();
        let mut file = parser.parse_chat_file_streaming(&source, &errors);
        assert!(errors.to_vec().is_empty(), "clean syntax in {example}");
        let utterance = file.utterances().next().expect("retained speech");
        assert_eq!(utterance.dependent_tiers.len(), 1);
        let tier = &utterance.dependent_tiers[0].tier;
        assert_eq!(tier.kind(), label);
        assert_eq!(namespace.content(tier), Some("unknown tier content"));
        let span = tier.location();
        let expected_count = namespace.unsupported_diagnostic_count();
        file.report(
            talkbank_model::validation::ReportCoverage::complete(),
            &errors,
            TranscriptName::Anonymous,
        );
        let observed = CompletedFindings::observe(errors);
        assert_eq!(observed.len(), expected_count, "{example}: {observed:?}");
        for error in &observed {
            assert_eq!(error.code, ErrorCode::UnsupportedDependentTier);
            assert_eq!(
                error.location.span().expect("located diagnostic"),
                span.span().expect("located")
            );
        }
    }
}

/// Empty-content validation must not erase the authored tier or conflate an
/// unsupported label with the intentional user-defined namespace.
/// Guards: Empty tier findings preserve namespace actual content and source coordinates
/// Kind: contract
/// Not a type: CompletedFindings admits native diagnostic batches before semantic predicates and
///   lends immutable evidence. The source-bound model keeps admitted syntax separate from explicit
///   recovery, unknown imported provenance and contextual validation policy. E756 absent, NBSP and
///   nonempty payloads require independently chosen empty-content and unsupported-label findings
///   without erasing the authored tier.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [diagnostic-corpus-isolation]
#[test]
fn empty_tier_specs_preserve_namespace_and_content_presence() {
    use talkbank_model::ErrorCode;
    let parser = TreeSitterParser::new().expect("parser");
    for (example, namespace, content, report_empty) in [
        (
            "rules/E756/empty-unsupported-tier.cha",
            LabelNamespace::Unsupported,
            None,
            false,
        ),
        (
            "rules/E756/no-break-space-on-an-unsupported-tier.cha",
            LabelNamespace::Unsupported,
            None,
            false,
        ),
        (
            "rules/E756/no-break-space-on-a-user-defined-tier.cha",
            LabelNamespace::UserDefined,
            Some("\u{00a0}"),
            true,
        ),
        (
            "rules/E756/unsupported-tier-with-content.cha",
            LabelNamespace::Unsupported,
            Some("unknown tier content"),
            false,
        ),
        (
            "rules/E756/user-defined-tier-with-content-control.cha",
            LabelNamespace::UserDefined,
            Some("unknown tier content"),
            false,
        ),
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(example);
        let errors = ErrorCollector::new();
        let mut file = parser.parse_chat_file_streaming(&source, &errors);
        assert!(errors.to_vec().is_empty(), "clean syntax in {example}");
        let utterance = file.utterances().next().expect("retained speech");
        assert_eq!(utterance.dependent_tiers.len(), 1, "retain {example} tier");
        let tier = &utterance.dependent_tiers[0].tier;
        let label = match namespace {
            LabelNamespace::Unsupported => "foo",
            LabelNamespace::UserDefined => "xfoo",
        };
        assert_eq!(tier.kind(), label);
        assert_eq!(namespace.content(tier), content);
        let span = tier.location();
        assert_eq!(tier.empty_content_location(), report_empty.then_some(span));
        file.report(
            talkbank_model::validation::ReportCoverage::complete(),
            &errors,
            TranscriptName::Anonymous,
        );
        let observed = CompletedFindings::observe(errors);
        let empty_errors: Vec<_> = observed
            .iter()
            .filter(|error| error.code == ErrorCode::EmptyDependentTier)
            .collect();
        assert_eq!(
            empty_errors.len(),
            usize::from(report_empty),
            "{example}: {observed:?}"
        );
        if let Some(error) = empty_errors.first() {
            assert_eq!(
                error.location.span().expect("located diagnostic"),
                span.span().expect("located")
            );
        }
        assert_eq!(
            observed.len(),
            usize::from(report_empty) + namespace.unsupported_diagnostic_count(),
            "preserve label/content reporting policy in {example}: {observed:?}"
        );
        assert_eq!(
            observed
                .iter()
                .filter(|error| error.code == ErrorCode::UnsupportedDependentTier)
                .count(),
            namespace.unsupported_diagnostic_count()
        );
    }
}

/// Guards: Unicode source excerpts distinguish valid insertions from invalid byte ranges
/// Kind: boundary
/// Not a type: CompletedFindings admits native diagnostic batches before semantic predicates and
///   lends immutable evidence. The source-bound model keeps admitted syntax separate from explicit
///   recovery, unknown imported provenance and contextual validation policy. Real multibyte
///   reference offsets, EOF, reversed/overflowed and split-scalar ranges must produce exact
///   source-bound locations or InvalidRange refusal.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [diagnostic-corpus-isolation]
#[test]
fn reference_excerpt_admission_distinguishes_empty_from_invalid_ranges() {
    use talkbank_model::{DiagnosticLocation, ErrorContext, SourceExcerptError, Span};
    let source = std::fs::read_to_string(
        workspace_root().join("corpus/reference/audio/chinese-adult-conversation.cha"),
    )
    .expect("Unicode reference source");
    let (start, character) = source
        .char_indices()
        .find(|(_, ch)| ch.len_utf8() > 1)
        .expect("reference contains a multibyte scalar");
    let end = start + character.len_utf8();
    for range in [0..0, start..end, source.len()..source.len()] {
        let checked = DiagnosticLocation::from_offsets_in_source(range.start, range.end, &source)
            .expect("reference range");
        let position = checked.position().expect("checked source position");
        let explicit = DiagnosticLocation::known_at(Span::new(range.start, range.end), position);
        assert_eq!(explicit, checked);
        let relative = DiagnosticLocation::from_range(range);
        assert_eq!(relative.span(), checked.span());
        assert_eq!(relative.position(), None);
        let span = checked.span().expect("checked span");
        assert_eq!(DiagnosticLocation::known_at(span, position), checked);
        let from_span: DiagnosticLocation = span.into();
        assert_eq!(from_span.span(), checked.span());
        assert_eq!(from_span.position(), None);
    }
    let excerpt = ErrorContext::from_source_with_span(&source, start, end, &source[start..end])
        .expect("whole scalar is a valid source excerpt");
    assert_eq!(excerpt.source_text, character.to_string());
    assert_eq!(excerpt.span, Span::new(0, character.len_utf8()));
    for offset in [0, start, source.len()] {
        let empty = ErrorContext::from_source_with_span(&source, offset, offset, "")
            .expect("valid insertion range");
        assert!(empty.source_text.is_empty());
        assert_eq!(empty.span, Span::new(0, 0));
    }
    for (start, end) in [
        (1, 0),
        (0, source.len() + 1),
        (start + 1, end),
        (start, end - 1),
        (usize::MAX, usize::MAX),
    ] {
        let error = ErrorContext::from_source_with_span(&source, start, end, "")
            .expect_err("invalid range cannot produce even an empty context");
        let SourceExcerptError::InvalidRange {
            start: actual_start,
            end: actual_end,
            source_len,
        } = error
        else {
            panic!("invalid source range must be distinguished from coordinate capacity");
        };
        assert_eq!(
            (actual_start, actual_end, source_len),
            (start, end, source.len())
        );
        assert!(error.to_string().contains("not a UTF-8 slice"));
    }
}

/// Each diagnostic is associated with one readable slice of its exact source.
struct LocatedFinding<'a> {
    error: &'a talkbank_model::ParseError,
    span: talkbank_model::Span,
    fragment: &'a str,
}

struct LocatedFindings<'a> {
    source: &'a str,
    findings: Vec<LocatedFinding<'a>>,
}

impl<'a> LocatedFindings<'a> {
    fn admit(source: &'a str, errors: &'a CompletedFindings) -> Self {
        let findings = errors
            .iter()
            .map(|error| {
                let span = error
                    .location
                    .span()
                    .expect("native source finding is located");
                let fragment = source
                    .get(span.to_range())
                    .expect("native finding selects exact UTF-8 source bytes");
                LocatedFinding {
                    error,
                    span,
                    fragment,
                }
            })
            .collect();
        Self { source, findings }
    }
}

fn assert_document_rebasing(observation: &LocatedFindings<'_>) -> usize {
    use talkbank_model::{DiagnosticLocation, ErrorSink, RebasedErrorSink, Span};
    // Model a CHAT source embedded after a real prefix, without parsing the
    // envelope as CHAT or changing the diagnostic's independently owned snippet.
    let prefix = "embedded CHAT:\n";
    let delta = isize::try_from(prefix.len()).expect("bounded prefix");
    let mut checked = 0;
    let source = observation.source;
    for finding in &observation.findings {
        let error = finding.error;
        let span = finding.span;
        let mut located = error.clone();
        located.location = DiagnosticLocation::known_at(
            span,
            talkbank_model::LineColumn::of_offset(span.start(), source),
        );
        let received = ErrorCollector::new();
        RebasedErrorSink::new(&received, delta).report(located);
        let mut expected = error.clone();
        let shift = |span: Span| {
            Span::new(
                span.start()
                    .checked_add(prefix.len())
                    .expect("source-sized offset"),
                span.end()
                    .checked_add(prefix.len())
                    .expect("source-sized offset"),
            )
        };
        expected.location = DiagnosticLocation::new(shift(span));
        for label in &mut expected.labels {
            label.span = shift(label.span);
        }
        let translated = received.into_vec();
        assert_eq!(
            translated,
            vec![expected],
            "moving spans invalidates cached display coordinates"
        );
        let restored = ErrorCollector::new();
        RebasedErrorSink::new(&restored, -delta).report_all(translated);
        let mut expected = error.clone();
        expected.location = DiagnosticLocation::new(span);
        assert_eq!(
            restored.into_vec(),
            vec![expected],
            "inverse translation preserves primary/secondary spans and snippet evidence"
        );
        checked += 1;
    }
    checked
}

/// Independent byte oracle: CRLF ends at its LF, while a lone CR ends itself.
/// Do not use the production physical-line iterator or indexed lookup here.
fn expected_physical_position(source: &str, offset: usize) -> talkbank_model::LineColumn {
    use std::num::NonZeroUsize;
    let mut position = talkbank_model::LineColumn {
        line: NonZeroUsize::MIN,
        column: NonZeroUsize::MIN,
    };
    for (index, byte) in source.bytes().take(offset).enumerate() {
        if byte == b'\n' || (byte == b'\r' && source.as_bytes().get(index + 1) != Some(&b'\n')) {
            position.line = position.line.saturating_add(1);
            position.column = NonZeroUsize::MIN;
        } else {
            position.column = position.column.saturating_add(1);
        }
    }
    position
}

/// Project actual diagnostics to the source slice they identify. Snippets have
/// their own coordinates and must not be guessed from relative text lengths.
fn assert_fragment_projection(observation: &LocatedFindings<'_>) -> (usize, usize) {
    use talkbank_model::Span;
    let mut labeled = 0;
    let mut large_context = 0;
    let source = observation.source;
    for finding in &observation.findings {
        let error = finding.error;
        let span = finding.span;
        let origin = span.start();
        let fragment = finding.fragment;
        if let Some(original_context) = error.context.as_ref() {
            // A confirmed source range permits a fresh, snippet-relative
            // context. Keep the diagnostic's found/expected evidence verbatim;
            // do not confuse this excerpt with any reconstructed old context.
            let excerpt = talkbank_model::ErrorContext::from_source_with_span(
                source,
                origin,
                span.end(),
                original_context.found.clone(),
            )
            .expect("confirmed source range");
            assert_eq!(excerpt.source_text, fragment);
            assert_eq!(excerpt.span, Span::new(0, fragment.len()));
            assert_eq!(excerpt.found, original_context.found);
            let decoded: talkbank_model::ErrorContext = serde_json::from_value(
                serde_json::to_value(&excerpt).expect("source excerpt wire"),
            )
            .expect("decode source excerpt");
            assert_eq!(decoded, excerpt);
        }
        labeled += error.labels.len();
        large_context +=
            usize::from(error.context.as_ref().is_some_and(|context| {
                context.source_text.len() > fragment.len().saturating_mul(2)
            }));
    }
    (labeled, large_context)
}

/// Guards: Native diagnostics retain raw meaning through checked presentation rebasing and
///   rendering
/// Kind: contract
/// Not a type: CompletedFindings admits native diagnostic batches before semantic predicates and
///   lends immutable evidence. The source-bound model keeps admitted syntax separate from explicit
///   recovery, unknown imported provenance and contextual validation policy. LocatedFindings
///   retains exact readable source slices once; real snippet labels, LF/CRLF/CR position policy,
///   JSON contexts and actual plain/ANSI API outputs still require independent byte oracles.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [diagnostic-corpus-isolation]
#[test]
fn spec_diagnostics_preserve_meaning_and_gain_source_coordinates() {
    use talkbank_model::DiagnosticLocation;
    let corpus = ChatCorpus::specification().expect("canonical spec corpus");
    let parser = TreeSitterParser::new().expect("parser");
    let mut rendered_count = 0;
    let mut labeled_count = 0;
    let mut projected_labels = 0;
    let mut projected_large_contexts = 0;
    let mut rebased_diagnostics = 0;
    let mut invalid_contexts = std::collections::BTreeSet::new();
    for fixture in corpus.fixtures() {
        let sink = ErrorCollector::new();
        let _admission = talkbank_transform::parse_validated_with_parser(
            &parser,
            fixture.source(),
            RuleSelection::new(),
            TranscriptName::Anonymous,
            &sink,
        );
        let original = CompletedFindings::observe(sink);
        let located_findings = LocatedFindings::admit(fixture.source(), &original);
        rebased_diagnostics += assert_document_rebasing(&located_findings);
        let (labels, contexts) = assert_fragment_projection(&located_findings);
        projected_labels += labels;
        projected_large_contexts += contexts;
        let index = SourceIndex::new(fixture.source());
        // Source-aware API admission is separate from display enrichment:
        // it must preserve real diagnostic spans, not clamp malformed input.
        for finding in &located_findings.findings {
            let diagnostic = finding.error;
            // Raw snippets have their own coordinate space even before a
            // caller supplies the producing source for display attachment.
            // Collect the whole inventory so one failure does not hide others.
            if let Some(context) = &diagnostic.context
                && context
                    .source_text
                    .get(context.span.start()..context.span.end())
                    .is_none()
            {
                invalid_contexts.insert(format!(
                    "{}: {} context {:?} outside {} UTF-8 bytes",
                    fixture.path().display(),
                    diagnostic.code,
                    context.span,
                    context.source_text.len(),
                ));
            }
            for label in &diagnostic.labels {
                let located = DiagnosticLocation::from_offsets_in_source(
                    label.span.start(),
                    label.span.end(),
                    fixture.source(),
                )
                .unwrap_or_else(|error| {
                    panic!(
                        "{}: {} label must belong to its source: {error:?}",
                        fixture.path().display(),
                        diagnostic.code,
                    )
                });
                assert_eq!(located.span().expect("located diagnostic"), label.span);
                assert!(
                    fixture
                        .source()
                        .get(label.span.start()..label.span.end(),)
                        .is_some(),
                    "label must select complete UTF-8 source bytes"
                );
            }
            let span = finding.span;
            let located = DiagnosticLocation::from_offsets_in_source(
                span.start(),
                span.end(),
                fixture.source(),
            )
            .expect("concrete diagnostic range belongs to its source");
            let point = DiagnosticLocation::from_offset_in_source(span.start(), fixture.source())
                .expect("diagnostic start belongs to its source");
            let (line, column) = index.line_col_of(span.start());
            assert_eq!(located.span().expect("located diagnostic"), span);
            assert_eq!(
                (
                    located.position().map(|p| p.line.get()),
                    located.position().map(|p| p.column.get())
                ),
                (Some(line + 1), Some(column + 1))
            );
            assert_eq!(
                (
                    point.position().map(|p| p.line.get()),
                    point.position().map(|p| p.column.get())
                ),
                (
                    located.position().map(|p| p.line.get()),
                    located.position().map(|p| p.column.get())
                )
            );
            assert_eq!(
                point.span().expect("located diagnostic").start(),
                point.span().expect("located diagnostic").end()
            );
        }
        let end = fixture.source().len();
        let eof = DiagnosticLocation::from_offset_in_source(end, fixture.source())
            .expect("zero-width EOF location is legitimate");
        assert_eq!(eof.span().expect("located diagnostic").start(), end);
        assert_eq!(
            eof.span().expect("located diagnostic").start(),
            eof.span().expect("located diagnostic").end()
        );
        assert!(DiagnosticLocation::from_offset_in_source(end + 1, fixture.source()).is_err());
        assert!(DiagnosticLocation::from_offsets_in_source(1, 0, fixture.source()).is_err());
        assert!(DiagnosticLocation::from_offsets_in_source(0, end + 1, fixture.source()).is_err());
        let rendered: Vec<_> = talkbank_transform::render_text_and_ansi_diagnostics(
            talkbank_model::enhance_errors_with_index(&original, &index),
        )
        .collect();
        assert_eq!(original.len(), rendered.len());
        for (before, report) in original.iter().zip(&rendered) {
            for text in [&report.text, &report.ansi] {
                assert!(
                    text.contains(before.code.as_str()),
                    "diagnostic code lost: {text}"
                );
            }
            let after = &report.error;
            assert_eq!(
                before,
                after.original(),
                "all original evidence remains in absolute coordinates"
            );
            let presentation = match after.presentation() {
                Ok(presentation) => presentation,
                Err(talkbank_model::errors::DiagnosticSourceError::EmptySource)
                    if fixture.source().is_empty() =>
                {
                    assert_eq!(
                        before.location.span(),
                        Some(talkbank_model::Span::new(0, 0))
                    );
                    continue;
                }
                Err(error) => panic!("canonical diagnostic range refused: {error}"),
            };
            assert_eq!(before.labels.len(), presentation.labels().len());
            // Coordinates are bytes, not Unicode scalar or display columns.
            // Count source newlines independently of the indexed lookup.
            let offset = presentation
                .location()
                .span()
                .expect("located diagnostic")
                .start();
            let expected = expected_physical_position(fixture.source(), offset);
            let line = expected.line.get();
            let column = expected.column.get();
            assert_eq!(
                presentation.position().line.get(),
                line,
                "{}",
                fixture.path().display()
            );
            assert_eq!(
                presentation.position().column.get(),
                column,
                "{}",
                fixture.path().display()
            );
            assert_eq!(
                presentation.location().position().map(|p| p.line.get()),
                Some(line),
                "{}",
                fixture.path().display()
            );
            assert_eq!(
                presentation.location().position().map(|p| p.column.get()),
                Some(column),
                "{}",
                fixture.path().display()
            );
            let context = presentation.context();
            assert!(context.first_line() > 0 && context.first_line() <= line);
            assert!(
                context
                    .source_text()
                    .get(context.span().start()..context.span().end())
                    .is_some(),
                "invalid display span: {} {after:?}",
                fixture.path().display()
            );
            for (raw_label, label) in before.labels.iter().zip(presentation.labels()) {
                assert_eq!(
                    label.message(),
                    raw_label.message,
                    "projection must preserve label wording: {}",
                    fixture.path().display()
                );
                assert!(
                    context.source_text().get(label.span().to_range()).is_some(),
                    "invalid display label: {} {after:?}",
                    fixture.path().display()
                );
                labeled_count += 1;
            }
            rendered_count += 1;
        }
    }
    assert!(
        invalid_contexts.is_empty(),
        "raw diagnostic contexts must be snippet-relative:\n{}",
        invalid_contexts.into_iter().collect::<Vec<_>>().join("\n"),
    );
    assert!(
        rendered_count > 0 && labeled_count > 0,
        "specs must witness both primary and labeled diagnostics"
    );
    assert!(
        projected_labels > 0 && projected_large_contexts > 0,
        "specs must witness label rebasing and independently indexed long snippets"
    );
    assert!(
        rebased_diagnostics > 0,
        "specs must exercise document translation"
    );
}

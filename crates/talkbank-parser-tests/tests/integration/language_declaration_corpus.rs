//! Authored language-list recovery retains source and withholds semantic authority.

use talkbank_model::CompletedDiagnostics;
use talkbank_model::model::ReadChatFile;
use talkbank_model::model::{ChatFile, Header, LanguageDeclarationError, TranscriptName};
use talkbank_model::{ChatParser, ErrorCode, ErrorCollector};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_re2c::Re2cParser;
use talkbank_parser_tests::repo_paths::workspace_root;

enum Expected {
    Codes(&'static [&'static str]),
    Rejected,
}

#[derive(Clone, Copy, Debug)]
enum ShortcutDeclaration {
    Bilingual,
    Absent,
    Rejected,
    Repeated,
}

// Test concurrency talkbank-parser-tests-language-declaration-corpus-isolation: independent parser
// models and immutable source inventory. No external mutations or background effects.

// Test state talkbank-parser-tests-language-declaration-corpus-state: authored read-only
// specification bytes supply language and shortcut evidence. Native and decoded models, collectors
// and language contexts are per-call values.

/// Guards: Bilingual shortcuts require the concrete governing tier language
/// Kind: policy
/// Not a type: DeclaredLanguages admits an ordered nonempty declaration, LanguageDeclarationError
///   distinguishes absent, rejected and repeated states, and closed LanguageResolution preserves
///   unresolved shortcuts. Actual parser and validator findings now pass CompletedDiagnostics
///   admission before selective inspection. Two actual E249 shortcut words must toggle eng and spa
///   in both known contexts and issue MissingLanguageContext when no governing tier exists. A valid
///   declaration alone cannot choose that semantic policy.
/// State: [talkbank-parser-tests-language-declaration-corpus-state]
/// Concurrency: [talkbank-parser-tests-language-declaration-corpus-isolation]
#[test]
fn shortcut_resolution_requires_tier_context_even_with_a_valid_declaration() {
    use talkbank_model::alignment::helpers::{WordItem, walk_words};
    use talkbank_model::validation::{GoverningMark, LanguageResolution};

    enum TierContext<'a> {
        Known(&'a talkbank_model::model::LanguageCode, &'static str),
        Absent,
    }

    let source = talkbank_parser_tests::repo_paths::spec_example(
        "rules/E249/bare-shortcuts-toggle-in-both-declared-language-contexts.cha",
    );
    let source = source.as_str();
    let tree = TreeSitterParser::new().expect("parser");
    let native = Re2cParser::new();
    fn check_context(parser: &impl ChatParser, source: &str) {
        let parsing = ErrorCollector::new();
        let file = parser
            .parse_chat_file(source, 0, &parsing)
            .into_option()
            .expect("authored bilingual file");
        assert!(
            CompletedDiagnostics::admit(parsing.into_vec())
                .expect("native operation completed")
                .diagnostics()
                .is_empty()
        );
        let decoded: ChatFile = talkbank_parser_tests::test_error::json_import(
            &serde_json::to_string(&file).expect("wire"),
        )
        .expect("decoded model");
        for round_trip in
            talkbank_parser_tests::test_error::RoundTripFile::both(&file, Some(&decoded))
        {
            let document = round_trip.view();
            let codes: Vec<_> = document
                .language_declaration()
                .expect("admitted declaration")
                .iter()
                .cloned()
                .collect();
            assert_eq!(codes.len(), 2);
            let mut observed = 0;
            for utterance in document.utterances() {
                walk_words(&utterance.main.content.content, None, &mut |item| {
                    let word = match item {
                        WordItem::Word(word) => word,
                        WordItem::ReplacedWord(replaced) => &replaced.word,
                        WordItem::Separator(_) => return,
                    };
                    if !matches!(
                        word.language_marker().cloned(),
                        Some(talkbank_model::WordLanguageMarker::Shortcut)
                    ) {
                        return;
                    }
                    observed += 1;
                    let mark = GoverningMark::of(word, None);
                    for context in [
                        TierContext::Known(&codes[0], "spa"),
                        TierContext::Known(&codes[1], "eng"),
                        TierContext::Absent,
                    ] {
                        let tier = match context {
                            TierContext::Known(language, _) => Some(language),
                            TierContext::Absent => None,
                        };
                        let outcome = mark.resolve(tier, &codes);
                        match context {
                            TierContext::Known(_, expected) => {
                                let LanguageResolution::Single(language) = outcome.resolution
                                else {
                                    panic!("bilingual shortcut must resolve");
                                };
                                assert_eq!(language.as_str(), expected);
                                assert!(outcome.diagnostics.is_empty());
                            }
                            TierContext::Absent => {
                                assert_eq!(outcome.resolution, LanguageResolution::Unresolved);
                                assert_eq!(outcome.diagnostics.len(), 1);
                                assert_eq!(
                                    outcome.diagnostics[0].code,
                                    ErrorCode::MissingLanguageContext
                                );
                            }
                        }
                    }
                });
            }
            assert_eq!(observed, 2, "both authored shortcuts must be exercised");
        }
    }
    check_context(&tree, source);
    check_context(&native, source);
}

/// Guards: Unavailable declarations retain shortcuts without extra resolution cascades
/// Kind: policy
/// Not a type: DeclaredLanguages admits an ordered nonempty declaration, LanguageDeclarationError
///   distinguishes absent, rejected and repeated states, and closed LanguageResolution preserves
///   unresolved shortcuts. Actual parser and validator findings now pass CompletedDiagnostics
///   admission before selective inspection. Bilingual, absent, rejected and repeated source headers
///   must survive parser and JSON lowering with exactly the two missing-context findings only for
///   the absent declaration. These external bytes exercise the policy selecting resolution
///   evidence.
/// State: [talkbank-parser-tests-language-declaration-corpus-state]
/// Concurrency: [talkbank-parser-tests-language-declaration-corpus-isolation]
#[test]
fn shortcuts_preserve_unavailable_declaration_without_diagnostic_cascades() {
    let bilingual = talkbank_parser_tests::repo_paths::spec_example(
        "rules/E249/bare-shortcuts-toggle-in-both-declared-language-contexts.cha",
    );
    let bilingual = bilingual.as_str();
    let absent = talkbank_parser_tests::repo_paths::spec_example(
        "rules/E249/delete-the-language-declaration-from-the-bilingual-control.cha",
    );
    let absent = absent.as_str();
    let rejected_example =
        talkbank_parser_tests::repo_paths::spec_example("rules/E507/tab-and-nothing.cha");
    let rejected = rejected_example
        .lines()
        .find(|line| line.starts_with("@Languages:"))
        .expect("authored rejected header");
    let header = bilingual
        .lines()
        .find(|line| line.starts_with("@Languages:"))
        .expect("authored declaration");
    let tree = TreeSitterParser::new().expect("parser");
    let native = Re2cParser::new();
    for scenario in [
        ShortcutDeclaration::Bilingual,
        ShortcutDeclaration::Absent,
        ShortcutDeclaration::Rejected,
        ShortcutDeclaration::Repeated,
    ] {
        let source = match scenario {
            ShortcutDeclaration::Bilingual => bilingual.to_owned(),
            ShortcutDeclaration::Absent => absent.to_owned(),
            ShortcutDeclaration::Rejected => bilingual.replacen(header, rejected, 1),
            ShortcutDeclaration::Repeated => {
                bilingual.replacen(header, &format!("{header}\n{header}"), 1)
            }
        };
        fn check_shortcuts(parser: &impl ChatParser, source: &str, scenario: ShortcutDeclaration) {
            let parsing = ErrorCollector::new();
            let file = parser
                .parse_chat_file(source, 0, &parsing)
                .into_option()
                .expect("file");
            drop(
                CompletedDiagnostics::admit(parsing.into_vec())
                    .expect("native operation completed"),
            );
            // A declaration that did not parse has no import.
            let decoded = talkbank_parser_tests::test_error::json_import_unless_recovered(
                &serde_json::to_string(&file).expect("wire"),
            )
            .expect("model JSON");
            for round_trip in
                talkbank_parser_tests::test_error::RoundTripFile::both(&file, decoded.as_ref())
            {
                let document = round_trip.view();
                let declaration = document.language_declaration();
                match scenario {
                    ShortcutDeclaration::Bilingual => {
                        assert_eq!(declaration.expect("admitted").iter().count(), 2);
                    }
                    ShortcutDeclaration::Absent => {
                        assert_eq!(declaration, Err(LanguageDeclarationError::Absent))
                    }
                    ShortcutDeclaration::Rejected => {
                        assert_eq!(declaration, Err(LanguageDeclarationError::Rejected))
                    }
                    ShortcutDeclaration::Repeated => {
                        assert_eq!(declaration, Err(LanguageDeclarationError::Repeated))
                    }
                }
                let mut shortcuts = 0;
                for line in document.lines() {
                    if let talkbank_model::model::Line::Utterance(utterance) = line {
                        use talkbank_model::alignment::helpers::{WordItem, walk_words};
                        walk_words(&utterance.main.content.content, None, &mut |item| {
                            let word = match item {
                                WordItem::Word(word) => word,
                                WordItem::ReplacedWord(replaced) => &replaced.word,
                                WordItem::Separator(_) => return,
                            };
                            if matches!(
                                word.language_marker().cloned(),
                                Some(talkbank_model::WordLanguageMarker::Shortcut)
                            ) {
                                shortcuts += 1;
                            }
                        });
                    }
                }
                assert_eq!(
                    shortcuts, 2,
                    "both authored shortcuts must survive recovery"
                );
                let findings = ErrorCollector::new();
                round_trip.report_copy(
                    talkbank_model::validation::ReportCoverage::new(
                        talkbank_model::RuleSelection::new(),
                        talkbank_model::validation::AlignmentValidation::Structure,
                    ),
                    &findings,
                    TranscriptName::Anonymous,
                );
                let findings = CompletedDiagnostics::admit(findings.into_vec())
                    .expect("native operation completed")
                    .into_diagnostics();
                let shortcut_errors = findings
                    .iter()
                    .filter(|error| error.code == ErrorCode::MissingLanguageContext)
                    .count();
                let expected = match scenario {
                    ShortcutDeclaration::Absent => 2,
                    ShortcutDeclaration::Bilingual
                    | ShortcutDeclaration::Rejected
                    | ShortcutDeclaration::Repeated => 0,
                };
                assert_eq!(
                    shortcut_errors,
                    expected,
                    "{} {scenario:?}: {findings:?}",
                    parser.parser_name()
                );
                match scenario {
                    ShortcutDeclaration::Bilingual => assert!(findings.is_empty(), "{findings:?}"),
                    ShortcutDeclaration::Absent
                    | ShortcutDeclaration::Rejected
                    | ShortcutDeclaration::Repeated => {
                        assert!(
                            !findings.is_empty(),
                            "unavailable declaration must remain invalid"
                        );
                    }
                }
            }
        }
        check_shortcuts(&tree, &source, scenario);
        check_shortcuts(&native, &source, scenario);
    }
}

fn check(parser: &impl ChatParser, source: &str, expected: &Expected) {
    let diagnostics = ErrorCollector::new();
    let file = parser
        .parse_chat_file(source, 0, &diagnostics)
        .into_option()
        .expect("retained file");
    let wire = serde_json::to_value(&file).expect("wire");
    assert!(
        wire.get("languages").is_none(),
        "no independently forgeable language cache"
    );
    // A declaration that did not parse has no import.
    let decoded =
        talkbank_parser_tests::test_error::json_import_unless_recovered(&wire.to_string())
            .expect("model JSON");
    for round_trip in
        talkbank_parser_tests::test_error::RoundTripFile::both(&file, decoded.as_ref())
    {
        let document = round_trip.view();
        match expected {
            Expected::Codes(expected) => {
                let actual: Vec<_> = document
                    .language_declaration()
                    .expect("admitted")
                    .iter()
                    .map(|code| code.as_str())
                    .collect();
                assert_eq!(&actual, expected, "{}", parser.parser_name());
            }
            Expected::Rejected => {
                assert_eq!(
                    document.language_declaration(),
                    Err(LanguageDeclarationError::Rejected),
                    "{}: {source:?}",
                    parser.parser_name()
                );
                let raw = document
                    .headers()
                    .find_map(|header| {
                        let Header::UnparsedLanguages(raw) = header else {
                            return None;
                        };
                        Some(raw)
                    })
                    .expect("typed rejected source");
                let original = source
                    .split(['\r', '\n'])
                    .find(|line| line.starts_with("@Languages:"))
                    .expect("authored header");
                assert_eq!(
                    raw.source().trim_end_matches(['\r', '\n']),
                    original.trim_end_matches(['\r', '\n'])
                );
                assert!(
                    document
                        .unvalidated_text()
                        .into_unvalidated_string()
                        .contains(raw.source().trim_end_matches(['\r', '\n']))
                );
                assert!(
                    source.contains(raw.source()),
                    "raw source is observed, never reconstructed"
                );
                let context_errors = ErrorCollector::new();
                let context =
                    document.validate_headers_only(&context_errors, TranscriptName::Anonymous);
                drop(
                    CompletedDiagnostics::admit(context_errors.into_vec())
                        .expect("native operation completed"),
                );
                assert_eq!(
                    context.shared().language_declaration(),
                    Err(LanguageDeclarationError::Rejected)
                );
                let findings = ErrorCollector::new();
                round_trip.report_copy(
                    talkbank_model::validation::ReportCoverage::new(
                        talkbank_model::RuleSelection::new(),
                        talkbank_model::validation::AlignmentValidation::Structure,
                    ),
                    &findings,
                    TranscriptName::Anonymous,
                );
                let findings = CompletedDiagnostics::admit(findings.into_vec())
                    .expect("native operation completed")
                    .into_diagnostics();
                assert!(findings.iter().any(|e| matches!(
                    e.code,
                    ErrorCode::EmptyLanguagesHeader | ErrorCode::UnparsableContent
                )));
                assert!(
                    !findings
                        .iter()
                        .any(|e| e.code == ErrorCode::MissingRequiredHeader)
                );
                assert!(
                    !findings
                        .iter()
                        .any(|e| e.code == ErrorCode::InvalidLanguageCode)
                );
            }
        }
    }
    let diagnostics =
        CompletedDiagnostics::admit(diagnostics.into_vec()).expect("native operation completed");
    if matches!(expected, Expected::Rejected) {
        assert!(
            diagnostics
                .diagnostics()
                .iter()
                .any(|finding| finding.is_error()),
            "{}",
            parser.parser_name()
        );
    }
}

/// Guards: Malformed language declarations retain source and withhold semantic authority
/// Kind: wire
/// Not a type: DeclaredLanguages admits an ordered nonempty declaration, LanguageDeclarationError
///   distinguishes absent, rejected and repeated states, and closed LanguageResolution preserves
///   unresolved shortcuts. Actual parser and validator findings now pass CompletedDiagnostics
///   admission before selective inspection. Seven E507 and E316 specimens across LF CRLF and CR
///   require exact raw header retention, derived unavailable context and absence of
///   fabricated-language diagnostic cascades through each native parser and JSON.
/// State: [talkbank-parser-tests-language-declaration-corpus-state]
/// Concurrency: [talkbank-parser-tests-language-declaration-corpus-isolation]
#[test]
fn authored_language_declarations_preserve_rejection_through_both_parsers_and_json() {
    let tree = TreeSitterParser::new().expect("parser");
    let native = Re2cParser::new();
    let example = talkbank_parser_tests::repo_paths::spec_example;
    for (chat, expected) in [
        (
            example("rules/E507/one-language.cha"),
            Expected::Codes(&["eng"]),
        ),
        (
            example("rules/E507/two-languages.cha"),
            Expected::Codes(&["eng", "spa"]),
        ),
        (
            example("rules/E507/tab-and-nothing.cha"),
            Expected::Rejected,
        ),
        (example("rules/E507/spaces-only.cha"), Expected::Rejected),
        (example("rules/E507/tab-only.cha"), Expected::Rejected),
        (
            example("rules/E316/replace-a-language-list-comma-with-a-semicolon.cha"),
            Expected::Rejected,
        ),
        (
            example("rules/E316/duplicate-a-language-list-comma.cha"),
            Expected::Rejected,
        ),
    ] {
        for ending in ["\n", "\r\n", "\r"] {
            let source = chat.replace('\n', ending);
            check(&tree, &source, &expected);
            check(&native, &source, &expected);
        }
    }
}

/// Guards: repeated language declarations refuse regardless of their ordering.
/// Kind: policy
/// Not a type: Typed language entries can occur in competing headers, so declaration admission must reject either concrete ordering before a semantic reader selects a winner.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn duplicate_language_declarations_have_no_order_dependent_winner() {
    let source = std::fs::read_to_string(
        workspace_root().join("corpus/reference/core/headers-metadata.cha"),
    )
    .expect("reference");
    let tree = TreeSitterParser::new().expect("parser");
    let native = Re2cParser::new();
    let header = source
        .lines()
        .find(|line| line.starts_with("@Languages:"))
        .expect("reference declaration");
    let example = talkbank_parser_tests::repo_paths::spec_example(
        "rules/E316/duplicate-a-language-list-comma.cha",
    );
    let rejected = example
        .lines()
        .find(|line| line.starts_with("@Languages:"))
        .expect("rejected declaration");
    for repeated in [
        format!("{header}\n{rejected}"),
        format!("{rejected}\n{header}"),
    ] {
        let source = source.replacen(header, &repeated, 1);
        fn check_duplicate(parser: &impl ChatParser, source: &str) {
            let errors = ErrorCollector::new();
            let file = parser
                .parse_chat_file(source, 0, &errors)
                .into_option()
                .expect("file");
            assert_eq!(
                file.language_declaration(),
                Err(LanguageDeclarationError::Repeated)
            );
            // The rejected declaration keeps the model from the rewrite, and
            // its JSON from import, naming the header.
            let refusal = talkbank_model::validation::ValidChatFile::from_json(
                &serde_json::to_string(&file).expect("wire"),
                talkbank_model::model::TranscriptName::Anonymous,
            )
            .expect_err("a rejected @Languages is not error-free");
            assert!(refusal.to_string().contains("(@Languages) did not parse"));
        }
        check_duplicate(&tree, &source);
        check_duplicate(&native, &source);
    }
    // The rewrite itself refuses a repeated declaration that did parse: the
    // admitted reference, edited to hold its declaration twice, is left as
    // it was.
    let mut repeated =
        talkbank_parser_tests::test_error::strict_parse(tree.parse_chat_file(&source))
            .expect("reference parses")
            .into_editable();
    let position = repeated
        .lines()
        .iter()
        .position(|line| {
            matches!(line, talkbank_model::Line::Header(header)
                if matches!(header.as_ref(), Header::Languages { .. }))
        })
        .expect("reference declaration");
    let declaration = repeated.lines()[position].clone();
    repeated
        .document_mut()
        .lines_mut()
        .insert(position, declaration);
    let before = repeated.clone();
    assert_eq!(
        talkbank_transform::fix_s::rewrite_whole_utterance_language_switches(&mut repeated),
        Err(LanguageDeclarationError::Repeated)
    );
    assert_eq!(repeated.document(), before.document(), "refusal is atomic");
}

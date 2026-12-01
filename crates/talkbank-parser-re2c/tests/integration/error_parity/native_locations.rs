//! Native diagnostic locations are a wire contract, not cross-backend identity.

use talkbank_model::{
    ChatParser, CompletedDiagnostics, ErrorCode, ErrorCollector, ParseOutcome, Span,
};

/// Guards: Header separator diagnostics retain their complete original line
/// Kind: wire
/// Not a type: The admitted specification population and private `SpecCorpus` construction
///   carry admitted names, examples and rule selection. Native parse findings remain associated
///   with the invocation until completion. `CompletedDiagnostics` excludes intrinsic producer
///   failures before any filtered rule comparison. Consuming the actual file line transfers its
///   main tier without cloning.  Authored space missing-tab nonbreaking-space missing-colon and
///   valid multiword-header cases must report the selected native extent across transports.
/// State: [spec-examples-reference]
/// Concurrency: [spec-examples-once]
#[test]
fn header_separator_findings_keep_their_source_line_across_transports() {
    use crate::fixture_utils::LineEnding;

    #[derive(Clone, Copy, Debug)]
    enum Separator {
        MissingTab,
        Valid,
        MissingColon,
    }
    #[derive(Clone, Copy, Debug)]
    enum Api {
        File,
        Header,
    }
    let parser = talkbank_parser_re2c::Re2cParser::new();
    let mut failures = Vec::new();
    for (title, header, separator) in [
        (
            "rules/E303/space-after-the-colon.cha",
            "@Situation: at home",
            Separator::MissingTab,
        ),
        (
            "rules/E303/nothing-between-the-colon-and-the-value.cha",
            "@Comment:note",
            Separator::MissingTab,
        ),
        (
            "rules/E303/a-single-tab-after-the-colon.cha",
            "@Situation:\tat home",
            Separator::Valid,
        ),
        (
            "rules/E303/colon-at-the-end-of-the-line.cha",
            "@Comment:",
            Separator::MissingTab,
        ),
        (
            "rules/E303/a-nonbreaking-space-cannot-replace-the-header-tab.cha",
            "@Comment:\u{a0}a note",
            Separator::MissingTab,
        ),
        (
            "rules/E303/a-multiword-header-name-with-its-required-tab.cha",
            "@Recording Quality:\t4",
            Separator::Valid,
        ),
        (
            "rules/E303/delete-only-the-tab-after-a-multiword-header-name.cha",
            "@Recording Quality:4",
            Separator::MissingTab,
        ),
        (
            "rules/E303/deleting-the-colon-does-not-make-the-retained-tab-missing.cha",
            "@Recording Quality\t4",
            Separator::MissingColon,
        ),
        (
            "rules/E303/a-multiword-free-text-header-with-its-required-tab.cha",
            "@Tape Location:\tsegment one",
            Separator::Valid,
        ),
        (
            "rules/E303/deleting-the-tab-in-a-multiword-free-text-header.cha",
            "@Tape Location:segment one",
            Separator::MissingTab,
        ),
    ] {
        let authored = talkbank_parser_tests::repo_paths::SpecExamplePath::new(title).read();
        assert!(authored.lines().any(|line| line == header));
        for ending in LineEnding::ALL {
            for origin in [0, "Préface café\n".len()] {
                for api in [Api::File, Api::Header] {
                    let source = match api {
                        Api::File => ending.apply(&authored),
                        Api::Header => ending.apply(header),
                    };
                    let errors = ErrorCollector::new();
                    let parsed = match api {
                        Api::File => parser.parse_chat_file(&source, origin, &errors).map(|_| ()),
                        Api::Header => parser.parse_header(&source, origin, &errors).map(|_| ()),
                    };
                    let completed = CompletedDiagnostics::admit(errors.into_vec())
                        .expect("completed native parse");
                    let diagnostics = completed.diagnostics();
                    if matches!(separator, Separator::Valid)
                        && (!matches!(parsed, ParseOutcome::Parsed(())) || !diagnostics.is_empty())
                    {
                        failures.push(format!("{title}/{ending:?}/{origin}/{api:?}: valid control {parsed:?}, {diagnostics:?}"));
                    }
                    let expected = match separator {
                        Separator::MissingTab => {
                            let start = origin + source.find(header).unwrap();
                            vec![Some(Span::new(start, start + header.len()))]
                        }
                        Separator::Valid | Separator::MissingColon => vec![],
                    };
                    let actual: Vec<_> = diagnostics
                        .iter()
                        .filter(|diagnostic| diagnostic.code == ErrorCode::SyntaxError)
                        .map(|diagnostic| diagnostic.location.span())
                        .collect();
                    if actual != expected {
                        failures.push(format!("{title}/{ending:?}/{origin}/{api:?}: expected {expected:?}, got {actual:?}"));
                    }
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Recovery preserves the written scope without inventing a retrace marker.
/// Serialization and diagnostic retention are separate external contracts.
/// Guards: Unannotated group recovery retains written contents and errors through the file
///   API, and the utterance and main-tier fragments refuse the recovered value while still
///   reporting its errors (each returned it as parsed until 2026-11-27)
/// Kind: contract
/// Not a type: The admitted specification population and private `SpecCorpus` construction
///   carry admitted names, examples and rule selection. Native parse findings remain associated
///   with the invocation until completion. `CompletedDiagnostics` excludes intrinsic producer
///   failures before any filtered rule comparison. Consuming the actual file line transfers its
///   main tier without cloning.  Nested and unannotated authored groups must preserve serialized
///   content while distinguishing actual missing-required-element findings through three APIs.
/// State: [spec-examples-reference]
/// Concurrency: [spec-examples-once]
#[test]
fn unannotated_groups_preserve_content_and_errors() {
    use talkbank_model::model::WriteChat;

    #[derive(Clone, Copy, Debug)]
    enum Api {
        File,
        Utterance,
        Main,
    }

    let parser = talkbank_parser_re2c::Re2cParser::new();
    enum Contents {
        Authored,
        MissingRequired,
    }
    for (source, expected) in [
        (
            include_str!("../../../../../spec/rules/E342/an-angle-group-with-no-annotation.cha"),
            Contents::MissingRequired,
        ),
        (
            include_str!(
                "../../../../../spec/rules/E342/each-nested-scope-has-its-own-annotation.cha"
            ),
            Contents::Authored,
        ),
        (
            include_str!(
                "../../../../../spec/rules/E342/delete-only-the-inner-scope-annotation.cha"
            ),
            Contents::MissingRequired,
        ),
    ] {
        let main_source = source.lines().find(|line| line.starts_with('*')).unwrap();
        for origin in [0, "Préface café\n".len()] {
            for api in [Api::File, Api::Utterance, Api::Main] {
                let sink = ErrorCollector::new();
                let main = match api {
                    Api::File => {
                        let ParseOutcome::Parsed(file) =
                            parser.parse_chat_file(source, origin, &sink)
                        else {
                            panic!("expected retained file content");
                        };
                        file.lines()
                            .iter()
                            .find_map(|line| match line {
                                talkbank_model::Line::Record(record) => {
                                    panic!("a test fixture holds a file record: {record:?}")
                                }
                                talkbank_model::Line::Unreadable(line) => panic!(
                                    "a test fixture holds an unreadable line: {:?}",
                                    line.bytes()
                                ),
                                talkbank_model::Line::Utterance(utterance) => {
                                    Some(utterance.tiers().main.clone())
                                }
                                talkbank_model::Line::Header(_) => None,
                            })
                            .unwrap()
                    }
                    // A recovered utterance fragment is refused, never
                    // returned as parsed; its errors are still reported.
                    Api::Utterance => match (
                        parser.parse_utterance(main_source, origin, &sink),
                        &expected,
                    ) {
                        (ParseOutcome::Parsed(utterance), Contents::Authored) => {
                            utterance.into_tiers().main
                        }
                        (ParseOutcome::Rejected, Contents::MissingRequired) => {
                            let diagnostics = sink.into_vec();
                            assert!(
                                diagnostics
                                    .iter()
                                    .any(|error| error.code == ErrorCode::MissingRequiredElement),
                                "{main_source}: {diagnostics:?}"
                            );
                            continue;
                        }
                        (outcome, _) => {
                            panic!("{main_source}: unexpected utterance outcome {outcome:?}")
                        }
                    },
                    // So is a recovered main-tier fragment.
                    Api::Main => match (
                        parser.parse_main_tier(main_source, origin, &sink),
                        &expected,
                    ) {
                        (ParseOutcome::Parsed(main), Contents::Authored) => main,
                        (ParseOutcome::Rejected, Contents::MissingRequired) => {
                            let diagnostics = sink.into_vec();
                            assert!(
                                diagnostics
                                    .iter()
                                    .any(|error| error.code == ErrorCode::MissingRequiredElement),
                                "{main_source}: {diagnostics:?}"
                            );
                            continue;
                        }
                        (outcome, _) => {
                            panic!("{main_source}: unexpected main-tier outcome {outcome:?}")
                        }
                    },
                };
                let completed =
                    CompletedDiagnostics::admit(sink.into_vec()).expect("completed native parse");
                let diagnostics = completed.diagnostics();
                if matches!(expected, Contents::Authored) {
                    assert!(diagnostics.is_empty(), "legal control: {diagnostics:?}");
                }
                assert_eq!(
                    diagnostics
                        .iter()
                        .any(|error| error.code == ErrorCode::MissingRequiredElement),
                    matches!(expected, Contents::MissingRequired),
                    "{main_source} {api:?}: {diagnostics:?}"
                );
                assert_eq!(
                    main.to_chat_string().trim_end(),
                    main_source,
                    "{main_source} {api:?}: preserve written scope and contents"
                );
            }
        }
    }
}

/// Existing authored faults retain truthful token/line locations under every
/// supported line ending and a nonzero UTF-8 caller origin.
/// Guards: File recovery findings retain their original lexer regions
/// Kind: wire
/// Not a type: The admitted specification population and private `SpecCorpus` construction
///   carry admitted names, examples and rule selection. Native parse findings remain associated
///   with the invocation until completion. `CompletedDiagnostics` excludes intrinsic producer
///   failures before any filtered rule comparison. Consuming the actual file line transfers its
///   main tier without cloning. Leading-zero bullets, curly quotes, misplaced linkers and
///   orphan dependent lines must retain exact authored regions and multiplicity.
/// State: [spec-examples-reference]
/// Concurrency: [spec-examples-once]
#[test]
fn file_recovery_diagnostics_use_their_original_lexer_regions() {
    use talkbank_parser_tests::repo_paths::SpecExamplePath;
    let parser = talkbank_parser_re2c::Re2cParser::new();
    let mut failures = Vec::new();
    let mut measured = 0;
    for (example, code, needle, count) in [
        (
            SpecExamplePath::new("rules/E748/start-with-a-leading-zero.cha"),
            ErrorCode::LeadingZeroBulletTime,
            "\u{15}012_200\u{15}",
            1,
        ),
        (
            SpecExamplePath::new("rules/E748/end-with-a-leading-zero.cha"),
            ErrorCode::LeadingZeroBulletTime,
            "\u{15}100_0120\u{15}",
            1,
        ),
        (
            SpecExamplePath::new("rules/E748/both-with-leading-zeros.cha"),
            ErrorCode::LeadingZeroBulletTime,
            "\u{15}012_0200\u{15}",
            2,
        ),
        (
            SpecExamplePath::new("rules/E256/a-curly-apostrophe-in-a-word.cha"),
            ErrorCode::IllegalCurlyQuote,
            "’",
            1,
        ),
        (
            SpecExamplePath::new("rules/E766/quotation-linker-mid-utterance.cha"),
            ErrorCode::LinkerNotUtteranceInitial,
            "+\"",
            1,
        ),
        (
            SpecExamplePath::new("rules/E766/linker-after-a-word.cha"),
            ErrorCode::LinkerNotUtteranceInitial,
            "++",
            1,
        ),
        (
            SpecExamplePath::new("rules/E766/overlap-linker-mid-utterance.cha"),
            ErrorCode::LinkerNotUtteranceInitial,
            "+<",
            1,
        ),
        (
            SpecExamplePath::new("rules/E342/an-angle-group-with-no-annotation.cha"),
            ErrorCode::MissingRequiredElement,
            "*PAR:\t<I don't> &-uh I know xxx .\n",
            1,
        ),
        (
            SpecExamplePath::new("rules/E404/dependent-tier-before-any-utterance.cha"),
            ErrorCode::UnparsableLine,
            "%mor:\tco|hello .\n",
            1,
        ),
    ] {
        let authored = example.read();
        let name = example.name();
        for ending in ["\n", "\r\n", "\r"] {
            let source = talkbank_parser_tests::line_ending::re_ended(&authored, ending);
            let needle = talkbank_parser_tests::line_ending::re_ended(needle, ending);
            assert_eq!(
                source.match_indices(&needle).count(),
                1,
                "unique authored region: {name}"
            );
            let base = source.find(&needle).unwrap();
            let region = base..base + needle.len();
            for origin in [0, "Préface café\n".len()] {
                let sink = ErrorCollector::new();
                assert!(matches!(
                    parser.parse_chat_file(&source, origin, &sink),
                    ParseOutcome::Parsed(_)
                ));
                let completed =
                    CompletedDiagnostics::admit(sink.into_vec()).expect("completed native parse");
                let actual: Vec<_> = completed
                    .diagnostics()
                    .iter()
                    .filter(|error| error.code == code)
                    .map(|error| error.location.span().expect("located diagnostic"))
                    .collect();
                let expected = vec![Span::new(origin + region.start, origin + region.end); count];
                if actual != expected {
                    failures.push(format!("{name} ending {ending:?} origin {origin}: expected {expected:?}, got {actual:?}"));
                }
                measured += 1;
            }
        }
    }
    for (example, code) in [
        (
            SpecExamplePath::new("rules/E748/bare-zero-control.cha"),
            ErrorCode::LeadingZeroBulletTime,
        ),
        (
            SpecExamplePath::new("rules/E256/a-legal-shortening-before-a-character-mutation.cha"),
            ErrorCode::IllegalCurlyQuote,
        ),
        (
            SpecExamplePath::new(
                "rules/E342/a-media-status-supplies-the-field-introduced-by-its-comma.cha",
            ),
            ErrorCode::MissingRequiredElement,
        ),
    ] {
        let authored = example.read();
        let name = example.name();
        for ending in ["\n", "\r\n", "\r"] {
            let source = talkbank_parser_tests::line_ending::re_ended(&authored, ending);
            for origin in [0, "Préface café\n".len()] {
                let sink = ErrorCollector::new();
                assert!(matches!(
                    parser.parse_chat_file(&source, origin, &sink),
                    ParseOutcome::Parsed(_)
                ));
                let completed =
                    CompletedDiagnostics::admit(sink.into_vec()).expect("completed native parse");
                assert!(
                    completed
                        .diagnostics()
                        .iter()
                        .all(|error| error.code != code),
                    "legal control {name}"
                );
                measured += 1;
            }
        }
    }
    assert_eq!(measured, 72);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Leading and trailing carets belong to a word and receive the placement
/// diagnostic; the lexer must not manufacture a second, marker-only word.
/// Guards: Syllable pause edges retain placement without empty words
/// Kind: contract
/// Not a type: The admitted specification population and private `SpecCorpus` construction
///   carry admitted names, examples and rule selection. Native parse findings remain associated
///   with the invocation until completion. `CompletedDiagnostics` excludes intrinsic producer
///   failures before any filtered rule comparison. Consuming the actual file line transfers its
///   main tier without cloning.  Authored leading trailing and internal carets must produce E252
///   only where required and must avoid a fabricated E209 empty word.
/// State: [spec-examples-reference]
/// Concurrency: [spec-examples-once]
#[test]
fn syllable_pause_edges_report_placement_without_empty_words() {
    use talkbank_model::model::TranscriptName;

    enum Expected {
        PlacementError,
        Legal,
    }

    let parser = talkbank_parser_re2c::Re2cParser::new();
    for (index, expected) in [
        (
            "rules/E252/a-leading-syllable-pause-marker-is-invalid.cha",
            Expected::PlacementError,
        ),
        (
            "rules/E252/a-trailing-syllable-pause-marker-is-invalid.cha",
            Expected::PlacementError,
        ),
        (
            "rules/E252/a-pause-between-two-syllabic-parts-is-legal.cha",
            Expected::Legal,
        ),
    ] {
        let example = talkbank_parser_tests::repo_paths::SpecExamplePath::new(index).read();
        for ending in crate::fixture_utils::LineEnding::ALL {
            let source = ending.apply(&example);
            let errors = ErrorCollector::new();
            let ParseOutcome::Parsed(mut file) = parser.parse_chat_file(&source, 0, &errors) else {
                panic!("expected parsed syllable-pause example {index}");
            };
            file.report(
                talkbank_model::validation::ReportCoverage::complete(),
                &errors,
                TranscriptName::Anonymous,
            );
            let completed = CompletedDiagnostics::admit(errors.into_vec())
                .expect("completed native validation");
            let diagnostics = completed.diagnostics();
            match expected {
                Expected::PlacementError => {
                    assert!(
                        diagnostics
                            .iter()
                            .any(|error| error.code.as_str() == "E252"),
                        "example {index} {ending:?}: {diagnostics:?}"
                    );
                    assert!(
                        !diagnostics
                            .iter()
                            .any(|error| error.code.as_str() == "E209"),
                        "example {index} {ending:?}: spurious empty word: {diagnostics:?}"
                    );
                }
                Expected::Legal => assert!(
                    diagnostics.is_empty(),
                    "legal example {index} {ending:?}: {diagnostics:?}"
                ),
            }
        }
    }
}

//! Strict header lexemes win equal-length ties; longer malformed values stay whole.

use talkbank_parser::TreeSitterParser;
use talkbank_parser::generated_views::{
    AsRawNode, DateContentsNode, SourceSelectedMember, TimeDurationContentsNode, date_contents,
    time_duration_contents,
};
use talkbank_parser_tests::repo_paths::workspace_root;

#[derive(Debug, PartialEq, Eq)]
enum HeaderToken {
    StrictDate,
    GenericDate,
    StrictTime,
    GenericTime,
}

// Test concurrency talkbank-parser-tests-header-admission-corpus-isolation: each test owns its
// parser, native source owner and consumed parse product. Source artifacts are read-only and every
// field comparison borrows its producing source.

// Test state talkbank-parser-tests-header-admission-corpus-state: immutable reference/spec files
// supply actual native lexical and recovery behavior. Source-bound nodes, model/findings and
// strict-admission products are locally retained in memory; no mutable files, cache or subprocess
// is required.

/// Guards: Header lexical priority preserves strict ties and complete longer generic tokens
/// Kind: contract
/// Not a type: Generated source-bound parent and choice types retain native header domains, and
///   consuming strict admission uses the same actual model/findings instead of reparsing. Readable
///   range admission retains explicit Error and Missing slot states. Actual date/time reference and
///   malformed-value specs must select exact strict/generic typed alternatives spanning the entire
///   parent payload.
/// State: [talkbank-parser-tests-header-admission-corpus-state]
/// Concurrency: [talkbank-parser-tests-header-admission-corpus-isolation]
#[test]
fn reference_and_spec_header_tokens_preserve_whole_value_selection() {
    use HeaderToken::{GenericDate, GenericTime, StrictDate, StrictTime};
    let parser = TreeSitterParser::new().expect("parser");
    for (path, expected) in [
        (
            "corpus/reference/core/headers-metadata.cha",
            vec![(StrictDate, "28-JUL-2001")],
        ),
        (
            "corpus/reference/core/headers-time-and-types.cha",
            vec![(StrictTime, "8:30:31"), (StrictTime, "17:30-18:00")],
        ),
        (
            "spec/rules/E541/hours-with-milliseconds.cha",
            vec![(GenericTime, "01:23:45.678")],
        ),
        (
            "spec/rules/E518/letter-after-date.cha",
            vec![(GenericDate, "01-JAN-2024x")],
        ),
    ] {
        let source = std::fs::read_to_string(workspace_root().join(path)).expect("canonical input");
        let parsed = parser.parse_source(&source).expect("source owner");
        assert!(!parsed.root_node().node().has_error(), "{path}");
        let mut observed = Vec::new();
        for node in parsed.root().expect("source-bound root").descendants() {
            let node = node.expect("readable native descendant");
            let (kind, value) = if let Some(date) = node.typed::<DateContentsNode>() {
                let mut cursor = date.raw_node().walk();
                let view = date_contents::SourceView::of(date, &mut cursor).expect("date body");
                match view.body() {
                    date_contents::Choice0::Alternative0(value) => (StrictDate, value),
                    date_contents::Choice0::Alternative1(value) => (GenericDate, value),
                    date_contents::Choice0::Absent => panic!("expected date token"),
                }
            } else if let Some(time) = node.typed::<TimeDurationContentsNode>() {
                let mut cursor = time.raw_node().walk();
                let view =
                    time_duration_contents::SourceView::of(time, &mut cursor).expect("time body");
                match view.body() {
                    time_duration_contents::Choice0::Alternative0(value) => (StrictTime, value),
                    time_duration_contents::Choice0::Alternative1(value) => (GenericTime, value),
                    time_duration_contents::Choice0::Absent => panic!("expected time token"),
                }
            } else {
                continue;
            };
            let SourceSelectedMember::Present(value) = value else {
                panic!("expected written header value: {value:?}");
            };
            assert_eq!(
                value.raw_node().byte_range(),
                node.raw_node().byte_range(),
                "{path}"
            );
            observed.push((kind, value.text()));
        }
        assert_eq!(observed, expected, "{path}");
    }
}

/// Guards: ID language lists retain selected code order for every actual participant ID
/// Kind: contract
/// Not a type: Generated source-bound parent and choice types retain native header domains, and
///   consuming strict admission uses the same actual model/findings instead of reparsing. Readable
///   range admission retains explicit Error and Missing slot states. English/Spanish reference and
///   E519 controls must expose each native language code, preserve list order and witness the exact
///   ID population.
/// State: [talkbank-parser-tests-header-admission-corpus-state]
/// Concurrency: [talkbank-parser-tests-header-admission-corpus-isolation]
#[test]
fn reference_id_languages_retain_structured_list_selection() {
    use talkbank_model::ErrorCollector;
    use talkbank_parser::generated_views::{IdLanguagesNode, LanguageCodeNode};
    let parser = TreeSitterParser::new().expect("parser");
    for (reference, expected, expected_ids) in [
        (
            "corpus/reference/core/basic-conversation.cha",
            vec!["eng"],
            2,
        ),
        (
            "corpus/reference/edge-cases/multi-language.cha",
            vec!["eng", "spa"],
            2,
        ),
        (
            "corpus/reference/languages/spa-conversation.cha",
            vec!["spa", "eng"],
            2,
        ),
        (
            "spec/rules/E519/two-id-languages-no-space.cha",
            vec!["eng", "spa"],
            1,
        ),
        (
            "spec/rules/E519/empty-items-in-id-list.cha",
            vec!["eng", "spa"],
            1,
        ),
    ] {
        let source =
            std::fs::read_to_string(workspace_root().join(reference)).expect("reference source");
        let errors = ErrorCollector::new();
        let (_, parsed) = parser.parse_chat_file_with_source(&source, &errors);
        let parsed = parsed.expect("source owner");
        let mut ids = 0;
        for node in parsed.root().expect("root").descendants() {
            let node = node.expect("reference source range");
            let Some(languages) = node.typed::<IdLanguagesNode>() else {
                continue;
            };
            let codes: Vec<_> = languages
                .descendants()
                .map(|node| node.expect("language source range"))
                .filter_map(|node| node.typed::<LanguageCodeNode>())
                .map(|code| code.text())
                .collect();
            assert_eq!(
                codes, expected,
                "{reference}: preserve grammar-selected code order, not an opaque fallback"
            );
            ids += 1;
        }
        assert_eq!(
            ids, expected_ids,
            "{reference}: every participant ID must be witnessed"
        );
    }
}

/// What parsing one authored `@Participants` example must produce. A clean
/// list and a recovered one are different outcomes, so a case cannot claim
/// recovered faults and admitted declarations at once, nor recovery with no
/// fault.
#[derive(Clone, Copy)]
enum ParticipantListOutcome {
    /// The list parses with no ERROR item and admits these
    /// `(speaker, role)` declarations, in order.
    Clean(&'static [(&'static str, &'static str)]),
    /// Recovery keeps this many ERROR items and admits no declaration.
    Recovered { faults: std::num::NonZeroUsize },
}

impl ParticipantListOutcome {
    /// How many ERROR items the recovered list keeps.
    fn faults(self) -> usize {
        match self {
            Self::Clean(_) => 0,
            Self::Recovered { faults } => faults.get(),
        }
    }

    /// The declarations the list admits.
    fn admitted(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Clean(admitted) => admitted,
            Self::Recovered { .. } => &[],
        }
    }
}

/// A readable carrier can still contain recovery: range admission is not validity.
/// Guards: Participant repeat recovery retains ERROR bytes and refuses damaged declarations
/// Kind: contract
/// Not a type: Generated source-bound parent and choice types retain native header domains, and
///   consuming strict admission uses the same actual model/findings instead of reparsing. Readable
///   range admission retains explicit Error and Missing slot states. E506 legal/comma cases must
///   retain the exact readable error range, admit only the valid CHI declaration and reject the
///   damaged actual parse product.
/// State: [talkbank-parser-tests-header-admission-corpus-state]
/// Concurrency: [talkbank-parser-tests-header-admission-corpus-isolation]
#[test]
fn participant_recovery_repeat_preserves_source_without_admitting_a_damaged_list() {
    use talkbank_model::{ErrorCode, ErrorCollector, model::Header};
    use talkbank_parser::generated_views::{AsRawNode, ParticipantsContentsNode, Placement};
    use talkbank_parser_tests::test_error::strict_parse;

    let parser = TreeSitterParser::new().expect("parser");
    let cases = [
        (
            "rules/E506/one-participant.cha",
            ParticipantListOutcome::Clean(&[("CHI", "Target_Child")]),
        ),
        (
            "rules/E506/doubled-comma-in-participants.cha",
            ParticipantListOutcome::Recovered {
                faults: std::num::NonZeroUsize::MIN,
            },
        ),
    ];
    for (example, outcome) in cases {
        let source = talkbank_parser_tests::repo_paths::spec_example(example);
        let errors = ErrorCollector::new();
        let (file, parsed) = parser.parse_chat_file_with_source(&source, &errors);
        let parsed = parsed.expect("source owner survives recovery");
        let mut contents_count = 0;
        let mut recovery_ranges = Vec::new();
        for node in parsed.root().expect("root").descendants() {
            let node = node.expect("source range");
            let Some(contents) = node.typed::<ParticipantsContentsNode>() else {
                continue;
            };
            contents_count += 1;
            let mut cursor = contents.raw_node().walk();
            let view = talkbank_parser::generated_views::participants_contents::SourceView::of(
                contents,
                &mut cursor,
            )
            .expect("list placement");
            for &(child, placement) in view.walk().children() {
                if let Placement::Listed(_) = placement {
                    assert_eq!(child.text(), ",");
                    recovery_ranges.push(child.raw_node().byte_range());
                }
            }
        }
        assert_eq!(contents_count, 1, "{example}: real list carrier");
        assert_eq!(recovery_ranges.len(), outcome.faults());
        let actual: Vec<_> = file
            .headers()
            .filter_map(|header| {
                let Header::Participants { entries } = header else {
                    return None;
                };
                Some(entries)
            })
            .flatten()
            .map(|entry| {
                (
                    entry.speaker_code.as_str(),
                    entry
                        .role()
                        .expect("complete authored declaration")
                        .as_str(),
                )
            })
            .collect();
        assert_eq!(
            actual,
            outcome.admitted(),
            "only an admitted declaration supplies identities"
        );
        let diagnostics = errors.into_vec();
        match outcome {
            ParticipantListOutcome::Clean(_) => {
                assert!(diagnostics.is_empty(), "{diagnostics:?}");
            }
            ParticipantListOutcome::Recovered { .. } => {
                assert!(
                    file.headers()
                        .any(|header| matches!(header, Header::UnparsedParticipants(raw)
                if source.contains(raw.source())))
                );
                for range in recovery_ranges {
                    assert!(
                        diagnostics.iter().any(|error| {
                            error.code == ErrorCode::EmptyParticipantsHeader
                                && error.location.span().expect("located diagnostic").start()
                                    == range.start
                                && error.location.span().expect("located diagnostic").end()
                                    == range.end
                        }),
                        "list recovery reports its actual source range: {diagnostics:?}"
                    );
                }
            }
        }
        let product = talkbank_model::ParseProduct::Built { file, diagnostics };
        assert_eq!(
            strict_parse(product).is_ok(),
            matches!(outcome, ParticipantListOutcome::Clean(_))
        );
    }
}

/// Empty source is an authored syntax fault, not permission to invent a declaration.
/// Guards: Empty Participants headers retain a real Missing speaker slot and its source point
/// Kind: contract
/// Not a type: Generated source-bound parent and choice types retain native header domains, and
///   consuming strict admission uses the same actual model/findings instead of reparsing. Readable
///   range admission retains explicit Error and Missing slot states. The E506 empty source must
///   have one zero-width missing speaker and source-bound diagnostics, with no fabricated
///   declaration or EmptyParticipantCode cascade.
/// State: [talkbank-parser-tests-header-admission-corpus-state]
/// Concurrency: [talkbank-parser-tests-header-admission-corpus-isolation]
#[test]
fn participant_recovery_empty_header_retains_without_invented_entries() {
    use talkbank_model::{ErrorCode, ErrorCollector, model::Header};
    use talkbank_parser::generated_views::{AsRawNode, ParticipantNode, SourceMember};
    use talkbank_parser_tests::test_error::strict_parse;

    let source =
        talkbank_parser_tests::repo_paths::spec_example("rules/E506/empty-participants-header.cha");
    let parser = TreeSitterParser::new().expect("parser");
    let errors = ErrorCollector::new();
    let (file, parsed) = parser.parse_chat_file_with_source(&source, &errors);
    let parsed = parsed.expect("source owner");
    assert!(parsed.root_node().node().has_error());
    assert!(file.headers().all(|header| {
        let Header::Participants { entries } = header else {
            return true;
        };
        entries.is_empty()
    }));
    let diagnostics = errors.into_vec();
    let mut missing_speakers = 0;
    for node in parsed.root().expect("root").descendants() {
        let node = node.expect("source range");
        let Some(participant) = node.typed::<ParticipantNode>() else {
            continue;
        };
        let mut cursor = participant.raw_node().walk();
        let view =
            talkbank_parser::generated_views::participant::SourceView::of(participant, &mut cursor)
                .expect("entry placement");
        let SourceMember::Missing(missing) = view.body().code() else {
            panic!("the authored empty header carries a MISSING speaker");
        };
        let range = missing.raw_node().byte_range();
        assert!(range.is_empty(), "missing token is a source point");
        assert!(
            diagnostics.iter().any(|error| {
                error.code == ErrorCode::MissingRequiredElement
                    && error.location.span().expect("located diagnostic").start() == range.start
                    && error.location.span().expect("located diagnostic").end() == range.end
            }),
            "missing speaker retains its diagnostic point: {diagnostics:?}"
        );
        missing_speakers += 1;
    }
    assert_eq!(
        missing_speakers, 1,
        "real participant recovery must execute"
    );
    assert!(
        diagnostics
            .iter()
            .all(|error| error.code != ErrorCode::EmptyParticipantCode)
    );
    for error in &diagnostics {
        let span = error.location.span().expect("located diagnostic");
        assert!(
            source.get(span.start()..span.end()).is_some(),
            "diagnostic stays inside its real source: {error:?}"
        );
    }
    assert!(strict_parse(talkbank_model::ParseProduct::Built { file, diagnostics }).is_err());
}

/// Guards: a structural header fragment (`@UTF8`, `@Begin`, `@End`, `@New Episode`, `@Blank`)
///   is admitted on both backends as written with at most one line ending, and refused with an
///   error on both when irregular whitespace surrounds it. Tree-sitter's fragment once trimmed
///   its input before recognizing these, so `" @UTF8\t"` lowered silently to `@UTF8`.
/// Kind: boundary
/// Not a type: the input is caller text; which surrounding bytes a header line may carry is a
///   whitespace rule over that text, decided at run time.
/// State: none, literal inputs and in-memory collectors.
/// Concurrency: none.
#[test]
fn structural_header_fragments_admit_no_irregular_whitespace() {
    use talkbank_model::model::Header;
    use talkbank_model::{ChatParser, ErrorCollector, ParseOutcome};
    type Backend<'a> = &'a dyn Fn(&str, &ErrorCollector) -> ParseOutcome<Header>;
    let tree_sitter = TreeSitterParser::new().expect("parser");
    let re2c = talkbank_parser_re2c::Re2cParser::new();
    let parse = |parser: Backend<'_>, input: &str| {
        let errors = ErrorCollector::new();
        let outcome = parser(input, &errors);
        (outcome, errors.into_vec())
    };
    let backends: [(&str, Backend<'_>); 2] = [
        ("tree-sitter", &|input, errors| {
            ChatParser::parse_header(&tree_sitter, input, 0, errors)
        }),
        ("re2c", &|input, errors| {
            ChatParser::parse_header(&re2c, input, 0, errors)
        }),
    ];
    for (name, backend) in backends {
        for (header, expected) in [
            ("@UTF8", Header::Utf8),
            ("@Begin", Header::Begin),
            ("@End", Header::End),
            ("@New Episode", Header::NewEpisode),
            ("@Blank", Header::Blank),
        ] {
            for ending in ["", "\n", "\r\n"] {
                let input = format!("{header}{ending}");
                let (outcome, found) = parse(backend, &input);
                assert_eq!(
                    outcome,
                    ParseOutcome::Parsed(expected.clone()),
                    "{name} {input:?}"
                );
                assert!(found.is_empty(), "{name} {input:?}: {found:?}");
            }
            for input in [
                format!(" {header}\n"),
                format!("{header} \n"),
                format!("{header}\t\n"),
            ] {
                let (outcome, found) = parse(backend, &input);
                assert_eq!(outcome, ParseOutcome::Rejected, "{name} {input:?}");
                assert!(
                    found.iter().any(talkbank_model::ParseError::is_error),
                    "{name} {input:?}: {found:?}"
                );
            }
        }
    }
}

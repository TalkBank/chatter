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

//! Verdict agreement for the independent parser backends.
//!
//! Both backends must detect an error in each authored invalid example.
//! Parsing and validation retain their own findings. Warnings and tool
//! failures cannot establish input rejection.
//!
//! The former named diagnostic-set baseline admitted silent invalid input and
//! rejected acceptable generic errors. It no longer controls acceptance. Dated
//! observations remain in the parity report and Git history.
//!
//! This finite file-level check is not specification completeness or fragment
//! API acceptance. Isolated-fault controls remain necessary: an unrelated error
//! in a multi-fault example can conceal a missing detection.

mod contextual_fragments;
mod empty_containers;
mod fragments;
mod header_population;
mod model;
mod native_locations;
mod remaining_fragments;
mod spec_corpus;
mod tier_population;

use talkbank_model::{CompletedDiagnostics, ErrorCollector};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::gate::{listing, report};

use crate::fixture_utils::LineEnding;
use model::{CaseReport, Detection};
use spec_corpus::{RejectionCase, SpecCorpus, load_spec_corpus};

/// Consume one invalid authored claim, running each whole-file parser once.
fn observe_rejection(
    case: RejectionCase<'_>,
    ending: LineEnding,
    parser: &TreeSitterParser,
) -> Result<(), String> {
    let case = case.example();
    let input = case.input.with_line_ending(ending);
    let tree_sitter = input.measure_with(|input, errors| {
        talkbank_model::ParseOutcome::parsed(parser.parse_chat_file_streaming(input, errors))
    });
    let re2c = input.measure_with(talkbank_parser_re2c::parser::parse_chat_file_to_model);
    let report = match (tree_sitter, re2c) {
        (Ok(tree_sitter), Ok(re2c)) => CaseReport {
            label: case.label.clone(),
            tree_sitter,
            re2c,
        },
        (Err(primary), Err(native)) => {
            return Err(format!(
                "{}: tree-sitter {primary}; re2c {native}",
                case.label
            ));
        }
        (Err(error), Ok(_)) => return Err(format!("{}: tree-sitter {error}", case.label)),
        (Ok(_), Err(error)) => return Err(format!("{}: re2c {error}", case.label)),
    };
    match report.detection() {
        Detection::BothRejected => Ok(()),
        Detection::BothAccepted => Err(format!(
            "both accepted a claim of invalidity: {}",
            report.detail()
        )),
        Detection::Disagreement {
            rejected_by,
            finding,
        } => Err(format!(
            "{}; only {rejected_by} rejects, with {} at {:?}",
            report.detail(),
            finding.diagnostic().code,
            finding.diagnostic().location
        )),
        Detection::ToolFailure { backend, finding } => Err(format!(
            "{}: {backend} tool failure {} at {:?}",
            report.label, finding.code, finding.location
        )),
    }
}

/// Produce the complete failure inventory and its verdict in the same pass.
fn audit() -> Result<String, String> {
    let corpus = load_spec_corpus()?;
    let mut summaries = Vec::new();
    let mut refusals = Vec::new();
    for ending in LineEnding::ALL {
        // Keep every transport variant's complete inventory, even if an
        // earlier variant fails. A later success cannot erase that refusal.
        match audit_variant(corpus, ending) {
            Ok(summary) => summaries.push(summary),
            Err(refusal) => refusals.push(refusal),
        }
    }
    if refusals.is_empty() {
        Ok(summaries.join("\n"))
    } else {
        Err(refusals.join("\n"))
    }
}

fn audit_variant(corpus: &SpecCorpus, ending: LineEnding) -> Result<String, String> {
    let parser = TreeSitterParser::new()
        .map_err(|error| format!("cannot load the CHAT grammar: {error}"))?;
    let mut cases = corpus.rejection_cases();
    let first = cases.next().ok_or("no authored invalid examples")?;
    let mut rejected = 0;
    let mut failures = Vec::new();
    for case in std::iter::once(first).chain(cases) {
        match observe_rejection(case, ending, &parser) {
            Ok(()) => rejected += 1,
            Err(reason) => failures.push(reason),
        }
    }
    let summary = format!(
        "{ending:?}: {rejected} authored invalid examples rejected by both; {} failures",
        failures.len(),
    );
    if failures.is_empty() {
        Ok(summary)
    } else {
        Err(report(vec![
            listing(
                "AUTHORED INVALID EXAMPLES WITHOUT TWO COMPLETED REJECTIONS",
                &failures,
            ),
            format!("Measured: {summary}"),
        ]))
    }
}

// Test state spec-examples-reference: committed reference bytes and the committed specification
// examples, admitted once, supply the input; parsers and diagnostic collectors are in memory and
// local to the test, and no child process or mutable external resource is used.

// Test concurrency spec-examples-once: a OnceLock admits the committed specification examples
// (and any measurement plan) once; parsers, models, mutations and findings are local to each test.

/// Survives: independent implementations must reach the same verdict.
/// Guards: Both backends reject every authored example claimed invalid.
/// Kind: contract
/// Not a type: A rejection case carries its authored invalidity, exact bytes, name and rule
///   profile. Success is issued only when both native invocations produce completed rejection.
///   Only the independent grammars and validation can determine that verdict for these bytes.
/// State: [spec-examples-reference]
/// Concurrency: [spec-examples-once]
#[test]
fn backends_reject_each_invalid_authored_example() -> Result<(), String> {
    println!("ok  backend verdict agreement: {}", audit()?);
    Ok(())
}

/// Surviving behavior: lexer locations and fragment rebasing must agree with
/// the source spec; the type system cannot decide which byte is the comma.
/// Guards: Participant recovery retains entries and the original comma location; the recovered
///   header fragment is refused while its diagnostic keeps the caller's coordinates
/// Kind: wire
/// Not a type: The admitted specification population and private `SpecCorpus` construction
///   carry admitted names, examples and rule selection. Native parse findings remain associated
///   with the invocation until completion.  Multiline participant bytes and an authored trailing
///   comma must select the expected native model and document coordinates.
/// State: [spec-examples-reference]
/// Concurrency: [spec-examples-once]
#[test]
fn participants_recovery_preserves_entries_and_fragment_locations() {
    use talkbank_model::model::Header;
    use talkbank_model::{ChatParser, ErrorCode, ParseOutcome};
    // The same token-state parser handles legal continuations and malformed
    // separators. Exercise its fragment route with the committed reference;
    // the reference comparison covers the full-file route separately.
    let reference = include_str!("../../../../corpus/reference/core/multiline-continuation.cha");
    let start = reference.find("@Participants:").unwrap();
    let end = start + reference[start..].find("@ID:").unwrap();
    let ts = talkbank_parser::TreeSitterParser::new().unwrap();
    let re2c = talkbank_parser_re2c::Re2cParser::new();
    for line_ending in ["\n", "\r\n", "\r"] {
        let header = reference[start..end].replace('\n', line_ending);
        let ts_errors = ErrorCollector::new();
        let re2c_errors = ErrorCollector::new();
        let ParseOutcome::Parsed(ts_header) =
            ChatParser::parse_header(&ts, &header, start, &ts_errors)
        else {
            panic!("valid reference participant header must parse");
        };
        let ParseOutcome::Parsed(re2c_header) = re2c.parse_header(&header, start, &re2c_errors)
        else {
            panic!("re2c must retain valid multiline participants");
        };
        assert!(ts_errors.into_vec().is_empty(), "{line_ending:?}");
        assert!(re2c_errors.into_vec().is_empty(), "{line_ending:?}");
        assert!(
            talkbank_model::SemanticEq::semantic_eq(&ts_header, &re2c_header),
            "{line_ending:?}"
        );
        let Header::Participants { entries } = re2c_header else {
            panic!("participant header kind must be retained");
        };
        assert_eq!(entries.len(), 3);
    }
    let source = talkbank_parser_tests::repo_paths::spec_example("rules/E550/trailing-comma.cha");
    let header = source
        .lines()
        .find(|line| line.starts_with("@Participants:"))
        .unwrap();
    let offset = source.find(header).unwrap();
    let comma = offset + header.rfind(',').unwrap();
    let parser = talkbank_parser_re2c::Re2cParser::new();
    // The recovered header fragment is refused; its diagnostic is still
    // placed at the comma, in the caller's coordinates.
    let errors = ErrorCollector::new();
    assert!(parser.parse_header(header, offset, &errors).is_rejected());
    // The whole-file parse retains the rejected participant source.
    let file_errors = ErrorCollector::new();
    let ParseOutcome::Parsed(file) = parser.parse_chat_file(&source, 0, &file_errors) else {
        panic!("the document parses leniently");
    };
    let raw = file
        .lines()
        .iter()
        .find_map(|line| match line {
            talkbank_model::Line::Header(line) => {
                if let Header::UnparsedParticipants(raw) = line.header() {
                    Some(raw)
                } else {
                    None
                }
            }
            talkbank_model::Line::Utterance(_)
            | talkbank_model::Line::Unreadable(_)
            | talkbank_model::Line::Record(_) => None,
        })
        .expect("trailing-comma recovery must retain rejected participant source");
    assert_eq!(raw.source().trim_end_matches(['\r', '\n']), header);
    let completed =
        CompletedDiagnostics::admit(errors.into_vec()).expect("completed participant recovery");
    let diagnostic = completed
        .diagnostics()
        .iter()
        .find(|error| error.code == ErrorCode::TrailingCommaInParticipants)
        .unwrap();
    assert_eq!(
        diagnostic.location.span().expect("located diagnostic"),
        talkbank_model::Span::new(comma, comma + 1)
    );
}

/// Separator admission is independent of whether the malformed tier has content.
/// Guards: Malformed tier prefixes retain whole original line diagnostics
/// Kind: wire
/// Not a type: The admitted specification population and private `SpecCorpus` construction
///   carry admitted names, examples and rule selection. Native parse findings remain associated
///   with the invocation until completion.  A missing separator in authored dependent lines must
///   retain preceding content and report its exact lexer-owned extent.
/// State: [spec-examples-reference]
/// Concurrency: [spec-examples-once]
#[test]
fn malformed_tier_prefixes_report_the_complete_source_line() {
    use talkbank_model::{ChatParser, ErrorCode, ParseOutcome, Span};
    let page = talkbank_parser_tests::example_claims::ExampleDirectory::rule(
        ErrorCode::MalformedTierHeader,
    )
    .unwrap();
    let parser = talkbank_parser_re2c::Re2cParser::new();
    for row in page.examples() {
        let source = row.read().unwrap();
        let source = source.as_str();
        let line = source.lines().find(|line| line.starts_with('%')).unwrap();
        let start = source.find(line).unwrap();
        let errors = ErrorCollector::new();
        let ParseOutcome::Parsed(file) = parser.parse_chat_file(source, 0, &errors) else {
            panic!("tier recovery must retain the preceding utterance");
        };
        assert_eq!(file.utterances().count(), 1);
        let completed = CompletedDiagnostics::admit(errors.into_vec())
            .expect("completed malformed tier recovery");
        let spans: Vec<_> = completed
            .diagnostics()
            .iter()
            .filter(|error| error.code == ErrorCode::MalformedTierHeader)
            .map(|error| error.location.span().expect("located diagnostic"))
            .collect();
        // The canonical parser rejects these through E316. re2c owns a
        // lexer-level malformed-header token and retains E602 honestly.
        match row.claim().invalidates() {
            true => assert_eq!(spans, vec![Span::new(start, start + line.len())]),
            false => assert!(spans.is_empty()),
        }
    }
}

/// Report the grammar-owned opening token, without imitating CST recovery.
/// Guards: Glued replacements report their grammar owned opening token
/// Kind: wire
/// Not a type: The admitted specification population and private `SpecCorpus` construction
///   carry admitted names, examples and rule selection. Native parse findings remain associated
///   with the invocation until completion.  The authored spaced and glued replacement bytes must
///   distinguish legal attachment from the offending two-byte opener.
/// State: none; the two examples are compiled in with `include_str!`
/// Concurrency: none
#[test]
fn glued_replacement_reports_its_own_opening_token() {
    use talkbank_model::{ChatParser, ErrorCode, Span};
    /// Whether the replacement is written with a space before its bracket.
    enum Attachment {
        Glued,
        Separated,
    }
    let re2c = talkbank_parser_re2c::Re2cParser::new();
    fn diagnostics(parser: &impl ChatParser, source: &str) -> Vec<(String, Span)> {
        let errors = ErrorCollector::new();
        let _ = parser.parse_chat_file(source, 0, &errors);
        let completed =
            CompletedDiagnostics::admit(errors.into_vec()).expect("completed replacement recovery");
        let mut result: Vec<_> = completed
            .diagnostics()
            .iter()
            .filter(|error| {
                matches!(
                    error.code,
                    ErrorCode::UnparsableContent | ErrorCode::ContentAnnotationParseError
                )
            })
            .map(|error| {
                (
                    error.code.to_string(),
                    error.location.span().expect("located diagnostic"),
                )
            })
            .collect();
        result.sort_by(|a, b| a.0.cmp(&b.0));
        result
    }
    for (source, attachment) in [
        (
            include_str!("../../../../spec/rules/E375/a-replacement-glued-to-its-word.cha"),
            Attachment::Glued,
        ),
        (
            include_str!("../../../../spec/rules/E375/a-replacement-separated-from-its-word.cha"),
            Attachment::Separated,
        ),
    ] {
        let expected = match attachment {
            Attachment::Separated => Vec::new(),
            Attachment::Glued => {
                let start = source.find("[: foo]").expect("authored replacement opener");
                vec![(
                    ErrorCode::ContentAnnotationParseError.to_string(),
                    Span::new(start, start + 2),
                )]
            }
        };
        assert_eq!(diagnostics(&re2c, source), expected);
    }
}

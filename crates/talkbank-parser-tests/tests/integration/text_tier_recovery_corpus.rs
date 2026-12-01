//! Native rejected text keeps tier identity as a marker and reaches no writer.

use talkbank_model::ReadChatFile as _;
use talkbank_model::model::DependentTier;
use talkbank_model::{ChatParser, ErrorCode, ErrorCollector, WriteChat};

/// The byte offset at which each fixture is parsed, so located spans are
/// checked against an origin other than zero.
const ORIGIN: usize = 13;

/// The media-bullet delimiter (U+0015) that an unreadable body's one E316
/// points at.
const NAK: &str = "\u{15}";

// Test concurrency talkbank-parser-tests-text-tier-recovery-corpus-isolation: each backend run
// owns its parser and diagnostics. Comparison keys borrow only from completed owners held for the
// comparison.

// Test state talkbank-parser-tests-text-tier-recovery-corpus-state: committed spec bytes are read-
// only. Candidate newline transports, native peer models, JSON imports and rejected validation
// owners are local. No external mutable resources are used.

/// Guards: Unreadable text retains identity, is refused an editable model naming its tier, and
///   rejects JSON import
/// Kind: wire
/// Not a type: Completed diagnostics classify the actual parse before semantic assertions. The
///   native model consumes into its RecoveredParse refusal and lends that same
///   document for recovery inspection. Admitted repair controls carry
///   clean parse proof, and borrowed FindingKey retains code, closed severity, optional geometry
///   and message without Debug-string projection. Authored malformed COM and xnote examples under
///   LF, CRLF and CR must retain one NAK finding, marker source geometry, a refused JSON import
///   and refusal until label-matched clean replacement.
/// State: [talkbank-parser-tests-text-tier-recovery-corpus-state]
/// Concurrency: [talkbank-parser-tests-text-tier-recovery-corpus-isolation]
#[test]
fn native_text_recovery_is_removed_by_redaction_and_replaced_by_label() {
    let required =
        |name: &str| talkbank_parser_tests::repo_paths::spec_example(&format!("rules/E316/{name}"));
    let parser = talkbank_parser_re2c::Re2cParser::new();
    // Required named pairs cannot silently disappear when new specs are appended.
    for (label, rejected, control) in [
        (
            "com",
            required("malformed-media-syntax-in-com-text-is-marked-unreadable.cha"),
            required("closed-media-syntax-in-com-text-is-read-as-text.cha"),
        ),
        (
            "xnote",
            required("malformed-media-syntax-in-xnote-text-is-marked-unreadable.cha"),
            required("closed-media-syntax-in-xnote-text-is-read-as-text.cha"),
        ),
    ] {
        for ending in ["\n", "\r\n", "\r"] {
            let source = rejected.replace('\n', ending);
            let errors = ErrorCollector::new();
            let file = parser
                .parse_chat_file(&source, ORIGIN, &errors)
                .into_option()
                .unwrap();
            // Exactly one E316, at the NAK that does not begin a media
            // bullet, and no traversal error beside it.
            let completed = talkbank_model::CompletedDiagnostics::admit(errors.into_vec())
                .expect("text recovery parsing completes");
            let findings = completed.diagnostics();
            let unreadable: Vec<_> = findings
                .iter()
                .filter(|error| error.code == ErrorCode::UnparsableContent)
                .collect();
            let [unreadable] = unreadable.as_slice() else {
                panic!("one E316 for one unreadable body: {findings:?}");
            };
            let span = unreadable.location.span().expect("located E316");
            assert_eq!(&source[span.start() - ORIGIN..span.end() - ORIGIN], NAK);
            assert!(
                findings
                    .iter()
                    .all(|error| error.code != ErrorCode::TreeParsingError)
            );
            let findings = ErrorCollector::new();
            let repaired = parser
                .parse_chat_file(&control.replace('\n', ending), ORIGIN, &findings)
                .into_option()
                .unwrap();
            let repaired =
                talkbank_model::ErrorFreeChatFile::admit(talkbank_model::ParseProduct::Built {
                    file: repaired,
                    diagnostics: findings.into_vec(),
                })
                .expect("authored repair control admits");
            {
                let review = file
                    .clone()
                    .review_with_policy(
                        talkbank_model::RuleSelection::new(),
                        talkbank_model::model::TranscriptName::Anonymous,
                    )
                    .expect("recovery model validation completes");
                assert!(
                    review
                        .diagnostics()
                        .iter()
                        .all(|error| error.code != ErrorCode::UnparsableContent),
                    "the parse reports unreadable source once"
                );
                let refusal = file
                    .into_editable()
                    .expect_err("recovery has no editable model");
                assert_eq!(refusal.recovered().label(), format!("%{label}"));
                let document = refusal.file();
                let mut utterance = document.utterances().next().unwrap().clone();
                let [entry] = utterance.dependent_tiers.as_slice() else {
                    panic!("expected one unreadable text marker");
                };
                let DependentTier::UnreadableText(marker) = &entry.tier else {
                    panic!("rejected text must not become parsed content");
                };
                assert_eq!(marker.label(), label);
                // The marker is located at the whole tier line in the parse.
                let span = marker.location().span().expect("located marker");
                assert!(
                    source[span.start() - ORIGIN..span.end() - ORIGIN]
                        .starts_with(&format!("%{label}:"))
                );
                // The marker keeps no body, so the model writes no line for
                // it and no rejected text survives.
                let written = document.unvalidated_text().into_unvalidated_string();
                assert!(!written.contains("1000X2000"));
                assert!(!written.lines().any(|line| line.starts_with('%')));
                // No writer receives the model, and its JSON is refused on
                // import, naming the tier.
                let refusal = talkbank_model::validation::ValidChatFile::from_json(
                    &(serde_json::to_value(document).unwrap()).to_string(),
                    talkbank_model::model::TranscriptName::Anonymous,
                )
                .expect_err("an unreadable text tier is not error-free");
                assert!(
                    refusal
                        .to_string()
                        .contains(&format!("(%{label}) did not parse"))
                );
                let tier = repaired.utterances().next().unwrap().dependent_tiers[0]
                    .tier
                    .clone();
                talkbank_transform::dependent_tiers::replace_or_add_tier(
                    &mut utterance.edit_tiers().dependent_tiers,
                    tier,
                );
                assert_eq!(utterance.dependent_tiers.len(), 1);
                assert_eq!(utterance.dependent_tiers[0].kind(), label);
                assert!(!utterance.to_chat_string().contains("1000X2000"));
                assert!(utterance.to_chat_string().contains("1000_2000"));
            }
        }
    }
}

/// The two backends lower an unreadable free-text body identically: equal
/// models (the same marker in the same slot) and an equal multiset of
/// diagnostics, parse and validation alike, on `%com`, `%eng` and a
/// user-defined `%x` tier, for a malformed bullet and a lone NAK.
/// Guards: Peer parsers preserve identical unreadable text evidence
/// Kind: contract
/// Not a type: Completed diagnostics classify the actual parse before semantic assertions. Each
///   native or decoded model consumes into its owning ValidationFailure and lends that same
///   document for recovery inspection, avoiding clone-to-validate. Admitted repair controls carry
///   clean parse proof, and borrowed FindingKey retains code, closed severity, optional geometry
///   and message without Debug-string projection. COM, ENG and xmod bodies with malformed bullet
///   syntax or a lone NAK must yield the same model and diagnostic multiset, exact NAK span and no
///   repeated E316 during validation.
/// State: [talkbank-parser-tests-text-tier-recovery-corpus-state]
/// Concurrency: [talkbank-parser-tests-text-tier-recovery-corpus-isolation]
#[test]
fn unreadable_text_bodies_agree_across_backends() {
    use talkbank_model::model::TranscriptName;
    use talkbank_model::{ParseError, ParseProduct, SemanticEq};
    #[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
    enum FindingSeverity {
        Error,
        Warning,
    }

    #[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
    struct FindingKey<'a> {
        code: &'static str,
        severity: FindingSeverity,
        range: Option<(usize, usize)>,
        message: &'a str,
    }

    fn sorted(diagnostics: &[ParseError]) -> Vec<FindingKey<'_>> {
        let mut keys: Vec<_> = diagnostics
            .iter()
            .map(|diagnostic| FindingKey {
                code: diagnostic.code.as_str(),
                severity: match diagnostic.severity() {
                    talkbank_model::Severity::Error => FindingSeverity::Error,
                    talkbank_model::Severity::Warning => FindingSeverity::Warning,
                },
                range: diagnostic
                    .location
                    .span()
                    .map(|span| (span.start(), span.end())),
                message: &diagnostic.message,
            })
            .collect();
        keys.sort();
        keys
    }
    let tree_sitter = talkbank_parser::TreeSitterParser::new().expect("grammar");
    let re2c = talkbank_parser_re2c::Re2cParser::new();
    for label in ["com", "eng", "xmod"] {
        for body in ["before \u{15}1000X2000\u{15} after", "\u{15} oops"] {
            let source = format!(
                "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Target_Child\n\
                 @ID:\teng|corpus|CHI|||||Target_Child|||\n*CHI:\thello .\n\
                 %{label}:\t{body}\n@End\n"
            );
            let lowered = [
                ParseProduct::parse(&tree_sitter, &source),
                ParseProduct::parse(&re2c, &source),
            ]
            .map(|product| match product {
                ParseProduct::Built { file, diagnostics } => (
                    file,
                    talkbank_model::CompletedDiagnostics::admit(diagnostics)
                        .expect("native text parse completes"),
                ),
                ParseProduct::Unbuildable { diagnostics } => {
                    panic!("{label} {body:?} unbuildable: {diagnostics:?}")
                }
            });
            let [(ts_file, ts_completed), (re_file, re_completed)] = &lowered;
            let ts_parse = ts_completed.diagnostics();
            let re_parse = re_completed.diagnostics();
            assert!(
                ts_file.semantic_eq(re_file),
                "{label} {body:?}: models differ"
            );
            assert_eq!(sorted(ts_parse), sorted(re_parse), "{label} {body:?}");
            // Exactly one E316, at the first NAK, and no E330.
            let nak = source.find(NAK).expect("a NAK");
            assert_eq!(ts_parse.len(), 1, "{label} {body:?}: {ts_parse:?}");
            assert_eq!(ts_parse[0].code, ErrorCode::UnparsableContent);
            assert_eq!(
                ts_parse[0].location.span(),
                Some(talkbank_model::Span::new(nak, nak + NAK.len()))
            );
            let marker = ts_file
                .utterances()
                .flat_map(|utterance| &utterance.dependent_tiers)
                .find_map(|entry| {
                    let DependentTier::UnreadableText(marker) = &entry.tier else {
                        return None;
                    };
                    Some(marker)
                })
                .expect("the marker");
            assert_eq!(marker.label(), label);
            let validation = [ts_file, re_file].map(|file| {
                let errors = ErrorCollector::new();
                file.clone().report(
                    talkbank_model::validation::ReportCoverage::new(
                        talkbank_model::RuleSelection::new(),
                        talkbank_model::validation::AlignmentValidation::Structure,
                    ),
                    &errors,
                    TranscriptName::Anonymous,
                );
                talkbank_model::CompletedDiagnostics::admit(errors.into_vec())
                    .expect("peer model validation completes")
            });
            assert_eq!(
                sorted(validation[0].diagnostics()),
                sorted(validation[1].diagnostics()),
                "{label} {body:?}"
            );
            assert!(
                validation[0]
                    .diagnostics()
                    .iter()
                    .all(|diagnostic| diagnostic.code != ErrorCode::UnparsableContent),
                "{label} {body:?}: validation repeated the E316"
            );
        }
    }
}

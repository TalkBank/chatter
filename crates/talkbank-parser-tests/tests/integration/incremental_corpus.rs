//! The editor's incremental entry points must preserve cold-parse semantics.
//! Sources come from the admitted reference and diagnostic corpora. These are
//! API/wire-boundary comparisons, not fabricated ASTs or validity assertions
//! about intentionally invalid error fixtures.

#![allow(clippy::expect_used, clippy::panic)]

use talkbank_model::{CompletedDiagnostics, ErrorCode, ErrorCollector, Span};
use talkbank_parser::{ParsedRevision, RefusedRevision, ReplacementTiers, TreeSitterParser};
use talkbank_parser_tests::chat_corpus::ChatCorpus;

/// The revision of a text the native parser produced a tree for, which is
/// every text these tests offer: a refusal fails the test.
fn made(revision: Result<ParsedRevision, RefusedRevision>) -> ParsedRevision {
    match revision {
        Ok(revision) => revision,
        Err(refused) => panic!(
            "the native parser produced no tree for {} bytes",
            refused.source.len()
        ),
    }
}

/// Peer agreement cannot turn a shared tool fault into passing evidence.
fn completed(errors: ErrorCollector) -> CompletedDiagnostics {
    CompletedDiagnostics::admit(errors.into_vec())
        .expect("native parser completed without tool faults")
}

// Test concurrency talkbank-parser-tests-incremental-corpus-isolation: each test owns its parser,
// source edits, revision chain and completed diagnostics. Corpora are read-only; editor
// transitions are sequenced explicitly without shared globals.

// Test state talkbank-parser-tests-incremental-corpus-state: immutable reference/spec artifacts
// are admitted by ChatCorpus; native parsers and owned revisions are necessary to observe Tree-
// sitter reuse and source-binding behavior. All mutations are in-memory and no temporary
// filesystem or external process is created.

/// Successive admitted specimens stand for arbitrary skipped editor revisions.
/// The producer must derive edits itself and preserve cold-parse semantics,
/// including invalid input, Unicode, a complete deletion, and restoration.
/// Guards: Owned revision transitions preserve cold models diagnostics and exact current source
/// Kind: contract
/// Not a type: Owned parser revisions retain source and tree identity, derive their own edits, and
///   expose only detached tree copies; completed diagnostic admission rejects tool faults before
///   peer comparison. Actual native incremental reuse across full legal/error corpora, deletion,
///   restoration and detached-tree mutation must equal independent cold parsing.
/// State: [talkbank-parser-tests-incremental-corpus-state]
/// Concurrency: [talkbank-parser-tests-incremental-corpus-isolation]
#[test]
fn owned_revisions_preserve_corpus_models_and_diagnostics() {
    let parser = TreeSitterParser::new().expect("parser initialization");
    let mut previous = None;
    for corpus in [ChatCorpus::reference(), ChatCorpus::specification()] {
        let corpus = corpus.expect("admit corpus");
        for fixture in corpus.fixtures() {
            let source = fixture.source();
            let warm_errors = ErrorCollector::new();
            let (warm, revision) =
                parser.parse_chat_file_revision(source.to_owned(), previous.take(), &warm_errors);
            let revision = made(revision);
            let cold_errors = ErrorCollector::new();
            let cold = parser.parse_chat_file_streaming(source, &cold_errors);
            assert_eq!(warm, cold, "revision model: {}", fixture.path().display());
            assert_eq!(
                completed(warm_errors).diagnostics(),
                completed(cold_errors).diagnostics(),
                "revision diagnostics: {}",
                fixture.path().display()
            );
            assert_eq!(revision.source(), source);
            previous = Some(revision);
        }
    }
    const RESTORED: &str =
        include_str!("../../../../corpus/reference/languages/eng-conversation.cha");
    for source in ["", RESTORED, RESTORED] {
        let warm_errors = ErrorCollector::new();
        let (warm, revision) =
            parser.parse_chat_file_revision(source.to_owned(), previous.take(), &warm_errors);
        let revision = made(revision);
        let cold_errors = ErrorCollector::new();
        let cold = parser.parse_chat_file_streaming(source, &cold_errors);
        assert_eq!(warm, cold, "delete/restore model");
        assert_eq!(
            completed(warm_errors).diagnostics(),
            completed(cold_errors).diagnostics(),
            "delete/restore diagnostics"
        );
        previous = Some(revision);
    }
}

/// The lexical policy is independent of whether grammar recovery is needed.
/// Every whole-file model route must observe the exact source once, including
/// the first editor revision, subsequent edits and restoration of legal text.
/// Guards: Every whole-file route reports exactly the authored lexical fault once
/// Kind: contract
/// Not a type: Owned parser revisions retain source and tree identity, derive their own edits, and
///   expose only detached tree copies; completed diagnostic admission rejects tool faults before
///   peer comparison. The exact E315 underline, free-text, recovery and bullet bytes independently
///   determine legal source versus one control-character span for each native route.
/// State: [talkbank-parser-tests-incremental-corpus-state]
/// Concurrency: [talkbank-parser-tests-incremental-corpus-isolation]
#[test]
fn whole_file_routes_observe_lexical_diagnostics_once() {
    #[derive(Clone, Copy)]
    enum LexicalExpectation {
        Clean,
        OneAt(Span),
    }

    #[derive(Debug)]
    enum Route {
        SourceRetained,
        InitialRevision,
        ContinuedRevision,
    }

    const UNDERLINE: &str = include_str!(
        "../../../../spec/rules/E315/permitted-underline-pairs-remain-legal-in-free-text-tiers.cha"
    );
    const FREE_TEXT: &str =
        include_str!("../../../../spec/rules/E315/a-control-character-in-a-free-text-tier.cha");
    const RECOVERY: &str =
        include_str!("../../../../spec/rules/E315/control-character-in-a-main-tier.cha");
    const BULLET: &str =
        include_str!("../../../../spec/rules/E315/permitted-control-characters-control.cha");
    let forbidden_at = |source: &str| {
        let offset = source.find('\u{1}').expect("authored lone control");
        assert_eq!(source.matches('\u{1}').count(), 1);
        LexicalExpectation::OneAt(Span::new(offset, offset + 1))
    };
    let parser = TreeSitterParser::new().expect("parser initialization");
    let baseline_errors = ErrorCollector::new();
    let (_, previous) =
        parser.parse_chat_file_revision(UNDERLINE.to_owned(), None, &baseline_errors);
    let mut previous = made(previous);
    assert!(
        completed(baseline_errors).diagnostics().is_empty(),
        "legal initial revision"
    );

    for (source, expectation) in [
        (UNDERLINE, LexicalExpectation::Clean),
        (FREE_TEXT, forbidden_at(FREE_TEXT)),
        (UNDERLINE, LexicalExpectation::Clean),
        (RECOVERY, forbidden_at(RECOVERY)),
        (BULLET, LexicalExpectation::Clean),
    ] {
        let cold_errors = ErrorCollector::new();
        let cold = parser.parse_chat_file_streaming(source, &cold_errors);
        let completed_cold = completed(cold_errors);
        let expected_diagnostics = completed_cold.diagnostics();
        let lexical: Vec<_> = expected_diagnostics
            .iter()
            .filter(|error| error.code == ErrorCode::InvalidControlCharacter)
            .map(|error| error.location.span().expect("located lexical finding"))
            .collect();
        match expectation {
            LexicalExpectation::Clean => {
                assert!(expected_diagnostics.is_empty(), "legal authored specimen");
            }
            LexicalExpectation::OneAt(span) => assert_eq!(lexical, [span]),
        }

        for route in [
            Route::SourceRetained,
            Route::InitialRevision,
            Route::ContinuedRevision,
        ] {
            let errors = ErrorCollector::new();
            let file = match route {
                Route::SourceRetained => {
                    let (file, parsed) = parser.parse_chat_file_with_source(source, &errors);
                    assert_eq!(parsed.expect("producing source").source(), source);
                    file
                }
                Route::InitialRevision => {
                    let (file, revision) =
                        parser.parse_chat_file_revision(source.to_owned(), None, &errors);
                    let revision = made(revision);
                    assert_eq!(revision.source(), source);
                    file
                }
                Route::ContinuedRevision => {
                    let (file, revision) =
                        parser.parse_chat_file_revision(source.to_owned(), Some(previous), &errors);
                    let revision = made(revision);
                    assert_eq!(revision.source(), source);
                    previous = revision;
                    file
                }
            };
            assert_eq!(file, cold, "{route:?} model and recovery spans");
            assert_eq!(
                completed(errors).diagnostics(),
                expected_diagnostics,
                "{route:?} diagnostics"
            );
        }
    }
}

/// Removing a generated tier is not permission to discard its lexical faults.
/// The authored free-text case is also moved to an explicitly selected tier;
/// both sources retain exactly one diagnostic at the original byte position.
/// Guards: Selected-tier replacement still rejects the original whole-source control byte
/// Kind: contract
/// Not a type: Owned parser revisions retain source and tree identity, derive their own edits, and
///   expose only detached tree copies; completed diagnostic admission rejects tool faults before
///   peer comparison. The E315 free-text control and its explicit MOR transport must retain the
///   same lexical source rejection even when the selected tier is being removed.
/// State: [talkbank-parser-tests-incremental-corpus-state]
/// Concurrency: [talkbank-parser-tests-incremental-corpus-isolation]
#[test]
fn tier_removal_does_not_exempt_whole_source_lexical_errors() {
    let source =
        include_str!("../../../../spec/rules/E315/a-control-character-in-a-free-text-tier.cha");
    let selected = source.replacen("%com:\t", "%mor:\t", 1);
    assert_ne!(selected, source, "authored free-text tier is present");
    let parser = TreeSitterParser::new().expect("parser initialization");
    for input in [source, selected.as_str()] {
        let offset = input.find('\u{1}').expect("authored lone control");
        let failure = parser
            .admit_replacing_tiers(
                input,
                ReplacementTiers::Morphosyntax,
                talkbank_model::model::TranscriptName::Anonymous,
            )
            .expect_err("source lexical faults survive tier selection");
        let lexical: Vec<_> = failure
            .diagnostics()
            .iter()
            .filter(|error| error.code == ErrorCode::InvalidControlCharacter)
            .map(|error| error.location.span().expect("located lexical finding"))
            .collect();
        assert_eq!(lexical, [Span::new(offset, offset + 1)]);
    }
}

/// Finite editor transitions derived from reference CHAT, not diagnostic goldens.
/// Interior edits retain the suffix, unlike prefix typing/backspacing. Tier
/// spans come from the admitted model, not a second tier-label parser.
/// Guards: Unicode interior dependent-tier deletions and restoration preserve cold outcomes
/// Kind: contract
/// Not a type: Owned parser revisions retain source and tree identity, derive their own edits, and
///   expose only detached tree copies; completed diagnostic admission rejects tool faults before
///   peer comparison. Actual scalar deletions inside MOR/GRA/PHO/SIN content must witness diagnosed
///   and undiagnosed edits, retain suffixes and restore clean payloads.
/// State: [talkbank-parser-tests-incremental-corpus-state]
/// Concurrency: [talkbank-parser-tests-incremental-corpus-isolation]
#[test]
fn reference_dependent_tier_edits_restore_cold_parse_outcomes() {
    assert_reference_interior_edits(
        &[
            (
                "morphology",
                include_str!("../../../../corpus/reference/tiers/mor-gra.cha"),
            ),
            (
                "phonology",
                include_str!("../../../../corpus/reference/tiers/pho-groupings.cha"),
            ),
            (
                "sign",
                include_str!("../../../../corpus/reference/annotation/groups-sign.cha"),
            ),
        ],
        InteriorTarget::DependentTiers,
        &["mor", "gra", "pho", "sin"],
    );
}

/// Source-bound header spans include prefixes, separators and newlines. Their
/// deletion may move following lines into recovery but must not corrupt reuse.
/// Guards: Interior identity-header edits preserve cold recovery and clean restoration
/// Kind: contract
/// Not a type: Owned parser revisions retain source and tree identity, derive their own edits, and
///   expose only detached tree copies; completed diagnostic admission rejects tool faults before
///   peer comparison. Actual Languages, Participants and ID spans from English/Portuguese reference
///   sources determine the edits and Unicode recovery outcomes.
/// State: [talkbank-parser-tests-incremental-corpus-state]
/// Concurrency: [talkbank-parser-tests-incremental-corpus-isolation]
#[test]
fn reference_identity_header_edits_restore_cold_parse_outcomes() {
    assert_reference_interior_edits(
        &[
            (
                "speaker-info",
                include_str!("../../../../corpus/reference/core/headers-speaker-info.cha"),
            ),
            (
                "portuguese-names",
                include_str!("../../../../corpus/reference/languages/por-conversation.cha"),
            ),
        ],
        InteriorTarget::IdentityHeaders,
        &["participants", "languages", "id"],
    );
}

#[derive(Clone, Copy)]
enum InteriorTarget {
    DependentTiers,
    IdentityHeaders,
    MainTiers,
}

/// Interior main-tier edits retain later speech and dependent tiers while
/// nested annotations and media boundaries enter and leave recovery.
/// Guards: Interior main-tier edits preserve suffix models and cold recovery diagnostics
/// Kind: contract
/// Not a type: Owned parser revisions retain source and tree identity, derive their own edits, and
///   expose only detached tree copies; completed diagnostic admission rejects tool faults before
///   peer comparison. Native edits across nested groups, retraces and media boundaries must agree
///   with cold parsing for both broken and restored source.
/// State: [talkbank-parser-tests-incremental-corpus-state]
/// Concurrency: [talkbank-parser-tests-incremental-corpus-isolation]
#[test]
fn reference_main_tier_edits_restore_cold_parse_outcomes() {
    assert_reference_interior_edits(
        &[
            (
                "nested-groups",
                include_str!("../../../../corpus/reference/annotation/groups-regular.cha"),
            ),
            (
                "retraces",
                include_str!("../../../../corpus/reference/annotation/retrace.cha"),
            ),
            (
                "media",
                include_str!("../../../../corpus/reference/content/media-bullets.cha"),
            ),
        ],
        InteriorTarget::MainTiers,
        &["main"],
    );
}

fn assert_reference_interior_edits(
    fixtures: &[(&str, &str)],
    target: InteriorTarget,
    expected: &[&str],
) {
    let parser = TreeSitterParser::new().expect("parser initialization");
    let mut witnessed = std::collections::BTreeSet::new();
    let mut diagnosed = 0;
    let mut undiagnosed = 0;
    let mut unicode_edits = 0;
    for &(name, source) in fixtures {
        let initial_errors = ErrorCollector::new();
        let (control, initial) =
            parser.parse_chat_file_revision(source.to_owned(), None, &initial_errors);
        let initial = made(initial);
        assert!(
            completed(initial_errors).diagnostics().is_empty(),
            "reference parses: {name}"
        );
        let mut previous = initial;
        let selected: Vec<_> = match target {
            InteriorTarget::MainTiers => control
                .utterances()
                .map(|utterance| {
                    (
                        utterance.main.location.span().expect("located main tier"),
                        "main",
                    )
                })
                .collect(),
            InteriorTarget::DependentTiers => control
                .utterances()
                .flat_map(|u| &u.dependent_tiers)
                .map(|entry| {
                    (
                        entry.content_span().expect("reference tier body span"),
                        entry.kind(),
                    )
                })
                .collect(),
            InteriorTarget::IdentityHeaders => control
                .lines()
                .iter()
                .filter_map(|line| {
                    use talkbank_model::model::{Header, Line};
                    let Line::Header(header) = line else {
                        return None;
                    };
                    let span = header.location();
                    let kind = if let Header::Participants { .. } = header.as_ref() {
                        "participants"
                    } else if let Header::Languages { .. } = header.as_ref() {
                        "languages"
                    } else if let Header::ID(_) = header.as_ref() {
                        "id"
                    } else {
                        return None;
                    };
                    Some((span.span().expect("located header"), kind))
                })
                .collect(),
        };
        for (span, kind) in selected {
            let body = source
                .get(span.start()..span.end())
                .expect("source-bound UTF-8 edit target");
            for (offset, scalar) in body.char_indices() {
                witnessed.insert(kind.to_owned());
                let start = span.start() + offset;
                let end = start + scalar.len_utf8();
                let mut edited = source.to_owned();
                edited.replace_range(start..end, "");
                unicode_edits += usize::from(!scalar.is_ascii());
                for (text, restored) in [(edited.as_str(), false), (source, true)] {
                    let warm_errors = ErrorCollector::new();
                    let (warm, revision) = parser.parse_chat_file_revision(
                        text.to_owned(),
                        Some(previous),
                        &warm_errors,
                    );
                    let revision = made(revision);
                    let cold_errors = ErrorCollector::new();
                    let (cold, _) = parser.parse_chat_file_with_source(text, &cold_errors);
                    let findings = completed(cold_errors);
                    let findings = findings.diagnostics();
                    assert_eq!(
                        warm, cold,
                        "{name} at byte {start}, restored={restored}: model"
                    );
                    assert_eq!(
                        completed(warm_errors).diagnostics(),
                        findings,
                        "{name} at byte {start}, restored={restored}: diagnostics"
                    );
                    assert_eq!(revision.source(), text);
                    if restored {
                        assert_eq!(
                            warm, control,
                            "restoration clears recovery and preserves all payloads"
                        );
                        assert!(findings.is_empty(), "restored reference is clean");
                    } else if findings.is_empty() {
                        undiagnosed += 1;
                    } else {
                        diagnosed += 1;
                    }
                    previous = revision;
                }
            }
        }
    }
    assert_eq!(
        witnessed,
        expected.iter().map(|kind| (*kind).to_owned()).collect()
    );
    assert!(
        diagnosed > 0 && undiagnosed > 0 && unicode_edits > 0,
        "witness diagnosed and undiagnosed deletions, including Unicode boundaries"
    );
    eprintln!(
        "interior edit deck: {diagnosed} diagnosed deletions, {undiagnosed} undiagnosed deletions, {unicode_edits} Unicode deletions; each restored"
    );
}

/// Finite prefix transitions are a separate edit shape from interior deletions.
/// Guards: Scalar prefix typing and backspacing preserve independent cold parse outcomes
/// Kind: contract
/// Not a type: Owned parser revisions retain source and tree identity, derive their own edits, and
///   expose only detached tree copies; completed diagnostic admission rejects tool faults before
///   peer comparison. The exact morphology, IPA and continuation prefixes determine parser
///   recovery; no type certifies Tree-sitter incremental equivalence for these actual bytes.
/// State: [talkbank-parser-tests-incremental-corpus-state]
/// Concurrency: [talkbank-parser-tests-incremental-corpus-isolation]
#[test]
fn reference_typing_and_backspacing_preserve_cold_parse_outcomes() {
    let parser = TreeSitterParser::new().expect("parser initialization");
    for (name, source) in [
        (
            "morphology",
            include_str!("../../../../corpus/reference/edge-cases/clitics-and-compounds.cha"),
        ),
        (
            "unicode",
            include_str!("../../../../corpus/reference/edge-cases/unicode-ipa-content.cha"),
        ),
        (
            "continuation",
            include_str!("../../../../corpus/reference/core/multiline-continuation.cha"),
        ),
    ] {
        assert!(
            parser.parse_chat_file(source).diagnostics().is_empty(),
            "complete reference: {name}"
        );
        let boundaries: Vec<_> = source
            .char_indices()
            .map(|(offset, _)| offset)
            .chain(std::iter::once(source.len()))
            .collect();
        let mut previous = None;
        for end in boundaries.iter().chain(boundaries.iter().rev()).copied() {
            let prefix = &source[..end];
            let warm_errors = ErrorCollector::new();
            let (warm, revision) =
                parser.parse_chat_file_revision(prefix.to_owned(), previous.take(), &warm_errors);
            let revision = made(revision);
            let cold_errors = ErrorCollector::new();
            let (cold, _) = parser.parse_chat_file_with_source(prefix, &cold_errors);
            assert_eq!(warm, cold, "{name} at byte {end}: model");
            let warm_findings = completed(warm_errors);
            let cold_findings = completed(cold_errors);
            assert_eq!(
                warm_findings.diagnostics(),
                cold_findings.diagnostics(),
                "{name} at byte {end}: diagnostics"
            );
            assert_eq!(revision.source(), prefix);
            previous = Some(revision);
        }
    }
}

/// Guards: Unchanged and newline-edited revisions agree with independent cold corpus parses
/// Kind: contract
/// Not a type: Owned parser revisions retain source and tree identity, derive their own edits, and
///   expose only detached tree copies; completed diagnostic admission rejects tool faults before
///   peer comparison. Every admitted corpus file supplies actual grammar behavior for unchanged
///   reuse and a distinct appended-newline edit, including malformed recovery sources.
/// State: [talkbank-parser-tests-incremental-corpus-state]
/// Concurrency: [talkbank-parser-tests-incremental-corpus-isolation]
#[test]
fn incremental_entry_points_preserve_corpus_models_and_diagnostics() {
    let parser = TreeSitterParser::new().expect("parser initialization");
    for corpus in [ChatCorpus::reference(), ChatCorpus::specification()] {
        let corpus = corpus.expect("admit corpus");
        for fixture in corpus.fixtures() {
            let source = fixture.source();
            let path = fixture.path().display();
            let cold_errors = ErrorCollector::new();
            let (cold, revision) =
                parser.parse_chat_file_revision(source.to_owned(), None, &cold_errors);
            let revision = made(revision);
            let warm_errors = ErrorCollector::new();
            let (warm, revision) =
                parser.parse_chat_file_revision(source.to_owned(), Some(revision), &warm_errors);
            let revision = made(revision);
            assert_eq!(cold, warm, "model mismatch: {path}");
            assert_eq!(
                completed(cold_errors).diagnostics(),
                completed(warm_errors).diagnostics(),
                "diagnostics mismatch: {path}"
            );

            let edited_source = format!("{source}\n");
            let fresh_errors = ErrorCollector::new();
            let (fresh, _) =
                parser.parse_chat_file_revision(edited_source.clone(), None, &fresh_errors);
            let edited_errors = ErrorCollector::new();
            let (edited, _) =
                parser.parse_chat_file_revision(edited_source, Some(revision), &edited_errors);
            assert_eq!(fresh, edited, "edited model mismatch: {path}");
            assert_eq!(
                completed(fresh_errors).diagnostics(),
                completed(edited_errors).diagnostics(),
                "edited diagnostics mismatch: {path}"
            );
        }
    }
}

//! Source-bound gem placement over authored reference CHAT.
#![allow(clippy::expect_used, clippy::panic)]

use talkbank_model::ReadChatFile as _;
use talkbank_model::model::{Header, Line, SemanticEq};
use talkbank_model::{ErrorCode, UtteranceIdx, WriteChat};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::example_claims::{
    PageLocation, ProfiledExample, every_committed_example,
};
use talkbank_parser_tests::repo_paths::workspace_root;
use talkbank_parser_tests::test_error::{refused_by_validation, valid_edit};
use talkbank_parser_tests::{
    chat_corpus::ChatCorpus,
    test_error::{strict_parse, strict_valid},
};
use talkbank_transform::transcript_merge::{
    DonorIdx, GemExterior, MergeError, SourceBoundDonorSelection,
    merge_chat_files_with_donor_selection,
};

#[path = "gem_pair_order_corpus.rs"]
mod pair_order_contracts;

/// Guards: timed gem reconstruction retains exterior speech and its original intervals.
/// Kind: policy
/// Not a type: Source-bound selection prevents model substitution, while the chosen exterior intervals and emitted utterances must still preserve the original speech and timestamps.
/// State: [embedded-authored-chat]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn reference_timed_gem_reconstructs_exterior_speech_without_retiming() {
    let parser = TreeSitterParser::new().expect("parser");
    let source = strict_valid(parser.parse_chat_file(include_str!(
        "../../../../corpus/reference/edge-cases/timed-gem-exterior.cha",
    )))
    .expect("authored timed gem parses");
    let (label, retained) = source
        .lines()
        .iter()
        .enumerate()
        .find_map(|(index, line)| {
            let Line::Header(header) = line else {
                return None;
            };
            let Header::BeginGem { label: Some(label) } = header.as_ref() else {
                return None;
            };
            let speaker = source.lines()[index + 1..]
                .iter()
                .find_map(|line| match line {
                    Line::Record(record) => {
                        panic!("a test fixture holds a file record: {record:?}")
                    }
                    Line::Unreadable(line) => {
                        panic!(
                            "a test fixture holds an unreadable line: {:?}",
                            line.bytes()
                        )
                    }
                    Line::Utterance(u) => Some(u.main.speaker.clone()),
                    Line::Header(_) => None,
                })
                .expect("gem speech");
            Some((label.as_str(), speaker))
        })
        .expect("named gem");
    let mut reference = source.edit_copy();
    reference.lines_mut().retain(|line| match line {
        Line::Record(record) => panic!("a test fixture holds a file record: {record:?}"),
        Line::Unreadable(line) => {
            panic!(
                "a test fixture holds an unreadable line: {:?}",
                line.bytes()
            )
        }
        Line::Utterance(u) => u.main.speaker == retained,
        Line::Header(_) => true,
    });
    // This donor projection deliberately has no section annotations; it is
    // bound to its own unchanged row/header coordinates, not to a source from
    // which it claims to have preserved removed gem markers.
    let mut donor = source.edit_copy();
    donor.lines_mut().retain(|line| match line {
        Line::Record(record) => panic!("a test fixture holds a file record: {record:?}"),
        Line::Unreadable(line) => {
            panic!(
                "a test fixture holds an unreadable line: {:?}",
                line.bytes()
            )
        }
        Line::Utterance(u) => u.main.speaker != retained,
        Line::Header(header) => !matches!(
            header.as_ref(),
            Header::BeginGem { .. } | Header::EndGem { .. } | Header::LazyGem { .. }
        ),
    });
    let reference = valid_edit(reference);
    let donor = valid_edit(donor);
    let parents = || {
        (0..donor.utterances().count())
            .map(|i| DonorIdx::new(UtteranceIdx::new(i)))
            .collect()
    };
    /// Bind `donor` unchanged, every utterance kept, for a merge into `reference`.
    fn bind<'a>(
        reference: &'a impl talkbank_model::ErrorFreeDocument,
        donor: &'a impl talkbank_model::ErrorFreeDocument,
    ) -> SourceBoundDonorSelection<'a> {
        let parents = (0..donor.document().utterances().count())
            .map(|i| DonorIdx::new(UtteranceIdx::new(i)))
            .collect();
        SourceBoundDonorSelection::bind(reference, donor, donor, parents)
            .expect("unchanged donor coordinates")
    }
    let selection = bind(&reference, &donor)
        .with_timed_gem_exterior(label)
        .expect("fully timed paired gem");
    assert!(
        matches!(
            bind(&reference, &donor).with_timed_gem_exterior("absent"),
            Err(MergeError::InvalidGemExterior)
        ),
        "missing named extent is not evidence"
    );

    let boundaries: Vec<_> = reference
        .lines()
        .iter()
        .enumerate()
        .filter_map(|(index, line)| {
            let Line::Header(header) = line else {
                return None;
            };
            matches!(
                header.as_ref(),
                Header::BeginGem { .. } | Header::EndGem { .. }
            )
            .then_some(index)
        })
        .collect();
    let [opening, closing] = boundaries.as_slice() else {
        panic!("reference control has exactly one paired gem");
    };
    let mut reversed = reference.edit_copy();
    let mut reversed_lines = reference.lines().to_vec();
    reversed_lines.swap(*opening, *closing);
    *reversed.lines_mut() = reversed_lines.into();
    let mut empty = reference.edit_copy();
    *empty.lines_mut() = reference
        .lines()
        .iter()
        .enumerate()
        .filter(|(index, _)| *index <= *opening || *index >= *closing)
        .map(|(_, line)| line.clone())
        .collect::<Vec<_>>()
        .into();
    // A reversed section (an @Eg before its @Bg) and a speechless one (a
    // linked file left without timing) are invalid CHAT, so neither reaches
    // gem-exterior admission.
    assert!(!refused_by_validation(reversed).is_empty());
    assert!(!refused_by_validation(empty).is_empty());

    let gem_start = reference
        .utterances()
        .next()
        .expect("gem start")
        .main
        .content
        .bullet
        .as_ref()
        .and_then(talkbank_model::BulletState::as_parsed)
        .expect("timed gem")
        .timing
        .start_ms;
    let gem_end = reference
        .utterances()
        .last()
        .expect("gem end")
        .main
        .content
        .bullet
        .as_ref()
        .and_then(talkbank_model::BulletState::as_parsed)
        .expect("timed gem")
        .timing
        .end_ms;
    for before_gem in [true, false] {
        let mut touching = donor.edit_copy();
        let index = if before_gem {
            0
        } else {
            donor.utterances().count() - 1
        };
        let row = (touching.lines_mut())
            .into_iter()
            .filter_map(|line| match line {
                Line::Record(record) => panic!("a test fixture holds a file record: {record:?}"),
                Line::Unreadable(line) => {
                    panic!(
                        "a test fixture holds an unreadable line: {:?}",
                        line.bytes()
                    )
                }
                Line::Utterance(row) => Some(row),
                Line::Header(_) => None,
            })
            .nth(index)
            .expect("exterior donor row");
        let original = row
            .main
            .content
            .bullet
            .as_ref()
            .and_then(talkbank_model::BulletState::as_parsed)
            .expect("timed donor");
        // Deliberate input-boundary mutation, not an authorized output retiming.
        // The new interval has no claimed source span.
        row.edit_tiers().main.content.bullet = Some(
            (if before_gem {
                talkbank_model::model::Bullet::new(
                    talkbank_model::Location::Unlocated,
                    original.timing.start_ms,
                    gem_start,
                )
            } else {
                talkbank_model::model::Bullet::new(
                    talkbank_model::Location::Unlocated,
                    gem_end,
                    original.timing.end_ms,
                )
            })
            .into(),
        );
        let wire = touching.unvalidated_text().into_unvalidated_string();
        let touching = valid_edit(touching);
        let selected = SourceBoundDonorSelection::bind(&reference, &touching, &touching, parents())
            .expect("mutated donor bound to its own coordinates")
            .with_timed_gem_exterior(label)
            .expect("unchanged timed gem");
        assert!(
            matches!(
                merge_chat_files_with_donor_selection(
                    &selected,
                    std::slice::from_ref(&retained),
                    &[],
                ),
                Err(MergeError::AmbiguousSectionPlacement { .. })
            ),
            "endpoint equality is not strictly exterior placement"
        );
        assert_eq!(touching.unvalidated_text().into_unvalidated_string(), wire);
    }

    let merged =
        merge_chat_files_with_donor_selection(&selection, std::slice::from_ref(&retained), &[])
            .expect("strictly exterior donor speech is placeable");
    let placements = merged.gem_exterior_placements().collect::<Vec<_>>();
    assert_eq!(
        placements.len(),
        2,
        "both exterior placements need receipts"
    );
    for (placement, expected) in placements
        .iter()
        .zip([GemExterior::Before, GemExterior::After])
    {
        assert_eq!(placement.exterior(), expected);
        assert_eq!(placement.label(), label);
        assert_eq!(
            placement.reference_interval(),
            talkbank_model::model::MediaTiming::try_new(100, 300).expect("an authored interval")
        );
        let original = donor
            .utterances()
            .nth(placement.donor().utterance().raw())
            .expect("receipt names actual selected donor row");
        let bullet = original
            .main
            .content
            .bullet
            .as_ref()
            .and_then(talkbank_model::BulletState::as_parsed)
            .expect("timed donor");
        assert_eq!(placement.donor_interval().written(), bullet.timing);
    }
    assert!(merged.bullet_edits().next().is_none());
    assert!(merged.draft_order_reviews().is_empty());
    let reported = merged.report(|_, _| panic!("complementary projections drop no speech"));
    let actual: Vec<_> = reported.file().utterances().collect();
    let original: Vec<_> = source.utterances().collect();
    assert_eq!(actual.len(), original.len());
    for (actual, original) in actual.iter().zip(original) {
        assert!(
            actual.semantic_eq(original),
            "payload and exact timing survive reconstruction"
        );
    }
    let structural = |file: &talkbank_model::model::ChatFile| {
        file.lines()
            .iter()
            .filter(|line| match line {
                Line::Record(record) => panic!("a test fixture holds a file record: {record:?}"),
                Line::Unreadable(line) => {
                    panic!(
                        "a test fixture holds an unreadable line: {:?}",
                        line.bytes()
                    )
                }
                Line::Utterance(_) => true,
                Line::Header(header) => matches!(
                    header.as_ref(),
                    Header::BeginGem { .. } | Header::EndGem { .. }
                ),
            })
            .cloned()
            .collect::<Vec<_>>()
    };
    assert!(
        structural(reported.file()).semantic_eq(&structural(&source)),
        "the original speech/gem order is reconstructed, not just utterance order"
    );
    let wire = reported.file().to_chat_string();
    let reconstructed: talkbank_model::model::ChatFile =
        talkbank_parser_tests::test_error::json_import(
            &serde_json::to_string(reported.file()).expect("merged JSON"),
        )
        .expect("reconstruct merged JSON");
    assert!(reported.file().semantic_eq(&reconstructed));
    assert_eq!(
        reconstructed.unvalidated_text().into_unvalidated_string(),
        wire
    );
}

/// Source timing brackets prove placement; speaker partitions do not authorize
/// guessing which side of a section owns a turn in an unbounded gap.
/// Guards: interleaved sections retain their source bounds or refuse ambiguous placement.
/// Kind: policy
/// Not a type: Independent source admission supplies no cross-source chronology, so the actual interleaved section brackets must either order speech or produce ambiguity.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn reference_timed_gem_interleaving_preserves_sections_or_refuses_ambiguity() {
    use talkbank_model::model::TranscriptName;
    use talkbank_model::{ErrorCollector, SpeakerCode};

    let parser = TreeSitterParser::new().expect("parser");
    let source_text = std::fs::read_to_string(
        workspace_root().join("corpus/reference/edge-cases/timed-gem-interleaving.cha"),
    )
    .expect("authored timed section reference");
    let source = strict_parse(parser.parse_chat_file(&source_text)).expect("reference parses");
    let errors = ErrorCollector::new();
    let source = source
        .align()
        .validated(
            talkbank_model::RuleSelection::new(),
            &errors,
            TranscriptName::Anonymous,
        )
        .expect("reference validates");
    assert!(
        errors.is_empty(),
        "reference validates: {:?}",
        errors.to_vec()
    );

    for retained in [SpeakerCode::new("CHI"), SpeakerCode::new("MOT")] {
        let mut reference = source.edit_copy();
        reference.lines_mut().retain(|line| match line {
            Line::Record(record) => panic!("a test fixture holds a file record: {record:?}"),
            Line::Unreadable(line) => {
                panic!(
                    "a test fixture holds an unreadable line: {:?}",
                    line.bytes()
                )
            }
            Line::Utterance(u) => u.main.speaker == retained,
            Line::Header(_) => true,
        });
        let mut donor = source.edit_copy();
        donor.lines_mut().retain(|line| match line {
            Line::Record(record) => panic!("a test fixture holds a file record: {record:?}"),
            Line::Unreadable(line) => {
                panic!(
                    "a test fixture holds an unreadable line: {:?}",
                    line.bytes()
                )
            }
            Line::Utterance(u) => u.main.speaker != retained,
            Line::Header(header) => !matches!(
                header.as_ref(),
                Header::BeginGem { .. } | Header::EndGem { .. } | Header::LazyGem { .. }
            ),
        });
        // This projection intentionally supplies speech only. It is bound to
        // its own coordinates, not claimed to preserve the removed sections.
        let parents = (0..donor.utterances().count())
            .map(|i| DonorIdx::new(UtteranceIdx::new(i)))
            .collect();
        let reference = valid_edit(reference);
        let donor = valid_edit(donor);
        let selection = SourceBoundDonorSelection::bind(&reference, &donor, &donor, parents)
            .expect("unchanged selected donor");
        let source_order =
            merge_chat_files_with_donor_selection(&selection, std::slice::from_ref(&retained), &[]);
        assert!(
            matches!(
                source_order,
                Err(MergeError::AmbiguousSectionPlacement { .. })
            ),
            "source-order bounds cannot infer section placement within an anchor gap"
        );
        let merged = talkbank_transform::transcript_merge::merge_chat_files(
            &reference,
            &donor,
            std::slice::from_ref(&retained),
            &[],
        );
        if retained.as_str() == "MOT" {
            assert!(
                matches!(merged, Err(MergeError::AmbiguousSectionPlacement { .. })),
                "the 10ms donor turn cannot be placed around a section bounded by 5ms and 55ms"
            );
            continue;
        }
        let forward = merged.expect("both section boundaries have ordering witnesses");
        let reverse = talkbank_transform::transcript_merge::merge_chat_files(
            &donor,
            &reference,
            &[SpeakerCode::new("MOT")],
            &[],
        )
        .expect("section-bearing donor uses the same timing proof");
        fn structural(file: &talkbank_model::model::ChatFile) -> impl Iterator<Item = &Line> {
            file.lines().iter().filter(|line| match line {
                Line::Record(record) => panic!("a test fixture holds a file record: {record:?}"),
                Line::Unreadable(line) => {
                    panic!(
                        "a test fixture holds an unreadable line: {:?}",
                        line.bytes()
                    )
                }
                Line::Utterance(_) => true,
                Line::Header(header) => matches!(
                    header.as_ref(),
                    Header::BeginGem { .. } | Header::EndGem { .. } | Header::LazyGem { .. }
                ),
            })
        }
        for merged in [forward, reverse] {
            assert!(merged.bullet_edits().next().is_none());
            assert!(merged.draft_order_reviews().is_empty());
            let reported = merged.report(|_, _| panic!("complementary projections omit no speech"));
            let mut actual = structural(reported.file());
            let mut expected = structural(&source);
            loop {
                match (actual.next(), expected.next()) {
                    (Some(actual), Some(expected)) => assert!(
                        actual.semantic_eq(expected),
                        "speech, dependent tiers, exact timing and section order all survive"
                    ),
                    (None, None) => break,
                    _ => panic!("structural event count changed"),
                }
            }
        }
    }
}

/// Retain the producing raw model and completed parse findings until admission.
mod completed_gem {
    use talkbank_model::{CompletedDiagnostics, ErrorFreeChatFile, ParseProduct, ParseRefusal};
    use talkbank_parser::TreeSitterParser;

    pub(super) struct Observation {
        file: talkbank_model::LenientChatFile,
        parsed: CompletedDiagnostics,
    }

    impl Observation {
        pub(super) fn parse(parser: &TreeSitterParser, source: &str) -> Self {
            let ParseProduct::Built { file, diagnostics } = parser.parse_chat_file(source) else {
                panic!("gem specification must retain its raw model");
            };
            Self {
                file,
                parsed: CompletedDiagnostics::admit(diagnostics).expect("gem parse completed"),
            }
        }

        pub(super) fn document(&self) -> &talkbank_model::ReadOnlyChatFile {
            self.file.document()
        }

        /// Report on an owned copy of the parse; this observation is unchanged.
        pub(super) fn report_copy(
            &self,
            coverage: talkbank_model::validation::ReportCoverage,
            errors: &impl talkbank_model::ErrorSink,
            name: talkbank_model::model::TranscriptName<'_>,
        ) {
            self.file.clone().report(coverage, errors, name);
        }

        pub(super) fn findings(&self) -> &[talkbank_model::ParseError] {
            self.parsed.diagnostics()
        }

        pub(super) fn into_error_free(self) -> Result<ErrorFreeChatFile, ParseRefusal> {
            ErrorFreeChatFile::admit(ParseProduct::Built {
                file: self.file,
                diagnostics: self.parsed.into_diagnostics(),
            })
        }
    }
}

// Test concurrency talkbank-parser-tests-gem-merge-corpus-isolation: no corpus mutation or
// publication. Each capability attempt consumes its own source-bound selection.

// Test state talkbank-parser-tests-gem-merge-corpus-state: immutable reference and authored gem
// files plus their producer-owned manifest. All raw, admitted and selected source owners are
// local. Only inputs are read.

/// Guards: Untimed named gems refuse timed exterior admission
/// Kind: boundary
/// Not a type: SourceBoundDonorSelection carries coordinate/reference admission into timed exterior
///   checks. Private completed_gem::Observation owns one actual raw model and CompletedDiagnostics
///   and consumes that producing pair into ErrorFreeChatFile. Only actual named header labels issue
///   exterior requests, eliminating fabricated empty selectors and repeated parse admission. Actual
///   canonical untimed @Bg labels must fail the public timed-exterior edge even though their
///   source-coordinate projection is admitted. Parse/coordinate proofs cannot establish missing
///   acoustic timing.
/// State: [talkbank-parser-tests-gem-merge-corpus-state]
/// Concurrency: [talkbank-parser-tests-gem-merge-corpus-isolation]
#[test]
fn reference_untimed_gems_cannot_issue_timed_exterior_capability() {
    let parser = TreeSitterParser::new().expect("parser");
    let corpus = ChatCorpus::reference().expect("reference corpus");
    let mut refusals = 0;
    for fixture in corpus.fixtures() {
        let source =
            strict_valid(parser.parse_chat_file(fixture.source())).expect("reference parses");
        if source.utterances().any(|u| u.main.content.bullet.is_some()) {
            continue;
        }
        for header in source.lines().iter().filter_map(|line| match line {
            Line::Record(record) => panic!("a test fixture holds a file record: {record:?}"),
            Line::Unreadable(line) => {
                panic!(
                    "a test fixture holds an unreadable line: {:?}",
                    line.bytes()
                )
            }
            Line::Header(header) => Some(header.as_ref()),
            Line::Utterance(_) => None,
        }) {
            let Header::BeginGem { label: Some(label) } = header else {
                continue;
            };
            let parents = (0..source.utterances().count())
                .map(|i| DonorIdx::new(UtteranceIdx::new(i)))
                .collect();
            let selection = SourceBoundDonorSelection::bind(&source, &source, &source, parents)
                .expect("untimed source coordinates remain valid");
            assert!(
                matches!(
                    selection.with_timed_gem_exterior(label.as_str()),
                    Err(MergeError::InvalidGemExterior)
                ),
                "untimed extent must refuse: {}",
                fixture.path().display()
            );
            refusals += 1;
        }
    }
    assert!(refusals > 0, "canonical untimed gem refusal witnesses");
}

/// The gem rules whose examples this contract reads.
const GEM_CODES: [ErrorCode; 5] = [
    ErrorCode::UnmatchedBeginGem,
    ErrorCode::UnmatchedEndGem,
    ErrorCode::GemLabelMismatch,
    ErrorCode::NestedBeginGem,
    ErrorCode::LazyGemInsideScope,
];

/// Guards: Gem specification claims precede genuine named extent requests
/// Kind: boundary
/// Not a type: SourceBoundDonorSelection carries coordinate/reference admission into timed exterior
///   checks. Private completed_gem::Observation owns one actual raw model and CompletedDiagnostics
///   and consumes that producing pair into ErrorFreeChatFile. Only actual named header labels issue
///   exterior requests, eliminating fabricated empty selectors and repeated parse admission. The
///   five E526 through E530 populations must satisfy their authored diagnostic claims with
///   completed native findings, then genuinely named untimed sources must refuse exterior
///   admission. Unnamed and lazy-only inputs retain their source claims without a fabricated empty
///   query.
/// State: [talkbank-parser-tests-gem-merge-corpus-state]
/// Concurrency: [talkbank-parser-tests-gem-merge-corpus-isolation]
#[test]
fn gem_spec_controls_and_mutations_preserve_exterior_admission_boundary() {
    let parser = TreeSitterParser::new().expect("parser");
    // The gem rules' examples, from the admitted population. A page's
    // `nothing` requires nothing here: the example harness checks it.
    let cases: Vec<(ErrorCode, &ProfiledExample)> = every_committed_example()
        .expect("the committed specification examples")
        .iter()
        .filter_map(|example| match example.location() {
            PageLocation::Rule(code) if GEM_CODES.contains(&code) => Some((code, example)),
            PageLocation::Rule(_) | PageLocation::Notation | PageLocation::Gallery => None,
        })
        .collect();
    let mut covered_codes = std::collections::BTreeSet::new();
    let mut attempts = 0;
    let mut unnamed = 0;
    for (code, example) in &cases {
        let fixture = example.name().display();
        let input = &example.example().read().expect("gem rule example");
        let observed = completed_gem::Observation::parse(&parser, input);
        let source = observed.document();
        let diagnostics = talkbank_model::ErrorCollector::new();
        observed.report_copy(
            talkbank_model::validation::ReportCoverage::new(
                talkbank_model::RuleSelection::new(),
                talkbank_model::validation::AlignmentValidation::Structure,
            ),
            &diagnostics,
            talkbank_model::model::TranscriptName::Anonymous,
        );
        let completed = talkbank_model::CompletedDiagnostics::admit(diagnostics.into_vec())
            .expect("gem validation completed");
        let emitted = || observed.findings().iter().chain(completed.diagnostics());
        let fired = |code: &str| emitted().any(|error| error.code.as_str() == code);
        assert!(
            example
                .example()
                .claim()
                .holds_for(|claimed| fired(claimed.as_str())),
            "authored claim must hold before testing placement refusal: {}",
            fixture
        );
        // Passing a spec claim is not clean-parse evidence and never licenses
        // a merge or promotes recovery to valid CHAT.
        // These controls and single-rule mutations are untimed. Even a legal
        // nested or unlabelled gem is not a unique named, fully timed extent.
        // This admission contract does not relabel legal CHAT as invalid.
        assert!(
            source.utterances().all(|u| u.main.content.bullet.is_none()),
            "review admission expectations when timed examples are added: {}",
            fixture
        );
        // Only a parse without errors becomes a merge input; a syntax-error
        // example stops at admission, before any placement is attempted.
        let admitted = match observed.into_error_free() {
            Ok(admitted) => admitted,
            Err(talkbank_model::ParseRefusal::ParseErrors(_)) => {
                covered_codes.insert(*code);
                continue;
            }
            Err(other) => panic!("unexpected parser defect: {}: {other}", fixture),
        };
        // A real named header supplies the selector. Unnamed/lazy-only inputs
        // contribute their authored validation claim without a fabricated empty selector.
        let label = admitted.headers().find_map(|header| {
            let (Header::BeginGem { label: Some(label) } | Header::EndGem { label: Some(label) }) =
                header
            else {
                return None;
            };
            Some(label)
        });
        if let Some(label) = label {
            let parents = (0..admitted.utterances().count())
                .map(|i| DonorIdx::new(UtteranceIdx::new(i)))
                .collect();
            // An invalid spec example never reaches a merge, which reads only
            // valid transcripts: validation is its refusal.
            let Ok(admitted) = admitted.clone().align().validated(
                talkbank_model::RuleSelection::new(),
                &talkbank_model::NullErrorSink,
                talkbank_model::model::TranscriptName::Anonymous,
            ) else {
                // Refused by validation: the attempt's whole outcome.
                attempts += 1;
                covered_codes.insert(*code);
                continue;
            };
            let selected =
                SourceBoundDonorSelection::bind(&admitted, &admitted, &admitted, parents)
                    .expect("identity projection retains observed section structure");
            assert!(
                matches!(
                    selected.with_timed_gem_exterior(label.as_str()),
                    Err(MergeError::InvalidGemExterior)
                ),
                "untimed observed extent must refuse: {} ({label:?})",
                fixture
            );
            attempts += 1;
        } else {
            unnamed += 1;
        }
        covered_codes.insert(*code);
    }
    assert_eq!(
        covered_codes.len(),
        5,
        "all five authored gem-rule populations"
    );
    assert!(
        attempts > covered_codes.len() && unnamed > 0,
        "controls and mutations both exercised"
    );
}

//! Structural merge contracts from canonical source documents, not invented ASTs.
#![allow(clippy::expect_used, clippy::panic)]

#[path = "merge_timing_corpus.rs"]
mod timing_contracts;

#[path = "merge_metadata_corpus.rs"]
mod metadata_contracts;

use talkbank_model::ReadChatFile as _;
use talkbank_model::model::{ChatFile, Header, Line, SemanticEq, TranscriptName};
use talkbank_model::{ErrorFreeChatFile, NullErrorSink, RuleSelection, UtteranceIdx, WriteChat};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::test_error::valid_edit;
use talkbank_parser_tests::{
    chat_corpus::ChatCorpus,
    test_error::{refused_by_validation, strict_parse, strict_valid},
};
use talkbank_transform::transcript_merge::{
    DependentTierPreservation, DonorFate, DonorIdx, MergeError, MergeOrigin, OrderDecision,
    OutputIdx, OutputUtterance, ReferenceFate, ReferenceIdx, RelativeOrderConstraint,
    SourceBoundDonorSelection, default_strip_tiers, merge_chat_files_with_donor_selection,
};

// Test state talkbank-parser-tests-merge-corpus-state: the canonical reference corpus is read
// because its real headers, tiers and overlaps exercise projection and round-trip behavior. Parser
// and models are local.

/// Guards: timed reference speech rejects correspondence that reverses disjoint turns.
/// Kind: boundary
/// Not a type: the source-bound projection proves identity, while the actual interval ordering is a merge-admission obligation.
/// State: [talkbank-parser-tests-merge-corpus-state]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn timed_reference_refuses_correspondence_that_reverses_disjoint_speech() {
    let parser = TreeSitterParser::new().expect("parser");
    let path = talkbank_parser_tests::repo_paths::workspace_root()
        .join("corpus/reference/content/media-bullets.cha");
    let source = std::fs::read_to_string(&path).expect("canonical timed speech");
    let file = strict_parse(parser.parse_chat_file(&source)).expect("reference syntax");
    let valid = file
        .align()
        .validated(
            RuleSelection::new(),
            &NullErrorSink,
            TranscriptName::for_path(&path),
        )
        .expect("valid reference");
    let file = &valid;
    let before = file.to_chat_string();
    let turns: Vec<_> = file.utterances().collect();
    assert_eq!(turns.len(), 2);
    assert!(
        turns[0]
            .main
            .content
            .bullet
            .as_ref()
            .and_then(talkbank_model::BulletState::as_parsed)
            .expect("first timing")
            .timing
            .end_ms
            < turns[1]
                .main
                .content
                .bullet
                .as_ref()
                .and_then(talkbank_model::BulletState::as_parsed)
                .expect("second timing")
                .timing
                .start_ms
    );
    let retained = turns[0].main.speaker.clone();
    let mut reference = file.edit_copy();
    reference
        .lines_mut()
        .retain(|line| !matches!(line, Line::Utterance(u) if u.main.speaker != retained));
    let mut donor = file.edit_copy();
    donor
        .lines_mut()
        .retain(|line| !matches!(line, Line::Utterance(u) if u.main.speaker == retained));
    let reference_index = ReferenceIdx::new(UtteranceIdx::new(0));
    let donor_index = DonorIdx::new(UtteranceIdx::new(0));
    let reference = valid_edit(reference);
    let donor = valid_edit(donor);
    let selection = SourceBoundDonorSelection::bind(
        &reference,
        file,
        &donor,
        vec![DonorIdx::new(UtteranceIdx::new(1))],
    )
    .expect("source-preserving speaker projection")
    .with_relative_order(vec![RelativeOrderConstraint::DonorBefore {
        donor: donor_index,
        reference: reference_index,
    }])
    .expect("coordinate-consistent proposal is not a timing proof");
    let result =
        merge_chat_files_with_donor_selection(&selection, std::slice::from_ref(&retained), &[]);
    assert!(
        matches!(result, Err(MergeError::RelativeOrderTimingConflict { reference, donor })
        if reference == reference_index && donor == donor_index),
        "correspondence cannot reverse disjoint recorded speech: {result:?}"
    );
    let flagged = selection.with_flagged_draft_order();
    let result = merge_chat_files_with_donor_selection(&flagged, &[retained], &[]);
    assert!(
        matches!(result, Err(MergeError::RelativeOrderTimingConflict { reference, donor })
        if reference == reference_index && donor == donor_index),
        "review-draft permission cannot override contradictory timing: {result:?}"
    );
    assert_eq!(
        file.to_chat_string(),
        before,
        "refusal cannot retime the admitted source"
    );
}

/// Guards: an untimed review draft retains speech and exposes unresolved ordering.
/// Kind: policy
/// Not a type: the carried models cannot supply absent acoustic chronology, so the review outcome must preserve that uncertainty.
/// State: [talkbank-parser-tests-merge-corpus-state]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn reference_untimed_review_draft_preserves_speech_and_visible_uncertainty() {
    let path = talkbank_parser_tests::repo_paths::workspace_root()
        .join("corpus/reference/core/basic-conversation.cha");
    let parser = TreeSitterParser::new().expect("parser");
    let text = std::fs::read_to_string(&path).expect("reference");
    let file = strict_parse(parser.parse_chat_file(&text))
        .expect("reference parses")
        .align()
        .validated(
            RuleSelection::new(),
            &NullErrorSink,
            TranscriptName::for_path(&path),
        )
        .expect("valid reference");
    let source = &file;
    let retained = talkbank_model::SpeakerCode::new("CHI");
    let mut reference = source.edit_copy();
    reference
        .lines_mut()
        .retain(|line| !matches!(line, Line::Utterance(u) if u.main.speaker != retained));
    let mut donor = source.edit_copy();
    donor
        .lines_mut()
        .retain(|line| !matches!(line, Line::Utterance(u) if u.main.speaker == retained));
    assert!(source.utterances().all(|u| u.main.content.bullet.is_none()));
    let reference = valid_edit(reference);
    let donor = valid_edit(donor);
    let selection = SourceBoundDonorSelection::bind(
        &reference,
        source,
        &donor,
        vec![
            DonorIdx::new(UtteranceIdx::new(1)),
            DonorIdx::new(UtteranceIdx::new(3)),
        ],
    )
    .expect("original speaker projection");
    assert!(matches!(
        merge_chat_files_with_donor_selection(&selection, std::slice::from_ref(&retained), &[]),
        Err(MergeError::AmbiguousUtteranceOrder { .. })
    ));
    let selection = selection.with_flagged_draft_order();
    let merged = merge_chat_files_with_donor_selection(&selection, &[retained], &[])
        .expect("explicitly flagged review draft");
    assert!(merged.bullet_edits().next().is_none());
    // Each unresolved pair is a guess on the later output utterance, the first
    // donor turn, naming the reference turn serialized before it and that
    // turn's own output position: outputs 0 and 1, neither of them the
    // holder's position 2.
    assert!(merged.draft_order_reviews().is_empty());
    let OutputUtterance::Inserted(first_donor) = &merged.utterances()[2] else {
        panic!("the third output is the first donor turn");
    };
    assert_eq!(first_donor.donor(), DonorIdx::new(UtteranceIdx::new(0)));
    let guesses: Vec<_> = first_donor
        .order_decisions()
        .iter()
        .map(|decision| match decision {
            OrderDecision::Guess(guess) => (guess.reference(), guess.reference_output()),
            OrderDecision::GemExterior(_) => panic!("no gem policy here"),
        })
        .collect();
    assert_eq!(
        guesses,
        [0, 1].map(|i| (
            ReferenceIdx::new(UtteranceIdx::new(i)),
            OutputIdx::new(UtteranceIdx::new(i))
        ))
    );
    assert_eq!(
        merged.origins().collect::<Vec<_>>(),
        &[
            MergeOrigin::Retained(ReferenceIdx::new(UtteranceIdx::new(0))),
            MergeOrigin::Retained(ReferenceIdx::new(UtteranceIdx::new(1))),
            MergeOrigin::Inserted(DonorIdx::new(UtteranceIdx::new(0))),
            MergeOrigin::Inserted(DonorIdx::new(UtteranceIdx::new(1))),
        ]
    );
    for (u, origin) in merged.utterances_with_origin() {
        let original = match origin {
            MergeOrigin::Retained(i) => reference.utterances().nth(i.utterance().raw()),
            MergeOrigin::Inserted(i) => donor.utterances().nth(i.utterance().raw()),
        }
        .expect("source coordinate");
        assert!(
            u.semantic_eq(original),
            "drafting cannot edit speech or invent timing"
        );
    }
    let reported = merged.report(|_, _| panic!("complementary projections lose no speech"));
    for line in reported.file().lines() {
        if let Line::Header(header) = line {
            assert!(
                reference
                    .lines()
                    .iter()
                    .chain(donor.lines())
                    .any(|original| {
                        matches!(original, Line::Header(source)
                    if source.header().to_chat_string() == header.header().to_chat_string())
                    }),
                "no invented review header"
            );
        }
    }
}

/// Guards: a missing ID fails validation with the join's diagnostic, so no merge receives it.
/// Kind: policy
/// Not a type: recovery-free edit admission can retain a missing ID; that validation refuses it with the join's code is a rule over concrete headers.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn missing_id_spec_refuses_merge_with_original_join_diagnostic() {
    let parser = TreeSitterParser::new().expect("parser");
    let path = talkbank_parser_tests::repo_paths::workspace_root()
        .join("spec/rules/E522/participant-without-id.cha");
    let source = std::fs::read_to_string(path).expect("authored missing-ID spec");
    let errors = talkbank_model::ErrorCollector::new();
    let mut file = parser.parse_chat_file_streaming(&source, &errors);
    // A missing @ID is a validation finding, not a parse error: the parse
    // reports nothing, and validation reports the join's E522 once.
    assert!(errors.into_vec().is_empty(), "the parse itself is clean");
    let validation = talkbank_model::ErrorCollector::new();
    file.report(
        talkbank_model::validation::ReportCoverage::new(
            talkbank_model::RuleSelection::new(),
            talkbank_model::validation::AlignmentValidation::Structure,
        ),
        &validation,
        talkbank_model::model::TranscriptName::Anonymous,
    );
    let original_diagnostics: Vec<_> = validation
        .into_vec()
        .into_iter()
        .filter(|diagnostic| diagnostic.code == talkbank_model::ErrorCode::SpeakerNotDefined)
        .collect();
    assert_eq!(original_diagnostics.len(), 1);
    assert!(
        original_diagnostics[0].location.span().is_some(),
        "validation locates the missing @ID at its declaration"
    );
    // An admitted file can still reach the same state by an edit: the spec's
    // declaration with the child's @ID present parses without error, and
    // removing that @ID (an edit, not a parse) keeps the parse's locations.
    // The merge's own participant join must refuse it with the exact parse
    // diagnostic, location included.
    let with_id = source.replacen(
        "@ID:\teng|corpus|MOT",
        "@ID:\teng|corpus|CHI|||||Target_Child|||\n@ID:\teng|corpus|MOT",
        1,
    );
    assert_ne!(with_id, source, "the spec declares MOT's @ID");
    let mut located = strict_valid(parser.parse_chat_file(&with_id))
        .expect("the declaration with every @ID parses")
        .into_editable();
    located.document_mut().lines_mut().retain(|line| {
        !matches!(line, Line::Header(header)
            if matches!(header.as_ref(), Header::ID(id) if id.speaker.as_written() == "CHI"))
    });
    assert!(located.document().lines().semantic_eq(file.lines()));
    // The missing @ID is invalid CHAT, so the edited model never reaches a
    // merge: validation refuses it with the join's own diagnostic.
    let diagnostics = refused_by_validation(located);
    for expected in &original_diagnostics {
        assert!(
            diagnostics.iter().any(|d| d.code == expected.code),
            "validation keeps the join diagnostic {expected:?}: {diagnostics:?}"
        );
    }
}

// Test concurrency talkbank-parser-tests-merge-corpus-isolation: shared reference source snapshots
// are immutable. All model/proposal owners are local, and no worker, service or destination is
// used.

// Test state talkbank-parser-tests-merge-corpus-state-2: read-only canonical source bytes and
// local immutable admitted models. Parent proposals are in-memory external coordinate inputs, with
// no published corpus output.

/// Guards: Backward timed speech fails validation, so no merge route receives it
/// Kind: boundary
/// Not a type: merges read only valid transcripts (ErrorFreeDocument), so the type keeps this
///   file out; that the E362 example's starts (ten, eight, fifteen seconds) are refused as backward
///   timing is the validation rule checked here. Parse admission cannot establish chronological validity.
/// State: [talkbank-parser-tests-merge-corpus-state-2]
/// Concurrency: [talkbank-parser-tests-merge-corpus-isolation]
#[test]
fn backward_timing_spec_refuses_merge_without_sorting_source_turns() {
    let parser = TreeSitterParser::new().expect("parser");
    let path = talkbank_parser_tests::repo_paths::workspace_root()
        .join("spec/rules/E362/a-bullet-that-starts-before-the-previous-bullet.cha");
    let source = std::fs::read_to_string(path).expect("authored backwards-timing spec");
    // This input is syntactically parsed, not validation-admitted. Both model
    // entry points must refuse its ordering defect before issuing a merge.
    let file = strict_parse(parser.parse_chat_file(&source)).expect("spec syntax");
    let starts: Vec<_> = file
        .utterances()
        .map(|u| {
            u.main
                .content
                .bullet
                .as_ref()
                .and_then(talkbank_model::BulletState::as_parsed)
                .expect("spec timing")
                .timing
                .start_ms
        })
        .collect();
    assert_eq!(starts, [10000, 8000, 15000]);
    // Backward timing is invalid CHAT (E362), so neither merge route can
    // receive this file: validation is its refusal.
    let failure = file
        .align()
        .validated(
            talkbank_model::RuleSelection::new(),
            &talkbank_model::NullErrorSink,
            talkbank_model::model::TranscriptName::Anonymous,
        )
        .expect_err("backward timing is invalid");
    assert!(
        failure
            .diagnostics()
            .iter()
            .any(|d| d.code == talkbank_model::ErrorCode::TimestampBackwards)
    );
}

/// Guards: Mixed timing refuses timed placement while preserving known source order
/// Kind: policy
/// Not a type: ErrorFreeDocument carries a validity proof, validated source owners retain completed
///   alignment, and SourceBoundDonorSelection binds selected rows, parent coordinates and the
///   reference before policies can be attached. Source order and timed exterior are separate
///   capabilities. Immutable input borrows remove five serialization replays across the two timing
///   contracts. E732_1 has one timed and one untimed turn. Timed merging must name the second
///   original turn as unpositioned, while source-order merging retains both exact source payloads
///   and no bullet edits.
/// State: [talkbank-parser-tests-merge-corpus-state-2]
/// Concurrency: [talkbank-parser-tests-merge-corpus-isolation]
#[test]
fn canonical_mixed_timing_refuses_to_invent_retained_turn_positions() {
    use talkbank_transform::transcript_merge::merge_chat_files;
    let parser = TreeSitterParser::new().expect("parser");
    let path = talkbank_parser_tests::repo_paths::workspace_root()
        .join("spec/rules/E732/untimed-utterance-control.cha");
    let source = std::fs::read_to_string(&path).expect("authored mixed-timing spec");
    let file = strict_parse(parser.parse_chat_file(&source)).expect("spec syntax");
    let valid = file
        .align()
        .validated(
            RuleSelection::new(),
            &NullErrorSink,
            TranscriptName::for_path(&path),
        )
        .expect("E732 default-mode control is legal CHAT");
    let file = &valid;
    let times: Vec<_> = file
        .utterances()
        .map(|u| {
            u.main
                .content
                .bullet
                .as_ref()
                .and_then(talkbank_model::BulletState::as_parsed)
                .map(|b| b.timing.start_ms)
        })
        .collect();
    assert_eq!(times, [Some(1000), None]);
    let retained = file.unique_utterance_speakers();
    let result = merge_chat_files(file, file, &retained, &[]);
    assert!(
        matches!(result,
        Err(MergeError::UnpositionedUtterance { origin: MergeOrigin::Retained(index) })
            if index == ReferenceIdx::new(UtteranceIdx::new(1))),
        "timed merge must refuse original untimed turn 1: {result:?}"
    );
    let ordered = talkbank_transform::transcript_merge::merge_chat_files_by_source_order(
        file,
        file,
        &retained,
        &[],
    )
    .expect("one retained source already supplies the order of its own turns");
    assert_eq!(
        ordered.origins().collect::<Vec<_>>(),
        [
            MergeOrigin::Retained(ReferenceIdx::new(UtteranceIdx::new(0))),
            MergeOrigin::Retained(ReferenceIdx::new(UtteranceIdx::new(1))),
        ]
    );
    for ((actual, _), original) in ordered.utterances_with_origin().zip(file.utterances()) {
        assert!(
            actual.semantic_eq(original),
            "source order cannot invent a time bullet"
        );
    }
    assert!(ordered.bullet_edits().next().is_none());
}

/// Guards: Source-bound selection admits actual identity and rejects raw coordinate faults
/// Kind: boundary
/// Not a type: ErrorFreeDocument carries a validity proof, validated source owners retain completed
///   alignment, and SourceBoundDonorSelection binds selected rows, parent coordinates and the
///   reference before policies can be attached. Source order and timed exterior are separate
///   capabilities. Immutable input borrows remove five serialization replays across the two timing
///   contracts. Native reference models must bind their exact parent population or refuse actual
///   timeline reversal. External extra, out-of-range and reversed parent arrays must be rejected
///   before an admitted selection exists. Those raw coordinate vectors intentionally enter the
///   admission boundary.
/// State: [talkbank-parser-tests-merge-corpus-state-2]
/// Concurrency: [talkbank-parser-tests-merge-corpus-isolation]
#[test]
fn reference_donor_selection_binds_identity_and_refuses_invalid_coordinates() {
    let parser = TreeSitterParser::new().expect("parser");
    let corpus = ChatCorpus::reference().expect("reference corpus");
    let mut admitted = 0;
    let mut invalid_coordinates = 0;
    for fixture in corpus.fixtures() {
        let file =
            strict_valid(parser.parse_chat_file(fixture.source())).expect("reference parses");
        let count = file.utterances().count();
        let parents: Vec<_> = (0..count)
            .map(|i| DonorIdx::new(UtteranceIdx::new(i)))
            .collect();
        let mut previous_start = None;
        let mut reversed = false;
        for bullet in file.utterances().filter_map(|u| {
            u.main
                .content
                .bullet
                .as_ref()
                .and_then(talkbank_model::BulletState::as_parsed)
        }) {
            reversed |= previous_start.is_some_and(|start| start > bullet.timing.start_ms);
            previous_start = Some(bullet.timing.start_ms);
        }
        // Binding does not inspect the reference; the document stands in.
        match SourceBoundDonorSelection::bind(&file, &file, &file, parents.clone()) {
            Ok(selection) => {
                assert!(
                    !reversed,
                    "reversed original must refuse: {}",
                    fixture.path().display()
                );
                assert_eq!(selection.parents(), parents);
                admitted += 1;
            }
            Err(MergeError::InvalidDonorSelection) => assert!(
                reversed,
                "identity selection must retain valid source coordinates: {}",
                fixture.path().display()
            ),
            Err(error) => panic!("unexpected identity selection failure: {error}"),
        }
        let mut extra = parents.clone();
        extra.push(DonorIdx::new(UtteranceIdx::new(count)));
        assert!(
            matches!(
                SourceBoundDonorSelection::bind(&file, &file, &file, extra),
                Err(MergeError::InvalidDonorSelection)
            ),
            "parent count must match selection"
        );
        if count > 0 {
            let mut outside = parents.clone();
            outside[0] = DonorIdx::new(UtteranceIdx::new(count));
            assert!(
                matches!(
                    SourceBoundDonorSelection::bind(&file, &file, &file, outside),
                    Err(MergeError::InvalidDonorSelection)
                ),
                "parent must exist in bound original"
            );
            invalid_coordinates += 1;
        }
        if count > 1 {
            let mut backwards = parents;
            backwards.reverse();
            assert!(
                matches!(
                    SourceBoundDonorSelection::bind(&file, &file, &file, backwards),
                    Err(MergeError::InvalidDonorSelection)
                ),
                "selection cannot reverse source parents"
            );
        }
    }
    assert!(
        admitted > 0 && invalid_coordinates > 0,
        "nonvacuous source-bound witnesses"
    );
}

/// Guards: reference-population merges retain speech, metadata and complete fate and loss receipts.
/// Kind: transcript
/// Not a type: validated source selection cannot establish the assembled payload, emitted wire bytes or the reporting policy for omitted speech.
/// State: [talkbank-parser-tests-merge-corpus-state]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn reference_retain_all_merge_preserves_speech_and_total_provenance() {
    let parser = TreeSitterParser::new().expect("parser");
    let corpus = ChatCorpus::reference().expect("reference corpus");
    let mut admitted = 0;
    let mut ambiguous_speakers = 0;
    let mut stripped_tiers = 0;
    let mut repeated_drops = 0;
    let mut overlap_drop_refusals = 0;
    for fixture in corpus.fixtures() {
        let file =
            strict_parse(parser.parse_chat_file(fixture.source())).expect("reference parses");
        // Body headers from two sources need a separate section-placement
        // ruling. This contract isolates speech retention, not header deduping.
        let mut in_body = false;
        let mut body_headers = false;
        for line in file.lines() {
            match line {
                Line::Record(record) => panic!("a test fixture holds a file record: {record:?}"),
                Line::Unreadable(line) => {
                    panic!(
                        "a test fixture holds an unreadable line: {:?}",
                        line.bytes()
                    )
                }
                Line::Utterance(_) => in_body = true,
                Line::Header(header) => {
                    body_headers |= in_body && !matches!(header.as_ref(), Header::End);
                    body_headers |= matches!(
                        header.as_ref(),
                        Header::BeginGem { .. } | Header::EndGem { .. } | Header::LazyGem { .. }
                    );
                }
            }
        }
        if body_headers || file.utterances().next().is_none() {
            continue;
        }
        let Ok(valid) = file.align().validated(
            RuleSelection::new(),
            &NullErrorSink,
            TranscriptName::Anonymous,
        ) else {
            continue;
        };
        let file = &valid;
        let count = file.utterances().count();
        let parents: Vec<_> = (0..count)
            .map(|i| DonorIdx::new(UtteranceIdx::new(i)))
            .collect();
        let selection = SourceBoundDonorSelection::bind(file, file, file, parents.clone())
            .expect("validated source admits identity selection");
        let retained = file.unique_utterance_speakers();
        assert!(
            matches!(merge_chat_files_with_donor_selection(&selection, &[], &[]),
            Err(MergeError::RetainSpeakersMissing { retain }) if retain.is_empty()),
            "nonempty reference cannot admit an empty retain set"
        );
        if retained.len() > 1 {
            let first = &retained[..1];
            let conflicting = file
                .utterances()
                .find(|u| !first.contains(&u.main.speaker))
                .expect("second speaker witness");
            assert!(
                matches!(merge_chat_files_with_donor_selection(&selection, first, &[]),
                Err(MergeError::AmbiguousSpeaker { speaker }) if speaker == conflicting.main.speaker),
                "both sources carrying an unretained speaker requires adjudication"
            );
            ambiguous_speakers += 1;
        }
        let merged = merge_chat_files_with_donor_selection(&selection, &retained, &[])
            .unwrap_or_else(|error| {
                panic!("retain-all merge {}: {error}", fixture.path().display())
            });
        assert_eq!(
            merged.reference_fates(),
            vec![ReferenceFate::Retained; count]
        );
        assert_eq!(
            merged.donor_fates(),
            vec![DonorFate::ExcludedByRetain; count]
        );
        assert_eq!(merged.utterances_with_origin().count(), count);
        for (i, ((output, origin), original)) in merged
            .utterances_with_origin()
            .zip(file.utterances())
            .enumerate()
        {
            let index = ReferenceIdx::new(UtteranceIdx::new(i));
            assert_eq!(origin, MergeOrigin::Retained(index));
            assert!(
                original.semantic_eq(output),
                "selected speech and dependent tiers survive"
            );
            assert_eq!(merged.reference_fate(index), Some(&ReferenceFate::Retained));
            assert_eq!(
                merged.donor_fate(DonorIdx::new(UtteranceIdx::new(i))),
                Some(&DonorFate::ExcludedByRetain)
            );
        }
        assert_eq!(
            merged.reference_fate(ReferenceIdx::new(UtteranceIdx::new(count))),
            None
        );
        assert_eq!(
            merged.donor_fate(DonorIdx::new(UtteranceIdx::new(count))),
            None
        );
        assert_eq!(merged.dropped_not_retained().count(), 0);
        assert_eq!(merged.excluded_by_retain().count(), count);
        assert!(merged.bullet_edits().next().is_none());
        assert!(merged.draft_order_reviews().is_empty());
        assert!(merged.gem_exterior_placements().next().is_none());
        let reported = merged.report(|_, _| panic!("retain-all cannot drop speech"));
        let output = reported.file().to_chat_string();
        let reparsed =
            strict_valid(parser.parse_chat_file(&output)).expect("reported merge parses");
        assert!(
            reported.file().semantic_eq(&reparsed),
            "reported wire semantics"
        );
        assert!(
            reported.into_file().semantic_eq(&reparsed),
            "consuming report preserves semantics"
        );
        stripped_tiers += donor_insertion_preserves_selected_payload(file, &parents, &parser);
        empty_donor_selection_preserves_participant_refusal(file);
        if retained.len() > 1 {
            reconstruct_speaker_partition(file, &parser);
            if fixture.path().ends_with("core/basic-conversation.cha")
                || fixture.path().ends_with("languages/eng-conversation.cha")
                || fixture.path().ends_with("ca/overlaps.cha")
            {
                repeated_drops += selected_reference_speech_reports_every_drop(
                    file,
                    &parser,
                    fixture.path().ends_with("ca/overlaps.cha"),
                );
                overlap_drop_refusals += usize::from(fixture.path().ends_with("ca/overlaps.cha"));
            }
        }
        admitted += 1;
    }
    assert!(
        admitted > 0,
        "reference corpus must witness validated retain-all merges"
    );
    assert!(
        ambiguous_speakers > 0,
        "reference corpus must witness ambiguous speaker refusal"
    );
    assert!(
        stripped_tiers > 0,
        "reference corpus must witness actual donor-tier removal"
    );
    assert_eq!(
        repeated_drops, 2,
        "both conversation controls must report repeated speaker loss"
    );
    assert_eq!(
        overlap_drop_refusals, 1,
        "CA control must refuse unmatched overlap"
    );
    eprintln!(
        "validated retain-all merge witnesses: {admitted}; ambiguous speaker refusals: {ambiguous_speakers}"
    );
}

/// Exercise the mandatory reporting transition with an empty donor projection.
/// All speech, metadata and expected counts come from the admitted reference.
fn selected_reference_speech_reports_every_drop(
    source: &talkbank_model::ErrorFreeChatFile<talkbank_model::validation::ValidChatFile>,
    parser: &TreeSitterParser,
    leaves_unmatched_overlap: bool,
) -> usize {
    use talkbank_transform::transcript_merge::merge_chat_files_by_source_order;

    let retained = &source
        .utterances()
        .next()
        .expect("nonempty source")
        .main
        .speaker;
    let mut donor = source.edit_copy();
    donor.lines_mut().retain(|line| match line {
        Line::Record(record) => panic!("a test fixture holds a file record: {record:?}"),
        Line::Unreadable(line) => {
            panic!(
                "a test fixture holds an unreadable line: {:?}",
                line.bytes()
            )
        }
        Line::Utterance(_) => false,
        Line::Header(header) => {
            if let Header::ID(id) = header.as_ref() {
                id.speaker.written() == Some(retained)
            } else {
                true
            }
        }
    });
    for line in donor.lines_mut() {
        if let Line::Header(header) = line
            && let Header::Participants { entries } = header.header_mut()
        {
            *entries = talkbank_model::model::ParticipantEntries::new(
                entries
                    .iter()
                    .filter(|entry| &entry.speaker_code == retained)
                    .cloned()
                    .collect(),
            );
        }
    }
    let expected_drops: Vec<_> = source
        .utterances()
        .enumerate()
        .filter(|(_, utterance)| &utterance.main.speaker != retained)
        .map(|(index, _)| ReferenceIdx::new(UtteranceIdx::new(index)))
        .collect();
    let expected_counts: Vec<_> = source
        .unique_utterance_speakers()
        .into_iter()
        .filter(|speaker| speaker != retained)
        .map(|speaker| {
            let count = source
                .utterances()
                .filter(|u| u.main.speaker == speaker)
                .count();
            (speaker, count)
        })
        .collect();
    let donor = valid_edit(donor);
    let result =
        merge_chat_files_by_source_order(source, &donor, std::slice::from_ref(retained), &[]);
    if leaves_unmatched_overlap {
        assert!(
            matches!(result, Err(MergeError::InvalidOutput(failure))
            if !failure.has_internal_failure() && failure.diagnostics().iter()
                .any(|error| error.code == talkbank_model::ErrorCode::UnbalancedOverlap)),
            "dropping the other half of an overlap cannot produce an admitted merge"
        );
        return 0;
    }
    let merged = result.expect("explicit reference selection with no competing donor speech");
    assert_eq!(
        merged.dropped_not_retained().collect::<Vec<_>>(),
        expected_drops
    );
    assert_eq!(merged.dropped_speakers(), expected_counts);
    for (index, utterance) in source.utterances().enumerate() {
        let expected = if &utterance.main.speaker == retained {
            ReferenceFate::Retained
        } else {
            ReferenceFate::DroppedNotRetained {
                speaker: utterance.main.speaker.clone(),
            }
        };
        assert_eq!(
            merged.reference_fate(ReferenceIdx::new(UtteranceIdx::new(index))),
            Some(&expected)
        );
    }
    let mut reports = Vec::new();
    let reported = merged.report(|speaker, count| reports.push((speaker.clone(), count)));
    assert_eq!(
        reports, expected_counts,
        "report transition delivers each loss exactly once"
    );
    let expected_speech: Vec<_> = source
        .utterances()
        .filter(|u| &u.main.speaker == retained)
        .collect();
    let output = reported.into_file();
    assert_eq!(output.utterances().count(), expected_speech.len());
    for (actual, expected) in output.utterances().zip(expected_speech) {
        assert!(
            actual.semantic_eq(expected),
            "selected speech and tiers stay unchanged"
        );
    }
    let reparsed =
        strict_valid(parser.parse_chat_file(&output.unvalidated_text().into_unvalidated_string()))
            .expect("reported selection output parses");
    assert!(output.semantic_eq(&reparsed));
    expected_counts
        .iter()
        .filter(|(_, count)| *count > 1)
        .count()
}

/// Both projections descend from one source, so original adjacency is evidence
/// of structural order. It is not an assertion about acoustic precedence.
fn reconstruct_speaker_partition(
    source: &talkbank_model::ErrorFreeChatFile<talkbank_model::validation::ValidChatFile>,
    parser: &TreeSitterParser,
) {
    let retained = source
        .utterances()
        .next()
        .expect("nonempty source")
        .main
        .speaker
        .clone();
    let mut reference = source.edit_copy();
    reference.lines_mut().retain(|line| match line {
        Line::Record(record) => panic!("a test fixture holds a file record: {record:?}"),
        Line::Unreadable(line) => {
            panic!(
                "a test fixture holds an unreadable line: {:?}",
                line.bytes()
            )
        }
        Line::Header(_) => true,
        Line::Utterance(u) => u.main.speaker == retained,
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
        Line::Header(_) => true,
        Line::Utterance(u) => u.main.speaker != retained,
    });
    let mut parents = Vec::new();
    let mut origins = Vec::new();
    let mut proposals = Vec::new();
    let mut reference_count = 0;
    let mut donor_count = 0;
    for (parent, utterance) in source.utterances().enumerate() {
        let origin = if utterance.main.speaker == retained {
            let index = ReferenceIdx::new(UtteranceIdx::new(reference_count));
            reference_count += 1;
            MergeOrigin::Retained(index)
        } else {
            let index = DonorIdx::new(UtteranceIdx::new(donor_count));
            donor_count += 1;
            parents.push(DonorIdx::new(UtteranceIdx::new(parent)));
            MergeOrigin::Inserted(index)
        };
        if let Some(previous) = origins.last().copied() {
            match (previous, origin) {
                (MergeOrigin::Retained(reference), MergeOrigin::Inserted(donor)) => {
                    proposals.push(RelativeOrderConstraint::ReferenceBefore { reference, donor })
                }
                (MergeOrigin::Inserted(donor), MergeOrigin::Retained(reference)) => {
                    proposals.push(RelativeOrderConstraint::DonorBefore { donor, reference })
                }
                (MergeOrigin::Retained(_), MergeOrigin::Retained(_))
                | (MergeOrigin::Inserted(_), MergeOrigin::Inserted(_)) => {}
            }
        }
        origins.push(origin);
    }
    assert!(reference_count > 0 && donor_count > 0 && !proposals.is_empty());
    // A speaker partition can break a rule the whole file keeps (an overlap
    // whose partner went to the other half); such a half is invalid CHAT and
    // no merge can receive it.
    let valid = |edit: talkbank_model::ChatFileEdit| {
        edit.admit()
            .expect("recovery-free speaker partition")
            .validated(
                talkbank_model::RuleSelection::new(),
                &talkbank_model::NullErrorSink,
                talkbank_model::model::TranscriptName::Anonymous,
            )
            .ok()
    };
    let (Some(reference), Some(donor)) = (valid(reference), valid(donor)) else {
        return;
    };
    let bind = || {
        SourceBoundDonorSelection::bind(&reference, source, &donor, parents.clone())
            .expect("speaker projection preserves source/header coordinates")
    };
    let mut contradictory = proposals.clone();
    contradictory.push(match proposals[0] {
        RelativeOrderConstraint::ReferenceBefore { reference, donor } => {
            RelativeOrderConstraint::DonorBefore { donor, reference }
        }
        RelativeOrderConstraint::DonorBefore { donor, reference } => {
            RelativeOrderConstraint::ReferenceBefore { reference, donor }
        }
    });
    assert!(
        matches!(
            bind().with_relative_order(contradictory),
            Err(MergeError::InvalidRelativeOrder)
        ),
        "contradictory source order must refuse"
    );
    let selection = bind()
        .with_relative_order(proposals)
        .expect("original source adjacency is consistent");
    let merged =
        merge_chat_files_with_donor_selection(&selection, std::slice::from_ref(&retained), &[])
            .expect("complementary speaker projections reconstruct source order");
    assert_eq!(merged.origins().collect::<Vec<_>>(), origins);
    assert_eq!(
        merged.reference_fates(),
        vec![ReferenceFate::Retained; reference_count]
    );
    assert_eq!(merged.donor_fates(), vec![DonorFate::Inserted; donor_count]);
    for ((actual, _), original) in merged.utterances_with_origin().zip(source.utterances()) {
        assert!(
            actual.semantic_eq(original),
            "partition reconstruction preserves all speech and tiers"
        );
    }
    assert!(merged.bullet_edits().next().is_none());
    assert!(merged.draft_order_reviews().is_empty());
    let reported = merged.report(|_, _| panic!("complementary partition omits no speech"));
    let parsed = strict_valid(parser.parse_chat_file(&reported.file().to_chat_string()))
        .expect("reconstructed partition output parses");
    assert!(reported.file().semantic_eq(&parsed));
}

/// Project an actual document to its existing opening metadata, then insert
/// its source-bound speech, selected under `parents`. No timing, lexical
/// content or speaker is invented.
fn donor_insertion_preserves_selected_payload(
    donor: &talkbank_model::ErrorFreeChatFile<talkbank_model::validation::ValidChatFile>,
    parents: &[DonorIdx],
    parser: &TreeSitterParser,
) -> usize {
    let mut reference = donor.edit_copy();
    reference
        .document_mut()
        .lines_mut()
        .retain(|line| matches!(line, Line::Header(_)));
    // The header-only projection of a timed, media-linked transcript has no
    // timing, which is invalid CHAT; no merge can receive it, so only the
    // other references exercise donor insertion here.
    let Ok(reference) = reference
        .admit()
        .expect("recovery-free header projection")
        .validated(
            talkbank_model::RuleSelection::new(),
            &talkbank_model::NullErrorSink,
            talkbank_model::model::TranscriptName::Anonymous,
        )
    else {
        return 0;
    };
    let selection = SourceBoundDonorSelection::bind(&reference, donor, donor, parents.to_vec())
        .expect("validated source admits identity selection");
    let default_strip = default_strip_tiers();
    let mut total_stripped = 0;
    for strip in [&[][..], default_strip.as_slice()] {
        let merged = merge_chat_files_with_donor_selection(&selection, &[], strip)
            .expect("header-only reference admits source-bound donor speech");
        assert!(merged.reference_fates().is_empty());
        assert_eq!(merged.donor_fates().len(), donor.utterances().count());
        assert_eq!(
            merged.utterances_with_origin().count(),
            donor.utterances().count()
        );
        assert_eq!(merged.excluded_by_retain().count(), 0);
        for (i, ((output, origin), source)) in merged
            .utterances_with_origin()
            .zip(donor.utterances())
            .enumerate()
        {
            let index = DonorIdx::new(UtteranceIdx::new(i));
            assert_eq!(origin, MergeOrigin::Inserted(index));
            assert!(
                output.main.semantic_eq(&source.main),
                "donor main tier must be untouched"
            );
            assert!(
                output
                    .preceding_headers
                    .semantic_eq(&source.preceding_headers)
            );
            let kept = source
                .dependent_tiers
                .iter()
                .filter(|tier| !strip.iter().any(|kind| kind == tier.kind()));
            let removed = source.dependent_tiers.len() - kept.clone().count();
            assert_eq!(merged.donor_fate(index), Some(&DonorFate::Inserted));
            let OutputUtterance::Inserted(receipt) = &merged.utterances()[i] else {
                panic!("a header-only reference makes every output a donor utterance");
            };
            assert_eq!(
                receipt.dependent_tiers(),
                DependentTierPreservation::removed(removed),
                "the output receipt counts the tiers actually stripped"
            );
            assert_eq!(output.dependent_tiers.len(), kept.clone().count());
            for (actual, expected) in output.dependent_tiers.iter().zip(kept) {
                assert!(
                    actual.semantic_eq(expected),
                    "unstripped tiers retain content and order"
                );
            }
            if strip.is_empty() {
                assert!(
                    output.semantic_eq(source),
                    "no-strip donor insertion is unchanged"
                );
            }
            total_stripped += removed;
        }
        assert!(
            merged.bullet_edits().next().is_none(),
            "insertion cannot invent timestamps"
        );
        let reported = merged.report(|_, _| panic!("header-only reference cannot drop speech"));
        let reparsed = strict_valid(parser.parse_chat_file(&reported.file().to_chat_string()))
            .expect("inserted donor output parses");
        assert!(
            reported.file().semantic_eq(&reparsed),
            "inserted donor wire semantics"
        );
    }
    total_stripped
}

/// Omitting donor speech does not erase its original participant declarations.
fn empty_donor_selection_preserves_participant_refusal(
    reference: &talkbank_model::ErrorFreeChatFile<talkbank_model::validation::ValidChatFile>,
) {
    let mut selected = reference.edit_copy();
    selected
        .document_mut()
        .lines_mut()
        .retain(|line| matches!(line, Line::Header(_)));
    // A header-only selection of a timed, media-linked transcript is invalid
    // CHAT (no timing), so no merge can receive it; only the others reach
    // the participant check.
    let Ok(selected) = selected
        .admit()
        .expect("recovery-free header projection")
        .validated(
            talkbank_model::RuleSelection::new(),
            &talkbank_model::NullErrorSink,
            talkbank_model::model::TranscriptName::Anonymous,
        )
    else {
        return;
    };
    let empty_donor = SourceBoundDonorSelection::bind(reference, reference, &selected, Vec::new())
        .expect("omitting all donor speech retains original opening header coordinates");
    let retained = reference
        .utterances()
        .next()
        .expect("admitted nonempty source")
        .main
        .speaker
        .clone();
    let result = merge_chat_files_with_donor_selection(
        &empty_donor,
        std::slice::from_ref(&retained),
        &default_strip_tiers(),
    );
    if reference.utterances().any(|u| u.main.speaker != retained) {
        match result {
            Err(MergeError::ParticipantAlreadyDeclared {
                speaker,
                file1_role,
                donor_role,
            }) => {
                assert_ne!(speaker, retained);
                assert!(reference.utterances().any(|u| u.main.speaker == speaker));
                assert_eq!(
                    file1_role, donor_role,
                    "even identical metadata cannot erase live speech"
                );
            }
            other => panic!("omitted speech must not hide participant collision: {other:?}"),
        }
    } else {
        let merged = result.expect("all live reference speakers retained");
        assert!(merged.donor_fates().is_empty());
        assert_eq!(
            merged.reference_fates(),
            vec![ReferenceFate::Retained; reference.utterances().count()]
        );
    }
}

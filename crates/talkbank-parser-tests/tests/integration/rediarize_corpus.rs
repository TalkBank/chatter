//! Rediarization policy over source-backed CHAT and admitted external timelines.
#![allow(clippy::expect_used)]

use std::collections::HashSet;
use talkbank_model::model::{Header, SemanticEq};
use talkbank_model::{ErrorCode, SpeakerCode, WriteChat};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::{
    chat_corpus::ChatCorpus, repo_paths::workspace_root, test_error::strict_valid,
};
use talkbank_transform::rediarize::{
    ContestedThreshold, DiarizationTimeline, DiarizationTurn, FlagReason, RediarizeSummary,
    TimeSpanMs, parse_turns_json, rediarize, rediarize_content,
};

/// Absence of diarization and a single externally supplied track are different
/// claims. The latter's intervals are copied from actual source bullets.
enum TimelineCase {
    Absent,
    OneTrack(SpeakerCode),
}

// Test state talkbank-parser-tests-rediarize-corpus-state: committed reference or authored
// specification files supply the exact source bytes. Each invocation owns native parsers typed
// transitions serde buffers candidate edits and completed findings. There are no process network
// clock or mutable environment effects. Report sink failure uses private standard-library bounded
// slices.

/// Guards: External timing JSON refuses inversion and unknown fields before timeline use
/// Kind: wire
/// Not a type: Admission constructors retain real producer evidence. Edits consume authority and
///   require readmission. Computed projection timeline and split capabilities stay tied to their
///   actual source owner. No fixture can invent a successful admitted model. Actual canonical
///   bullet endpoints drive valid touching inverted second-row and typo-field JSON. Constructor
///   types cannot predict those external bytes or the original row index.
/// State: [talkbank-parser-tests-rediarize-corpus-state]
/// Concurrency: [fresh-source-reads]
#[test]
fn reference_timing_wire_refuses_inversion_before_timeline_admission() {
    use talkbank_transform::rediarize::TurnsJsonError;
    let parser = TreeSitterParser::new().expect("parser");
    let text = std::fs::read_to_string(
        workspace_root().join("corpus/reference/content/media-bullets.cha"),
    )
    .expect("canonical timed reference");
    let chat = strict_valid(parser.parse_chat_file(&text)).expect("reference syntax");
    let bullet = chat
        .utterances()
        .find_map(|u| {
            u.main
                .content
                .bullet
                .as_ref()
                .and_then(talkbank_model::BulletState::as_parsed)
        })
        .expect("reference timing witness");
    let start = bullet.timing.start_ms;
    let end = bullet.timing.end_ms;
    assert!(
        start < end,
        "positive source interval for inversion control"
    );
    let turn = serde_json::json!({"track": "TRACK", "start_ms": start, "end_ms": end});
    let valid = serde_json::json!({"turns": [turn]});
    let admitted = parse_turns_json(&valid.to_string()).expect("valid wire control");
    assert!(
        admitted.source().is_none(),
        "absent producer label stays unknown"
    );
    assert_eq!(admitted.timeline().turns().len(), 1);
    let span = admitted.timeline().turns()[0].span();
    assert_eq!(span.overlap_ms(&span), end - start);
    let touching = TimeSpanMs::new(end, end).expect("empty boundary interval");
    assert_eq!(
        span.overlap_ms(&touching),
        0,
        "half-open intervals have no boundary overlap"
    );
    let mut inverted = turn.clone();
    inverted["start_ms"] = end.into();
    inverted["end_ms"] = start.into();
    let wire = serde_json::json!({"turns": [turn, inverted]});
    assert!(
        matches!(
            parse_turns_json(&wire.to_string()),
            Err(TurnsJsonError::InvertedTurn { index: 1, .. })
        ),
        "refusal identifies the original second turn, not a sorted position"
    );
    let mut unknown = valid;
    unknown["turns"][0]["strat_ms"] = start.into();
    assert!(
        matches!(
            parse_turns_json(&unknown.to_string()),
            Err(TurnsJsonError::Json(_))
        ),
        "unknown timing fields cannot silently disappear at admission"
    );
}

/// Guards: Reattribution retains birth metadata and reports an orphaned participant
/// Kind: policy
/// Not a type: Admission constructors retain real producer evidence. Edits consume authority and
///   require readmission. Computed projection timeline and split capabilities stay tied to their
///   actual source owner. No fixture can invent a successful admitted model. Actual E524 source and
///   changed diarization ownership must preserve the birth header emit E524 and refuse serialized
///   invalid output through the public pipeline.
/// State: [talkbank-parser-tests-rediarize-corpus-state]
/// Concurrency: [fresh-source-reads]
#[test]
fn birth_header_spec_survives_reattribution_as_reported_error_not_silent_loss() {
    let parser = TreeSitterParser::new().expect("parser");
    let text = talkbank_parser_tests::repo_paths::spec_example(
        "rules/E524/birth-for-a-declared-participant-timed.cha",
    );
    let source = strict_valid(parser.parse_chat_file(&text)).expect("legal control parses");
    let utterance = source.utterances().next().expect("timed control utterance");
    let bullet = utterance
        .main
        .content
        .bullet
        .as_ref()
        .and_then(talkbank_model::BulletState::as_parsed)
        .expect("spec timing");
    let span =
        TimeSpanMs::new(bullet.timing.start_ms, bullet.timing.end_ms).expect("spec interval");
    let original = DiarizationTimeline::new(vec![
        DiarizationTurn::new(utterance.main.speaker.clone(), span).expect("source speaker token"),
    ]);
    let (unchanged, outcome) = rediarize_content(
        &text,
        talkbank_model::model::TranscriptName::Anonymous,
        &original,
        None,
    )
    .expect("identity attribution keeps valid birth reference");
    assert_eq!(outcome.reassigned, 0);
    let parsed = strict_valid(parser.parse_chat_file(&unchanged)).expect("identity output parses");
    assert!(source.semantic_eq(&parsed));

    let renamed = DiarizationTimeline::new(vec![
        DiarizationTurn::new(SpeakerCode::new("TRACK"), span).expect("control track"),
    ]);
    // Retargeting the only speaker leaves @Birth naming an undeclared
    // participant. The header is neither dropped nor retargeted, so the
    // rewritten transcript fails validation, and an invalid result is
    // refused rather than returned.
    let errors = talkbank_model::ErrorCollector::new();
    let Err(talkbank_transform::PipelineError::Validation(diagnostics)) =
        rediarize(&source, &renamed, None, &errors)
    else {
        panic!("an orphaned birth header must refuse the rewritten transcript");
    };
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(
        diagnostics[0].code,
        ErrorCode::UndeclaredQualifiedParticipant
    );
    assert_eq!(errors.into_vec(), diagnostics);
    match rediarize_content(
        &text,
        talkbank_model::model::TranscriptName::Anonymous,
        &renamed,
        None,
    ) {
        Err(talkbank_transform::PipelineError::Validation(actual)) => {
            assert_eq!(actual, diagnostics)
        }
        other => panic!("orphaned birth header must refuse serialized output: {other:?}"),
    }
    let invalid = talkbank_parser_tests::repo_paths::spec_example(
        "rules/E524/birth-unknown-participant-timed.cha",
    );
    match rediarize_content(
        &invalid,
        talkbank_model::model::TranscriptName::Anonymous,
        &original,
        None,
    ) {
        // The participant join's findings are validation's, so the input
        // is refused by its validation, not by its parse.
        Err(talkbank_transform::PipelineError::Validation(errors)) => assert!(
            errors
                .iter()
                .any(|e| e.code == ErrorCode::UndeclaredQualifiedParticipant)
        ),
        other => panic!("authored invalid birth reference must refuse the input: {other:?}"),
    }
}

// Test concurrency reference-corpus-oncelock: fixture text comes from ChatCorpus, whose parsed
// admission is cached in a OnceLock (process-wide for the reference corpus) and is immutable
// afterwards; each parser, candidate edit and observation belongs to the test.

/// Guards: Contested ownership unions duplicate track intervals and preserves cross-track duration
/// Kind: contract
/// Not a type: Admission constructors retain real producer evidence. Edits consume authority and
///   require readmission. Computed projection timeline and split capabilities stay tied to their
///   actual source owner. No fixture can invent a successful admitted model. Canonical intervals
///   reversed input order two reporting thresholds exact report JSON and each bounded-slice
///   WriteZero position require measured policy and sink observations.
/// State: [talkbank-parser-tests-rediarize-corpus-state]
/// Concurrency: [reference-corpus-oncelock]
#[test]
fn reference_contested_ownership_unions_duplicates_and_preserves_cross_track_time() {
    for invalid in [f64::NAN, f64::NEG_INFINITY, f64::INFINITY, -0.01, 1.01] {
        let error = ContestedThreshold::new(invalid).expect_err("invalid reporting threshold");
        assert!(
            error
                .to_string()
                .starts_with("a contested threshold must be a share between 0.0 and 1.0")
        );
    }
    let parser = TreeSitterParser::new().expect("parser");
    let corpus = ChatCorpus::reference().expect("reference corpus");
    let winner = SpeakerCode::new("TRACKA");
    let rival = SpeakerCode::new("TRACKB");
    let mut contested_witnesses = 0;
    let mut refused = 0usize;
    for fixture in corpus.fixtures() {
        let source = fixture
            .valid_tree_sitter(&parser)
            .expect("reference parses");
        let mut turns = Vec::new();
        for bullet in source.utterances().filter_map(|u| {
            u.main
                .content
                .bullet
                .as_ref()
                .and_then(talkbank_model::BulletState::as_parsed)
        }) {
            let span = TimeSpanMs::new(bullet.timing.start_ms, bullet.timing.end_ms)
                .expect("reference interval");
            // Same-track duplication is redundant evidence, not extra held
            // time. Both distinct tracks retain the original full interval.
            for track in [&rival, &winner, &winner] {
                turns.push(DiarizationTurn::new(track.clone(), span).expect("control track"));
            }
        }
        let reversed = DiarizationTimeline::new(turns.iter().rev().cloned().collect());
        let timeline = DiarizationTimeline::new(turns);
        let errors = talkbank_model::ErrorCollector::new();
        let (unreported, plain) = match rediarize(&source, &timeline, None, &errors) {
            Ok(result) => result,
            // Reattributing the speech can leave a transcript that does not
            // validate; it is refused, never written, whatever the order of
            // the diarization turns.
            Err(talkbank_transform::PipelineError::Validation(_)) => {
                assert!(matches!(
                    rediarize(&source, &reversed, None, &talkbank_model::NullErrorSink),
                    Err(talkbank_transform::PipelineError::Validation(_))
                ));
                refused += 1;
                continue;
            }
            Err(other) => panic!("{}: {other}", fixture.path().display()),
        };
        let (reported, outcome) = rediarize(
            &source,
            &reversed,
            Some(ContestedThreshold::new(0.5).expect("half share")),
            &errors,
        )
        .expect("admitted participant declaration");
        let (above, excluded) = rediarize(
            &source,
            &timeline,
            Some(ContestedThreshold::new(0.75).expect("above half")),
            &errors,
        )
        .expect("admitted participant declaration");
        assert!(
            !errors.has_errors(),
            "reference headers reconcile: {} {:?}",
            fixture.path().display(),
            errors.to_vec()
        );
        assert!(
            unreported.semantic_eq(&reported) && reported.semantic_eq(&above),
            "reporting thresholds and input order must not change attribution"
        );
        if source.utterances().next().is_none() {
            assert!(
                source.semantic_eq(&reported),
                "no speech is not evidence to prune declared participants"
            );
        }
        assert!(plain.contested.is_empty() && excluded.contested.is_empty());
        assert_eq!(
            (plain.reassigned, plain.unchanged),
            (outcome.reassigned, outcome.unchanged)
        );
        let expected: Vec<_> = source
            .utterances()
            .enumerate()
            .filter_map(|(index, u)| {
                u.main
                    .content
                    .bullet
                    .as_ref()
                    .and_then(talkbank_model::BulletState::as_parsed)
                    .filter(|b| b.timing.start_ms < b.timing.end_ms)
                    .map(|b| (index, b.timing.end_ms - b.timing.start_ms))
            })
            .collect();
        assert_eq!(outcome.contested.len(), expected.len());
        for (actual, (index, duration)) in outcome.contested.iter().zip(expected) {
            assert_eq!(actual.utterance_index, index);
            assert_eq!(
                actual.ownership.shares(),
                &[(winner.clone(), duration), (rival.clone(), duration)]
            );
            assert_eq!(
                actual.ownership.winner(),
                &winner,
                "equal ownership uses track-code tie break"
            );
            assert_eq!(
                actual.ownership.total_ms(),
                duration.checked_mul(2).expect("finite reference duration")
            );
            assert_eq!(actual.ownership.runner_up_share().as_f64(), 0.5);
            let wire = serde_json::to_value(actual).expect("contested ownership wire");
            assert_eq!(wire["utterance_index"], index);
            assert_eq!(wire["assigned"], winner.as_str());
            assert_eq!(wire["ownership"]["total_ms"], actual.ownership.total_ms());
            assert_eq!(
                wire["ownership"]["shares"],
                serde_json::json!([[winner.as_str(), duration], [rival.as_str(), duration],])
            );
            if contested_witnesses == 0 {
                // Exercise each possible byte boundary once, on a real row.
                // A bounded standard-library slice returns WriteZero when full;
                // no synthetic serializer or ownership value is involved.
                let bytes = serde_json::to_vec(actual).expect("ownership row bytes");
                for capacity in 0..bytes.len() {
                    let mut output = vec![0; capacity];
                    let mut sink = output.as_mut_slice();
                    let failure = serde_json::to_writer(&mut sink, actual)
                        .expect_err("truncated ownership report must not succeed");
                    assert!(failure.is_io());
                    assert_eq!(failure.io_error_kind(), Some(std::io::ErrorKind::WriteZero));
                    assert_eq!(output, bytes[..capacity], "accepted bytes remain a prefix");
                }
                let mut complete = vec![0; bytes.len()];
                serde_json::to_writer(complete.as_mut_slice(), actual)
                    .expect("exact-capacity output succeeds");
                assert_eq!(complete, bytes);
            }
            contested_witnesses += 1;
        }
        // Exercise the byte-producing report boundary, not only serde's
        // in-memory Value serializer. Ownership remains the source of assigned.
        let summary = RediarizeSummary::new(None, &outcome);
        let bytes = serde_json::to_vec(&summary).expect("external summary JSON");
        let decoded: serde_json::Value = serde_json::from_slice(&bytes).expect("read summary JSON");
        assert_eq!(
            decoded,
            serde_json::to_value(&summary).expect("structured summary")
        );
        assert_eq!(
            decoded["contested"]
                .as_array()
                .expect("contested rows")
                .len(),
            outcome.contested.len()
        );
        let parsed = strict_valid(parser.parse_chat_file(&reported.to_chat_string()))
            .expect("contested output parses");
        assert!(reported.semantic_eq(&parsed));
    }
    assert!(
        contested_witnesses > 0,
        "positive timed reference witnesses required"
    );
    eprintln!("reattributions refused as invalid: {refused}");
}

/// Guards: Reattribution changes only ownership and reconciles used participant declarations
/// Kind: transcript
/// Not a type: Admission constructors retain real producer evidence. Edits consume authority and
///   require readmission. Computed projection timeline and split capabilities stay tied to their
///   actual source owner. No fixture can invent a successful admitted model. Real corpus payloads
///   and absent existing-track fresh-track timelines require exact unchanged content declaration
///   reconciliation flag reasons report JSON and actual serialized reparse semantics.
/// State: [talkbank-parser-tests-rediarize-corpus-state]
/// Concurrency: [reference-corpus-oncelock]
#[test]
fn reference_rediarization_preserves_payload_and_reconciles_used_tracks() {
    let parser = TreeSitterParser::new().expect("parser");
    let corpus = ChatCorpus::reference().expect("reference corpus");
    let mut changed = 0;
    let mut no_bullet = 0;
    let mut no_overlap = 0;
    for fixture in corpus.fixtures() {
        let source = fixture
            .valid_tree_sitter(&parser)
            .expect("reference parses");
        let Some(first) = source.utterances().next() else {
            continue;
        };
        // The fresh anonymous label is external diarization input, not a claim
        // about anyone's real identity or a synthesized CHAT document.
        let fresh = SpeakerCode::new("NEWTRK");
        assert!(!source.unique_utterance_speakers().contains(&fresh));
        for case in [
            TimelineCase::Absent,
            TimelineCase::OneTrack(first.main.speaker.clone()),
            TimelineCase::OneTrack(fresh),
        ] {
            let turns = match &case {
                TimelineCase::Absent => Vec::new(),
                TimelineCase::OneTrack(track) => source
                    .utterances()
                    .filter_map(|u| {
                        u.main
                            .content
                            .bullet
                            .as_ref()
                            .and_then(talkbank_model::BulletState::as_parsed)
                            .map(|b| {
                                DiarizationTurn::new(
                                    track.clone(),
                                    TimeSpanMs::new(b.timing.start_ms, b.timing.end_ms)
                                        .expect("reference bullet is not inverted"),
                                )
                                .expect("control track")
                            })
                    })
                    .collect(),
            };
            let timeline = DiarizationTimeline::new(turns);
            // Exercise the external diarizer wire boundary with these same
            // source-backed intervals, supplied in reverse chronological order.
            let wire_turns: Vec<_> = timeline
                .turns()
                .iter()
                .rev()
                .map(|turn| {
                    serde_json::json!({
                        "track": turn.track().as_str(),
                        "start_ms": turn.span().start_ms(),
                        "end_ms": turn.span().end_ms(),
                    })
                })
                .collect();
            let imported = parse_turns_json(
                &serde_json::json!({
                    "source": "authored corpus timing control", "turns": wire_turns,
                })
                .to_string(),
            )
            .expect("admit external timing controls");
            let provenance = imported.source().expect("explicit producer label");
            assert_eq!(provenance.as_str(), "authored corpus timing control");
            assert_eq!(provenance.to_string(), provenance.as_str());
            let expected: Vec<_> = timeline
                .turns()
                .iter()
                .map(|turn| (turn.track(), turn.span()))
                .collect();
            let actual: Vec<_> = imported
                .timeline()
                .turns()
                .iter()
                .map(|turn| (turn.track(), turn.span()))
                .collect();
            assert_eq!(actual, expected, "wire admission restores time ordering");
            let errors = talkbank_model::ErrorCollector::new();
            // A reattribution that leaves an invalid transcript is refused,
            // never written; only valid results have output to compare.
            let (output, outcome) = match rediarize(&source, imported.timeline(), None, &errors) {
                Ok(result) => result,
                Err(talkbank_transform::PipelineError::Validation(_)) => continue,
                Err(other) => panic!("{}: {other}", fixture.path().display()),
            };
            assert!(
                !errors.has_errors(),
                "reference header reconciliation: {} {:?}",
                fixture.path().display(),
                errors.to_vec()
            );
            let mut expected_changed = 0;
            let mut expected_flags = Vec::new();
            assert_eq!(source.utterances().count(), output.utterances().count());
            for (index, (before, after)) in source.utterances().zip(output.utterances()).enumerate()
            {
                let mut expected = before.clone();
                match (
                    &case,
                    before
                        .main
                        .content
                        .bullet
                        .as_ref()
                        .and_then(talkbank_model::BulletState::as_parsed),
                ) {
                    (TimelineCase::OneTrack(track), Some(b))
                        if b.timing.start_ms < b.timing.end_ms =>
                    {
                        expected.edit_tiers().main.speaker = track.clone();
                        expected_changed += usize::from(before.main.speaker != *track);
                    }
                    (_, bullet) => expected_flags.push((
                        index,
                        before.main.speaker.clone(),
                        if bullet.is_none() {
                            FlagReason::NoBullet
                        } else {
                            FlagReason::NoOverlappingTurn
                        },
                    )),
                }
                assert!(
                    after.semantic_eq(&expected),
                    "only admitted speaker attribution may change: {}",
                    fixture.path().display()
                );
            }
            assert_eq!(outcome.reassigned, expected_changed);
            assert_eq!(
                outcome.unchanged + outcome.reassigned,
                source.utterances().count()
            );
            assert!(outcome.contested.is_empty());
            assert_eq!(outcome.flagged.len(), expected_flags.len());
            for (actual, (index, speaker, reason)) in outcome.flagged.iter().zip(expected_flags) {
                assert_eq!(
                    (actual.utterance_index, &actual.kept_speaker, actual.reason),
                    (index, &speaker, reason)
                );
                match reason {
                    FlagReason::UnparsedBullet => panic!("valid reference has no rejected timing"),
                    FlagReason::NonPositiveBullet => {
                        panic!("valid reference has no empty or backward timing (E362)")
                    }
                    FlagReason::NoBullet => {
                        assert_eq!(actual.reason.to_string(), "no time bullet");
                        no_bullet += 1;
                    }
                    FlagReason::NoOverlappingTurn => {
                        assert_eq!(actual.reason.to_string(), "no overlapping diarization turn");
                        no_overlap += 1;
                    }
                }
            }
            changed += expected_changed;
            let used: HashSet<_> = output
                .utterances()
                .map(|u| u.main.speaker.clone())
                .collect();
            let participants: HashSet<_> = output
                .headers()
                .filter_map(|h| {
                    let Header::Participants { entries } = h else {
                        return None;
                    };
                    Some(entries.iter().map(|e| e.speaker_code.clone()))
                })
                .flatten()
                .collect();
            let ids: HashSet<_> = output
                .id_headers()
                .filter_map(|id| id.speaker.written().cloned())
                .collect();
            assert_eq!(
                participants, used,
                "participants declare exactly used tracks"
            );
            assert_eq!(ids, used, "ID rows declare exactly used tracks");
            let untouched =
                |header: &&Header| !matches!(header, Header::Participants { .. } | Header::ID(_));
            let before: Vec<_> = source.headers().filter(untouched).collect();
            let after: Vec<_> = output.headers().filter(untouched).collect();
            assert_eq!(before.len(), after.len());
            for (before, after) in before.iter().zip(after) {
                assert!(before.semantic_eq(after), "unrelated headers are preserved");
            }
            let summary =
                serde_json::to_value(RediarizeSummary::new(None, &outcome)).expect("summary wire");
            assert_eq!(summary["reassigned"], expected_changed);
            assert_eq!(
                summary["flagged"].as_array().expect("flag list").len(),
                outcome.flagged.len()
            );
            let parsed = strict_valid(parser.parse_chat_file(&output.to_chat_string()))
                .expect("rediarized output parses");
            assert!(
                output.semantic_eq(&parsed),
                "rediarized wire semantics: {}",
                fixture.path().display()
            );
        }
    }
    assert!(
        changed > 0 && no_bullet > 0 && no_overlap > 0,
        "all attribution outcomes need corpus witnesses"
    );
}

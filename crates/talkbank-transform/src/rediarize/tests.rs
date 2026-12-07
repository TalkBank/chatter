use super::*;
use crate::parse::parse_strict;
use talkbank_model::model::MediaTiming;
use talkbank_parser::TreeSitterParser;

// Two Rev tracks; the second is really two different adults across
// time (0-1s and 2-3s), which a good diarizer splits into PAR1/PAR2.
const FIXTURE: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tPAR0 Participant, PAR1 Participant
@ID:\teng|corpus|PAR0|||||Participant|||
@ID:\teng|corpus|PAR1|||||Participant|||
@Media:\ts, audio
*PAR0:\thello there . \u{15}0_1000\u{15}
*PAR1:\thi yourself . \u{15}1000_2000\u{15}
*PAR1:\tand goodbye . \u{15}2000_3000\u{15}
@End
";

// Test concurrency talkbank-transform-rediarize-isolation: each test owns its models timeline
// and local diagnostic sink. No mutable state is shared.

/// Guards: Diarization track construction and JSON share speaker token policy.
/// Kind: wire
/// Not a type: Spellable speaker tokens ordered TimeSpanMs values and admitted
///   ContestedThreshold restrict diarization input before a sorted timeline carries interval
///   ownership. Seven spellable tracks (a long CHILDREN label among them) and twelve
///   unspellable byte labels (`+` and `-` among them, outside the speaker alphabet) must agree at constructor and wire admission edges with the correct original
///   turn index.
/// State: none. JSON byte strings admitted time spans and scalar token results are local pure
///   values. This contract uses no CHAT parser files subprocesses or clock.
/// Concurrency: [talkbank-transform-rediarize-isolation]
#[test]
fn track_constructor_and_json_share_token_admission() {
    let span = TimeSpanMs::new(3, 9).expect("ordered interval");
    for track in ["KID", "A_B", "A'B", "kid", "123", "ABC1234", "CHILDREN"] {
        let turn = DiarizationTurn::new(SpeakerCode::new(track), span).expect("spellable track");
        let file = parse_turns_json(
            &serde_json::json!({"turns":[{
                "track": track, "start_ms": 3, "end_ms": 9
            }]})
            .to_string(),
        )
        .expect("wire admission");
        let [wire_turn] = file.turns() else {
            panic!("one actual wire turn");
        };
        assert_eq!(wire_turn.track(), turn.track());
        assert_eq!(wire_turn.span(), span);
    }
    for track in [
        "", "A B", "CH:I", "A|B", "\n@End", "\u{15}", "🦀", "A.B", "A\"B", "A:B", "A+B", "A-B",
    ] {
        assert!(matches!(
            DiarizationTurn::new(SpeakerCode::new(track), span),
            Err(SpeakerTokenError::Unspellable(_))
        ));
        let wire =
            serde_json::json!({"turns":[{"track":track,"start_ms":3,"end_ms":9}]}).to_string();
        assert!(
            matches!(
                parse_turns_json(&wire),
                Err(TurnsJsonError::InvalidTrack {
                    index: 0,
                    source: SpeakerTokenError::Unspellable(_)
                })
            ),
            "{track:?}"
        );
    }
}

fn turn(track: &str, start_ms: u64, end_ms: u64) -> DiarizationTurn {
    DiarizationTurn::new(
        SpeakerCode::new(track),
        TimeSpanMs::new(start_ms, end_ms).expect("valid span"),
    )
    .expect("valid track")
}

fn admitted_fixture() -> talkbank_model::ErrorFreeChatFile<ValidChatFile> {
    let parser = TreeSitterParser::new().expect("parser");
    parse_strict(&parser, FIXTURE)
        .expect("error-free fixture")
        .align()
        .validated(
            talkbank_model::RuleSelection::new(),
            &talkbank_model::NullErrorSink,
            talkbank_model::model::TranscriptName::Anonymous,
        )
        .expect("valid fixture")
}

// Test state talkbank-transform-rediarize-state: native parser observes the immutable FIXTURE
// document for attribution controls. JSON and threshold controls use local pure values.
// Timeline construction and serialization use no external resources.

/// Guards: Overlap attribution adds the winning track to document headers.
/// Kind: policy
/// Not a type: Spellable speaker tokens ordered TimeSpanMs values and admitted
///   ContestedThreshold restrict diarization input before a sorted timeline carries interval
///   ownership. Three concrete second-long turns must reassign the final utterance and add
///   matching participant and ID declarations.
/// State: [talkbank-transform-rediarize-state]
/// Concurrency: [talkbank-transform-rediarize-isolation]
#[test]
fn splits_a_merged_track_by_overlap() {
    let chat = admitted_fixture();

    // Diarization: PAR0 owns 0-1s; a DISTINCT adult owns 1-2s (PAR1);
    // a THIRD voice owns 2-3s (PAR2). Rev had lumped the last two.
    let turns = vec![
        turn("PAR0", 0, 1000),
        turn("PAR1", 1000, 2000),
        turn("PAR2", 2000, 3000),
    ];

    let timeline = DiarizationTimeline::new(turns);
    let (out, outcome) = rediarize(&chat, &timeline, None, &talkbank_model::NullErrorSink)
        .expect("admitted participant declaration");
    let text = talkbank_model::WriteChat::to_chat_string(&out);

    // The third utterance moved off PAR1 onto PAR2.
    assert!(
        text.contains("*PAR2:\tand goodbye ."),
        "third utterance should be reattributed to PAR2.\n{text}"
    );
    // The first two keep their (correct) tracks.
    assert!(text.contains("*PAR0:\thello there ."), "{text}");
    assert!(text.contains("*PAR1:\thi yourself ."), "{text}");
    // One reassignment (PAR1 -> PAR2), two unchanged, none flagged.
    assert_eq!(
        outcome.reassigned(),
        1,
        "exactly one utterance reattributed"
    );
    assert!(
        outcome.flagged().is_empty(),
        "no utterance should be flagged"
    );
    // Headers reconciled: PAR2 now declared.
    assert!(
        text.contains("PAR2 Participant"),
        "PAR2 must be added to @Participants.\n{text}"
    );
    assert!(
        text.contains("eng|corpus|PAR2|"),
        "PAR2 must get an @ID row.\n{text}"
    );
}

/// A contested utterance is REPORTED, and still reattributed to its winner.
///
/// Reporting is the ask: the mixed-utterance population becomes visible per
/// run rather than only in a separate census. Declining to reattribute
/// would be a different and larger decision, and the winner is still the
/// best available answer.
/// Guards: Contested attribution retains the observed competing time shares.
/// Kind: policy
/// Not a type: Spellable speaker tokens ordered TimeSpanMs values and admitted
///   ContestedThreshold restrict diarization input before a sorted timeline carries interval
///   ownership. The concrete threshold quarter and six-hundred versus four-hundred overlap must
///   report one contested utterance with runner-up share forty percent.
/// State: [talkbank-transform-rediarize-state]
/// Concurrency: [talkbank-transform-rediarize-isolation]
#[test]
fn a_contested_utterance_is_reported_with_its_shares() {
    let chat = admitted_fixture();

    // The second utterance (1000-2000) splits 600/400 between PAR2/PAR1.
    let turns = vec![
        turn("PAR0", 0, 1000),
        turn("PAR2", 1000, 1600),
        turn("PAR1", 1600, 2000),
        turn("PAR1", 2000, 3000),
    ];

    let threshold = ContestedThreshold::new(0.25).expect("valid share");
    let timeline = DiarizationTimeline::new(turns);
    let (_out, outcome) = rediarize(
        &chat,
        &timeline,
        Some(threshold),
        &talkbank_model::NullErrorSink,
    )
    .expect("admitted participant declaration");

    assert_eq!(outcome.contested().len(), 1, "one utterance is contested");
    let contested = &outcome.contested()[0];
    assert_eq!(contested.utterance_index, 1);
    assert_eq!(contested.ownership.winner().as_str(), "PAR2");
    assert_eq!(contested.ownership.total_ms(), 1000);
    assert!(
        (contested.ownership.runner_up_share().as_f64() - 0.4).abs() < 1e-9,
        "PAR1 holds 400 of 1000 ms; got {}",
        contested.ownership.runner_up_share().as_f64()
    );
}

/// The windowed scan answers exactly what a full scan of every turn does.
///
/// The production path searches one ordered window and unions same-track
/// coverage incrementally. This independent oracle scans every turn, then
/// sorts and unions each track's clipped intervals; agreement pins that
/// the optimized window is the right one rather than merely a faster one.
///
/// The adversarial part is the shapes that break a naive window: a turn
/// much LONGER than the others (so a turn starting well before the
/// utterance still overlaps it), zero-length turns, turns that touch the
/// bullet's edges exactly, and turns entirely outside it.
/// Guards: Windowed attribution matches independent interval-union calculation.
/// Kind: contract
/// Not a type: Spellable speaker tokens ordered TimeSpanMs values and admitted
///   ContestedThreshold restrict diarization input before a sorted timeline carries interval
///   ownership. Thirty-six positive query intervals exercise empty turns, boundary
///   contacts, long turns and same-track overlaps against a full scan oracle.
/// State: [talkbank-transform-rediarize-state]
/// Concurrency: [talkbank-transform-rediarize-isolation]
#[test]
fn the_windowed_scan_agrees_with_a_full_scan_on_every_bullet() {
    /// A deliberately direct full-scan, per-track interval-union oracle.
    fn full_scan(utt: MediaTiming, turns: &[DiarizationTurn]) -> Vec<(String, u64)> {
        let mut intervals: Vec<(String, Vec<(u64, u64)>)> = Vec::new();
        for turn in turns {
            let start_ms = utt.start_ms().max(turn.span().start_ms());
            let end_ms = utt.end_ms().min(turn.span().end_ms());
            if end_ms <= start_ms {
                continue;
            }
            match intervals
                .iter_mut()
                .find(|(track, _)| track == turn.track().as_str())
            {
                Some((_, spans)) => spans.push((start_ms, end_ms)),
                None => {
                    intervals.push((turn.track().as_str().to_string(), vec![(start_ms, end_ms)]))
                }
            }
        }
        let mut shares: Vec<(String, u64)> = intervals
            .into_iter()
            .map(|(track, mut spans)| {
                spans.sort_by_key(|(start_ms, _)| *start_ms);
                let mut held_ms = 0u64;
                let mut counted_until_ms = 0u64;
                for (start_ms, end_ms) in spans {
                    let new_start = start_ms.max(counted_until_ms);
                    held_ms += end_ms.saturating_sub(new_start);
                    counted_until_ms = counted_until_ms.max(end_ms);
                }
                (track, held_ms)
            })
            .collect();
        shares.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        shares
    }

    let turns = vec![
        turn("PAR0", 0, 100),
        turn("PAR1", 90, 90),   // zero length, touching
        turn("PAR2", 95, 105),  // straddles the boundary
        turn("PAR0", 100, 200), // starts exactly where a bullet ends
        turn("PAR0", 50, 150),  // overlaps two turns of its own track
        turn("LONG", 0, 5_000), // longer than every other turn
        turn("PAR1", 300, 400),
        turn("PAR2", 4_900, 5_000),
    ];
    let timeline = DiarizationTimeline::new(turns.clone());

    // Positive bullets include boundary contacts and queries beyond all turns.
    for start in [0u64, 50, 95, 100, 299, 300, 1_000, 4_950, 6_000] {
        for len in [1u64, 50, 100, 5_000] {
            let utt = MediaTiming::try_new(start, start + len).expect("positive query");
            let expected = full_scan(utt, &turns);
            let got = TrackOwnership::of(utt, &timeline)
                .map(|o| {
                    o.shares()
                        .map(|(t, ms)| (t.as_str().to_string(), ms))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            assert_eq!(
                got,
                expected,
                "window disagreed with the full scan for bullet {start}..{}",
                start + len
            );
        }
    }
}

/// A turns file in ARBITRARY order still gets the right answer.
///
/// The windowed scan needs turns sorted by start. Nothing in the JSON
/// format requires a diarizer to emit them in order, and a precondition
/// held by nothing is one a caller breaks. `parse_turns_json` sorts, so
/// this drives the real entry point rather than handing `rediarize` a
/// list the test sorted itself.
/// Guards: Diarization JSON order does not change interval ownership.
/// Kind: wire
/// Not a type: Spellable speaker tokens ordered TimeSpanMs values and admitted
///   ContestedThreshold restrict diarization input before a sorted timeline carries interval
///   ownership. Five deliberately shuffled turn objects must still attribute the middle
///   utterance to its aggregate PAR2 winner.
/// State: [talkbank-transform-rediarize-state]
/// Concurrency: [talkbank-transform-rediarize-isolation]
#[test]
fn a_turns_file_in_arbitrary_order_is_still_read_correctly() -> Result<(), TurnsJsonError> {
    let chat = admitted_fixture();

    // Deliberately shuffled, and the LAST entry is the one that decides
    // the second utterance.
    let json = r#"{"turns":[
            {"track":"PAR1","start_ms":2000,"end_ms":3000},
            {"track":"PAR1","start_ms":1300,"end_ms":1700},
            {"track":"PAR0","start_ms":0,"end_ms":1000},
            {"track":"PAR2","start_ms":1700,"end_ms":2000},
            {"track":"PAR2","start_ms":1000,"end_ms":1300}
        ]}"#;
    let file = parse_turns_json(json)?;

    let (out, _outcome) = rediarize(&chat, &file, None, &talkbank_model::NullErrorSink)
        .expect("admitted participant declaration");
    let text = talkbank_model::WriteChat::to_chat_string(&out);
    assert!(
        text.contains("*PAR2:\thi yourself ."),
        "PAR2 holds 600 ms of the second utterance against PAR1's 400, \
             whatever order the file listed them in.\n{text}"
    );
    Ok(())
}

/// Guards: Contested share admission refuses invalid floating values.
/// Kind: boundary
/// Not a type: Spellable speaker tokens ordered TimeSpanMs values and admitted
///   ContestedThreshold restrict diarization input before a sorted timeline carries interval
///   ownership. Negative, oversized and non-finite thresholds must reject while zero and one
///   remain admissible.
/// State: none. Only scalar threshold inputs and the returned admission result are used.
/// Concurrency: [talkbank-transform-rediarize-isolation]
#[test]
fn a_threshold_outside_zero_to_one_is_refused() {
    for invalid in [-0.1, 1.5, f64::NAN, f64::NEG_INFINITY, f64::INFINITY] {
        assert!(ContestedThreshold::new(invalid).is_err());
    }
    assert!(ContestedThreshold::new(0.0).is_ok());
    assert!(ContestedThreshold::new(1.0).is_ok());
}

/// Guards: Missing diarization overlap produces explicit flagged utterances.
/// Kind: policy
/// Not a type: Spellable speaker tokens ordered TimeSpanMs values and admitted
///   ContestedThreshold restrict diarization input before a sorted timeline carries interval
///   ownership. One supplied initial turn leaves exactly the later two utterances flagged with
///   NoOverlappingTurn.
/// State: [talkbank-transform-rediarize-state]
/// Concurrency: [talkbank-transform-rediarize-isolation]
#[test]
fn flags_utterance_with_no_overlapping_turn() {
    let chat = admitted_fixture();
    // Turns cover only 0-1s; the two later utterances overlap nothing.
    let turns = vec![turn("PAR0", 0, 1000)];

    let timeline = DiarizationTimeline::new(turns);
    let (_out, outcome) = rediarize(&chat, &timeline, None, &talkbank_model::NullErrorSink)
        .expect("admitted participant declaration");
    assert_eq!(
        outcome.flagged().len(),
        2,
        "two utterances have no overlapping turn"
    );
    assert!(
        outcome
            .flagged()
            .iter()
            .all(|f| f.reason == FlagReason::NoOverlappingTurn)
    );
}

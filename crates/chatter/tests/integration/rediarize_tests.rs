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

//! Integration tests for `chatter rediarize`.
//!
//! User contract: `book/src/chatter/user-guide/rediarize.md`.
//! Each test exercises a real user-observable behavior via
//! `assert_cmd` subprocess: given a CHAT file with time bullets and a
//! turns JSON from an external diarizer, utterance speakers are
//! reassigned to the maximum-overlap diarization track.

use std::fs;
use talkbank_parser_tests::test_error::TestError;

use crate::common::CliHarness;

#[path = "rediarize_fixture.rs"]
mod fixture;

// Test concurrency chatter-rediarize-tests-isolation: each test owns its native directory and
// borrows only its isolated harness configuration. Synchronous completion retains the producing
// world through all readback. The immutable timed control initializes once. Retry consumes its
// completed refusal before a new native run.

///
/// Guards: Track wire refusal preserves both existing native outputs
/// Kind: contract
/// Not a type: The private fixture consumes its exact source turns bytes destinations and isolated
///   adapter into an associated native completion. Status and complete input readback admit
///   Published or Refused. A summary payload belongs only to WithSummary and only its published
///   state exposes summary decoding. A spaced raw label must return status two with the original
///   turn index before either protected output changes. The pure constructor and wire matrix covers
///   the remaining unspellable labels.
/// State: One isolated harness owns a complete media reference copy raw turns JSON and two
///   protected files. This native refusal needs actual command routing and filesystem readback.
/// Concurrency: [chatter-rediarize-tests-isolation]
#[test]
fn rediarize_refuses_unspellable_tracks_before_output() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let turns =
        serde_json::json!({"turns":[{"track":"A B","start_ms":0,"end_ms":6000000}]}).to_string();
    let request = fixture::media(&harness, turns)?;
    let output = request.path(fixture::OUTPUT);
    let summary = request.path("summary.json");
    fs::write(&output, "retained CHAT output")?;
    fs::write(&summary, "retained summary")?;
    let refused = request
        .summary(summary.clone())
        .run()?
        .precondition_refusal();
    assert!(refused.stderr().contains("track at index 0"));
    assert_eq!(fs::read_to_string(output)?, "retained CHAT output");
    assert_eq!(fs::read_to_string(summary)?, "retained summary");
    Ok(())
}

/// Turns JSON for the fixture above: three distinct voices, the third
/// owning the 2-3s span Rev had lumped into `PAR1`.
const TURNS_THREE_VOICES: &str = r#"{
 "source": "pyannote/speaker-diarization-community-1",
 "turns": [
  {"track": "PAR0", "start_ms": 0, "end_ms": 1000},
  {"track": "PAR1", "start_ms": 1000, "end_ms": 2000},
  {"track": "PAR2", "start_ms": 2000, "end_ms": 3000}
 ]
}"#;

/// `chatter rediarize` end-to-end smoke test.
///
/// Given the under-counted donor and a 3-voice turns file:
///  - exit 0
///  - the third utterance moves from *PAR1: to *PAR2:
///  - the first two utterances keep their tracks
///  - @Participants / @ID reconcile to declare PAR2
///  - the summary reports the reassignment count
///
/// Guards: Native split preserves all turns and declares the newly observed track before speech
/// Kind: contract
/// Not a type: The private fixture consumes its exact source turns bytes destinations and isolated
///   adapter into an associated native completion. Status and complete input readback admit
///   Published or Refused. A summary payload belongs only to WithSummary and only its published
///   state exposes summary decoding. The private timed control completes real mapping
///   source-anchored mutations and fresh syntax admission once. Two committed references supply
///   three distinct source-derived payloads after actual speaker mapping and anchored timing edits.
///   Native output must preserve every complete main line and time add PAR2 declarations before
///   speech end with End and report one reassignment.
/// State: One source-derived control shares its completed mapping mutation and native syntax
///   admission. This test owns a separate directory and isolated child. Published CHAT readback
///   qualifies actual track bytes header order and stderr.
/// Concurrency: [chatter-rediarize-tests-isolation]
#[test]
fn rediarize_splits_merged_track() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let published = fixture::undercounted(&harness, TURNS_THREE_VOICES)?
        .run()?
        .success();
    let rewritten = published.chat();
    let mut expected_mains = [
        "*PAR0:\thello there . \u{15}0_1000\u{15}",
        "*PAR1:\thow are you ? \u{15}1000_2000\u{15}",
        "*PAR2:\tI want some cookies . \u{15}2000_3000\u{15}",
    ]
    .into_iter();
    assert!(published.stderr().contains("1 reassigned"));
    enum Phase {
        Headers,
        Utterances,
    }
    let mut phase = Phase::Headers;
    let mut participants = None;
    let mut last = None;
    for line in rewritten.lines().filter(|line| !line.trim().is_empty()) {
        if line.starts_with('*') {
            assert_eq!(
                line,
                expected_mains.next().expect("exactly three output turns"),
                "{rewritten}"
            );
            phase = Phase::Utterances;
        }
        if line.starts_with("@ID:") {
            assert!(matches!(phase, Phase::Headers), "late ID: {rewritten}");
        }
        if line.starts_with("@Participants:") {
            participants = Some(line);
        }
        last = Some(line);
    }
    assert!(
        expected_mains.next().is_none(),
        "every source turn survives"
    );
    assert_eq!(last, Some("@End"));
    assert!(participants.expect("participant header").contains("PAR2"));
    assert!(rewritten.contains("eng|sample|PAR2|"));
    Ok(())
}

/// `--summary-json` writes a machine-readable outcome summary, the
/// contract batch drivers consume instead of scraping the stderr text.
/// Shape: `{"source": ..., "reassigned": N, "unchanged": N,
/// "flagged": [{"utterance_index": N, "kept_speaker": "...",
/// "reason": "no_bullet" | "no_overlapping_turn"}]}`.
///
/// Guards: Native partial coverage reports both complete flags and human summary
/// Kind: contract
/// Not a type: The private fixture consumes its exact source turns bytes destinations and isolated
///   adapter into an associated native completion. Status and complete input readback admit
///   Published or Refused. A summary payload belongs only to WithSummary and only its published
///   state exposes summary decoding. The private timed control completes real mapping
///   source-anchored mutations and fresh syntax admission once. Actual summary JSON must retain
///   producer text unchanged counts both flag indices original speakers and no-overlap reasons. The
///   same completed native result must emit the two-flagged human diagnostic.
/// State: A shared immutable source-derived control supplies three timed turns. An owned directory
///   isolated harness and actual summary/CHAT files qualify native dual publication and JSON
///   decoding.
/// Concurrency: [chatter-rediarize-tests-isolation]
#[test]
fn rediarize_writes_summary_json() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let request = fixture::undercounted(
        &harness,
        r#"{"source":"pyannote/speaker-diarization-community-1","turns":[{"track":"PAR0","start_ms":0,"end_ms":1000}]}"#,
    )?;
    let summary = request.path("summary.json");
    let published = request.summary(summary).run()?.success();
    let summary = published.summary();
    assert_eq!(
        summary["source"],
        "pyannote/speaker-diarization-community-1"
    );
    assert_eq!(summary["reassigned"], 0);
    assert_eq!(summary["unchanged"], 3);
    let flagged = summary["flagged"].as_array().expect("flagged records");
    assert_eq!(flagged.len(), 2);
    for (record, index) in flagged.iter().zip([1, 2]) {
        assert_eq!(record["utterance_index"], index);
        assert_eq!(record["kept_speaker"], "PAR1");
        assert_eq!(record["reason"], "no_overlapping_turn");
    }
    assert!(published.stderr().contains("2 flagged"));
    Ok(())
}

/// The JSON boundary reports union-held time for repeated turns from one
/// track. This is a wire-format measurement: the ordered timeline type keeps
/// callers from bypassing ordering, but no type can prohibit a diarizer from
/// legitimately emitting overlapping segments for the same speaker.
///
/// Guards: Machine ownership summary counts repeated same track overlap as union time
/// Kind: contract
/// Not a type: The private fixture consumes its exact source turns bytes destinations and isolated
///   adapter into an associated native completion. Status and complete input readback admit
///   Published or Refused. A summary payload belongs only to WithSummary and only its published
///   state exposes summary decoding. The private timed control completes real mapping
///   source-anchored mutations and fresh syntax admission once. Raw overlapping turns and the
///   actual decimal contested threshold must produce one contested record with exact 800 versus 200
///   shares and total one thousand milliseconds.
/// State: A source-derived timed control and raw external turns JSON drive one isolated native
///   child with actual CHAT and summary files. The threshold remains raw CLI input until the real
///   argument parser admits it.
/// Concurrency: [chatter-rediarize-tests-isolation]
#[test]
fn rediarize_counts_same_track_overlap_once_in_summary_json() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let request = fixture::undercounted(
        &harness,
        r#"{"turns":[
        {"track":"PAR0","start_ms":0,"end_ms":1000},
        {"track":"PAR2","start_ms":1000,"end_ms":1600},
        {"track":"PAR2","start_ms":1400,"end_ms":1800},
        {"track":"PAR1","start_ms":1800,"end_ms":3000}
    ]}"#,
    )?;
    let summary = request.path("summary.json");
    let published = request.summary(summary).contested("0.19").run()?.success();
    let summary = published.summary();
    let contested = summary["contested"].as_array().expect("contested records");
    assert_eq!(contested.len(), 1);
    assert_eq!(
        contested[0]["ownership"]["shares"],
        serde_json::json!([["PAR2", 800], ["PAR1", 200]])
    );
    assert_eq!(contested[0]["ownership"]["total_ms"], 1000);
    Ok(())
}

/// A turns file with an inverted span (`end_ms < start_ms`) is a
/// defective diarization input: the command must refuse it with a
/// diagnostic naming the problem, not silently proceed.
///
/// Guards: Native inverted turns refuse with exact precondition status before creating output
/// Kind: contract
/// Not a type: The private fixture consumes its exact source turns bytes destinations and isolated
///   adapter into an associated native completion. Status and complete input readback admit
///   Published or Refused. A summary payload belongs only to WithSummary and only its published
///   state exposes summary decoding. A start-five-thousand end-four-thousand JSON span must return
///   status two name start_ms keep stdout empty and leave the selected output absent.
/// State: One isolated child reads a complete media reference and raw inverted turns from its owned
///   directory. Real absence and complete input preservation are observed after refusal.
/// Concurrency: [chatter-rediarize-tests-isolation]
#[test]
fn rediarize_rejects_inverted_span() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let request = fixture::media(
        &harness,
        r#"{"turns":[{"track":"PAR0","start_ms":5000,"end_ms":4000}]}"#,
    )?;
    let output = request.path(fixture::OUTPUT);
    let refused = request.run()?.precondition_refusal();
    assert!(!output.exists());
    assert!(refused.stderr().contains("start_ms"));
    Ok(())
}

///
/// Guards: Every protected source and output role refuses native aliases before truncation
/// Kind: contract
/// Not a type: The private fixture consumes its exact source turns bytes destinations and isolated
///   adapter into an associated native completion. Status and complete input readback admit
///   Published or Refused. A summary payload belongs only to WithSummary and only its published
///   state exposes summary decoding. Same-path hardlink and Unix symlink spellings across five
///   CHAT/summary role pairs must return alias refusal with empty stdout while every input and
///   existing output retains its full bytes.
/// State: One isolated harness owns a fresh directory per actual alias configuration. Real source
///   turns existing CHAT and summary files plus inode aliases qualify the native identity boundary.
/// Concurrency: [chatter-rediarize-tests-isolation]
#[test]
fn rediarize_refuses_source_and_output_aliases_before_truncation() -> Result<(), TestError> {
    #[derive(Clone, Copy)]
    enum Alias {
        Direct,
        Hard,
        #[cfg(unix)]
        Symbolic,
    }
    fn alias(
        source: &std::path::Path,
        destination: &std::path::Path,
        kind: Alias,
    ) -> std::path::PathBuf {
        match kind {
            Alias::Direct => source.to_owned(),
            Alias::Hard => {
                fs::hard_link(source, destination).unwrap();
                destination.to_owned()
            }
            #[cfg(unix)]
            Alias::Symbolic => {
                std::os::unix::fs::symlink(source, destination).unwrap();
                destination.to_owned()
            }
        }
    }
    let harness = CliHarness::new()?;
    for kind in [
        Alias::Direct,
        Alias::Hard,
        #[cfg(unix)]
        Alias::Symbolic,
    ] {
        enum Destination {
            Chat,
            Summary,
        }
        enum ProtectedRole {
            Input,
            Turns,
            Output,
        }
        for (destination, role) in [
            (Destination::Chat, ProtectedRole::Input),
            (Destination::Chat, ProtectedRole::Turns),
            (Destination::Summary, ProtectedRole::Input),
            (Destination::Summary, ProtectedRole::Turns),
            (Destination::Summary, ProtectedRole::Output),
        ] {
            let request = fixture::basic(&harness)?;
            let output = request.path(fixture::OUTPUT);
            let summary = request.path("summary.json");
            fs::write(&output, "existing CHAT output")?;
            fs::write(&summary, "existing summary")?;
            let protected = match role {
                ProtectedRole::Input => request.input(),
                ProtectedRole::Turns => request.turns(),
                ProtectedRole::Output => output.clone(),
            };
            let aliased = alias(&protected, &request.path("alias"), kind);
            let refused = match destination {
                Destination::Chat => request
                    .chat_to(aliased)
                    .summary(summary.clone())
                    .run()?
                    .input_refusal(),
                Destination::Summary => request.summary(aliased).run()?.input_refusal(),
            };
            assert!(refused.stderr().contains("alias"));
            assert_eq!(fs::read_to_string(output)?, "existing CHAT output");
            assert_eq!(fs::read_to_string(summary)?, "existing summary");
        }
    }
    Ok(())
}

///
/// Guards: Summary source alias refuses before any CHAT reaches stdout
/// Kind: contract
/// Not a type: The private fixture consumes its exact source turns bytes destinations and isolated
///   adapter into an associated native completion. Status and complete input readback admit
///   Published or Refused. A summary payload belongs only to WithSummary and only its published
///   state exposes summary decoding. An actual summary path selecting the input must fail with
///   status one alias context empty stdout and complete source/turn preservation despite stdout
///   being the CHAT destination.
/// State: One isolated child and directory retain basic reference input and empty raw timeline.
///   Native summary identity admission and captured stdout establish effect ordering.
/// Concurrency: [chatter-rediarize-tests-isolation]
#[test]
fn rediarize_checks_summary_destination_before_stdout() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let request = fixture::basic(&harness)?;
    let input = request.input();
    let refused = request.stdout().summary(input).run()?.input_refusal();
    assert!(refused.stderr().contains("alias"));
    Ok(())
}

///
/// Guards: Second destination preparation refuses before first replacement and permits same world
///   retry
/// Kind: contract
/// Not a type: The private fixture consumes its exact source turns bytes destinations and isolated
///   adapter into an associated native completion. Status and complete input readback admit
///   Published or Refused. A summary payload belongs only to WithSummary and only its published
///   state exposes summary decoding. A missing summary parent must preserve the long existing CHAT
///   output. Consuming the completed refusal into a new summary request reuses that exact world and
///   must replace both longer outputs without retained tails.
/// State: One isolated harness and directory retain the same input turns and CHAT destination
///   across refusal and retry. Actual output readback summary decoding and source preservation
///   qualify the two-file preparation contract.
/// Concurrency: [chatter-rediarize-tests-isolation]
#[test]
fn rediarize_prepares_both_destinations_before_replacing_existing_outputs() -> Result<(), TestError>
{
    let harness = CliHarness::new()?;
    let request = fixture::basic(&harness)?;
    let output = request.path(fixture::OUTPUT);
    let missing_parent = request.path("absent/summary.json");
    let summary = request.path("summary.json");
    let old = "prior output must survive preparation failure".repeat(100);
    fs::write(&output, &old)?;
    let refused = request.summary(missing_parent).run()?.input_refusal();
    assert!(refused.stderr().contains("preparing output"));
    assert_eq!(fs::read_to_string(&output)?, old);
    fs::write(&summary, &old)?;
    let published = refused.retry_with_summary(summary).run()?.success();
    let actual = published.chat();
    assert!(actual.ends_with("@End\n"));
    assert!(!actual.contains("prior output"));
    assert_eq!(published.summary()["unchanged"], 4);
    Ok(())
}

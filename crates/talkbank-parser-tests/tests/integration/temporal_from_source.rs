//! A temporal violation does not reset either timing sequence.

use talkbank_model::SourceIndex;
use talkbank_parser_tests::from_source::{Rules, reviewed_fixture};
use talkbank_parser_tests::repo_paths::spec_example;
use talkbank_parser_tests::test_error::TestError;

/// Guards: After the second written interval goes backward, the next timed turn is
///   compared with it even though an untimed turn intervenes.
/// Kind: transcript
/// Not a type: Timed turns carry their source selection and advance both applicable timelines.
///   Only written intervals can distinguish the immediate predecessor from an earlier interval
///   with a greater end. Comparing reported lines picks up spillover onto the final turn.
/// State: The checked-in E701 example is immutable. Parsing and validation consult no media,
///   clock or cache.
/// Concurrency: The fixture's source and completed review belong to this invocation.
#[test]
fn a_reported_interval_still_becomes_the_predecessor() -> Result<(), TestError> {
    let source = spec_example("rules/E701/reported-interval-still-becomes-the-predecessor.cha");
    let reviewed = reviewed_fixture(&source, Rules::Default)?;
    let index = SourceIndex::new(reviewed.source());
    let mut lines = reviewed
        .diagnostics()
        .map(|finding| {
            finding
                .location
                .span()
                .map(|span| index.line_col_of(span.start()).0 + 1)
        })
        .collect::<Vec<_>>();
    lines.sort_unstable();
    lines.dedup();
    if lines == [Some(8)] {
        Ok(())
    } else {
        Err(TestError::Failure(format!(
            "expected the second timed turn alone to be flagged, found lines {lines:?}"
        )))
    }
}

// Test state speaker-timing-findings-state: the checked-in E701 example is immutable; parsing,
// validation and serialization consult no media, clock or cache.

// Test concurrency speaker-timing-findings-isolation: the fixture's source, model, findings and
// JSON values belong to this invocation.

/// The second turn starts at 500 ms after a first turn of 1000 to 4000 ms; the fourth starts at
/// 800 ms after an untimed third. The library findings, the findings the diagnostics carry and
/// the JSON both wires write all name the same three violations of the second turn, each against
/// the first, and none for the fourth.
/// Guards: Library callers read exactly the speaker timing validation reports, with "previous"
///   the immediately previous turn (the fourth is compared with the second, whose end is 1200,
///   not with the first, whose end of 4000 would be a 3200 ms overlap), on both JSON wires.
/// Kind: contract
/// Not a type: One walk produces both the library iterator and the diagnostics, and the finding
///   types admit no outside construction. Which earlier turn the walk keeps as the predecessor,
///   and the JSON spelling a consumer reads, are only visible on written intervals and
///   serialized output.
/// State: [speaker-timing-findings-state]
/// Concurrency: [speaker-timing-findings-isolation]
#[test]
fn speaker_timing_findings_are_the_reported_diagnostics() -> Result<(), TestError> {
    use talkbank_model::validation::SpeakerTimingFinding;
    use talkbank_model::{PositionedDiagnostics, ReadChatFile, SelectedMedia};
    use talkbank_transform::diagnostics_wire::WireDiagnostic;

    let source = spec_example("rules/E701/reported-interval-still-becomes-the-predecessor.cha");
    let reviewed = reviewed_fixture(&source, Rules::Default)?;
    let reported: Vec<_> = reviewed.diagnostics().cloned().collect();
    let carried: Vec<SpeakerTimingFinding> = reported
        .iter()
        .filter_map(|diagnostic| diagnostic.speaker_timing().cloned())
        .collect();
    let file = reviewed.into_uncomputed_document();
    let walked: Vec<SpeakerTimingFinding> = file.speaker_timing_findings().collect();
    if walked != carried {
        return Err(TestError::Failure(format!(
            "library findings {walked:?} differ from the diagnostics' {carried:?}"
        )));
    }

    let shape: Vec<_> = walked
        .iter()
        .map(|finding| {
            let overlap = match finding {
                SpeakerTimingFinding::ExcessOverlap { overlap, .. } => Some(overlap.milliseconds()),
                SpeakerTimingFinding::BackwardStart { .. }
                | SpeakerTimingFinding::BackwardDocumentStart { .. } => None,
            };
            (
                finding.code().as_str(),
                finding.previous().idx().raw(),
                finding.current().idx().raw(),
                matches!(finding.current().selection(), SelectedMedia::Terminal(_)),
                overlap,
            )
        })
        .collect();
    let expected = [
        ("E362", 0, 1, true, None),
        ("E701", 0, 1, true, None),
        ("E704", 0, 1, true, Some(3500)),
    ];
    if shape != expected {
        return Err(TestError::Failure(format!(
            "expected {expected:?}, found {shape:?}"
        )));
    }

    let overlap = serde_json::json!({
        "finding": "excess_overlap",
        "previous": {
            "utterance_index": 0,
            "speaker": "CHI",
            "selection": {"bullet": "terminal", "start_ms": 1000, "end_ms": 4000},
        },
        "current": {
            "utterance_index": 1,
            "speaker": "CHI",
            "selection": {"bullet": "terminal", "start_ms": 500, "end_ms": 1200},
        },
        "overlap_ms": 3500,
    });
    let model_json = reported
        .iter()
        .map(serde_json::to_value)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| TestError::Failure(error.to_string()))?;
    let positioned = PositionedDiagnostics::project(reported, &source);
    let validate_json = WireDiagnostic::all(&positioned)
        .iter()
        .map(serde_json::to_value)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| TestError::Failure(error.to_string()))?;
    for (wire, records) in [("model", &model_json), ("validate", &validate_json)] {
        let written: Vec<_> = records
            .iter()
            .filter_map(|record| record.get("speaker_timing"))
            .collect();
        if written.len() != 3 || written[2] != &overlap {
            return Err(TestError::Failure(format!(
                "{wire} JSON speaker_timing values {written:?}, expected three ending in {overlap}"
            )));
        }
    }
    Ok(())
}

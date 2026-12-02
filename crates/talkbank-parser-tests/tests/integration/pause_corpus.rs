//! Public pause projections preserve authored precision and wire spelling.
use talkbank_model::CompletedDiagnostics;
use talkbank_model::ErrorCollector;
use talkbank_model::ReadChatFile as _;
use talkbank_model::model::{
    Pause, PauseDuration, PauseTimedDuration, TimedPause, TranscriptName, UtteranceContent,
    WriteChat,
};

// Test concurrency talkbank-parser-tests-pause-corpus-isolation: no writes, worker threads or
// mutable shared resources.

// Test state talkbank-parser-tests-pause-corpus-state: immutable authored specifications are
// loaded once per contract and shared between native backends. Parser results and schema
// validators are local.

/// Guards: Timed pause schema serde and constructor agree on exact syntax
/// Kind: wire
/// Not a type: TimedPause and PauseTimedDuration separate admitted decimal syntax from supported
///   machine-sized projections. Closed Expected rows retain the sole reconstruction code when
///   appropriate. The two native adapters share one immutable source inventory, and completed
///   findings precede semantic decisions. The generated JSON Schema and serde must accept or refuse
///   the same fifteen authored decimal, overflow, Unicode and delimiter specimens as the
///   constructor. One retained schema observation feeds both comparisons.
/// State: [talkbank-parser-tests-pause-corpus-state]
/// Concurrency: [talkbank-parser-tests-pause-corpus-isolation]
#[test]
fn timed_pause_schema_matches_model_admission() {
    let schema = serde_json::to_value(schemars::schema_for!(TimedPause)).unwrap();
    let schema = jsonschema::validator_for(&schema).unwrap();
    for text in [
        "0.",
        "7:1.234567",
        "4294967296.5",
        "71582788:16.0",
        "",
        "2",
        "1:2",
        "+1.5",
        "-1.5",
        ".5",
        "1:2:3.4",
        "1.2.3",
        "1.5\n",
        "１.5",
        "1.5)",
    ] {
        let wire = serde_json::json!({ "seconds": text });
        let accepted = schema.is_valid(&wire);
        assert_eq!(accepted, TimedPause::new(text).is_ok(), "{text:?}");
        assert_eq!(
            accepted,
            serde_json::from_value::<TimedPause>(wire).is_ok(),
            "{text:?}"
        );
    }
}
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::repo_paths::workspace_root;
use talkbank_parser_tests::test_error::strict_parse;

/// Guards: pause precision survives display and JSON serialization.
/// Kind: wire
/// Not a type: A valid pause value does not establish that both serializers preserve the authored numeric precision represented by that value.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn reference_pause_precision_preserves_display_and_json() {
    let source =
        std::fs::read_to_string(workspace_root().join("corpus/reference/content/pauses-timed.cha"))
            .expect("reference pauses");
    let parser = TreeSitterParser::new().expect("parser");
    let file = strict_parse(parser.parse_chat_file(&source)).expect("clean parse");
    let file = file.align().observe_validation(
        talkbank_model::RuleSelection::new(),
        &talkbank_model::NullErrorSink,
        TranscriptName::Anonymous,
    );
    let errors = file.validation_diagnostics();
    assert!(errors.is_empty(), "{:?}", errors);
    let mut observed = Vec::new();
    let mut pauses = 0;
    for utterance in file.utterances() {
        for item in &utterance.main.content.content {
            let UtteranceContent::Pause(pause) = item else {
                continue;
            };
            pauses += 1;
            assert_eq!(pause.to_string(), pause.to_chat_string());
            let json = serde_json::to_string(pause).expect("pause JSON");
            let decoded: Pause = serde_json::from_str(&json).expect("pause admission");
            assert_eq!(decoded.to_chat_string(), pause.to_chat_string());
            if let PauseDuration::Timed(duration) = &pause.duration {
                let PauseTimedDuration::Parsed(parsed) = duration.projection() else {
                    panic!("reference numeric pause must have a checked projection");
                };
                assert_eq!(parsed.as_str(), duration.as_str());
                observed.push((
                    duration.as_str(),
                    parsed.seconds(),
                    parsed.millis(),
                    duration.total_millis(),
                ));
                // External JSON must carry the authored spelling; missing or
                // numeric values cannot substitute an invented duration.
                let wire = serde_json::to_value(duration).expect("duration JSON");
                assert_eq!(wire["seconds"], duration.as_str());
                let mut missing = wire.clone();
                missing
                    .as_object_mut()
                    .expect("duration object")
                    .remove("seconds");
                assert!(serde_json::from_value::<TimedPause>(missing).is_err());
                let mut wrong_type = wire;
                wrong_type["seconds"] = serde_json::json!(duration.total_millis());
                assert!(serde_json::from_value::<TimedPause>(wrong_type).is_err());
                let PauseDuration::Timed(decoded_duration) = decoded.duration else {
                    panic!("JSON lost timed duration");
                };
                assert_eq!(&decoded_duration, duration);
            }
        }
    }
    assert_eq!(pauses, 9, "three named and six numeric pauses");
    assert_eq!(
        observed,
        [
            ("3.", 3, None, Some(3000)),
            ("0.5", 0, Some(500), Some(500)),
            ("1:30.5", 90, Some(500), Some(90500)),
            ("0.25", 0, Some(250), Some(250)),
            ("0.125", 0, Some(125), Some(125)),
            ("0.1234", 0, Some(123), Some(123)),
        ]
    );
    assert_eq!(
        file.unvalidated_text().into_unvalidated_string(),
        source,
        "precision is not rounded in CHAT"
    );
}

/// Guards: Overflowing minute and second fields preserve authored pause text
/// Kind: wire
/// Not a type: TimedPause and PauseTimedDuration separate admitted decimal syntax from supported
///   machine-sized projections. Closed Expected rows retain the sole reconstruction code when
///   appropriate. The two native adapters share one immutable source inventory, and completed
///   findings precede semantic decisions. Native lowering and JSON must retain the two E316
///   overflow spellings and the BeyondProjection state while CHAT output supplies the terminal
///   newline. Numeric range admission cannot prove these external serialization bytes.
/// State: [talkbank-parser-tests-pause-corpus-state]
/// Concurrency: [talkbank-parser-tests-pause-corpus-isolation]
#[test]
fn oversized_pause_fields_preserve_source_without_numeric_projection() {
    fn check(parser: &impl talkbank_model::ChatParser) {
        for example in [
            "rules/E316/timed-pause-minute-field-exceeds-the-numeric-projection-rang.cha",
            "rules/E316/timed-pause-second-field-exceeds-the-numeric-projection-rang.cha",
        ] {
            let source = talkbank_parser_tests::repo_paths::spec_example(example);
            let errors = ErrorCollector::new();
            let mut file = parser
                .parse_chat_file(&source, 29, &errors)
                .into_option()
                .unwrap();
            file.report(
                talkbank_model::validation::ReportCoverage::complete(),
                &errors,
                TranscriptName::Anonymous,
            );
            assert!(
                CompletedDiagnostics::admit(errors.into_vec())
                    .expect("native operation completed")
                    .diagnostics()
                    .is_empty(),
                "{example}"
            );
            assert_eq!(file.unvalidated_text().into_unvalidated_string(), source);
            let pauses: Vec<_> = file
                .utterances()
                .flat_map(|utterance| &utterance.main.content.content)
                .filter_map(|item| {
                    let UtteranceContent::Pause(pause) = item else {
                        return None;
                    };
                    Some(pause)
                })
                .collect();
            let [pause] = pauses.as_slice() else {
                panic!("expected one pause: {example}");
            };
            let PauseDuration::Timed(duration) = &pause.duration else {
                panic!("expected timed pause: {example}");
            };
            let PauseTimedDuration::BeyondProjection(raw) = duration.projection() else {
                panic!("overflow must not fabricate a numeric projection: {example}");
            };
            assert_eq!(raw.as_str(), duration.as_str());
            assert_eq!(duration.total_millis(), None);
            let wire = serde_json::to_value(pause).unwrap();
            let decoded: Pause = serde_json::from_value(wire).unwrap();
            assert_eq!(decoded.duration, pause.duration);
            assert_eq!(decoded.to_chat_string(), pause.to_chat_string());
        }
    }
    check(&TreeSitterParser::new().unwrap());
    check(&talkbank_parser_re2c::Re2cParser::new());
}

/// Guards: A pause built from a length is written in a form both parsers read back into an equal
///   pause (same spelling, same projection), across sub-second, minute and hour boundaries and
///   the projection's last whole second, so a producer that holds a length never spells a pause.
/// Kind: contract
/// Not a type: `PauseLength` bounds what can be written and `TimedPause::from_length` is the one
///   writer, but agreement between that writer and two independent lexers is a property of three
///   implementations that no type relates.
/// State: [talkbank-parser-tests-pause-corpus-state]
/// Concurrency: [talkbank-parser-tests-pause-corpus-isolation]
#[test]
fn a_pause_built_from_a_length_reads_back_as_itself_on_both_parsers() {
    use talkbank_model::model::PauseLength;

    let boundaries = [
        0,
        1,
        9,
        10,
        99,
        100,
        999,
        1_000,
        59_999,
        60_000,
        60_001,
        599_999,
        600_000,
        3_599_999,
        3_600_000,
        3_600_001,
        86_399_999,
        86_400_000,
        u64::from(u32::MAX) * 1000 + 999,
    ];
    // A stride that is not a multiple of 10 visits every count of trailing
    // fractional zeros, every seconds digit and minutes past the hour.
    let sweep = (0..=7_300_000u64).step_by(7_919);
    let lengths: Vec<u64> = boundaries.into_iter().chain(sweep).collect();

    fn check(parser: &impl talkbank_model::ChatParser, lengths: &[u64]) {
        for &millis in lengths {
            let built = TimedPause::from_length(PauseLength::from_millis(millis).unwrap());
            let pause = Pause::new(
                talkbank_model::Location::Unlocated,
                PauseDuration::Timed(built),
            );
            let input = format!("*CHI:\thello {} there .\n", pause.to_chat_string());
            let errors = ErrorCollector::new();
            let main = parser
                .parse_main_tier(&input, 0, &errors)
                .into_option()
                .unwrap_or_else(|| panic!("{input:?} did not parse"));
            assert!(errors.into_vec().is_empty(), "{input:?}");
            let read: Vec<_> = main
                .content
                .content
                .iter()
                .filter_map(|item| {
                    let UtteranceContent::Pause(read) = item else {
                        return None;
                    };
                    Some(&read.duration)
                })
                .collect();
            assert_eq!(read, [&pause.duration], "{input:?}");
        }
    }
    check(&TreeSitterParser::new().unwrap(), &lengths);
    check(&talkbank_parser_re2c::Re2cParser::new(), &lengths);
}

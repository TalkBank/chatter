//! Channel transport cannot alter the proof/refusal produced from canonical CHAT.

use talkbank_model::errors::ChannelErrorSink;
use talkbank_model::model::{SemanticEq, TranscriptName};
use talkbank_model::{CompletedDiagnostics, ErrorCollector, RuleSelection};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::repo_paths::SpecExamplePath;
use talkbank_transform::parse_validated_with_parser;

/// Guards: Channel delivery preserves source admission and complete diagnostic ordering
/// Kind: contract
/// Not a type: Accepted and refused parsing outcomes are closed capabilities. CompletedDiagnostics
///   admits actual collector and channel observations before their ordinary ordered findings are
///   compared. Crossbeam sender drop must end the real drain, and a disconnected receiver must
///   preserve the E702 and E370 source outcomes.
/// State: Read-only three spec files, in-process crossbeam channels and native parser. Collector is
///   the reference adapter; actual channel closure and receiver disappearance are the claims.
/// Concurrency: Each test owns both channel endpoints; dropping the sole sender terminates
///   synchronous draining. No worker thread or shared channel exists.
#[test]
fn spec_channel_transport_preserves_diagnostics_and_admission() {
    let parser = TreeSitterParser::new().expect("parser");
    enum Admission {
        Accepted,
        Refused,
    }
    // Legal morphology, parse recovery, and cleanly parsed structural invalidity.
    for (fixture, admission) in [
        (
            SpecExamplePath::new("rules/E702/single-lemma-control.cha"),
            Admission::Accepted,
        ),
        (
            SpecExamplePath::new("rules/E702/item-without-a-pipe.cha"),
            Admission::Refused,
        ),
        (
            SpecExamplePath::new("rules/E370/a-repetition-followed-only-by-the-terminator.cha"),
            Admission::Refused,
        ),
    ] {
        let source = fixture.read();
        let fixture = fixture.name();
        let policy = RuleSelection::new();
        let expected_errors = ErrorCollector::new();
        let expected = parse_validated_with_parser(
            &parser,
            &source,
            policy,
            TranscriptName::Anonymous,
            &expected_errors,
        );
        assert_eq!(
            expected.is_ok(),
            matches!(admission, Admission::Accepted),
            "{fixture}: authored validity control"
        );

        let (sender, receiver) = crossbeam_channel::unbounded();
        let sink = ChannelErrorSink::new(sender);
        let streamed =
            parse_validated_with_parser(&parser, &source, policy, TranscriptName::Anonymous, &sink);
        // Sender ownership closes the stream; the drain cannot wait for a
        // sender retained elsewhere. This is transport completion, not validity.
        drop(sink);
        let received = CompletedDiagnostics::admit(receiver.into_iter().collect())
            .expect("channel producer completed");
        let collected = CompletedDiagnostics::admit(expected_errors.into_vec())
            .expect("collector producer completed");
        assert_eq!(
            received.diagnostics(),
            collected.diagnostics(),
            "{fixture}: complete ordered diagnostics"
        );

        let (sender, receiver) = crossbeam_channel::unbounded();
        drop(receiver);
        let disconnected = parse_validated_with_parser(
            &parser,
            &source,
            policy,
            TranscriptName::Anonymous,
            &ChannelErrorSink::new(sender),
        );
        match (expected, streamed, disconnected) {
            (Ok(expected), Ok(streamed), Ok(disconnected)) => {
                assert!(expected.document().semantic_eq(streamed.document()));
                assert!(expected.document().semantic_eq(disconnected.document()));
                assert_eq!(expected.rules(), streamed.rules());
                assert_eq!(expected.rules(), disconnected.rules());
            }
            (Err(expected), Err(streamed), Err(disconnected)) => {
                assert_eq!(
                    std::mem::discriminant(&expected),
                    std::mem::discriminant(&streamed)
                );
                assert_eq!(
                    std::mem::discriminant(&expected),
                    std::mem::discriminant(&disconnected)
                );
            }
            results => panic!("{fixture}: transport changed admission: {results:?}"),
        }
    }
}

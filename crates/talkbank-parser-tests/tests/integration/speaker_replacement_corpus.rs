//! Lexical identity evidence follows spoken originals, not replacement targets.

use talkbank_model::{ChatFile, ErrorFreeDocument, Line, SpeakerCode};
use talkbank_parser_tests::test_error::valid_fixture;
use talkbank_transform::speaker_id::{
    ConfidenceMargin, ConfidenceThreshold, RecordedSpeakerIdentificationAttempt, identify_mapping,
};

enum SpokenForm {
    Original,
    Replacement,
    AnnotatedReplacement,
}

/// Borrow the admitted source and clone only the retained authored lines.
fn select_utterance(chat: &impl ErrorFreeDocument, form: SpokenForm) -> ChatFile {
    let selected = match form {
        SpokenForm::Original => 4,
        SpokenForm::Replacement => 5,
        SpokenForm::AnnotatedReplacement => 8,
    };
    let mut ordinal = 0;
    let lines = chat
        .document()
        .lines()
        .iter()
        .filter(|line| match line {
            Line::Record(record) => panic!("a test fixture holds a file record: {record:?}"),
            Line::Unreadable(line) => {
                panic!(
                    "a test fixture holds an unreadable line: {:?}",
                    line.bytes()
                )
            }
            Line::Utterance(_) => {
                let retain = ordinal == 1 || ordinal == selected;
                ordinal += 1;
                retain
            }
            Line::Header(_) => true,
        })
        .cloned()
        .collect();
    let selected = ChatFile::new(lines);
    assert_eq!(
        selected.utterances().count(),
        2,
        "both authored speakers remain"
    );
    selected
}

///
/// Guards: Lexical evidence counts spoken originals through replacement annotation
/// Kind: policy
/// Not a type: SpokenForm closes the three authored utterance roles. select_utterance requires the
///   sealed ErrorFreeDocument capability and clones only retained source lines. ConfidenceMatch
///   retains actual acceptance and threshold through recording. Seven immutable serialization
///   replays and three full-document clone-before-filter setups are removed. The original, replaced
///   and annotated source utterances must produce four shared spoken tokens and zero mother support
///   in both comparison directions. Native parsed replacement semantics and exact recorded support
///   remain independent policy evidence after typed source selection.
/// State: One compiled-in admitted replacement source and local selected-line models with retained
///   original headers.
/// Concurrency: Immutable source borrowing and local comparison owners. No filesystem, provider or
///   worker effects.
#[test]
fn replaced_speech_matches_its_original_without_counting_replacement_targets() {
    let chat = valid_fixture(include_str!(
        "../../../../corpus/reference/annotation/errors-and-replacements.cha"
    ));
    // Authored controls: the donor says "this is child [= a+er b] speaking";
    // the references say child [: a+er b] and child [: children] [e].
    // All have four spoken tokens; replacement targets add no lexical weight.
    let donor = select_utterance(&chat, SpokenForm::Original);
    let child = SpeakerCode::new("CHI");
    let mother = SpeakerCode::new("MOT");
    for selected in [SpokenForm::Replacement, SpokenForm::AnnotatedReplacement] {
        let reference = select_utterance(&chat, selected);
        let report = identify_mapping(&reference, &child, &donor, ConfidenceThreshold::DEFAULT)
            .expect("spoken originals agree with the authored donor");
        assert_eq!(report.winner(), &child);
        let evidence = report.evidence_for(&child).expect("child support");
        assert_eq!(evidence.reference_tokens(), 4);
        assert_eq!(evidence.donor_tokens(), 4);
        assert_eq!(evidence.shared_tokens(), 4);
        assert_eq!(evidence.union_tokens(), 4);
        assert_eq!(evidence.score().value(), 1.0);
        assert_eq!(
            report
                .evidence_for(&mother)
                .expect("mother support")
                .shared_tokens(),
            0
        );
        assert!(matches!(report.margin(), ConfidenceMargin::Unbounded));
        let wire = serde_json::to_value(RecordedSpeakerIdentificationAttempt::accepted(&report))
            .expect("replacement support wire");
        assert_eq!(wire["outcome"], "accepted");
        assert_eq!(wire["match_report"]["speakers"]["CHI"]["shared_tokens"], 4);
        let reversed = identify_mapping(&donor, &child, &reference, ConfidenceThreshold::DEFAULT)
            .expect("input replacements follow the same spoken-form policy");
        assert_eq!(reversed.evidence_for(&child), report.evidence_for(&child));
    }
}

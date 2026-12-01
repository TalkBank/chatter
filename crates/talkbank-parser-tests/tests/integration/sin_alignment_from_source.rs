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

//! Source-owned SIN relationships reuse the fixture's completed model review.

use talkbank_model::alignment::{IndexPair, MainTierAlignment, MainWordIndex, SinItemIndex};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::from_source::SingleSpeaker;
use talkbank_parser_tests::test_error::TestError;

/// Guards: words, literal zero actions and gestures retain exact SIN rows and E718/E719 findings.
/// Kind: boundary
/// Not a type: The immutable native producer carries domain counts and streamed correspondence.
///   Actual CHAT token bytes still determine the source and target populations, literal-zero
///   meaning and ordered count findings. Explicit expected rows observe that semantic choice.
/// State: One native parser admits five authored source populations. Each retained ModelReview
///   supplies its actual computed alignment and findings without withdrawing or recomputing it.
/// Concurrency: Immutable inputs and review owners are local. No filesystem, process or clock.
#[test]
fn source_populations_retain_computed_sign_relationships() -> Result<(), TestError> {
    let parser = TreeSitterParser::new()?;
    for (main, sin, codes, expected) in [
        (
            "one two .",
            "g:toy:dpoint 0",
            &[][..],
            vec![(Some(0), Some(0)), (Some(1), Some(1))],
        ),
        (
            "one two three .",
            "g:toy:dpoint 0",
            &["E718"][..],
            vec![(Some(0), Some(0)), (Some(1), Some(1)), (Some(2), None)],
        ),
        (
            "one .",
            "g:toy:dpoint 0",
            &["E719"][..],
            vec![(Some(0), Some(0)), (None, Some(1))],
        ),
        (
            "what shall we get ?",
            "0 0 0 0",
            &[][..],
            vec![
                (Some(0), Some(0)),
                (Some(1), Some(1)),
                (Some(2), Some(2)),
                (Some(3), Some(3)),
            ],
        ),
        ("junk .", "g:toy:dpoint", &[][..], vec![(Some(0), Some(0))]),
    ] {
        let lines = format!("*CHI:\t{main}\n%sin:\t{sin}");
        let review = SingleSpeaker::english(&lines).reviewed(&parser, codes)?;
        let utterance = review
            .document()
            .utterances()
            .next()
            .expect("source utterance");
        let alignment = utterance
            .alignments()
            .expect("computed relationships")
            .sin
            .as_ref()
            .expect("sign relationship");
        let actual: Vec<_> = alignment
            .pairs()
            .map(|row| (row.source(), row.target()))
            .collect();
        assert_eq!(actual, expected);
        assert_eq!(
            alignment
                .errors()
                .iter()
                .map(|error| error.code.as_str())
                .collect::<Vec<_>>(),
            codes
        );
        for (source, target) in expected {
            if let (Some(source), Some(target)) = (source, target) {
                assert_eq!(
                    alignment.source_for_target(SinItemIndex::new(target)),
                    Some(MainWordIndex::new(source))
                );
                assert_eq!(
                    alignment.target_for_source(MainWordIndex::new(source)),
                    Some(SinItemIndex::new(target))
                );
            }
        }
    }
    Ok(())
}

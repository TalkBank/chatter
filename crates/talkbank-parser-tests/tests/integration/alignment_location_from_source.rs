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

//! A tier count mismatch is reported AT THE MAIN TIER, over real spans.
//!
//! # What this replaces, and why it is a stronger claim
//!
//! `talkbank-model`'s `alignment/location_tests.rs` built a `MainTier` with
//! `Span::new(0, 20)` and a trailing comment reading
//! `// *CHI: one two .`, then asserted the error landed at 0..20. The span and
//! the comment are two statements of one fact, joined by nothing: change the
//! comment's text and the number stays right, change the number and the
//! comment stays plausible. Worse, 0..20 is only meaningful against bytes the
//! test does not contain.
//!
//! Here the span comes from the parse, so the assertion can be the one that
//! actually matters: the diagnostic points at the SAME span the main tier
//! occupies, whatever offset that is. A hardcoded number cannot say that, and
//! a test that hardcodes one passes just as happily when the diagnostic is
//! pinned to the wrong tier by an offset that happens to match.
//!
//! # Why the whole-file route
//!
//! `align_main_to_pho` and its siblings are `pub(crate)`, so nothing outside
//! `talkbank-model` calls them; the diagnostics they produce reach a user
//! through `validate`, and that is the path measured here.

use talkbank_model::model::TranscriptName;
use talkbank_model::{CompletedDiagnostics, ErrorCode, ErrorCollector};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::from_source::SingleSpeaker;
use talkbank_parser_tests::test_error::TestError;

/// One transcript body and the count-mismatch code it must report.
struct Case {
    /// What the case is, for the failure report.
    what: &'static str,
    /// The main tier and its dependent tier, after the header block.
    body: &'static str,
    /// The code, or `None` for a case that must report no mismatch at all.
    code: Option<ErrorCode>,
}

/// Every tier whose item count is checked against the main tier, over and
/// under, with an aligned control.
const CASES: &[Case] = &[
    Case {
        what: "%pho with fewer items than the main tier",
        body: "*CHI:\tone two .\n%pho:\twan\n",
        code: Some(ErrorCode::PhoCountMismatchTooFew),
    },
    Case {
        what: "%pho with more items than the main tier",
        body: "*CHI:\tone .\n%pho:\twan tu\n",
        code: Some(ErrorCode::PhoCountMismatchTooMany),
    },
    Case {
        what: "%sin with fewer items than the main tier",
        body: "*CHI:\tI want cookie .\n%sin:\tPOINT REACH\n",
        code: Some(ErrorCode::SinCountMismatchTooFew),
    },
    Case {
        what: "%sin with more items than the main tier",
        body: "*CHI:\twant cookie .\n%sin:\tPOINT REACH GRAB\n",
        code: Some(ErrorCode::SinCountMismatchTooMany),
    },
    Case {
        what: "%mor with fewer items than the main tier",
        body: "*CHI:\tone two .\n%mor:\tn|one .\n",
        code: Some(ErrorCode::MorCountMismatchTooFew),
    },
    Case {
        what: "%mor with more items than the main tier",
        body: "*CHI:\tone .\n%mor:\tn|one n|two .\n",
        code: Some(ErrorCode::MorCountMismatchTooMany),
    },
    Case {
        what: "an aligned %mor tier",
        body: "*CHI:\tone two .\n%mor:\tn|one n|two .\n",
        code: None,
    },
];

/// Every count mismatch is reported at the main tier's own span.
///
/// SURVIVES a type change, and says which category: this is where a
/// DIAGNOSTIC POINTS, which no signature describes. The alignment layer
/// deliberately anchors a count mismatch at the main tier rather than at the
/// dependent one, so an editor highlights the utterance a person has to
/// repair; that is a policy with a real alternative, and it is what this pins.
/// Guards: Count mismatch diagnostics point at the producing main tier
/// Kind: policy
/// Not a type: SingleSpeaker supplies one document scaffold. CompletedDiagnostics admits the parse
///   and ModelReview retains the actual alignment computations. The diagnostic owner consumes
///   completed findings after the main span is observed, and typed ErrorCode expectations
///   distinguish mismatch cases from the aligned control. Seven actual MOR, PHO and SIN source
///   controls must select their specified over/under count code exactly once and anchor it at the
///   native main-tier span, while the aligned control reports none.
/// State: Exact in-memory source bodies are parsed and reviewed natively. No external state is
///   required.
/// Concurrency: Each source, model review and completed diagnostic batch is invocation-owned.
#[test]
fn a_count_mismatch_points_at_the_main_tier() -> Result<(), TestError> {
    let parser = TreeSitterParser::new().map_err(|err| TestError::ParserInit(err.to_string()))?;
    let mut wrong = Vec::new();

    for case in CASES {
        let source = SingleSpeaker::english(case.body).source();
        let errors = ErrorCollector::new();
        let file = parser.parse_chat_file_streaming(&source, &errors);
        let mut reported = CompletedDiagnostics::admit(errors.into_vec())
            .map_err(|failure| TestError::Failure(failure.to_string()))?;
        let review = file
            .review_with_policy(
                talkbank_model::RuleSelection::new(),
                TranscriptName::Anonymous,
            )
            .map_err(|failure| TestError::Failure(failure.to_string()))?;
        // The main tier's span, read off the PARSE rather than written down.
        // This is the whole difference from the predecessor: there is no
        // number here to disagree with the text.
        let main_span = review
            .document()
            .utterances()
            .next()
            .map(|turn| turn.main.location);
        let Some(main_span) = main_span else {
            wrong.push(format!("{}: the fixture built no utterance", case.what));
            continue;
        };

        reported.append(review.into_diagnostics());
        let reported = reported.diagnostics();
        match case.code {
            None => {
                let mismatches: Vec<ErrorCode> = reported
                    .iter()
                    .map(|error| error.code)
                    .filter(|code| CASES.iter().any(|case| case.code == Some(*code)))
                    .collect();
                if !mismatches.is_empty() {
                    wrong.push(format!(
                        "{}: aligned tiers reported {mismatches:?}",
                        case.what
                    ));
                }
            }
            Some(code) => {
                let found: Vec<_> = reported.iter().filter(|error| error.code == code).collect();
                match found.as_slice() {
                    [] => {
                        let got: Vec<&str> = reported.iter().map(|e| e.code.as_str()).collect();
                        wrong.push(format!("{}: expected {code} and got {got:?}", case.what));
                    }
                    [error] => {
                        if error.location.span().expect("located diagnostic")
                            != main_span.span().expect("located")
                        {
                            wrong.push(format!(
                                "{}: {code} points at {:?} and the main tier is at {main_span:?}",
                                case.what,
                                error.location.span().expect("located diagnostic")
                            ));
                        }
                    }
                    many => wrong.push(format!(
                        "{}: {code} was reported {} times, and a count mismatch is one fault",
                        case.what,
                        many.len()
                    )),
                }
            }
        }
    }

    assert!(
        wrong.is_empty(),
        "{} of {} alignment cases were wrong:\n  {}",
        wrong.len(),
        CASES.len(),
        wrong.join("\n  ")
    );
    Ok(())
}

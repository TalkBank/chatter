//! Public lexical token contracts exercised with canonical full-file specs.
#![allow(clippy::expect_used, clippy::panic)]

use talkbank_model::model::Header;
use talkbank_parser::{TreeSitterParser, tokens::parse_age_format_token};
use talkbank_parser_tests::test_error::strict_parse;

/// Guards: Age token recognition remains distinct from complete CHAT age-format validity
/// Kind: boundary
/// Not a type: The lexical expectation is a closed type and validity is the E517 page's claim,
///   so the two statuses come from different owners and cannot be interchanged. Existing age-value admission preserves actual raw spelling
///   and the E517 validator independently classifies CHAT formatting.  Every E517 fixture
///   (accepted and rejected tokens, valid forms, malformed formatting and out-of-range parts)
///   is exercised. The real lexical parser must preserve admitted spelling while the model validator
///   emits or omits E517 independently. A lexically accepted token does not choose the format
///   policy.
/// State: [spec-registry-inputs]
/// Concurrency: [spec-registry-inputs-isolation]
#[test]
fn age_token_lexical_acceptance_is_not_chat_age_validity() {
    let page = talkbank_parser_tests::example_claims::ExampleDirectory::rule(
        talkbank_model::ErrorCode::InvalidAgeFormat,
    )
    .expect("the E517 rule page");
    let parser = TreeSitterParser::new().expect("parser");
    // These lexical age tokens need not satisfy E517's zero-padding and
    // trailing-period rules. Missing semicolon, however, is not a token.
    // Whether each example is valid CHAT is the page's claim; whether it is
    // a token is this test's own table, which covers every example.
    enum Lexical {
        Accepted,
        Refused,
    }
    use Lexical::{Accepted as Token, Refused as NoToken};
    let lexical_of = [
        ("one-digit-month-no-period.cha", Token),
        ("two-digit-month-no-period.cha", Token),
        ("one-digit-month.cha", Token),
        ("one-digit-day.cha", Token),
        ("period-instead-of-semicolon.cha", NoToken),
        ("years-months-and-days.cha", Token),
        ("years-and-months.cha", Token),
        ("years-only.cha", NoToken),
        ("no-years.cha", NoToken),
        ("letter-years.cha", NoToken),
        ("no-month-before-period.cha", NoToken),
        ("letter-month.cha", NoToken),
        ("letter-day.cha", NoToken),
        ("letter-month-no-period.cha", NoToken),
        ("month-twelve.cha", Token),
        ("month-forty-five.cha", Token),
        ("day-thirty-one.cha", Token),
        ("day-forty-five.cha", Token),
        ("month-eleven.cha", Token),
        ("day-thirty.cha", Token),
        ("zero-years-zero-months.cha", Token),
        ("zero-months-and-days.cha", Token),
    ];
    assert_eq!(
        lexical_of.len(),
        page.examples().len(),
        "one lexical verdict per E517 example"
    );
    for (fixture, lexical) in lexical_of {
        let row = page
            .examples()
            .iter()
            .find(|row| row.file().as_os_str() == fixture)
            .expect("an E517 example");
        let source = row.read().expect("canonical age spec");
        let file =
            strict_parse(parser.parse_chat_file(&source)).expect("ID syntax preserves age field");
        let mut witnessed = 0;
        for header in file.headers() {
            if let Header::ID(id) = header {
                let age = id.age.as_ref().expect("authored age field");
                let token = parse_age_format_token(age.as_str());
                match lexical {
                    Lexical::Accepted => assert_eq!(
                        token.as_ref(),
                        Some(age),
                        "token preserves parsed age: {fixture}"
                    ),
                    Lexical::Refused => assert!(token.is_none(), "non-token rejected: {fixture}"),
                }
                witnessed += 1;
            }
        }
        assert_eq!(witnessed, 1);
        let errors = talkbank_model::ErrorCollector::new();
        file.document().clone().report(
            talkbank_model::validation::ReportCoverage::new(
                talkbank_model::RuleSelection::new(),
                talkbank_model::validation::AlignmentValidation::Structure,
            ),
            &errors,
            talkbank_model::model::TranscriptName::Anonymous,
        );
        assert_eq!(
            errors
                .to_vec()
                .iter()
                .any(|error| error.code.as_str() == "E517"),
            row.claim().invalidates(),
            "canonical validity is independent of lexical token recognition: {fixture}"
        );
    }
}

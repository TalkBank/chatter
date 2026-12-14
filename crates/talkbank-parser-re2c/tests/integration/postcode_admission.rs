//! Postcode source locations and normalization through public parser boundaries.

use crate::fixture_utils::{CompletedNative, NativeSource};
use talkbank_model::{ErrorCode, ParseError, SemanticEq, Span};
use talkbank_parser_tests::test_error::FragmentResults;

/// Guards: Postcode recovery retains source geometry and legal padding
/// Kind: wire
/// Not a type: `NativeSource` admits the actual source range. Its consuming fixed parser operations
///   alone can construct `CompletedNative`. Private state payloads retain the exact source, outcome
///   and intrinsically completed findings. Clean and reported-refusal transitions expose distinct
///   capabilities.  Actual blank and padded postcode brackets must preserve their raw marker exact
///   diagnostic extent normalized value and cross-backend meaning through three real entry points;
///   the recovered main-tier and utterance fragments are refused.
/// State: none; the example is compiled in with `include_str!`
/// Concurrency: none
#[test]
fn postcode_admission_matches_the_spec_at_file_and_fragment_boundaries() {
    let parser = talkbank_parser_re2c::Re2cParser::new();

    // The specification's own example, not a parallel CHAT corpus.
    let source = include_str!("../../../../spec/rules/E363/a-postcode-of-spaces-only.cha");
    let main = source.lines().find(|line| line.starts_with('*')).unwrap();
    let main_offset = source.find(main).unwrap();
    let postcode_start = source.find("[+").unwrap();
    let postcode_end = postcode_start + source[postcode_start..].find(']').unwrap() + 1;
    let expected = Span::new(postcode_start, postcode_end);

    for external_offset in [0, 200] {
        let observed = NativeSource::new(source, external_offset)
            .unwrap()
            .file(&parser)
            .unwrap();
        let diagnosis = postcode_diagnostic(&observed);
        assert_eq!(
            diagnosis.location.span().expect("located diagnostic"),
            Span::new(
                postcode_start + external_offset,
                postcode_end + external_offset
            )
        );
        // The whole-file parse keeps the rejected postcode, read-only.
        let file = observed.recovered_model().expect("the file is retained");
        let tier = file
            .lines()
            .iter()
            .find_map(|line| match line {
                talkbank_model::Line::Utterance(utterance) => Some(&utterance.main),
                talkbank_model::Line::Header(_)
                | talkbank_model::Line::Unreadable(_)
                | talkbank_model::Line::Record(_) => None,
            })
            .expect("recovery preserves the main tier");
        assert_eq!(tier.content.ending.postcodes().len(), 1);
        assert_eq!(
            tier.content.ending.postcodes()[0].unparsed_source(),
            Some("[+  ]")
        );
    }

    // The main-tier and utterance fragments refuse the recovered value and
    // still report where the postcode is.
    let observed_tier = NativeSource::new(main, main_offset)
        .unwrap()
        .main(&parser)
        .unwrap();
    assert!(!observed_tier.outcome().is_parsed());
    let diagnosis = postcode_finding(&observed_tier);
    assert_eq!(
        diagnosis.location.span().expect("located diagnostic"),
        expected
    );
    let observed_utterance = NativeSource::new(main, main_offset)
        .unwrap()
        .utterance(&parser)
        .unwrap();
    assert!(!observed_utterance.outcome().is_parsed());
    let diagnosis = postcode_finding(&observed_utterance);
    assert_eq!(
        diagnosis.location.span().expect("located diagnostic"),
        expected
    );

    let legal =
        include_str!("../../../../spec/rules/E363/padding-inside-a-postcode-is-trimmed.cha");
    let main = legal.lines().find(|line| line.starts_with('*')).unwrap();
    let observed = NativeSource::new(main, 0)
        .unwrap()
        .main(&parser)
        .unwrap()
        .clean()
        .unwrap();
    let actual = observed.model();
    let canonical = talkbank_parser::TreeSitterParser::new()
        .unwrap()
        .main_tier_result(main)
        .unwrap();
    assert!(canonical.semantic_eq(actual));
    assert_eq!(
        actual.content.ending.postcodes()[0]
            .text()
            .expect("admitted postcode"),
        "bch"
    );
}

fn postcode_diagnostic<'observation, T>(
    observed: &'observation CompletedNative<'_, T>,
) -> &'observation ParseError {
    assert!(observed.outcome().is_parsed(), "recovery retains a model");
    postcode_finding(observed)
}

fn postcode_finding<'observation, T>(
    observed: &'observation CompletedNative<'_, T>,
) -> &'observation ParseError {
    let mut findings = observed
        .findings()
        .iter()
        .filter(|finding| finding.code == ErrorCode::InvalidPostcode);
    let finding = findings.next().expect("one invalid-postcode finding");
    assert!(findings.next().is_none(), "one invalid-postcode finding");
    finding
}

/// Guards: A freecode with extra leading padding (`[^  freecode 1]`) gets the same model from
///   both parsers: leading content preserved by the shared code payload. re2c's shared extraction
///   macro trimmed both ends and diverged until 2026-11-18 (one-edit sweep).
/// Kind: contract
/// Not a type: Both parsers hand their raw payload to the same model constructor; which bytes each
///   lexer passes it is behavior of the lexers, observable only by parsing.
/// State: One line of committed reference bytes, edited in memory, parsed by two in-memory parsers.
/// Concurrency: none
#[test]
fn padded_freecode_has_one_meaning_in_both_parsers() {
    const REFERENCE: &str =
        include_str!("../../../../corpus/reference/content/postcodes-and-freecodes.cha");
    let reference_line = REFERENCE
        .lines()
        .find(|line| line.starts_with('*') && line.contains("[^ freecode 1]"))
        .unwrap();
    let main = reference_line.replacen("[^ freecode 1]", "[^  freecode 1]", 1);
    let re2c = NativeSource::new(&main, 0)
        .unwrap()
        .main(&talkbank_parser_re2c::Re2cParser::new())
        .unwrap()
        .clean()
        .unwrap();
    let canonical = talkbank_parser::TreeSitterParser::new()
        .unwrap()
        .main_tier_result(&main)
        .unwrap();
    assert!(canonical.semantic_eq(re2c.model()));
}

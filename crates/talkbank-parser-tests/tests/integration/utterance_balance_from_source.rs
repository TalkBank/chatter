//! Balance rules inside one utterance, over utterances the parser built.
//!
//! The parser must build each fixture successfully. Check emitted balance
//! diagnostics in order, including repeated codes for different openings.
//! Quotation is covered separately over authored quote syntax.

use talkbank_model::{ChatParser, ErrorCode, RuleSelection};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_re2c::Re2cParser;

use crate::source_capture::AdmittedReview;

/// One expected balance diagnostic, with a distinguishing message fragment.
struct Finding {
    code: ErrorCode,
    message: &'static str,
}

struct Row {
    what: &'static str,
    /// Main-tier content after the tab, including the terminator.
    utterance: &'static str,
    findings: &'static [Finding],
}

const FAMILY: &[ErrorCode] = &[
    ErrorCode::UnbalancedCADelimiter,
    ErrorCode::UnmatchedUnderlineBegin,
    ErrorCode::UnmatchedUnderlineEnd,
    ErrorCode::InvalidOverlapIndex,
    ErrorCode::WordOnlyRepetitionSegments,
];

const ROWS: &[Row] = &[
    // ── Underline balance (E356, E357) ───────────────────────────────
    //
    // The markers are CONTROL CHARACTERS, written as escapes throughout:
    // `\u{2}\u{1}` opens and `\u{2}\u{2}` closes. Literally they would be
    // invisible here and indistinguishable from each other.
    Row {
        what: "an underline that never closes",
        utterance: "hello \u{2}\u{1}world .",
        findings: &[Finding {
            code: ErrorCode::UnmatchedUnderlineBegin,
            message: "Unmatched underline begin",
        }],
    },
    Row {
        what: "an underline end with no begin",
        utterance: "hello \u{2}\u{2}world .",
        findings: &[Finding {
            code: ErrorCode::UnmatchedUnderlineEnd,
            message: "Unmatched underline end",
        }],
    },
    Row {
        what: "a balanced underline",
        utterance: "hello \u{2}\u{1}world\u{2}\u{2} again .",
        findings: &[],
    },
    Row {
        // End, begin, end: the predecessor's shape. The first end has nothing
        // open, and the begin IS closed by the second end, so exactly ONE
        // error, E357. A version with the begin left open reports both codes
        // and tests something else.
        what: "an underline end, then a balanced pair",
        utterance: "hello \u{2}\u{2}one \u{2}\u{1}two\u{2}\u{2} .",
        findings: &[Finding {
            code: ErrorCode::UnmatchedUnderlineEnd,
            message: "Unmatched underline end",
        }],
    },
    Row {
        // Begin, begin, end: the predecessor's shape. One begin is closed and
        // one is not, so exactly ONE E356: a partial close still leaves a
        // residue.
        what: "two underlines opened and one closed",
        utterance: "hello \u{2}\u{1}one \u{2}\u{1}two\u{2}\u{2} .",
        findings: &[Finding {
            code: ErrorCode::UnmatchedUnderlineBegin,
            message: "unclosed begin marker",
        }],
    },
    Row {
        // Nested structures obey the same rule: the predecessor assembled a
        // `Group` around a `Word` ending in an `UnderlineEnd`. A retrace group
        // spells the same shape.
        what: "an underline end inside a retrace group",
        utterance: "<x\u{2}\u{2}> [//] hello .",
        findings: &[Finding {
            code: ErrorCode::UnmatchedUnderlineEnd,
            message: "Unmatched underline end",
        }],
    },
    Row {
        what: "a balanced underline inside a retrace group",
        utterance: "<\u{2}\u{1}x\u{2}\u{2}> [//] hello .",
        findings: &[],
    },
    // ── Overlap index range (E373) ───────────────────────────────────
    //
    // The rule reads CA overlap markers (`⌈⌉`) only; a scoped `[<n]` is never
    // collected by the traversal it walks, so a `[<n]` row would be a control
    // that the rule never sees. The control is an IN-RANGE CA index.
    Row {
        what: "a CA overlap index below the legal range",
        utterance: "\u{2308}1 hello \u{2309} .",
        findings: &[Finding {
            code: ErrorCode::InvalidOverlapIndex,
            message: "1",
        }],
    },
    Row {
        what: "a CA overlap index at the top of the legal range",
        utterance: "\u{2308}9 hello \u{2309} .",
        findings: &[],
    },
];

type MarkupFinding = (ErrorCode, &'static str);

fn check_markup_spec(parser: &impl ChatParser, source: &str, expected: &[MarkupFinding]) {
    let checked = AdmittedReview::parse(parser, source, RuleSelection::new());
    let findings: Vec<_> = checked
        .findings()
        .filter(|(finding, _)| FAMILY.contains(&finding.code))
        .map(|(finding, text)| (finding.code, text.expect("source-owned markup location")))
        .collect();
    assert_eq!(findings, expected, "{}: {source}", parser.parser_name());
}

/// Guards: The shared markup scan retains the established order of unmatched
///   underline, CA and repetition findings, with each location bound to its
///   authored marker or word. Replacement targets pair CA delimiters only within
///   their replacement and do not enter the repetition-stem rule. Overlap indices retain their bounds.
/// Kind: policy
/// Not a type: Parse admission keeps the actual words and markers together.
///   The paired, unpaired and interleaved bytes still determine which openings
///   survive, which spelling is a replacement target, and where findings point.
///   The overlap outcomes depend on the authored digits.
/// State: Authored fixtures are embedded and immutable. Each native parser
///   and admitted review observes its own input with no writable fixture.
/// Concurrency: All parser and diagnostic state belongs to this test.
#[test]
fn every_balance_rule_holds_over_a_parsed_utterance() {
    let tree = TreeSitterParser::new().expect("Tree-sitter parser");
    let re2c = Re2cParser::new();
    use ErrorCode::{
        UnbalancedCADelimiter, UnmatchedUnderlineBegin, UnmatchedUnderlineEnd,
        WordOnlyRepetitionSegments,
    };
    let authored: &[(&str, &[MarkupFinding])] = &[
        (
            include_str!(
                "../../../../spec/rules/E230/delete-the-closing-marker-after-a-retraced-replacement.cha"
            ),
            &[(UnbalancedCADelimiter, "°quiet")],
        ),
        (
            include_str!(
                "../../../../spec/rules/E230/different-delimiter-types-pair-independently.cha"
            ),
            &[],
        ),
        // A replacement's delimiters pair only within it: the spoken one is
        // reported first, then the one the replacement left open.
        (
            include_str!("../../../../spec/rules/E230/a-ca-pair-split-across-a-replacement.cha"),
            &[
                (UnbalancedCADelimiter, "voice°"),
                (UnbalancedCADelimiter, "°quiet"),
            ],
        ),
        (
            include_str!("../../../../spec/rules/E230/a-ca-pair-inside-a-replacement-control.cha"),
            &[],
        ),
        (
            include_str!("../../../../spec/rules/E753/repetition-among-other-markup-faults.cha"),
            &[
                (UnmatchedUnderlineEnd, "\u{2}\u{2}"),
                (UnmatchedUnderlineBegin, "\u{2}\u{1}"),
                (UnbalancedCADelimiter, "∇slow"),
                (UnbalancedCADelimiter, "∆fast"),
                (WordOnlyRepetitionSegments, "↫ba↫"),
            ],
        ),
        (
            include_str!("../../../../spec/rules/E753/repetition-in-a-replacement-control.cha"),
            &[],
        ),
    ];
    for (source, expected) in authored {
        check_markup_spec(&tree, source, expected);
        check_markup_spec(&re2c, source, expected);
    }
    for row in ROWS {
        let source = format!(
            "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Target_Child\n\
             @ID:\teng|corpus|CHI|||||Target_Child|||\n*CHI:\t{}\n@End\n",
            row.utterance
        );
        let checked = AdmittedReview::parse(&tree, &source, RuleSelection::new());
        let findings: Vec<_> = checked
            .findings()
            .map(|(finding, _)| finding)
            .filter(|finding| FAMILY.contains(&finding.code))
            .collect();
        assert_eq!(findings.len(), row.findings.len(), "{}", row.what);
        for (finding, expected) in findings.into_iter().zip(row.findings) {
            assert_eq!(finding.code, expected.code, "{}", row.what);
            assert!(finding.message.contains(expected.message), "{}", row.what);
        }
    }
}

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

//! Word-level validation over words the PARSER built, not words a test did.
//!
//! # What this replaces, and why it had to move crates
//!
//! `talkbank-model`'s `validation/word/tests.rs` asserted these same rules
//! against hand-built `Word` values: a raw text `"+word"` beside a content list
//! `[CompoundMarker, Text("word")]`, with nothing forcing the two to agree.
//! That is the input stated twice, and the coverage it produces is
//! fabrication-backed: the validator runs, the regions count as covered, and
//! no CHAT text was ever read.
//!
//! Why it moved crates, stated accurately: not because a test in
//! `talkbank-model` cannot parse. Cargo permits a dev-dependency cycle, an
//! integration test under `talkbank-model/tests/` links against the non-test
//! lib, and this workspace uses that pattern on purpose (`talkbank-derive`
//! dev-depends on `talkbank-model`). What cannot parse is a `#[cfg(test)]
//! mod` inside `src/`, where these tests were: the lib-test target is a second
//! instantiation of the crate, so the parser's `Word` and the test's are
//! different types. This crate is the cheaper home, since it exists for
//! parse-backed tests and already depends on every parser. Measured while
//! moving: `Word` has no checked constructor at all, so there was no in-crate
//! improvement to take first.
//!
//! # What the move found that the originals could not
//!
//! `Word::simple("un+do")` produces content `[Text("un+do")]` with NO
//! `CompoundMarker`, so the deleted `test_valid_compound` never reached the
//! check it was named for and passed vacuously. The two rows that replace it
//! go through `parse_word`, which builds the marker. That is a coverage gain
//! nobody had flagged.
//!
//! # One table, and it is the point
//!
//! Each row is a word AS WRITTEN and what validation must say about it. The
//! structure is whatever `parse_word` builds, which is the structure real CHAT
//! produces, so a row cannot describe a `Word` the parser would never make.
//! The old file's thirty-odd functions each restated the harness around one
//! assertion; the rules they pin are unchanged.

use talkbank_model::model::{LanguageCode, TranscriptName, Word};
use talkbank_model::validation::{Validate, ValidationContext};
use talkbank_model::{ChatParser, CompletedDiagnostics, ErrorCollector, ParseOutcome};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_re2c::Re2cParser;
use talkbank_parser_tests::test_error::TestError;

/// What a row asserts about one code.
///
/// Not a `bool`. Half of these rows are the LEGAL control for the row above
/// them, and a control is a different claim from a violation rather than its
/// negation: "this shape is fine" survives a change to which code fires, and
/// `!reports(E244)` does not.
#[derive(Clone, Copy, Debug)]
enum Expect {
    /// Only parsed words can reach the ordinary rule expectation.
    Parsed(ParsedExpectation),
    /// This shape does not parse as a word at all, so the rule cannot be
    /// reached through it.
    ///
    /// A row rather than a deletion, because it is the finding. The hand-built
    /// version asserted the rule on a structure it built itself, so it could
    /// not notice that no parse produces that structure; recording the
    /// negative keeps the fact measured instead of remembered, and turns red
    /// if a grammar change ever makes the shape parse.
    DoesNotParse,
}

#[derive(Clone, Copy, Debug)]
enum ParsedExpectation {
    /// The word breaks this rule and its code must be reported.
    Violates,
    /// This shape must clear this code; other diagnostics may still apply.
    Legal,
}

/// One word, the rule it is about, and what that rule must say.
struct Row {
    /// The word exactly as a transcriber would write it.
    word: &'static str,
    /// The code this row is about.
    code: &'static str,
    expect: Expect,
    /// The language context, when the rule depends on one.
    ///
    /// `None` is not "no opinion": E220 is deliberately off when no language
    /// is declared, so the absent case is a row of its own below.
    language: Option<&'static str>,
}

const fn row(word: &'static str, code: &'static str, expect: Expect) -> Row {
    Row {
        word,
        code,
        expect,
        language: None,
    }
}

const fn in_language(
    word: &'static str,
    code: &'static str,
    expect: Expect,
    language: &'static str,
) -> Row {
    Row {
        word,
        code,
        expect,
        language: Some(language),
    }
}

/// Every rule the old file pinned, with its own legal control beside it.
const ROWS: &[Row] = &[
    // Compound boundaries: a `+` needs a segment on each side.
    //
    // Literal leading plus is rejected before word validation. E232's
    // authored stress-only first part reaches the model rule through both
    // backends; the message contract below uses that admitted shape.
    row("+word", "E232", Expect::DoesNotParse),
    row("word+", "E233", Expect::Parsed(ParsedExpectation::Violates)),
    row(
        "un++do",
        "E233",
        Expect::Parsed(ParsedExpectation::Violates),
    ),
    row("un+do", "E232", Expect::Parsed(ParsedExpectation::Legal)),
    row("un+do", "E233", Expect::Parsed(ParsedExpectation::Legal)),
    // Stress markers.
    row(
        "\u{2c8}\u{2cc}test",
        "E244",
        Expect::Parsed(ParsedExpectation::Violates),
    ),
    row(
        "\u{2c8}syl\u{2cc}lable",
        "E244",
        Expect::Parsed(ParsedExpectation::Legal),
    ),
    row(
        "test\u{2c8}",
        "E245",
        Expect::Parsed(ParsedExpectation::Violates),
    ),
    row(
        "\u{2c8}test",
        "E245",
        Expect::Parsed(ParsedExpectation::Legal),
    ),
    row(
        "\u{2c8}test\u{2c8}word",
        "E247",
        Expect::Parsed(ParsedExpectation::Violates),
    ),
    row(
        "\u{2c8}test",
        "E247",
        Expect::Parsed(ParsedExpectation::Legal),
    ),
    row(
        "\u{2cc}test",
        "E250",
        Expect::Parsed(ParsedExpectation::Violates),
    ),
    row(
        "\u{2c8}test\u{2cc}word",
        "E250",
        Expect::Parsed(ParsedExpectation::Legal),
    ),
    // Lengthening needs something to lengthen.
    //
    // The predecessor asserted E246 for `:test`, and that is not what CHAT
    // says today: a leading `:` is a separator glued to what follows, which is
    // E765, and `spec/rules/E246` records `:hello` as subsumed by E765 in
    // its first example. The spec agreed with the deleted test until
    // 2026-09-05, when 0.19.0 made that ruling; the test kept asserting the
    // old reading because it built a `Word` carrying a leading `Lengthening`,
    // which no parse produces, so nothing could contradict it. Example 2 of
    // that spec is the real shape.
    row(":test", "E246", Expect::DoesNotParse),
    row("(he):", "E246", Expect::Parsed(ParsedExpectation::Violates)),
    row("hel:o", "E246", Expect::Parsed(ParsedExpectation::Legal)),
    row("ba:nana", "E246", Expect::Parsed(ParsedExpectation::Legal)),
    // A word-internal pause needs material on both sides.
    row("^test", "E252", Expect::Parsed(ParsedExpectation::Violates)),
    row("test^", "E252", Expect::Parsed(ParsedExpectation::Violates)),
    row(
        "rhi^noceros",
        "E252",
        Expect::Parsed(ParsedExpectation::Legal),
    ),
    // Digits are a policy per language, so each arm is its own row: the rule
    // is OFF with no declared language, which is a decision rather than an
    // oversight and reads as one only if it is asserted.
    in_language(
        "hello123",
        "E220",
        Expect::Parsed(ParsedExpectation::Violates),
        "eng",
    ),
    row("hello123", "E220", Expect::Parsed(ParsedExpectation::Legal)),
    // Every language configured to allow numerals, one row each. The
    // predecessor looped a `vec!` of these inside one test, which reports the
    // first failure and stops; as rows, a language that starts reporting E220
    // is named alongside every other that still does not.
    in_language(
        "word123",
        "E220",
        Expect::Parsed(ParsedExpectation::Legal),
        "zho",
    ),
    in_language(
        "word123",
        "E220",
        Expect::Parsed(ParsedExpectation::Legal),
        "cym",
    ),
    in_language(
        "word123",
        "E220",
        Expect::Parsed(ParsedExpectation::Legal),
        "vie",
    ),
    in_language(
        "word123",
        "E220",
        Expect::Parsed(ParsedExpectation::Legal),
        "tha",
    ),
    in_language(
        "word123",
        "E220",
        Expect::Parsed(ParsedExpectation::Legal),
        "nan",
    ),
    in_language(
        "word123",
        "E220",
        Expect::Parsed(ParsedExpectation::Legal),
        "yue",
    ),
    in_language(
        "word123",
        "E220",
        Expect::Parsed(ParsedExpectation::Legal),
        "min",
    ),
    in_language(
        "word123",
        "E220",
        Expect::Parsed(ParsedExpectation::Legal),
        "hak",
    ),
];

/// Words that must validate with NO diagnostic of any code.
///
/// Stronger than a `Legal` row, which clears one code. These were `insta`
/// snapshots reading `[No errors]` in `talkbank-model`'s
/// `validation/word/snapshot_tests.rs`, each over a `WordContent` list the
/// test had written by hand; one of them put a stress marker in a content
/// list for the text `WOrd`, which contains none. Here each is the word as a
/// transcriber writes it.
const CLEAN: &[&str] = &[
    // A well-formed compound.
    "ice+cream",
    // A lengthening colon inside a word.
    "wo:rd",
    // Primary then secondary stress, each before a syllable.
    "\u{2c8}syl\u{2cc}lable",
    // A syllable pause inside a word.
    "wo^rd",
    // Nested CA delimiters, balanced: softer around faster.
    "\u{b0}\u{2206}fast\u{2206}\u{b0}",
];

/// Validate one parsed word, in the row's language context.
fn diagnostics(word: &Word, language: Option<&LanguageCode>) -> CompletedDiagnostics {
    let declared: Vec<LanguageCode> = language.into_iter().cloned().collect();
    let context = ValidationContext::builder()
        .with_languages(talkbank_model::DeclaredLanguages::new(declared))
        .build();
    let errors = ErrorCollector::new();
    word.validate(&context, &errors);
    CompletedDiagnostics::admit(errors.into_vec()).expect("word validation completed")
}

/// Every row's rule holds for the word the parser actually builds.
///
/// SURVIVES a type change, and says which category: this is behaviour at the
/// PARSER-to-VALIDATOR seam over real CHAT text. No signature relates the
/// bytes `"+word"` to the content list a parse produces for them, and that
/// relation is exactly what the hand-built version could not check.
///
/// Reported in one batch rather than one `#[test]` per row: a failure here is
/// most often a change to what the parser builds, which moves several rows at
/// once, and thirty separate red tests say that worse than one list does.
/// Guards: Authored word spellings retain rule codes and located ranges
/// Kind: contract
/// Not a type: Raw text enters the native parser before a structured Word can be inspected.
///   CompletedDiagnostics rejects internal producer faults before ordinary rule assertions; parsed
///   expectations exclude the rejected phase. The grammar must lower each literal compound,
///   shortening, suffix and language spelling into the structure that triggers its authored code.
/// State: none
/// Concurrency: none
#[test]
fn every_word_rule_holds_for_a_parsed_word() -> Result<(), TestError> {
    let parser = TreeSitterParser::new().map_err(|err| TestError::ParserInit(err.to_string()))?;
    let mut wrong = Vec::new();

    for row in ROWS {
        let language = match row.language {
            Some(code) => Some(
                LanguageCode::new(code)
                    .map_err(|err| TestError::Failure(format!("{code}: {err:?}")))?,
            ),
            None => None,
        };

        let parsed = talkbank_parser_tests::test_error::fragment_result(|errors| {
            parser.parse_word(row.word, 0, errors)
        });
        let (word, expectation) = match (&parsed, row.expect) {
            (Err(_), Expect::DoesNotParse) => continue,
            (Ok(_), Expect::DoesNotParse) => {
                wrong.push(format!(
                    "{:?}: parses as a word now, and this row says it cannot. That \
                     is a grammar change reaching {}: give the row a real \
                     expectation.",
                    row.word, row.code
                ));
                continue;
            }
            (Err(errors), Expect::Parsed(_)) => {
                let codes: Vec<&str> = errors.errors.iter().map(|e| e.code.as_str()).collect();
                wrong.push(format!(
                    "{:?}: does not parse as a word at all ({codes:?}), so the rule \
                     about {} cannot be reached this way",
                    row.word, row.code
                ));
                continue;
            }
            (Ok(word), Expect::Parsed(expectation)) => (word, expectation),
        };

        let completed = diagnostics(word, language.as_ref());
        let reported = completed.diagnostics();
        let fired = reported.iter().any(|e| e.code.as_str() == row.code);
        let got: Vec<&str> = reported.iter().map(|e| e.code.as_str()).collect();

        // A diagnostic about a word points INSIDE that word. The predecessor
        // asserted this for two rows against hardcoded bounds (`[10, 15]`,
        // `[20, 28]`) it had also written; here the bounds are the parsed
        // word's own span, and every violating row gets the check.
        for error in reported.iter().filter(|e| e.code.as_str() == row.code) {
            let span = error.location.span().expect("located diagnostic");
            if span.start() < word.location.span().expect("located").start()
                || span.end() > word.location.span().expect("located").end()
            {
                wrong.push(format!(
                    "{:?}: {}'s span {:?} lies outside the word's span {:?}",
                    row.word, row.code, span, word.location
                ));
            }
        }

        match (expectation, fired) {
            (ParsedExpectation::Violates, false) => wrong.push(format!(
                "{:?}: expected {} and got {got:?}",
                row.word, row.code
            )),
            (ParsedExpectation::Legal, true) => wrong.push(format!(
                "{:?}: is a legal instance of {}'s shape and reported it anyway ({got:?})",
                row.word, row.code
            )),
            (ParsedExpectation::Violates, true) | (ParsedExpectation::Legal, false) => {}
        }
    }

    assert!(
        wrong.is_empty(),
        "{} of {} word rules did not hold over a PARSED word:\n  {}",
        wrong.len(),
        ROWS.len(),
        wrong.join("\n  ")
    );
    Ok(())
}

/// E241's MESSAGE names the canonical spelling of the marker that was
/// mistyped, over a word the parser built.
///
/// SURVIVES a type change, and says which category: this is about rendered
/// diagnostic TEXT, which no type pins.
///
/// What it deliberately does NOT own is the vocabulary. Which spellings E241
/// rejects is settled end to end in
/// `crates/chatter/tests/integration/untranscribed_marker_spelling_tests.rs`,
/// at the CLI boundary; a per-token list here would be one more hand-written
/// copy of a vocabulary whose scattering is the reason `ww` went unrejected
/// for years. Two pairs, on different letters, one shortened and one miscased,
/// is what the message claim needs.
/// Guards: Mistyped markers report their intended canonical spelling
/// Kind: contract
/// Not a type: Raw text enters the native parser before a structured Word can be inspected.
///   CompletedDiagnostics rejects internal producer faults before ordinary rule assertions; parsed
///   expectations exclude the rejected phase. The diagnostic message must name xxx for xx and www
///   for WWW after parsing actual spellings.
/// State: none
/// Concurrency: none
#[test]
fn the_e241_message_names_the_marker_that_was_meant() -> Result<(), TestError> {
    let parser = TreeSitterParser::new().map_err(|err| TestError::ParserInit(err.to_string()))?;
    let mut wrong = Vec::new();

    for (mistyped, canonical) in [("xx", "xxx"), ("WWW", "www")] {
        let word = match talkbank_parser_tests::test_error::fragment_result(|errors| {
            parser.parse_word(mistyped, 0, errors)
        }) {
            Ok(word) => word,
            Err(errors) => {
                let codes: Vec<&str> = errors.errors.iter().map(|e| e.code.as_str()).collect();
                wrong.push(format!(
                    "{mistyped:?}: does not parse as a word ({codes:?})"
                ));
                continue;
            }
        };
        let named = diagnostics(&word, None)
            .diagnostics()
            .iter()
            .any(|e| e.code.as_str() == "E241" && e.message.contains(canonical));
        if !named {
            wrong.push(format!(
                "{mistyped:?}: expected an E241 whose message names {canonical:?}"
            ));
        }
    }

    assert!(wrong.is_empty(), "{}", wrong.join("\n  "));
    Ok(())
}

/// Every `CLEAN` word validates with no diagnostic at all.
/// Guards: Clean lexical examples remain free of ordinary findings
/// Kind: contract
/// Not a type: Raw text enters the native parser before a structured Word can be inspected.
///   CompletedDiagnostics rejects internal producer faults before ordinary rule assertions; parsed
///   expectations exclude the rejected phase. The concrete CLEAN spellings exercise parser lowering
///   and rule policy, beyond the completed-producer guarantee.
/// State: none
/// Concurrency: none
#[test]
fn every_clean_word_validates_clean() -> Result<(), TestError> {
    let parser = TreeSitterParser::new().map_err(|err| TestError::ParserInit(err.to_string()))?;
    let mut wrong = Vec::new();
    for word in CLEAN {
        match talkbank_parser_tests::test_error::fragment_result(|errors| {
            parser.parse_word(word, 0, errors)
        }) {
            Ok(parsed) => {
                let got: Vec<String> = diagnostics(&parsed, None)
                    .diagnostics()
                    .iter()
                    .map(|e| format!("{} {}", e.code.as_str(), e.message))
                    .collect();
                if !got.is_empty() {
                    wrong.push(format!("{word:?}: {got:?}"));
                }
            }
            Err(errors) => {
                let codes: Vec<&str> = errors.errors.iter().map(|e| e.code.as_str()).collect();
                wrong.push(format!("{word:?}: does not parse as a word ({codes:?})"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n  "));
    Ok(())
}

/// Model diagnostic text and grammar rejection are distinct contracts.
/// E232's authored stress-only part reaches validation; literal leading plus
/// may instead be rejected before a word exists (spec/rules/E232).
/// Guards: Compound source examples preserve rejection and exact messages
/// Kind: contract
/// Not a type: Raw text enters the native parser before a structured Word can be inspected.
///   CompletedDiagnostics rejects internal producer faults before ordinary rule assertions; parsed
///   expectations exclude the rejected phase. The eight spec transcripts must retain distinct
///   ordinary refusal, legal compound and exact E232 or E233 wording outcomes in both backends.
/// State: none
/// Concurrency: none
#[test]
fn compound_marker_messages_name_the_fault() -> Result<(), TestError> {
    enum Claim {
        Rejected,
        Clean,
        Message {
            code: &'static str,
            text: &'static str,
        },
    }

    fn check(parser: &impl ChatParser) {
        let cases = [
            (
                include_str!("../../../../spec/rules/E232/a-compound-marker-at-word-start.cha"),
                Claim::Rejected,
            ),
            (
                include_str!(
                    "../../../../spec/rules/E232/stress-before-a-nonempty-first-compound-part.cha"
                ),
                Claim::Clean,
            ),
            (
                include_str!(
                    "../../../../spec/rules/E232/deleting-the-first-lexical-part-leaves-only-stress-before-th.cha"
                ),
                Claim::Message {
                    code: "E232",
                    text: "Compound marker '+' has no preceding spoken part",
                },
            ),
            (
                include_str!(
                    "../../../../spec/rules/E233/deleting-the-final-lexical-part-leaves-stress-after-the-join.cha"
                ),
                Claim::Message {
                    code: "E233",
                    text: "Compound marker '+' cannot have an empty trailing part",
                },
            ),
            (
                include_str!(
                    "../../../../spec/rules/E233/a-compound-with-material-on-both-sides-is-legal.cha"
                ),
                Claim::Clean,
            ),
            (
                include_str!(
                    "../../../../spec/rules/E233/a-trailing-compound-marker-has-no-right-hand-part.cha"
                ),
                Claim::Rejected,
            ),
            (
                include_str!(
                    "../../../../spec/rules/E233/deleting-the-middle-lexical-part-leaves-stress-between-joins.cha"
                ),
                Claim::Message {
                    code: "E233",
                    text: "Compound markers '+' enclose an empty spoken part",
                },
            ),
            (
                include_str!(
                    "../../../../spec/rules/E233/stress-introduces-a-nonempty-final-compound-part.cha"
                ),
                Claim::Clean,
            ),
        ];
        for (source, claim) in cases {
            let errors = ErrorCollector::new();
            match parser.parse_chat_file(source, 0, &errors) {
                ParseOutcome::Parsed(mut file) => {
                    file.report(
                        talkbank_model::validation::ReportCoverage::complete(),
                        &errors,
                        TranscriptName::Anonymous,
                    );
                }
                ParseOutcome::Rejected => assert!(
                    matches!(claim, Claim::Rejected),
                    "an admitted compound example must produce a model: {source}"
                ),
            }
            let completed = CompletedDiagnostics::admit(errors.into_vec())
                .expect("compound producer completed");
            let diagnostics = completed.diagnostics();
            match claim {
                Claim::Rejected => assert!(
                    diagnostics.iter().any(|error| error.is_error()),
                    "invalid compound must report an error: {diagnostics:?}"
                ),
                Claim::Clean => assert!(
                    diagnostics.is_empty(),
                    "legal compound must remain clean: {diagnostics:?}"
                ),
                Claim::Message { code, text } => {
                    let matching: Vec<_> = diagnostics
                        .iter()
                        .filter(|error| error.code.as_str() == code)
                        .collect();
                    assert_eq!(matching.len(), 1, "{source}: {diagnostics:?}");
                    assert_eq!(matching[0].message, text);
                }
            }
        }
    }

    let parser = TreeSitterParser::new().map_err(|err| TestError::ParserInit(err.to_string()))?;
    check(&parser);
    check(&Re2cParser::new());
    Ok(())
}

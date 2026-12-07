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

//! Parser equivalence tests: `Re2cParser` vs `TreeSitterParser`.
//!
//! Parse the same input with both parsers and compare output using
//! structural equality before and after complete validation for valid files.
//! Recovered models and diagnostic
//! identity are not cross-backend contracts; see the backend compatibility mandate.

use talkbank_model::errors::ErrorCollector;
use talkbank_model::{ChatParser, ParseOutcome, SemanticEq};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_re2c::Re2cParser;

mod comparison;
mod coverage_probe;
mod language_precodes;
mod marker_chain;
mod phonological_pauses;
mod reference_fragments;
mod reference_leaf_fragments;
mod reference_typed_fragments;
mod reference_utterances;

use crate::fixture_utils::LineEnding;
use comparison::{ComparisonBatch, compare_identical, compare_parses};

fn both_parsers() -> (TreeSitterParser, Re2cParser) {
    (
        TreeSitterParser::new().expect("tree-sitter grammar loads"),
        Re2cParser::new(),
    )
}

// ═══════════════════════════════════════════════════════════════
// Reference corpus equivalence
// ═══════════════════════════════════════════════════════════════

// Test concurrency talkbank-parser-re2c-equivalence-tests-isolation: no mutable shared state; each
// backend invocation has its own observations.

// Test state talkbank-parser-re2c-equivalence-tests-state-2: reference population is immutable
// filesystem input; all parser/sink/comparison state is owned locally, including the planted sink
// failure.

/// Guards: the full reference population parses to identical models on both peer backends
///   under every newline variant, positions and written spellings included
///   before and after validation, with identical computed alignment and JSON.
/// Kind: contract
/// Not a type: The source parse owns its original findings and document extent; only successful
///   admission reaches comparison and complete validation under the fixture's name and policy.
///   Independent native grammars still have to build the same models and produce identical JSON
///   from the authored bytes.
/// State: [talkbank-parser-re2c-equivalence-tests-state-2]
/// Concurrency: [talkbank-parser-re2c-equivalence-tests-isolation]
#[test]
fn equivalence_reference_corpus() -> Result<(), String> {
    let corpus = talkbank_parser_tests::chat_corpus::ChatCorpus::reference()
        .expect("complete reference corpus");

    let (ts, re2c) = both_parsers();

    let mut batch = ComparisonBatch::default();

    for fixture in corpus.fixtures() {
        for ending in LineEnding::ALL {
            let variant = ending.apply(fixture.source());
            let content = variant.as_ref();
            let filename = fixture
                .path()
                .file_name()
                .expect("fixture filename")
                .to_string_lossy()
                .to_string();
            let filename = format!("{filename} ({ending:?})");

            batch.record(
                filename,
                compare_identical(
                    &ts,
                    &re2c,
                    content,
                    fixture.rules(),
                    fixture.transcript_name(),
                ),
            );
        }
    }

    batch.finish()
}

/// Guards: every authored specification example that is valid CHAT (a claim
///   of `nothing`, or of warnings only) parses to the identical model on both
///   backends under every line ending: semantic agreement, then structural
///   equality including source positions and written spellings. Restricting
///   it to `nothing` claims left warning-only examples uncompared.
///   The same models must validate and retain identical alignments and JSON.
/// Kind: contract
/// Not a type: Two independent grammars build the one shared model; whether
///   they read the same bytes into the same value is decided by running both
///   on the authored bytes. The population is the specification's one owner,
///   so a new legal example joins without being listed. Complete validation
///   consumes each source-bound parsed owner under the example's name and rule profile;
///   both resulting models and JSON still need to agree.
/// State: committed specification examples, admitted once; parsers and
///   collectors are local to the test
/// Concurrency: [talkbank-parser-re2c-equivalence-tests-isolation]
#[test]
fn equivalence_legal_specification_examples() -> Result<(), String> {
    let examples = talkbank_parser_tests::example_claims::every_committed_example()
        .map_err(|error| error.to_string())?;
    let corpus = talkbank_parser_tests::chat_corpus::ChatCorpus::specification()
        .map_err(|error| error.to_string())?;
    let (ts, re2c) = both_parsers();
    let mut batch = ComparisonBatch::default();
    for example in examples
        .iter()
        .filter(|example| !example.example().claim().invalidates())
    {
        let fixture = corpus
            .fixture(example.example().path())
            .map_err(|error| error.to_string())?;
        for ending in LineEnding::ALL {
            let variant = ending.apply(fixture.source());
            let content = variant.as_ref();
            batch.record(
                format!("{} ({ending:?})", example.name().display()),
                compare_identical(
                    &ts,
                    &re2c,
                    content,
                    fixture.rules(),
                    fixture.transcript_name(),
                ),
            );
        }
    }
    batch.finish()
}

/// Guards: an internal failure in either backend refuses comparison
/// Kind: boundary
/// Not a type: `ComparisonBatch` accepts only completed peer comparison; parser findings cross
///   `CompletedDiagnostics` admission so an internal failure cannot certify parity. A native sink
///   can report tool failure independently of model construction.
/// State: [talkbank-parser-re2c-equivalence-tests-state-2]
/// Concurrency: [talkbank-parser-re2c-equivalence-tests-isolation]
#[test]
fn internal_failure_refuses_reference_model() {
    use talkbank_model::{ErrorCode, ErrorSink, ParseError};

    let corpus = talkbank_parser_tests::chat_corpus::ChatCorpus::reference()
        .expect("complete reference corpus");
    let fixture = corpus
        .fixtures()
        .first()
        .expect("nonempty reference corpus");
    let (ts, re2c) = both_parsers();
    for failed_backend in ["tree-sitter", "re2c"] {
        let plant_failure = |errors: &ErrorCollector| {
            errors.report(ParseError::at_location(
                ErrorCode::InternalError,
                talkbank_model::Location::Unlocated,
                "planted internal failure",
            ));
        };
        let comparison = compare_parses(
            |errors| {
                let outcome = ChatParser::parse_chat_file(&ts, fixture.source(), 0, errors);
                if failed_backend == "tree-sitter" {
                    plant_failure(errors);
                }
                outcome
            },
            |errors| {
                let outcome = re2c.parse_chat_file(fixture.source(), 0, errors);
                if failed_backend == "re2c" {
                    plant_failure(errors);
                }
                outcome
            },
        );
        let refusal = comparison.expect_err("internal failure must refuse reference comparison");
        assert!(refusal.contains(failed_backend), "{refusal}");
        assert!(refusal.contains("planted internal failure"), "{refusal}");
    }
}

// ═══════════════════════════════════════════════════════════════
// Per-tier equivalence
// ═══════════════════════════════════════════════════════════════

// Test state talkbank-parser-re2c-equivalence-tests-state: checked-in extracted fixture text and
// reviewed snapshot files are the actual lexical/model oracle. One complete population read per
// contract is required; all lexer/parser state is local and no external corpus is discovered.

/// Guards: Both parser entry points preserve the same authored MOR semantics.
/// Kind: contract
/// Not a type: `FixtureEntries` retains terminated source and `ComparisonBatch` consumes both backends
///   complete result/diagnostic verdicts. The committed MOR source population independently
///   exercises both native implementations and diagnostic admission.
/// State: [talkbank-parser-re2c-equivalence-tests-state]
/// Concurrency: none
#[test]
fn equivalence_mor_tier() -> Result<(), String> {
    let (ts, re2c) = both_parsers();

    let entries = crate::fixture_utils::load_fixture("tier_mor");
    // No empty guard: `load_fixture` refuses a fixture that yields no
    // entries, so this loop cannot run zero times and report a pass.

    let mut batch = ComparisonBatch::default();
    for entry in &entries {
        let body = entry
            .strip_prefix("%mor:\t")
            .expect("fixture retains its declared prefix");
        let input = body;

        batch.record(
            format!("MOR {body:?}"),
            compare_parses(
                |errors| ChatParser::parse_mor_tier(&ts, input, 0, errors),
                |errors| ChatParser::parse_mor_tier(&re2c, input, 0, errors),
            ),
        );
    }
    batch.finish()
}

/// Guards: Both parser entry points preserve the same authored GRA semantics.
/// Kind: contract
/// Not a type: `FixtureEntries` retains terminated source and `ComparisonBatch` consumes both backends
///   complete result/diagnostic verdicts. The committed dependency source population independently
///   exercises both native implementations and diagnostic admission.
/// State: [talkbank-parser-re2c-equivalence-tests-state]
/// Concurrency: none
#[test]
fn equivalence_gra_tier() -> Result<(), String> {
    let (ts, re2c) = both_parsers();

    let entries = crate::fixture_utils::load_fixture("tier_gra");
    // No empty guard: `load_fixture` refuses a fixture that yields no
    // entries, so this loop cannot run zero times and report a pass.

    let mut batch = ComparisonBatch::default();
    for entry in &entries {
        let body = entry
            .strip_prefix("%gra:\t")
            .expect("fixture retains its declared prefix");
        let input = body;

        batch.record(
            format!("GRA {body:?}"),
            compare_parses(
                |errors| ChatParser::parse_gra_tier(&ts, input, 0, errors),
                |errors| ChatParser::parse_gra_tier(&re2c, input, 0, errors),
            ),
        );
    }
    batch.finish()
}

/// Guards: representative lexical fragments agree across peer backends
/// Kind: contract
/// Not a type: `ComparisonBatch` accepts only completed peer comparison; parser findings cross
///   `CompletedDiagnostics` admission so internal warnings cannot certify parity. Actual compound
///   suffix filler lengthening and shortening bytes must lower to equivalent models.
/// State: [talkbank-parser-re2c-equivalence-tests-state-2]
/// Concurrency: [talkbank-parser-re2c-equivalence-tests-isolation]
#[test]
fn equivalence_word() -> Result<(), String> {
    let (ts, re2c) = both_parsers();

    let words = ["hello", "ice+cream", "mama@f", "no::", "&-um", "(be)cause"];
    let mut batch = ComparisonBatch::default();
    for w in &words {
        batch.record(
            format!("word {w:?}"),
            compare_parses(
                |errors| ChatParser::parse_word(&ts, w, 0, errors),
                |errors| ChatParser::parse_word(&re2c, w, 0, errors),
            ),
        );
    }
    batch.finish()
}

// ═══════════════════════════════════════════════════════════════
// Offset parameter wiring tests
// ═══════════════════════════════════════════════════════════════
//
// These tests verify that non-zero offsets don't cause panics or errors,
// with semantic comparison for the file case. They do not check source-span
// identity; the source-provenance and fragment-rebasing suites own that contract.

/// Verify that `parse_chat_file` at non-zero offset produces identical
/// semantic content. Source locations are outside this smoke check's scope.
/// Guards: document origin changes preserve native model meaning
/// Kind: boundary
/// Not a type: `ComparisonBatch` accepts only completed peer comparison; parser findings cross
///   `CompletedDiagnostics` admission so internal warnings cannot certify parity. Producer coordinate
///   plumbing operates on runtime caller origins and must not change payload.
/// State: [talkbank-parser-re2c-equivalence-tests-state-2]
/// Concurrency: [talkbank-parser-re2c-equivalence-tests-isolation]
#[test]
fn offset_wiring_chat_file_no_panic() {
    let re2c = Re2cParser::new();
    let re2c_errors = ErrorCollector::new();
    let input = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Target_Child\n@ID:\teng|corpus|CHI||||Target_Child|||\n*CHI:\thello world .\n@End\n";

    // Parsing at offset 0 and offset 200 should both succeed
    let zero = re2c.parse_chat_file(input, 0, &re2c_errors);
    let shifted = re2c.parse_chat_file(input, 200, &re2c_errors);

    assert!(matches!(zero, ParseOutcome::Parsed(_)));
    assert!(matches!(shifted, ParseOutcome::Parsed(_)));

    // Both should produce semantically equivalent output
    let (ParseOutcome::Parsed(zero_file), ParseOutcome::Parsed(shifted_file)) = (zero, shifted)
    else {
        unreachable!();
    };
    assert!(zero_file.semantic_eq(&shifted_file));
}

/// Verify that `parse_word` at non-zero offset succeeds.
/// Guards: word fragment accepts both zero and shifted origins
/// Kind: boundary
/// Not a type: `ComparisonBatch` accepts only completed peer comparison; parser findings cross
///   `CompletedDiagnostics` admission so internal warnings cannot certify parity. Native offset
///   wiring must consume an admitted nonzero caller coordinate.
/// State: [talkbank-parser-re2c-equivalence-tests-state-2]
/// Concurrency: [talkbank-parser-re2c-equivalence-tests-isolation]
#[test]
fn offset_wiring_word_no_panic() {
    let re2c = Re2cParser::new();
    let re2c_errors = ErrorCollector::new();

    let zero = re2c.parse_word("hello", 0, &re2c_errors);
    let shifted = re2c.parse_word("hello", 100, &re2c_errors);

    assert!(matches!(zero, ParseOutcome::Parsed(_)));
    assert!(matches!(shifted, ParseOutcome::Parsed(_)));
}

/// Verify that `parse_main_tier` at non-zero offset succeeds.
/// Guards: main-tier fragment accepts zero and shifted origins
/// Kind: boundary
/// Not a type: `ComparisonBatch` accepts only completed peer comparison; parser findings cross
///   `CompletedDiagnostics` admission so internal warnings cannot certify parity. Actual fragment
///   coordinate plumbing lies beyond compile-time type separation.
/// State: [talkbank-parser-re2c-equivalence-tests-state-2]
/// Concurrency: [talkbank-parser-re2c-equivalence-tests-isolation]
#[test]
fn offset_wiring_main_tier_no_panic() {
    let re2c = Re2cParser::new();
    let re2c_errors = ErrorCollector::new();

    let zero = re2c.parse_main_tier("*CHI:\thello .\n", 0, &re2c_errors);
    let shifted = re2c.parse_main_tier("*CHI:\thello .\n", 500, &re2c_errors);

    assert!(matches!(zero, ParseOutcome::Parsed(_)));
    assert!(matches!(shifted, ParseOutcome::Parsed(_)));
}

/// Verify that `parse_mor_tier` at non-zero offset succeeds.
/// Guards: MOR fragment accepts zero and shifted origins
/// Kind: boundary
/// Not a type: `ComparisonBatch` accepts only completed peer comparison; parser findings cross
///   `CompletedDiagnostics` admission so internal warnings cannot certify parity. The public native
///   MOR adapter must accept the shifted coordinate witness.
/// State: [talkbank-parser-re2c-equivalence-tests-state-2]
/// Concurrency: [talkbank-parser-re2c-equivalence-tests-isolation]
#[test]
fn offset_wiring_mor_tier_no_panic() {
    let re2c = Re2cParser::new();
    let re2c_errors = ErrorCollector::new();

    let zero = re2c.parse_mor_tier("pro|I v|want .\n", 0, &re2c_errors);
    let shifted = re2c.parse_mor_tier("pro|I v|want .\n", 300, &re2c_errors);

    assert!(matches!(zero, ParseOutcome::Parsed(_)));
    assert!(matches!(shifted, ParseOutcome::Parsed(_)));
}

// ═══════════════════════════════════════════════════════════════
// Error reporting tests
// ═══════════════════════════════════════════════════════════════

/// Verify that `parse_chat_file` reports errors for malformed input
/// via the `ErrorSink` (not silently swallowed).
/// Guards: garbage source produces explicit recovery diagnostics
/// Kind: boundary
/// Not a type: `ComparisonBatch` accepts only completed peer comparison; parser findings cross
///   `CompletedDiagnostics` admission so internal warnings cannot certify parity. Actual raw
///   unsupported line bytes must not be silently discarded.
/// State: [talkbank-parser-re2c-equivalence-tests-state-2]
/// Concurrency: [talkbank-parser-re2c-equivalence-tests-isolation]
#[test]
fn error_reporting_unhandled_tokens() {
    let re2c = Re2cParser::new();
    let errors = ErrorCollector::new();

    // Input with an unrecognizable line (not @, *, or %)
    let input = "@UTF8\n@Begin\nGARBAGE LINE\n@End\n";
    let result = re2c.parse_chat_file(input, 0, &errors);
    assert!(matches!(result, ParseOutcome::Parsed(_)));

    let error_vec = errors.to_vec();
    assert!(
        !error_vec.is_empty(),
        "malformed input should produce at least one diagnostic, got none"
    );
}

/// Valid marker scope is specified independently of backend recovery shape.
/// Invalid chains are owned by E377/E378 and the same-verdict error comparison.
/// Guards: marker-chain source scopes agree across both backends
/// Kind: contract
/// Not a type: `ComparisonBatch` accepts only completed peer comparison; parser findings cross
///   `CompletedDiagnostics` admission so internal warnings cannot certify parity. Canonical nested
///   marker bytes must preserve actual scoped meaning.
/// State: [talkbank-parser-re2c-equivalence-tests-state-2]
/// Concurrency: [talkbank-parser-re2c-equivalence-tests-isolation]
#[test]
fn equivalence_marker_chain() -> Result<(), String> {
    marker_chain::valid_reference_scopes()
}

/// Guards: one-member SIN group remains one item and an unclosed group refuses with evidence
/// Kind: boundary
/// Not a type: `ComparisonBatch` accepts only completed peer comparison; parser findings cross
///   `CompletedDiagnostics` admission so internal warnings cannot certify parity. Raw bracket
///   completeness and group projection remain grammar behavior.
/// State: [talkbank-parser-re2c-equivalence-tests-state-2]
/// Concurrency: [talkbank-parser-re2c-equivalence-tests-isolation]
#[test]
fn sin_fragment_preserves_single_token_groups_and_rejects_unclosed_groups() {
    use talkbank_model::model::SinItem;
    let parser = Re2cParser::new();
    let errors = ErrorCollector::new();
    let ParseOutcome::Parsed(tier) = parser.parse_sin_tier("〔g:toy:hold〕", 0, &errors) else {
        panic!("complete gesture group must parse");
    };
    assert_eq!(tier.items.len(), 1, "the group must not disappear");
    assert!(matches!(&tier.items[0], SinItem::SinGroup(group) if group.len() == 1));
    assert!(
        parser
            .parse_sin_tier("〔g:toy:hold", 0, &errors)
            .is_rejected()
    );
    assert!(
        !errors.into_vec().is_empty(),
        "rejection must retain a diagnostic"
    );
}

/// Both backends place every container, wrapper and word identically.
/// Guards: peer parser containers retain matching source geometry
/// Kind: contract
/// Not a type: `ComparisonBatch` accepts only completed peer comparison; parser findings cross
///   `CompletedDiagnostics` admission so internal warnings cannot certify parity. Runtime
///   nested-group ranges must agree independently of semantic equality.
/// State: [talkbank-parser-re2c-equivalence-tests-state-2]
/// Concurrency: [talkbank-parser-re2c-equivalence-tests-isolation]
#[test]
fn equivalence_container_locations() {
    marker_chain::container_locations_agree();
}

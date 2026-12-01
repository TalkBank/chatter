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

//! Foolproof ERROR-node swallow oracle.
//!
//! tree-sitter represents every unparseable region as an `ERROR` node and every
//! tree-sitter-inserted required element as a `MISSING` node. These are exactly
//! the `NodeSlot::Error` / `NodeSlot::Missing` cases the generated typed
//! traversal (`generated_views.rs`) models. The production parser must never
//! silently drop one: a "swallow" is when an invalid file is accepted as valid
//! because the only evidence of invalidity (the recovery node) was never
//! reported. The `@Participants` trailing comma (CLAN CHECK 100, chatter E550)
//! was exactly this, and `@Languages` had the identical bug.
//!
//! The invariant: across the whole error corpus, any fixture that tree-sitter
//! parses with one or more recovery nodes, and that we intend to reject, must
//! surface at least one chatter diagnostic (a parse- OR validation-stage error
//! or warning). A recovery node may never sit silently inside a file chatter
//! accepts with no diagnostic at all.
//!
//! We assert "surfaces a diagnostic", not per-node parse spans: corpus-wide a
//! recovery node is routinely reported by an ADJACENT diagnostic (e.g. the
//! `@Media` space-before-comma whose ERROR sits one byte from the reported
//! token) or caught at the validation stage with a precise code. Demanding exact
//! per-node parse spans flags those benign cases as failures. The exact code for
//! a given CLAN-CHECK fixture is pinned separately by `chatter_matches_check` in
//! the behavioral parity suite; this oracle's job is solely to make a silently
//! swallowed recovery node loud. Diagnostic implementation status does not
//! exempt a fixture: legal and subsumed examples also need recovery reporting.
//! Each specification example runs under the rule profile its directory's
//! code declares, never as permission to skip it.

use talkbank_model::ChatParser;
use talkbank_model::model::TranscriptName;

use talkbank_model::ErrorCollector;
use talkbank_model::ParseOutcome;
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::chat_corpus::ChatCorpus;
use talkbank_parser_tests::test_error::TestError;

/// Raw tree-sitter parse: the grammar's own view of error recovery, independent
/// of how the production parser walks it.
fn tree_sitter_parse(source: &str) -> Result<tree_sitter::Tree, TestError> {
    let mut parser = tree_sitter::Parser::new();
    let lang: tree_sitter::Language = tree_sitter_talkbank::LANGUAGE.into();
    parser
        .set_language(&lang)
        .map_err(|err| TestError::ParserInit(err.to_string()))?;
    parser
        .parse(source, None)
        .ok_or_else(|| TestError::Failure("tree-sitter returned no tree".to_owned()))
}

/// How many `ERROR`/`MISSING` recovery nodes the grammar produced. The error
/// subtree is one diagnostic unit, so we do not descend past a recovery node.
fn recovery_node_count(tree: &tree_sitter::Tree) -> usize {
    let mut count = 0usize;
    let mut stack = vec![tree.root_node()];
    while let Some(node) = stack.pop() {
        if node.is_error() || node.is_missing() {
            count += 1;
            continue;
        }
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            stack.push(child);
        }
    }
    count
}

/// Every input, admitted once each: the specification's examples (each
/// fixture carrying its page's rules and its transcript name), then the
/// CHECK-parity fixtures and the hand-maintained parse-error corpus (at the
/// repo root), which declare no rules and are named by their file stems.
fn oracle_corpora() -> Result<Vec<ChatCorpus>, TestError> {
    let repo_root = talkbank_repo::root()
        .expect("runtime chatter checkout")
        .as_path();
    Ok(vec![
        ChatCorpus::specification()?,
        ChatCorpus::read(
            &repo_root.join("crates/talkbank-parser-tests/tests/check_parity/fixtures"),
        )?,
        ChatCorpus::read(&repo_root.join("tests/error_corpus/parse_errors"))?,
    ])
}

/// Whether chatter surfaces ANY diagnostic (error OR warning) for `source`,
/// considering both the parse stage and the validation stage. "Surfaced" is the
/// not-swallowed signal: a recovery node may be reported as a parse error, or as
/// a validation error/warning with a precise code (e.g. E603/E605 surface as
/// warnings). A swallow is the absence of any diagnostic at all.
fn chatter_surfaces_diagnostic(
    parser: &TreeSitterParser,
    source: &str,
    name: TranscriptName<'_>,
    rules: talkbank_model::RuleSelection,
) -> Result<bool, TestError> {
    let parse_errors = ErrorCollector::new();
    let outcome = ChatParser::parse_chat_file(parser, source, 0, &parse_errors);
    let completed = talkbank_model::CompletedDiagnostics::admit(parse_errors.into_vec())
        .map_err(|failure| TestError::Failure(format!("parser intrinsic failure: {failure:?}")))?;
    if !completed.diagnostics().is_empty() {
        return Ok(true);
    }
    match outcome {
        ParseOutcome::Parsed(chat_file) => {
            let review = chat_file
                .review_with_policy(rules, name)
                .map_err(|failure| {
                    TestError::Failure(format!("model review failed internally: {failure:?}"))
                })?;
            Ok(!review.diagnostics().is_empty())
        }
        ParseOutcome::Rejected => Ok(false),
    }
}

/// Across the whole error corpus, any recovery-bearing fixture we intend to
/// reject must surface a chatter diagnostic. Guards the swallow class of bug.
/// Guards: Every recovery-bearing committed error fixture surfaces an actual completed diagnostic
/// Kind: contract
/// Not a type: CompletedDiagnostics rejects intrinsic faults before the oracle can count a
///   diagnostic. Consuming ModelReview retains the actual model findings and declared rule
///   selection. A parser refusal without findings remains silent in this oracle. The independent
///   native Tree-sitter recovery-node observation must be compared with real parser or model
///   findings under each example's declared rule profile. Generated typed traversal cannot prove
///   the external C parser will report those damaged bytes, and a `nothing` claim in the example
///   harness is satisfied by a swallow, so the harness does not cover this.
/// State: The committed specification examples and error directories are read-only. Independent
///   native trees and parser models are invocation-local. No writes process network or clock is
///   involved.
/// Concurrency: Fixtures are immutable and native parsers and findings are private to this test.
#[test]
fn no_recovery_node_in_accepted_file() -> Result<(), TestError> {
    let parser = TreeSitterParser::new().map_err(|err| TestError::ParserInit(err.to_string()))?;
    let corpora = oracle_corpora()?;

    let mut swallowed = Vec::new();
    let mut checked = 0usize;

    for fixture in corpora.iter().flat_map(ChatCorpus::fixtures) {
        let source = fixture.source();
        let recovery_nodes = recovery_node_count(&tree_sitter_parse(source)?);
        if recovery_nodes == 0 {
            continue;
        }
        checked += 1;
        if !chatter_surfaces_diagnostic(
            &parser,
            source,
            fixture.transcript_name(),
            fixture.rules(),
        )? {
            swallowed.push(format!(
                "{}: {recovery_nodes} tree-sitter recovery node(s) but chatter surfaced NO \
                 diagnostic (swallowed, file silently accepted)",
                fixture.path().display()
            ));
        }
    }

    if !swallowed.is_empty() {
        return Err(TestError::Failure(format!(
            "{} error-corpus fixture(s) contain tree-sitter recovery nodes yet chatter surfaced \
             no diagnostic (a swallowed recovery node):\n  {}",
            swallowed.len(),
            swallowed.join("\n  ")
        )));
    }

    if checked == 0 {
        return Err(TestError::Failure(
            "no error-corpus fixture produced any tree-sitter recovery node; the swallow oracle \
             is vacuous"
                .to_owned(),
        ));
    }

    println!(
        "✓ all {checked} recovery-bearing error-corpus fixture(s) surfaced a diagnostic \
         (no diagnostic-status exclusions)"
    );
    Ok(())
}

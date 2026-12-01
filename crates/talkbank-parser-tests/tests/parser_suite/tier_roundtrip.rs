//! Golden tier roundtrip tests: main, %mor, and %gra.
//!
//! Each test verifies that every line in the golden tier corpus
//! round-trips through parse -> serialize for the tree-sitter parser.

use talkbank_model::ChatParser;
use talkbank_model::ParseOutcome;
use talkbank_model::model::{GraTier, MorTier};
use talkbank_model::{CompletedDiagnostics, ErrorCollector, ParseError};
use talkbank_parser_tests::test_error::TestError;

use talkbank_parser::TreeSitterParser;

fn requires_fragment_context(errors: &[ParseError]) -> bool {
    errors
        .iter()
        .any(|error| error.message.contains("requires file context"))
}

/// Serialize %mor tier content only (without %mor:\t prefix).
///
/// The golden data contains content only, so we need to strip the prefix for comparison.
fn mor_tier_to_content(tier: &MorTier) -> String {
    tier.to_content()
}

/// Serialize %gra tier content only (without %gra:\t prefix).
fn gra_tier_to_content(tier: &GraTier) -> String {
    tier.to_content()
}

/// Verifies golden main-tier inputs round-trip for the tree-sitter parser.
/// Guards: Golden main tiers preserve exact context-free CHAT spelling
/// Kind: contract
/// Not a type: CleanFragment privately retains the exact operation input and a read-only model
///   after intrinsic completion and zero-finding admission. GoldenInputs admits a nonempty
///   population; the old singleton parser wrapper and alias are removed. Each actual golden
///   main-tier input must retain its bytes, while explicitly reported file-context refusals remain
///   separate from ordinary grammar or producer faults.
/// State: none
/// Concurrency: none
#[test]
fn golden_main_tier_roundtrip_for_every_parser() -> Result<(), TestError> {
    use talkbank_model::model::WriteChat;
    use talkbank_parser_tests::golden::golden_main_tiers;

    let inputs = super::observation::GoldenInputs::admit(golden_main_tiers())?;
    let main_tiers = inputs.entries();
    println!("\n=== Golden Main Tier Roundtrip Test ===");
    println!("Testing {} golden main tiers", main_tiers.len());
    println!("==========================================\n");

    let mut failed_tiers = Vec::new();
    let parser = TreeSitterParser::new()?;

    let mut skipped_context_tiers = 0usize;
    println!("[tree-sitter] Testing {} main tiers...", main_tiers.len());

    for (i, tier_line) in main_tiers.iter().enumerate() {
        // Print progress every 100 tiers
        if i > 0 && i % 100 == 0 {
            println!(
                "[tree-sitter] Progress: {}/{} tiers...",
                i,
                main_tiers.len()
            );
        }

        let sink = ErrorCollector::new();
        let parsed = parser.parse_main_tier(tier_line, 0, &sink);

        let completed =
            CompletedDiagnostics::admit(sink.into_vec()).expect("main-tier producer completed");
        let findings = completed.diagnostics();
        if !findings.is_empty() {
            if requires_fragment_context(findings) {
                skipped_context_tiers += 1;
                continue;
            }
            let error_msg = format!("Parse errors: {findings:?}");
            eprintln!("[tree-sitter] Tier #{} FAILED: {}", i, tier_line);
            eprintln!("  Error: {}", error_msg);
            failed_tiers.push(("tree-sitter", i, tier_line, error_msg));
            continue;
        }

        let parsed = match parsed {
            ParseOutcome::Parsed(p) => p,
            ParseOutcome::Rejected => {
                eprintln!("[tree-sitter] Tier #{} FAILED: {}", i, tier_line);
                eprintln!("  Error: Parser rejected input");
                failed_tiers.push((
                    "tree-sitter",
                    i,
                    tier_line,
                    "Parser rejected input".to_string(),
                ));
                continue;
            }
        };

        // Roundtrip test
        let mut serialized = String::new();
        if let Err(e) = parsed.write_chat(&mut serialized) {
            failed_tiers.push((
                "tree-sitter",
                i,
                tier_line,
                format!("Serialization error: {}", e),
            ));
            continue;
        }

        if serialized != *tier_line {
            failed_tiers.push((
                "tree-sitter",
                i,
                tier_line,
                format!(
                    "Roundtrip mismatch:
  Original: {}
  Roundtrip: {}",
                    tier_line, serialized
                ),
            ));
        }
    }

    if failed_tiers.is_empty() {
        println!(
            "[tree-sitter] \u{2705} All {} context-free main tiers passed! ({} skipped: require file context)",
            main_tiers.len() - skipped_context_tiers,
            skipped_context_tiers
        );
    } else {
        println!("[tree-sitter] \u{274c} {} failed", failed_tiers.len());
    }

    if !failed_tiers.is_empty() {
        eprintln!("\n=== Failed Main Tiers ===");
        for (parser_name, index, tier, reason) in &failed_tiers {
            eprintln!("[{}] Tier #{}: {}", parser_name, index, tier);
            eprintln!("  Reason: {}\n", reason);
        }
        return Err(TestError::Failure(format!(
            "{} golden main tiers failed roundtrip test",
            failed_tiers.len()
        )));
    }
    Ok(())
}

/// Verifies golden `%mor` tier inputs round-trip for the tree-sitter parser.
/// Guards: Golden morphology retains exact content byte serialization
/// Kind: contract
/// Not a type: CleanFragment privately retains the exact operation input and a read-only model
///   after intrinsic completion and zero-finding admission. GoldenInputs admits a nonempty
///   population; the old singleton parser wrapper and alias are removed. The concrete golden MOR
///   spellings must retain stems, affixes, clitics and terminators through native lowering and
///   content rendering.
/// State: none
/// Concurrency: none
#[test]
fn golden_mor_tier_roundtrip_for_every_parser() -> Result<(), TestError> {
    let parser = TreeSitterParser::new()?;
    let inputs =
        super::observation::GoldenInputs::admit(talkbank_parser_tests::golden::golden_mor_tiers())?;
    super::observation::roundtrip(
        inputs,
        |source, errors| parser.parse_mor_tier(source, 0, errors),
        mor_tier_to_content,
    )
}

/// Verifies golden `%gra` tier inputs round-trip for the tree-sitter parser.
/// Guards: Golden grammar relations retain exact content byte serialization
/// Kind: contract
/// Not a type: CleanFragment privately retains the exact operation input and a read-only model
///   after intrinsic completion and zero-finding admission. GoldenInputs admits a nonempty
///   population; the old singleton parser wrapper and alias are removed. The concrete golden GRA
///   index, head and relation spellings must survive native parsing and content rendering
///   unchanged.
/// State: none
/// Concurrency: none
#[test]
fn golden_gra_tier_roundtrip_for_every_parser() -> Result<(), TestError> {
    let parser = TreeSitterParser::new()?;
    let inputs =
        super::observation::GoldenInputs::admit(talkbank_parser_tests::golden::golden_gra_tiers())?;
    super::observation::roundtrip(
        inputs,
        |source, errors| parser.parse_gra_tier(source, 0, errors),
        gra_tier_to_content,
    )
}

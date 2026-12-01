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

//! `ChatParser::parse_dependent_tier` on Tree-sitter: one complete
//! dependent-tier line, label included, parsed out of context.
//!
//! This is the fragment route an editor uses to parse one tier line by
//! itself; the CLI cannot reach it, so no `.cha` fixture exercises it, and
//! these tests read each tier's own bytes out of the reference corpus.

use talkbank_model::ChatParser;
use talkbank_model::model::DependentTier;
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::test_error::TestError;

// Test concurrency talkbank-parser-tests-fragment-tier-api-isolation: each invocation owns its
// parser. Shared source snapshots have no mutable access.

// Test state talkbank-parser-tests-fragment-tier-api-state: canonical reference fixtures are
// immutable. Parser observations are local, and malformed fragment bytes need no real external
// resources.

/// Each dependent-tier kind the fragment API admits reaches its own variant.
///
/// One case per kind rather than one representative: the entry point dispatches
/// on the tier label, so a single `%mor` case would leave every other arm of
/// that dispatch unexercised while reading as though the entry point worked.
/// Guards: Fragment tier dispatch retains exact source variant and payload
/// Kind: contract
/// Not a type: The whole-document parse owner binds each selected dependent-tier payload to its
///   exact immutable source range. Fragment dispatch consumes only that range, and typed semantic
///   equality compares full payload and variant without relying on Debug spelling. The dependent
///   tier fragment must preserve MOR, GRA, PHO, COM and ACT payloads derived from actual
///   canonical entries.
/// State: [talkbank-parser-tests-fragment-tier-api-state]
/// Concurrency: [talkbank-parser-tests-fragment-tier-api-isolation]
#[test]
fn each_tier_kind_reaches_its_own_variant() -> Result<(), TestError> {
    use talkbank_model::SemanticEq;
    use talkbank_parser_tests::{chat_corpus::ChatCorpus, test_error::strict_parse};
    let parser = TreeSitterParser::new()?;
    let corpus = ChatCorpus::reference()?;
    let mut witnesses = [0; 5];
    for fixture in corpus.fixtures() {
        let file = strict_parse(parser.parse_chat_file(fixture.source()))?;
        for turn in file.utterances() {
            for entry in &turn.dependent_tiers {
                let family = if let DependentTier::Mor(_) = &entry.tier {
                    0
                } else if let DependentTier::Gra(_) = &entry.tier {
                    1
                } else if let DependentTier::Pho(_) = &entry.tier {
                    2
                } else if let DependentTier::Com(_) = &entry.tier {
                    3
                } else if let DependentTier::Act(_) = &entry.tier {
                    4
                } else {
                    continue;
                };
                let input = fixture
                    .source()
                    .get(entry.location().span().expect("source tier").to_range())
                    .expect("source-owned dependent tier");
                let actual = talkbank_parser_tests::test_error::fragment_result(|errors| {
                    parser.parse_dependent_tier(input, 0, errors)
                })
                .expect("canonical tier fragment");
                assert!(
                    actual.semantic_eq(&entry.tier),
                    "{}: {input:?}",
                    fixture.path().display()
                );
                witnesses[family] += 1;
            }
        }
    }
    assert!(witnesses.into_iter().all(|count| count > 0));
    Ok(())
}

/// An unknown tier LABEL is preserved; input that is not a tier is refused.
///
/// The pair to the tests above, and the half a fragment API most needs: an
/// entry point that accepts anything cannot tell a caller it was handed the
/// wrong line.
///
/// # What this test learned rather than asserted
///
/// It first claimed `%bogus:\tcontent` would be refused, and that was MY belief
/// about CHAT rather than chatter's rule. Measured, it lowers to
/// `Unsupported(UnsupportedDependentTier { label: "bogus" })`, which is the
/// maximal-preservation policy working: a tier whose label chatter does not
/// know is KEPT, with its label and content, rather than discarded. Discarding
/// it would lose transcript content to a vocabulary gap, and a roundtrip could
/// not put it back.
///
/// So the rule this pins is the real one, and the boundary is sharper than
/// "unknown is rejected": a `%label:\t...` SHAPE is admitted whatever the
/// label, and anything that is not that shape is refused.
/// Guards: Unknown labels survive while non tier bytes refuse
/// Kind: boundary
/// Not a type: The whole-document parse owner binds each selected dependent-tier payload to its
///   exact immutable source range. Fragment dispatch consumes only that range, and typed semantic
///   equality compares full payload and variant without relying on Debug spelling. The external
///   bogus label must retain Unsupported while ordinary text, main-tier input and empty bytes must
///   refuse through the dependent-tier fragment entry point.
/// State: [talkbank-parser-tests-fragment-tier-api-state]
/// Concurrency: [talkbank-parser-tests-fragment-tier-api-isolation]
#[test]
fn an_unknown_tier_label_is_preserved_and_a_non_tier_is_refused() -> Result<(), TestError> {
    let parser = TreeSitterParser::new()?;

    let unknown = talkbank_parser_tests::test_error::fragment_result(|errors| {
        parser.parse_dependent_tier("%bogus:\tcontent", 0, errors)
    })
    .expect("an unknown tier label is preserved, not rejected");
    assert!(
        matches!(unknown, DependentTier::Unsupported(_)),
        "an unrecognised label must be kept as Unsupported so a roundtrip can \
         put it back, not silently dropped: {unknown:?}"
    );

    let mut accepted = Vec::new();
    for line in ["not a tier at all", "*CHI:\thello .", ""] {
        if let Ok(tier) = talkbank_parser_tests::test_error::fragment_result(|errors| {
            parser.parse_dependent_tier(line, 0, errors)
        }) {
            let got = format!("{tier:?}");
            accepted.push(format!("{line:?} -> {}", &got[..got.len().min(70)]));
        }
    }
    assert!(
        accepted.is_empty(),
        "input with no `%label:` shape at all must be refused: {}",
        accepted.join(", ")
    );
    Ok(())
}

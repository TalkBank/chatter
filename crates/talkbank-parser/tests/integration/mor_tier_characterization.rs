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

//! Parsed MOR content and malformed-tier refusal at the public parser boundary.
//! Valid content round-trips; missing terminators retain raw source rather than
//! inventing an empty successful tier. Diagnostics keep their original location.
//!
//! # Reachability note (why the malformed case looks the way it does)
//!
//! `parse_mor_tier` takes a `HealthyTier`, which only `TierAdmission::admit`
//! builds, and only for a tier node with NO tree-sitter error; the dispatch
//! reports a recovery carrier instead. A structurally broken `%mor` line (no
//! content at all) makes the tier node `has_error()` and never reaches
//! `parse_mor_tier`.
//! The reachable malformed path exercised here is a STRUCTURALLY valid
//! `%mor` line that simply omits the (grammar-optional) trailing terminator,
//! which `parse_mor_tier_inner`'s own policy rejects with `MissingTerminator`
//! (E305), matching the tier's decade-old behavior of never allowing a
//! terminator-less `%mor` tier through even though the grammar permits the
//! shape structurally.

use talkbank_model::model::DependentTier;
use talkbank_parser::TreeSitterParser;

/// A valid `%mor` line with four plain items and a period terminator.
const VALID_MULTI_ITEM: &str =
    "@UTF8\n@Begin\n*CHI:\tI go home now .\n%mor:\tpro|I v|go n|home adv|now .\n@End\n";

/// A valid `%mor` line exercising a post-clitic with morphological features
/// (`cop|be-Fin-Ind-Pres-S3`) and a POS subcategory (`pro:poss`), plus a
/// period terminator.
const VALID_POST_CLITIC_WITH_FEATURES: &str = "@UTF8\n@Begin\n*CHI:\tthat's mine .\n%mor:\tpro|that~cop|be-Fin-Ind-Pres-S3 pro:poss|mine .\n@End\n";

/// A structurally valid `%mor` line with two items and NO terminator (the
/// grammar makes the trailing `(whitespaces, terminator)` optional).
/// `parse_mor_tier_inner` rejects this with `MissingTerminator` (E305); the
/// `mor_contents` node span is `v|pick prt|up` at byte offsets 35..48.
const NO_TERMINATOR: &str = "@UTF8\n@Begin\n*CHI:\tpick up .\n%mor:\tv|pick prt|up\n@End\n";

/// Parse `input` at the streaming boundary and return, in document order,
/// every `%mor` tier's `to_content()` serialization (items + terminator,
/// matching the tier's canonical round-trip text), whether at least one
/// `%mor` tier was attached at all, and every collected diagnostic as
/// `(code, start, end, message)`.
fn parse_mor(input: &str) -> crate::common::SourceObservation<'_, talkbank_model::LenientChatFile> {
    let parser = TreeSitterParser::new().expect("grammar loads");
    crate::common::SourceObservation::observe(&parser, input)
}

fn mor_contents(
    parsed: &crate::common::SourceObservation<'_, talkbank_model::LenientChatFile>,
) -> Vec<String> {
    parsed
        .dependent_tiers()
        .filter_map(|tier| {
            let DependentTier::Mor(tier) = tier else {
                return None;
            };
            Some(tier.to_content())
        })
        .collect()
}

/// VALID: a four-item `%mor` line must round-trip to identical content and
/// produce ZERO diagnostics. Pins the `NodeSlot::Present(MorContent(...))`
/// items path -> `extract_mor_content` -> `extract_mor_word` (POS/pipe/lemma,
/// no features) that valid CHAT with plain items always takes, plus the
/// `NodeSlot::Present` terminator-group path via `terminator_from_new_choice`.
/// Guards: Multi-item morphology source preserves its complete ordered content.
/// Kind: boundary
/// Not a type: SourceObservation carries actual native source model and completed diagnostics.
///   Consuming review changes its model payload to ModelReview, and raw phase operations cannot be
///   repeated on that reviewed payload. Four actual pronoun verb noun and adverb items with a final
///   period must decode to exactly one expected tier without findings.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [test-owns-source-observation-isolation]
#[test]
fn valid_multi_item_mor_round_trips_with_zero_diagnostics() {
    let observed = parse_mor(VALID_MULTI_ITEM);
    let tiers = mor_contents(&observed);
    let diags = observed.diagnostic_records();

    assert_eq!(
        tiers,
        vec!["pro|I v|go n|home adv|now .".to_string()],
        "the tier must round-trip to identical %mor content"
    );
    assert!(
        diags.is_empty(),
        "a valid %mor line must produce zero diagnostics, got: {diags:?}"
    );
}

/// VALID: a post-clitic with morphological features and a POS subcategory
/// must round-trip identically. Pins `extract_mor_content`'s `post_clitics`
/// repeat -> `extract_mor_post_clitic` -> `extract_mor_word` ->
/// `extract_mor_feature` (repeat of 4 features) path.
/// Guards: Post-clitic morphology retains features and POS subcategory spelling.
/// Kind: boundary
/// Not a type: SourceObservation carries actual native source model and completed diagnostics.
///   Consuming review changes its model payload to ModelReview, and raw phase operations cannot be
///   repeated on that reviewed payload. The exact pro-that cop-be clitic with four features and
///   pro-poss subcategory must preserve full original tier content.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [test-owns-source-observation-isolation]
#[test]
fn valid_post_clitic_with_features_round_trips_with_zero_diagnostics() {
    let observed = parse_mor(VALID_POST_CLITIC_WITH_FEATURES);
    let tiers = mor_contents(&observed);
    let diags = observed.diagnostic_records();

    assert_eq!(
        tiers,
        vec!["pro|that~cop|be-Fin-Ind-Pres-S3 pro:poss|mine .".to_string()],
        "the tier must round-trip to identical %mor content, including the \
         post-clitic's four features and the POS subcategory"
    );
    assert!(
        diags.is_empty(),
        "a valid %mor line must produce zero diagnostics, got: {diags:?}"
    );
}

/// A grammar-admitted tier without a required terminator reports E305 while
/// preserving its original source as explicitly unparsed morphology.
/// Guards: Missing morphology terminators retain raw recovery and withdraw alignment trust.
/// Kind: boundary
/// Not a type: SourceObservation carries actual native source model and completed diagnostics.
///   Consuming review changes its model payload to ModelReview, and raw phase operations cannot be
///   repeated on that reviewed payload. The raw pick-up MOR tier must yield no parsed morphology
///   preserve its original unparsed source and emit exactly the original E305 span and message from
///   the same capture.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [test-owns-source-observation-isolation]
#[test]
fn missing_terminator_preserves_unparsed_source_without_a_fabricated_period() {
    let observed = parse_mor(NO_TERMINATOR);
    let tiers = mor_contents(&observed);
    let diags = observed.diagnostic_records();
    assert!(tiers.is_empty());
    let file = observed.model();
    let utterance = file.utterances().next().expect("retained utterance");
    assert!(matches!(&utterance.dependent_tiers[0].tier,
        DependentTier::UnparsedMor(raw) if raw.source() == "%mor:\tv|pick prt|up\n"));
    assert!(!utterance.parse_health().can_align_main_to_mor());

    let e305: Vec<&(String, usize, usize, String)> =
        diags.iter().filter(|(c, _, _, _)| c == "E305").collect();
    assert_eq!(
        e305,
        vec![&(
            "E305".to_string(),
            35,
            48,
            "%mor tier is missing a terminator".to_string(),
        )],
        "exactly one MissingTerminator diagnostic at the mor_contents span is expected, got: {diags:?}"
    );
}

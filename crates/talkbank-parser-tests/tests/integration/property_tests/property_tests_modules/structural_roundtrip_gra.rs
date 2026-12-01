//! Structural roundtrip property tests for %gra tiers.
//!
//! Generates valid dependency graphs (index|head|relation triples) and verifies
//! parse → serialize → reparse stability through the native parser.

use proptest::prelude::*;
use talkbank_parser::TreeSitterParser;

use super::{FragmentObservation, slow_test_config};

/// Strategy for grammatical relation labels (common UD relations).
fn relation_label() -> impl Strategy<Value = &'static str> {
    prop_oneof![
        Just("ROOT"),
        Just("SUBJ"),
        Just("OBJ"),
        Just("DET"),
        Just("PUNCT"),
        Just("NMOD"),
        Just("AMOD"),
        Just("IOBJ"),
        Just("COORD"),
        Just("JCT"),
        Just("PRED"),
        Just("AUX"),
        Just("NEG"),
        Just("QUANT"),
        Just("COM"),
    ]
}

/// Generate a valid gra tier content string with N relations.
///
/// Constraints:
/// - Indices are 1..=N (sequential)
/// - Exactly one ROOT (head=0 or relation=ROOT)
/// - Other heads are in 0..=N (0 means ROOT)
/// - Last relation is typically PUNCT
fn gra_content(n: usize) -> impl Strategy<Value = String> {
    // Generate a root position (1-indexed)
    let root_idx = 1..=n;
    // Generate heads for non-root positions
    let heads = prop::collection::vec(0..n, n);
    // Generate relation labels for non-root positions
    let labels = prop::collection::vec(relation_label(), n);

    (root_idx, heads, labels).prop_map(move |(root_pos, raw_heads, raw_labels)| {
        let mut parts = Vec::with_capacity(n);
        for i in 1..=n {
            if i == root_pos {
                parts.push(format!("{}|0|ROOT", i));
            } else {
                // Pick a head that isn't the current index (avoid trivial self-loops)
                let mut head = raw_heads[i - 1];
                if head == i {
                    head = 0; // Fall back to ROOT-linked
                }
                let label = raw_labels[i - 1];
                // Don't use ROOT label for non-root positions
                let label = if label == "ROOT" { "SUBJ" } else { label };
                parts.push(format!("{}|{}|{}", i, head, label));
            }
        }
        parts.join(" ")
    })
}

proptest! {
    #![proptest_config(slow_test_config())]

    // Test concurrency native-state-fragment-observations-isolation: native state and fragment observations are local to
    // each case. Proptest manages source-file failure persistence.

    // Test state proptest-samples-declared-syntactic-state: proptest samples declared syntactic components under the twenty-
    // case configuration. Each case owns one native parser and collectors and may persist
    // minimized failures under the runner default policy.

    /// Small dependency graph (2-3 relations) roundtrips.
    /// Guards: Generated small grammar tiers preserve complete source serialization.
    /// Kind: contract
    /// Not a type: FragmentObservation carries the exact native source with its admitted model and
    ///   exposes shared read-only operations. Concrete constructors select the word main MOR or GRA
    ///   entry, and refusal or findings prevent a positive observation. Two- and three-relation
    ///   source encodings with selected indices heads and labels must admit without findings and
    ///   roundtrip exactly.
    /// State: [proptest-samples-declared-syntactic-state]
    /// Concurrency: [native-state-fragment-observations-isolation]
    #[test]
    fn small_gra_roundtrip(content in gra_content(2).prop_union(gra_content(3))) {
        let parser = TreeSitterParser::new().map_err(|error| TestCaseError::fail(error.to_string()))?;
        let observed = FragmentObservation::parse_gra(&parser, &content)?;
        let output = observed.model().to_content();
        prop_assert_eq!(output.as_str(), observed.source());
    }

    /// Medium dependency graph (4-6 relations) roundtrips.
    /// Guards: Generated medium grammar tiers preserve complete source serialization.
    /// Kind: contract
    /// Not a type: FragmentObservation carries the exact native source with its admitted model and
    ///   exposes shared read-only operations. Concrete constructors select the word main MOR or GRA
    ///   entry, and refusal or findings prevent a positive observation. Four-to-six-relation source
    ///   encodings must admit without findings and retain every ordered relation in writer output.
    /// State: [proptest-samples-declared-syntactic-state]
    /// Concurrency: [native-state-fragment-observations-isolation]
    #[test]
    fn medium_gra_roundtrip(
        content in (4..=6usize).prop_flat_map(gra_content)
    ) {
        let parser = TreeSitterParser::new().map_err(|error| TestCaseError::fail(error.to_string()))?;
        let observed = FragmentObservation::parse_gra(&parser, &content)?;
        let output = observed.model().to_content();
        prop_assert_eq!(output.as_str(), observed.source());
    }

    /// Double roundtrip is stable for gra tiers.
    /// Guards: Generated grammar tier serialization reaches a native fixed point.
    /// Kind: contract
    /// Not a type: FragmentObservation carries the exact native source with its admitted model and
    ///   exposes shared read-only operations. Concrete constructors select the word main MOR or GRA
    ///   entry, and refusal or findings prevent a positive observation. Three-relation source must
    ///   admit at both parses with no findings and yield identical content after the second writer
    ///   pass.
    /// State: [proptest-samples-declared-syntactic-state]
    /// Concurrency: [native-state-fragment-observations-isolation]
    #[test]
    fn gra_double_roundtrip_stable(content in gra_content(3)) {
        let parser = TreeSitterParser::new().map_err(|error| TestCaseError::fail(error.to_string()))?;
        let observed = FragmentObservation::parse_gra(&parser, &content)?;
        let output = observed.model().to_content();
        let second = FragmentObservation::parse_gra(&parser, &output)?;
        prop_assert_eq!(second.model().to_content(), output);
    }
}

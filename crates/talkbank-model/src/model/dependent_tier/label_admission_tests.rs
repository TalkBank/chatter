//! Wire admission must preserve the distinction between custom and built-in tiers.

use super::DependentTier;

/// Guards: Former x-prefixed Phon labels retain uninterpreted custom-tier payloads.
/// Kind: wire
/// Not a type: External JSON can supply each retired spelling. Verify these payloads
///   round trip as custom-tier objects.
/// State: none
/// Concurrency: none
#[test]
fn former_phon_labels_are_only_custom_tier_names() -> Result<(), Box<dyn std::error::Error>> {
    for label in ["xmodsyl", "xphosyl", "xphoaln", "xphoint"] {
        let wire = serde_json::json!({
            "type": "UserDefined",
            "data": { "label": label, "content": "uninterpreted annotation" }
        });
        let tier: DependentTier = serde_json::from_value(wire.clone())?;
        assert_eq!(serde_json::to_value(tier)?, wire);
    }
    Ok(())
}

/// Guards: Unsupported-tier JSON retains its own recovery variant.
/// Kind: wire
/// Not a type: External JSON with an unsupported label and absent content must
///   round trip with its original tag and payload.
/// State: none
/// Concurrency: none
#[test]
fn unsupported_wire_recovery_remains_distinct() -> Result<(), Box<dyn std::error::Error>> {
    let wire = serde_json::json!({
        "type": "Unsupported",
        "data": { "label": "bogus", "content": null }
    });
    let tier: DependentTier = serde_json::from_value(wire.clone())?;
    assert_eq!(serde_json::to_value(tier)?, wire);
    Ok(())
}

/// Guards: Custom labels require x followed by a valid complete name.
/// Kind: wire
/// Not a type: External JSON can supply a built-in tier name or a malformed custom
///   label. Verify deserialization routes those bytes through checked label admission.
/// State: none
/// Concurrency: none
#[test]
fn user_defined_wire_label_requires_a_complete_custom_prefix() {
    for label in ["", "mor", "x", "x1", "xname:other", "xname\n", "%xname"] {
        let wire = serde_json::json!({
            "type": "UserDefined",
            "data": { "label": label, "content": "annotation" }
        });
        assert!(
            serde_json::from_value::<DependentTier>(wire).is_err(),
            "invalid custom-tier label was admitted: {label:?}"
        );
    }
}

/// Guards: Admitted custom-tier JSON preserves case and x-prefixed spelling.
/// Kind: wire
/// Not a type: External JSON can use mixed case, digits, and names that start
///   with x followed by a standard tier name. Verify the precise spelling survives.
/// State: none
/// Concurrency: none
#[test]
fn user_defined_wire_label_preserves_valid_spelling() -> Result<(), Box<dyn std::error::Error>> {
    for label in ["xtst", "xA1", "xmor"] {
        let wire = serde_json::json!({
            "type": "UserDefined",
            "data": { "label": label, "content": "annotation" }
        });
        let tier: DependentTier = serde_json::from_value(wire.clone())?;
        assert_eq!(serde_json::to_value(tier)?, wire);
    }
    Ok(())
}

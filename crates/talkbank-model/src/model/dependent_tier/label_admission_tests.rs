//! Wire admission must preserve the distinction between custom and built-in tiers.

use super::DependentTier;
use crate::generated::phon_tier_labels::PhonTierKind;
use crate::model::UserDefinedDependentTierLabel;

/// Guards: Former x-prefixed Phon labels retain uninterpreted custom-tier payloads.
/// Kind: wire
/// Not a type: Checked custom labels carry shadow evidence while the enclosing closed tier variant
///   owns interpretation. Four obsolete spellings must cross JSON admission without receiving
///   structured Phon interpretation.
/// State: none
/// Concurrency: none
#[test]
fn former_phon_labels_are_only_custom_tier_names() -> Result<(), Box<dyn std::error::Error>> {
    for label in ["xmodsyl", "xphosyl", "xphoaln", "xphoint"] {
        assert!(PhonTierKind::from_label(label).is_none());
        let admitted = UserDefinedDependentTierLabel::new(label)?;
        assert_eq!(admitted.as_str(), label);
        let wire = serde_json::json!({
            "type": "UserDefined",
            "data": { "label": label, "content": "uninterpreted annotation" }
        });
        let tier: DependentTier = serde_json::from_value(wire.clone())?;
        assert!(matches!(&tier, DependentTier::UserDefined(_)));
        assert_eq!(serde_json::to_value(tier)?, wire);
    }
    Ok(())
}

/// Guards: Unsupported-tier JSON retains its own recovery variant.
/// Kind: wire
/// Not a type: Checked custom labels carry shadow evidence while the enclosing closed tier variant
///   owns interpretation. The bogus label with null content must remain distinguishable from
///   admitted custom text.
/// State: none
/// Concurrency: none
#[test]
fn unsupported_wire_recovery_remains_distinct() -> Result<(), Box<dyn std::error::Error>> {
    let wire = serde_json::json!({
        "type": "Unsupported",
        "data": { "label": "bogus", "content": null }
    });
    let tier: DependentTier = serde_json::from_value(wire.clone())?;
    assert!(matches!(&tier, DependentTier::Unsupported(_)));
    assert_eq!(serde_json::to_value(tier)?, wire);
    Ok(())
}

/// Guards: Custom-tier JSON refuses the built-in mor label.
/// Kind: wire
/// Not a type: Checked custom labels carry shadow evidence while the enclosing closed tier variant
///   owns interpretation. An external `UserDefined` object can supply a standard label before private
///   label admission.
/// State: none
/// Concurrency: none
#[test]
fn user_defined_wire_label_cannot_impersonate_a_structured_tier() {
    let wire = serde_json::json!({
        "type": "UserDefined",
        "data": { "label": "mor", "content": "arbitrary text" }
    });
    assert!(
        serde_json::from_value::<DependentTier>(wire).is_err(),
        "a custom-tier payload must not serialize with a built-in tier prefix"
    );
}

/// Guards: Custom labels require x followed by a valid complete name.
/// Kind: wire
/// Not a type: Checked custom labels carry shadow evidence while the enclosing closed tier variant
///   owns interpretation. Empty bare-x digit-leading injected newline and percent-prefixed labels
///   must fail constructor and JSON routes.
/// State: none
/// Concurrency: none
#[test]
fn user_defined_wire_label_requires_a_complete_custom_prefix() {
    for label in ["", "x", "x1", "xname:other", "xname\n", "%xname"] {
        assert!(UserDefinedDependentTierLabel::new(label).is_err());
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
/// Not a type: Checked custom labels carry shadow evidence while the enclosing closed tier variant
///   owns interpretation. The xtst xA1 and xmor specimens must survive the `UserDefined` wire
///   representation.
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

/// Guards: Custom-label proof retains standard-name shadows through serialization.
/// Kind: wire
/// Not a type: Checked custom labels carry shadow evidence while the enclosing closed tier variant
///   owns interpretation. Generated standard names with one or several x prefixes require shadow
///   evidence without changing custom identity.
/// State: none
/// Concurrency: none
#[test]
fn custom_label_admission_records_standard_shadows_without_reclassification()
-> Result<(), Box<dyn std::error::Error>> {
    use crate::generated::dependent_tier_labels::StandardDependentTierKind;
    for expected in StandardDependentTierKind::ALL {
        for spelling in [
            format!("x{}", expected.key()),
            format!("xx{}", expected.key().to_ascii_uppercase()),
        ] {
            let label = UserDefinedDependentTierLabel::new(&spelling)?;
            assert_eq!(label.as_str(), spelling);
            assert_eq!(label.shadowed_standard_tier(), Some(*expected));
            let wire = serde_json::to_string(&label)?;
            let imported: UserDefinedDependentTierLabel = serde_json::from_str(&wire)?;
            assert_eq!(imported, label);
            assert_eq!(imported.shadowed_standard_tier(), Some(*expected));
        }
    }
    for spelling in ["xnote", "xmor2", "xmorphology", "xxnotes"] {
        assert!(
            UserDefinedDependentTierLabel::new(spelling)?
                .shadowed_standard_tier()
                .is_none()
        );
    }
    Ok(())
}

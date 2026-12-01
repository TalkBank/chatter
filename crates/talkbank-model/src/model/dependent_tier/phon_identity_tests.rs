//! The enclosing variant owns identity; a body cannot supply another label.

use crate::{DependentTier, WriteChat};
use serde_json::{Value, json};

fn bodies() -> [(&'static str, &'static str, &'static str, Value); 4] {
    [
        ("Mod", "Pho", "%mod", json!({"items": ["a"]})),
        ("Pho", "Mod", "%pho", json!({"items": ["a"]})),
        ("Modsyl", "Phosyl", "%modsyl", json!({"words": ["a:N"]})),
        ("Phosyl", "Modsyl", "%phosyl", json!({"words": ["a:N"]})),
    ]
}

/// Guards: Enclosing Mod Pho Modsyl and Phosyl variants determine serialization prefixes.
/// Kind: wire
/// Not a type: Distinct enclosing tier variants carry identity and their typed bodies have no
///   competing identity field. Four tagged JSON bodies must emit their own CHAT label and exclude a
///   body-level `tier_type`.
/// State: none
/// Concurrency: none
#[test]
fn enclosing_identity_alone_admits_and_writes_all_four_tiers()
-> Result<(), Box<dyn std::error::Error>> {
    let mut failures = Vec::new();
    for (kind, _, prefix, body) in bodies() {
        let wire = json!({"type": kind, "data": body});
        match serde_json::from_value::<DependentTier>(wire) {
            Ok(tier) => {
                let mut text = String::new();
                tier.write_chat(&mut text)?;
                assert!(text.starts_with(&format!("{prefix}:\t")), "{kind}: {text}");
                let serialized = serde_json::to_value(&tier)?;
                assert_eq!(serialized["type"], kind);
                assert!(serialized["data"].get("tier_type").is_none());
            }
            Err(error) => failures.push(format!("{kind}: {error}")),
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
    Ok(())
}

/// Guards: A body-supplied tier identity is refused even when it agrees.
/// Kind: wire
/// Not a type: Distinct enclosing tier variants carry identity and their typed bodies have no
///   competing identity field. External same-kind and sibling-kind embedded fields must both fail
///   recursive body admission.
/// State: none
/// Concurrency: none
#[test]
fn embedded_kind_is_rejected_instead_of_overriding_or_shadowing_identity() {
    let mut admitted = Vec::new();
    for (kind, sibling, _, body) in bodies() {
        for embedded in [kind, sibling] {
            let mut payload = body.clone();
            payload["tier_type"] = json!(embedded);
            let wire = json!({"type": kind, "data": payload});
            if serde_json::from_value::<DependentTier>(wire).is_ok() {
                admitted.push(format!("{kind} containing {embedded}"));
            }
        }
    }
    assert!(
        admitted.is_empty(),
        "embedded identities admitted: {admitted:?}"
    );
}

/// Guards: Every Phon source and syllable object requires tag and body.
/// Kind: wire
/// Not a type: Distinct enclosing tier variants carry identity and their typed bodies have no
///   competing identity field. JSON can omit either discriminant or payload before the closed Rust
///   variant exists.
/// State: none
/// Concurrency: none
#[test]
fn identity_and_payload_are_both_required_at_wire_admission() {
    for (kind, _, _, body) in bodies() {
        assert!(serde_json::from_value::<DependentTier>(json!({"data": body})).is_err());
        assert!(serde_json::from_value::<DependentTier>(json!({"type": kind})).is_err());
    }
}

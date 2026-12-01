//! JSON admission of structured sign tiers and their recovered tokens.

use super::SinTier;

// Test concurrency dependent-tier-sin-isolation: each model, value and collector is local.
// Test state dependent-tier-sin-state: external JSON supplies recovered token text, and the
// constructed tier receives a location to exercise the recursive contextual validation.

/// Guards: JSON cannot construct an empty sign tier or an empty nested gesture group.
/// Kind: wire
/// Not a type: Native constructors require a nonempty sequence. External JSON must
///   pass the same admission at both collection boundaries.
/// State: Each inline JSON object is a complete candidate tier.
/// Concurrency: Serde reads only the local literals.
#[test]
fn json_refuses_empty_sign_populations() {
    for wire in [
        r#"{"items":[]}"#,
        r#"{"items":[{"type":"sin_group","content":[]}]}"#,
    ] {
        let error = serde_json::from_str::<SinTier>(wire).err();
        assert!(error.is_some_and(|failure| {
            failure
                .to_string()
                .contains("at least one element is required")
        }));
    }
}

/// Lenient JSON admission must still reject empty tokens at utterance validation.
/// Guards: Imported bare and grouped empty sign tokens both report at their tier's placed span.
/// Kind: wire
/// Not a type: The model rules out empty lists. Editable JSON can still supply
///   empty token text, whose finding must use the enclosing tier's location.
/// State: [dependent-tier-sin-state]
/// Concurrency: [dependent-tier-sin-isolation]
#[test]
fn deserialized_sin_tokens_are_validated_through_the_utterance()
-> Result<(), Box<dyn std::error::Error>> {
    use crate::model::{MainTier, Terminator, Utterance};
    use crate::validation::{Validate, ValidationContext};
    use crate::{ErrorCode, ErrorCollector, Span};

    let mut tier: SinTier = serde_json::from_value(serde_json::json!({
        "items": [
            {"type": "token", "content": ""},
            {"type": "sin_group", "content": ["g:toy:hold", ""]}
        ]
    }))
    .map_err(|error| {
        format!("editable JSON permits invalid text for contextual validation: {error:?}")
    })?;
    let span = Span::new(40, 70);
    let main = MainTier::new(
        crate::MainTierLocations::UNLOCATED,
        "CHI",
        vec![],
        Terminator::Period {
            location: crate::Location::Unlocated,
        },
    );
    // Read back from JSON the tier is unlocated; the test places it.
    tier.location = crate::Location::Located(span);
    let utterance = Utterance::new(main).add_dependent_tier(crate::DependentTier::Sin(tier));
    let errors = ErrorCollector::new();
    utterance.validate(&ValidationContext::default(), &errors);
    let empty_tokens: Vec<_> = errors
        .into_vec()
        .into_iter()
        .filter(|error| error.code == ErrorCode::EmptyString)
        .collect();
    assert_eq!(
        empty_tokens.len(),
        2,
        "both bare and grouped empty tokens must be diagnosed"
    );
    assert!(
        empty_tokens
            .iter()
            .all(|error| error.location.span() == Some(span))
    );
    Ok(())
}

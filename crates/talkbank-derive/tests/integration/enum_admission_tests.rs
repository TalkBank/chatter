//! Native macro policy/API boundaries, not canonical CHAT coverage.

use talkbank_derive::{ValidationTagged, error_code_enum};
use talkbank_model::model::{ValidationTag, ValidationTagged as TagTrait};

#[error_code_enum]
#[allow(clippy::non_minimal_cfg)] // Constant predicates exercise both gates on every target.
enum ConditionalRegistry {
    #[cfg(all())]
    #[code("E001")]
    Active,
    #[cfg(any())]
    #[code("E002")]
    #[status(planned)]
    Disabled,
    #[cfg_attr(all(), cfg(all()), doc = "A retained planned variant.")]
    #[code("E003")]
    #[status(planned)]
    Planned,
    #[cfg_attr(all(), cfg_attr(all(), cfg(all())))]
    #[code("E004")]
    #[status(opt_in)]
    OptIn,
    #[cfg_attr(all(), cfg(any()))]
    #[code("E005")]
    #[status(opt_in)]
    DisabledOptIn,
    #[cfg_attr(any(), cfg(any()))]
    #[code("E006")]
    Unconditional,
    #[cfg_attr(all(), cfg_attr(all(), cfg(any())))]
    #[code("E007")]
    DisabledNested,
    #[cfg(all())]
    #[cfg(any())]
    #[code("E008")]
    DisabledConjunction,
    #[cfg(all())]
    #[code("E999")]
    UnknownError,
}

#[error_code_enum]
#[cfg(any())]
enum DisabledRegistry {
    #[code("E999")]
    UnknownError,
}

#[error_code_enum]
#[cfg_attr(all(), cfg(any()))]
enum AlsoDisabledRegistry {
    #[code("E999")]
    UnknownError,
}

#[error_code_enum]
enum EmptyStatusRegistry {
    #[cfg(any())]
    #[code("E001")]
    #[status(planned)]
    DisabledPlanned,
    #[cfg(any())]
    #[code("E002")]
    #[status(opt_in)]
    DisabledOptIn,
    #[code("E999")]
    UnknownError,
}

/// Guards: Conditional variants remain synchronized across typed counts APIs JSON and schema.
/// Kind: contract
/// Not a type: Completed typed registry and tagging plans own the accepted variant vocabulary and
///   metadata. Actual Rust cfg and nested `cfg_attr` evaluation must agree in generated arrays
///   matching serialization and public schema.
/// State: none
/// Concurrency: none
#[test]
fn conditional_registry_keeps_api_counts_and_wire_values_in_sync()
-> Result<(), Box<dyn std::error::Error>> {
    use ConditionalRegistry::{Active, OptIn, Planned, Unconditional, UnknownError};
    let all: &[ConditionalRegistry; 5] = ConditionalRegistry::all();
    let planned: &[ConditionalRegistry; 1] = ConditionalRegistry::planned();
    let opt_in: &[ConditionalRegistry; 1] = ConditionalRegistry::opt_in();
    assert_eq!(all, &[Active, Planned, OptIn, Unconditional, UnknownError]);
    assert_eq!(planned, &[Planned]);
    assert_eq!(opt_in, &[OptIn]);
    assert_eq!(
        ConditionalRegistry::iter().copied().collect::<Vec<_>>(),
        all
    );
    for (value, code) in all.iter().zip(["E001", "E003", "E004", "E006", "E999"]) {
        assert_eq!(value.as_str(), code);
        assert_eq!(ConditionalRegistry::parse_exact(code), Some(*value));
        assert_eq!(serde_json::to_value(value)?, code);
        assert_eq!(
            serde_json::from_value::<ConditionalRegistry>(code.into())?,
            *value
        );
    }
    for disabled in ["E002", "E005", "E007", "E008"] {
        assert_eq!(ConditionalRegistry::parse_exact(disabled), None);
        assert!(serde_json::from_value::<ConditionalRegistry>(disabled.into()).is_err());
    }
    let empty_planned: &[EmptyStatusRegistry; 0] = EmptyStatusRegistry::planned();
    let empty_opt_in: &[EmptyStatusRegistry; 0] = EmptyStatusRegistry::opt_in();
    assert_eq!(empty_planned.as_slice(), []);
    assert_eq!(empty_opt_in.as_slice(), []);
    assert_eq!(
        EmptyStatusRegistry::all(),
        &[EmptyStatusRegistry::UnknownError]
    );
    let schema = schemars::schema_for!(ConditionalRegistry);
    // Schemars groups plain unit variants into `enum` and emits the documented
    // variant as a separate `const` branch. Verify both membership and its docs.
    let branches = schema.as_value()["oneOf"]
        .as_array()
        .ok_or("the schema has `oneOf` branches")?;
    let schema_codes: std::collections::BTreeSet<_> = branches
        .iter()
        .map(|branch| -> Result<Vec<&str>, Box<dyn std::error::Error>> {
            assert_eq!(branch["type"], "string");
            if let Some(values) = branch.get("enum") {
                values
                    .as_array()
                    .ok_or("an `enum` branch holds an array")?
                    .iter()
                    .map(|v| v.as_str().ok_or_else(|| "a schema code is a string".into()))
                    .collect()
            } else {
                assert_eq!(branch["description"], "A retained planned variant.");
                Ok(vec![
                    branch["const"]
                        .as_str()
                        .ok_or("a `const` branch holds a string")?,
                ])
            }
        })
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .flatten()
        .collect();
    assert_eq!(
        schema_codes,
        ["E001", "E003", "E004", "E006", "E999"]
            .into_iter()
            .collect()
    );
    Ok(())
}

#[error_code_enum]
enum Registry {
    #[code("E001")]
    Active,
    #[code("E002")]
    #[status(planned)]
    Planned,
    #[code("E003")]
    #[status(opt_in)]
    OptIn,
    #[code("E999")]
    UnknownError,
    #[code("E1000")]
    FourDigit,
}

/// Guards: Generated registry APIs preserve literal codes numeric ordering and status populations.
/// Kind: contract
/// Not a type: Completed typed registry and tagging plans own the accepted variant vocabulary and
///   metadata. The compiled E999-to-E1000 boundary and refused padded spellings require emitted API
///   behavior.
/// State: none
/// Concurrency: none
#[test]
fn generated_registry_api_preserves_spelling_order_and_status_policy() {
    let expected = [
        (Registry::Active, "E001"),
        (Registry::Planned, "E002"),
        (Registry::OptIn, "E003"),
        (Registry::UnknownError, "E999"),
        (Registry::FourDigit, "E1000"),
    ];
    for (value, code) in expected {
        assert_eq!(value.as_str(), code);
        assert_eq!(value.to_string(), code);
        assert_eq!(Registry::parse_exact(code), Some(value));
        assert_eq!(
            value.documentation_url(),
            format!(
                "{}/blob/v{}/docs/errors/{code}.md",
                env!("CARGO_PKG_REPOSITORY"),
                env!("CARGO_PKG_VERSION")
            )
        );
    }
    assert_eq!(Registry::all(), &expected.map(|(value, _)| value));
    assert_eq!(
        Registry::iter().copied().collect::<Vec<_>>(),
        expected.map(|(value, _)| value)
    );
    assert_eq!(Registry::planned(), &[Registry::Planned]);
    assert_eq!(Registry::opt_in(), &[Registry::OptIn]);
    assert!(Registry::UnknownError < Registry::FourDigit);
    for unknown in ["", "E1", "E0001", "E004", " E001", "E001 "] {
        assert_eq!(Registry::parse_exact(unknown), None);
    }
}

// Payload has no validation/equality/shift traits: tagging must not traverse it.
struct Payload;

#[derive(ValidationTagged)]
#[allow(dead_code)] // Payloads exist solely to exercise the declaration shapes.
enum GenericTags<'a, T, const N: usize = 2>
where
    T: 'a,
{
    Clean {
        value: &'a T,
        marker: std::marker::PhantomData<[u8; N]>,
    },
    #[validation_tag(clean)]
    ProblemError(T),
    DeferredWarning(T),
    #[validation_tag(error)]
    #[allow(non_camel_case_types)] // A real keyword needs a raw identifier.
    r#type,
}

/// Guards: Tagging preserves generic payload shapes raw names and explicit overrides.
/// Kind: contract
/// Not a type: Completed typed registry and tagging plans own the accepted variant vocabulary and
///   metadata. Actual consumer Rust compilation must accept unconstrained payloads while mapping
///   selected attributes ahead of suffix conventions.
/// State: none
/// Concurrency: none
#[test]
fn tagging_preserves_generic_shapes_raw_names_and_explicit_precedence() {
    let payload = Payload;
    let named: GenericTags<'_, Payload> = GenericTags::Clean {
        value: &payload,
        marker: std::marker::PhantomData,
    };
    let override_clean: GenericTags<'_, Payload> = GenericTags::ProblemError(Payload);
    let warning: GenericTags<'_, Payload> = GenericTags::DeferredWarning(Payload);
    let error: GenericTags<'_, Payload> = GenericTags::r#type;
    assert_eq!(named.validation_tag(), ValidationTag::Clean);
    assert_eq!(override_clean.validation_tag(), ValidationTag::Clean);
    assert_eq!(warning.validation_tag(), ValidationTag::Warning);
    assert_eq!(error.validation_tag(), ValidationTag::Error);
}

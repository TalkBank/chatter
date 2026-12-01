//! Native admission and ordering contracts; compiler fixtures own diagnostic locality.

use super::*;

fn admit(source: &str) -> syn::Result<CompleteRegistry> {
    let tokens = source.parse().map_err(|error| {
        syn::Error::new(
            proc_macro2::Span::call_site(),
            format!("Rust tokens: {error}"),
        )
    })?;
    RegistrySyntax::parse(TokenStream::new(), tokens)?
        .admit()?
        .order()?
        .complete()
}

/// Guards: Code admission refuses absent malformed repeated and enum-level code attributes.
/// Kind: boundary
/// Not a type: `RegistrySyntax` consumes through admitted ordered and complete states before any enum
///   API emission. Raw Rust tokens can contain missing strings wrong literals extra arguments or
///   duplicate owned metadata.
/// State: none
/// Concurrency: none
#[test]
fn code_metadata_refuses_missing_malformed_duplicate_and_misplaced_attributes() {
    for attr in [
        "",
        "#[code]",
        "#[code()]",
        "#[code = \"E001\"]",
        "#[code(42)]",
        "#[code(\"E001\",)]",
        "#[code(\"E001\", \"E002\")]",
        "#[code(\"E001\")] #[code(\"E001\")]",
        "#[code(42)] #[code(\"E001\")]",
    ] {
        assert!(
            admit(&format!("enum Codes {{ {attr} UnknownError }}")).is_err(),
            "{attr}"
        );
    }
    assert!(admit("#[code(\"E001\")] enum Codes { #[code(\"E001\")] UnknownError }").is_err());
}

/// Guards: Status admission rejects malformed repeated conflicting and misplaced statuses.
/// Kind: boundary
/// Not a type: `RegistrySyntax` consumes through admitted ordered and complete states before any enum
///   API emission. Raw planned and opt-in attribute combinations require exclusive-state admission
///   before registry completion.
/// State: none
/// Concurrency: none
#[test]
fn status_metadata_refuses_malformed_duplicates_conflicts_and_misplacement() {
    for attr in [
        "#[status]",
        "#[status()]",
        "#[status = \"planned\"]",
        "#[status(typo)]",
        "#[status(planned,)]",
        "#[status(planned, opt_in)]",
        "#[status(planned = true)]",
        "#[status(planned)] #[status(planned)]",
        "#[status(opt_in)] #[status(opt_in)]",
        "#[status(planned)] #[status(opt_in)]",
    ] {
        assert!(
            admit(&format!(
                "enum Codes {{ #[code(\"E001\")] {attr} UnknownError }}"
            ))
            .is_err(),
            "{attr}"
        );
    }
    assert!(admit("#[status(planned)] enum Codes { #[code(\"E001\")] UnknownError }").is_err());
}

/// Guards: Registry admission refuses every unsupported declaration shape without dropping syntax.
/// Kind: boundary
/// Not a type: `RegistrySyntax` consumes through admitted ordered and complete states before any enum
///   API emission. Raw structs unions generic enums where clauses discriminants and payload
///   variants must be rejected explicitly.
/// State: none
/// Concurrency: none
#[test]
fn shape_admission_never_erases_arguments_generics_where_clauses_or_discriminants()
-> Result<(), Box<dyn std::error::Error>> {
    assert!(RegistrySyntax::parse("unexpected".parse()?, "enum Codes {}".parse()?).is_err());
    for source in [
        "struct Codes;",
        "union Codes { value: u32 }",
        "enum Codes<const N: usize> { #[code(\"E001\")] UnknownError }",
        "enum Codes where (): Clone { #[code(\"E001\")] UnknownError }",
        "enum Codes { #[code(\"E001\")] UnknownError = 7 }",
        "enum Codes { #[code(\"E001\")] UnknownError(u32) }",
        "enum Codes { #[code(\"E001\")] UnknownError { value: u32 } }",
    ] {
        assert!(admit(source).is_err(), "{source}");
    }
    Ok(())
}

/// Guards: Registry completion requires ordered distinct keys and an unknown variant.
/// Kind: boundary
/// Not a type: `RegistrySyntax` consumes through admitted ordered and complete states before any enum
///   API emission. Raw empty missing-unknown duplicate-numeric-key and descending-code declarations
///   must fail before `CompleteRegistry` exists.
/// State: none
/// Concurrency: none
#[test]
fn order_and_completion_refuse_duplicate_keys_descending_values_and_missing_unknown() {
    for source in [
        "enum Codes {}",
        "enum Codes { #[code(\"E001\")] Known }",
        "enum Codes { #[code(\"E001\")] First, #[code(\"E1\")] UnknownError }",
        "enum Codes { #[code(\"E1000\")] First, #[code(\"E999\")] UnknownError }",
    ] {
        assert!(admit(source).is_err(), "{source}");
    }
}

/// Guards: Code-key admission preserves accepted literal spelling and numeric range policy.
/// Kind: policy
/// Not a type: `RegistrySyntax` consumes through admitted ordered and complete states before any enum
///   API emission. Signed prefixless Unicode-prefix and u32-limit strings require the current
///   numeric-key interpretation.
/// State: none
/// Concurrency: none
#[test]
fn key_policy_keeps_existing_prefix_and_number_acceptance_without_normalizing_literals()
-> Result<(), Box<dyn std::error::Error>> {
    for code in ["001", "E001", "-1", "+1", "é1", "E4294967295"] {
        let literal = LitStr::new(code, proc_macro2::Span::call_site());
        let admitted = CodeLiteral::admit(literal)
            .map_err(|error| format!("existing accepted sort key: {error:?}"))?;
        assert_eq!(admitted.literal.value(), code);
    }
    for code in ["", "E", "E1x", "E1_0", "E4294967296", "E1 "] {
        assert!(CodeLiteral::admit(LitStr::new(code, proc_macro2::Span::call_site())).is_err());
    }
    Ok(())
}

/// Guards: Completed registry populations partition into active planned and opt-in groups.
/// Kind: policy
/// Not a type: `RegistrySyntax` consumes through admitted ordered and complete states before any enum
///   API emission. The admitted four-variant token fixture must retain declaration order and
///   default-active status in generated populations.
/// State: none
/// Concurrency: none
#[test]
fn admitted_statuses_are_exclusive_and_absence_is_the_active_policy()
-> Result<(), Box<dyn std::error::Error>> {
    let registry = admit(
        "pub enum Codes { #[code(\"E001\")] Active, #[code(\"E002\")] #[status(planned)] Planned, #[code(\"E003\")] #[status(opt_in)] OptIn, #[code(\"E999\")] UnknownError }",
    )?;
    for (status, names) in [
        (Enforcement::Active, vec!["Active", "UnknownError"]),
        (Enforcement::Planned, vec!["Planned"]),
        (Enforcement::OptIn, vec!["OptIn"]),
    ] {
        assert_eq!(
            registry
                .variants_in(status)
                .map(|variant| variant.name().to_string())
                .collect::<Vec<_>>(),
            names
        );
    }
    Ok(())
}

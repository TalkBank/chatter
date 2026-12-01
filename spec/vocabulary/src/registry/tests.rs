// Test assertions may unwrap, expect and panic; production code in this
// crate stays under the workspace's deny of all three.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use super::{CodeRegistry, ErrorKind, RegistryError, Rustdoc, VariantName};
use crate::{SpecErrorCode, Status};

/// A minimal well-formed registry, for the rules that need a baseline.
fn two_codes() -> &'static str {
    "[[code]]\ncode = 'E001'\nvariant = 'InternalError'\n\
     summary = 'Internal error.'\nkind = 'Invalidity'\nstatus = 'implemented'\n\
     [[code]]\ncode = 'E003'\nvariant = 'EmptyString'\n\
     summary = 'Input string is empty.'\nkind = 'Invalidity'\n\
     status = 'not_implemented'\n"
}

/// Guards: admitted registry entries preserve source order and metadata, and unresolved codes retain their identity.
/// Kind: wire
/// Not a type: private definitions prevent bypassing admission, while TOML field values, ordering and an external lookup request remain dynamic inputs.
/// State: one in-memory TOML observation admitted through the public registry boundary, with no files or processes.
/// Concurrency: none, the admitted registry and lookup requests belong to this test.
#[test]
fn entries_keep_file_order_and_resolve_by_code() {
    let registry = CodeRegistry::parse(two_codes()).expect("well-formed");
    let codes: Vec<&str> = registry
        .entries()
        .iter()
        .map(|e| e.code().as_str())
        .collect();
    assert_eq!(codes, ["E001", "E003"]);

    let empty = SpecErrorCode::parse("E003").expect("well-formed code");
    let entry = registry.resolve(&empty).expect("registered");
    assert_eq!(entry.variant().as_str(), "EmptyString");
    assert_eq!(entry.status(), Status::NotImplemented);
    assert_eq!(entry.kind(), ErrorKind::Invalidity);

    let missing = SpecErrorCode::parse("E999").expect("well-formed code");
    let why = registry.resolve(&missing).expect_err("not registered");
    assert!(why.to_string().contains("E999"), "{why}");
}

// Test concurrency vocabulary-registry-isolation: none, admission consumes one local input.

/// The rule the enum's prose comment could only ask a reader to keep.
/// W601 was renumbered to E756 on 2026-07-16; bringing it back would
/// silently change what the number means in every archived report.
/// Guards: registry admission refuses a retired number and preserves the recorded retirement reason.
/// Kind: policy
/// Not a type: raw TOML can claim a live code whose number also occurs in retirement metadata before registry admission.
/// State: an in-memory TOML observation containing both claims, without files or processes.
/// Concurrency: [vocabulary-registry-isolation]
#[test]
fn a_retired_number_cannot_be_reused() {
    let text = "[[retired]]\ncode = 'W601'\nreason = 'renumbered to E756'\n\
                [[code]]\ncode = 'W601'\nvariant = 'EmptyDependentTier'\n\
                summary = 'Empty dependent tier.'\nkind = 'Invalidity'\n\
                status = 'implemented'\n";
    let why = CodeRegistry::parse(text).expect_err("W601 is retired");
    assert!(
        matches!(why, RegistryError::ReusedRetiredCode { .. }),
        "{why:?}"
    );
    assert!(why.to_string().contains("renumbered to E756"), "{why}");
}

/// A code's letter states its severity: a warning kind under an `E` number,
/// or an error kind under a `W` number, is refused (W601 once fired as an
/// error under a warning number and had to be renumbered to E756).
/// Guards: registry admission refuses a code whose prefix disagrees with its kind, both ways, and
///   admits each kind under its own letter.
/// Kind: policy
/// Not a type: the letter and the kind are two independent fields of an external TOML row; only
///   admission can relate them.
/// State: in-memory TOML rows, without files or processes.
/// Concurrency: [vocabulary-registry-isolation]
#[test]
fn a_code_prefix_must_state_its_kind() {
    let row = |code: &str, kind: &str| {
        format!(
            "[[code]]\ncode = '{code}'\nvariant = 'Probe'\nsummary = 'Probe.'\n\
             kind = '{kind}'\nstatus = 'implemented'\n"
        )
    };
    for (code, kind) in [
        ("E700", "Style"),
        ("E700", "Unmodeled"),
        ("E700", "Deprecation"),
        ("W700", "Invalidity"),
        ("W700", "InternalFailure"),
    ] {
        let why = CodeRegistry::parse(&row(code, kind)).expect_err("letter disagrees with kind");
        assert!(
            matches!(why, RegistryError::PrefixDisagreesWithKind { .. }),
            "{code} {kind}: {why:?}"
        );
        assert!(why.to_string().contains(code), "{why}");
    }
    for (code, kind) in [("E700", "Invalidity"), ("W700", "Style")] {
        assert!(
            CodeRegistry::parse(&row(code, kind)).is_ok(),
            "{code} {kind}"
        );
    }
}

/// Two variants with one identifier do not compile, so the registry
/// refuses them where the message can name both codes rather than letting
/// rustc report a duplicate in generated source.
/// Guards: two raw definitions cannot enter an admitted registry with the same generated identifier.
/// Kind: policy
/// Not a type: each identifier is individually valid, while uniqueness across external TOML rows must be established at admission.
/// State: two in-memory TOML definitions, without generated files or compiler processes.
/// Concurrency: none, one local admission establishes the cross-row relationship.
#[test]
fn two_codes_cannot_share_one_identifier() {
    let text = "[[code]]\ncode = 'E001'\nvariant = 'Same'\nsummary = 'a.'\n\
                kind = 'Invalidity'\nstatus = 'implemented'\n\
                [[code]]\ncode = 'E002'\nvariant = 'Same'\nsummary = 'b.'\n\
                kind = 'Invalidity'\nstatus = 'implemented'\n";
    let why = CodeRegistry::parse(text).expect_err("duplicate identifier");
    assert!(
        matches!(why, RegistryError::DuplicateVariant { .. }),
        "{why:?}"
    );
}

/// Guards: registry admission refuses two raw definitions that claim the same diagnostic code.
/// Kind: policy
/// Not a type: valid code text can repeat across external rows before the registry owns uniqueness evidence.
/// State: two in-memory TOML definitions, without files or processes.
/// Concurrency: [vocabulary-registry-isolation]
#[test]
fn one_code_cannot_be_registered_twice() {
    let text = "[[code]]\ncode = 'E001'\nvariant = 'One'\nsummary = 'a.'\n\
                kind = 'Invalidity'\nstatus = 'implemented'\n\
                [[code]]\ncode = 'E001'\nvariant = 'Two'\nsummary = 'b.'\n\
                kind = 'Invalidity'\nstatus = 'implemented'\n";
    assert!(matches!(
        CodeRegistry::parse(text),
        Err(RegistryError::DuplicateCode { .. })
    ));
}

/// An unknown key is a load error, the property the whole format moved to
/// TOML for. A WIRE-FORMAT property serde owns, so no type of ours deletes
/// this test.
/// Guards: an undeclared TOML field produces a load error that names the field.
/// Kind: wire
/// Not a type: admitted entries have closed fields, while unknown external keys arrive before the private wire representation exists.
/// State: one in-memory TOML observation containing an unknown key, without files or processes.
/// Concurrency: none, decoding is local and synchronous.
#[test]
fn an_unknown_key_is_a_load_error() {
    let text = "[[code]]\ncode = 'E001'\nvariant = 'One'\nsummary = 'a.'\n\
                kind = 'Invalidity'\nstatus = 'implemented'\nseverity = 'high'\n";
    let why = CodeRegistry::parse(text).expect_err("unknown key");
    assert!(why.to_string().contains("severity"), "{why}");
}

/// Rustdoc keeps its paragraph structure, which a one-line rule destroyed.
///
/// The regression this pins is real and was caught by the JSON schema:
/// E311's and E377's multi-paragraph docs were flattened into run-on
/// sentences by a `Summary` type that refused newlines.
/// Guards: rustdoc admission preserves paragraph breaks, normalizes CRLF and refuses whitespace-only input.
/// Kind: wire
/// Not a type: the admitted rustdoc type excludes emptiness, while its constructor must interpret exact external text bytes correctly.
/// State: raw in-memory text observations, without registry, filesystem or process state.
/// Concurrency: none, each constructor call is synchronous.
#[test]
fn rustdoc_keeps_its_paragraphs_and_refuses_emptiness() {
    let doc: Rustdoc = "First line.\n\nSecond paragraph.".parse().expect("valid");
    assert_eq!(
        doc.lines().collect::<Vec<_>>(),
        ["First line.", "", "Second paragraph."],
        "a blank line is a paragraph break, not something to collapse"
    );
    assert_eq!(
        "a\r\nb".parse::<Rustdoc>().expect("valid").as_str(),
        "a\nb",
        "CRLF is normalized, not refused"
    );
    assert!("   ".parse::<Rustdoc>().is_err());
    assert!("\n\n".parse::<Rustdoc>().is_err());
}

/// The identifier rule is narrower than Rust's on purpose: what it admits
/// never needs escaping.
///
/// It deliberately does NOT try to tell an identifier from a code: `E202`
/// satisfies both rules and is a legal variant name. Stopping two codes
/// from compiling to one identifier is
/// [`RegistryError::DuplicateVariant`]'s job, and asking this type to
/// guess intent from spelling would be a second, weaker answer to it.
/// Guards: identifier admission follows the ASCII upper-camel policy and refuses the Self keyword.
/// Kind: policy
/// Not a type: the private admitted identifier excludes malformed values, while raw text must cross its lexical constructor boundary.
/// State: raw in-memory identifier observations, without generated code or compiler processes.
/// Concurrency: none, each admission is synchronous.
#[test]
fn a_variant_name_is_an_upper_camel_ascii_identifier() {
    assert!("MissingFormType".parse::<VariantName>().is_ok());
    assert!("E202".parse::<VariantName>().is_ok(), "a legal identifier");
    assert!("2Missing".parse::<VariantName>().is_err(), "leading digit");
    assert!("missingFormType".parse::<VariantName>().is_err());
    assert!("Missing_Form".parse::<VariantName>().is_err());
    assert!("Missing Form".parse::<VariantName>().is_err());
    assert!("Self".parse::<VariantName>().is_err(), "a keyword");
    assert!("".parse::<VariantName>().is_err());
}

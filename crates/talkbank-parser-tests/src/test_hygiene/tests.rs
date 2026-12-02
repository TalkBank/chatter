//! Source-admission and helper-call boundaries of the hygiene scanner.

use super::{BlankedShape, RelPath, Scanned, SourceFile, blank_literals, calls_helper};

/// Guards: Generic helper-call recognition distinguishes calls from declarations and bare paths.
/// Kind: boundary
/// Not a type: SourceFile observes raw and blanked views together once and tests_in accepts that
///   owner instead of three interchangeable arguments. Scanned consumes into Resolved after helper
///   discovery; BlankedShape fixtures mask their supplied text before calling shape analysis. The
///   supplied nested generic whitespace function-type and misleading-name spellings must produce
///   their exact call/non-call matrix.
/// State: none
/// Concurrency: none
#[test]
fn generic_helper_calls_are_not_function_items_or_declarations() {
    for call in [
        "rejects::<Semantic>(input)",
        "rejects :: < Vec<Option<Semantic>> > (input)",
        "module::rejects::<fn() -> bool>(input)",
        "() { for input in inputs { rejects::<Semantic>(input); } }",
    ] {
        assert!(
            calls_helper(&BlankedShape(blank_literals(call)), "rejects"),
            "{call}"
        );
    }
    for non_call in [
        "rejects::<Semantic>",
        "rejects_more::<Semantic>(input)",
        "not_rejects::<Semantic>(input)",
        "fn rejects<T>(input: T) {}",
        "rejects::<Semantic; unrelated(input)",
    ] {
        assert!(
            !calls_helper(&BlankedShape(blank_literals(non_call)), "rejects"),
            "{non_call}"
        );
    }
}

/// Guards: A method declaration cannot make a compile-only test appear to call an asserting helper.
/// Kind: boundary
/// Not a type: SourceFile observes raw and blanked views together once and tests_in accepts that
///   owner instead of three interchangeable arguments. Scanned consumes into Resolved after helper
///   discovery; BlankedShape fixtures mask their supplied text before calling shape analysis. The
///   supplied raw source fixture must identify only compile_only as vacuous while invokes_helper
///   resolves its actual report call.
/// State: none
/// Concurrency: none
#[test]
fn helper_declaration_is_not_a_call() {
    let original = r#"
        fn report() { panic!("helper failed"); }
        #[test]
        fn compile_only() {
            struct Handler;
            impl Handler { fn report(&self) {} }
        }
        #[test]
        fn invokes_helper() { report (); }
    "#;
    let scan = Scanned {
        files: vec![SourceFile::observe(
            RelPath::parse("example.rs").unwrap(),
            original.to_owned(),
        )],
        unreadable: vec![],
    };
    let found = scan.resolve().vacuous();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].name, "compile_only");
}

/// Guards: Real generic admission helpers retain their failing assertions during source resolution.
/// Kind: contract
/// Not a type: SourceFile observes raw and blanked views together once and tests_in accepts that
///   owner instead of three interchangeable arguments. Scanned consumes into Resolved after helper
///   discovery; BlankedShape fixtures mask their supplied text before calling shape analysis. The
///   embedded derive source must yield no vacuous tests after shared helper discovery consumes the
///   complete source observation.
/// State: none
/// Concurrency: none
#[test]
fn generic_admission_tests_resolve_through_their_real_source() {
    let original = include_str!("../../../talkbank-derive/src/field_plan.rs");
    let scan = Scanned {
        files: vec![SourceFile::observe(
            RelPath::parse("field_plan.rs").unwrap(),
            original.to_owned(),
        )],
        unreadable: vec![],
    };
    let found = scan.resolve().vacuous();
    assert!(
        found.is_empty(),
        "admission helpers contain real assertions"
    );
}

/// Guards: Escaped literal masking preserves positions and helper-call syntax.
/// Kind: boundary
/// Not a type: SourceFile observes raw and blanked views together once and tests_in accepts that
///   owner instead of three interchangeable arguments. Scanned consumes into Resolved after helper
///   discovery; BlankedShape fixtures mask their supplied text before calling shape analysis. The
///   supplied escaped quote/backslash source must keep its length remove escape bytes remain
///   tokenizable and identify the actual generic call.
/// State: none
/// Concurrency: none
#[test]
fn blanking_escaped_literals_preserves_length_and_token_admission() {
    let original = r#"rejects::<Kind>("escaped \"quote\" and \\ backslash");"#;
    let blanked = blank_literals(original);
    assert_eq!(blanked.len(), original.len());
    assert!(!blanked.contains('\\'));
    assert!(blanked.parse::<proc_macro2::TokenStream>().is_ok());
    assert!(calls_helper(&BlankedShape(blanked), "rejects"));
}

//! Native AST content variants the model conversion relies on.

/// Guards: Main-tier grammar constructs an explicit retrace content item.
/// Kind: contract
/// Not a type: Source-bound native entry points issue models after parsing and the generated shared
///   model variants restrict subsequent operations. Cross-backend agreement remains an observed
///   grammar fact. The the the [/] dog line must enter the retrace variant before conversion.
/// State: [re2c-model-study-input]
/// Concurrency: [re2c-model-study-isolation]
#[test]
fn main_tier_retrace_structure() {
    // Verify our parser produces Retrace for "the the [/] dog ."
    let mt = super::ast_main_tier("*CHI:\tthe the [/] dog .\n").unwrap();
    let has_retrace = mt
        .tier_body
        .contents
        .iter()
        .any(|c| matches!(c, crate::ast::ContentItem::Retrace(_)));
    assert!(
        has_retrace,
        "expected Retrace in: {:?}",
        mt.tier_body.contents
    );
}

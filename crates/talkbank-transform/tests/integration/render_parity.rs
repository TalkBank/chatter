// Test code: the panic-family clippy lints are relaxed by policy
// (assertions and fixture unwraps are the testing idiom); the
// workspace [lints] table holds production code to deny.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::todo,
    clippy::unimplemented
)]

//! Cross-surface error-rendering parity.
//!
use talkbank_model::{ParseError, SourceName, enhance_errors_with_source};
use talkbank_transform::{render_text_and_ansi_diagnostics, render_text_diagnostics};

// Test state talkbank-transform-render-parity-state: supplied Unicode source and diagnostics.

// Test concurrency talkbank-transform-render-parity-isolation: all diagnostic projections and
// rendered output are owned by their test. No shared caches or terminal process state.

/// A boundary producer fault is not malformed CHAT. Every rendering entrypoint
/// must retain the finding without fabricating a caret, EOF location or verdict.
/// Guards: Invalid source coordinates cannot produce a guessed position.
/// Kind: boundary
/// Not a type: SourceDiagnostic retains an admitted source-coordinate observation or an explicit
///   context refusal. The raw diagnostic remains available for refusal rendering; presentation
///   modes select actual output policy without manufacturing location authority. The supplied
///   split-UTF8 span, stale line and oversized label must retain the original finding while
///   all renderers report unavailable context and omit invented location strings.
/// State: [talkbank-transform-render-parity-state]
/// Concurrency: [talkbank-transform-render-parity-isolation]
#[test]
fn invalid_source_context_never_falls_back_to_a_guessed_location() {
    use talkbank_model::{DiagnosticLocation, ErrorCode, ErrorLabel, Span};
    let source = "é🙂";
    let raw = ParseError::build(ErrorCode::UnparsableContent)
        .location(DiagnosticLocation::known_at(
            Span::new(1, 4),
            talkbank_model::LineColumn::one_based(99, 88).expect("one-based position"),
        ))
        .message("original finding")
        .label(ErrorLabel::new(Span::new(0, 100), "original label"))
        .finish();
    let observed = std::slice::from_ref(&raw);
    let name = SourceName::new("fallback.cha");
    let console =
        render_text_diagnostics(enhance_errors_with_source(observed, source, name.clone()))
            .next()
            .expect("console renders the finding");
    let report =
        render_text_and_ansi_diagnostics(enhance_errors_with_source(observed, source, name))
            .next()
            .expect("desktop renders the finding");
    assert_eq!(report.error.original(), &raw);
    assert!(report.error.location().is_err());
    assert_eq!(report.text, console);
    for text in [&report.text, &report.ansi] {
        assert!(text.contains("E316") && text.contains("original finding"));
        assert!(text.contains("source context unavailable"));
        assert!(!text.contains("input:") && !text.contains("fallback.cha:"));
        assert!(!text.contains("line 99"));
    }
}

/// Guards: An E705 snippet spans the main tier and its %mor tier, each
///   written `<tier>:<tab>`, and the rendered snippet shows both tiers'
///   content at the same column and names the file it came from (before
///   2026-12-10 the second tier drifted one column, because the tab stop
///   counted the whole window, and every snippet said `input`).
/// Kind: transcript
/// Not a type: The tab rule is a property of the display projection's
///   algorithm on real tab bytes, and the column is measured in miette's
///   output, the text people read; the name is the caller's choice of words.
/// State: [talkbank-transform-render-parity-state]
/// Concurrency: [talkbank-transform-render-parity-isolation]
#[test]
fn alignment_snippet_keeps_tiers_aligned_and_names_its_file() {
    use talkbank_model::ParseValidateOptions;
    use talkbank_transform::parse_and_validate;

    let source = include_str!("../../../../spec/rules/E705/one-mor-item-missing.cha");
    let failure = parse_and_validate(source, ParseValidateOptions::default().with_validation())
        .expect_err("the authored example is invalid");
    let findings = failure.diagnostics().expect("transcript diagnostics");
    assert!(
        findings
            .iter()
            .any(|finding| finding.code.as_str() == "E705")
    );
    let name = SourceName::new("one-mor-item-missing.cha");
    let rendered: Vec<_> =
        render_text_and_ansi_diagnostics(enhance_errors_with_source(findings, source, name))
            .filter(|report| report.error.original().code.as_str() == "E705")
            .collect();
    assert_eq!(rendered.len(), 1);
    let text = &rendered[0].text;
    assert!(text.contains("one-mor-item-missing.cha:6:1"), "{text}");
    let column_after = |tier: &str| {
        let line = text
            .lines()
            .find(|line| line.contains(tier))
            .unwrap_or_else(|| panic!("{tier} in {text}"));
        let tier_at = line.find(tier).expect("tier");
        let content = &line[tier_at + tier.len()..];
        tier_at + tier.len() + (content.len() - content.trim_start().len())
    };
    assert_eq!(column_after("*CHI:"), column_after("%mor:"), "{text}");
}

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
use talkbank_model::{ParseError, SourceIndex, enhance_errors_with_index};
use talkbank_transform::{render_text_and_ansi_diagnostics, render_text_diagnostics};

// Test state talkbank-transform-render-parity-state: supplied Unicode source and diagnostics.

// Test concurrency talkbank-transform-render-parity-isolation: all diagnostic projections and
// rendered output are owned by their test. No shared caches or terminal process state.

/// A boundary producer fault is not malformed CHAT. Every rendering entrypoint
/// must retain the finding without fabricating a caret, EOF location or verdict.
/// Guards: Invalid source coordinates cannot revive stale snippets names or guessed positions.
/// Kind: boundary
/// Not a type: SourceDiagnostic retains an admitted source-coordinate observation or an explicit
///   context refusal. The raw diagnostic remains available for refusal rendering; presentation
///   modes select actual output policy without manufacturing location authority. The supplied
///   split-UTF8 span stale line/snippet and oversized label must retain the original finding while
///   all renderers report unavailable context and omit invented location strings.
/// State: [talkbank-transform-render-parity-state]
/// Concurrency: [talkbank-transform-render-parity-isolation]
#[test]
fn invalid_source_context_never_falls_back_to_a_guessed_location() {
    use talkbank_model::{DiagnosticLocation, ErrorCode, ErrorContext, ErrorLabel, Span};
    let source = "é🙂";
    let raw = ParseError::build(ErrorCode::UnparsableContent)
        .location(DiagnosticLocation::known_at(
            Span::new(1, 4),
            talkbank_model::LineColumn::one_based(99, 88).expect("one-based position"),
        ))
        .message("original finding")
        .context(ErrorContext::new("stale snippet", Span::new(0, 5), "stale"))
        .label(ErrorLabel::new(Span::new(0, 100), "original label"))
        .finish();
    let observed = std::slice::from_ref(&raw);
    let index = SourceIndex::new(source);
    let console = render_text_diagnostics(enhance_errors_with_index(observed, &index))
        .next()
        .expect("console renders the finding");
    let report = render_text_and_ansi_diagnostics(enhance_errors_with_index(observed, &index))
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

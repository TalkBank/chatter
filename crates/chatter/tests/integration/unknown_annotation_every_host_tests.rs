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

//! CLI rendering of an unknown annotation on a replaced word.
//!
//! The source-only host matrix belongs to the parser conformance suite. This
//! journey checks how each backend's single refusal reaches the executable.

use crate::common::{CliHarness, combined_output, write_fixture};
use talkbank_parser_tests::test_error::TestError;

/// Canonical complete header and closing region surround each controlled speech edit.
const CANONICAL: &str = include_str!("../../../../corpus/reference/core/basic-conversation.cha");
fn source(body: &str) -> String {
    let start = CANONICAL.find("*CHI:\t").expect("canonical speech region");
    let end = CANONICAL.rfind("@End").expect("canonical closing region");
    format!(
        "{}*CHI:\t{body}\n{}",
        &CANONICAL[..start],
        &CANONICAL[end..]
    )
}

#[derive(Clone, Copy)]
enum Backend {
    TreeSitter,
    Re2c,
}
impl Backend {
    fn argument(self) -> &'static str {
        match self {
            Self::TreeSitter => "tree-sitter",
            Self::Re2c => "re2c",
        }
    }

    /// The one refusal this backend gives the unknown marker: Tree-sitter's
    /// grammar reads it as an unknown bracketed code (E207, 2026-12-10);
    /// re2c refuses the stretch as unreadable content (E316).
    fn refusal(self) -> &'static str {
        match self {
            Self::TreeSitter => "error[E207]",
            Self::Re2c => "error[E316]",
        }
    }
}
const BACKENDS: &[Backend] = &[Backend::TreeSitter, Backend::Re2c];

/// A REPLACED word's unknown annotation is reported ONCE, not twice.
///
/// The adversarial case the author of the fix above did not enumerate, and it
/// was a regression: `dog [: cat] [@ xyz] .` reported ONE E321 under
/// `--parser re2c` at v0.15.0 and TWO E207 after the fix, because the model
/// grew a second emitter without the first being removed.
/// `ReplacedWordAnnotations` has its own `Validate` impl that reports the same
/// annotations the new tier traversal reports, and the two carry different
/// spans, so nothing downstream collapses them.
///
/// The count is the assertion. A test that only checked "E207 is present"
/// passes in both the correct and the doubled world, which is precisely how
/// this shipped.
/// Guards: A replaced-word unknown marker renders exactly one backend-specific refusal
/// Kind: contract
/// Not a type: CliHarness owns isolated child-only home and cache roots. Public argument parsing
///   and source admission establish typed command and transcript capabilities. Native outcomes must
///   still be observed at the actual filesystem process descriptor or OS boundary. Backend is a
///   closed enum carrying its actual argument and its refusal code. Two native CLI runs must each
///   emit exactly one refusal for the replacement source.
/// State: [cli-harness-private-files]
/// Concurrency: [cli-harness-children]
#[test]
fn a_replaced_words_unknown_annotation_is_reported_once() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let source = source("dog [: cat] [@ xyz] .");
    let path = write_fixture(harness.home_dir(), "replaced.cha", &source)?;

    for &backend in BACKENDS {
        let output =
            harness.run_validate(&path, &["--parser", backend.argument(), "--refresh-cache"])?;
        let rendered = combined_output(&output);
        // Neither backend may duplicate its finding.
        let diagnostic = backend.refusal();
        let backend = backend.argument();
        assert!(!output.status.success(), "{rendered}");
        let count = rendered.matches(diagnostic).count();
        assert_eq!(
            count, 1,
            "{backend}: expected exactly one {diagnostic} for one unknown annotation, got {count}.\n{rendered}"
        );
    }
    Ok(())
}

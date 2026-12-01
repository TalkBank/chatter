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

//! AppleDouble sidecar files (`._name.cha`, created by macOS on non-HFS volumes
//! such as USB drives and network shares) must never be discovered as CHAT
//! transcripts by directory-walking commands. The skip is by NAME (`._` prefix),
//! independent of the file's content, so these tests give the sidecar valid CHAT
//! content: a content-based skip would let it through, only a name-based skip
//! catches it.

use std::fs;
use talkbank_parser_tests::test_error::TestError;
use tempfile::tempdir;

const VALID_CHAT: &str = include_str!("../../../../corpus/reference/core/basic-conversation.cha");

// Test state cli-harness-private-files: each invocation owns a CliHarness (private home and cache)
// and a private filesystem population for its input and cache effects. Child-only environment and
// cwd prevent process-global mutation. The child's stdout, stderr, exit status and file bytes are
// what is measured.

// Test concurrency cli-harness-children: every child process and mutable resource belongs to one
// invocation, through CliHarness; environment and cwd settings are made on that child only.

/// `chatter to-json <dir>` must skip `._*.cha` AppleDouble sidecars: the real
/// file converts, the sidecar produces no output even though its content parses.
/// Guards: Directory conversion skips AppleDouble names even when both files contain valid CHAT
/// Kind: journey
/// Not a type: CliHarness owns isolated child-only home and cache roots. Public argument parsing
///   and source admission establish typed command and transcript capabilities. Native outcomes must
///   still be observed at the actual filesystem process descriptor or OS boundary. Two equal
///   canonical byte sequences under good.cha and ._good.cha require actual discovery and
///   output-file observations to establish the filename exclusion.
/// State: [cli-harness-private-files]
/// Concurrency: [cli-harness-children]
#[test]
fn to_json_skips_appledouble_sidecar() -> Result<(), TestError> {
    let dir = tempdir()?;
    let out = tempdir()?;
    fs::write(dir.path().join("good.cha"), VALID_CHAT)?;
    fs::write(dir.path().join("._good.cha"), VALID_CHAT)?;

    let harness = crate::common::CliHarness::new()?;
    harness
        .chatter_cmd()
        .args(["convert", "to-json"])
        .arg(dir.path())
        .arg("--output-dir")
        .arg(out.path())
        .assert()
        .success();

    assert!(
        out.path().join("good.json").exists(),
        "the real transcript should convert"
    );
    assert!(
        !out.path().join("._good.json").exists(),
        "the AppleDouble sidecar must be skipped, not converted"
    );
    Ok(())
}

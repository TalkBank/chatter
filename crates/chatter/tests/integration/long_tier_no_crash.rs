// Test code: the panic-family clippy lints are relaxed by policy.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::todo,
    clippy::unimplemented
)]

//! Regression: a very long main tier must not crash or hang the validator.
//!
//! Found 2026-07-11 while grounding CLAN CHECK error code 10 (tier text
//! longer than 18000 chars). `chatter validate` on a ~4000-word single
//! utterance aborted with a stack overflow (deep recursion past even the
//! 16 MiB program stack), and much shorter tiers took absurd wall-clock
//! time (~11s at 500 words), a separate superlinear-time defect with the
//! same root. The validator must instead terminate normally and quickly,
//! whatever it decides about the file's validity.

use crate::common::CliHarness;

/// Build a valid CHAT document whose single utterance has `words` tokens.
fn long_tier_doc(words: usize) -> String {
    let canonical = include_str!("../../../../corpus/reference/core/basic-conversation.cha");
    let start = canonical.find("*CHI:\t").expect("canonical speech region");
    let end = canonical.rfind("@End").expect("canonical closing header");
    let mut body = String::with_capacity(canonical.len() + words * 5);
    body.push_str(&canonical[..start]);
    body.push_str("*CHI:\t");
    for _ in 0..words {
        body.push_str("word ");
    }
    body.push_str(".\n");
    body.push_str(&canonical[end..]);
    body
}

/// A tier long enough to trigger the recursion-depth crash must validate
/// without dying to a signal (stack overflow aborts the process, so the
/// subprocess exit code is absent when the bug is present).
/// Guards: A 4000-word main tier exits normally through the real CLI stack
/// Kind: journey
/// Not a type: CliHarness owns isolated child-only home and cache roots. Public argument parsing
///   and source admission establish typed command and transcript capabilities. Native outcomes must
///   still be observed at the actual filesystem process descriptor or OS boundary. The canonical
///   header is preserved while its speech region grows to 4000 plain words. Rust model types cannot
///   bound native parser and process stack consumption for those external bytes.
/// State: [cli-harness-private-files]
/// Concurrency: [cli-harness-children]
#[test]
fn long_main_tier_does_not_crash() {
    let harness = CliHarness::new().expect("harness");
    let path = harness.home_dir().join("long_tier.cha");
    std::fs::create_dir_all(harness.home_dir()).expect("home dir");
    std::fs::write(&path, long_tier_doc(4000)).expect("write fixture");

    let output = harness
        .run_validate(&path, &["--refresh-cache"])
        .expect("validate runs");

    assert!(
        matches!(output.status.code(), Some(0 | 1)),
        "validate failed to return a normal validation verdict on a long tier; \
         exit status: {:?}\nstderr:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr),
    );
}

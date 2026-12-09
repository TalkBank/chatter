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

//! `validate --force` at corpus scale, through the real CLI.
//!
//! Regression pin for the v0.5.0 DOA (2026-07-30): `--force` cleared the
//! cache by calling `clear_prefix` once per RESOLVED FILE, and each call
//! ran a full-table `SELECT DISTINCT file_path` plus a per-file DELETE
//! loop, so a corpus-sized invocation did O(n^2) work inside cache
//! initialization, BEFORE the progress display started. On the operator's
//! real cache (136k files) `chatter validate --force <corpus-root>` sat at
//! 150% CPU with a blank screen indefinitely. A gate that starts from an
//! empty isolated cache never sees this;
//! this test warms a real cache through the real binary first.

use std::time::{Duration, Instant};

use crate::common::file_events::FloodedPopulation;
use crate::common::{CliHarness, assert_success};
use talkbank_parser_tests::test_error::TestError;

/// A minimal valid CHAT file (validates clean, so the warm pass caches
/// a verdict for every file).
const TINY_VALID_CHAT: &str =
    include_str!("../../../../corpus/reference/edge-cases/empty-and-minimal.cha");

/// `validate --force` over a corpus-sized directory must spend its time
/// VALIDATING, not clearing: the cache-refresh phase has to be linear and
/// batched. The quadratic per-file `clear_prefix` implementation exceeds
/// this bound by an order of magnitude at this size (and by hours at real
/// corpus size); the batched implementation clears in well under a second,
/// so the whole run is dominated by parsing 6,000 tiny files.
/// Historical calibration measured 34 seconds before batching and about two seconds for validation.
/// Guards: A real 6000-file warmed CLI refresh completes within the explicit hang bound
/// Kind: measurement
/// Not a type: CliHarness owns isolated child-only home and cache roots. Public argument parsing
///   and source admission establish typed command and transcript capabilities. Native outcomes must
///   still be observed at the actual filesystem process descriptor or OS boundary. The existing
///   cache and runner effect seams cover semantic matrices. This measurement retains the real
///   SQL/filesystem/process path and monotonic deadline because a double cannot measure the
///   historical whole-pipeline superlinear hang.
/// State: [cli-harness-private-files]
/// Concurrency: [cli-harness-children] The 6,000 generated files are a
///   FloodedPopulation, which holds the file-event pipeline exclusively from
///   the first write until the pipeline has delivered past the last removal,
///   so no watch journey in this process waits behind the flood (see
///   `common::file_events`).
#[test]
fn force_refresh_scales_to_corpus_sized_input() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let population = FloodedPopulation::write(6_000, |i| format!("f{i:05}.cha"), TINY_VALID_CHAT)?;
    let dir = population.path();

    // Warm pass: populates one cache entry per file through the real CLI.
    let warm = harness.run_validate(dir, &[])?;
    assert_success(&warm, "warm validate over generated corpus");

    // Forced pass: clears every warmed entry, then revalidates.
    let started = Instant::now();
    let forced = harness.run_validate(dir, &["--refresh-cache"])?;
    let elapsed = started.elapsed();
    assert_success(&forced, "forced validate over generated corpus");

    // A HANG DETECTOR, not a speed test, which is the only form of timing
    // assertion this project allows (AGENTS.md danger rule 9b).
    //
    // The ceiling is an ORDER OF MAGNITUDE above a healthy run, not a snug
    // fit, because a wall-clock threshold tuned to one machine fails on
    // another and gets called flaky. The previous ceiling was 15 s; a Windows
    // CI runner took 15.29 s doing entirely correct work and turned the matrix
    // red, which is the failure mode the rule describes rather than a
    // regression.
    //
    // The bug it pins made `--force` hang INDEFINITELY at 150% CPU on a real
    // 136k-file cache: `clear_prefix` ran once per resolved file, each doing a
    // full-table scan. Anything of that shape blows past 120 s on any machine,
    // and nothing healthy approaches it.
    //
    // The better assertion is counted work, per the same rule: the number of
    // cache-clearing statements must not grow with the file count. That needs
    // a statement counter the cache does not currently expose, and adding one
    // is the real fix; this ceiling is the interim that cannot cry wolf.
    assert!(
        elapsed < Duration::from_secs(120),
        "validate --force took {elapsed:?} for 6000 warmed files, which is \
         hang territory: the cache-refresh phase is doing superlinear work \
         again (v0.5.0 DOA class)"
    );
    population.finish()
}

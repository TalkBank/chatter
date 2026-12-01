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

//! Native reference-corpus contracts in the shared integration binary.

// `bootstrap_reference_corpus` owns the included reference module.

// This file IS the `generated` module of the integration binary, so the
// included tests land directly in it; an inner `mod generated` would only
// produce `generated::generated::`.
include!("./generated/reference_corpus.rs");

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
//! Test module for parser suite in `talkbank-chat`.
//!
//! These tests document expected behavior and regressions.
//!
//! # Module layout
//!
//! | Module | Purpose |
//! |--------|---------|
//! | [`observation`] | Source-bound clean fragment admission and nonempty golden inputs |
//! | [`header_roundtrip`] | Reference-corpus whole-file vs `parse_header()` parity |
//! | [`dependent_tier_roundtrip`] | Reference-corpus whole-file vs dependent-tier fragment parity |
//! | [`word_tests`] | Golden word roundtrip tests |
//! | [`snapshot_tests`] | Insta snapshot tests for words, %mor, and utterances |
//! | [`tier_roundtrip`] | Golden tier roundtrip: main, %mor, %gra |
//! | [`tier_roundtrip_extra`] | Golden tier roundtrip: %pho, %sin |
//! | [`tier_roundtrip_text`] | Golden tier roundtrip: %wor, %com |

mod dependent_tier_roundtrip;
mod header_roundtrip;
mod main_and_utterance_roundtrip;
mod observation;
mod snapshot_tests;
mod tier_roundtrip;
mod tier_roundtrip_extra;
mod tier_roundtrip_text;
mod word_tests;

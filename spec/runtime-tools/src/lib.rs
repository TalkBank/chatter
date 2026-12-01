//! Runtime-aware specification tooling.
//!
//! This crate contains post-generation tooling that needs the live Rust
//! parser/model crates. These tools are intentionally separate from
//! `spec/tools`, which should stay usable without pulling runtime parser/model
//! dependencies into ordinary spec generation workflows.
//!
//! `just --list` names this crate's binaries with the question each answers.
//! A list here would be a seventh copy: an earlier revision of this doc named
//! three of the five, and its replacement opened "all FIVE of them", which is a
//! count beside the list it counts.
//!
//! The one thing worth saying here, because it is about the CRATE and not the
//! list: a tool belongs here when it needs the LIVE parser or model, or when
//! it writes the combined artifact registry, which must be built after the
//! model sources it checks. A tool that needs neither belongs in
//! `spec/tools`. `ca_census` is the least obvious
//! member: a per-mark attestation census for Conversation Analysis notation,
//! the one region of CHAT chatter has never specified, reading meaning only
//! from the typed AST.

pub mod artifacts;
pub mod mutation;

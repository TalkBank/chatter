#![warn(missing_docs)]
// Test code is exempt from this crate's `deny`-level panic lints.
// The non-test surface was audited 2026-04-29 (see
// `docs/panic-audit/talkbank-lsp.md`); test code keeps panic
// discipline relaxed because assertion macros panic by design and
// fixture `unwrap()` is the standard Rust testing idiom. Without
// this `cfg_attr(test, ...)` allow, the crate's `deny` lints would
// fire on test code that has no production analogue.
#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::unreachable,
        clippy::todo,
        clippy::unimplemented
    )
)]
//! TalkBank LSP, Language Server Protocol implementation for CHAT format.
//!
//! This crate provides the core logic behind the standalone `talkbank-lsp`
//! binary: incremental tree-sitter parsing, real-time validation diagnostics,
//! hover information (alignment timing, speaker details), completions, code
//! actions, and semantic token highlighting.
//!
//! The library is split into public modules so that integration tests can
//! exercise individual subsystems without going through the full LSP wire
//! protocol. The reusable stdio server entrypoint exposed here is what powers
//! the `talkbank-lsp` binary (see `src/bin/talkbank-lsp.rs`).
//!
//! # Start here
//!
//! - [`run_stdio_server`] and [`serve_stdio`] are the reusable entry points for
//!   embedding or launching the server
//! - [`backend`] owns the LSP backend implementation and request handling
//! - [`alignment`] exposes LSP-facing alignment helpers built on
//!   `talkbank-model`
//! - [`semantic_tokens`] and [`highlight`] own editor-presentation surfaces
//!
//! Most consumers should treat this crate as an application/integration surface
//! rather than a broad public framework: reuse the stdio entry points or test
//! targeted subsystems, but avoid depending on internal module structure unless
//! you are working inside this repo's editor stack.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#File_Format>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Headers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

pub mod alignment;
pub mod backend;
mod editor_target;
pub mod graph;
pub mod highlight;
pub mod semantic_tokens;
pub mod snapshot;
mod stdio;

#[cfg(test)]
mod test_fixtures;

/// Serve the TalkBank language server over standard input/output inside the
/// current Tokio runtime.
///
/// Returns on LSP `exit` without requiring EOF. The caller owns runtime teardown;
/// Tokio's uncancellable stdin read must not be joined when exiting the process.
/// Use [`run_stdio_server`] for the standalone process lifecycle.
pub async fn serve_stdio() {
    let _ = stdio::serve().await;
}

/// Create a Tokio runtime and serve the TalkBank language server over stdio.
///
/// This is the reusable entrypoint for the standalone `talkbank-lsp` binary.
pub fn run_stdio_server() -> std::io::Result<()> {
    run_stdio_server_with(|builder| builder)
}

/// Run a composed server with downstream typed JSON-RPC methods.
///
/// The builder is consumed once. Transport shutdown and runtime teardown use
/// the same lifecycle as the standalone server.
pub fn run_stdio_server_with(
    configure: impl FnOnce(
        tower_lsp::LspServiceBuilder<backend::Backend>,
    ) -> tower_lsp::LspServiceBuilder<backend::Backend>,
) -> std::io::Result<()> {
    let runtime = tokio::runtime::Runtime::new()?;
    let result = runtime.block_on(stdio::serve_with(configure));
    // Tokio stdin uses an uncancellable blocking read. At this process entry
    // point, the LSP lifecycle has ended; waiting for that read would deadlock
    // editors that retain their pipe until the child exits. Async tasks are
    // cancelled, and the process reclaims the remaining blocking input thread.
    runtime.shutdown_background();
    result
}

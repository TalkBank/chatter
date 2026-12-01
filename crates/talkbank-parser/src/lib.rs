#![deny(missing_docs)]
// Test code is exempt from this crate's `deny`-level panic lints,
// see `docs/panic-audit/talkbank-parser.md`.
#![cfg_attr(docsrs, feature(doc_cfg, doc_auto_cfg))]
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
//! Tree-sitter parser for TalkBank CHAT.
//!
//! Create a [`TreeSitterParser`] once, then reuse it for all parsing in that
//! scope. The parser handle owns an internal tree-sitter buffer that is reused
//! across calls, creating a new parser per call wastes that allocation.
//!
//! **Do not create a parser per file or per word.** Create one at the top of
//! your entry point (CLI main, server request handler, test function) and pass
//! `&TreeSitterParser` to everything that needs parsing.
//!
//! # Start here
//!
//! - [`TreeSitterParser`] is the main entry point for full-file parsing
//! - `talkbank_model::ChatParser::parse_dependent_tier` is the narrow route for dependent-tier-only parsing
//!
//! If you want the standard parse-then-validate pipeline rather than raw parsing,
//! use `talkbank-transform`'s `parse_and_validate*` helpers on top of this crate.
//!
//! # Example
//!
//! ```rust
//! use talkbank_parser::{ParseProduct, TreeSitterParser};
//!
//! let parser = TreeSitterParser::new().expect("grammar loads");
//!
//! // Reuse the same parser for multiple files. `parse_chat_file` returns a
//! // `ParseProduct`, never a bare `Result`: a document that built a model
//! // always hands the model back, even when it also carries diagnostics.
//! for source in [
//!     "@UTF8\n@Begin\n*CHI:\thello .\n@End\n",
//!     "@UTF8\n@Begin\n*MOT:\thi .\n@End\n",
//! ] {
//!     match parser.parse_chat_file(source) {
//!         ParseProduct::Built { file, diagnostics } => {
//!             // Retain both: building a model does not establish validity.
//!             assert_eq!(file.utterances().count(), 1);
//!             assert!(diagnostics.is_empty());
//!         }
//!         ParseProduct::Unbuildable { diagnostics } => {
//!             return Err(talkbank_model::ParseErrors::from(diagnostics));
//!         }
//!     }
//! }
//! # Ok::<(), talkbank_model::ParseErrors>(())
//! ```
//!
//! # Thread Safety
//!
//! `TreeSitterParser` uses `RefCell` internally and is `!Send + !Sync`.
//! For multi-threaded work, create one parser per thread.
//!
//! CHAT reference anchors:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Headers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

// Test state tree-sitter-owned-memory: A native grammar parses test-owned
// source bytes to observe actual CST recovery, typed lowering or diagnostic
// source positions. The tests own their in-memory inputs and need no files.

// Test state native-tree-identity: The compiled grammar parses test-owned CHAT
// bytes, including embedded specimens. Local collectors observe native tree
// identity, source ranges, typed lowering or producer findings.

// Test concurrency native-tree-isolation: Each test owns its parser, native trees
// and diagnostics. Multiple parses share only immutable input bytes.

pub(crate) mod error {
    pub use talkbank_model::*;
}

pub(crate) mod model {
    pub use talkbank_model::model::*;
}

#[cfg(test)]
pub(crate) mod validation {
    pub use talkbank_model::validation::*;
}

/// Source-bound Tree-sitter views and concrete kind classifiers for CHAT.
///
/// The module states this grammar only; the grammar-independent runtime it
/// re-exports is the vendored `tsgu-runtime` crate. Regenerate it with
/// `just traversal-gen`, which needs the producer tool built from the clean
/// checkout `TSGU_DIR` selects at the commit in `tsgu-revision`; the module
/// records that commit as `PRODUCER_REVISION`.
///
/// Its bytes are the generator's alone (it prints one token stream), so the
/// module is exempt from this workspace's formatter.
#[allow(missing_docs, rustdoc::broken_intra_doc_links)]
#[rustfmt::skip]
pub mod generated_views;

/// Node type string constants from tree-sitter-talkbank grammar.
pub mod node_types;

/// Token parsing for coarsened grammar tokens (language codes, annotations, etc.).
pub mod tokens;

/// The parser's public API: the backend behind `talkbank_model::ChatParser`
/// and incremental reparsing.
pub mod api;
/// Internal parser implementation modules.
pub(crate) mod parser;

pub use parser::chat_file_parser::chat_file::replacement::{
    AdmittedDisposition, AdmittedPreservation, AdmittedReplacement, AdmittedTimingRegeneration,
    RemovalCause, RemovedTier, ReplacementFailure, ReplacementTiers, WordTimingAdmission,
    WordTimingPlan,
};
/// Main parser type, initialization error, and the strict whole-file parse
/// product type.
pub use parser::document_root::DocumentRoot;
pub use parser::typed_cst::{BoundKind, CstFailure};
pub use parser::{ParseProduct, ParserInitError, ParserSeed, TreeSitterParser};
/// The error type (and its `Result` alias) that every public
/// `TreeSitterParser::parse_*` method returns. Re-exported from
/// `talkbank-model` so a crate depending only on `talkbank-parser` can name
/// the error of a method it calls without adding a separate `talkbank-model`
/// dependency (BUG-3, 2026-07-08: a public method's error type must be
/// nameable from this crate's own root).
pub use talkbank_model::{FragmentSemanticContext, ParseErrors, ParseResult};

pub use parser::chat_file_parser::chat_file::revision::{
    ParsedRevision, RefusedRevision, RevisionLowering,
};

/// Build-time fingerprint of the grammar crate's own sources (`grammar.js`
/// and the generated `src/parser.c`), re-exported from
/// [`tree_sitter_talkbank::GRAMMAR_FINGERPRINT`] so a caller that already
/// depends on `talkbank-parser` (the CLI does) can read it without adding a
/// direct dependency on the grammar crate merely for this constant.
///
/// A grammar change alters what parses, which alters what validates, so this
/// value is what a cache-versioning caller folds into
/// `talkbank_cache::RulesVersion::current_with_config`'s mandatory
/// `parser_fingerprint` parameter (via `talkbank-transform`'s re-export, for
/// callers that depend on `talkbank-transform` rather than this crate
/// directly).
pub use tree_sitter_talkbank::GRAMMAR_FINGERPRINT;

/// Compiles this crate's README so its examples cannot rot.
///
/// `#[cfg(doctest)]`, so the README is not duplicated into the rendered crate
/// docs; it exists only to make `cargo test --doc` typecheck every ```rust
/// block in it. Until 2026-08-27 no crate here did this and every README
/// example in the workspace was unchecked prose; see `talkbank-transform` for
/// the one that was already wrong.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;

/// Build-time fingerprint of this crate's own complete source tree.
/// Includes parser recovery and conversion code; re2c also includes its
/// authored and vendored lexer. No sibling checkout is read at build time.
pub const SOURCE_FINGERPRINT: &str = env!("TALKBANK_PARSER_SOURCE_FINGERPRINT");

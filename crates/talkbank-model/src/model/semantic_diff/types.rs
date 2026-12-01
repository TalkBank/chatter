//! Core types for semantic diff reporting.
//!
//! Semantic diffs compare parsed/serialized structures that represent CHAT files.
//! These types intentionally stay model-agnostic so derive-generated and manual
//! diff implementations can share one report vocabulary.
//!
//! Reference: <https://talkbank.org/0info/manuals/CHAT.html#File_Format>

use crate::Location;

/// Default maximum number of differences to collect before truncating.
///
/// This default keeps failure output readable while still surfacing enough
/// context to diagnose the first meaningful divergence.
pub const DEFAULT_MAX_DIFFS: usize = 20;

/// Kind of semantic difference between two values.
///
/// These categories are intentionally coarse and stable so callers can reason
/// about regressions without depending on model-specific internals.
///
/// Reference: <https://talkbank.org/0info/manuals/CHAT.html#File_Format>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[talkbank_derive::chat_model(infrastructure)]
pub enum SemanticDiffKind {
    /// Values at the same path differ.
    ValueMismatch,
    /// Collections differ in length.
    LengthMismatch,
    /// Key present on the left but absent on the right.
    MissingKey,
    /// Key present on the right but absent on the left.
    ExtraKey,
    /// Enum variants differ.
    VariantMismatch,
}

impl SemanticDiffKind {
    /// Returns the diff kind as a `snake_case` string.
    ///
    /// These stable string keys are used in reports and logs, so callers can
    /// rely on them for text-based diagnostics and snapshot tests.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ValueMismatch => "value_mismatch",
            Self::LengthMismatch => "length_mismatch",
            Self::MissingKey => "missing_key",
            Self::ExtraKey => "extra_key",
            Self::VariantMismatch => "variant_mismatch",
        }
    }
}

/// A single semantic difference between two values.
///
/// Each record captures both structural location (`path`) and value-level
/// context (`left`/`right`), plus optional source span metadata.
///
/// Reference: <https://talkbank.org/0info/manuals/CHAT.html#File_Format>
#[derive(Debug, Clone)]
#[talkbank_derive::chat_model(infrastructure)]
pub struct SemanticDifference {
    /// Dot-separated path to the differing field (e.g., `lines[0].utterance.main`).
    pub path: String,
    /// What kind of difference was found.
    pub kind: SemanticDiffKind,
    /// String representation of the left (original) value.
    pub left: String,
    /// String representation of the right (compared) value.
    pub right: String,
    /// Source location of the differing node, when a located node encloses it.
    pub location: Location,
}

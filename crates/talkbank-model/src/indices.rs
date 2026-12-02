//! Domain-specific index newtypes used by higher-level CHAT processing passes.
//!
//! These are intentionally simple wrappers over `usize` so callers do not mix
//! utterance positions with per-utterance word positions.

/// Index of an utterance among utterances in one CHAT file, 0-based.
///
/// Serialized as the bare number.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, schemars::JsonSchema,
)]
#[serde(transparent)]
pub struct UtteranceIdx(usize);

impl UtteranceIdx {
    /// Wraps a 0-based utterance index.
    ///
    /// Tags the position's domain; every `usize` is representable. This does
    /// not establish bounds or bind the position to a particular source.
    /// The consumer must admit it against the sequence being indexed.
    #[must_use]
    pub const fn new(index: usize) -> Self {
        Self(index)
    }

    /// Returns the wrapped raw index value.
    #[must_use]
    pub const fn raw(self) -> usize {
        self.0
    }
}

impl std::fmt::Display for UtteranceIdx {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Index of a word within one extracted utterance domain, 0-based.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WordIdx(usize);

impl WordIdx {
    /// Wraps a 0-based word index.
    ///
    /// Tags the position's domain; every `usize` is representable. This does
    /// not establish bounds or bind the position to a particular source.
    /// The consumer must admit it against the sequence being indexed.
    #[must_use]
    pub const fn new(index: usize) -> Self {
        Self(index)
    }

    /// Returns the wrapped raw index value.
    #[must_use]
    pub const fn raw(self) -> usize {
        self.0
    }
}

impl std::fmt::Display for WordIdx {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

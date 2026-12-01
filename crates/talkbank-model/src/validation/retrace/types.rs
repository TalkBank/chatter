//! Data structures for retrace validation.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Group_Scopes>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Retracing_Scope>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>

/// Classification of leaf content in utterance structure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeafKind {
    /// Real utterance content (word, event, pause, etc.)
    RealContent,
    /// Non-real content (annotations, freecodes, etc.)
    NonRealContent,
    /// Terminator (final punctuation)
    Terminator,
}

/// Record of a retrace marker found during collection.
#[derive(Clone, Copy, Debug)]
pub struct RetraceCheck {
    /// Where E370 reports: the marker's own bytes when the parser recorded
    /// them (`Retrace::marker_span`), else the retrace's span, which is dummy
    /// under a backend that keeps no offsets and suppresses the label.
    pub marker_location: crate::Location,
    /// Index in leaf stream after which content must appear
    pub after_leaf_index: usize,
}

//! Complete CHAT transcript representation.
//!
//! `ChatFile` preserves the original interleaving of header lines and utterances.
//! This gives deterministic roundtrip behavior and keeps positional context for
//! diagnostics that depend on file order.
//!
//! # CHAT Format Structure
//!
//! Headers and utterances are interleaved in real corpora:
//!
//! ```text
//! @UTF8
//! @Begin
//! @Languages: eng
//! @Participants: CHI Target_Child, MOT Mother
//! *CHI: hello .
//! @Comment: This comment appears between utterances
//! *MOT: hi there !
//! @Comment: Another interleaved comment
//! @End
//! ```
//!
//! # CHAT Format Reference
//!
//! - [CHAT Manual](https://talkbank.org/0info/manuals/CHAT.html)
//! - [File Headers](https://talkbank.org/0info/manuals/CHAT.html#Headers)
//! - [Main Lines](https://talkbank.org/0info/manuals/CHAT.html#Utterances)

mod accessors;
mod core;
mod languages;
mod lenient;
mod opening_header;
pub use languages::{
    DeclaredLanguage, DeclaredLanguages, DeclaredLanguagesRef, DeclaredRole, InForceLanguage,
    LanguageDeclarationError, PromotedLanguages, Promotion, RelabelPlan, RelabelledHeaders,
    SwitchLanguage, WordLanguageMark,
};
pub use lenient::{ChatFileRef, LenientChatFile, ReadChatFile, ReadOnlyChatFile, RecoveredParse};
pub use opening_header::{OpeningHeader, UnplaceableHeader};
pub mod transcript_name;
mod validate;
pub(crate) use validate::{AlignedUtterances, DocumentEnd, UtteranceCoverage, align_for_admission};
mod write;
pub use write::UnvalidatedChatText;

pub use core::{ChatFile, ChatFileLines, FileRecovery, RecoveryFault};

/// Derived presence of main-tier or word-tier timing, not validity or permission
/// to write. Recorded intervals may independently fail timing validation.
#[derive(Debug, Clone, Copy)]
pub enum TranscriptTimingEvidence<'file> {
    /// Neither supported surface supplies parsed timing.
    Absent,
    /// A bullet observed in this borrowed transcript.
    Recorded(RecordedTranscriptTiming<'file>),
}

/// An observation of one bullet in a borrowed document. Only the model's
/// shared timing observer constructs it; callers cannot attach a foreign
/// bullet.
///
/// ```compile_fail,E0451
/// # use talkbank_model::model::{Bullet, RecordedTranscriptTiming};
/// # let unrelated = Bullet::new(0, 100);
/// let forged = RecordedTranscriptTiming { bullet: &unrelated };
/// ```
///
/// It lends the bullet and nothing more. The observation is made on a
/// parse's read-only view too, so lending the whole document would hand a
/// recovered parse out as a `&ChatFile`, which clones into an editable file
/// without its record:
///
/// ```compile_fail,E0599
/// # use talkbank_model::model::TranscriptTimingEvidence;
/// # fn copy(evidence: TranscriptTimingEvidence<'_>) {
/// if let TranscriptTimingEvidence::Recorded(recorded) = evidence {
///     let _copy = recorded.document().clone();
/// }
/// # }
/// ```
#[derive(Clone, Copy)]
pub struct RecordedTranscriptTiming<'file> {
    bullet: &'file crate::model::Bullet,
}

impl std::fmt::Debug for RecordedTranscriptTiming<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RecordedTranscriptTiming")
            .field("bullet", &self.bullet)
            .finish()
    }
}

impl<'file> RecordedTranscriptTiming<'file> {
    /// Actual bullet, without any claim that its interval is valid.
    #[must_use]
    pub const fn bullet(&self) -> &'file crate::model::Bullet {
        self.bullet
    }
}

pub use transcript_name::{
    FileStem, FileStemError, OwnedFileStem, OwnedTranscriptName, TranscriptName,
};

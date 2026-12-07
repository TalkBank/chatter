//! File-layer transcript model (`ChatFile` / `Line` / `Utterance`).
//!
//! This module defines the in-memory structure used after parsing and before
//! serialization/validation:
//! - `ChatFile`: full transcript with interleaved lines and participant metadata
//! - `Line`: one file-order unit (`@header` or utterance)
//! - `Utterance`: main tier plus dependent tiers and runtime metadata
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Headers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

mod chat_file;
mod line;
mod unreadable_line;
mod utterance;

pub(crate) use chat_file::{
    AlignedUtterances, DocumentEnd, UtteranceCoverage, align_for_admission,
};
pub use chat_file::{
    ChatFile, ChatFileLines, ChatFileRef, DeclaredLanguage, DeclaredLanguages,
    DeclaredLanguagesRef, DeclaredRole, FileRecovery, FileStem, FileStemError, InForceLanguage,
    LanguageDeclarationError, LenientChatFile, OpeningHeader, OwnedFileStem, OwnedTranscriptName,
    PromotedLanguages, Promotion, ReadChatFile, ReadOnlyChatFile, RecordedTranscriptTiming,
    RecoveredParse, RecoveryFault, RelabelPlan, RelabelledHeaders, SwitchLanguage, TranscriptName,
    TranscriptTimingEvidence, UnplaceableHeader, UnvalidatedChatText, WordLanguageMark,
};
pub use line::{FileRecordLine, HeaderLine, HeaderRecovery, Line};
pub use unreadable_line::{LineStart, UnreadableBytes, UnreadableLine};
pub use utterance::{
    BulletSlot, DependentLowering, DocumentLanguages, LanguageSwitchRewrite, LoweredTiers,
    ParseHealth, ParseHealthState, ParseHealthTier, RecoveryRecord, ResolvedUtteranceLanguages,
    SelectedMedia, SelectedMediaBullet, SelectedMediaTiming, ShortcutImpact, UnheldRecovery,
    Utterance, UtteranceDeclarationImpact, UtteranceLanguage, UtteranceTiers, select_media_bullet,
};
pub(crate) use utterance::{TierRecord, UnheldRegions};

pub(crate) use utterance::{
    PhoalnSlots, PhoalnWordBinding, PhonBindingTrust, RecoveredPhonTier, RecoveredTier,
    SourceSlotCount, recovered_tiers_warning,
};

pub(crate) use utterance::UtteranceLanguageInput;
pub(crate) use utterance::{PrecodeEffect, UtteranceBaseline};

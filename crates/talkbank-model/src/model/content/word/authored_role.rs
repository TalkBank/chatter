//! The role established by the written leaf and any authored prefix.

use talkbank_derive::{SemanticEq, SpanShift};

use super::{UntranscribedStatus, WordCategory, WordMaterial, WordRole};

/// Meaning of a structured or opaque lexical spelling.
#[derive(Clone, Copy, Debug, PartialEq, Eq, SemanticEq, SpanShift)]
pub enum LexicalSpelling {
    /// Structured CHAT spelling.
    Orthographic,
    /// An opaque spelling written with its implicit `@u` marker.
    Phonetic,
}

/// What the vocalization prefix says about its body.
#[derive(Clone, Copy, Debug, PartialEq, Eq, SemanticEq, SpanShift)]
pub enum VocalizationKind {
    /// A filled pause, written `&-`.
    Filler,
    /// A phonological fragment, written `&+`.
    Fragment,
    /// A nonword sound, written `&~`.
    Nonword,
}

/// Which CHAT construct marked an omitted word.
#[derive(Clone, Copy, Debug, PartialEq, Eq, SemanticEq, SpanShift)]
pub enum OmissionKind {
    /// A standard omission, written with the `0` prefix.
    Standard,
    /// A parenthesized omission under CHAT-CA rules.
    Ca,
}

/// Why the authored body could not establish its ordinary spelling.
#[derive(Clone, Copy, Debug, PartialEq, Eq, SemanticEq, SpanShift)]
pub enum WordRecoveryKind {
    /// The structured spelling contains no leaves.
    EmptyBody,
    /// The `@u` marker has no written phonetic payload.
    EmptyPhonetic,
    /// The received suffix and leaf kinds conflict.
    ConflictingSpelling,
}

/// The received prefix survives spelling recovery.
#[derive(Clone, Debug, PartialEq, Eq, SemanticEq, SpanShift)]
pub struct RecoveredWordRole {
    kind: WordRecoveryKind,
    category: Option<WordCategory>,
}

impl RecoveredWordRole {
    /// The failed spelling edge.
    #[must_use]
    pub const fn kind(&self) -> WordRecoveryKind {
        self.kind
    }
}

/// An authored word role, established with its spelling at model admission.
///
/// Only an unprefixed, single orthographic leaf can directly author an
/// untranscribed marker. A composite or phonetic spelling can still
/// contribute those same letters to the cleaned-text observation.
#[talkbank_derive::chat_model(construct("Word", "standalone_word", "nonword", "word_body"))]
#[derive(Clone, Debug, PartialEq, Eq, SemanticEq, SpanShift)]
pub enum AuthoredWordRole {
    /// An ordinary structured or phonetic spelling.
    Lexical(LexicalSpelling),
    /// The authored leaf is `xxx`, `yyy` or `www`.
    Untranscribed(UntranscribedStatus),
    /// A sound body with an explicit vocalization prefix.
    Vocalization(VocalizationKind),
    /// Material explicitly marked as omitted.
    Omission(OmissionKind),
    /// Received spelling failed structural admission and retains its prefix.
    Recovery(RecoveredWordRole),
}

impl AuthoredWordRole {
    pub(super) const fn from_lexical(
        spelling: LexicalSpelling,
        category: Option<&WordCategory>,
    ) -> Self {
        match category {
            None => Self::Lexical(spelling),
            Some(WordCategory::Omission) => Self::Omission(OmissionKind::Standard),
            Some(WordCategory::CAOmission) => Self::Omission(OmissionKind::Ca),
            Some(WordCategory::Filler) => Self::Vocalization(VocalizationKind::Filler),
            Some(WordCategory::PhonologicalFragment) => {
                Self::Vocalization(VocalizationKind::Fragment)
            }
            Some(WordCategory::Nonword) => Self::Vocalization(VocalizationKind::Nonword),
        }
    }

    pub(super) const fn recovered(kind: WordRecoveryKind, category: Option<WordCategory>) -> Self {
        Self::Recovery(RecoveredWordRole { kind, category })
    }

    pub(super) const fn category(&self) -> Option<&WordCategory> {
        match self {
            Self::Lexical(_) | Self::Untranscribed(_) => None,
            Self::Omission(OmissionKind::Standard) => Some(&WordCategory::Omission),
            Self::Omission(OmissionKind::Ca) => Some(&WordCategory::CAOmission),
            Self::Vocalization(VocalizationKind::Filler) => Some(&WordCategory::Filler),
            Self::Vocalization(VocalizationKind::Fragment) => {
                Some(&WordCategory::PhonologicalFragment)
            }
            Self::Vocalization(VocalizationKind::Nonword) => Some(&WordCategory::Nonword),
            Self::Recovery(recovered) => recovered.category.as_ref(),
        }
    }

    pub(crate) const fn tier_role(&self) -> WordRole {
        match self {
            Self::Lexical(_) | Self::Untranscribed(_) => WordRole::Unprefixed,
            Self::Omission(_) => WordRole::Omission,
            Self::Vocalization(VocalizationKind::Filler) => WordRole::Filler,
            Self::Vocalization(VocalizationKind::Fragment | VocalizationKind::Nonword) => {
                WordRole::Vocalization
            }
            Self::Recovery(recovered) => WordRole::of(recovered.category.as_ref()),
        }
    }

    /// Whether the body represents orthography or a vocalization.
    #[must_use]
    pub const fn material(&self) -> WordMaterial {
        self.tier_role().material()
    }
}

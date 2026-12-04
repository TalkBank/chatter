//! Word body ownership and reusable evidence for lexical and tier consumers.

use std::sync::OnceLock;

use talkbank_derive::{SemanticEq, SpanShift};

use super::AuthoredWordRole;
use super::spelling::{SpellingConflict, WordSpelling};
use super::{
    MarkerSpelling, UntranscribedStatus, WordCategory, WordContent, WordContents, WordLexicalParts,
};
use super::{WordLanguageMarker, WordSuffix};
use crate::model::{NonEmptyStr, NonEmptyString, RecoveryText};

/// The cleaned projection carries non-emptiness and marker classification.
/// Empty recovery has no text capability to pass into alignment.
#[derive(Clone, Debug)]
pub(super) enum CleanedSpelling {
    Empty,
    Text(NonEmptyString),
    Canonical(UntranscribedStatus),
    Shortened(Box<MarkerRecovery>),
    Miscased(Box<MarkerRecovery>),
}

/// Keep rare misspellings out of the inline cache layout. The normal word and
/// canonical marker arms need no extra allocation to retain classification.
#[derive(Clone, Debug)]
pub(super) struct MarkerRecovery {
    text: NonEmptyString,
    status: UntranscribedStatus,
}

impl CleanedSpelling {
    fn classify(text: NonEmptyStr<'_>, retain: impl FnOnce() -> NonEmptyString) -> Self {
        match MarkerSpelling::of(text.as_str()) {
            MarkerSpelling::NotAMarker => Self::Text(retain()),
            MarkerSpelling::Canonical(status) => Self::Canonical(status),
            MarkerSpelling::Shortened(status) => {
                Self::Shortened(MarkerRecovery::new(retain(), status))
            }
            MarkerSpelling::Miscased(status) => {
                Self::Miscased(MarkerRecovery::new(retain(), status))
            }
        }
    }

    pub(super) fn text(&self) -> &str {
        match self.admitted_text() {
            Some(text) => text.as_str(),
            None => "",
        }
    }

    pub(super) fn shared_storage(&self) -> smol_str::SmolStr {
        match self {
            Self::Empty => smol_str::SmolStr::default(),
            Self::Text(text) => text.shared_storage(),
            Self::Canonical(status) => {
                smol_str::SmolStr::new_static(status.canonical_text().as_str())
            }
            Self::Shortened(recovery) | Self::Miscased(recovery) => recovery.text.shared_storage(),
        }
    }

    pub(super) fn admitted_text(&self) -> Option<NonEmptyStr<'_>> {
        match self {
            Self::Empty => None,
            Self::Text(text) => Some(text.as_non_empty()),
            Self::Canonical(status) => Some(status.canonical_text()),
            Self::Shortened(recovery) | Self::Miscased(recovery) => {
                Some(recovery.text.as_non_empty())
            }
        }
    }

    /// The word's lexical reading: its spelling when it names a word, or why
    /// it does not. A shortened marker (`xx`) remains lexical; a full
    /// canonical or miscased marker keeps its untranscribed interpretation;
    /// an empty cleaned spelling spells nothing. The one statement of that
    /// policy: [`Self::lexical_text`] and the comparison key both read it.
    pub(super) fn lexical_reading(&self) -> Result<NonEmptyStr<'_>, super::NoLexicalKey> {
        match self {
            Self::Text(text) => Ok(text.as_non_empty()),
            Self::Shortened(recovery) => Ok(recovery.text.as_non_empty()),
            Self::Canonical(status) => Err(super::NoLexicalKey::Untranscribed(*status)),
            Self::Miscased(recovery) => Err(super::NoLexicalKey::Untranscribed(recovery.status)),
            Self::Empty => Err(super::NoLexicalKey::SpellsNothing),
        }
    }

    /// The lexical spelling for tier selection: [`Self::lexical_reading`]
    /// when it names a word.
    pub(super) fn lexical_text(&self) -> Option<NonEmptyStr<'_>> {
        self.lexical_reading().ok()
    }

    pub(super) const fn marker_spelling(&self) -> MarkerSpelling {
        match self {
            Self::Empty | Self::Text(_) => MarkerSpelling::NotAMarker,
            Self::Canonical(status) => MarkerSpelling::Canonical(*status),
            Self::Shortened(recovery) => MarkerSpelling::Shortened(recovery.status),
            Self::Miscased(recovery) => MarkerSpelling::Miscased(recovery.status),
        }
    }
}

impl MarkerRecovery {
    fn new(text: NonEmptyString, status: UntranscribedStatus) -> Box<Self> {
        Box::new(Self { text, status })
    }
}

#[derive(Clone, Debug, Default)]
struct LexicalCache(OnceLock<CleanedSpelling>);

impl PartialEq for LexicalCache {
    fn eq(&self, _: &Self) -> bool {
        // Derived solely from the authored pieces, which participate in equality.
        true
    }
}

/// Authored body and the evidence derived from these exact pieces.
#[derive(Clone, Debug, PartialEq, SemanticEq, SpanShift)]
pub(super) struct WordBody {
    spelling: WordSpelling,
    role: AuthoredWordRole,
    #[semantic_eq(skip)]
    #[span_shift(skip)]
    cleaned: LexicalCache,
}

impl WordBody {
    pub(super) fn new(spelling: WordSpelling, category: Option<WordCategory>) -> Self {
        let role = spelling.classify_role(category);
        Self {
            spelling,
            role,
            cleaned: LexicalCache::default(),
        }
    }

    pub(super) fn content(&self) -> &[WordContent] {
        self.spelling.content()
    }

    /// The overlap points of the spelling, for setting their indices. The
    /// derived lexical text is dropped first, so nothing derived from the
    /// old pieces survives an edit of them (an index changes none of it
    /// today; the cache does not rely on that).
    pub(super) fn overlap_points_mut(
        &mut self,
    ) -> impl Iterator<Item = &mut crate::model::OverlapPoint> {
        self.cleaned = LexicalCache::default();
        self.spelling.overlap_points_mut()
    }

    pub(super) fn contents(&self) -> WordContents {
        self.spelling.contents()
    }

    pub(super) const fn category(&self) -> Option<&WordCategory> {
        self.role.category()
    }

    pub(super) const fn role(&self) -> &AuthoredWordRole {
        &self.role
    }

    pub(super) fn cleaned(&self) -> &CleanedSpelling {
        self.cleaned.0.get_or_init(|| {
            if let AuthoredWordRole::Untranscribed(marker) = &self.role {
                return CleanedSpelling::Canonical(*marker);
            }
            // A whole text or phonetic leaf contributes its existing text.
            // The cache retains the same immutable SmolStr buffer for long
            // spellings instead of allocating again from a plain &str.
            let single_leaf = if let [leaf] = self.content() {
                match leaf {
                    WordContent::Text(text) => Some(text.recovery_text()),
                    WordContent::Phonetic(text) => Some(text.recovery_text()),
                    WordContent::Shortening(_)
                    | WordContent::OverlapPoint(_)
                    | WordContent::CAElement(_)
                    | WordContent::CADelimiter(_)
                    | WordContent::StressMarker(_)
                    | WordContent::Lengthening(_)
                    | WordContent::SyllablePause(_)
                    | WordContent::UnderlineBegin(_)
                    | WordContent::UnderlineEnd(_)
                    | WordContent::CompoundMarker(_)
                    | WordContent::CliticBoundary(_)
                    | WordContent::LinkageMarker(_) => None,
                }
            } else {
                None
            };
            if let Some(text) = single_leaf {
                return match text {
                    RecoveryText::NonEmpty(text) => {
                        CleanedSpelling::classify(text.as_non_empty(), || text.clone())
                    }
                    RecoveryText::Empty => CleanedSpelling::Empty,
                };
            }
            let mut combined = String::new();
            // Retain the direct loan in the common one-contribution case.
            let mut contributions = WordLexicalParts::new(self.content())
                .filter_map(|part| part.contribution().cleaned_spelling());
            let Some(first) = contributions.next() else {
                return CleanedSpelling::Empty;
            };
            let text = if let Some(second) = contributions.next() {
                combined.push_str(first);
                combined.push_str(second);
                for part in contributions {
                    combined.push_str(part);
                }
                combined.as_str()
            } else {
                first
            };
            match NonEmptyStr::new(text) {
                Ok(text) => CleanedSpelling::classify(text, || text.into_owned()),
                Err(_) => CleanedSpelling::Empty,
            }
        })
    }

    pub(super) const fn suffix(&self) -> Option<&WordSuffix> {
        self.spelling.suffix()
    }

    pub(super) fn language_marker_mut(&mut self) -> Option<&mut WordLanguageMarker> {
        self.spelling.language_marker_mut()
    }

    pub(super) fn clear_language_marker(&mut self) {
        self.spelling.clear_language_marker();
    }

    pub(super) const fn language_slot(&self) -> Result<(), super::LanguageSlotRefusal> {
        self.spelling.language_slot()
    }

    pub(super) fn write_language_marker(
        &mut self,
        marker: Option<WordLanguageMarker>,
    ) -> Result<(), super::LanguageSlotRefusal> {
        self.spelling.write_language_marker(marker)
    }

    pub(super) const fn phonetic_leaf(&self) -> Option<&WordContent> {
        self.spelling.phonetic_leaf()
    }

    pub(super) const fn conflict(&self) -> Option<SpellingConflict> {
        self.spelling.conflict()
    }

    pub(super) fn replace(&mut self, content: WordContents) {
        let category = self.category().cloned();
        self.spelling.replace(content);
        self.role = self.spelling.classify_role(category);
        self.cleaned.0.take();
    }

    /// CA omission normalization only rewrites a structured spelling.
    pub(super) fn normalize_ca_omission(&mut self) {
        if let Some(category) = self.spelling.normalize_ca_omission(self.role.category()) {
            self.role = self.spelling.classify_role(Some(category));
            self.cleaned.0.take();
        }
    }
}

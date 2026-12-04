//! The word's written body and single suffix occupy the same state.
#![deny(clippy::wildcard_enum_match_arm)]

use crate::model::WriteChat;
use talkbank_derive::{SemanticEq, SpanShift};

use crate::model::{NonEmptyString, RecoveryText};

use super::ca::omission::CaOmission;
use super::{
    AuthoredWordRole, FormType, LexicalSpelling, MarkerSpelling, WordCategory, WordContent,
    WordContents, WordPhonetic, WordRecoveryKind, WordSuffix, WordText, WrittenWordBody,
};

const PHONETIC_SUFFIX: WordSuffix = WordSuffix::Form(FormType::U);

/// A suffix admitted outside the phonetic form.
#[derive(Clone, Debug, PartialEq, SemanticEq, SpanShift)]
struct OrdinarySuffix(Option<WordSuffix>);

/// A single nonempty opaque leaf. Store the leaf in slice-compatible form.
#[derive(Clone, Debug, PartialEq, SemanticEq, SpanShift)]
struct PhoneticSpelling(WordContent);

impl PhoneticSpelling {
    fn new(text: NonEmptyString) -> Self {
        Self(WordContent::Phonetic(text.into()))
    }
}

/// Consume the received leaf shape once before choosing the source or wire policy.
enum PhoneticInput {
    Absent,
    Text(WordText),
    Opaque(WordPhonetic),
    Pieces(WordContents),
}

impl PhoneticInput {
    fn of(mut content: WordContents) -> Self {
        if content.len() > 1 {
            return Self::Pieces(content);
        }
        match content.0.pop() {
            None => Self::Absent,
            Some(WordContent::Text(text)) => Self::Text(text),
            Some(WordContent::Phonetic(text)) => Self::Opaque(text),
            Some(leaf) => {
                content.0.push(leaf);
                Self::Pieces(content)
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, SemanticEq, SpanShift)]
pub(super) enum SpellingConflict {
    UnmarkedPhoneticLeaf,
    NonphoneticBody,
}

impl SpellingConflict {
    pub(super) const fn message(self) -> &'static str {
        match self {
            Self::UnmarkedPhoneticLeaf => "A phonetic word leaf requires an @u suffix",
            Self::NonphoneticBody => "An @u word must contain one opaque phonetic leaf",
        }
    }
}

/// Retain disagreeing wire or builder evidence for validation.
#[derive(Clone, Debug, PartialEq, SemanticEq, SpanShift)]
struct ConflictingSpelling {
    content: WordContents,
    suffix: Option<WordSuffix>,
    reason: SpellingConflict,
}

#[derive(Clone, Debug, PartialEq, SemanticEq, SpanShift)]
pub(super) struct WordSpelling(Spelling);

#[derive(Clone, Debug, PartialEq, SemanticEq, SpanShift)]
enum Spelling {
    Structured {
        content: WordContents,
        suffix: OrdinarySuffix,
    },
    Phonetic(PhoneticSpelling),
    /// An authored phonetic marker whose body yields no written text.
    EmptyPhonetic(WordContents),
    Conflicting(Box<ConflictingSpelling>),
}

impl WordSpelling {
    pub(super) fn plain(text: super::WordText) -> Self {
        Self::structured(
            WordContents::single(WordContent::Text(text)),
            OrdinarySuffix(None),
        )
    }

    pub(super) fn authored(content: WordContents, suffix: Option<WordSuffix>) -> Self {
        if matches!(suffix, Some(WordSuffix::Form(FormType::U))) {
            return Self::fold_phonetic(content);
        }
        Self::ordinary(content, OrdinarySuffix(suffix))
    }

    pub(super) fn written(body: WrittenWordBody, suffix: Option<WordSuffix>) -> Self {
        let content = body.into_contents();
        if matches!(suffix, Some(WordSuffix::Form(FormType::U))) {
            Self::fold_phonetic(content)
        } else {
            Self::structured(content, OrdinarySuffix(suffix))
        }
    }

    /// The wire has already supplied the leaf kinds. Conflicting fields
    /// survive for validation with their received spelling.
    pub(super) fn decoded(content: WordContents, suffix: Option<WordSuffix>) -> Self {
        if !matches!(suffix, Some(WordSuffix::Form(FormType::U))) {
            return Self::ordinary(content, OrdinarySuffix(suffix));
        }
        let content = match PhoneticInput::of(content) {
            PhoneticInput::Absent => return Self::empty_phonetic(WordContents::default()),
            PhoneticInput::Opaque(leaf) => return Self::observed_phonetic(leaf),
            PhoneticInput::Text(text) => WordContents::single(WordContent::Text(text)),
            PhoneticInput::Pieces(content) => content,
        };
        Self::conflicting(content, suffix, SpellingConflict::NonphoneticBody)
    }

    fn ordinary(content: WordContents, suffix: OrdinarySuffix) -> Self {
        if contains_phonetic(&content) {
            return Self::conflicting(content, suffix.0, SpellingConflict::UnmarkedPhoneticLeaf);
        }
        Self::structured(content, suffix)
    }

    const fn structured(content: WordContents, suffix: OrdinarySuffix) -> Self {
        Self(Spelling::Structured { content, suffix })
    }

    fn conflicting(
        content: WordContents,
        suffix: Option<WordSuffix>,
        reason: SpellingConflict,
    ) -> Self {
        Self(Spelling::Conflicting(Box::new(ConflictingSpelling {
            content,
            suffix,
            reason,
        })))
    }

    fn fold_phonetic(content: WordContents) -> Self {
        match PhoneticInput::of(content) {
            PhoneticInput::Absent => Self::empty_phonetic(WordContents::default()),
            PhoneticInput::Opaque(leaf) => Self::observed_phonetic(leaf),
            PhoneticInput::Text(text) => match text.into_recovery_text() {
                RecoveryText::NonEmpty(text) => Self::phonetic(text),
                RecoveryText::Empty => Self::empty_phonetic(WordContents::single(
                    WordContent::Text(super::WordText::empty_recovery()),
                )),
            },
            PhoneticInput::Pieces(content) => Self::fold_phonetic_pieces(content),
        }
    }

    fn observed_phonetic(leaf: WordPhonetic) -> Self {
        match leaf.into_recovery_text() {
            RecoveryText::NonEmpty(text) => Self::phonetic(text),
            RecoveryText::Empty => Self::empty_phonetic(WordContents::single(
                WordContent::Phonetic(RecoveryText::Empty.into()),
            )),
        }
    }

    fn phonetic(text: NonEmptyString) -> Self {
        Self(Spelling::Phonetic(PhoneticSpelling::new(text)))
    }

    const fn empty_phonetic(content: WordContents) -> Self {
        Self(Spelling::EmptyPhonetic(content))
    }

    fn fold_phonetic_pieces(content: WordContents) -> Self {
        let written = crate::ChatString::render(|sink| {
            for part in &content {
                part.write_chat(sink)?;
            }
            Ok(())
        });
        match NonEmptyString::new(&written) {
            Ok(text) => Self::phonetic(text),
            Err(crate::model::EmptyText) => Self::empty_phonetic(content),
        }
    }

    pub(super) fn classify_role(&self, category: Option<WordCategory>) -> AuthoredWordRole {
        use AuthoredWordRole::Untranscribed;

        match &self.0 {
            Spelling::Structured { content, .. } if content.is_empty() => {
                AuthoredWordRole::recovered(WordRecoveryKind::EmptyBody, category)
            }
            Spelling::Structured { content, .. } => {
                if category.is_none()
                    && let [WordContent::Text(text)] = content.as_slice()
                    && let MarkerSpelling::Canonical(marker) = MarkerSpelling::of(text.as_ref())
                {
                    return Untranscribed(marker);
                }
                AuthoredWordRole::from_lexical(LexicalSpelling::Orthographic, category.as_ref())
            }
            Spelling::Phonetic(_) => {
                AuthoredWordRole::from_lexical(LexicalSpelling::Phonetic, category.as_ref())
            }
            Spelling::EmptyPhonetic(_) => {
                AuthoredWordRole::recovered(WordRecoveryKind::EmptyPhonetic, category)
            }
            Spelling::Conflicting(_) => {
                AuthoredWordRole::recovered(WordRecoveryKind::ConflictingSpelling, category)
            }
        }
    }

    /// The phonetic leaf of a phonetic spelling (`tʃɛ:@u`); none for any
    /// other spelling, an empty phonetic one included.
    pub(super) const fn phonetic_leaf(&self) -> Option<&WordContent> {
        match &self.0 {
            Spelling::Phonetic(spelling) => Some(&spelling.0),
            Spelling::Structured { .. } | Spelling::EmptyPhonetic(_) | Spelling::Conflicting(_) => {
                None
            }
        }
    }

    /// The overlap points among [`Self::content`]'s leaves, in the same
    /// order, for setting their indices. No other leaf is lent: an index is
    /// the one thing about a word's spelling an edit may change in place,
    /// since it decides neither the spelling's form nor its role.
    pub(super) fn overlap_points_mut(
        &mut self,
    ) -> impl Iterator<Item = &mut crate::model::OverlapPoint> {
        self.content_mut().iter_mut().filter_map(|leaf| match leaf {
            WordContent::OverlapPoint(point) => Some(point),
            WordContent::Text(_)
            | WordContent::Phonetic(_)
            | WordContent::Shortening(_)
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
        })
    }

    /// [`Self::content`]'s leaves, mutably: the same slice per variant.
    /// Private, lent only through [`Self::overlap_points_mut`].
    fn content_mut(&mut self) -> &mut [WordContent] {
        match &mut self.0 {
            Spelling::Structured { content, .. } | Spelling::EmptyPhonetic(content) => {
                content.0.as_mut_slice()
            }
            Spelling::Phonetic(spelling) => std::slice::from_mut(&mut spelling.0),
            Spelling::Conflicting(raw) => raw.content.0.as_mut_slice(),
        }
    }

    pub(super) fn content(&self) -> &[WordContent] {
        match &self.0 {
            Spelling::Structured { content, .. } | Spelling::EmptyPhonetic(content) => {
                content.as_slice()
            }
            Spelling::Phonetic(spelling) => std::slice::from_ref(&spelling.0),
            Spelling::Conflicting(raw) => raw.content.as_slice(),
        }
    }

    /// The content as its own admitted sequence, for a caller that builds a
    /// word from another's spelling.
    pub(super) fn contents(&self) -> WordContents {
        match &self.0 {
            Spelling::Structured { content, .. } | Spelling::EmptyPhonetic(content) => {
                content.clone()
            }
            Spelling::Phonetic(spelling) => WordContents::single(spelling.0.clone()),
            Spelling::Conflicting(raw) => raw.content.clone(),
        }
    }

    pub(super) const fn suffix(&self) -> Option<&WordSuffix> {
        match &self.0 {
            Spelling::Structured { suffix, .. } => suffix.0.as_ref(),
            Spelling::Phonetic(_) | Spelling::EmptyPhonetic(_) => Some(&PHONETIC_SUFFIX),
            Spelling::Conflicting(raw) => raw.suffix.as_ref(),
        }
    }

    fn suffix_for_language_edit(&mut self) -> Option<&mut Option<WordSuffix>> {
        match &mut self.0 {
            Spelling::Structured { suffix, .. } => Some(&mut suffix.0),
            Spelling::Conflicting(raw) => Some(&mut raw.suffix),
            Spelling::Phonetic(_) | Spelling::EmptyPhonetic(_) => None,
        }
    }

    pub(super) fn language_marker_mut(&mut self) -> Option<&mut super::WordLanguageMarker> {
        self.suffix_for_language_edit()?
            .as_mut()?
            .language_marker_mut()
    }

    pub(super) fn clear_language_marker(&mut self) {
        if let Some(slot @ Some(WordSuffix::Language(_))) = self.suffix_for_language_edit() {
            *slot = None;
        }
    }

    /// Whether a word-level language marker can be written here: only a
    /// spelling whose single suffix slot is empty or holds a language
    /// marker can take one.
    pub(super) const fn language_slot(&self) -> Result<(), super::LanguageSlotRefusal> {
        match &self.0 {
            Spelling::Structured { suffix, .. } => slot_admits_language(suffix.0.as_ref()),
            Spelling::Conflicting(raw) => slot_admits_language(raw.suffix.as_ref()),
            Spelling::Phonetic(_) | Spelling::EmptyPhonetic(_) => {
                Err(super::LanguageSlotRefusal::Phonetic)
            }
        }
    }

    /// Put `marker` (or no marker) in the suffix slot, after
    /// [`Self::language_slot`] admits it.
    pub(super) fn write_language_marker(
        &mut self,
        marker: Option<super::WordLanguageMarker>,
    ) -> Result<(), super::LanguageSlotRefusal> {
        self.language_slot()?;
        if let Some(slot) = self.suffix_for_language_edit() {
            *slot = marker.map(WordSuffix::Language);
        }
        Ok(())
    }

    pub(super) const fn conflict(&self) -> Option<SpellingConflict> {
        match &self.0 {
            Spelling::Conflicting(raw) => Some(raw.reason),
            Spelling::Structured { .. } | Spelling::Phonetic(_) | Spelling::EmptyPhonetic(_) => {
                None
            }
        }
    }

    /// Whole-body replacement preserves the current marker's interpretation.
    pub(super) fn replace(&mut self, replacement: WordContents) {
        match &mut self.0 {
            Spelling::Structured { content, suffix } => {
                if contains_phonetic(&replacement) {
                    *self = Self::conflicting(
                        replacement,
                        suffix.0.take(),
                        SpellingConflict::UnmarkedPhoneticLeaf,
                    );
                } else {
                    *content = replacement;
                }
            }
            Spelling::Phonetic(_) | Spelling::EmptyPhonetic(_) => {
                *self = Self::fold_phonetic(replacement);
            }
            Spelling::Conflicting(raw) => *self = Self::authored(replacement, raw.suffix.clone()),
        }
    }

    pub(super) fn normalize_ca_omission(
        &mut self,
        category: Option<&WordCategory>,
    ) -> Option<WordCategory> {
        let Spelling::Structured { content, .. } = &mut self.0 else {
            return None;
        };
        content.open_shortening(CaOmission::inspect(content, category)?.index());
        Some(WordCategory::CAOmission)
    }
}

fn contains_phonetic(content: &[WordContent]) -> bool {
    content
        .iter()
        .any(|leaf| matches!(leaf, WordContent::Phonetic(_)))
}

/// Whether a suffix slot can take a language marker: empty, or already
/// holding one.
const fn slot_admits_language(
    suffix: Option<&WordSuffix>,
) -> Result<(), super::LanguageSlotRefusal> {
    match suffix {
        None | Some(WordSuffix::Language(_)) => Ok(()),
        Some(WordSuffix::Form(_)) => Err(super::LanguageSlotRefusal::FormMarker),
    }
}

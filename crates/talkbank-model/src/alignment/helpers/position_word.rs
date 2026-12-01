//! Source-bound word choices for positional alignment.
#![deny(clippy::wildcard_enum_match_arm)]

use crate::model::{
    Annotated, ChatWriter, ContentAnnotation, NonEmptyStr, ReplacedWord, Word, WriteChat,
};

use std::marker::PhantomData;

use super::measurement::Mor;
use super::positions::PositionDomain;
use super::rules::{SpokenOriginal, TierWord, spoken_replacement};

/// Authored word spelling before domain admission.
#[derive(Clone, Copy)]
pub(super) enum WordSource<'a> {
    Plain(&'a Word),
    Annotated(&'a Annotated<Word>),
}

impl<'a> WordSource<'a> {
    pub(super) const fn word(&self) -> &'a Word {
        match self {
            Self::Plain(word) => word,
            Self::Annotated(annotated) => &annotated.inner,
        }
    }

    pub(super) fn annotations(&self) -> &[ContentAnnotation] {
        match self {
            Self::Plain(_) => &[],
            Self::Annotated(annotated) => &annotated.scoped_annotations,
        }
    }

    pub(super) const fn location(&self) -> crate::Location {
        match self {
            Self::Plain(word) => word.location,
            Self::Annotated(annotated) => annotated.location,
        }
    }
}

impl WriteChat for WordSource<'_> {
    fn write_chat<W: ChatWriter>(&self, writer: &mut W) -> Result<(), W::Error> {
        match self {
            Self::Plain(word) => word.write_chat(writer),
            Self::Annotated(annotated) => annotated.write_chat(writer),
        }
    }
}

/// A word with its admitted nonempty projection and original source envelope.
#[derive(Clone, Copy)]
pub(super) struct SelectedWord<'a, D> {
    source: AdmittedSource<'a, D>,
    text: NonEmptyStr<'a>,
}

/// A source selected for a particular domain. The branded source can travel
/// alone when a consumer needs the spelling and location.
#[derive(Clone, Copy)]
pub(super) struct AdmittedSource<'a, D> {
    raw: WordSource<'a>,
    domain: PhantomData<D>,
}

impl<'a, D: PositionDomain> SelectedWord<'a, D> {
    pub(super) fn admit(source: WordSource<'a>) -> Option<Self> {
        let selected = TierWord::admit(source.word(), D::POSITIONAL.into())?;
        Some(Self {
            source: AdmittedSource {
                raw: source,
                domain: PhantomData,
            },
            text: selected.text(),
        })
    }

    pub(super) const fn word(self) -> &'a Word {
        self.source.raw.word()
    }

    pub(super) const fn text(self) -> NonEmptyStr<'a> {
        self.text
    }

    pub(super) const fn location(self) -> crate::Location {
        self.source.raw.location()
    }
}

impl<D> WriteChat for SelectedWord<'_, D> {
    fn write_chat<W: ChatWriter>(&self, writer: &mut W) -> Result<(), W::Error> {
        self.source.raw.write_chat(writer)
    }
}

/// Morphology is allowed to select an editorial correction. Its anchor is
/// the replacement envelope, while the selected word keeps its own span.
#[derive(Clone, Copy)]
pub(super) enum MorWord<'a> {
    Authored(SelectedWord<'a, Mor>),
    Correction(MorCorrection<'a>),
}

#[derive(Clone, Copy)]
pub(super) struct MorCorrection<'a> {
    owner: &'a ReplacedWord,
    selected: SelectedWord<'a, Mor>,
}

impl<'a> MorWord<'a> {
    pub(super) fn corrections(entry: &'a ReplacedWord) -> impl Iterator<Item = Self> + 'a {
        entry.replacement.words.iter().filter_map(|word| {
            let selected = SelectedWord::admit(WordSource::Plain(word))?;
            Some(Self::Correction(MorCorrection {
                owner: entry,
                selected,
            }))
        })
    }

    pub(super) const fn selected(self) -> SelectedWord<'a, Mor> {
        match self {
            Self::Authored(word) => word,
            Self::Correction(correction) => correction.selected,
        }
    }

    pub(super) const fn anchor_location(self) -> Option<crate::Location> {
        match self {
            Self::Authored(_) => None,
            Self::Correction(correction) => Some(correction.owner.location),
        }
    }
}

/// PHO and SIN select the original side of a replacement. Its admission
/// policy is independent of a cleaned nonempty projection.
#[derive(Clone, Copy)]
pub(super) enum SpokenWord<'a, D> {
    Authored(AdmittedSource<'a, D>),
    Original(SpokenOriginal<'a>),
}

impl<'a, D: PositionDomain> SpokenWord<'a, D> {
    pub(super) const fn authored(word: SelectedWord<'a, D>) -> Self {
        Self::Authored(word.source)
    }

    pub(super) fn from_replacement(entry: &'a ReplacedWord) -> Option<Self> {
        spoken_replacement(entry).map(Self::Original)
    }

    pub(super) const fn word(self) -> &'a Word {
        match self {
            Self::Authored(word) => word.raw.word(),
            Self::Original(original) => original.word(),
        }
    }

    pub(super) const fn location(self) -> crate::Location {
        match self {
            Self::Authored(word) => word.raw.location(),
            Self::Original(original) => original.word().location,
        }
    }
}

impl<D: PositionDomain> WriteChat for SpokenWord<'_, D> {
    fn write_chat<W: ChatWriter>(&self, writer: &mut W) -> Result<(), W::Error> {
        match self {
            Self::Authored(word) => word.raw.write_chat(writer),
            Self::Original(original) => original.word().write_chat(writer),
        }
    }
}

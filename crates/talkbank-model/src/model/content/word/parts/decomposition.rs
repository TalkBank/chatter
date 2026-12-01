//! A word read as its parts: the public decomposition API over
//! [`super::part_slots`], for consumers that render or rewrite a word part
//! by part (the pseudonymizer, a forced aligner, a translator), and the
//! builder of a word from admitted parts. Validation reads the same slots
//! through [`super::NoSpelling`] in the parent module and never calls this.

use super::super::{Word, WordContent, WordTextRefusal, WrittenWordBodyBuilder, WrittenWordText};
use super::{Join, PartMaterial, PartSlot, SlotSpelling, part_slots};
use crate::model::{EmptyText, NonEmptyStr, NonEmptyString};

/// What a whole word is made of, from the joins it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WordComposition {
    /// One part, no join.
    Simple,
    /// Parts joined only by `+`.
    Compound,
    /// Parts joined only by `_`.
    Linkage,
    /// Parts joined only by `~`.
    Cliticized,
    /// Parts joined by more than one kind of join (`ice+cream_truck`).
    Mixed,
}

/// The position of a part within its word. Minted only by [`WordParts`], so
/// a consumer that renders parts and folds results back holds the same
/// count it was given.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PartIndex(usize);

impl PartIndex {
    /// The 0-based position, for messages and for indexing a consumer's own
    /// per-part results.
    #[must_use]
    pub const fn get(self) -> usize {
        self.0
    }
}

/// A part's spelling as read: nonempty, borrowed from the word when one
/// leaf spells the whole part (`Santa`) and owned only when several do
/// (`(be)cause`, `wo⌈rd`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PartSpelling<'word> {
    Borrowed(NonEmptyStr<'word>),
    Owned(NonEmptyString),
}

impl PartSpelling<'_> {
    fn as_str(&self) -> &str {
        match self {
            Self::Borrowed(text) => text.as_str(),
            Self::Owned(text) => text.as_str(),
        }
    }
}

impl<'word> SlotSpelling<'word> for PartSpelling<'word> {
    fn start(text: NonEmptyStr<'word>) -> Self {
        Self::Borrowed(text)
    }

    /// A second contribution is the first point a part needs storage of
    /// its own.
    fn push(self, text: NonEmptyStr<'word>) -> Self {
        Self::Owned(match self {
            Self::Borrowed(first) => first.into_owned().with_suffix(text.as_str()),
            Self::Owned(spelling) => spelling.with_suffix(text.as_str()),
        })
    }
}

/// One lexical part of a word: the word items it touches and its material.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WordPart<'word> {
    items: &'word [WordContent],
    /// Where [`Self::items`] sit in the word's content.
    range: std::ops::Range<usize>,
    material: PartMaterial<PartSpelling<'word>>,
}

impl<'word> WordPart<'word> {
    /// The word items the part touches. A part that begins or ends inside a
    /// shortening (`a` and `bc` in `(a_b)c`) touches that whole shortening.
    #[must_use]
    pub const fn items(&self) -> &'word [WordContent] {
        self.items
    }

    /// Where [`Self::items`] sit in [`Word::content`]. Parts joined by a
    /// compound or clitic join never share an item, so a consumer that
    /// rewrites such a stretch in place (the pseudonymizer) splices by it.
    #[must_use]
    pub fn item_range(&self) -> std::ops::Range<usize> {
        self.range.clone()
    }

    /// The part's lexical material: spoken, with its spelling (markers left
    /// out and a shortening restored, so `(be)cause` is `because`), wholly
    /// omitted linkage text, or only repeated material.
    #[must_use]
    pub fn material(&self) -> PartMaterial<&str> {
        self.material.as_ref().map(PartSpelling::as_str)
    }

    /// The part's spelling as a value that outlives these parts: borrowed
    /// from the word when one leaf spells the part, copied only when several
    /// do. None for a part of only repeated material, which has no spelling.
    #[must_use]
    pub fn spelling_of_word(&self) -> Option<std::borrow::Cow<'word, str>> {
        let spelling = match &self.material {
            PartMaterial::Spoken(text) | PartMaterial::Omitted(text) => text,
            PartMaterial::Repeated => return None,
        };
        match spelling {
            PartSpelling::Borrowed(text) => Some(std::borrow::Cow::Borrowed(text.as_str())),
            PartSpelling::Owned(text) => Some(std::borrow::Cow::Owned(text.as_str().to_owned())),
        }
    }
}

/// Why a word cannot be read as parts: a part lacks the material required
/// by the surrounding joins.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("part {} lacks the lexical material required at its position", .0.get())]
pub struct EmptyWordPart(PartIndex);

impl EmptyWordPart {
    /// The empty part.
    #[must_use]
    pub const fn part(self) -> PartIndex {
        self.0
    }
}

/// Why a word cannot be read as parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum WordPartsRefusal {
    /// A part lacks the material required by the joins beside it
    /// (`un++do`, `Lady_and_`).
    #[error(transparent)]
    EmptyPart(#[from] EmptyWordPart),
    /// Every part is a wholly omitted component (`(how)_(about)`): the
    /// word says nothing, so it has no parts to render or rewrite.
    #[error("no part of the word is pronounced")]
    NothingPronounced,
}

/// A word's parts in order: a first part, then each later part with the join
/// before it. Nonempty by construction, and at least one part is pronounced:
/// a consumer never meets a word made only of omitted components.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WordParts<'word> {
    first: WordPart<'word>,
    rest: Vec<(Join, WordPart<'word>)>,
}

impl<'word> WordParts<'word> {
    /// Split `word` at its joins, in one pass over its lexical parts,
    /// refusing the first part that lacks the required material and a word
    /// with no pronounced part.
    pub(super) fn of(word: &'word Word) -> Result<Self, WordPartsRefusal> {
        let content = word.content();
        let mut pronounced = false;
        let mut admit = |index: usize, slot: PartSlot<'word, PartSpelling<'word>>| {
            let material = slot
                .admitted()
                .ok_or(EmptyWordPart(PartIndex(index)))?
                .map(PartSpelling::clone);
            pronounced |= material.is_pronounced();
            let range = slot.item_range();
            Ok::<_, WordPartsRefusal>(WordPart {
                items: &content[range.clone()],
                range,
                material,
            })
        };
        let (first, joined) = part_slots::<PartSpelling<'word>>(word);
        let first = admit(0, first)?;
        let rest = joined
            .enumerate()
            .map(|(index, (join, slot))| Ok((join, admit(index + 1, slot)?)))
            .collect::<Result<_, WordPartsRefusal>>()?;
        if pronounced {
            Ok(Self { first, rest })
        } else {
            Err(WordPartsRefusal::NothingPronounced)
        }
    }

    /// The first part.
    #[must_use]
    pub const fn first(&self) -> &WordPart<'word> {
        &self.first
    }

    /// Each part after the first, with the join before it.
    #[must_use]
    pub fn joined(&self) -> &[(Join, WordPart<'word>)] {
        &self.rest
    }

    /// Every part in order, with its index and the join before it (none for
    /// the first).
    pub fn iter(&self) -> impl Iterator<Item = (PartIndex, Option<Join>, &WordPart<'word>)> {
        std::iter::once((None, &self.first))
            .chain(self.rest.iter().map(|(join, part)| (Some(*join), part)))
            .enumerate()
            .map(|(index, (join, part))| (PartIndex(index), join, part))
    }

    /// What the whole word is made of.
    #[must_use]
    pub fn composition(&self) -> WordComposition {
        let mut joins = self.rest.iter().map(|(join, _)| *join);
        let Some(first) = joins.next() else {
            return WordComposition::Simple;
        };
        if joins.any(|join| join != first) {
            return WordComposition::Mixed;
        }
        match first {
            Join::Compound => WordComposition::Compound,
            Join::Linkage => WordComposition::Linkage,
            Join::Clitic => WordComposition::Cliticized,
        }
    }

    /// These parts as a linkage, when every join is `_` and every part is
    /// spoken (`Santa_Claus`).
    #[must_use]
    pub fn as_linkage(&self) -> Option<Linkage<'_>> {
        match self.composition() {
            WordComposition::Linkage => {}
            WordComposition::Simple
            | WordComposition::Compound
            | WordComposition::Cliticized
            | WordComposition::Mixed => return None,
        }
        // Each spelling borrows its part from `self`, so the spellings live
        // as long as this borrow of the parts.
        fn spoken<'parts>(part: &'parts WordPart<'_>) -> Option<&'parts str> {
            match part.material() {
                PartMaterial::Spoken(text) => Some(text),
                PartMaterial::Omitted(_) | PartMaterial::Repeated => None,
            }
        }
        let first = spoken(&self.first)?;
        let rest = self
            .rest
            .iter()
            .map(|(_, part)| spoken(part))
            .collect::<Option<Vec<_>>>()?;
        Some(Linkage { first, rest })
    }
}

/// A word's parts proven to be a linkage: two or more spoken parts, every
/// join `_`. Minted only by [`WordParts::as_linkage`], which reads each part's
/// spelling once.
#[derive(Clone, Debug)]
pub struct Linkage<'parts> {
    first: &'parts str,
    rest: Vec<&'parts str>,
}

impl Linkage<'_> {
    /// The linkage as written: its parts joined by `_` (`Santa_Claus`).
    #[must_use]
    pub fn spelling(&self) -> String {
        let mut text = String::from(self.first);
        for part in &self.rest {
            text.push(Join::Linkage.as_char());
            text.push_str(part);
        }
        text
    }
}

/// Lexical text admitted as one part of a joined word: written text free of
/// every character the symbol registry reserves for word structure, so it
/// cannot smuggle in a join (`+`, `_`, `~`) or any other marker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LexicalPart(WrittenWordText);

/// Why text cannot be one part of a joined word.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum LexicalPartRefusal {
    /// The text is empty.
    #[error("a word part cannot be empty")]
    Empty(#[from] EmptyText),
    /// The text holds a character reserved for word structure.
    #[error("a word part cannot contain {0:?}")]
    Reserved(char),
}

impl LexicalPart {
    /// Admit `text` as one word part.
    ///
    /// # Errors
    /// When it is empty or holds a character the symbol registry forbids in
    /// word text.
    pub fn new(text: impl AsRef<str>) -> Result<Self, LexicalPartRefusal> {
        // Word text's own admission first (empty, a join, a structure
        // delimiter), then the stricter orthographic class a part also keeps:
        // the registry's word-segment class, which a `@u` word's text need
        // not (`tʃɛ:`), so the two admissions differ by exactly that class.
        let text = match WrittenWordText::new(text) {
            Ok(text) => text,
            Err(WordTextRefusal::Empty) => return Err(LexicalPartRefusal::Empty(EmptyText)),
            Err(WordTextRefusal::Join(join)) => {
                return Err(LexicalPartRefusal::Reserved(join.as_char()));
            }
            Err(WordTextRefusal::Delimiter(delimiter)) => {
                return Err(LexicalPartRefusal::Reserved(delimiter));
            }
            Err(WordTextRefusal::Backslash) => return Err(LexicalPartRefusal::Reserved('\\')),
        };
        match text
            .as_ref()
            .chars()
            .find(|&character| !crate::generated::symbol_sets::is_word_segment_rest_char(character))
        {
            Some(reserved) => Err(LexicalPartRefusal::Reserved(reserved)),
            None => Ok(Self(text)),
        }
    }

    /// The part's text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_ref()
    }
}

impl Word {
    /// The word's parts, split at its compound, linkage and clitic joins.
    ///
    /// # Errors
    /// [`WordPartsRefusal::EmptyPart`] when a part holds no lexical material
    /// (`un++do`, `Lady_and_`), which validation reports as E233, and
    /// [`WordPartsRefusal::NothingPronounced`] when every part is a wholly
    /// omitted linkage component (`(how)_(about)`), which validation
    /// reports as E209.
    pub fn parts(&self) -> Result<WordParts<'_>, WordPartsRefusal> {
        WordParts::of(self)
    }

    /// A word written in parts: `first`, then each part with the join before
    /// it (`ice` + `cream`, `Santa` _ `Claus`), built through the producers'
    /// written-body route. The parts are admitted text, so the word holds
    /// exactly these parts and joins; for one part it is a plain word.
    ///
    /// The joins are built, not parsed, so they are unlocated.
    pub fn joined(
        location: impl Into<crate::Location>,
        first: LexicalPart,
        rest: impl IntoIterator<Item = (Join, LexicalPart)>,
    ) -> Self {
        let mut body = WrittenWordBodyBuilder::default();
        body.push_text(first.0);
        for (join, part) in rest {
            body.push_join(join);
            body.push_text(part.0);
        }
        Self::from_written_body(location, body.finish(), None, None)
    }
}

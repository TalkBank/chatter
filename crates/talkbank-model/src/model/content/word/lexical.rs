//! One owner of lexical contribution, retaining typed structure for editors.

use super::{CADelimiterType, ShorteningItem, WordContent, WordShortening};

/// How a typed word leaf contributes to lexical identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LexicalContribution<'word> {
    /// Text included in the word's cleaned lexical spelling, and spoken.
    Spoken(&'word str),
    /// Text inside a shortening (`be` in `(be)cause`): an omitted sound, so
    /// not spoken, but restored in the cleaned spelling (`because`).
    Omitted(&'word str),
    /// Text inside CA segment-repetition delimiters, excluded from cleaned text
    /// but still present in the transcription and relevant to privacy review.
    Repeated(&'word str),
    /// A linkage join (`_` in `Santa_Claus`), outside a repeated stretch. It
    /// is a join, not spoken text, but a linkage stays one token, so the
    /// cleaned spelling writes it as `_` (CLAN FREQ counts the
    /// word once): see [`LexicalContribution::cleaned_spelling`].
    Linkage,
    /// A structural marker, including compound and clitic boundaries and a
    /// linkage join inside a repeated stretch.
    Structural,
}

impl<'word> LexicalContribution<'word> {
    /// The text this contribution adds to the word's cleaned spelling: its
    /// spoken or omitted text, `_` for a linkage join, and nothing for
    /// repeated material or a marker. The one statement of what cleaned text
    /// keeps.
    #[must_use]
    pub const fn cleaned_spelling(self) -> Option<&'word str> {
        match self {
            Self::Spoken(text) | Self::Omitted(text) => Some(text),
            Self::Linkage => Some("_"),
            Self::Repeated(_) | Self::Structural => None,
        }
    }

    /// Whether this is pronounced material: spoken or repeated text that is
    /// not empty. An omitted sound and a marker are not. The one statement of
    /// what counts as material for prosodic placement and for a word part.
    #[must_use]
    pub const fn is_pronounced(self) -> bool {
        self.pronounced_text().is_some()
    }

    /// The pronounced text itself: spoken or repeated text that is not
    /// empty. [`Self::is_pronounced`] is whether there is any.
    #[must_use]
    pub const fn pronounced_text(self) -> Option<&'word str> {
        match self {
            Self::Spoken(text) | Self::Repeated(text) if !text.is_empty() => Some(text),
            Self::Spoken(_)
            | Self::Repeated(_)
            | Self::Omitted(_)
            | Self::Linkage
            | Self::Structural => None,
        }
    }
}

/// One leaf of a word as lexical reading walks it: a word item, or a piece
/// of a shortening, which the walk steps into (its opening parenthesis, each
/// body item, its closing parenthesis). Generated from the shortening tree,
/// so the parentheses always pair.
#[derive(Clone, Copy, Debug)]
pub enum WordLeaf<'word> {
    /// A word item that is not a shortening.
    Item(&'word WordContent),
    /// A shortening's opening parenthesis.
    ShorteningOpen(&'word WordShortening),
    /// One item of a shortening's body.
    ShorteningItem(&'word ShorteningItem),
    /// A shortening's closing parenthesis.
    ShorteningClose(&'word WordShortening),
}

/// A borrowed leaf classified in the context of its owning word.
///
/// Private construction prevents a caller from attaching a classification from
/// a different word. The content remains available: cleaning must not erase the
/// information an editor needs to preserve compound, clitic or prosodic markers.
pub struct WordLexicalPart<'word> {
    leaf: WordLeaf<'word>,
    /// The word item this leaf is, or is inside.
    item: &'word WordContent,
    item_index: usize,
    contribution: LexicalContribution<'word>,
}

impl<'word> WordLexicalPart<'word> {
    /// The leaf, a word item or a piece of a shortening.
    #[must_use]
    pub const fn leaf(&self) -> WordLeaf<'word> {
        self.leaf
    }

    /// The word item this leaf is, or (for a piece of a shortening) the
    /// shortening it is inside, with no copying or normalization.
    #[must_use]
    pub const fn content(&self) -> &'word WordContent {
        self.item
    }

    /// The position of [`Self::content`] in the word's items.
    #[must_use]
    pub const fn item_index(&self) -> usize {
        self.item_index
    }

    /// Its contribution under the owning word's CA repetition and shortening
    /// context.
    #[must_use]
    pub const fn contribution(&self) -> LexicalContribution<'word> {
        self.contribution
    }
}

enum RepetitionState {
    Outside,
    Inside,
}

/// A shortening the walk is inside: the item holding it, and its body left.
struct OpenShortening<'word> {
    item: &'word WordContent,
    item_index: usize,
    shortening: &'word WordShortening,
    body: std::slice::Iter<'word, ShorteningItem>,
}

/// Ordered lexical view of a word, constructed by [`super::Word::lexical_parts`].
/// Repetition state travels across all leaves, including compound boundaries,
/// and the walk steps into each shortening.
pub struct WordLexicalParts<'word> {
    items: std::iter::Enumerate<std::slice::Iter<'word, WordContent>>,
    repetition: RepetitionState,
    shortening: Option<OpenShortening<'word>>,
}

impl<'word> WordLexicalParts<'word> {
    pub(super) fn new(content: &'word [WordContent]) -> Self {
        Self {
            items: content.iter().enumerate(),
            repetition: RepetitionState::Outside,
            shortening: None,
        }
    }

    /// Text classified by the repetition context: `spoken` outside a
    /// repeated stretch, `Repeated` inside one.
    fn text(
        &self,
        text: &'word str,
        spoken: fn(&'word str) -> LexicalContribution<'word>,
    ) -> LexicalContribution<'word> {
        match self.repetition {
            RepetitionState::Outside => spoken(text),
            RepetitionState::Inside => LexicalContribution::Repeated(text),
        }
    }

    /// A linkage join, by the repetition context.
    fn linkage(&self) -> LexicalContribution<'word> {
        match self.repetition {
            RepetitionState::Outside => LexicalContribution::Linkage,
            RepetitionState::Inside => LexicalContribution::Structural,
        }
    }

    /// The next piece of the open shortening, or its close.
    fn shortening_leaf(&mut self, open: OpenShortening<'word>) -> WordLexicalPart<'word> {
        let OpenShortening {
            item,
            item_index,
            shortening,
            mut body,
        } = open;
        let Some(piece) = body.next() else {
            return WordLexicalPart {
                leaf: WordLeaf::ShorteningClose(shortening),
                item,
                item_index,
                contribution: LexicalContribution::Structural,
            };
        };
        let contribution = match piece {
            ShorteningItem::Text(text) => self.text(text.as_ref(), LexicalContribution::Omitted),
            ShorteningItem::Linkage(_) => self.linkage(),
        };
        self.shortening = Some(OpenShortening {
            item,
            item_index,
            shortening,
            body,
        });
        WordLexicalPart {
            leaf: WordLeaf::ShorteningItem(piece),
            item,
            item_index,
            contribution,
        }
    }
}

impl<'word> Iterator for WordLexicalParts<'word> {
    type Item = WordLexicalPart<'word>;

    fn next(&mut self) -> Option<Self::Item> {
        if let Some(open) = self.shortening.take() {
            return Some(self.shortening_leaf(open));
        }
        let (item_index, content) = self.items.next()?;
        let contribution = match content {
            WordContent::Text(text) => self.text(text.as_ref(), LexicalContribution::Spoken),
            WordContent::Phonetic(text) => self.text(text.as_ref(), LexicalContribution::Spoken),
            WordContent::Shortening(shortening) => {
                self.shortening = Some(OpenShortening {
                    item: content,
                    item_index,
                    shortening,
                    body: shortening.body().iter(),
                });
                return Some(WordLexicalPart {
                    leaf: WordLeaf::ShorteningOpen(shortening),
                    item: content,
                    item_index,
                    contribution: LexicalContribution::Structural,
                });
            }
            WordContent::LinkageMarker(_) => self.linkage(),
            WordContent::CADelimiter(delimiter) => {
                if delimiter.delimiter_type == CADelimiterType::SegmentRepetition {
                    self.repetition = match self.repetition {
                        RepetitionState::Outside => RepetitionState::Inside,
                        RepetitionState::Inside => RepetitionState::Outside,
                    };
                }
                LexicalContribution::Structural
            }
            WordContent::OverlapPoint(_)
            | WordContent::CAElement(_)
            | WordContent::StressMarker(_)
            | WordContent::Lengthening(_)
            | WordContent::SyllablePause(_)
            | WordContent::UnderlineBegin(_)
            | WordContent::UnderlineEnd(_)
            | WordContent::CompoundMarker(_)
            | WordContent::CliticBoundary(_) => LexicalContribution::Structural,
        };
        Some(WordLexicalPart {
            leaf: WordLeaf::Item(content),
            item: content,
            item_index,
            contribution,
        })
    }
}

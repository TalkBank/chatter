//! A word's lexical parts and the joins between them.
//!
//! A CHAT word can be written in several parts: a compound joins them with
//! `+` (`ice+cream`), a linkage with `_` (`Santa_Claus`, `how_about`), and a
//! clitic boundary with `~` (`le~ha`). Each join is its own word item in the
//! model, so the parts are a fact of the parsed structure. This module is the
//! one place that reads them, so a consumer (a forced aligner that wants the
//! parts, a translator that wants them joined by spaces) chooses a rendering
//! from typed parts instead of scanning text for `+`, `_` or `~`.
//!
//! ```text
//! Santa_Claus  ->  [Text Santa] [Linkage] [Text Claus]
//!              ->  part 0 "Santa", Linkage, part 1 "Claus"
//! ```
//!
//! A part's spelling comes from [`super::Word::lexical_parts`], the one owner
//! of lexical contribution, so CA repetition and shortenings are handled once:
//! `(be)cause` is one part spelled `because`. A `_` inside a shortening
//! (`(a_b)c`) is the same linkage item as anywhere else, so it splits the
//! word into `a` and `bc`.
//!
//! A slot records its material as a [`PartMaterial`], or none. A linkage can
//! contain wholly omitted components. A compound or clitic join requires
//! pronounced material beside it. The splitter serves both [`Word::parts`]
//! and validation.

use super::{Word, WordContent};
use crate::model::NonEmptyStr;

mod decomposition;

pub use decomposition::{
    EmptyWordPart, LexicalPart, LexicalPartRefusal, Linkage, PartIndex, WordComposition, WordPart,
    WordParts, WordPartsRefusal,
};

/// How a part is joined to the part before it. Closed: a new join in the
/// grammar breaks every exhaustive match on this enum.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Join {
    /// `+`: a compound (`ice+cream`).
    Compound,
    /// `_`: a linkage, one word written in parts (`Santa_Claus`).
    Linkage,
    /// `~`: a clitic boundary (`le~ha`).
    Clitic,
}

impl Join {
    /// Every join. The compile-time checks below walk this list.
    pub const ALL: [Self; 3] = [Self::Compound, Self::Linkage, Self::Clitic];

    /// The join's CHAT spelling.
    #[must_use]
    pub const fn as_char(self) -> char {
        match self {
            Self::Compound => '+',
            Self::Linkage => '_',
            Self::Clitic => '~',
        }
    }

    /// The join a byte of written text spells, if it spells one. Every join
    /// is ASCII, so a byte test finds one in UTF-8 text: no byte of a
    /// multi-byte character is ASCII.
    #[must_use]
    pub const fn of_byte(byte: u8) -> Option<Self> {
        match byte {
            b'+' => Some(Self::Compound),
            b'_' => Some(Self::Linkage),
            b'~' => Some(Self::Clitic),
            _ => None,
        }
    }

    /// This join as a word item built, not parsed, so unlocated.
    pub(crate) fn unlocated_item(self) -> WordContent {
        let unlocated = crate::Location::Unlocated;
        match self {
            Self::Compound => {
                WordContent::CompoundMarker(super::WordCompoundMarker::new(unlocated))
            }
            Self::Linkage => WordContent::LinkageMarker(super::WordLinkageMarker::new(unlocated)),
            Self::Clitic => WordContent::CliticBoundary(super::WordCliticBoundary::new(unlocated)),
        }
    }

    /// The join a lexical leaf is, if it is one: a join item, or a `_` inside
    /// a shortening, the same join.
    pub(crate) const fn of_leaf(leaf: super::WordLeaf<'_>) -> Option<Self> {
        match leaf {
            super::WordLeaf::Item(content) => Self::of(content),
            super::WordLeaf::ShorteningItem(super::ShorteningItem::Linkage(_)) => {
                Some(Self::Linkage)
            }
            super::WordLeaf::ShorteningItem(super::ShorteningItem::Text(_))
            | super::WordLeaf::ShorteningOpen(_)
            | super::WordLeaf::ShorteningClose(_) => None,
        }
    }

    /// The join a word item is, if it is one.
    const fn of(content: &WordContent) -> Option<Self> {
        match content {
            WordContent::CompoundMarker(_) => Some(Self::Compound),
            WordContent::LinkageMarker(_) => Some(Self::Linkage),
            WordContent::CliticBoundary(_) => Some(Self::Clitic),
            WordContent::Text(_)
            | WordContent::Phonetic(_)
            | WordContent::Shortening(_)
            | WordContent::OverlapPoint(_)
            | WordContent::CAElement(_)
            | WordContent::CADelimiter(_)
            | WordContent::StressMarker(_)
            | WordContent::Lengthening(_)
            | WordContent::SyllablePause(_)
            | WordContent::UnderlineBegin(_)
            | WordContent::UnderlineEnd(_) => None,
        }
    }
}

/// Ties the two spellings of a join and the symbol registry together, when
/// this crate compiles: [`Join::of_byte`] reads back each [`Join::as_char`],
/// and the registry's word-segment class (which both parsers lex word text
/// by) refuses every join, so parsed word text never holds one and a join is
/// always its own word item.
const _: () = {
    let mut at = 0;
    while at < Join::ALL.len() {
        let join = Join::ALL[at];
        let spelling = join.as_char();
        assert!(spelling.is_ascii(), "a join is spelled in ASCII");
        assert!(
            matches!(Join::of_byte(spelling as u8), Some(read) if read as u8 == join as u8),
            "Join::of_byte reads back Join::as_char"
        );
        assert!(
            !crate::generated::symbol_sets::is_word_segment_rest_char(spelling),
            "the registry's word-segment class refuses every join"
        );
        at += 1;
    }
};

/// What a slot reader keeps of a part's spelled contributions. The parts
/// API spells each part ([`decomposition::PartSpelling`]); validation (E232,
/// E233) needs only emptiness and edges, so it reads with [`NoSpelling`] and
/// allocates nothing. A spelling exists only once a nonempty contribution
/// starts it, so a value of the reader's type is never an empty spelling.
pub(crate) trait SlotSpelling<'word>: Sized {
    /// Begin a spelling with its first contribution.
    fn start(text: NonEmptyStr<'word>) -> Self;
    /// Add a later contribution.
    #[must_use]
    fn push(self, text: NonEmptyStr<'word>) -> Self;
}

/// The reading validation uses: no spelling at all.
#[derive(Clone, Copy)]
pub(crate) struct NoSpelling;

impl<'word> SlotSpelling<'word> for NoSpelling {
    fn start(_text: NonEmptyStr<'word>) -> Self {
        Self
    }

    fn push(self, _text: NonEmptyStr<'word>) -> Self {
        self
    }
}

/// What a part's lexical material is. `S` is how its spelling is held: a
/// `&str` from [`WordPart::material`], the reader's own spelling while a
/// word is split, nothing at all for validation.
///
/// The one statement of a part's material: the slot reader builds it leaf
/// by leaf, admission passes it through, and [`WordPart`] stores it. A part
/// with no material at all has none of these, so it is an absent value and
/// never a fourth variant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartMaterial<S> {
    /// Pronounced material, with the part's nonempty cleaned spelling: its
    /// spoken contributions, markers left out and a shortening restored.
    Spoken(S),
    /// A wholly omitted component, with its written text. Admitted only in
    /// a linkage (`(how)` in `(how)_about`).
    Omitted(S),
    /// Only CA segment repetition (`↫w-w-w↫` in the filler `&-↫w-w-w↫`):
    /// pronounced material, so the part is not empty, but cleaned text
    /// leaves it out, so the part has no spelling.
    Repeated,
}

impl<S> PartMaterial<S> {
    /// Whether any of the part is pronounced: every kind but a wholly
    /// omitted component.
    #[must_use]
    pub const fn is_pronounced(&self) -> bool {
        match self {
            Self::Spoken(_) | Self::Repeated => true,
            Self::Omitted(_) => false,
        }
    }

    /// The same material with its spelling read another way.
    pub(crate) fn map<T>(self, spell: impl FnOnce(S) -> T) -> PartMaterial<T> {
        match self {
            Self::Spoken(text) => PartMaterial::Spoken(spell(text)),
            Self::Omitted(text) => PartMaterial::Omitted(spell(text)),
            Self::Repeated => PartMaterial::Repeated,
        }
    }

    /// The material by reference.
    pub(crate) const fn as_ref(&self) -> PartMaterial<&S> {
        match self {
            Self::Spoken(text) => PartMaterial::Spoken(text),
            Self::Omitted(text) => PartMaterial::Omitted(text),
            Self::Repeated => PartMaterial::Repeated,
        }
    }
}

/// A slot's material after one more leaf, from what that leaf contributes:
/// whether it is pronounced and the text it adds to the cleaned spelling,
/// both [`super::LexicalContribution`]'s own statements. Pronounced material
/// makes the part spoken, or repeated while nothing spells it. Text that is
/// not pronounced is an omitted sound: it spells the part and leaves a part
/// with nothing pronounced omitted.
fn material_after<'word, S: SlotSpelling<'word>>(
    material: Option<PartMaterial<S>>,
    pronounced: bool,
    spelled: Option<NonEmptyStr<'word>>,
) -> Option<PartMaterial<S>> {
    use PartMaterial::{Omitted, Repeated, Spoken};
    let spelling = |before: Option<S>, text: NonEmptyStr<'word>| match before {
        Some(spelling) => spelling.push(text),
        None => S::start(text),
    };
    match (material, pronounced, spelled) {
        (material, false, None) => material,
        (None | Some(Repeated), true, None) => Some(Repeated),
        (None | Some(Repeated), true, Some(text)) | (Some(Repeated), false, Some(text)) => {
            Some(Spoken(spelling(None, text)))
        }
        (Some(Spoken(before) | Omitted(before)), true, None) => Some(Spoken(before)),
        (Some(Spoken(before) | Omitted(before)), true, Some(text))
        | (Some(Spoken(before)), false, Some(text)) => Some(Spoken(spelling(Some(before), text))),
        (None, false, Some(text)) => Some(Omitted(spelling(None, text))),
        (Some(Omitted(before)), false, Some(text)) => Some(Omitted(spelling(Some(before), text))),
    }
}

/// Where a part sits relative to the joins in its original word.
#[derive(Clone, Copy)]
pub(crate) enum PartPosition {
    /// The word has no joins.
    Only,
    /// Before the first join.
    First(Join),
    /// Between a preceding and following join.
    Between(Join, Join),
    /// After the last join.
    Last(Join),
}

impl PartPosition {
    const fn from_joins(before: Option<Join>, after: Option<Join>) -> Self {
        match (before, after) {
            (None, None) => Self::Only,
            (None, Some(after)) => Self::First(after),
            (Some(before), None) => Self::Last(before),
            (Some(before), Some(after)) => Self::Between(before, after),
        }
    }

    const fn admits_omission(self) -> bool {
        matches!(
            self,
            Self::First(Join::Linkage)
                | Self::Between(Join::Linkage, Join::Linkage)
                | Self::Last(Join::Linkage)
        )
    }
}

/// What stands at one edge of a part, past any marker that does not divide
/// lexical material (stress, overlap, lengthening, CA marks): what a `_`
/// beside that edge touches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PartEdge {
    /// Nothing but markers.
    Absent,
    /// Text, by its character at this edge (a byte: the marks a `_` may not
    /// touch are ASCII).
    Text(u8),
    /// A shortening's opening parenthesis.
    Opening,
    /// A shortening's closing parenthesis.
    Closing,
    /// A phonetic form.
    Phonetic,
}

/// One observed lexical slot and its neighbors, produced in the same pass.
pub(crate) struct PartSlot<'word, S: SlotSpelling<'word>> {
    items: std::ops::Range<usize>,
    first: PartEdge,
    last: PartEdge,
    /// The slot's material; none for a slot that holds only markers.
    material: Option<PartMaterial<S>>,
    pub(crate) position: PartPosition,
    word: std::marker::PhantomData<&'word Word>,
}

impl<'word, S: SlotSpelling<'word>> PartSlot<'word, S> {
    /// Whether written material stands at this side of a join.
    pub(crate) const fn has_material(&self) -> bool {
        self.material.is_some()
    }

    /// The material this slot may hold at its position, if it holds it: the
    /// one admission judgment, shared by validation and decomposition. A
    /// wholly omitted component is admitted only beside linkage joins.
    pub(crate) fn admitted(&self) -> Option<PartMaterial<&S>> {
        match self.material.as_ref()?.as_ref() {
            PartMaterial::Omitted(_) if !self.position.admits_omission() => None,
            material @ (PartMaterial::Spoken(_)
            | PartMaterial::Omitted(_)
            | PartMaterial::Repeated) => Some(material),
        }
    }

    /// The word items this slot touches.
    fn item_range(&self) -> std::ops::Range<usize> {
        self.items.clone()
    }

    /// What stands at the part's start.
    pub(crate) const fn first_edge(&self) -> PartEdge {
        self.first
    }

    /// What stands at the part's end.
    pub(crate) const fn last_edge(&self) -> PartEdge {
        self.last
    }
}

/// The one pass over a word's lexical leaves that reads its part slots.
struct SlotReader<'word, S> {
    leaves: super::WordLexicalParts<'word>,
    /// Where the next part's items start when it has no leaf of its own.
    next_start: usize,
    spelling: std::marker::PhantomData<S>,
}

impl<'word, S: SlotSpelling<'word>> SlotReader<'word, S> {
    /// Read one part: its slot, and the join that ends it (none at the
    /// word's end).
    fn read(&mut self, before: Option<Join>) -> (PartSlot<'word, S>, Option<Join>) {
        let mut material = None;
        let mut items: Option<std::ops::Range<usize>> = None;
        let (mut first, mut last) = (PartEdge::Absent, PartEdge::Absent);
        let mut join = None;
        for leaf in self.leaves.by_ref() {
            let item = leaf.item_index();
            if let Some(found) = Join::of_leaf(leaf.leaf()) {
                // A join item ends the part before it; a `_` inside a
                // shortening ends it inside that shortening's item.
                self.next_start = match leaf.leaf() {
                    super::WordLeaf::Item(_) => item + 1,
                    super::WordLeaf::ShorteningOpen(_)
                    | super::WordLeaf::ShorteningItem(_)
                    | super::WordLeaf::ShorteningClose(_) => item,
                };
                join = Some(found);
                break;
            }
            items = Some(match items {
                Some(range) => range.start..item + 1,
                None => item..item + 1,
            });
            if let Some(edges) = PartEdge::of(leaf.leaf()) {
                if first == PartEdge::Absent {
                    first = edges.0;
                }
                last = edges.1;
            }
            let contribution = leaf.contribution();
            // An empty contribution (a recovered empty leaf) spells nothing.
            let spelled = contribution
                .cleaned_spelling()
                .and_then(|text| NonEmptyStr::new(text).ok());
            material = material_after(material, contribution.is_pronounced(), spelled);
        }
        let slot = PartSlot {
            // A part with no leaf of its own sits where the next one starts.
            items: items.unwrap_or(self.next_start..self.next_start),
            first,
            last,
            material,
            position: PartPosition::from_joins(before, join),
            word: std::marker::PhantomData,
        };
        (slot, join)
    }
}

impl PartEdge {
    /// The edges a leaf presents from the left and from the right, or none
    /// for a marker that does not divide lexical material.
    fn of(leaf: super::WordLeaf<'_>) -> Option<(Self, Self)> {
        let text = |text: &str| {
            let bytes = text.as_bytes();
            Some((Self::Text(*bytes.first()?), Self::Text(*bytes.last()?)))
        };
        match leaf {
            super::WordLeaf::Item(WordContent::Text(value))
            | super::WordLeaf::ShorteningItem(super::ShorteningItem::Text(value)) => {
                text(value.as_ref())
            }
            super::WordLeaf::Item(WordContent::Phonetic(_)) => {
                Some((Self::Phonetic, Self::Phonetic))
            }
            super::WordLeaf::ShorteningOpen(_) => Some((Self::Opening, Self::Opening)),
            super::WordLeaf::ShorteningClose(_) => Some((Self::Closing, Self::Closing)),
            super::WordLeaf::Item(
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
                | WordContent::LinkageMarker(_),
            )
            | super::WordLeaf::ShorteningItem(super::ShorteningItem::Linkage(_)) => None,
        }
    }
}

/// Every part slot after the first, each with the join before it.
pub(crate) struct JoinedSlots<'word, S> {
    reader: SlotReader<'word, S>,
    /// The join that ended the last slot read; none once the word is read.
    pending: Option<Join>,
}

impl<'word, S: SlotSpelling<'word>> Iterator for JoinedSlots<'word, S> {
    type Item = (Join, PartSlot<'word, S>);

    fn next(&mut self) -> Option<Self::Item> {
        let join = self.pending.take()?;
        let (slot, next) = self.reader.read(Some(join));
        self.pending = next;
        Some((join, slot))
    }
}

/// A word's part slots, read with the spelling `S`: the first, then each
/// later one with its join. A word always has a first part, so the split
/// cannot be empty.
pub(crate) fn part_slots<'word, S: SlotSpelling<'word>>(
    word: &'word Word,
) -> (PartSlot<'word, S>, JoinedSlots<'word, S>) {
    let mut reader = SlotReader {
        leaves: word.lexical_parts(),
        next_start: 0,
        spelling: std::marker::PhantomData,
    };
    let (first, pending) = reader.read(None);
    (first, JoinedSlots { reader, pending })
}

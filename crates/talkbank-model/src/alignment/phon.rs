//! Bindings of the Phon companion tiers to their source tiers.
//!
//! `%modsyl` binds its words to `%mod` items, `%phosyl` to `%pho` items, and
//! `%phoaln` binds each of its words to a D5 slot of `%mod` and `%pho`
//! together. None of these is a main-tier alignment, so none of them uses
//! [`MainWordIndex`](super::MainWordIndex): each binding names the index
//! spaces it really joins, and the compiler refuses to index the main tier
//! with it. A position is turned into an item only through the typed
//! accessors on [`Utterance`](crate::model::Utterance) (`mod_item`,
//! `pho_item`) and [`SylTier::word`](crate::model::dependent_tier::SylTier::word).
//!
//! Nothing here holds a diagnostic. A binding carries positions and counts;
//! the rules that judge them (1.4, 2.5) are stated by validation, from the
//! tiers as they are when it runs. JSON therefore cannot supply a
//! diagnostic of its own choosing through a binding.
//!
//! Specification: <https://github.com/speechmetrics/phon-chat-tiers/tree/c9fc896612fe251e4b147e32e1a8c97904335f83>

use std::marker::PhantomData;
use std::num::NonZeroUsize;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talkbank_derive::SpanShift;

use super::indices::{ModItemIndex, PhoItemIndex, PhoalnWordIndex, SylWordIndex};
use crate::model::dependent_tier::PhonItemIndex;
use crate::model::required_field::Required;
use crate::{ParseError, Span, SpanShift};

/// The two word counts of a syllabification tier and its source tier, when
/// they differ (Phon rule 1.4).
///
/// A fact, not a diagnostic: validation states the rule from the tiers
/// themselves, and a binding carries only these two numbers. The counts are
/// never equal; a value read from JSON with equal counts is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(try_from = "SylCountsWire", into = "SylCountsWire")]
#[schemars(with = "SylCountsWire")]
pub struct SylCountMismatch {
    words: usize,
    source_words: usize,
}

impl SylCountMismatch {
    /// The two counts, when they differ.
    pub(crate) fn of(words: usize, source_words: usize) -> Option<Self> {
        (words != source_words).then_some(Self {
            words,
            source_words,
        })
    }

    /// How many words the `%modsyl` or `%phosyl` tier has.
    #[must_use]
    pub const fn words(self) -> usize {
        self.words
    }

    /// How many words its source tier (`%mod` or `%pho`) has.
    #[must_use]
    pub const fn source_words(self) -> usize {
        self.source_words
    }
}

/// The JSON shape of a [`SylCountMismatch`].
#[derive(Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "SylCountMismatch")]
#[serde(deny_unknown_fields)]
struct SylCountsWire {
    /// Word count of the `%modsyl` or `%phosyl` tier.
    words: usize,
    /// Word count of its source tier. Never equal to `words`.
    source_words: usize,
}

/// Two counts offered as a mismatch that are in fact equal.
#[derive(Debug, thiserror::Error)]
#[error("a count mismatch needs two different counts; both are {0}")]
struct EqualCounts(usize);

impl TryFrom<SylCountsWire> for SylCountMismatch {
    type Error = EqualCounts;

    fn try_from(wire: SylCountsWire) -> Result<Self, EqualCounts> {
        Self::of(wire.words, wire.source_words).ok_or(EqualCounts(wire.words))
    }
}

impl From<SylCountMismatch> for SylCountsWire {
    fn from(mismatch: SylCountMismatch) -> Self {
        Self {
            words: mismatch.words,
            source_words: mismatch.source_words,
        }
    }
}

/// The words of a syllabification tier bound to the items of its source
/// tier (Phon rule 1.4 pairs them one to one, in order).
///
/// `I` is the index space of the source tier: [`ModItemIndex`] for `%modsyl`,
/// [`PhoItemIndex`] for `%phosyl`, and nothing else ([`PhonItemIndex`] is
/// sealed). The pairing is by position, so what is
/// held is the two word counts and nothing else: how many words are bound
/// (the smaller count) and whether the tiers disagree on length (the counts
/// differ) are both read from them, and cannot contradict each other.
/// [`Self::source_of`] is the one reading of the pairing.
///
/// On the wire the bound words are written out as rows,
/// `{"source_index": n, "target_index": n}` (the companion word, then the
/// source item), under `pairs`, and `count_mismatch` is `null` or the two
/// differing counts. A document whose rows are anything but the positional
/// pairing those counts imply is refused.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(
    try_from = "SylBindingsWire<I>",
    bound(deserialize = "I: Deserialize<'de>")
)]
pub struct SylBindings<I: PhonItemIndex> {
    /// How many words the companion tier has.
    words: usize,
    /// How many words its source tier has.
    source_words: usize,
    index: PhantomData<fn() -> I>,
}

impl<I: PhonItemIndex> SylBindings<I> {
    /// The binding of an admitted syllabification tier with `words` words
    /// to a source tier with `source_words` words.
    pub(crate) fn new(words: usize, source_words: usize) -> Self {
        Self {
            words,
            source_words,
            index: PhantomData,
        }
    }

    /// How many words of the companion tier are bound to a source item: the
    /// length of the shorter tier.
    #[must_use]
    pub fn bound_words(&self) -> usize {
        self.words.min(self.source_words)
    }

    /// The two word counts (Phon rule 1.4), when the companion and its
    /// source disagree on length. Validation reports the rule; the counts
    /// are held here so the binding can say whether it is complete
    /// ([`PhonBinding::is_complete`]).
    #[must_use]
    pub fn count_mismatch(&self) -> Option<SylCountMismatch> {
        SylCountMismatch::of(self.words, self.source_words)
    }

    /// The source item `word` is bound to, or `None` for a word past the end
    /// of the source tier.
    #[must_use]
    pub fn source_of(&self, word: SylWordIndex) -> Option<I> {
        (word.as_usize() < self.bound_words()).then(|| I::from(word.as_usize()))
    }
}

impl<I: PhonItemIndex + JsonSchema> JsonSchema for SylBindings<I> {
    // Named for the source index space, so the `%modsyl` and `%phosyl`
    // definitions say which is which.
    fn schema_name() -> std::borrow::Cow<'static, str> {
        format!("SylBindingsTo{}", I::schema_name()).into()
    }

    fn schema_id() -> std::borrow::Cow<'static, str> {
        format!("talkbank_model::SylBindings<{}>", I::schema_id()).into()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        SylBindingsWire::<I>::json_schema(generator)
    }
}

/// The JSON shape of [`SylBindings`]: one row per bound word.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "SylBindingsTo{I}")]
#[serde(deny_unknown_fields)]
struct SylBindingsWire<I> {
    /// One row per bound word, in order: row `n` binds word `n` to item `n`.
    pairs: Vec<SylBindingRow<I>>,
    /// The two word counts when they differ (Phon rule 1.4), or `null` when
    /// the tiers agree on length. The smaller count is the number of rows.
    count_mismatch: Required<Option<SylCountMismatch>>,
}

/// One row of [`SylBindingsWire`]. The fields keep the names every alignment
/// row uses: `source_index` for the companion word and `target_index` for
/// the source item. Both are always present.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "SylBindingTo{I}")]
#[serde(deny_unknown_fields)]
struct SylBindingRow<I> {
    /// The word of the `%modsyl` or `%phosyl` tier.
    source_index: SylWordIndex,
    /// The item of the source tier it is bound to.
    target_index: I,
}

/// A syllabification binding document that contradicts itself.
#[derive(Debug, thiserror::Error)]
enum InconsistentSylBindings {
    /// A `pairs` list that is not the positional pairing of a
    /// syllabification tier with its source.
    #[error(
        "syllabification binding row {row} must bind word {row} to source item {row}; found word {word} bound to item {item}"
    )]
    NotPositional {
        row: usize,
        word: usize,
        item: usize,
    },
    /// The rows are not as many as the shorter of the two stated counts.
    #[error(
        "a syllabification binding of {words} words to {source_words} source words has {expected} rows; found {rows}"
    )]
    RowCount {
        words: usize,
        source_words: usize,
        expected: usize,
        rows: usize,
    },
}

impl<I: PhonItemIndex> TryFrom<SylBindingsWire<I>> for SylBindings<I> {
    type Error = InconsistentSylBindings;

    fn try_from(wire: SylBindingsWire<I>) -> Result<Self, InconsistentSylBindings> {
        for (row, binding) in wire.pairs.iter().enumerate() {
            let (word, item) = (binding.source_index.as_usize(), binding.target_index.into());
            if (word, item) != (row, row) {
                return Err(InconsistentSylBindings::NotPositional { row, word, item });
            }
        }
        let rows = wire.pairs.len();
        let bindings = match wire.count_mismatch.0 {
            // No mismatch: both tiers have as many words as there are rows.
            None => Self::new(rows, rows),
            Some(mismatch) => Self::new(mismatch.words(), mismatch.source_words()),
        };
        if bindings.bound_words() != rows {
            return Err(InconsistentSylBindings::RowCount {
                words: bindings.words,
                source_words: bindings.source_words,
                expected: bindings.bound_words(),
                rows,
            });
        }
        Ok(bindings)
    }
}

impl<I: PhonItemIndex> From<&SylBindings<I>> for SylBindingsWire<I> {
    fn from(bindings: &SylBindings<I>) -> Self {
        Self {
            pairs: (0..bindings.bound_words())
                .map(|position| SylBindingRow {
                    source_index: SylWordIndex::new(position),
                    target_index: I::from(position),
                })
                .collect(),
            count_mismatch: Required(bindings.count_mismatch()),
        }
    }
}

/// Written as its rows and its count mismatch, from a borrow.
impl<I: PhonItemIndex + Serialize> Serialize for SylBindings<I> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        SylBindingsWire::from(self).serialize(serializer)
    }
}

/// The source items of one D5 slot, as positions.
///
/// A D5 slot holds a `%mod` item, a `%pho` item, or both. D5 pairs the two
/// tiers' items by position, so a slot holds one item alone only past the
/// end of the other tier. There is no slot with neither, so there is no
/// variant for one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhoalnSlot {
    /// The slot holds an item of each source tier.
    Both {
        /// The `%mod` item.
        model: ModItemIndex,
        /// The `%pho` item.
        actual: PhoItemIndex,
    },
    /// The slot holds a `%mod` item alone: a model word past the end of
    /// `%pho`.
    ModelOnly(ModItemIndex),
    /// The slot holds a `%pho` item alone: an actual word past the end of
    /// `%mod`.
    ActualOnly(PhoItemIndex),
}

impl PhoalnSlot {
    /// The `%mod` item of this slot, when it has one.
    #[must_use]
    pub const fn model(self) -> Option<ModItemIndex> {
        match self {
            Self::Both { model, .. } | Self::ModelOnly(model) => Some(model),
            Self::ActualOnly(_) => None,
        }
    }

    /// The `%pho` item of this slot, when it has one.
    #[must_use]
    pub const fn actual(self) -> Option<PhoItemIndex> {
        match self {
            Self::Both { actual, .. } | Self::ActualOnly(actual) => Some(actual),
            Self::ModelOnly(_) => None,
        }
    }
}

/// What one authored `%phoaln` word is bound to under definition D5: the
/// slot it occupies, or nothing.
///
/// An authored word beyond the last slot is bound to nothing, and that is
/// its own variant, never a row of two absent indices. A row is what
/// [`PhoalnBindings::row`] answers; a binding stores only the slots of its
/// bound words, so a surplus row can stand nowhere but after them.
///
/// On the wire a row is `{"source_index": .., "target_index": ..}` with the
/// `%mod` position first; an absent side is `null`, and a surplus word is
/// two nulls.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(from = "PhoalnRowWire", into = "PhoalnRowWire")]
#[schemars(with = "PhoalnRowWire")]
pub enum PhoalnRow {
    /// The word occupies this slot.
    Bound(PhoalnSlot),
    /// The authored word has no slot: the tier has more words than the
    /// sources define slots (Phon rule 2.5).
    Surplus,
}

impl PhoalnRow {
    /// The `%mod` item this word is bound to, when its slot has one.
    #[must_use]
    pub const fn model(self) -> Option<ModItemIndex> {
        match self {
            Self::Bound(slot) => slot.model(),
            Self::Surplus => None,
        }
    }

    /// The `%pho` item this word is bound to, when its slot has one.
    #[must_use]
    pub const fn actual(self) -> Option<PhoItemIndex> {
        match self {
            Self::Bound(slot) => slot.actual(),
            Self::Surplus => None,
        }
    }
}

/// The JSON shape of a [`PhoalnRow`]: the two positions, either of them
/// null. Both keys are required ([`Required`]): a row that omits a position
/// is refused, never taken for a surplus word.
#[derive(Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "PhoalnRow")]
#[serde(deny_unknown_fields)]
struct PhoalnRowWire {
    /// Position in `%mod`, or null when the slot has no `%mod` item.
    source_index: Required<Option<ModItemIndex>>,
    /// Position in `%pho`, or null when the slot has no `%pho` item.
    target_index: Required<Option<PhoItemIndex>>,
}

impl From<PhoalnRowWire> for PhoalnRow {
    fn from(wire: PhoalnRowWire) -> Self {
        match (wire.source_index.0, wire.target_index.0) {
            (Some(model), Some(actual)) => Self::Bound(PhoalnSlot::Both { model, actual }),
            (Some(model), None) => Self::Bound(PhoalnSlot::ModelOnly(model)),
            (None, Some(actual)) => Self::Bound(PhoalnSlot::ActualOnly(actual)),
            (None, None) => Self::Surplus,
        }
    }
}

impl From<PhoalnRow> for PhoalnRowWire {
    fn from(row: PhoalnRow) -> Self {
        Self {
            source_index: Required(row.model()),
            target_index: Required(row.actual()),
        }
    }
}

/// The word count of a `%phoaln` tier and the D5 slot count of its sources,
/// when they differ (Phon rule 2.5).
///
/// A fact, not a diagnostic: validation states the rule from the tiers
/// themselves. The counts are never equal; a value read from JSON with
/// equal counts is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(try_from = "SlotCountsWire", into = "SlotCountsWire")]
#[schemars(with = "SlotCountsWire")]
pub struct SlotCountMismatch {
    words: usize,
    source_slots: usize,
}

impl SlotCountMismatch {
    /// The two counts, when they differ.
    pub(crate) fn of(words: usize, source_slots: usize) -> Option<Self> {
        (words != source_slots).then_some(Self {
            words,
            source_slots,
        })
    }

    /// How many words the `%phoaln` tier has.
    #[must_use]
    pub const fn words(self) -> usize {
        self.words
    }

    /// How many D5 slots `%mod` and `%pho` define.
    #[must_use]
    pub const fn source_slots(self) -> usize {
        self.source_slots
    }

    /// The rule 2.5 diagnostic, pointing at the `%phoaln` tier. Built only
    /// where a finding is reported, never stored.
    pub(crate) fn diagnostic(self, location: crate::Location) -> ParseError {
        ParseError::at_location(
            crate::ErrorCode::PhoalnSlotCountMismatch,
            location,
            format!(
                "%phoaln has {} words but %mod and %pho define {} source slots ({})",
                self.words,
                self.source_slots,
                crate::model::dependent_tier::PhonRule::AlignmentCount.citation()
            ),
        )
    }
}

/// The JSON shape of a [`SlotCountMismatch`].
#[derive(Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "SlotCountMismatch")]
#[serde(deny_unknown_fields)]
struct SlotCountsWire {
    /// Word count of the `%phoaln` tier: the number of binding rows.
    words: usize,
    /// D5 slot count of `%mod` and `%pho`. Never equal to `words`.
    source_slots: usize,
}

impl TryFrom<SlotCountsWire> for SlotCountMismatch {
    type Error = EqualCounts;

    fn try_from(wire: SlotCountsWire) -> Result<Self, EqualCounts> {
        Self::of(wire.words, wire.source_slots).ok_or(EqualCounts(wire.words))
    }
}

impl From<SlotCountMismatch> for SlotCountsWire {
    fn from(mismatch: SlotCountMismatch) -> Self {
        Self {
            words: mismatch.words,
            source_slots: mismatch.source_slots,
        }
    }
}

/// What lies past the bound words of a `%phoaln` binding: nothing, authored
/// words with no slot, or slots with no authored word. Never both kinds: the
/// D5 walk binds word `n` to slot `n` until one of the two runs out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PhoalnExcess {
    /// The tier has one word per slot.
    None,
    /// This many authored words lie past the last slot.
    SurplusWords(NonZeroUsize),
    /// This many slots lie past the last authored word.
    UnboundSlots(NonZeroUsize),
}

impl PhoalnExcess {
    /// The excess of a tier with `words` words over sources that define
    /// `source_slots` slots.
    const fn of(words: usize, source_slots: usize) -> Self {
        if let Some(surplus) = NonZeroUsize::new(words.saturating_sub(source_slots)) {
            Self::SurplusWords(surplus)
        } else if let Some(unbound) = NonZeroUsize::new(source_slots.saturating_sub(words)) {
            Self::UnboundSlots(unbound)
        } else {
            Self::None
        }
    }

    /// How many authored words have no slot.
    pub(crate) const fn surplus_words(self) -> usize {
        match self {
            Self::SurplusWords(surplus) => surplus.get(),
            Self::None | Self::UnboundSlots(_) => 0,
        }
    }

    /// How many slots have no authored word.
    pub(crate) const fn unbound_slots(self) -> usize {
        match self {
            Self::UnboundSlots(unbound) => unbound.get(),
            Self::None | Self::SurplusWords(_) => 0,
        }
    }
}

/// The words of a `%phoaln` tier bound to the D5 slots of its sources.
///
/// What is held is the slot of each bound word, in tier order, and what
/// lies past them: surplus words or unbound slots. Everything else is read
/// from those two: the tier's word count, the slot count of its sources,
/// whether they disagree (Phon rule 2.5), and the row of each word. A
/// surplus row is derived ([`Self::row`]), never stored, so it cannot stand
/// before a bound word or contradict the counts.
///
/// In Rust only the Phon admission builds one. On the wire `pairs` has one
/// row per authored word, the surplus words last as rows of two nulls, and
/// `count_mismatch` is `null` or the two differing counts. A document whose
/// surplus rows are not exactly the tail those counts imply is refused.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(try_from = "PhoalnBindingsWire<Vec<PhoalnRow>>")]
#[schemars(with = "PhoalnBindingsWire<Vec<PhoalnRow>>")]
pub struct PhoalnBindings {
    /// The slot of each bound word, in tier order.
    bound: Vec<PhoalnSlot>,
    /// What lies past the bound words.
    excess: PhoalnExcess,
}

impl PhoalnBindings {
    /// The binding one D5 walk found: the slots of the bound words, and
    /// what the walk met past them.
    pub(crate) const fn new(bound: Vec<PhoalnSlot>, excess: PhoalnExcess) -> Self {
        Self { bound, excess }
    }

    /// The slots of the bound words, in tier order: word `n` occupies slot
    /// `n`.
    #[must_use]
    pub fn bound(&self) -> &[PhoalnSlot] {
        &self.bound
    }

    /// How many words the `%phoaln` tier has.
    #[must_use]
    pub const fn words(&self) -> usize {
        self.bound.len() + self.excess.surplus_words()
    }

    /// How many D5 slots `%mod` and `%pho` define.
    #[must_use]
    pub const fn source_slots(&self) -> usize {
        self.bound.len() + self.excess.unbound_slots()
    }

    /// The binding row of the authored word at `word`: its slot, `Surplus`
    /// for a word past the last slot, or `None` past the end of the tier.
    #[must_use]
    pub fn row(&self, word: PhoalnWordIndex) -> Option<PhoalnRow> {
        match self.bound.get(word.as_usize()) {
            Some(slot) => Some(PhoalnRow::Bound(*slot)),
            None => (word.as_usize() < self.words()).then_some(PhoalnRow::Surplus),
        }
    }

    /// The binding rows, one per authored word, in tier order.
    pub fn rows(&self) -> impl Iterator<Item = PhoalnRow> + '_ {
        self.bound
            .iter()
            .map(|slot| PhoalnRow::Bound(*slot))
            .chain(std::iter::repeat_n(
                PhoalnRow::Surplus,
                self.excess.surplus_words(),
            ))
    }

    /// The two counts (Phon rule 2.5), when the tier and its sources
    /// disagree on length. Validation reports the rule; the counts are read
    /// here so the binding can say whether it is complete
    /// ([`PhonBinding::is_complete`]).
    #[must_use]
    pub fn count_mismatch(&self) -> Option<SlotCountMismatch> {
        SlotCountMismatch::of(self.words(), self.source_slots())
    }
}

/// The JSON shape of [`PhoalnBindings`]. `P` is the row list: owned when
/// reading, a borrowed view when writing.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "PhoalnBindings")]
#[serde(deny_unknown_fields)]
struct PhoalnBindingsWire<P> {
    /// One row per authored word, in tier order. A word past the last D5
    /// slot is a row of two nulls, and such rows are the last ones.
    pairs: P,
    /// The two counts when they differ (Phon rule 2.5), or `null` when the
    /// tier has one word per D5 slot. Its word count is the number of rows.
    count_mismatch: Required<Option<SlotCountMismatch>>,
}

/// A `%phoaln` binding document that contradicts itself.
#[derive(Debug, thiserror::Error)]
enum InconsistentPhoalnBindings {
    /// A count mismatch whose word count is not the number of rows.
    #[error(
        "a %phoaln binding has one row per word: {rows} rows, but its count mismatch states {words} words"
    )]
    WordCountNotRows { rows: usize, words: usize },
    /// A bound row after a surplus row.
    #[error(
        "row {row} of a %phoaln binding is bound after a surplus row; surplus words are the last rows"
    )]
    BoundAfterSurplus { row: usize },
    /// The surplus rows are not as many as the stated counts imply.
    #[error(
        "a %phoaln binding of {words} words to {source_slots} source slots has {expected} surplus rows; found {surplus}"
    )]
    SurplusCount {
        words: usize,
        source_slots: usize,
        expected: usize,
        surplus: usize,
    },
}

impl TryFrom<PhoalnBindingsWire<Vec<PhoalnRow>>> for PhoalnBindings {
    type Error = InconsistentPhoalnBindings;

    fn try_from(
        wire: PhoalnBindingsWire<Vec<PhoalnRow>>,
    ) -> Result<Self, InconsistentPhoalnBindings> {
        let rows = wire.pairs.len();
        let mut bound = Vec::with_capacity(rows);
        let mut surplus = 0usize;
        for (row, pair) in wire.pairs.into_iter().enumerate() {
            match pair {
                PhoalnRow::Bound(slot) if surplus == 0 => bound.push(slot),
                PhoalnRow::Bound(_) => {
                    return Err(InconsistentPhoalnBindings::BoundAfterSurplus { row });
                }
                PhoalnRow::Surplus => surplus += 1,
            }
        }
        let (words, source_slots) = match wire.count_mismatch.0 {
            // No mismatch: the sources define one slot per row.
            None => (rows, rows),
            Some(mismatch) => (mismatch.words(), mismatch.source_slots()),
        };
        if words != rows {
            return Err(InconsistentPhoalnBindings::WordCountNotRows { rows, words });
        }
        let excess = PhoalnExcess::of(words, source_slots);
        if excess.surplus_words() != surplus {
            return Err(InconsistentPhoalnBindings::SurplusCount {
                words,
                source_slots,
                expected: excess.surplus_words(),
                surplus,
            });
        }
        Ok(Self::new(bound, excess))
    }
}

/// Written as its rows and its count mismatch, from a borrow: the rows are
/// streamed, and no list is built.
impl Serialize for PhoalnBindings {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        /// The rows of a binding as a JSON array.
        struct Rows<'a>(&'a PhoalnBindings);

        impl Serialize for Rows<'_> {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.collect_seq(self.0.rows())
            }
        }

        PhoalnBindingsWire {
            pairs: Rows(self),
            count_mismatch: Required(self.count_mismatch()),
        }
        .serialize(serializer)
    }
}

mod sealed {
    /// The binding types are a closed set owned by this module.
    pub trait Sealed {}
}

/// What a binding type tells its outcome: whether it is complete.
///
/// Sealed: the bindings of the three recorded relationships are the only
/// implementations, so a [`PhonAlignmentOutcome`] exists for those three
/// and for nothing else.
pub trait PhonBinding: sealed::Sealed {
    /// Whether the companion and its sources agree on length: the binding
    /// has no count mismatch.
    fn is_complete(&self) -> bool;
}

// One impl covers both syllabification bindings: `PhonItemIndex` is sealed
// to the two source index spaces.
impl<I: PhonItemIndex> sealed::Sealed for SylBindings<I> {}
impl sealed::Sealed for PhoalnBindings {}

impl<I: PhonItemIndex> PhonBinding for SylBindings<I> {
    fn is_complete(&self) -> bool {
        self.count_mismatch().is_none()
    }
}

impl PhonBinding for PhoalnBindings {
    fn is_complete(&self) -> bool {
        self.count_mismatch().is_none()
    }
}

/// What became of one Phon companion relationship (`%modsyl` to `%mod`,
/// `%phosyl` to `%pho`, `%phoaln` to both) when alignments were computed.
///
/// Each variant describes a present tier. `B` is the binding type of the
/// relationship, one of the three sealed
/// [`PhonBinding`] types.
///
/// When the utterance has a companion tier of the kind, the first one
/// decides the outcome, in this order of precedence:
///
/// 1. [`SourceUnavailable`](Self::SourceUnavailable): a source tier the
///    companion is built from fails Phon rule 4.1: it is retained as
///    unparsed text, or D8 refuses one of its words. Rule 4.1 is evaluated
///    first, so none of the companion's own rules is consulted.
/// 2. [`Skipped`](Self::Skipped): the companion and every source tier it
///    names are parsed, and parse health does not vouch for binding them.
///    This is decided before the companion's own rules are consulted, so a
///    companion that also breaks a rule is still skipped (its rule is
///    reported by validation all the same).
/// 3. [`Refused`](Self::Refused): a presence, group-pause or grammar rule
///    stopped the companion. This includes a companion retained as unparsed
///    text and a companion whose source tier is missing.
/// 4. [`Aligned`](Self::Aligned): the companion is bound to its sources.
///
/// # Wire
///
/// The object holds its `status` and that status's own fields. The containing
/// [`PhonAlignmentOutcomes`] omits a relationship whose companion is absent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "status", rename_all = "snake_case", deny_unknown_fields)]
#[schemars(rename = "{B}Outcome")]
pub enum PhonAlignmentOutcome<B: PhonBinding> {
    /// The companion tier and every source tier it names are parsed, but
    /// parse recovery or unknown parse provenance withholds trust in one of
    /// them, so nothing was bound. The outcome records that fact alone:
    /// the warning that explains it is a finding of validation, stated from
    /// the tiers as they are when validation runs, and is not stored here.
    Skipped {},
    /// A source tier the companion is built from cannot supply D8 words: it
    /// is retained as unparsed text, or D8 refused one of its words (Phon
    /// rule 4.1). The companion was not checked further; the source tier
    /// owns the diagnostic.
    SourceUnavailable {},
    /// The companion was refused by a presence, group-pause or grammar rule.
    /// Validation reports the one rule; there is nothing to align.
    Refused {},
    /// The companion was admitted and bound to its source words. The two
    /// counts of a count mismatch (Phon rule 1.4 or 2.5) are carried with
    /// the binding.
    Aligned(B),
}

/// An outcome holds positions and counts, and no source span: there is
/// nothing in it for an edit to move.
impl<B: PhonBinding> SpanShift for PhonAlignmentOutcome<B> {
    fn shift_spans<E>(
        &mut self,
        _map: &mut impl FnMut(Span) -> Result<Span, E>,
        _pass: crate::SpanShiftPass<'_>,
    ) -> Result<(), E> {
        Ok(())
    }
}

/// Outcome of binding `%modsyl` words to `%mod` items.
pub type ModsylOutcome = PhonAlignmentOutcome<SylBindings<ModItemIndex>>;
/// Outcome of binding `%phosyl` words to `%pho` items.
pub type PhosylOutcome = PhonAlignmentOutcome<SylBindings<PhoItemIndex>>;
/// Outcome of binding `%phoaln` words to the D5 slots of `%mod` and `%pho`.
pub type PhoalnOutcome = PhonAlignmentOutcome<PhoalnBindings>;

impl<B: PhonBinding> PhonAlignmentOutcome<B> {
    /// The binding and its count mismatch, when the companion was aligned.
    pub const fn aligned(&self) -> Option<&B> {
        match self {
            Self::Aligned(alignment) => Some(alignment),
            Self::Skipped {} | Self::SourceUnavailable {} | Self::Refused {} => None,
        }
    }
}

impl<B: PhonBinding> PhonAlignmentOutcome<B> {
    /// `true` only for a complete binding.
    /// A skipped, source-blocked or refused relationship is never error-free.
    pub fn is_error_free(&self) -> bool {
        match self {
            Self::Aligned(alignment) => alignment.is_complete(),
            Self::Skipped {} | Self::SourceUnavailable {} | Self::Refused {} => false,
        }
    }
}

/// The outcomes of an utterance's three recorded Phon relationships.
///
/// The alignment computation builds this in one piece and
/// [`AlignmentSet`](crate::model::AlignmentSet) holds it as built. On the
/// wire its three fields sit directly in the alignment set's object, each
/// omitted when its relationship is absent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, SpanShift)]
pub struct PhonAlignmentOutcomes {
    /// Outcome of binding `%modsyl` words to `%mod` items (Phon rule 1.4).
    /// Omitted on the wire when the utterance has no `%modsyl` tier.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present_outcome"
    )]
    #[schemars(with = "ModsylOutcome")]
    pub modsyl: Option<ModsylOutcome>,

    /// Outcome of binding `%phosyl` words to `%pho` items (Phon rule 1.4).
    /// Omitted on the wire when the utterance has no `%phosyl` tier.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present_outcome"
    )]
    #[schemars(with = "PhosylOutcome")]
    pub phosyl: Option<PhosylOutcome>,

    /// Outcome of binding `%phoaln` words to the D5 slots of `%mod` and
    /// `%pho` (Phon rule 2.5). Omitted on the wire when there is no `%phoaln`.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present_outcome"
    )]
    #[schemars(with = "PhoalnOutcome")]
    pub phoaln: Option<PhoalnOutcome>,
}

// Serde's field default supplies `None` for omission. A field that actually
// occurs must supply a tagged outcome, including when its value is null.
fn present_outcome<'de, D, B>(deserializer: D) -> Result<Option<PhonAlignmentOutcome<B>>, D::Error>
where
    D: serde::Deserializer<'de>,
    B: PhonBinding + Deserialize<'de>,
{
    PhonAlignmentOutcome::deserialize(deserializer).map(Some)
}

impl PhonAlignmentOutcomes {
    pub(crate) const fn empty() -> Self {
        Self {
            modsyl: None,
            phosyl: None,
            phoaln: None,
        }
    }

    /// `true` when every relationship is absent or completely bound.
    #[must_use]
    pub fn is_error_free(&self) -> bool {
        self.modsyl
            .as_ref()
            .is_none_or(PhonAlignmentOutcome::is_error_free)
            && self
                .phosyl
                .as_ref()
                .is_none_or(PhonAlignmentOutcome::is_error_free)
            && self
                .phoaln
                .as_ref()
                .is_none_or(PhonAlignmentOutcome::is_error_free)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One slot of two items, as a bound row.
    fn both(model: usize, actual: usize) -> PhoalnSlot {
        PhoalnSlot::Both {
            model: ModItemIndex::new(model),
            actual: PhoItemIndex::new(actual),
        }
    }

    /// Two authored words over the one slot the sources define: the second
    /// word is surplus.
    fn one_surplus_word() -> PhoalnBindings {
        PhoalnBindings::new(vec![both(0, 0)], PhoalnExcess::of(2, 1))
    }

    /// The wire keeps the two positions every alignment row has; the row
    /// type, not a pair of nulls, says a word is surplus.
    /// Guards: Both required positions distinguish bound one-sided and surplus rows.
    /// Kind: wire
    /// Not a type: Sealed source index spaces and closed binding outcomes retain count evidence and
    ///   derive positional rows. JSON null missing keys and unknown keys must select or refuse the
    ///   correct row variant.
    /// State: none
    /// Concurrency: none
    #[test]
    fn a_phoaln_row_round_trips_through_its_two_wire_positions()
    -> Result<(), Box<dyn std::error::Error>> {
        for (row, json) in [
            (
                PhoalnRow::Bound(both(2, 1)),
                serde_json::json!({"source_index": 2, "target_index": 1}),
            ),
            (
                PhoalnRow::Bound(PhoalnSlot::ModelOnly(ModItemIndex::new(1))),
                serde_json::json!({"source_index": 1, "target_index": null}),
            ),
            (
                PhoalnRow::Bound(PhoalnSlot::ActualOnly(PhoItemIndex::new(3))),
                serde_json::json!({"source_index": null, "target_index": 3}),
            ),
            (
                PhoalnRow::Surplus,
                serde_json::json!({"source_index": null, "target_index": null}),
            ),
        ] {
            assert_eq!(serde_json::to_value(row)?, json);
            assert_eq!(serde_json::from_value::<PhoalnRow>(json)?, row);
        }
        // A missing position is not a null one, and no other key is read.
        for refused in [
            serde_json::json!({}),
            serde_json::json!({"source_index": 2}),
            serde_json::json!({"target_index": null}),
            serde_json::json!({"source_index": 1, "target_index": 1, "word": 1}),
        ] {
            assert!(
                serde_json::from_value::<PhoalnRow>(refused.clone()).is_err(),
                "{refused}"
            );
        }
        Ok(())
    }

    /// Guards: Syllable wire rows must equal the positional pairing implied by counts.
    /// Kind: wire
    /// Not a type: Sealed source index spaces and closed binding outcomes retain count evidence and
    ///   derive positional rows. External JSON can supply nonpositional duplicate incomplete or
    ///   contradictory rows before checked admission.
    /// State: none
    /// Concurrency: none
    #[test]
    fn syllable_bindings_are_positional_in_rust_and_rows_on_the_wire()
    -> Result<(), Box<dyn std::error::Error>> {
        let bindings = SylBindings::<ModItemIndex>::new(2, 2);
        assert_eq!(
            bindings.source_of(SylWordIndex::new(1)),
            Some(ModItemIndex::new(1))
        );
        // A word past the shorter tier is bound to nothing.
        assert_eq!(bindings.source_of(SylWordIndex::new(2)), None);
        let json = serde_json::to_value(&bindings)?;
        assert_eq!(
            json,
            serde_json::json!({
                "pairs": [
                    {"source_index": 0, "target_index": 0},
                    {"source_index": 1, "target_index": 1}
                ],
                "count_mismatch": null
            })
        );
        assert_eq!(
            serde_json::from_value::<SylBindings<ModItemIndex>>(json)?,
            bindings
        );
        // Three words against two source words: two are bound, and the two
        // counts are the mismatch. Nothing else is stored to disagree.
        let short = SylBindings::<ModItemIndex>::new(3, 2);
        assert_eq!(short.bound_words(), 2);
        assert_eq!(short.count_mismatch(), SylCountMismatch::of(3, 2));
        let json = serde_json::to_value(&short)?;
        assert_eq!(
            json["count_mismatch"],
            serde_json::json!({"words": 3, "source_words": 2})
        );
        assert_eq!(
            serde_json::from_value::<SylBindings<ModItemIndex>>(json)?,
            short
        );
        // Both positions are required, the rows are the positional pairing
        // and nothing else, and the counts agree with the rows. A
        // diagnostic cannot be supplied: there is no field to hold one.
        let row = |word: usize, item: usize| serde_json::json!({"source_index": word, "target_index": item});
        for refused in [
            serde_json::json!({"pairs": [{"source_index": 0, "target_index": null}], "count_mismatch": null}),
            serde_json::json!({"pairs": [{"source_index": 0}], "count_mismatch": null}),
            serde_json::json!({"pairs": [row(0, 1)], "count_mismatch": null}),
            serde_json::json!({"pairs": [row(1, 1)], "count_mismatch": null}),
            serde_json::json!({"pairs": [row(0, 0), row(0, 0)], "count_mismatch": null}),
            // The field must be stated, even when null.
            serde_json::json!({"pairs": []}),
            // The 0.35.0 development shape, with a free diagnostic list.
            serde_json::json!({"pairs": [], "errors": []}),
            // A mismatch of equal counts, and counts the rows contradict.
            serde_json::json!({"pairs": [row(0, 0)], "count_mismatch": {"words": 1, "source_words": 1}}),
            serde_json::json!({"pairs": [row(0, 0)], "count_mismatch": {"words": 3, "source_words": 2}}),
            serde_json::json!({"pairs": [], "count_mismatch": {"words": 1, "source_words": 0, "code": "E999"}}),
        ] {
            assert!(
                serde_json::from_value::<SylBindings<ModItemIndex>>(refused.clone()).is_err(),
                "{refused}"
            );
        }
        Ok(())
    }

    /// Guards: A surplus authored word serializes both counts and a derived tail row.
    /// Kind: wire
    /// Not a type: Sealed source index spaces and closed binding outcomes retain count evidence and
    ///   derive positional rows. Wire cardinality and unequal-count checks must reject altered
    ///   count objects and diagnostic injection.
    /// State: none
    /// Concurrency: none
    #[test]
    fn a_phoaln_binding_states_its_count_mismatch_as_two_counts()
    -> Result<(), Box<dyn std::error::Error>> {
        // One authored word past the single slot the sources define.
        let bindings = one_surplus_word();
        assert_eq!(bindings.count_mismatch(), SlotCountMismatch::of(2, 1));
        assert!(!bindings.is_complete());
        // The surplus row is derived from the counts, after the bound row.
        assert_eq!(
            bindings.rows().collect::<Vec<_>>(),
            [PhoalnRow::Bound(both(0, 0)), PhoalnRow::Surplus]
        );
        assert_eq!(
            bindings.row(PhoalnWordIndex::new(1)),
            Some(PhoalnRow::Surplus)
        );
        assert_eq!(bindings.row(PhoalnWordIndex::new(2)), None);
        let json = serde_json::to_value(&bindings)?;
        assert_eq!(
            json,
            serde_json::json!({
                "pairs": [
                    {"source_index": 0, "target_index": 0},
                    {"source_index": null, "target_index": null}
                ],
                "count_mismatch": {"words": 2, "source_slots": 1}
            })
        );
        assert_eq!(
            serde_json::from_value::<PhoalnBindings>(json.clone())?,
            bindings
        );
        // The stated word count is the number of rows, the counts differ,
        // and no other key is read.
        for (words, source_slots) in [(3, 1), (2, 2)] {
            let mut refused = json.clone();
            refused["count_mismatch"] =
                serde_json::json!({"words": words, "source_slots": source_slots});
            assert!(serde_json::from_value::<PhoalnBindings>(refused).is_err());
        }
        let mut with_errors = json;
        with_errors["errors"] = serde_json::json!([]);
        assert!(serde_json::from_value::<PhoalnBindings>(with_errors).is_err());
        Ok(())
    }

    /// Slots past the last authored word have no row; the counts say so.
    /// Guards: Missing authored words retain source-slot counts without invented rows.
    /// Kind: wire
    /// Not a type: Sealed source index spaces and closed binding outcomes retain count evidence and
    ///   derive positional rows. Serialization must preserve a source-slot surplus independently of
    ///   authored row count.
    /// State: none
    /// Concurrency: none
    #[test]
    fn unbound_slots_are_counted_and_have_no_row() -> Result<(), Box<dyn std::error::Error>> {
        let bindings = PhoalnBindings::new(vec![both(0, 0)], PhoalnExcess::of(1, 3));
        assert_eq!((bindings.words(), bindings.source_slots()), (1, 3));
        assert_eq!(bindings.rows().count(), 1);
        let json = serde_json::to_value(&bindings)?;
        assert_eq!(
            json["count_mismatch"],
            serde_json::json!({"words": 1, "source_slots": 3})
        );
        assert_eq!(serde_json::from_value::<PhoalnBindings>(json)?, bindings);
        Ok(())
    }

    /// A surplus row is exactly a row past the last slot. A document that
    /// puts one anywhere else, or whose surplus rows are not as many as its
    /// counts imply, is refused.
    /// Guards: Wire surplus rows occupy exactly the tail required by their counts.
    /// Kind: wire
    /// Not a type: Sealed source index spaces and closed binding outcomes retain count evidence and
    ///   derive positional rows. Six external row sequences contradict count evidence or place
    ///   surplus before bound rows.
    /// State: none
    /// Concurrency: none
    #[test]
    fn a_wire_surplus_row_must_be_the_tail_its_counts_imply() {
        let bound = serde_json::json!({"source_index": 0, "target_index": 0});
        let surplus = serde_json::json!({"source_index": null, "target_index": null});
        let mismatch = |words: usize, source_slots: usize| serde_json::json!({"words": words, "source_slots": source_slots});
        for refused in [
            // A surplus row with no count mismatch.
            serde_json::json!({"pairs": [surplus], "count_mismatch": null}),
            serde_json::json!({"pairs": [bound, surplus], "count_mismatch": null}),
            // A surplus row before a bound one.
            serde_json::json!({"pairs": [surplus, bound], "count_mismatch": mismatch(2, 1)}),
            // More words than slots, and no surplus row.
            serde_json::json!({"pairs": [bound, bound], "count_mismatch": mismatch(2, 1)}),
            // Two surplus rows where the counts imply one.
            serde_json::json!({"pairs": [bound, surplus, surplus], "count_mismatch": mismatch(3, 2)}),
            // Fewer words than slots, and a surplus row all the same.
            serde_json::json!({"pairs": [bound, surplus], "count_mismatch": mismatch(2, 3)}),
        ] {
            assert!(
                serde_json::from_value::<PhoalnBindings>(refused.clone()).is_err(),
                "{refused}"
            );
        }
    }

    /// Guards: Present binding outcomes use status tags and absent relationships use omission.
    /// Kind: wire
    /// Not a type: Sealed source index spaces and closed binding outcomes retain count evidence and
    ///   derive positional rows. The JSON object vocabulary and omission semantics must agree with
    ///   closed Rust outcomes.
    /// State: none
    /// Concurrency: none
    #[test]
    fn an_outcome_is_tagged_by_status_and_an_omitted_one_reads_as_absent()
    -> Result<(), Box<dyn std::error::Error>> {
        let aligned: PhoalnOutcome = PhonAlignmentOutcome::Aligned(one_surplus_word());
        assert_eq!(
            serde_json::to_value(&aligned)?,
            serde_json::json!({
                "status": "aligned",
                "pairs": [
                    {"source_index": 0, "target_index": 0},
                    {"source_index": null, "target_index": null}
                ],
                "count_mismatch": {"words": 2, "source_slots": 1}
            })
        );
        // A skipped outcome is its status and nothing else: no stored warning.
        assert_eq!(
            serde_json::to_value(PhoalnOutcome::Skipped {})?,
            serde_json::json!({"status": "skipped"})
        );
        let empty = serde_json::json!({});
        let absent = serde_json::from_value::<PhonAlignmentOutcomes>(empty.clone())?;
        assert_eq!(absent, PhonAlignmentOutcomes::empty());
        assert_eq!(serde_json::to_value(&absent)?, empty);
        let outcomes = PhonAlignmentOutcomes {
            phoaln: Some(aligned),
            ..absent
        };
        let json = serde_json::to_value(&outcomes)?;
        assert_eq!(
            json.as_object()
                .map(|object| object.keys().collect::<Vec<_>>()),
            Some(vec![&"phoaln".to_owned()])
        );
        assert_eq!(
            serde_json::from_value::<PhonAlignmentOutcomes>(json)?,
            outcomes
        );
        Ok(())
    }

    /// Absence is omission and nothing else: no object says "absent", and
    /// an outcome object holds no key its status does not define.
    /// Guards: A present outcome field requires a tagged object with only its declared keys.
    /// Kind: wire
    /// Not a type: Sealed source index spaces and closed binding outcomes retain count evidence and
    ///   derive positional rows. The decoder must enforce the allowed external tags and payloads
    ///   at both the standalone outcome and the optional enclosing field.
    /// State: none
    /// Concurrency: none
    #[test]
    fn an_absent_outcome_has_no_object_and_an_outcome_object_has_no_extra_key()
    -> Result<(), Box<dyn std::error::Error>> {
        // A supplied field must contain a tagged outcome.
        for refused in [
            serde_json::Value::Null,
            serde_json::json!({"status": "absent"}),
            serde_json::json!({"status": "skipped", "x": 1}),
            serde_json::json!({"status": "refused", "pairs": []}),
            serde_json::json!({"status": "source_unavailable", "count_mismatch": null}),
            serde_json::json!({
                "status": "aligned",
                "pairs": [],
                "count_mismatch": null,
                "x": 1
            }),
            serde_json::json!({"status": "aligned"}),
            serde_json::json!({}),
        ] {
            assert!(
                serde_json::from_value::<PhoalnOutcome>(refused.clone()).is_err(),
                "{refused}"
            );
            assert!(
                serde_json::from_value::<PhonAlignmentOutcomes>(
                    serde_json::json!({"phoaln": refused})
                )
                .is_err(),
                "{refused}"
            );
        }
        // Every present outcome survives the wire unchanged.
        for outcome in [
            PhoalnOutcome::Skipped {},
            PhoalnOutcome::SourceUnavailable {},
            PhoalnOutcome::Refused {},
            PhoalnOutcome::Aligned(one_surplus_word()),
        ] {
            let json = serde_json::to_value(&outcome)?;
            assert_eq!(serde_json::from_value::<PhoalnOutcome>(json)?, outcome);
        }
        Ok(())
    }
}

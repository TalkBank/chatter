//! Source-owned D5 slots for Phon alignment counts, mappings and reconstruction.
//!
//! Authored alignment text cannot choose which source word a slot consumes.
//! Only admitted source words enter this traversal, and they arrive tagged
//! with their tier: the model words and the actual words are different types,
//! so the two sides cannot be exchanged.
//!
//! # One walk
//!
//! [`PhoalnSlots::walk`] pairs every slot with every authored word exactly
//! once, hands each pairing to its caller, and returns the slot count only
//! when the walk is exhausted. The count rule (2.5), the reconstruction
//! rules (2.3, 2.4) and the binding rows all come from that one pass.

use crate::alignment::indices::{ModItemIndex, PhoItemIndex};
use std::num::NonZeroUsize;

use crate::alignment::{PhoalnExcess, PhoalnSlot, SlotCountMismatch};
use crate::model::dependent_tier::{
    IndexedSourceWords, ModSource, PhoSource, PhonSourceWord, PhonSourceWords, WordAlignment,
};

/// One admitted source word with its position in its own tier. `I` is that
/// tier's index space, so a `%mod` position cannot be read as a `%pho` one.
pub(crate) struct IndexedSource<'a, 'source, I> {
    index: I,
    item: &'a PhonSourceWord<'source>,
}

/// A D5 slot always contains at least one admitted source item. A slot
/// holds one item alone only past the end of the other tier.
pub(crate) enum PhoalnSourceSlot<'a, 'source> {
    Both {
        model: IndexedSource<'a, 'source, ModItemIndex>,
        actual: IndexedSource<'a, 'source, PhoItemIndex>,
    },
    ModelOnly(IndexedSource<'a, 'source, ModItemIndex>),
    ActualOnly(IndexedSource<'a, 'source, PhoItemIndex>),
}

impl<'a, 'source> PhoalnSourceSlot<'a, 'source> {
    const fn model(&self) -> Option<&IndexedSource<'a, 'source, ModItemIndex>> {
        match self {
            Self::Both { model, .. } | Self::ModelOnly(model) => Some(model),
            Self::ActualOnly(_) => None,
        }
    }

    const fn actual(&self) -> Option<&IndexedSource<'a, 'source, PhoItemIndex>> {
        match self {
            Self::Both { actual, .. } | Self::ActualOnly(actual) => Some(actual),
            Self::ModelOnly(_) => None,
        }
    }

    fn model_item(&self) -> Option<&'a PhonSourceWord<'source>> {
        self.model().map(|source| source.item)
    }

    fn actual_item(&self) -> Option<&'a PhonSourceWord<'source>> {
        self.actual().map(|source| source.item)
    }

    /// This slot as the positions of its items: what a binding stores for
    /// the authored word that occupies it.
    const fn positions(&self) -> PhoalnSlot {
        match self {
            Self::Both { model, actual } => PhoalnSlot::Both {
                model: model.index,
                actual: actual.index,
            },
            Self::ModelOnly(model) => PhoalnSlot::ModelOnly(model.index),
            Self::ActualOnly(actual) => PhoalnSlot::ActualOnly(actual.index),
        }
    }
}

/// A consuming traversal of admitted source words under D5.
/// Raw tiers cannot enter this owner.
///
/// D5 pairs the two tiers' words by position: while both tiers have a word,
/// the two form one slot, and past the end of one, each remaining word of
/// the other is a slot of its own. A pause is a word like any other here;
/// that a slot's two words are both pauses or both not is rule 2.8, judged
/// before the companion's grammar and so before this walk.
pub(crate) struct PhoalnSlots<'a, 'source> {
    model: IndexedSourceWords<'a, 'source, ModSource>,
    actual: IndexedSourceWords<'a, 'source, PhoSource>,
}

impl<'a, 'source> PhoalnSlots<'a, 'source> {
    /// The slots the two source tiers define. The parameters are the model
    /// words and the actual words by type, not by position.
    pub(crate) fn from_admitted(
        model: &'a PhonSourceWords<'source, ModSource>,
        actual: &'a PhonSourceWords<'source, PhoSource>,
    ) -> Self {
        Self {
            model: model.indexed(),
            actual: actual.indexed(),
        }
    }

    /// Pair every source slot with every authored word of a `%phoaln`
    /// tier, once, keeping either kind of excess, and hand each pairing to
    /// `visit`.
    ///
    /// Word `n` occupies slot `n` until the words or the slots run out;
    /// whatever is left of the other is the excess, so a walk meets surplus
    /// words or unbound slots and never both.
    ///
    /// Returns the count of source slots, which exists only because the
    /// walk reached its end: a prefix count cannot stand in for it.
    pub(crate) fn walk(
        mut self,
        authored: &'a [WordAlignment],
        mut visit: impl FnMut(PhoalnWordBinding<'a, 'source>),
    ) -> SourceSlotCount {
        let mut words = authored.iter();
        let mut bound = 0usize;
        let excess = loop {
            match (self.next(), words.next()) {
                (Some(slot), Some(word)) => {
                    bound += 1;
                    visit(PhoalnWordBinding::Bound(BoundPhoalnWord { word, slot }));
                }
                // The words are spent: this slot and every later one has
                // no authored word, and still counts as a slot.
                (Some(_), None) => {
                    let mut unbound = NonZeroUsize::MIN;
                    visit(PhoalnWordBinding::MissingAlignment);
                    for _ in self.by_ref() {
                        unbound = unbound.saturating_add(1);
                        visit(PhoalnWordBinding::MissingAlignment);
                    }
                    break PhoalnExcess::UnboundSlots(unbound);
                }
                // The slots are spent: this word and every later one is
                // surplus.
                (None, Some(_)) => {
                    let mut surplus = NonZeroUsize::MIN;
                    visit(PhoalnWordBinding::SurplusAlignment);
                    for _ in words.by_ref() {
                        surplus = surplus.saturating_add(1);
                        visit(PhoalnWordBinding::SurplusAlignment);
                    }
                    break PhoalnExcess::SurplusWords(surplus);
                }
                (None, None) => break PhoalnExcess::None,
            }
        };
        SourceSlotCount { bound, excess }
    }
}

/// What an exhausted D5 walk counted: how many authored words it bound to a
/// slot, and what it met past them. The slot count of the sources and the
/// word count of the authored tier both follow. Only an exhausted walk
/// produces one.
pub(crate) struct SourceSlotCount {
    bound: usize,
    excess: PhoalnExcess,
}

impl SourceSlotCount {
    /// How many D5 slots `%mod` and `%pho` define.
    pub(crate) const fn source_slots(&self) -> usize {
        self.bound + self.excess.unbound_slots()
    }

    /// What the walk met past the bound words: the second half of a
    /// [`PhoalnBindings`](crate::alignment::PhoalnBindings).
    pub(crate) const fn excess(&self) -> PhoalnExcess {
        self.excess
    }

    /// Rule 2.5: the authored word count against the source slot count,
    /// when they differ. A description; its diagnostic is built by
    /// [`SlotCountMismatch::diagnostic`], and only when someone reads it.
    pub(crate) fn mismatch(&self) -> Option<SlotCountMismatch> {
        SlotCountMismatch::of(
            self.bound + self.excess.surplus_words(),
            self.source_slots(),
        )
    }
}

impl<'a, 'source> Iterator for PhoalnSlots<'a, 'source> {
    type Item = PhoalnSourceSlot<'a, 'source>;

    fn next(&mut self) -> Option<Self::Item> {
        // Both sides advance on every call. The word lists are slices, so a
        // side that has ended stays ended.
        fn source<'a, 'source, I>(
            (index, item): (I, &'a PhonSourceWord<'source>),
        ) -> IndexedSource<'a, 'source, I> {
            IndexedSource { index, item }
        }
        match (self.model.next(), self.actual.next()) {
            (Some(model), Some(actual)) => Some(PhoalnSourceSlot::Both {
                model: source(model),
                actual: source(actual),
            }),
            (Some(model), None) => Some(PhoalnSourceSlot::ModelOnly(source(model))),
            (None, Some(actual)) => Some(PhoalnSourceSlot::ActualOnly(source(actual))),
            (None, None) => None,
        }
    }
}

/// A binding preserves missing and surplus authored words as distinct states.
pub(crate) enum PhoalnWordBinding<'a, 'source> {
    /// An authored word and the slot it occupies.
    Bound(BoundPhoalnWord<'a, 'source>),
    /// A source slot with no authored word left to occupy it. It has no
    /// binding row: rows are one per authored word.
    MissingAlignment,
    /// An authored word past the last source slot.
    SurplusAlignment,
}

/// An authored word and its slot: the only value that exposes the two
/// together.
pub(crate) struct BoundPhoalnWord<'a, 'source> {
    word: &'a WordAlignment,
    slot: PhoalnSourceSlot<'a, 'source>,
}

impl<'a, 'source> BoundPhoalnWord<'a, 'source> {
    pub(crate) const fn word(&self) -> &'a WordAlignment {
        self.word
    }
    /// The positions of the slot this word occupies.
    pub(crate) const fn slot(&self) -> PhoalnSlot {
        self.slot.positions()
    }
    pub(crate) fn model_word(&self) -> Option<&'a PhonSourceWord<'source>> {
        self.slot.model_item()
    }
    pub(crate) fn actual_word(&self) -> Option<&'a PhonSourceWord<'source>> {
        self.slot.actual_item()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ErrorCode;
    use crate::alignment::PhoalnBindings;
    use crate::model::NonEmptyVec;
    use crate::model::dependent_tier::{PhonBody, parse_phoaln_content};

    fn authored(text: &str) -> Result<NonEmptyVec<WordAlignment>, Box<dyn std::error::Error>> {
        Ok(parse_phoaln_content(
            PhonBody::new(text).map_err(|error| format!("a nonempty test body: {error:?}"))?,
        )
        .map_err(|error| format!("a grammatical test body: {error:?}"))?)
    }

    /// The binding one walk records, assembled as the admission assembles
    /// it: the slot of each bound word, and what the walk met past them.
    fn bind(
        model: &PhonSourceWords<'_, ModSource>,
        actual: &PhonSourceWords<'_, PhoSource>,
        authored: &[WordAlignment],
    ) -> PhoalnBindings {
        let mut bound = Vec::new();
        let count =
            PhoalnSlots::from_admitted(model, actual).walk(authored, |binding| match binding {
                PhoalnWordBinding::Bound(word) => bound.push(word.slot()),
                PhoalnWordBinding::MissingAlignment | PhoalnWordBinding::SurplusAlignment => {}
            });
        let bindings = PhoalnBindings::new(bound, count.excess());
        // The walk's own counts and the binding's are one fact.
        assert_eq!(count.source_slots(), bindings.source_slots());
        assert_eq!(count.mismatch(), bindings.count_mismatch());
        bindings
    }

    /// Guards: Completed Phon projection preserves pause slots one-sided rows and count findings.
    /// Kind: contract
    /// Not a type: Admitted Mod and Pho source words feed one slot walk whose result retains rows
    ///   and counts together. Six authored alignment bodies select positional projection and rule
    ///   2.5 diagnostics against their exact source-word owners.
    /// State: none
    /// Concurrency: none
    #[test]
    fn completed_projection_counts_all_source_slots_and_preserves_authored_rows()
    -> Result<(), Box<dyn std::error::Error>> {
        struct Case {
            model: &'static [&'static str],
            actual: &'static [&'static str],
            authored: &'static str,
            source_slots: usize,
            pairs: &'static [(Option<usize>, Option<usize>)],
        }
        let cases = [
            Case {
                model: &["ka", "ta"],
                actual: &["ka", "ta"],
                authored: "k↔k,a↔a t↔t,a↔a",
                source_slots: 2,
                pairs: &[(Some(0), Some(0)), (Some(1), Some(1))],
            },
            // A pause on both tiers is one slot, like any pair of words.
            Case {
                model: &["ka", "(.)", "ta"],
                actual: &["ka", "(.)", "ta"],
                authored: "k↔k,a↔a (.)↔(.) t↔t,a↔a",
                source_slots: 3,
                pairs: &[(Some(0), Some(0)), (Some(1), Some(1)), (Some(2), Some(2))],
            },
            // The writer omitted the pause's word: the lexical word after it
            // is bound to the pause's slot, and the last slot is unbound.
            Case {
                model: &["ka", "(.)", "ta"],
                actual: &["ka", "(.)", "ta"],
                authored: "k↔k,a↔a t↔t,a↔a",
                source_slots: 3,
                pairs: &[(Some(0), Some(0)), (Some(1), Some(1))],
            },
            // A surplus authored word has its own row variant, never a pair of absent indices.
            Case {
                model: &["ka", "ta"],
                actual: &["ka", "ta"],
                authored: "k↔k,a↔a t↔t,a↔a k↔k,a↔a",
                source_slots: 2,
                pairs: &[(Some(0), Some(0)), (Some(1), Some(1)), (None, None)],
            },
            Case {
                model: &["ka", "ta", "ka"],
                actual: &["ka", "ta"],
                authored: "k↔k,a↔a t↔t,a↔a k↔∅,a↔∅",
                source_slots: 3,
                pairs: &[(Some(0), Some(0)), (Some(1), Some(1)), (Some(2), None)],
            },
            Case {
                model: &["ka", "ta"],
                actual: &["ka", "ta", "ka"],
                authored: "k↔k,a↔a t↔t,a↔a ∅↔k,∅↔a",
                source_slots: 3,
                pairs: &[(Some(0), Some(0)), (Some(1), Some(1)), (None, Some(2))],
            },
        ];
        for case in cases {
            let model = PhonSourceWords::<ModSource>::from_texts(case.model)?;
            let actual = PhonSourceWords::<PhoSource>::from_texts(case.actual)?;
            let tier = authored(case.authored)?;
            // The one walk yields the rows and the slot count together. A
            // word past the last slot reads as a surplus row, and by the
            // binding's type nothing else can.
            let bindings = bind(&model, &actual, &tier);
            assert_eq!(
                bindings.source_slots(),
                case.source_slots,
                "{}",
                case.authored
            );
            let rows = bindings
                .rows()
                .map(|row| {
                    (
                        row.model().map(ModItemIndex::as_usize),
                        row.actual().map(PhoItemIndex::as_usize),
                    )
                })
                .collect::<Vec<_>>();
            assert_eq!(rows, case.pairs, "{}", case.authored);
            assert_eq!(bindings.words(), tier.len());
            let count = bindings.count_mismatch();
            if tier.len() == case.source_slots {
                assert!(count.is_none(), "{}", case.authored);
            } else {
                let error = count
                    .ok_or("a count mismatch")?
                    .diagnostic(crate::Location::Unlocated);
                assert_eq!(error.code, ErrorCode::PhoalnSlotCountMismatch);
                assert!(error.message.contains("Phon rule 2.5"));
                assert!(
                    error
                        .message
                        .contains(&format!("define {} source slots", case.source_slots))
                );
            }
        }
        Ok(())
    }
}

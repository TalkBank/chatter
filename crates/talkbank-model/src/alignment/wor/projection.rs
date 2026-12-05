//! Typed main-tier projection for the current `%wor` policy.

use super::placement::{PlacedWorSlot, WorPlacement};
use super::{
    CountMatchedWorTimings, MainWorSlotCount, MissingWorTimings, WorTimingBinding, WorTimingDrift,
};
use crate::alignment::helpers::{TierDomain, TierWord, WordItem, walk_words};
use crate::model::dependent_tier::wor::{WorItem, WorSeparator};
use crate::model::{MainTier, ReplacedWord, UntranscribedStretch, UtteranceContent, WorTier, Word};
use schemars::JsonSchema;

/// Main-tier membership rule used by a `%wor` timing binding.
///
/// The policy is explicit because a slot-count claim is meaningless without
/// saying which main-tier items were eligible. Chatter currently supports one
/// canonical policy. Future policies must be added as named variants and
/// evaluated explicitly rather than silently changing this one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WorSlotMembershipPolicy {
    /// Version 1 of the filtered lexical policy implemented by
    /// [`TierDomain::Wor`]. This variant's membership must never change.
    FilteredLexicalV1,
}

impl WorSlotMembershipPolicy {
    /// Whether one main-tier word is a `%wor` slot under this policy.
    ///
    /// The ONE owner of `%wor` membership, and public on purpose.
    /// `WorMainTierProjection::from_main` admits its slots through it, and
    /// a consumer that needs the answer for a single word asks
    /// here instead of restating `TierWord::admit(word, TierDomain::Wor)`
    /// beside its own walk. Projection and count-only consumers use the same
    /// ordered selection. Projection also retains the producing root content.
    /// A replaced word is admitted by its ORIGINAL, as the projection admits it.
    ///
    /// This is membership evidence, not CHAT validity or timestamp admission.
    /// In particular, a complete ASCII `digits_digits` spelling is excluded
    /// regardless of endpoint order or numeric range. Other nonempty spellings
    /// still pass through the word-category and untranscribed-material rules.
    pub fn admits(self, word: &Word) -> bool {
        matches!(self.slot(word), Some(WorMainSlot::Word(_)))
    }

    /// The proof that one main-tier word is the optional `%wor` slot of an
    /// untranscribed stretch: a canonical `xxx`, `yyy` or `www`, with or
    /// without a form or language marker or a part-of-speech tag. The
    /// proof's `kind()` says which. Such a word is never a word slot
    /// ([`Self::admits`] is false for it) and is never offered to an
    /// aligner: it is not alignable speech, and a time set on it is the time
    /// of the stretch. Compounds and phonetic spellings are not stretches.
    ///
    /// The answer is [`UntranscribedStretch::admit`]'s, the same one
    /// [`WorItem::from_word`] takes for a written `%wor` word, so a word is
    /// a stretch on both tiers or on neither.
    #[must_use]
    pub fn untranscribed_stretch(self, word: &Word) -> Option<UntranscribedStretch<&Word>> {
        match self.slot(word)? {
            WorMainSlot::Untranscribed(stretch) => Some(stretch),
            WorMainSlot::Word(_) => None,
        }
    }

    /// Whether [`Self::untranscribed_stretch`] holds for this word, for a
    /// caller that only needs the answer: true for `xxx`, `yyy` and `www`.
    #[must_use]
    pub fn is_untranscribed_stretch(self, word: &Word) -> bool {
        self.untranscribed_stretch(word).is_some()
    }

    /// The one classification of a main-tier word against `%wor`.
    fn slot(self, word: &Word) -> Option<WorMainSlot<'_>> {
        match self {
            Self::FilteredLexicalV1 => match UntranscribedStretch::admit(word) {
                Ok(stretch) => Some(WorMainSlot::Untranscribed(stretch)),
                Err(word) => TierWord::admit(word, TierDomain::Wor).map(WorMainSlot::Word),
            },
        }
    }
}

/// What a main-tier word is to `%wor`: a required word slot or the optional
/// slot of an untranscribed stretch.
enum WorMainSlot<'main> {
    Word(TierWord<'main>),
    Untranscribed(UntranscribedStretch<&'main Word>),
}

/// Main-tier content projected through one named `%wor` membership policy.
///
/// This capability is the single owner of current `%wor` selection. Both
/// [`MainTier::generate_wor_tier`] and [`super::bind_wor_timing`] travel through
/// it, so inspection, generation and timing recovery share the same selection.
/// Construction is available only from a typed [`MainTier`].
#[derive(Debug)]
#[must_use = "a `%wor` projection must be generated, inspected, or bound"]
pub struct WorMainTierProjection<'main> {
    main: &'main MainTier,
    policy: WorSlotMembershipPolicy,
    items: Vec<WorMainTierProjectionItem<'main>>,
    slot_count: MainWorSlotCount,
}

/// Zero-based lexical position in a main-tier `%wor` projection.
///
/// This counts selected word slots. A recorded [`super::WorSlotIndex`] is
/// issued by timing assessment, and an all-word walk includes extra leaves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MainWorSlotIndex(usize);

impl MainWorSlotIndex {
    /// Return the position within the producing projection.
    #[must_use]
    pub const fn get(self) -> usize {
        self.0
    }
}

/// One canonical lexical slot and its source within a borrowed main tier.
///
/// Only the projection can issue this association. It carries no evidence
/// about any recorded timing tier.
#[derive(Clone, Copy, Debug)]
pub struct WorMainSourceSlot<'main> {
    index: MainWorSlotIndex,
    projected: ProjectedWorWord<'main>,
}

impl<'main> WorMainSourceSlot<'main> {
    /// The slot's position in this main-tier projection.
    #[must_use]
    pub const fn index(self) -> MainWorSlotIndex {
        self.index
    }

    /// The original word, with its source location when parsed from CHAT.
    /// A replacement exposes its original word and a compound its whole word.
    #[must_use]
    pub const fn main_word(self) -> &'main Word {
        self.projected.word()
    }

    /// The enclosing main-tier item. Multiple words can share this root.
    #[must_use]
    pub const fn source_content(self) -> WorSourceContent<'main> {
        self.projected.source_content()
    }
}

/// The producing top-level content of one canonical `%wor` word slot.
///
/// Only projection constructs this association. The index belongs to the
/// borrowed main tier, not a caller-supplied second model. Nested words share
/// their indivisible root's position; replacements retain their original word.
/// No timing or whole-document validity is claimed by this capability.
/// Equality means the same producing main-tier object and root position,
/// not equal CHAT content in a different model. Comparison and debug output
/// do not traverse the producing main tier.
///
/// A caller cannot invent a position or substitute its producing main tier:
///
/// ```compile_fail,E0451
/// use talkbank_model::alignment::WorSourceContent;
/// use talkbank_model::model::MainTier;
/// fn forge(main: &MainTier) -> WorSourceContent<'_> {
///     WorSourceContent { main, index: 0 }
/// }
/// ```
///
/// Its borrow also excludes changing the source before the location is used:
///
/// ```compile_fail,E0506
/// use talkbank_model::model::MainTier;
/// fn replace(main: &mut MainTier) {
///     let projection = main.wor_projection();
///     if let Some(location) = projection.source_content().next() {
///         main.content.content = Vec::new().into();
///         let _ = location.content();
///     }
/// }
/// ```
#[derive(Clone, Copy)]
pub struct WorSourceContent<'main> {
    main: &'main MainTier,
    index: usize,
}

impl PartialEq for WorSourceContent<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.main, other.main) && self.index == other.index
    }
}

impl Eq for WorSourceContent<'_> {}

impl std::fmt::Debug for WorSourceContent<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WorSourceContent")
            .field("index", &self.index)
            .finish_non_exhaustive()
    }
}

impl<'main> WorSourceContent<'main> {
    /// The exact main tier from whose projection this location was issued.
    #[must_use]
    pub const fn source(self) -> &'main MainTier {
        self.main
    }

    /// Position within the producing main tier's top-level content.
    #[must_use]
    pub const fn index(self) -> usize {
        self.index
    }

    /// The borrowed root content item, including its surrounding annotations.
    #[must_use]
    pub fn content(self) -> &'main UtteranceContent {
        &self.main.content.content[self.index]
    }
}

/// A selected lexical word retains the root association issued by its producer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ProjectedWorWord<'main> {
    selected: TierWord<'main>,
    source_content: WorSourceContent<'main>,
}

/// A main-tier `xxx`, `yyy` or `www` and its producing root: the optional
/// slot of an untranscribed stretch. A distinct type from [`ProjectedWorWord`], so no
/// word slot, count or display text can be made from it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ProjectedWorStretch<'main> {
    word: UntranscribedStretch<&'main Word>,
    source_content: WorSourceContent<'main>,
}

impl<'main> ProjectedWorStretch<'main> {
    pub(super) const fn word(self) -> &'main Word {
        self.word.borrowed()
    }

    pub(super) const fn kind(self) -> crate::model::UntranscribedStatus {
        self.word.kind()
    }

    pub(super) const fn source_content(self) -> WorSourceContent<'main> {
        self.source_content
    }
}

impl<'main> ProjectedWorWord<'main> {
    pub(super) const fn display_text(self) -> crate::model::NonEmptyStr<'main> {
        self.selected.text()
    }

    pub(super) const fn word(self) -> &'main Word {
        self.selected.word()
    }

    pub(super) const fn source_content(self) -> WorSourceContent<'main> {
        self.source_content
    }

    /// The word a generated `%wor` carries for this slot, unlocated and with
    /// no bullet: the slot's display spelling with the structure a parser
    /// reads back from it. A phonetic main-tier word stays one phonetic form
    /// with its `@u`, since its spelling may hold `+` or `~` as phonetic
    /// text; any other spelling becomes text and join items, so a linkage
    /// keeps its `_` as a join item, never as text.
    pub(super) fn display_word(self) -> Word {
        let unlocated = crate::Location::Unlocated;
        // Spelling admission decided whether the word is a phonetic form.
        let suffix = self
            .word()
            .phonetic_leaf()
            .map(|_| crate::model::WordSuffix::Form(crate::model::FormType::U));
        Word::from_glue_free(unlocated, self.display_spelling(), None, suffix)
    }

    /// The display word's leaves: one phonetic form, or text and joins.
    pub(super) fn display_spelling(self) -> crate::model::content::word::GlueFreeContents {
        let main = self.word();
        match main.phonetic_leaf() {
            Some(phonetic) => {
                crate::model::content::word::GlueFreeContents::single(phonetic.clone())
            }
            None => display_contents(main),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) enum WorMainTierProjectionItem<'main> {
    Slot(ProjectedWorWord<'main>),
    Stretch(ProjectedWorStretch<'main>),
    Separator(WorSeparator, crate::Location),
}

/// Count the same admissions as projection without retaining a word buffer.
pub(super) fn count_main_slots(main: &MainTier) -> MainWorSlotCount {
    visit_main_slots(main, WorSlotMembershipPolicy::FilteredLexicalV1, |_| ())
}

/// One traversal grants both the selected words and their producing content.
/// The result is the population observed by this exact traversal.
pub(super) fn visit_main_slots<'main>(
    main: &'main MainTier,
    policy: WorSlotMembershipPolicy,
    mut selected_item: impl FnMut(WorMainTierProjectionItem<'main>),
) -> MainWorSlotCount {
    let mut slot_count = 0;
    for (index, root) in main.content.content.iter().enumerate() {
        let source_content = WorSourceContent { main, index };
        walk_words(
            std::slice::from_ref(root),
            Some(TierDomain::Wor),
            &mut |item| match item {
                WordItem::Word(word) | WordItem::ReplacedWord(ReplacedWord { word, .. }) => {
                    selected_item(match policy.slot(word) {
                        Some(WorMainSlot::Word(selected)) => {
                            slot_count += 1;
                            WorMainTierProjectionItem::Slot(ProjectedWorWord {
                                selected,
                                source_content,
                            })
                        }
                        Some(WorMainSlot::Untranscribed(word)) => {
                            WorMainTierProjectionItem::Stretch(ProjectedWorStretch {
                                word,
                                source_content,
                            })
                        }
                        None => return,
                    });
                }
                WordItem::Separator(separator) => {
                    if let Some((marker, location)) = WorSeparator::from_main(separator) {
                        selected_item(WorMainTierProjectionItem::Separator(marker, location));
                    }
                }
            },
        );
    }
    MainWorSlotCount(slot_count)
}

impl<'main> WorMainTierProjection<'main> {
    pub(crate) fn from_main(main: &'main MainTier) -> Self {
        let policy = WorSlotMembershipPolicy::FilteredLexicalV1;
        let mut items = Vec::new();
        let slot_count = visit_main_slots(main, policy, |item| items.push(item));
        Self {
            main,
            policy,
            items,
            slot_count,
        }
    }

    /// Membership policy that produced this projection.
    #[must_use]
    pub const fn membership_policy(&self) -> WorSlotMembershipPolicy {
        self.policy
    }

    /// Borrow the selected words and their roots in canonical `%wor` slot order.
    ///
    /// Reads the retained projection entries without walking the AST or
    /// accessing a `%wor` tier. Optional stretches and separators do not
    /// occupy lexical slots.
    pub fn source_slots(&self) -> impl Iterator<Item = WorMainSourceSlot<'main>> + '_ {
        self.items
            .iter()
            .filter_map(|item| match item {
                WorMainTierProjectionItem::Slot(word) => Some(*word),
                WorMainTierProjectionItem::Stretch(_)
                | WorMainTierProjectionItem::Separator(..) => None,
            })
            .enumerate()
            .map(|(index, projected)| WorMainSourceSlot {
                index: MainWorSlotIndex(index),
                projected,
            })
    }

    /// Producing root content for every selected word, in canonical slot order.
    pub fn source_content(&self) -> impl Iterator<Item = WorSourceContent<'main>> + '_ {
        self.source_slots().map(WorMainSourceSlot::source_content)
    }

    /// Number of selected main-tier word slots.
    #[must_use]
    pub const fn slot_count(&self) -> MainWorSlotCount {
        self.slot_count
    }

    /// Derive a serializable `%wor` tier from this exact projection.
    ///
    /// The visible word text is display material. Lexical identity remains on
    /// the borrowed main-tier word and the inline bullet carries timing.
    /// A main-tier `xxx`, `yyy` or `www` yields its optional slot only when
    /// it carries an inline time, so a tier that times none is generated
    /// exactly as a tier with no such marker.
    #[must_use]
    pub fn generate_tier(&self) -> WorTier {
        let items = self
            .items
            .iter()
            .filter_map(|item| match item {
                WorMainTierProjectionItem::Slot(word) => {
                    Some(WorItem::from_word(wor_display_word_from_main(*word)))
                }
                WorMainTierProjectionItem::Stretch(stretch) => {
                    stretch.word().inline_bullet.clone().map(|bullet| {
                        WorItem::from_word(generated_stretch_word(stretch.kind(), bullet))
                    })
                }
                WorMainTierProjectionItem::Separator(marker, location) => {
                    Some(WorItem::Separator {
                        marker: *marker,
                        location: *location,
                    })
                }
            })
            .collect();

        WorTier {
            language_code: self
                .main
                .content
                .language_code
                .as_ref()
                .map(|precode| precode.code.clone()),
            items,
            terminator: self.main.content.terminator.clone(),
            // A projection is generated from the main tier, not read from source.
            location: crate::Location::Unlocated,
        }
    }

    /// Bind a parsed `%wor` timing sidecar to this exact main-tier projection.
    ///
    /// Consuming the projection preserves the relationship between the policy,
    /// selected lexical slots, and the resulting binding state. Use
    /// [`super::bind_wor_timing`] when the projection itself is not otherwise
    /// needed.
    pub fn bind_timing(self, wor: Option<&'main WorTier>) -> WorTimingBinding<'main> {
        let Some(wor) = wor else {
            return WorTimingBinding::Missing(MissingWorTimings {
                policy: self.policy,
                main_count: self.slot_count(),
            });
        };
        match self.bind_present_timing(wor) {
            Ok(matched) => WorTimingBinding::CountMatched(matched),
            Err(drift) => WorTimingBinding::Drifted(drift),
        }
    }

    /// Bind a known-present `%wor` tier without introducing an absence state.
    ///
    /// Unique positional placement admits the correspondence check. It does
    /// not prove lexical correspondence or timing validity.
    pub fn bind_present_timing(
        self,
        wor: &'main WorTier,
    ) -> Result<CountMatchedWorTimings<'main>, WorTimingDrift> {
        let main_count = self.slot_count();
        let policy = self.policy;
        let mut placement = WorPlacement::new(wor.recorded_slots());
        let mut slots = Vec::with_capacity(main_count.get().min(wor.items.len()));
        let mut stretches = Vec::new();
        let mut collect = |placed| match placed {
            PlacedWorSlot::Word(slot) => slots.push(slot),
            PlacedWorSlot::Stretch(stretch) => stretches.push(stretch),
        };
        for item in self.items {
            match item {
                WorMainTierProjectionItem::Slot(word) => placement.observe_word(word, &mut collect),
                WorMainTierProjectionItem::Stretch(stretch) => {
                    placement.observe_stretch(stretch, &mut collect);
                }
                WorMainTierProjectionItem::Separator(..) => {}
            }
        }
        placement.finish(policy, main_count)?;

        Ok(CountMatchedWorTimings {
            policy,
            tier: wor,
            slots,
            stretches,
        })
    }
}

/// The items of an orthographic word's display word: its cleaned spelling
/// as admitted text runs, a shortening's omitted text restored in place, and
/// each linkage join kept as its item, so the generated word reads back as
/// these items. Runs are joined from the word's own admitted text, never
/// built from a string.
fn display_contents(word: &Word) -> crate::model::content::word::GlueFreeContents {
    use crate::model::content::word::{LexicalContribution, TextAndJoins, WordLeaf};
    use crate::model::{ShorteningItem, WordContent};
    let mut items = TextAndJoins::default();
    for part in word.lexical_parts() {
        match (part.leaf(), part.contribution()) {
            (
                WordLeaf::Item(WordContent::Text(text))
                | WordLeaf::ShorteningItem(ShorteningItem::Text(text)),
                LexicalContribution::Spoken(_) | LexicalContribution::Omitted(_),
            ) => items.push_text(text.clone()),
            (_, LexicalContribution::Linkage) => items.push_join(crate::model::Join::Linkage),
            (
                _,
                LexicalContribution::Spoken(_)
                | LexicalContribution::Omitted(_)
                | LexicalContribution::Repeated(_)
                | LexicalContribution::Structural,
            ) => {}
        }
    }
    items.finish()
}

/// The word a generated `%wor` writes for a timed main-tier `xxx`, `yyy`
/// or `www`: the bare marker of that kind holding the stretch's time,
/// unlocated. Its admission as a stretch item is [`WorItem::from_word`]'s,
/// like every other written word's.
fn generated_stretch_word(
    kind: crate::model::UntranscribedStatus,
    bullet: crate::model::Bullet,
) -> Word {
    Word::new(
        crate::Location::Unlocated,
        crate::WordText::from(kind.word_text()),
    )
    .with_inline_bullet(bullet)
}

fn wor_display_word_from_main(projected: ProjectedWorWord<'_>) -> Word {
    // A display projection is generated, not read from source.
    let mut display_word = projected.display_word();
    display_word
        .inline_bullet
        .clone_from(&projected.word().inline_bullet);
    display_word
}

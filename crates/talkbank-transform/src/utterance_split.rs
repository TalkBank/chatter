//! Source-bound admission and partitioning of typed CHAT utterances.
//!
//! This proves a structural split, not complete CHAT validity or output-write
//! permission. Rebuilt children still require checked construction.
//!
//! Every child but the last is written with a terminator the source never
//! had, and the plan has no evidence of its own for one, so the caller states
//! it ([`EarlierChildEndings`]): the terminator its segmenter predicted at
//! each boundary, or a period at every boundary when the segmenter predicts
//! none. A plan cannot be admitted without that statement, so a period can
//! no longer be written where a question was predicted by anyone forgetting
//! to say so.

use talkbank_model::model::{DependentTier, MainTier, Terminator, Utterance, UtteranceContent};

/// A proposed boundary that cannot preserve the producing CHAT structure.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SplitRefusal {
    /// Rejected media source cannot be apportioned as numeric timing.
    #[error("split source contains unparsed media timing")]
    UnparsedTiming,
    /// The selected domain and assignment vector do not describe the same slots.
    #[error("split assignments have {actual} slots; this source has {expected}")]
    SlotCount {
        /// Source-owned slot count.
        expected: usize,
        /// Caller-supplied slot count.
        actual: usize,
    },
    /// A child label occurs in disjoint runs and would reorder source content.
    #[error("split group {group} reappears after another child")]
    DisjointGroup {
        /// The proposed child label.
        group: usize,
    },
    /// One indivisible top-level content item would belong to different children.
    #[error("split boundary crosses indivisible content item {content_index}")]
    IndivisibleContent {
        /// Index in this source's main-tier content.
        content_index: usize,
    },
    /// A boundary would strand punctuation at the start of a child.
    #[error("split boundary strands a separator at content item {content_index}")]
    LeadingSeparator {
        /// Index in this source's main-tier content.
        content_index: usize,
    },
    /// The stated boundary terminators do not number the boundaries between
    /// the children the assignments make.
    #[error("split states {actual} boundary terminators for {expected} boundaries")]
    BoundaryTerminatorCount {
        /// Boundaries between consecutive children: one fewer than the children.
        expected: usize,
        /// Terminators the caller stated.
        actual: usize,
    },
}

/// A terminator a segmenter can state at the boundary between two children:
/// one of the three standard sentence ends. The interruption and quotation
/// terminators describe a relation to the next speaker's turn that a boundary
/// inside one utterance cannot establish, so they are not among these.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundaryTerminator {
    /// `.`
    Period,
    /// `?`
    Question,
    /// `!`
    Exclamation,
}

impl BoundaryTerminator {
    /// The main-tier terminator this writes, at the location the rebuilt
    /// child's tier points to.
    fn terminator(self, location: talkbank_model::Location) -> Terminator {
        match self {
            Self::Period => Terminator::Period { location },
            Self::Question => Terminator::Question { location },
            Self::Exclamation => Terminator::Exclamation { location },
        }
    }
}

/// How every child before the last ends, stated by the caller when the plan
/// is admitted. The last child keeps the source's own terminator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EarlierChildEndings<'a> {
    /// Every earlier child ends with a period: the segmenter states
    /// boundaries and no terminator for them (a constituency parse, a speaker
    /// change). A choice the caller writes down, not a default taken for it.
    Period,
    /// The terminator the segmenter stated at each boundary between
    /// consecutive children, in order: exactly one per boundary, so one fewer
    /// than the children.
    Stated(&'a [BoundaryTerminator]),
}

/// The endings admitted against the plan's group count, owned by the plan.
#[derive(Debug, Clone, PartialEq, Eq)]
enum AdmittedEndings {
    Period,
    Stated(Vec<BoundaryTerminator>),
}

impl AdmittedEndings {
    /// Admit `endings` for a split with `boundaries` boundaries between
    /// children (zero when the source is left whole).
    fn admit(endings: EarlierChildEndings<'_>, boundaries: usize) -> Result<Self, SplitRefusal> {
        match endings {
            EarlierChildEndings::Period => Ok(Self::Period),
            EarlierChildEndings::Stated(terminators) if terminators.len() == boundaries => {
                Ok(Self::Stated(terminators.to_vec()))
            }
            EarlierChildEndings::Stated(terminators) => {
                Err(SplitRefusal::BoundaryTerminatorCount {
                    expected: boundaries,
                    actual: terminators.len(),
                })
            }
        }
    }

    /// Only the group owner reads these indices, from its earlier children.
    fn at(&self, child_index: usize) -> BoundaryTerminator {
        match self {
            Self::Period => BoundaryTerminator::Period,
            Self::Stated(terminators) => terminators[child_index],
        }
    }
}

/// Why an existing dependent tier cannot describe the partitioned children.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TierInvalidationReason {
    /// Analysis or positional references depended on the original boundaries.
    BoundaryDependent,
    /// The original word tier could not establish count and lexical correspondence.
    UncorroboratedWordTiming,
}

impl std::fmt::Display for TierInvalidationReason {
    /// The reason in plain words, for a message or `@Comment` a transcript
    /// reader sees, so a caller never writes the Rust variant name.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::BoundaryDependent => "its analysis depended on the original utterance boundaries",
            Self::UncorroboratedWordTiming => {
                "its word timing could not be matched word for word to the split utterances"
            }
        })
    }
}

/// A source-bound receipt for one invalidated dependent tier.
pub struct InvalidatedTier<'source> {
    index: usize,
    tier: &'source DependentTier,
    reason: TierInvalidationReason,
}

impl InvalidatedTier<'_> {
    /// Index in the producing utterance's dependent-tier collection.
    pub const fn index(&self) -> usize {
        self.index
    }

    /// The actual original tier, not a guessed label.
    pub const fn tier(&self) -> &DependentTier {
        self.tier
    }

    /// The policy that prevented its reuse.
    pub const fn reason(&self) -> TierInvalidationReason {
        self.reason
    }
}

/// What executing an admitted partition did to its source.
///
/// Most utterances of a document are not split, so the unsplit case is a
/// variant of its own rather than a one-element copy of the source: the
/// caller already holds the utterance and keeps it.
#[must_use]
pub enum SplitOutcome<'source> {
    /// Every word slot named the same child (or there were no slots), so the
    /// source stands exactly as it is, with every dependent tier. Nothing was
    /// rebuilt or copied.
    Unchanged,
    /// Two or more children replace the source.
    Split(SplitChildren<'source>),
}

/// Partitioned children together with explicit information-loss receipts.
///
/// This is not a complete-validity capability. Consumers must admit checked
/// construction before writing the resulting document.
#[must_use]
pub struct SplitChildren<'source> {
    children: Vec<Utterance>,
    invalidated: Vec<InvalidatedTier<'source>>,
}

impl<'source> SplitChildren<'source> {
    /// Inspect the rebuilt children.
    pub fn children(&self) -> &[Utterance] {
        &self.children
    }

    /// Inspect every dependent tier that was not retained.
    pub fn invalidated_tiers(&self) -> &[InvalidatedTier<'source>] {
        &self.invalidated
    }

    /// Consume both children and loss receipts; no lossy children-only transition.
    pub fn into_parts(self) -> (Vec<Utterance>, Vec<InvalidatedTier<'source>>) {
        (self.children, self.invalidated)
    }
}

/// A partition admitted against the very utterance it will rebuild.
///
/// Fields and construction are private. Execution accepts no second utterance
/// or independently supplied assignment vector, and mutation of the source is
/// excluded while this borrow is live.
///
/// Callers cannot mint a split by supplying their own content mapping:
///
/// ```compile_fail,E0451
/// use talkbank_model::model::Utterance;
/// use talkbank_transform::utterance_split::UtteranceSplitPlan;
/// fn forge(source: &Utterance) -> UtteranceSplitPlan<'_> {
///     UtteranceSplitPlan { partition: todo!() }
/// }
/// ```
#[must_use]
pub struct UtteranceSplitPlan<'source> {
    partition: PlannedPartition<'source>,
}

enum PlannedPartition<'source> {
    Unchanged,
    Split {
        groups: ContentItemGroups<'source>,
        timing: SplitWordTiming<'source>,
    },
}

/// Source-bound morphology slots that can be retained while obtaining labels.
///
/// Counts use the extraction domain, including tag separators. Each occupied
/// root retains one exclusive slot endpoint, including roots with many words.
#[must_use]
pub struct MorphologySplitSource<'source>(SplitSourceSlots<'source>);

impl<'source> MorphologySplitSource<'source> {
    /// Observe the slots of exactly this error-free source.
    pub fn new(source: talkbank_model::ErrorFreeUtterance<'source>) -> Self {
        Self(SplitSourceSlots::for_morphology(source.utterance()))
    }

    /// Number of morphology assignments expected from the segmenter.
    #[must_use]
    pub fn slot_count(&self) -> usize {
        self.0.slot_count()
    }

    /// Admit assignments using the retained source population.
    ///
    /// # Errors
    /// Refuses drift between the labels and the source, unsafe boundaries,
    /// unparsed timing or an incorrect number of stated endings.
    pub fn plan(
        &self,
        assignments: &[usize],
        endings: EarlierChildEndings<'_>,
    ) -> Result<UtteranceSplitPlan<'source>, SplitRefusal> {
        UtteranceSplitPlan::admit(&self.0, assignments, endings, SplitWordTiming::Morphology)
    }
}

impl<'source> UtteranceSplitPlan<'source> {
    /// Admit assignments in the morphology/extraction domain used by utseg,
    /// with how each child before the last ends.
    ///
    /// # Errors
    /// Refuses count drift, disjoint child runs, boundaries inside indivisible
    /// content or before separators, and a stated terminator list that does
    /// not number the boundaries.
    pub fn for_morphology(
        source: talkbank_model::ErrorFreeUtterance<'source>,
        assignments: &[usize],
        endings: EarlierChildEndings<'_>,
    ) -> Result<Self, SplitRefusal> {
        MorphologySplitSource::new(source).plan(assignments, endings)
    }

    /// Admit assignments in the same original-word domain used by word timing,
    /// with how each child before the last ends.
    ///
    /// The model's word-slot membership policy owns exclusions; replacements
    /// therefore occupy their spoken original slot, not replacement-target slots.
    ///
    /// # Errors
    /// Refuses count drift, disjoint child runs, indivisible-content boundaries
    /// and a stated terminator list that does not number the boundaries.
    pub fn for_word_timing(
        source: talkbank_model::ErrorFreeUtterance<'source>,
        assignments: &[usize],
        endings: EarlierChildEndings<'_>,
    ) -> Result<Self, SplitRefusal> {
        let (slots, projection) = SplitSourceSlots::for_word_timing(source.utterance());
        Self::admit(
            &slots,
            assignments,
            endings,
            SplitWordTiming::Projected(projection),
        )
    }

    fn admit(
        slots: &SplitSourceSlots<'source>,
        assignments: &[usize],
        endings: EarlierChildEndings<'_>,
        timing: SplitWordTiming<'source>,
    ) -> Result<Self, SplitRefusal> {
        if slots.source().main.content.has_unparsed_bullets() {
            return Err(SplitRefusal::UnparsedTiming);
        }

        let partition = match ContentItemGroups::admit(slots, assignments, endings)? {
            Some(groups) => PlannedPartition::Split { groups, timing },
            None => PlannedPartition::Unchanged,
        };
        Ok(Self { partition })
    }

    /// Rebuild from the retained plan and source; no parser or independent rematch.
    /// An assignment that splits nothing copies nothing.
    pub fn execute(self) -> SplitOutcome<'source> {
        match self.partition {
            PlannedPartition::Unchanged => SplitOutcome::Unchanged,
            PlannedPartition::Split { groups, timing } => SplitOutcome::Split(execute_split(
                &groups,
                |_| groups.source().main.speaker.clone(),
                timing.partition(&groups),
            )),
        }
    }
}

/// Finish every admitted group, keeping loss receipts bound to its source.
fn execute_split<'source, Affiliation>(
    content_groups: &ContentItemGroups<'source, Affiliation>,
    speaker: impl FnMut(
        &content_groups::ContentGroup<'source, Affiliation>,
    ) -> talkbank_model::SpeakerCode,
    partitioned_wor: Option<PartitionedWorTiers<'source>>,
) -> SplitChildren<'source> {
    let source = content_groups.source();
    let mut children = rebuild_split(content_groups, speaker);
    let retained_wor = partitioned_wor.is_some();
    if let Some(partitioned) = partitioned_wor {
        partitioned.attach(&mut children);
    }
    let invalidated = source
        .dependent_tiers
        .iter()
        .enumerate()
        .filter_map(|(index, tier)| {
            let reason = match policy_for_tier(&tier.tier) {
                TierSplitPolicy::Drop => TierInvalidationReason::BoundaryDependent,
                TierSplitPolicy::Partition if !retained_wor => {
                    TierInvalidationReason::UncorroboratedWordTiming
                }
                TierSplitPolicy::Partition | TierSplitPolicy::AttachFirst => return None,
            };
            Some(InvalidatedTier {
                index,
                tier: &tier.tier,
                reason,
            })
        })
        .collect();
    SplitChildren {
        children: children.into_vec(),
        invalidated,
    }
}

/// Build a mapping from extracted-word index to top-level content item index.
/// Callers planning a split can retain its compact source population through
/// [`MorphologySplitSource`].
pub fn build_word_to_content_map(content: &[UtteranceContent]) -> Vec<usize> {
    morphology_roots(content)
        .flat_map(|(index, count)| std::iter::repeat_n(index, count.get()))
        .collect()
}

/// Per-tier behavior when an utterance is split into multiple children.
///
/// Splitting an utterance is a transformation that invalidates some
/// dependent-tier data and not others. This enum makes the per-tier
/// decision explicit and grep-able. `policy_for_tier` is the single
/// dispatch site; tests cover each variant.
///
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TierSplitPolicy {
    /// Walk the parent's items in lockstep with main-tier words and
    /// distribute them across children by the existing word→child
    /// mapping. Falls back to `Drop` if positional counts mismatch
    /// (stale `%wor` from prior edits, or tokenization drift). The
    /// Any invalidation is returned in the split outcome.
    Partition,
    /// Drop the tier from all children. The tier's data is
    /// semantically invalidated by the split: morphological analysis
    /// assumed the original utterance boundary; dependency arcs
    /// reference word indices that no longer match; coreference
    /// chains span document positions that the split changes. The
    /// user regenerates via `morphotag` / `coref`.
    Drop,
    /// Attach the tier (unchanged) to the first child only. The data
    /// is utterance-level free-form (`%com` comments, `%xtra`
    /// translations, user-defined `%x*` annotations) with no
    /// positional semantics to violate. Stale-on-first-child is
    /// strictly better than silent loss: the user can re-translate or
    /// correct manually, and improves on BA2 which dropped these
    /// unconditionally.
    AttachFirst,
}

/// Map a dependent tier to its split policy.
///
/// Word-positional, context-free tiers (`%wor`) get [`Partition`]. Word-positional
/// but context-dependent tiers (`%mor`, `%gra`) get [`Drop`], the data is
/// invalid in the new context. Document- or analysis-scoped tiers (`%xcoref`)
/// also `Drop`. Other word-positional tiers we don't yet have a partition
/// implementation for (`%pho`, `%mod`, `%sin`, etc.) `Drop` rather than
/// `AttachFirst`, because attaching the parent's full per-word data to one
/// child would falsely claim the data covers all the original words. Free-form
/// utterance-level tiers (`%com`, `%xtra`, `%add`, etc., text tiers, user-defined,
/// unsupported) default to `AttachFirst`, preserve the data on the first child.
///
/// [`Partition`]: TierSplitPolicy::Partition
/// [`Drop`]: TierSplitPolicy::Drop
/// [`AttachFirst`]: TierSplitPolicy::AttachFirst
/// The coreference tier `batchalign3 coref` injects.
///
/// Named here rather than spelled inline so the policy below and the injector
/// cannot disagree about which label they mean.
const XCOREF_LABEL: &str = "xcoref";

fn policy_for_tier(tier: &DependentTier) -> TierSplitPolicy {
    match tier {
        DependentTier::UnreadableText(_) => TierSplitPolicy::Drop,

        // Per-word timing: partitionable by word index.
        DependentTier::Wor(_) => TierSplitPolicy::Partition,

        // Context-dependent or reference-structured: drop, regenerate downstream.
        DependentTier::Mor(_)
        | DependentTier::UnparsedMor(_)
        | DependentTier::Gra(_)
        | DependentTier::UnparsedGra(_) => TierSplitPolicy::Drop,

        // Word-positional but no partition implementation yet. Dropping is
        // honest: attaching to first child would claim phonological / sign
        // data covering all original words, which is wrong. Add to Partition
        // explicitly when a partition impl lands for each shape.
        DependentTier::Pho(_)
        | DependentTier::Mod(_)
        | DependentTier::Sin(_)
        | DependentTier::Modsyl(_)
        | DependentTier::Phosyl(_)
        | DependentTier::Phoaln(_)
        | DependentTier::UnparsedPho(_)
        | DependentTier::UnparsedMod(_)
        | DependentTier::UnparsedSin(_)
        | DependentTier::UnparsedWor(_)
        | DependentTier::UnparsedModsyl(_)
        | DependentTier::UnparsedPhosyl(_)
        | DependentTier::UnparsedPhoaln(_) => TierSplitPolicy::Drop,

        // `%phoint` indexes INTO `%pho`: it is per-phone time intervals
        // segmenting each `%pho` word. `%pho` is dropped two arms above, so
        // attaching these to the first child leaves interval bullets for
        // phones that are no longer in that utterance, and nothing on the
        // rest. It reached `AttachFirst` through the wildcard this match used
        // to end with, which is the failure the arm above is written to avoid.
        DependentTier::Phoint(_) | DependentTier::UnparsedPhoint(_) => TierSplitPolicy::Drop,

        // Free-form / loosely-structured utterance-level annotations:
        // preserve on first child rather than silently lose.
        //
        // Enumerated so a tier added to chatter stops compiling here until
        // someone decides what splitting it does.
        DependentTier::Act(_)
        | DependentTier::Add(_)
        | DependentTier::Alt(_)
        | DependentTier::Cod(_)
        | DependentTier::Coh(_)
        | DependentTier::Com(_)
        | DependentTier::Def(_)
        | DependentTier::Eng(_)
        | DependentTier::Err(_)
        | DependentTier::Exp(_)
        | DependentTier::Fac(_)
        | DependentTier::Flo(_)
        | DependentTier::Gls(_)
        | DependentTier::Gpx(_)
        | DependentTier::Int(_)
        | DependentTier::Ort(_)
        | DependentTier::Par(_)
        | DependentTier::Sit(_)
        | DependentTier::Spa(_)
        | DependentTier::Tim(_)
        | DependentTier::Unsupported(_) => TierSplitPolicy::AttachFirst,

        // `UserDefined` is a FAMILY, not a policy class, and enumerating the
        // variants gave it one arm. This pipeline emits exactly two labels:
        // `%xtra` is free-form utterance-level, but `%xcoref` is coreference
        // chains, whose links span document positions the split changes, which
        // is the same reason `%mor` and `%gra` are dropped above. The doc for
        // this function has always said document-scoped tiers drop; before the
        // variants were enumerated, `%xcoref` reached `AttachFirst` through the
        // wildcard and contradicted it silently.
        DependentTier::UserDefined(tier) if tier.label.as_str() == XCOREF_LABEL => {
            TierSplitPolicy::Drop
        }
        DependentTier::UserDefined(_) => TierSplitPolicy::AttachFirst,
    }
}

mod content_groups;
mod source_slots;
#[cfg(test)]
mod tests;
mod wor_partition;
mod word_ownership;
mod word_speaker;

use content_groups::{ChildPosition, ContentItemGroups, RebuiltChildren};
use source_slots::{SplitSourceSlots, morphology_roots};
use wor_partition::{PartitionedWorTiers, SplitWordTiming};
pub use word_ownership::WordSpeakerOwnership;
pub use word_speaker::{
    WordSpeakerPartition, WordSpeakerSource, WordSpeakerSplitOutcome, WordSpeakerSplitParts,
    WordSpeakerSplitPlan, WordSpeakerSplitRefusal,
};

fn rebuild_split<'source, Affiliation>(
    content_groups: &ContentItemGroups<'source, Affiliation>,
    mut speaker: impl FnMut(
        &content_groups::ContentGroup<'source, Affiliation>,
    ) -> talkbank_model::SpeakerCode,
) -> RebuiltChildren {
    let utt = content_groups.source();
    // The parent's main-tier bullet is not carried: it measures no child of a
    // split (see `SplitMainTimingEvidence::Unmeasured`).

    let parent_main_span = utt.main.location;
    let parent_speaker_span = utt.main.speaker_location;
    content_groups.rebuild(|position, group| {
        let ending = match position {
            ChildPosition::First(ending) | ChildPosition::Interior(ending) => {
                Some(ending.terminator(parent_main_span))
            }
            ChildPosition::Last => utt.main.content.terminator.clone(),
        };
        let mut main = MainTier::new(
            talkbank_model::MainTierLocations {
                line: parent_main_span,
                speaker: parent_speaker_span,
                content: talkbank_model::Location::Unlocated,
            },
            speaker(group),
            group.cloned_content(),
            ending,
        );
        // Language code applies to every child (utterance-scope), set
        // it at construction time. Linkers, terminator and postcodes use the
        // admitted position below; word-derived bullets follow tier attachment.
        if let Some(ref lang) = utt.main.content.language_code {
            main.content = main.content.with_language_code(lang.clone());
        }
        let mut child = Utterance::new(main);
        match position {
            ChildPosition::First(_) => {
                child.edit_tiers().main.content.linkers = utt.main.content.linkers.clone();
                for tier in &utt.dependent_tiers {
                    if matches!(policy_for_tier(&tier.tier), TierSplitPolicy::AttachFirst) {
                        child.edit_tiers().dependent_tiers.push(tier.clone());
                    }
                }
            }
            ChildPosition::Interior(_) => {}
            ChildPosition::Last => {
                child.edit_tiers().main.content.postcodes = utt.main.content.postcodes.clone();
            }
        }
        child
    })
}

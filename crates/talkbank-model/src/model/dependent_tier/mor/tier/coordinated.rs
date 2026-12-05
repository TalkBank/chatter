//! Coordinated `%mor` / `%gra` mutation: splice items on the morphological tier
//! while keeping the grammatical-relation tier's indices, heads, and cardinality
//! consistent.
//!
//! [`MorTier::splice_range_coordinated`]
//! replaces a range of items with a [`SplicedBlock`];
//! [`MorTier::splice_coordinated`] is the
//! same for a range of one item. The parent re-exports every type here
//! (`mor::tier::...` and `mor::...`).
//!
//! # Where a host dependent of a replaced item points afterwards
//!
//! A host relation outside the replaced range whose head is a replaced chunk
//! depended on a WORD. After the splice it must depend on the chunk of the new
//! block that stands for that word, and only the caller knows the
//! correspondence between old and new items. The caller states it as a
//! [`HostRedirects`], one [`ItemTarget`] per replaced item: a named block
//! chunk, or the item's counterpart in the block. There is no default target:
//! a statement that cannot place a dependent is refused.
//!
//! # Where the block's root attaches
//!
//! The block's span root (its one relation with head `0`) attaches where the
//! caller's [`SpanRoot`] says: the utterance's root (relation `ROOT`), or a
//! host chunk named as it is numbered BEFORE the splice, with the relation the
//! span root takes under it (an [`AttachmentRelation`], which cannot be
//! `ROOT`). The splice translates the chunk like every other host head.
//!
//! What the splice guarantees and refuses, with a worked L2 example, is
//! documented on [`MorTier::splice_range_coordinated`].

mod block;
mod error;
mod host_chunks;

pub use block::{BlockChunk, SplicedBlock, SplicedBlockError};
pub use error::{CoordinatedMutationError, RootPlacementRefusal};

use block::{BlockHead, BlockRelation};
use host_chunks::{
    AdmittedHost, HostWindow, KeptChunk, Place, PostHead, PreChunk, PreHead, ReplacedChunk,
    ReplacedItem, ReplacementItems,
};

use crate::alignment::indices::{GraHeadRef, SemanticWordIndex1};
use crate::model::NonEmptyVec;
use crate::model::dependent_tier::gra::{GraTier, GrammaticalRelation, GrammaticalRelationType};
use crate::model::dependent_tier::mor::item::Mor;

use super::MorTier;

/// Where every host dependent of one replaced item points after the splice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemTarget {
    /// The item's counterpart: the block item at the same position. A
    /// dependent of old chunk `j` points at the counterpart's chunk `j` when
    /// the two items have the same chunk count, and otherwise at the
    /// counterpart's head chunk, its one chunk whose head lies outside the
    /// item ([`CoordinatedMutationError::NoUniqueHeadChunk`] when a dependent
    /// needs one that is not unique).
    Counterpart,
    /// This chunk of the block, for every dependent of the item.
    Chunk(BlockChunk),
}

/// Where host dependents of the replaced items point after a coordinated
/// splice: the caller's statement of how old items correspond to new ones.
///
/// It is checked against the admitted host and the block before anything
/// changes, so it is validated where the facts it depends on (the old items'
/// chunk counts, the block's chunks and heads) are known, and nowhere else.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostRedirects {
    /// Old item `k` corresponds to block item `k`: [`ItemTarget::Counterpart`]
    /// for every item, and the item counts must be equal.
    ByItem,
    /// One target per replaced old item, in order. A caller can state one
    /// item's target and let the others follow their counterparts.
    PerItem(Vec<ItemTarget>),
}

/// The relation a span root takes under a host chunk: any label but `ROOT`
/// (or the retired `INCROOT`), so a root label under a head is
/// unrepresentable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttachmentRelation(GrammaticalRelationType);

/// A root label (`ROOT` or `INCROOT`, any case, any subtype) offered as the
/// relation of a span root under a host chunk.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{label} is a root label; a span root under a host chunk takes a dependent relation")]
pub struct RootRelationUnderHost {
    /// The label offered.
    pub label: GrammaticalRelationType,
}

impl AttachmentRelation {
    /// The relation `label`, refused when it is a root label.
    pub fn new(label: GrammaticalRelationType) -> Result<Self, RootRelationUnderHost> {
        if crate::validation::utterance::gra_relation_vocabulary::is_root_label(label.as_str()) {
            Err(RootRelationUnderHost { label })
        } else {
            Ok(Self(label))
        }
    }

    /// The label.
    #[must_use]
    pub const fn as_relation(&self) -> &GrammaticalRelationType {
        &self.0
    }
}

/// Where the block's span root attaches after a coordinated splice.
///
/// There is no positional default: the caller states it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpanRoot {
    /// The utterance's root: the span root gets head `0` and relation
    /// `ROOT`. Refused while a host relation outside the replaced range is
    /// already the root.
    UtteranceRoot,
    /// Under a host chunk, with a dependent relation.
    HostChunk {
        /// The host chunk, numbered as BEFORE the splice (the numbering the
        /// caller read it in); the splice translates it. It must lie outside
        /// the replaced range, within the host, and not depend on the range.
        chunk: SemanticWordIndex1,
        /// The relation the span root takes under it.
        relation: AttachmentRelation,
    },
}

impl SpanRoot {
    /// The span root a `%gra` head names, for a caller that reads the anchor
    /// off a host relation (such as the head the span's last word had, from
    /// [`GrammaticalRelation::head`] or
    /// [`MorTier::governing_head_for_item`]): the head is already typed, and
    /// [`GraHeadRef::Word`] carries the host chunk as the
    /// [`SemanticWordIndex1`] that [`SpanRoot::HostChunk`] takes, so nothing
    /// is checked again.
    /// [`GraHeadRef::Root`] is the utterance's root, whose relation is always
    /// `ROOT`, so `relation` is the span root's relation only under a word.
    #[must_use]
    pub fn from_gra_head(head: GraHeadRef, relation: AttachmentRelation) -> Self {
        match head {
            GraHeadRef::Root => Self::UtteranceRoot,
            GraHeadRef::Word(chunk) => Self::HostChunk { chunk, relation },
        }
    }
}

/// Where a dependent of one replaced old chunk goes.
#[derive(Debug, Clone, Copy)]
enum ChunkRedirect {
    /// To this chunk of the block.
    To(BlockChunk),
    /// Nowhere that can be read off the block: its item's counterpart has
    /// `head_chunks` (not exactly one) chunks headed outside it. An error
    /// only if a host relation actually depends on it.
    NoUniqueHead {
        /// The replaced item.
        item: ReplacedItem,
        /// How many chunks of the new item have a head outside it.
        head_chunks: usize,
    },
}

/// A [`HostRedirects`] validated against one admitted host range and one
/// block: one [`ChunkRedirect`] per replaced old chunk, in the range's chunk
/// order, so a [`ReplacedChunk`] is its position here. Built only by
/// [`MatchedRedirects::resolve`].
struct ChunkRedirects(Vec<ChunkRedirect>);

/// Contiguous chunks of one admitted replacement item.
struct BlockItemChunks {
    first: BlockChunk,
    count: usize,
}

impl BlockItemChunks {
    fn contains(&self, chunk: BlockChunk) -> bool {
        (self.first.get()..self.first.advanced_by(self.count).get()).contains(&chunk.get())
    }

    fn iter(&self) -> impl Iterator<Item = BlockChunk> {
        self.first.and_following(self.count)
    }
}

/// One proposed target per admitted MOR item. Both source ranges stay borrowed
/// until the proposal becomes exactly one redirect per replaced GRA chunk.
struct MatchedRedirects<'a> {
    window: &'a HostWindow<'a>,
    block: &'a SplicedBlock,
    targets: HostRedirects,
}

impl<'a> MatchedRedirects<'a> {
    fn admit(
        targets: HostRedirects,
        window: &'a HostWindow<'a>,
        block: &'a SplicedBlock,
    ) -> Result<Self, CoordinatedMutationError> {
        let old_items = window.items().len();
        let new_items = block.items().len();
        match &targets {
            HostRedirects::ByItem if old_items != new_items => {
                return Err(CoordinatedMutationError::RedirectItemCountsDiffer {
                    old_items,
                    new_items,
                });
            }
            HostRedirects::PerItem(targets) if old_items != targets.len() => {
                return Err(CoordinatedMutationError::RedirectCountMismatch {
                    targets: targets.len(),
                    old_items,
                });
            }
            HostRedirects::ByItem | HostRedirects::PerItem(_) => {}
        }
        Ok(Self {
            window,
            block,
            targets,
        })
    }

    fn resolve(self) -> Result<ChunkRedirects, CoordinatedMutationError> {
        let block = self.block;
        let new_items = block.items();
        let mut chunks = Vec::with_capacity(self.window.replaced_count().get());
        // The block chunk where the current item's counterpart begins.
        let mut counterpart_start = BlockChunk::FIRST;
        for (item, old) in ReplacedItem::numbered(self.window.items().iter()) {
            let target = match &self.targets {
                HostRedirects::ByItem => ItemTarget::Counterpart,
                HostRedirects::PerItem(targets) => targets[item.get()],
            };
            let counterpart = item.counterpart(new_items).map(|new| {
                let span = BlockItemChunks {
                    first: counterpart_start,
                    count: new.count_chunks(),
                };
                counterpart_start = counterpart_start.advanced_by(span.count);
                span
            });
            let old_count = old.count_chunks();
            match (target, counterpart) {
                (ItemTarget::Chunk(target), _) => {
                    if target.get() <= block.chunk_count() {
                        chunks.extend(std::iter::repeat_n(ChunkRedirect::To(target), old_count));
                    } else {
                        return Err(CoordinatedMutationError::RedirectOutOfBlock {
                            item: item.get(),
                            target,
                            new_chunks: block.chunk_count(),
                        });
                    }
                }
                (ItemTarget::Counterpart, None) => {
                    return Err(CoordinatedMutationError::NoCounterpart {
                        item: item.get(),
                        new_items: new_items.len(),
                    });
                }
                (ItemTarget::Counterpart, Some(item_chunks)) => {
                    if old_count == item_chunks.count {
                        chunks.extend(item_chunks.iter().map(ChunkRedirect::To));
                    } else {
                        let redirect = ChunkRedirects::head_chunk(block, item, &item_chunks);
                        chunks.extend(std::iter::repeat_n(redirect, old_count));
                    }
                }
            }
        }
        Ok(ChunkRedirects(chunks))
    }
}

impl ChunkRedirects {
    /// The head chunk of a block item (`item_chunks`): its one chunk whose
    /// head is the span root or another item's chunk.
    fn head_chunk(
        block: &SplicedBlock,
        item: ReplacedItem,
        item_chunks: &BlockItemChunks,
    ) -> ChunkRedirect {
        let mut headed_outside =
            item_chunks
                .iter()
                .filter(|chunk| match block.relation(*chunk).head {
                    BlockHead::SpanRoot => true,
                    BlockHead::Chunk(head) => !item_chunks.contains(head),
                });
        match (headed_outside.next(), headed_outside.next()) {
            (Some(chunk), None) => ChunkRedirect::To(chunk),
            (None, _) => ChunkRedirect::NoUniqueHead {
                item,
                head_chunks: 0,
            },
            (Some(_), Some(_)) => ChunkRedirect::NoUniqueHead {
                item,
                head_chunks: 2 + headed_outside.count(),
            },
        }
    }

    /// The block chunk for host relation `dependent`, whose head is the
    /// replaced chunk `head`. `resolve` built one entry per replaced chunk
    /// and only [`Geometry::locate`] makes a [`ReplacedChunk`], from the same
    /// range, so the entry exists.
    fn target(
        &self,
        dependent: PreChunk,
        head: ReplacedChunk,
    ) -> Result<BlockChunk, CoordinatedMutationError> {
        match self.0[head.position()] {
            ChunkRedirect::To(chunk) => Ok(chunk),
            ChunkRedirect::NoUniqueHead { item, head_chunks } => {
                Err(CoordinatedMutationError::NoUniqueHeadChunk {
                    dependent: dependent.as_semantic().as_usize(),
                    item: item.get(),
                    head_chunks,
                })
            }
        }
    }
}

/// Where the span root attaches after the splice: its post-splice head and
/// its relation.
struct RootAttachment {
    /// The utterance's root, or a kept host chunk renumbered.
    head: PostHead,
    /// `ROOT` under the utterance's root, else the caller's relation.
    relation: GrammaticalRelationType,
}

impl RootAttachment {
    /// Where `root` attaches after the splice, validated against the
    /// admitted `host` and the range's `geometry` before anything changes.
    fn resolve(window: &HostWindow<'_>, root: SpanRoot) -> Result<Self, RootPlacementRefusal> {
        let host = window.host();
        let geometry = window.geometry();
        let (anchor, relation) = match root {
            SpanRoot::UtteranceRoot => {
                let host_root = window
                    .retained()
                    .into_iter()
                    .flatten()
                    .find(|(_, relation)| matches!(PreHead::of(relation), PreHead::Root));
                return match host_root {
                    Some((chunk, _)) => Err(RootPlacementRefusal::UtteranceRootTaken {
                        host_root: chunk.original().as_semantic(),
                    }),
                    None => Ok(Self {
                        head: PostHead::Root,
                        relation: GrammaticalRelationType::root(),
                    }),
                };
            }
            SpanRoot::HostChunk { chunk, relation } => (PreChunk::named(chunk), relation),
        };
        if host.relation(anchor).is_none() {
            return Err(RootPlacementRefusal::SpanRootOutOfHost {
                chunk: anchor.as_semantic(),
                host_chunks: host.chunk_count(),
            });
        }
        let kept = match geometry.locate(anchor) {
            Place::Kept(kept) => kept,
            Place::Replaced(_) => {
                return Err(RootPlacementRefusal::SpanRootInReplacedRange {
                    chunk: anchor.as_semantic(),
                    first: geometry.first_replaced().as_semantic(),
                    last: geometry.last_replaced().as_semantic(),
                });
            }
        };
        // The anchor's own chain of heads must not reach the replaced range,
        // or the span would hang under a word that hangs under the span.
        // The walk ends at the root, at a head past the host (a host defect
        // the splice does not touch), or after as many steps as the host has
        // chunks (a host cycle that does not pass through the range, which
        // the splice neither makes nor joins).
        let mut current = anchor;
        for _ in 0..host.chunk_count() {
            let Some(relation) = host.relation(current) else {
                break;
            };
            match PreHead::of(relation) {
                PreHead::Root => break,
                PreHead::Chunk(head) => match geometry.locate(head) {
                    Place::Replaced(_) => {
                        return Err(RootPlacementRefusal::SpanRootDependsOnSpan {
                            chunk: anchor.as_semantic(),
                            through: head.as_semantic(),
                        });
                    }
                    Place::Kept(_) => current = head,
                },
            }
        }
        Ok(Self {
            head: PostHead::Chunk(geometry.translate(kept)),
            relation: relation.0,
        })
    }
}

/// Which root attachment a prepared splice used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpliceAttachment {
    /// The caller's first attachment was admitted.
    Requested,
    /// The caller supplied an alternate attachment after a root refusal.
    Fallback {
        /// Why the original root placement was refused.
        refused: RootPlacementRefusal,
    },
}

/// A prepared edit that exclusively borrows its exact MOR and GRA destinations.
///
/// The caller may inspect the proposed relations before committing. Dropping
/// the plan releases both borrows and leaves the tiers untouched.
#[must_use = "commit the prepared splice to change the tiers"]
pub struct CoordinatedSplicePlan<'a> {
    mor: &'a mut MorTier,
    gra: &'a mut GraTier,
    payload: PreparedSplice,
}

struct PreparedSplice {
    /// The host items replaced.
    item_range: std::ops::Range<usize>,
    /// The items that replace them.
    mors: Vec<Mor>,
    /// The whole `%gra` tier after the splice, in the post-splice numbering.
    relations: NonEmptyVec<GrammaticalRelation>,
    /// The attachment choice admitted against the host window.
    attachment: SpliceAttachment,
}

impl CoordinatedSplicePlan<'_> {
    /// The host relations before the splice, in their original numbering.
    #[must_use]
    pub fn original_relations(&self) -> &[GrammaticalRelation] {
        self.gra.relations()
    }

    /// The exact relations that committing this plan will write.
    #[must_use]
    pub fn proposed_relations(&self) -> &[GrammaticalRelation] {
        self.payload.relations.as_slice()
    }

    /// Whether the plan uses the requested root or the caller's alternate.
    #[must_use]
    pub const fn attachment(&self) -> SpliceAttachment {
        self.payload.attachment
    }

    /// Write the prepared edit to both borrowed tiers.
    pub fn commit(self) {
        self.mor
            .items
            .0
            .splice(self.payload.item_range, self.payload.mors);
        self.gra.replace_relations(self.payload.relations);
    }
}

impl PreparedSplice {
    fn prepare(
        mor: &MorTier,
        gra: &GraTier,
        item_range: std::ops::Range<usize>,
        block: SplicedBlock,
        root: SpanRoot,
        redirects: HostRedirects,
        fallback: impl FnOnce(RootPlacementRefusal) -> Option<SpanRoot>,
    ) -> Result<Self, CoordinatedMutationError> {
        let old_items = ReplacementItems::admit(mor.items.as_slice(), &item_range)?;
        let host = AdmittedHost::admit(gra.relations())?;
        let window = HostWindow::admit(host, old_items, block.chunks())?;
        let geometry = window.geometry();
        let (root, attachment) = match RootAttachment::resolve(&window, root) {
            Ok(root) => (root, SpliceAttachment::Requested),
            Err(refused) => {
                let alternate = fallback(refused).ok_or(refused)?;
                (
                    RootAttachment::resolve(&window, alternate)?,
                    SpliceAttachment::Fallback { refused },
                )
            }
        };
        let redirects = MatchedRedirects::admit(redirects, &window, &block)?.resolve()?;

        let (mors, block_relations) = block.into_parts();
        // The block's relations at their host numbers, its span root where
        // `root` attaches it.
        let placed_block = block_relations.try_map_indexed(
            |position, BlockRelation { head, relation }| -> Result<_, CoordinatedMutationError> {
                let chunk = BlockChunk::at_position(position);
                let index = geometry.place(chunk).position()?;
                Ok(match head {
                    BlockHead::SpanRoot => {
                        GrammaticalRelation::new(index, root.head.written()?, root.relation.clone())
                    }
                    BlockHead::Chunk(head) => GrammaticalRelation::new(
                        index,
                        GraHeadRef::Word(geometry.place(head).position()?),
                        relation,
                    ),
                })
            },
        )?;

        // Every host relation outside the range, renumbered, with its head
        // renumbered or (a head into the range) redirected into the block;
        // the block goes where the range began.
        let mut prefix = Vec::with_capacity(
            window.host().chunk_count() - window.replaced_count().get() + placed_block.len(),
        );
        let relocate = |(kept, relation): (KeptChunk, &GrammaticalRelation)| -> Result<_, CoordinatedMutationError> {
            let head = match PreHead::of(relation) {
                PreHead::Root => PostHead::Root,
                PreHead::Chunk(head) => match geometry.locate(head) {
                    Place::Kept(head) => PostHead::Chunk(geometry.translate(head)),
                    Place::Replaced(head) => PostHead::Chunk(geometry.place(redirects.target(kept.original(), head)?)),
                },
            };
            Ok(GrammaticalRelation::new(
                geometry.translate(kept).position()?,
                head.written()?,
                relation.relation().clone(),
            ))
        };
        let [before, after] = window.retained();
        for relation in before.map(relocate) {
            prefix.push(relation?);
        }
        let mut relations = placed_block.append_to(prefix);
        for relation in after.map(relocate) {
            relations.push(relation?);
        }
        Ok(Self {
            item_range: window.items().range(),
            mors,
            relations,
            attachment,
        })
    }
}

impl MorTier {
    /// Prepare a coordinated range splice for inspection before it is written.
    ///
    /// # Errors
    ///
    /// Returns the same admission refusals as [`Self::splice_range_coordinated`].
    pub fn prepare_range_coordinated<'a>(
        &'a mut self,
        gra: &'a mut GraTier,
        item_range: std::ops::Range<usize>,
        block: SplicedBlock,
        root: SpanRoot,
        redirects: HostRedirects,
    ) -> Result<CoordinatedSplicePlan<'a>, CoordinatedMutationError> {
        self.prepare_range_coordinated_with_root_fallback(
            gra,
            item_range,
            block,
            root,
            redirects,
            |_| None,
        )
    }

    /// Prepare a coordinated range splice with one caller-selected alternate root.
    ///
    /// A refused root placement calls `fallback` while the block and redirects
    /// are still intact. A supplied alternate is checked against the same
    /// admitted host window before preparing relations. The plan records
    /// which attachment was used.
    ///
    /// # Errors
    ///
    /// Returns the original root refusal if the caller declines, the alternate
    /// root refusal if placement still fails, or any other coordinated-splice
    /// admission error. Both tiers stay untouched on every error.
    pub fn prepare_range_coordinated_with_root_fallback<'a>(
        &'a mut self,
        gra: &'a mut GraTier,
        item_range: std::ops::Range<usize>,
        block: SplicedBlock,
        root: SpanRoot,
        redirects: HostRedirects,
        fallback: impl FnOnce(RootPlacementRefusal) -> Option<SpanRoot>,
    ) -> Result<CoordinatedSplicePlan<'a>, CoordinatedMutationError> {
        let payload =
            PreparedSplice::prepare(self, gra, item_range, block, root, redirects, fallback)?;
        Ok(CoordinatedSplicePlan {
            mor: self,
            gra,
            payload,
        })
    }

    /// Replace a contiguous range of items with `block` and adjust the
    /// `%gra` tier to match, atomically: on any error, neither tier changes.
    ///
    /// # Arguments
    ///
    /// - `item_range`: the `%mor` items replaced, ordered and nonempty
    ///   ([`CoordinatedMutationError::InvalidItemRange`],
    ///   [`CoordinatedMutationError::ItemIndexOutOfBounds`]). The host
    ///   `%gra` tier must hold a relation for every chunk up to the end of
    ///   the range ([`CoordinatedMutationError::GraTierTooShort`]); it is
    ///   never clamped. Each host relation's index must be its chunk
    ///   ([`CoordinatedMutationError::HostIndexOutOfOrder`]), since every
    ///   head is read as a chunk number.
    /// - `block`: the replacement items and their block-relative relations,
    ///   a tree with one span root ([`SplicedBlock`]).
    /// - `root`: where the span root attaches, a [`SpanRoot`].
    /// - `redirects`: which block chunk each host dependent of a replaced item
    ///   points at afterwards, a [`HostRedirects`].
    ///
    /// # What changes
    ///
    /// The items and their relations are replaced; a block relation's index
    /// and head become host chunks (the block's chunk plus the number of
    /// chunks before the range), and the span root takes the head and
    /// relation its [`SpanRoot`] gives. Host relations after the block move
    /// by `new_chunks - old_chunks`, as do host heads pointing past the
    /// range. A host head pointing INTO the range is rewritten through
    /// `redirects`. Every number the result holds is made by one translation
    /// from the host's numbering before the splice, which a replaced chunk
    /// cannot pass through (`host_chunks.rs` in this module).
    ///
    /// # Guarantees and refusals
    ///
    /// On success the splice adds no cycle and no second root: if the host
    /// `%gra` was a tree (exactly one relation with head `0`, every chain of heads
    /// reaching it), the result is a tree. Three facts make that so, each checked
    /// before anything changes:
    ///
    /// - the block is a tree with exactly one root, the span root
    ///   ([`SplicedBlock::new`] refuses anything else);
    /// - the span root attaches to the utterance's root only when no host relation
    ///   outside the replaced range is already a root
    ///   ([`CoordinatedMutationError::UtteranceRootTaken`]), and to a host chunk
    ///   only when that chunk lies outside the range, within the host, and its own
    ///   chain of heads does not reach the range
    ///   ([`CoordinatedMutationError::SpanRootInReplacedRange`],
    ///   [`CoordinatedMutationError::SpanRootOutOfHost`],
    ///   [`CoordinatedMutationError::SpanRootDependsOnSpan`]);
    /// - every host relation that depended on a replaced chunk is redirected into
    ///   the block, by the caller's statement ([`HostRedirects`]), never by
    ///   position.
    ///
    /// A host that was not a tree keeps its own defects (a cycle elsewhere, a
    /// second root) and gains none. Every refusal leaves both tiers unchanged.
    ///
    ///
    /// # Example: an L2 span that grows past its host head
    ///
    /// In `dont@s:eng mal geh .` the host's primary parse has `dont -> geh` and
    /// `mal -> dont`. The span `dont` is reparsed as `do~n't`, one item of two
    /// chunks whose head chunk is `do` (`n't` depends on it). The dependent of
    /// the span's primary representative, `mal`, moves to the span root `do`
    /// (its counterpart's head chunk), and the span root keeps depending on
    /// `geh`, chunk 3 as numbered before the splice and chunk 4 after it, with
    /// the relation it had there.
    ///
    /// ```text
    /// host   *CHI:  dont@s:eng mal geh .
    ///        %mor:  x|dont adv|mal v|gehen .
    ///        %gra:  1|3|AUX 2|1|ADV 3|0|ROOT 4|3|PUNCT
    /// block  %mor:  aux|do~neg|not            (one item, two chunks)
    ///        %gra:  1|0|AUX 2|1|NEG           (do is the span root)
    ///
    /// splice_range_coordinated(gra, 0..1, SplicedBlock::new(..)?,
    ///     SpanRoot::HostChunk { chunk: 3, relation: AUX },   (where dont was)
    ///     HostRedirects::ByItem)
    ///
    /// result %mor:  aux|do~neg|not adv|mal v|gehen .
    ///        %gra:  1|4|AUX 2|1|NEG 3|1|ADV 4|0|ROOT 5|4|PUNCT
    /// ```
    ///
    /// `mal` (`3|1|ADV`) depends on `do`, the head chunk of the counterpart
    /// of `dont`; the span root (`1|4|AUX`) depends on `geh`, named as chunk 3
    /// and now chunk 4. The anchor is read off the host relation of the
    /// span's word ([`GrammaticalRelation::head`], or
    /// [`MorTier::governing_head_for_item`]) with [`SpanRoot::from_gra_head`].
    /// This exact case runs over parsed CHAT in the parser-tests crate
    /// (`host_redirects_corpus.rs`,
    /// `the_span_root_and_a_dependent_follow_their_words_through_a_growing_splice`),
    /// beside the other L2 shapes and every refusal.
    pub fn splice_range_coordinated(
        &mut self,
        gra: &mut GraTier,
        item_range: std::ops::Range<usize>,
        block: SplicedBlock,
        root: SpanRoot,
        redirects: HostRedirects,
    ) -> Result<(), CoordinatedMutationError> {
        self.prepare_range_coordinated(gra, item_range, block, root, redirects)?
            .commit();
        Ok(())
    }

    /// Replace the item at `item_idx` with `block`: exactly
    /// [`Self::splice_range_coordinated`] over `item_idx..item_idx + 1`
    /// ([`HostRedirects::ByItem`] is the natural statement for one item
    /// replaced by one).
    pub fn splice_coordinated(
        &mut self,
        gra: &mut GraTier,
        item_idx: usize,
        block: SplicedBlock,
        root: SpanRoot,
        redirects: HostRedirects,
    ) -> Result<(), CoordinatedMutationError> {
        // The one index whose range cannot be written is past every tier.
        let Some(end) = item_idx.checked_add(1) else {
            return Err(CoordinatedMutationError::ItemIndexOutOfBounds {
                index: item_idx,
                len: self.items.len(),
            });
        };
        self.splice_range_coordinated(gra, item_idx..end, block, root, redirects)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A root label, in any case and with any subtype, cannot be the relation
    /// of a span root under a host chunk; a dependent label can.
    /// Guards: Root labels cannot become host attachment relations in any supported spelling.
    /// Kind: boundary
    /// Not a type: `AttachmentRelation` consumes a grammatical label only after excluding root
    ///   semantics. Raw ROOT case variants subtypes and INCROOT must be refused while NMOD ROOTS
    ///   and DEP admit.
    /// State: none
    /// Concurrency: none
    #[test]
    fn a_root_label_is_not_an_attachment_relation() -> Result<(), Box<dyn std::error::Error>> {
        for label in ["ROOT", "root", "ROOT-x", "INCROOT"] {
            assert_eq!(
                AttachmentRelation::new(label.try_into()?),
                Err(RootRelationUnderHost {
                    label: GrammaticalRelationType::new(label)?
                }),
                "{label}"
            );
        }
        for label in ["NMOD", "ROOTS", "DEP"] {
            assert_eq!(
                AttachmentRelation::new(label.try_into()?)
                    .map(|relation| relation.as_relation().as_str().to_owned()),
                Ok(label.to_owned())
            );
        }
        Ok(())
    }
}

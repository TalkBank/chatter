//! The numberings a coordinated splice moves between, each its own type, and
//! the one translation from the host's numbering before the splice to its
//! numbering after it.
//!
//! Five spaces meet in a splice, every one a `usize` underneath:
//!
//! - [`PreChunk`]: a host chunk numbered as BEFORE the splice, the numbering
//!   the caller read the host in and every host head is written in;
//! - [`PostChunk`]: a host chunk numbered as AFTER the splice, the numbering
//!   the result is written in;
//! - [`BlockChunk`]: a chunk of the new block, numbered within the block;
//! - [`ReplacedChunk`]: a chunk of the replaced range, 0-based within it,
//!   which is how a redirect is looked up;
//! - [`ReplacedItem`]: an item of the replaced range, 0-based within it,
//!   which names its counterpart in the block.
//!
//! ```mermaid
//! flowchart LR
//!     raw["host %gra relations"] -->|"AdmittedHost::admit<br/>(index is its chunk)"| pre["PreChunk"]
//!     named["SpanRoot::HostChunk"] -->|"PreChunk::named"| pre
//!     pre -->|"Geometry::locate"| place{"Place"}
//!     place -->|"Kept"| kept["KeptChunk"]
//!     place -->|"Replaced"| replaced["ReplacedChunk"]
//!     kept -->|"Geometry::translate"| post["PostChunk"]
//!     replaced -->|"ChunkRedirects::target"| block["BlockChunk"]
//!     block -->|"Geometry::place"| post
//!     post -->|"PostChunk::position"| written["written relation"]
//! ```
//!
//! [`Geometry::translate`] is the only route from a pre-splice chunk to a
//! post-splice one, and it takes only a [`KeptChunk`]. [`HostWindow::retained`]
//! makes those while walking the unchanged relations. [`Geometry::locate`]
//! classifies authored heads that can point into the replacement range.
//! [`Geometry::place`] is the only route from a block
//! chunk. A [`PostChunk`] is never built from a number, so no pre-splice index
//! can be written into the post-splice tier. A [`PreChunk`] is made only from
//! what is already in the pre-splice numbering: a position of the admitted
//! host, a head the host wrote ([`PreHead::of`]), a chunk the caller named
//! ([`PreChunk::named`]), or the range's own bounds, read from the host's
//! relations, for a refusal to name. [`PostChunk::position`] is the one
//! narrowing edge: a renumbered chunk past the `%gra` range is refused.
//! [`ReplacedChunk::position`] stays a bare `usize` because it indexes the
//! redirect table built in the range's order; only [`Geometry::locate`] makes
//! one, from the same range, so it is in bounds.

use std::num::{NonZeroU32, NonZeroUsize};

use super::CoordinatedMutationError;
use super::block::BlockChunk;
use crate::alignment::indices::{GraHeadRef, SemanticWordIndex1};
use crate::model::dependent_tier::gra::GrammaticalRelation;
use crate::model::dependent_tier::mor::item::Mor;

/// A host chunk numbered as before the splice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct PreChunk(SemanticWordIndex1);

impl PreChunk {
    /// The host chunk a caller named: the public API numbers host chunks as
    /// before the splice, the numbering the caller read them in.
    pub(super) const fn named(chunk: SemanticWordIndex1) -> Self {
        Self(chunk)
    }

    /// The chunk as the public API, and its refusals, name it.
    pub(super) const fn as_semantic(self) -> SemanticWordIndex1 {
        self.0
    }
}

/// What a host relation depends on, in the pre-splice numbering.
#[derive(Debug, Clone, Copy)]
pub(super) enum PreHead {
    /// The utterance's root (`0`).
    Root,
    /// A host chunk, which may lie past the host (a host defect the splice
    /// keeps, translated like any other chunk after the range).
    Chunk(PreChunk),
}

impl PreHead {
    /// The head of `relation`.
    pub(super) const fn of(relation: &GrammaticalRelation) -> Self {
        match relation.head() {
            GraHeadRef::Root => Self::Root,
            GraHeadRef::Word(chunk) => Self::Chunk(PreChunk(chunk)),
        }
    }
}

/// The host's `%gra` relations, admitted: relation `k` of the tier (from 1)
/// has index `k`, so a head names a chunk in the numbering the relations
/// stand in, and a relation's chunk is its position. Built only by
/// [`Self::admit`].
pub(super) struct AdmittedHost<'a> {
    relations: &'a [GrammaticalRelation],
}

impl<'a> AdmittedHost<'a> {
    /// Admit `relations`, refusing the first whose index is not its chunk
    /// ([`CoordinatedMutationError::HostIndexOutOfOrder`]).
    pub(super) fn admit(
        relations: &'a [GrammaticalRelation],
    ) -> Result<Self, CoordinatedMutationError> {
        let out_of_order = relations
            .iter()
            .enumerate()
            .find(|(position, relation)| relation.index().as_usize() != position + 1);
        match out_of_order {
            Some((position, relation)) => Err(CoordinatedMutationError::HostIndexOutOfOrder {
                chunk: position + 1,
                index: relation.index(),
            }),
            None => Ok(Self { relations }),
        }
    }

    /// The chunk at 0-based `position`, or `None` past the host.
    fn chunk_at(&self, position: usize) -> Option<PreChunk> {
        self.relations
            .get(position)
            .map(|relation| PreChunk(relation.index()))
    }

    /// The relation of `chunk`, or `None` past the host.
    pub(super) fn relation(&self, chunk: PreChunk) -> Option<&'a GrammaticalRelation> {
        // A chunk is 1-based, so its position is one less and cannot wrap.
        self.relations.get(chunk.0.as_usize() - 1)
    }

    /// How many chunks (relations) the host has.
    pub(super) const fn chunk_count(&self) -> usize {
        self.relations.len()
    }
}

/// An ordered, nonempty range of actual items from one host MOR tier.
pub(super) struct ReplacementItems<'a> {
    before: &'a [Mor],
    first: &'a Mor,
    rest: &'a [Mor],
}

impl<'a> ReplacementItems<'a> {
    pub(super) fn admit(
        items: &'a [Mor],
        range: &std::ops::Range<usize>,
    ) -> Result<Self, CoordinatedMutationError> {
        let Some((first, rest)) = items.get(range.clone()).and_then(<[Mor]>::split_first) else {
            return Err(if range.is_empty() {
                CoordinatedMutationError::InvalidItemRange {
                    start: range.start,
                    end: range.end,
                }
            } else {
                CoordinatedMutationError::ItemIndexOutOfBounds {
                    index: range.end,
                    len: items.len(),
                }
            });
        };
        Ok(Self {
            before: &items[..range.start],
            first,
            rest,
        })
    }

    pub(super) const fn len(&self) -> usize {
        1 + self.rest.len()
    }

    pub(super) fn range(&self) -> std::ops::Range<usize> {
        let start = self.before.len();
        start..start + self.len()
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = &'a Mor> {
        std::iter::once(self.first).chain(self.rest)
    }

    fn chunk_offset(&self) -> usize {
        self.before.iter().map(Mor::count_chunks).sum()
    }

    fn chunk_count(&self) -> NonZeroUsize {
        let additional =
            self.first.post_clitics.len() + self.rest.iter().map(Mor::count_chunks).sum::<usize>();
        NonZeroUsize::MIN.saturating_add(additional)
    }
}

/// A host chunk outside the replaced range, as [`Geometry::locate`] found
/// it: the only thing [`Geometry::translate`] takes.
#[derive(Debug, Clone, Copy)]
pub(super) struct KeptChunk(PreChunk);

impl KeptChunk {
    pub(super) const fn original(self) -> PreChunk {
        self.0
    }
}

/// A chunk of the replaced range, 0-based within it.
#[derive(Debug, Clone, Copy)]
pub(super) struct ReplacedChunk(usize);

impl ReplacedChunk {
    /// Its position within the range, for the per-chunk redirect table
    /// built in the same order.
    pub(super) const fn position(self) -> usize {
        self.0
    }
}

/// Where a pre-splice host chunk lies relative to the replaced range.
#[derive(Debug, Clone, Copy)]
pub(super) enum Place {
    /// Before or after the range: the splice keeps it, renumbered.
    Kept(KeptChunk),
    /// Inside the range: the splice removes it.
    Replaced(ReplacedChunk),
}

/// A host chunk numbered as after the splice. Made only by
/// [`Geometry::translate`] and [`Geometry::place`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct PostChunk(NonZeroUsize);

impl PostChunk {
    /// The position written into the result, refused when the renumbered
    /// host would pass the `%gra` range (a block far larger than any
    /// utterance): the one narrowing edge of the splice.
    pub(super) fn position(self) -> Result<SemanticWordIndex1, CoordinatedMutationError> {
        NonZeroU32::try_from(self.0)
            .map(SemanticWordIndex1::from_nonzero)
            .map_err(|_| CoordinatedMutationError::RenumberedBeyondGraRange {
                chunk: self.0.get(),
            })
    }
}

/// What a relation of the result depends on, in the post-splice numbering.
#[derive(Debug, Clone, Copy)]
pub(super) enum PostHead {
    /// The utterance's root, written `0`.
    Root,
    /// A host chunk after the splice.
    Chunk(PostChunk),
}

impl PostHead {
    /// The head as the result's relation holds it.
    pub(super) fn written(self) -> Result<GraHeadRef, CoordinatedMutationError> {
        match self {
            Self::Root => Ok(GraHeadRef::Root),
            Self::Chunk(chunk) => chunk.position().map(GraHeadRef::Word),
        }
    }
}

/// Where the replaced range sits in the host and how many chunks replace
/// it: everything a renumbering needs.
#[derive(Debug, Clone, Copy)]
pub(super) struct Geometry {
    /// Host chunks before the range.
    before: usize,
    /// Chunks in the range; every item has at least one.
    old: NonZeroUsize,
    /// Chunks of the block that replaces them; a block has a root chunk.
    new: NonZeroUsize,
    /// The range's first and last host chunks, as a refusal names them.
    first: PreChunk,
    last: PreChunk,
}

impl Geometry {
    /// The range of `old` chunks after the admitted host's first `before`,
    /// replaced by `new` chunks. Refused when the range runs past the host,
    /// which is the only place that is checked.
    fn new(
        host: &AdmittedHost<'_>,
        before: usize,
        old: NonZeroUsize,
        new: NonZeroUsize,
    ) -> Result<Self, CoordinatedMutationError> {
        let too_short = || CoordinatedMutationError::GraTierTooShort {
            gra_len: host.chunk_count(),
            needed: before + old.get(),
            chunk_offset: before,
            old_chunks: old.get(),
        };
        let first = host.chunk_at(before).ok_or_else(too_short)?;
        let last = host
            .chunk_at(before + old.get() - 1)
            .ok_or_else(too_short)?;
        Ok(Self {
            before,
            old,
            new,
            first,
            last,
        })
    }

    /// Where `chunk` lies: kept (before or after the range), or replaced.
    pub(super) const fn locate(self, chunk: PreChunk) -> Place {
        // How far past the range's first chunk it is; `None` before it.
        match chunk.0.as_usize().checked_sub(self.before + 1) {
            Some(offset) if offset < self.old.get() => Place::Replaced(ReplacedChunk(offset)),
            _ => Place::Kept(KeptChunk(chunk)),
        }
    }

    /// THE translation: a kept host chunk's post-splice number. A chunk
    /// before the range keeps its number; one after it moves by the change
    /// in the range's size.
    pub(super) const fn translate(self, kept: KeptChunk) -> PostChunk {
        let chunk = kept.0.0.as_usize();
        if chunk <= self.before {
            PostChunk(NonZeroUsize::MIN.saturating_add(chunk - 1))
        } else {
            PostChunk(self.new.saturating_add(chunk - self.old.get()))
        }
    }

    /// A block chunk's post-splice host number.
    pub(super) const fn place(self, chunk: BlockChunk) -> PostChunk {
        PostChunk(chunk.as_nonzero().saturating_add(self.before))
    }

    /// The range's first chunk, as a refusal names it.
    pub(super) const fn first_replaced(self) -> PreChunk {
        self.first
    }

    /// The range's last chunk, as a refusal names it.
    pub(super) const fn last_replaced(self) -> PreChunk {
        self.last
    }
}

/// The admitted MOR replacement and its checked GRA window.
pub(super) struct HostWindow<'a> {
    host: AdmittedHost<'a>,
    items: ReplacementItems<'a>,
    geometry: Geometry,
    before: &'a [GrammaticalRelation],
    after: &'a [GrammaticalRelation],
}

impl<'a> HostWindow<'a> {
    pub(super) fn admit(
        host: AdmittedHost<'a>,
        items: ReplacementItems<'a>,
        new: NonZeroUsize,
    ) -> Result<Self, CoordinatedMutationError> {
        let geometry = Geometry::new(&host, items.chunk_offset(), items.chunk_count(), new)?;
        Ok(Self {
            before: &host.relations[..geometry.before],
            after: &host.relations[geometry.before + geometry.old.get()..],
            host,
            items,
            geometry,
        })
    }

    pub(super) const fn host(&self) -> &AdmittedHost<'a> {
        &self.host
    }

    pub(super) const fn geometry(&self) -> Geometry {
        self.geometry
    }

    pub(super) const fn items(&self) -> &ReplacementItems<'a> {
        &self.items
    }

    pub(super) const fn replaced_count(&self) -> NonZeroUsize {
        self.geometry.old
    }

    pub(super) fn retained(
        &self,
    ) -> [impl Iterator<Item = (KeptChunk, &'a GrammaticalRelation)>; 2] {
        [self.before, self.after].map(|part| {
            part.iter()
                .map(|relation| (KeptChunk(PreChunk(relation.index())), relation))
        })
    }
}

/// An item of the replaced range, 0-based within it: its counterpart is the
/// block item at the same position.
#[derive(Debug, Clone, Copy)]
pub(super) struct ReplacedItem(usize);

impl ReplacedItem {
    /// `items` with the replaced item each stands for, in order.
    pub(super) fn numbered<T>(items: impl Iterator<Item = T>) -> impl Iterator<Item = (Self, T)> {
        items
            .enumerate()
            .map(|(position, item)| (Self(position), item))
    }

    /// Its counterpart among the block's items, if the block has one there.
    pub(super) fn counterpart(self, block_items: &[Mor]) -> Option<&Mor> {
        block_items.get(self.0)
    }

    /// Its position, as a refusal names it.
    pub(super) const fn get(self) -> usize {
        self.0
    }
}

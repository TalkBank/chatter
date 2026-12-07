//! One borrowed utterance admits MOR/GRA relationships and consumes endpoint resolution.

use super::GraAlignment;
use super::rows::{DependencyRows, GraPrefix, NativeGraRows};
use crate::alignment::{GraHeadRef, GraIndex, SemanticWordIndex1};
use crate::model::{
    GraTier, GrammaticalRelation, GrammaticalRelationType, MorChunk, MorChunkPosition, MorTier,
    Utterance,
};

/// A missing prerequisite never constructs a tier pairing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum GraPairingUnavailable {
    /// No morphology tier exists.
    #[error("missing %mor tier")]
    Mor,
    /// No grammar tier exists.
    #[error("missing %gra tier")]
    Gra,
    /// This utterance has no attached alignment presentation.
    #[error("alignment metadata missing")]
    Alignments,
    /// Its alignment computation has no MOR/GRA relationship.
    #[error("MOR/GRA alignment missing")]
    Relationship,
}

/// Actual tiers and attached computation borrowed from one unchanged utterance.
pub struct GraPairing<'a> {
    mor: &'a MorTier,
    gra: &'a GraTier,
    alignment: &'a GraAlignment,
    rows: NativeGraRows<'a>,
}

impl Utterance {
    /// Borrow one owner for all MOR/GRA prerequisites and the attached native
    /// rows. Dependency-tree validity is a separate admission.
    ///
    /// # Errors
    /// The required tier or its attached computation is unavailable.
    pub fn gra_pairing(&self) -> Result<GraPairing<'_>, GraPairingUnavailable> {
        let mor = self.mor_tier().ok_or(GraPairingUnavailable::Mor)?;
        let gra = self.gra_tier().ok_or(GraPairingUnavailable::Gra)?;
        let alignment = self
            .alignments()
            .ok_or(GraPairingUnavailable::Alignments)?
            .gra
            .as_ref()
            .ok_or(GraPairingUnavailable::Relationship)?;
        let rows = alignment
            .native_rows()
            .ok_or(GraPairingUnavailable::Relationship)?;
        Ok(GraPairing {
            mor,
            gra,
            alignment,
            rows,
        })
    }
}

/// A chunk membership issued only by this dependency projection.
#[derive(Clone, Copy, Debug)]
pub struct GraNodeId(usize);
impl std::fmt::Display for GraNodeId {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        (self.0 + 1).fmt(out)
    }
}

/// Authored ROOT and an admitted chunk are distinct dependency targets.
#[derive(Clone, Copy, Debug)]
pub enum GraDependencyTarget {
    /// Authored root head zero.
    Root,
    /// A source-owned morphology node.
    Chunk(GraNodeId),
}
impl std::fmt::Display for GraDependencyTarget {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Root => 0.fmt(out),
            Self::Chunk(node) => node.fmt(out),
        }
    }
}

/// Resolved endpoints and the actual authored relation label.
pub struct GraDependency<'a> {
    source: GraNodeId,
    target: GraDependencyTarget,
    relation: &'a GrammaticalRelationType,
}
impl GraDependency<'_> {
    /// Source with membership in the producing node inventory.
    #[must_use]
    pub const fn source(&self) -> GraNodeId {
        self.source
    }
    /// ROOT or a member of the same node inventory.
    #[must_use]
    pub const fn target(&self) -> GraDependencyTarget {
        self.target
    }
    /// Original relation label.
    #[must_use]
    pub const fn relation(&self) -> &GrammaticalRelationType {
        self.relation
    }
}

/// Complete endpoint admission retaining the chunks used for that admission.
pub struct GraDependencies<'a> {
    chunks: Vec<MorChunk<'a>>,
    edges: Vec<GraDependency<'a>>,
}
impl<'a> GraDependencies<'a> {
    /// Original morphology chunks with their admitted identities.
    pub fn nodes(&self) -> impl Iterator<Item = (GraNodeId, MorChunk<'a>)> {
        self.chunks
            .iter()
            .enumerate()
            .map(|(index, chunk)| (GraNodeId(index), *chunk))
    }
    /// Edges whose endpoints have already passed admission.
    #[must_use]
    pub fn edges(&self) -> &[GraDependency<'a>] {
        &self.edges
    }
}

/// A blocked relationship or refused authored head prevents dependency rendering.
#[derive(Debug, thiserror::Error)]
pub enum GraDependencyError {
    /// A blocked alignment has no row for a retained relation.
    #[error("No alignment pair found for %gra relation at index {rel_index}")]
    MissingAlignmentPair {
        /// The relation position.
        rel_index: usize,
    },
    /// An authored head addresses no actual morphology chunk.
    #[error("Invalid %gra head index {head}: no chunk at position {chunk_index}")]
    InvalidHeadIndex {
        /// The authored one-based head.
        head: usize,
        /// Its corresponding chunk position.
        chunk_index: usize,
    },
}

impl<'a> GraPairing<'a> {
    /// The actual grammar tier retained by this owner.
    #[must_use]
    pub const fn gra(&self) -> &'a GraTier {
        self.gra
    }

    /// The result presentation attached to these exact tiers.
    #[must_use]
    pub const fn alignment(&self) -> &'a GraAlignment {
        self.alignment
    }

    /// Select an actual source and its canonical item host without a chunk buffer.
    #[must_use]
    pub fn source_of(&self, index: GraIndex) -> Option<MorChunkPosition<'a>> {
        let source = self.rows.source_index(index)?;
        self.mor.chunk_positions().nth(source.as_usize())
    }

    /// Read the relation bound to the first chunk of an actual morphology host.
    #[must_use]
    pub fn relation_for_host(
        &self,
        host: crate::alignment::MorItemIndex,
    ) -> Option<&'a crate::model::GrammaticalRelation> {
        let source = self
            .mor
            .semantic_index_of_item_start(host)?
            .to_chunk_index();
        let index = self.rows.relation_index(source)?;
        self.gra.relations().get(index.as_usize())
    }

    /// Resolve one relation's native source, authored head and paired dependents
    /// in one ordered row traversal. A blocked or one-sided row has no neighborhood.
    /// A refused head leaves the source and any paired dependents visible.
    #[must_use]
    pub fn neighborhood(&self, index: GraIndex) -> Option<GraNeighborhood<'a>> {
        let source_index = self.rows.source_index(index)?;
        let relation = self.gra.relations().get(index.as_usize())?;
        let mut head = match relation.head() {
            GraHeadRef::Root => GraNeighborhoodHead::Root,
            GraHeadRef::Word(index) => GraNeighborhoodHead::Unresolved(index),
        };
        let mut source = None;
        let mut dependents = Vec::new();
        for row in self.table_rows() {
            let Some(chunk) = row.source_position() else {
                break;
            };
            if chunk.index() == source_index {
                source = Some(chunk);
            }
            if let GraNeighborhoodHead::Unresolved(index) = head
                && chunk.index() == index.to_chunk_index()
            {
                head = GraNeighborhoodHead::Chunk(chunk);
            }
            if let Some(dependent) = row.relation()
                && let GraHeadRef::Word(head) = dependent.head()
                && head.to_chunk_index() == source_index
            {
                dependents.push(GraDependent {
                    chunk,
                    relation: dependent.relation(),
                });
            }
        }
        Some(GraNeighborhood {
            relation,
            source: source?,
            head,
            dependents,
        })
    }

    /// Resolve every dependency endpoint once and retain the chunk inventory.
    ///
    /// # Errors
    /// A retained relation has blocked alignment or a matched head names a
    /// chunk outside the inventory.
    pub fn into_dependencies(self) -> Result<GraDependencies<'a>, GraDependencyError> {
        match self.rows.dependency_rows()? {
            DependencyRows::Computed(prefix) => Ok(self.computed_dependencies(&prefix)),
            DependencyRows::Blocked => {
                Err(GraDependencyError::MissingAlignmentPair { rel_index: 0 })
            }
        }
    }

    fn computed_dependencies(&self, prefix: &GraPrefix) -> GraDependencies<'a> {
        let mut chunks = Vec::with_capacity(prefix.mor_chunks());
        chunks.extend(self.mor.chunks());
        let edges = self
            .gra
            .relations()
            .iter()
            .take(prefix.len())
            .enumerate()
            .map(|(index, relation)| {
                let target = match relation.head() {
                    GraHeadRef::Root => GraDependencyTarget::Root,
                    GraHeadRef::Word(head) => {
                        GraDependencyTarget::Chunk(GraNodeId(head.to_chunk_index().as_usize()))
                    }
                };
                GraDependency {
                    source: GraNodeId(index),
                    target,
                    relation: relation.relation(),
                }
            })
            .collect();
        GraDependencies { chunks, edges }
    }
}

/// A selected native GRA row and the relationships incident to its MOR chunk.
pub struct GraNeighborhood<'a> {
    relation: &'a GrammaticalRelation,
    source: MorChunkPosition<'a>,
    head: GraNeighborhoodHead<'a>,
    dependents: Vec<GraDependent<'a>>,
}

impl<'a> GraNeighborhood<'a> {
    /// The authored relation selected by row position.
    #[must_use]
    pub const fn relation(&self) -> &'a GrammaticalRelation {
        self.relation
    }

    /// The actual paired chunk, with its optional MOR item host.
    #[must_use]
    pub const fn source(&self) -> MorChunkPosition<'a> {
        self.source
    }

    /// The selected relation's head, retaining unresolved authored references.
    #[must_use]
    pub const fn head(&self) -> GraNeighborhoodHead<'a> {
        self.head
    }

    /// Native paired dependents, in row order.
    #[must_use]
    pub fn dependents(&self) -> &[GraDependent<'a>] {
        &self.dependents
    }
}

/// The authored head interpreted in this neighborhood's chunk inventory.
#[derive(Clone, Copy)]
pub enum GraNeighborhoodHead<'a> {
    /// The relation names ROOT.
    Root,
    /// The head names an actual morphology chunk.
    Chunk(MorChunkPosition<'a>),
    /// The authored index names no chunk in the tier.
    Unresolved(SemanticWordIndex1),
}

/// A paired dependent's chunk and the label of its link to the selected source.
pub struct GraDependent<'a> {
    chunk: MorChunkPosition<'a>,
    relation: &'a GrammaticalRelationType,
}

impl<'a> GraDependent<'a> {
    /// The child's chunk belongs to the same native pairing.
    #[must_use]
    pub const fn chunk(&self) -> MorChunkPosition<'a> {
        self.chunk
    }
    /// The actual authored relation label.
    #[must_use]
    pub const fn relation(&self) -> &'a GrammaticalRelationType {
        self.relation
    }
}

/// A native presentation of the chunk and relation rows.
pub struct GraTable<'a> {
    pairing: GraPairing<'a>,
}
/// Actual borrowed display payloads for one alignment row.
pub struct GraTableRow<'a> {
    source: Option<MorChunkPosition<'a>>,
    relation: Option<(GraIndex, &'a crate::model::GrammaticalRelation)>,
}
impl<'a> GraTableRow<'a> {
    /// The selected morphology chunk, or an unavailable source side.
    #[must_use]
    pub const fn source(&self) -> Option<MorChunk<'a>> {
        match self.source {
            Some(position) => Some(position.chunk()),
            None => None,
        }
    }
    /// The chunk's typed index, item host and borrowed payload.
    #[must_use]
    pub const fn source_position(&self) -> Option<MorChunkPosition<'a>> {
        self.source
    }
    /// The selected authored relation, or an unavailable target side.
    #[must_use]
    pub const fn relation(&self) -> Option<&'a crate::model::GrammaticalRelation> {
        match self.relation {
            Some((_, relation)) => Some(relation),
            None => None,
        }
    }
    /// The zero-based position in the GRA tier. The relation itself carries
    /// its authored dependency indices.
    #[must_use]
    pub const fn relation_index(&self) -> Option<GraIndex> {
        match self.relation {
            Some((index, _)) => Some(index),
            None => None,
        }
    }
}
impl<'a> GraPairing<'a> {
    /// Present the attached native rows without materializing a chunk inventory.
    #[must_use]
    pub fn into_table(self) -> GraTable<'a> {
        GraTable { pairing: self }
    }
}
impl<'a> GraTable<'a> {
    /// Borrow the payloads selected by the attached relationship's actual rows.
    pub fn rows(&self) -> impl ExactSizeIterator<Item = GraTableRow<'a>> + '_ {
        self.pairing.table_rows()
    }
    /// Findings retained by the same result as the presented rows.
    #[must_use]
    pub fn errors(&self) -> &[crate::ParseError] {
        self.pairing.alignment.errors()
    }
}

impl<'a> GraPairing<'a> {
    fn table_rows(&self) -> impl ExactSizeIterator<Item = GraTableRow<'a>> + '_ {
        // Native rows advance each populated side in its own tier order.
        // A blocked alignment has no rows and consumes neither iterator.
        let mut chunks = self.mor.chunk_positions();
        let mut relations = self.gra.relations().iter();
        self.alignment.pairs().map(move |pair| GraTableRow {
            source: pair.mor_chunk_index.and_then(|_| chunks.next()),
            relation: pair
                .gra_index
                .and_then(|index| relations.next().map(|relation| (index, relation))),
        })
    }
}

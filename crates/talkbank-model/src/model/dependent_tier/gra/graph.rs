//! Cycle evidence over every authored dependency edge, without choosing a parent.

use std::collections::HashMap;

use super::GrammaticalRelation;
use crate::alignment::indices::{GraHeadRef, GraIndex, SemanticWordIndex1};

/// A dense node identity minted only when its adjacency slot is allocated.
#[derive(Clone, Copy)]
struct NodeId(usize);

/// Construction owns both index admission and allocation of matching slots.
#[derive(Default)]
struct GraphBuilder {
    words: HashMap<SemanticWordIndex1, NodeId>,
    parents: Vec<Vec<NodeId>>,
}

impl GraphBuilder {
    fn node(&mut self, word: SemanticWordIndex1) -> NodeId {
        *self.words.entry(word).or_insert_with(|| {
            let node = NodeId(self.parents.len());
            self.parents.push(Vec::new());
            node
        })
    }

    fn connect(&mut self, word: SemanticWordIndex1, head: SemanticWordIndex1) {
        let from = self.node(word);
        let to = self.node(head);
        self.parents[from.0].push(to);
    }

    fn finish(self) -> ObservedGraGraph {
        ObservedGraGraph {
            parents: self.parents,
        }
    }
}

/// Resolved observed edges, not proof of a valid single-parent dependency tree.
/// Repeated indices retain all their edges. Missing heads have an allocated
/// node with no outgoing edges; index/alignment validation remains separate.
pub(super) struct ObservedGraGraph {
    parents: Vec<Vec<NodeId>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CycleEvidence {
    Absent,
    Present,
}

/// The observed root population. Only a count of at least two issues `Multiple`.
pub(super) enum RootEvidence {
    Missing,
    Single,
    Multiple(MultipleRoots),
}

pub(super) struct MultipleRoots(usize);

impl MultipleRoots {
    pub(super) const fn count(&self) -> usize {
        self.0
    }
}

/// The first authored index that differs from its relation's ordinal.
pub(super) struct IndexBreak {
    pub(super) expected: GraIndex,
    pub(super) observed: SemanticWordIndex1,
}

/// Structural facts collected together from one authored relation stream.
pub(super) struct GraObservation {
    pub(super) roots: RootEvidence,
    pub(super) cycle: CycleEvidence,
    pub(super) index_break: Option<IndexBreak>,
}

impl GraObservation {
    pub(super) fn inspect(relations: &[GrammaticalRelation]) -> Self {
        let mut builder = GraphBuilder::default();
        let mut roots = 0;
        let mut index_break = None;
        for (ordinal, relation) in relations.iter().enumerate() {
            let word = relation.index();
            if index_break.is_none() && word.to_chunk_index().as_usize() != ordinal {
                index_break = Some(IndexBreak {
                    expected: GraIndex::new(ordinal),
                    observed: word,
                });
            }
            // Only a ROOT label at head zero or with a self-head is a root.
            // A different label at zero has no edge. A non-ROOT self-head
            // supplies a real cycle edge, even beside another root.
            match relation.head() {
                GraHeadRef::Root if relation.relation().as_str().eq_ignore_ascii_case("ROOT") => {
                    roots += 1;
                }
                GraHeadRef::Root => {}
                GraHeadRef::Word(head)
                    if head == word
                        && relation.relation().as_str().eq_ignore_ascii_case("ROOT") =>
                {
                    roots += 1;
                }
                GraHeadRef::Word(head) => builder.connect(word, head),
            }
        }
        let roots = match roots {
            0 => RootEvidence::Missing,
            1 => RootEvidence::Single,
            many => RootEvidence::Multiple(MultipleRoots(many)),
        };
        Self {
            roots,
            cycle: builder.finish().classify(),
            index_break,
        }
    }
}

impl ObservedGraGraph {
    /// Iterative directed-graph DFS. Each node is entered once and each edge
    /// scheduled once: O(V + E) work after expected-linear hash-map admission.
    /// The private node identities already prove every lookup is in bounds.
    pub(super) fn classify(self) -> CycleEvidence {
        #[derive(Clone, Copy)]
        enum Visit {
            Unseen,
            Visiting,
            Finished,
        }
        enum Frame {
            Enter(NodeId),
            Leave(NodeId),
        }

        let mut visits = vec![Visit::Unseen; self.parents.len()];
        let mut stack = Vec::new();
        for index in 0..self.parents.len() {
            if matches!(visits[index], Visit::Finished) {
                continue;
            }
            stack.push(Frame::Enter(NodeId(index)));
            while let Some(frame) = stack.pop() {
                match frame {
                    Frame::Leave(node) => visits[node.0] = Visit::Finished,
                    Frame::Enter(node) => match visits[node.0] {
                        Visit::Finished => {}
                        Visit::Visiting => return CycleEvidence::Present,
                        Visit::Unseen => {
                            visits[node.0] = Visit::Visiting;
                            stack.push(Frame::Leave(node));
                            stack.extend(
                                self.parents[node.0].iter().rev().copied().map(Frame::Enter),
                            );
                        }
                    },
                }
            }
        }
        CycleEvidence::Absent
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::dependent_tier::gra::test_relation;

    /// Constructor-level scale control: no recursive call stack and no vector
    /// sized by an authored index. CHAT parsing is exercised by the spec suite.
    /// Guards: Long sparse graphs preserve acyclic and cyclic classifications without recursive
    ///   traversal.
    /// Kind: measurement
    /// Not a type: `ObservedGraGraph` consumes raw adjacency into a closed cycle-evidence result
    ///   using iterative traversal. A 25000-edge chain with u32-MAX labels exercises real
    ///   allocation shape and a late back edge.
    /// State: none
    /// Concurrency: none
    #[test]
    fn long_chains_and_sparse_indices_preserve_cycle_evidence()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut chain = (1..=25_000)
            .map(|index| test_relation(index, index + 1, "DEP"))
            .collect::<Result<Vec<_>, _>>()?;
        chain.push(test_relation(25_001, u32::MAX, "DEP")?);
        chain.push(test_relation(u32::MAX, 0, "ROOT")?);
        assert_eq!(GraObservation::inspect(&chain).cycle, CycleEvidence::Absent);
        chain.push(test_relation(u32::MAX, 1, "DEP")?);
        assert_eq!(
            GraObservation::inspect(&chain).cycle,
            CycleEvidence::Present
        );
        Ok(())
    }
}

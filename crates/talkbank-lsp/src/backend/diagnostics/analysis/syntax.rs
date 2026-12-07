//! A native CST and model borrowed from their single completed source owner.
//!
//! A revision's text and tree are one value, the parser's
//! [`ParsedRevision`], and the next revision is parsed by consuming it. An
//! analysis is shared and immutable, so its revision sits in a
//! [`RevisionSlot`]: readers share it, and the analysis of the revision that
//! supersedes this one takes it out, when no reader holds it, to reparse
//! incrementally.
//!
//! ```mermaid
//! flowchart LR
//!     slot["RevisionSlot of revision N"] -->|read| reader["SyntaxAnalysis: a shared hold"]
//!     slot -->|"take, when unshared"| parse["parse of revision N+1"]
//!     parse -->|tree produced| next["RevisionSlot of revision N+1"]
//!     parse -->|refused| slot
//!     slot -->|"take, while a reader holds it"| cold["cold parse of revision N+1"]
//! ```

use super::DocumentAnalysis;
use std::sync::{Arc, Mutex, PoisonError};
use talkbank_model::model::{ChatFileRef, Utterance};
use talkbank_parser::{ParsedRevision, RevisionLowering};
use tree_sitter::Node;

/// One revision's text-and-tree owner: shared with readers, and handed on,
/// whole, to the parse of the revision that supersedes it.
///
/// The lock guards only the hand-over (a clone, a take or a put); no reader
/// holds it while reading the tree.
pub(super) struct RevisionSlot(Mutex<SlotState>);

/// Where a revision's text and tree are.
enum SlotState {
    /// Here, shared with any reader that asked.
    Held(Arc<ParsedRevision>),
    /// The parser produced no tree for this revision's text.
    Unproduced,
    /// A later revision's parse took them as its baseline.
    Taken,
}

impl RevisionSlot {
    /// The slot of a revision, or of a text no tree was produced for.
    pub(super) fn new(revision: Option<Arc<ParsedRevision>>) -> Self {
        Self(Mutex::new(match revision {
            Some(revision) => SlotState::Held(revision),
            None => SlotState::Unproduced,
        }))
    }

    /// The slot's state. A panic elsewhere cannot leave it half-written:
    /// every critical section is one move.
    fn state(&self) -> std::sync::MutexGuard<'_, SlotState> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A shared hold of the revision, while it is still here.
    fn read(&self) -> Option<Arc<ParsedRevision>> {
        match &*self.state() {
            SlotState::Held(revision) => Some(Arc::clone(revision)),
            SlotState::Unproduced | SlotState::Taken => None,
        }
    }

    /// Whether this analysis still describes its revision in full: nothing
    /// was taken from it. An analysis whose tree moved on is not adopted
    /// again for a later revision of the same text.
    pub(super) fn is_whole(&self) -> bool {
        match &*self.state() {
            SlotState::Held(_) | SlotState::Unproduced => true,
            SlotState::Taken => false,
        }
    }

    /// Take the revision out, for the parse of the revision after it. `None`
    /// when there is none to take, or while any reader still holds it, in
    /// which case it stays for them and the next revision parses afresh.
    pub(super) fn take(&self) -> Option<ParsedRevision> {
        let mut state = self.state();
        match std::mem::replace(&mut *state, SlotState::Taken) {
            SlotState::Held(shared) => match Arc::try_unwrap(shared) {
                Ok(revision) => Some(revision),
                Err(shared) => {
                    *state = SlotState::Held(shared);
                    None
                }
            },
            untouched @ (SlotState::Unproduced | SlotState::Taken) => {
                *state = untouched;
                None
            }
        }
    }

    /// Put back a revision whose replacement the parser refused: it is as
    /// it was when taken.
    pub(super) fn restore(&self, revision: ParsedRevision) {
        *self.state() = SlotState::Held(Arc::new(revision));
    }
}

/// The analysis of a revision that a later one has superseded: the only
/// analysis whose tree the next parse may take as its baseline. Taking the
/// current revision's tree would leave the open document with no syntax.
#[derive(Clone, Copy)]
pub(crate) struct Superseded<'analysis>(&'analysis DocumentAnalysis);

impl<'analysis> Superseded<'analysis> {
    /// `analysis` is of a revision that is no longer the current one.
    pub(crate) const fn new(analysis: &'analysis DocumentAnalysis) -> Self {
        Self(analysis)
    }

    /// The superseded revision's tree, for the next parse to consume.
    pub(super) fn take(self) -> Option<ParsedRevision> {
        self.0.revision.take()
    }

    /// Hand back a revision the parser refused to replace.
    pub(super) fn restore(self, revision: ParsedRevision) {
        self.0.revision.restore(revision);
    }
}

/// A shared hold of one revision whose model was lowered from its tree.
/// Made only from an analysis's own slot, so the tree is the analysis's.
#[derive(Clone)]
pub(crate) struct LoweredRevision(Arc<ParsedRevision>);

impl LoweredRevision {
    /// The root of the revision's tree.
    pub(crate) fn root_node(&self) -> Node<'_> {
        self.0.root_node()
    }
}

/// Healthy-region syntax access also retains actual refused parse outcomes.
/// Private construction prevents a caller from pairing unrelated source and trees.
pub(crate) struct SyntaxAnalysis<'analysis> {
    analysis: &'analysis DocumentAnalysis,
    revision: LoweredRevision,
}

impl DocumentAnalysis {
    /// A hold of this revision's tree, when its model was lowered from it
    /// and no later revision has taken it.
    pub(crate) fn lowered_revision(&self) -> Option<LoweredRevision> {
        let revision = self.revision.read()?;
        match revision.lowering() {
            RevisionLowering::Ran => Some(LoweredRevision(revision)),
            RevisionLowering::Withheld => None,
        }
    }

    /// Admit the native tree already retained by this analysis, without reparsing.
    pub(crate) fn syntax(&self) -> Option<SyntaxAnalysis<'_>> {
        Some(SyntaxAnalysis {
            analysis: self,
            revision: self.lowered_revision()?,
        })
    }
}

impl<'analysis> SyntaxAnalysis<'analysis> {
    /// The revision's consuming syntax admission has already associated this
    /// native tree with its retained analysis. No parse or source check is repeated.
    pub(crate) fn from_revision(
        revision: &'analysis crate::backend::documents::AnalyzedRevision<
            crate::backend::documents::SyntaxView,
        >,
    ) -> Self {
        Self {
            analysis: revision.analysis(),
            revision: revision.lowered().clone(),
        }
    }

    pub(crate) fn source(&self) -> &str {
        self.analysis.source()
    }

    pub(crate) fn line_index(&self) -> crate::backend::utils::LineIndex<'_> {
        self.analysis.line_index()
    }

    pub(crate) fn file(&self) -> ChatFileRef<'_> {
        self.analysis.document()
    }

    /// Candidate utterances for an alignment cursor in this exact revision.
    /// The caller still applies its tier-level hit and boundary policy.
    pub(crate) fn cursor_candidates(&self, offset: usize) -> impl Iterator<Item = &Utterance> {
        self.analysis.cursor_candidates(offset)
    }

    /// The root of the tree this analysis's model was lowered from.
    pub(crate) fn root_node(&self) -> Node<'_> {
        self.revision.root_node()
    }
}

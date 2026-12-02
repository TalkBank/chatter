//! What validation reports about a relation, as typed findings.
//!
//! Validation (E347, W347, E348) and the pairing query
//! ([`IndexProposals::pair`](super::IndexProposals::pair)) both read these,
//! so a converter asking what a proposed index would produce and the
//! validator judging the written result cannot disagree about which openings
//! and ends are findings, or which code each gets.

use super::{FileOverlaps, StrayEnd, Unresolved};
use crate::ErrorCode;
use crate::model::OverlapIndex;

/// One overlap finding of a relation.
#[derive(Clone, Copy, Debug)]
pub enum OverlapFinding<'a> {
    /// E347 (error): an indexed opening the relation leaves unresolved. The
    /// index asserts a pairing the text then fails to show. The index is
    /// the one the opening carries.
    UnresolvedIndexed(Unresolved<'a>, OverlapIndex),
    /// W347 (warning): an unindexed opening the relation leaves unresolved.
    /// Without an index the pairing is inferred within
    /// [`OVERLAP_REACH`](super::OVERLAP_REACH), and validity must not depend
    /// on that bound.
    UnresolvedUnindexed(Unresolved<'a>),
    /// E348 (error): an end that closes no region of its speaker.
    StrayEnd(&'a StrayEnd),
}

impl OverlapFinding<'_> {
    /// The code validation reports for this finding.
    #[must_use]
    pub const fn code(&self) -> ErrorCode {
        match self {
            Self::UnresolvedIndexed(..) => ErrorCode::UnbalancedOverlap,
            Self::UnresolvedUnindexed(_) => ErrorCode::UnresolvedOverlapStart,
            Self::StrayEnd(_) => ErrorCode::StrayOverlapEnd,
        }
    }
}

impl FileOverlaps {
    /// Every finding, in the order validation reports them: unresolved
    /// openings in document order, then stray ends in document order. An
    /// onset-only region and a pairing proposed only by preference are not
    /// findings.
    pub fn findings(&self) -> impl Iterator<Item = OverlapFinding<'_>> {
        let unresolved = self
            .unresolved()
            .map(|unresolved| match unresolved.facts().index() {
                Some(index) => OverlapFinding::UnresolvedIndexed(unresolved, index),
                None => OverlapFinding::UnresolvedUnindexed(unresolved),
            });
        unresolved.chain(self.stray_ends.iter().map(OverlapFinding::StrayEnd))
    }
}

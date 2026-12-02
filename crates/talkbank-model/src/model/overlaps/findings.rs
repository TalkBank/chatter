//! What validation reports about a relation, as typed findings.
//!
//! Validation (E347, W347, E348) and the pairing query
//! ([`IndexProposals::pair`](super::IndexProposals::pair)) both read these,
//! so a converter asking what a proposed index would produce and the
//! validator judging the written result cannot disagree about which openings
//! and ends are findings, or which code each gets.

use super::{DocumentOrder, FileOverlaps, StrayEnd, Unresolved};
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

impl<'a> OverlapFinding<'a> {
    /// The code validation reports for this finding.
    #[must_use]
    pub const fn code(&self) -> ErrorCode {
        match self {
            Self::UnresolvedIndexed(..) => ErrorCode::UnbalancedOverlap,
            Self::UnresolvedUnindexed(_) => ErrorCode::UnresolvedOverlapStart,
            Self::StrayEnd(_) => ErrorCode::StrayOverlapEnd,
        }
    }

    /// This finding as an error (E347, E348), or `None` for the W347
    /// warning. The one place a finding is classified as an error.
    #[must_use]
    pub const fn error(self) -> Option<OverlapErrorFinding<'a>> {
        match self {
            Self::UnresolvedIndexed(unresolved, index) => {
                Some(OverlapErrorFinding::UnresolvedIndexed(unresolved, index))
            }
            Self::StrayEnd(stray) => Some(OverlapErrorFinding::StrayEnd(stray)),
            Self::UnresolvedUnindexed(_) => None,
        }
    }
}

/// One error finding of a relation: an [`OverlapFinding`] that is not the
/// W347 warning, so the warning has no arm to match. Made by
/// [`OverlapFinding::error`].
#[derive(Clone, Copy, Debug)]
pub enum OverlapErrorFinding<'a> {
    /// E347: an indexed opening the relation leaves unresolved, with the
    /// index it carries.
    UnresolvedIndexed(Unresolved<'a>, OverlapIndex),
    /// E348: an end that closes no region of its speaker.
    StrayEnd(&'a StrayEnd),
}

impl OverlapErrorFinding<'_> {
    /// The code validation reports for this finding.
    #[must_use]
    pub const fn code(&self) -> ErrorCode {
        match self {
            Self::UnresolvedIndexed(..) => ErrorCode::UnbalancedOverlap,
            Self::StrayEnd(_) => ErrorCode::StrayOverlapEnd,
        }
    }

    /// The point validation reports the finding on: the unresolved opening
    /// of an E347, the stray end of an E348.
    pub(super) const fn point(&self) -> DocumentOrder {
        match self {
            Self::UnresolvedIndexed(unresolved, _) => unresolved.facts().order(),
            Self::StrayEnd(stray) => stray.end().facts().order(),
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

    /// The error findings (E347, E348), in the order validation reports
    /// them.
    pub fn errors(&self) -> impl Iterator<Item = OverlapErrorFinding<'_>> {
        self.findings().filter_map(OverlapFinding::error)
    }
}

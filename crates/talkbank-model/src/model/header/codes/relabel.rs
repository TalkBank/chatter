//! One language code relabelled as another, and the one rule for relabelling
//! an ordered list of codes.
//!
//! `@Languages` and the language field of every `@ID` are ordered lists, and
//! order is meaning: the first code is the language an utterance without a
//! precode is in, the second is what a bare `@s` switches to, and a
//! participant's first language comes first. Relabelling a code the list
//! already names merges the two entries, and the merged code keeps the
//! EARLIER of the two positions, so every role before the merge point keeps
//! its language under its right name (`sun, swe, fin` relabelled `sun` to
//! `fin` is `fin, swe`). Both lists follow that rule through [`Merge`], so
//! they cannot disagree.

use super::LanguageCode;

/// One language code renamed to another, never to itself.
///
/// Made only by [`Relabel::new`], which refuses a code relabelled as itself:
/// an identity relabel would merge a code with its own entry, so every
/// operation that takes a `Relabel` needs no guard against it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Relabel {
    source: LanguageCode,
    target: LanguageCode,
}

/// A code relabelled as itself: nothing to do, refused where it is asked.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{0} would be relabelled as itself")]
pub struct SameCode(pub LanguageCode);

impl Relabel {
    /// Relabel `source` as `target`.
    ///
    /// # Errors
    /// [`SameCode`] when the two are the same code.
    pub fn new(source: LanguageCode, target: LanguageCode) -> Result<Self, SameCode> {
        match source == target {
            true => Err(SameCode(source)),
            false => Ok(Self { source, target }),
        }
    }

    /// The code renamed.
    #[must_use]
    pub const fn source(&self) -> &LanguageCode {
        &self.source
    }

    /// The name it gets.
    #[must_use]
    pub const fn target(&self) -> &LanguageCode {
        &self.target
    }

    /// `code` under the relabel: the target for the source, itself otherwise.
    #[must_use]
    pub fn code<'c>(&'c self, code: &'c LanguageCode) -> &'c LanguageCode {
        match *code == self.source {
            true => &self.target,
            false => code,
        }
    }

    fn classify(&self, code: &LanguageCode) -> CodeRole {
        if code == &self.source {
            CodeRole::Source
        } else if code == &self.target {
            CodeRole::Target
        } else {
            CodeRole::Unrelated
        }
    }

    /// Relabel a list whose first code is `first`: that code, relabelled,
    /// and the merge for the rest. The first position is never merged away,
    /// so a nonempty list stays nonempty.
    pub(crate) fn merge_after<'c>(
        &'c self,
        first: &'c LanguageCode,
    ) -> (&'c LanguageCode, Merge<'c>) {
        let (code, target) = match self.classify(first) {
            CodeRole::Source => (&self.target, TargetPlacement::Retained),
            CodeRole::Target => (first, TargetPlacement::Retained),
            CodeRole::Unrelated => (first, TargetPlacement::Pending),
        };
        (
            code,
            Merge {
                relabel: self,
                target,
            },
        )
    }

    /// Relabel a list from its start.
    pub(crate) const fn merge(&self) -> Merge<'_> {
        Merge {
            relabel: self,
            target: TargetPlacement::Pending,
        }
    }
}

enum CodeRole {
    Source,
    Target,
    Unrelated,
}

enum TargetPlacement {
    Pending,
    Retained,
}

/// The action on one code in a list that contains the source of the relabel.
pub(crate) enum MergeAction<'r> {
    Keep,
    Rename(&'r LanguageCode),
    Drop,
}

/// Whether an ordered list actually named the source and was rewritten.
pub(crate) enum RelabelOutcome {
    SourceAbsent,
    Applied,
}

/// Relabelling one ordered list, position by position: the one rule both
/// `@Languages` and `@ID` follow.
pub(crate) struct Merge<'r> {
    relabel: &'r Relabel,
    target: TargetPlacement,
}

impl<'r> Merge<'r> {
    /// The earlier of the source and target positions owns the target.
    pub(crate) fn action(&mut self, code: &LanguageCode) -> MergeAction<'r> {
        let earliest = match self.relabel.classify(code) {
            CodeRole::Unrelated => return MergeAction::Keep,
            CodeRole::Source => MergeAction::Rename(&self.relabel.target),
            CodeRole::Target => MergeAction::Keep,
        };
        match self.target {
            TargetPlacement::Pending => {
                self.target = TargetPlacement::Retained;
                earliest
            }
            TargetPlacement::Retained => MergeAction::Drop,
        }
    }

    /// The code at the next position, relabelled, or `None` when it is the
    /// target again: a later entry merged into the earlier one.
    pub(crate) fn next<'c>(&mut self, code: &'c LanguageCode) -> Option<&'c LanguageCode>
    where
        'r: 'c,
    {
        match self.action(code) {
            MergeAction::Keep => Some(code),
            MergeAction::Rename(target) => Some(target),
            MergeAction::Drop => None,
        }
    }
}

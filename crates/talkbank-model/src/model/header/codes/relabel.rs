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

    /// Relabel a list whose first code is `first`: that code, relabelled,
    /// and the merge for the rest. The first position is never merged away,
    /// so a nonempty list stays nonempty.
    pub(crate) fn merge_after<'c>(
        &'c self,
        first: &'c LanguageCode,
    ) -> (&'c LanguageCode, Merge<'c>) {
        let first = self.code(first);
        (
            first,
            Merge {
                relabel: self,
                named_target: *first == self.target,
            },
        )
    }

    /// Relabel a list from its start.
    pub(crate) const fn merge(&self) -> Merge<'_> {
        Merge {
            relabel: self,
            named_target: false,
        }
    }
}

/// Relabelling one ordered list, position by position: the one rule both
/// `@Languages` and `@ID` follow.
pub(crate) struct Merge<'r> {
    relabel: &'r Relabel,
    /// Whether an earlier position already names the target.
    named_target: bool,
}

impl<'r> Merge<'r> {
    /// The code at the next position, relabelled, or `None` when it is the
    /// target again: a later entry merged into the earlier one.
    pub(crate) fn next<'c>(&mut self, code: &'c LanguageCode) -> Option<&'c LanguageCode>
    where
        'r: 'c,
    {
        let relabel: &'c Relabel = self.relabel;
        let code = relabel.code(code);
        match (*code == relabel.target, self.named_target) {
            (true, true) => None,
            (true, false) => {
                self.named_target = true;
                Some(code)
            }
            (false, _) => Some(code),
        }
    }
}

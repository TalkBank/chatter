//! Program policy for counting source-authored word roles.

use super::{AuthoredWordRole, LexicalSpelling, VocalizationKind};

/// Whether an authored word role contributes to an analysis population.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WordInclusion {
    /// The program includes this material.
    Include,
    /// The program skips this material.
    Exclude,
}

/// Whether an analysis enters retraced material.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RetraceCounting {
    /// Visit words inside retraces.
    Include,
    /// Skip retraces as complete units.
    Exclude,
}

/// Which side of an authored replacement a program observes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplacementCounting {
    /// Observe the original source word.
    Original,
    /// Observe the correction words in their written order.
    Target,
}

/// A program's choices over authored word roles.
///
/// Apply this with the shared counted-word traversal. Dependent-tier
/// membership has its own admission and can disagree.
#[talkbank_derive::chat_model(infrastructure)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CountingPolicy {
    /// Whether the program examines retraced words.
    pub retraced: RetraceCounting,
    /// Which words to visit inside a replacement.
    pub replacement: ReplacementCounting,
    /// Structured lexical spellings.
    pub orthographic: WordInclusion,
    /// Opaque lexical spellings marked with `@u`.
    pub phonetic: WordInclusion,
    /// The authored `xxx`, `yyy` and `www` forms.
    pub untranscribed: WordInclusion,
    /// Both omission notations.
    pub omissions: WordInclusion,
    /// Filled pauses.
    pub fillers: WordInclusion,
    /// Phonological fragments.
    pub fragments: WordInclusion,
    /// Nonword sounds.
    pub nonwords: WordInclusion,
    /// Parsed objects that retain refused spelling.
    pub recovery: WordInclusion,
}

impl CountingPolicy {
    /// Include all written roles, as in a source-word inspection.
    pub const WRITTEN: Self = Self {
        retraced: RetraceCounting::Include,
        replacement: ReplacementCounting::Original,
        orthographic: WordInclusion::Include,
        phonetic: WordInclusion::Include,
        untranscribed: WordInclusion::Include,
        omissions: WordInclusion::Include,
        fillers: WordInclusion::Include,
        fragments: WordInclusion::Include,
        nonwords: WordInclusion::Include,
        recovery: WordInclusion::Include,
    };

    /// Count authored orthographic and phonetic lexemes.
    pub const LEXICAL: Self = Self {
        retraced: RetraceCounting::Exclude,
        replacement: ReplacementCounting::Target,
        orthographic: WordInclusion::Include,
        phonetic: WordInclusion::Include,
        untranscribed: WordInclusion::Exclude,
        omissions: WordInclusion::Exclude,
        fillers: WordInclusion::Exclude,
        fragments: WordInclusion::Exclude,
        nonwords: WordInclusion::Exclude,
        recovery: WordInclusion::Exclude,
    };

    /// Select the treatment of this admitted role.
    #[must_use]
    #[inline]
    pub const fn treatment(self, role: &AuthoredWordRole) -> WordInclusion {
        match role {
            AuthoredWordRole::Lexical(LexicalSpelling::Orthographic) => self.orthographic,
            AuthoredWordRole::Lexical(LexicalSpelling::Phonetic) => self.phonetic,
            AuthoredWordRole::Untranscribed(_) => self.untranscribed,
            AuthoredWordRole::Omission(_) => self.omissions,
            AuthoredWordRole::Vocalization(VocalizationKind::Filler) => self.fillers,
            AuthoredWordRole::Vocalization(VocalizationKind::Fragment) => self.fragments,
            AuthoredWordRole::Vocalization(VocalizationKind::Nonword) => self.nonwords,
            AuthoredWordRole::Recovery(_) => self.recovery,
        }
    }
}

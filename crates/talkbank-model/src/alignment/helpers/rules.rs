//! Rule predicates used by cross-tier alignment logic.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Retracing_Scope>
//! - <https://talkbank.org/0info/manuals/CHAT.html#MorExclude_Scope>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Morphological_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Word_Timing_Tier>

use crate::model::content::word::WordRole;
use crate::model::dependent_tier::wor::WorSeparator;
use crate::model::{
    ChatWriter, ContentAnnotation, NonEmptyStr, ReplacedWord, Separator, Word, WriteChat,
};

use super::domain::TierDomain;

/// Returns `true` if any annotation in the slice excludes content from alignment.
///
/// This helper is domain-agnostic; callers decide whether exclusion applies in
/// the current alignment domain.
pub fn annotations_have_alignment_ignore(annotations: &[ContentAnnotation]) -> bool {
    annotations.iter().any(is_alignment_ignore_annotation)
}

/// Returns whether one annotation indicates alignment exclusion semantics.
///
/// The `[e]` exclude marker represents suppressed material, so alignment
/// policies may choose to drop the annotated content.
///
/// Retrace markers are no longer `ContentAnnotation` variants; they are
/// handled as first-class `Retrace` content variants at the `UtteranceContent`
/// and `BracketedItem` level.
const fn is_alignment_ignore_annotation(annotation: &ContentAnnotation) -> bool {
    matches!(annotation, ContentAnnotation::Exclude)
}

/// A word and the nonempty spelling selected by a tier's eligibility rule.
///
/// The projection borrows the producing word's cache; the immutable loan
/// prevents edits while the source and admitted text travel together.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TierWord<'word> {
    word: &'word Word,
    text: NonEmptyStr<'word>,
}

impl<'word> TierWord<'word> {
    /// Select this word for the given tier and retain its lexical evidence.
    #[must_use]
    pub fn admit(word: &'word Word, domain: TierDomain) -> Option<Self> {
        let text = match word.authored_role() {
            crate::model::AuthoredWordRole::Untranscribed(marker) => match domain {
                TierDomain::Mor | TierDomain::Wor => return None,
                // Something was said there: a placeholder holds its place.
                TierDomain::Pho | TierDomain::Sin | TierDomain::Speech => marker.canonical_text(),
            },
            crate::model::AuthoredWordRole::Lexical(_)
            | crate::model::AuthoredWordRole::Vocalization(_)
            | crate::model::AuthoredWordRole::Omission(_)
            | crate::model::AuthoredWordRole::Recovery(_) => {
                TierWordCandidate::select(word, domain)?.project()?
            }
        };
        Some(Self { word, text })
    }

    /// The word that produced the admitted spelling.
    #[must_use]
    pub const fn word(self) -> &'word Word {
        self.word
    }

    /// The admitted nonempty spelling, ready for output.
    #[must_use]
    pub const fn text(self) -> NonEmptyStr<'word> {
        self.text
    }
}

/// A role selected by the tier before it requests cleaned text. Each
/// surviving candidate retains the same source word and its spelling rule.
enum TierWordCandidate<'word> {
    Spoken(&'word Word),
    Lexical(&'word Word),
    WorUnprefixed(&'word Word),
}

impl<'word> TierWordCandidate<'word> {
    fn select(word: &'word Word, domain: TierDomain) -> Option<Self> {
        use WordRole::{Filler, Omission, Unprefixed, Vocalization};

        match (domain, word.authored_role().tier_role()) {
            (_, Omission)
            | (TierDomain::Mor, Filler | Vocalization)
            | (TierDomain::Wor, Vocalization) => None,
            // Every word but an omission (refused above) was produced.
            (
                TierDomain::Pho | TierDomain::Sin | TierDomain::Speech,
                Unprefixed | Filler | Vocalization,
            ) => Some(Self::Spoken(word)),
            (TierDomain::Mor, Unprefixed) | (TierDomain::Wor, Filler) => {
                // The written filler prefix already excludes a timing token.
                Some(Self::Lexical(word))
            }
            (TierDomain::Wor, Unprefixed) => Some(Self::WorUnprefixed(word)),
        }
    }

    fn project(self) -> Option<NonEmptyStr<'word>> {
        match self {
            Self::Spoken(word) => word.nonempty_cleaned_text(),
            Self::Lexical(word) => word.lexical_cleaned_text(),
            Self::WorUnprefixed(word) => word
                .lexical_cleaned_text()
                .filter(|_| !is_wor_timing_token(word)),
        }
    }
}

/// Recognize the entire written `digits_digits` shape without materializing
/// an owned word. This observes spelling, independently of timestamp validity.
fn is_wor_timing_token(word: &Word) -> bool {
    let mut shape = TimingSpelling::Start;
    word.write_chat(&mut shape).is_ok() && matches!(shape, TimingSpelling::Right)
}

enum TimingSpelling {
    Start,
    Left,
    Underscore,
    Right,
}

struct NonTimingSpelling;

impl ChatWriter for TimingSpelling {
    type Error = NonTimingSpelling;

    fn write_str(&mut self, text: &str) -> Result<(), Self::Error> {
        for byte in text.bytes() {
            *self = match (&*self, byte) {
                (Self::Start | Self::Left, b'0'..=b'9') => Self::Left,
                (Self::Left, b'_') => Self::Underscore,
                (Self::Underscore | Self::Right, b'0'..=b'9') => Self::Right,
                (Self::Start | Self::Left | Self::Underscore | Self::Right, _) => {
                    return Err(NonTimingSpelling);
                }
            };
        }
        Ok(())
    }
}

/// The spoken original selected from a replacement for `%pho`, `%sin` or
/// speech ([`TierDomain::Speech`]).
///
/// Its source loan retains the replacement and its original word. This choice
/// is admitted by authored role and can carry empty cleaned text.
#[derive(Clone, Copy, Debug)]
pub struct SpokenOriginal<'word>(&'word ReplacedWord);

impl<'word> SpokenOriginal<'word> {
    /// The original word belonging to this replacement.
    #[must_use]
    pub const fn word(self) -> &'word Word {
        &self.0.word
    }
}

/// Select the spoken original of a replacement by its authored role, for
/// every domain that takes the said form rather than the correction
/// (`%pho`, `%sin` and speech; `%mor` takes the correction).
///
/// Omissions never align. Fragment-like words are excluded when a replacement
/// exists. One answer serves all three domains because the cases where they
/// might differ are not valid CHAT: a replacement on a filler, fragment or
/// nonword (`&-um [: um]`) is E389, E387 or E388. `ReplacedWord` proves its
/// replacement has at least one word; no independent boolean or
/// empty-alternative fallback can contradict that fact.
pub fn spoken_replacement(replaced: &ReplacedWord) -> Option<SpokenOriginal<'_>> {
    match replaced.word.authored_role().tier_role() {
        WordRole::Unprefixed => Some(SpokenOriginal(replaced)),
        WordRole::Omission | WordRole::Filler | WordRole::Vocalization => None,
    }
}

/// Return whether the separator contributes a `%mor` tag-marker item.
///
/// These separators map to explicit `%mor` symbols and therefore count as
/// alignable units in morphological alignment.
#[must_use]
pub const fn is_tag_marker_separator(sep: &Separator) -> bool {
    // Tag markers that have corresponding %mor items:
    // - Tag („) -> end|end
    // - Vocative (‡) -> beg|beg
    // - Comma (,) -> cm|cm (used as tag marker in some corpora)
    WorSeparator::from_main(sep).is_some()
}

#[cfg(test)]
mod tests {
    use crate::Location;
    use crate::alignment::WorSlotMembershipPolicy;
    use crate::model::Word;

    enum SpellingControl {
        TimingLike(&'static str),
        Lexical(&'static str),
    }

    /// Guards: Only ASCII digit underscore digit spellings leave the lexical population.
    /// Kind: policy
    /// Not a type: Membership policy consumes Word spelling without claiming a validated media
    ///   interval. Reversed huge malformed and Unicode-digit spellings distinguish slot membership
    ///   from timestamp admission.
    /// State: none
    /// Concurrency: none
    #[test]
    fn wor_membership_classifies_spelling_without_admitting_timestamps()
    -> Result<(), Box<dyn std::error::Error>> {
        // These are independent model API inputs, not claims that a parser
        // admits each spelling as valid CHAT or that any interval is valid.
        for control in [
            SpellingControl::TimingLike("100_200"),
            SpellingControl::TimingLike("200_100"),
            // Huge and reversed. Its end is `1`, not `0`: no word text
            // begins with the omission prefix, so `_0` has no word to build.
            SpellingControl::TimingLike("999999999999999999999999999999_1"),
            SpellingControl::Lexical("hello"),
            SpellingControl::Lexical("_200"),
            SpellingControl::Lexical("100_"),
            SpellingControl::Lexical("100_200_300"),
            SpellingControl::Lexical("a_200"),
            SpellingControl::Lexical("100_b"),
            SpellingControl::Lexical("١٠٠_٢٠٠"),
        ] {
            let (text, expected) = match control {
                SpellingControl::TimingLike(text) => (text, false),
                SpellingControl::Lexical(text) => (text, true),
            };
            // Each `_` is a linkage join item, as a parser reads it.
            let mut items = Vec::new();
            for (index, run) in text.split('_').enumerate() {
                if index > 0 {
                    items.push(crate::model::Join::Linkage.unlocated_item());
                }
                if let Ok(run) = crate::model::WordText::new(run) {
                    items.push(crate::model::WordContent::Text(run));
                }
            }
            let word = Word::from_marked_content(
                Location::Unlocated,
                crate::model::WordContents::new(items)?,
                None,
                None,
            )?;
            assert_eq!(
                WorSlotMembershipPolicy::FilteredLexicalV1.admits(&word),
                expected,
                "{text}"
            );
        }
        Ok(())
    }
}

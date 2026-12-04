//! Put single words in the language a person decided: the word-level
//! sibling of [`crate::language_tagging`].
//!
//! A person reads a word in its line and records which language it is in
//! (a `word_decisions` record: the word's spelling, which occurrence of
//! that spelling in the utterance, the language, and why). This repair
//! writes the smallest marker that makes the model resolve the word to
//! that language, through the model's one word-language writer
//! ([`talkbank_model::model::LanguageSlot::write_language`]):
//!
//! | The decided language, beside the utterance's | Marker written |
//! | --- | --- |
//! | the utterance's own (its precode's, or the primary) | none |
//! | the utterance language's shortcut alternate | bare `@s` |
//! | any other language, declared or not | `@s:code` |
//!
//! The marker comes from the declaration's own role proofs
//! ([`talkbank_model::model::DeclaredLanguagesRef::word_mark_for`]), so it
//! cannot disagree with how the word is then resolved. A word-level
//! `@s:code` needs no `@Languages` entry (the 2026-07-15 ruling that retired
//! the undeclared-explicit-word-language error), so `@Languages` is never
//! touched and no other word or utterance changes language.
//!
//! # All or nothing per line
//!
//! The decisions for one line are applied together or not at all. A line
//! is left, with every word's reason, when a decided word is not in it,
//! sits inside a `<...> [@s]` span (whose marker governs it), or cannot take
//! a marker (a phonetic form, or a form marker in the one suffix slot). A word that already resolves
//! to the decided language is reported as already right and not touched.
//!
//! ```mermaid
//! flowchart TD
//!     D["word_decisions, flat items"] -->|"select: grouped by line"| W["WordDecisions per line"]
//!     U["utterance"] -->|"scope: its declared language, or left"| S["SeenUtterance"]
//!     W --> J{"judge: one walk finds each decided word"}
//!     S --> J
//!     J -->|"any word refused"| L["left: every reason"]
//!     J -->|"every word already right"| R["left: already right"]
//!     J -->|"WordLicence: one WordLanguageMark per word"| A["apply: LanguageSlot::write_language"]
//! ```
//!
//! Both walks, the judge's and the writer's, number a word's occurrence
//! with the one [`WordOccurrences`] counter, so they cannot disagree about
//! which word a decision names. The judge folds its admissions into a
//! [`Verdict`] that starts from the first decision, so no line is ever
//! judged with an empty list of words.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, HashMap};
use std::num::NonZeroUsize;

use serde::{Deserialize, Serialize};
use talkbank_model::alignment::helpers::{LanguageScope, walk_words_mut, walk_words_scoped};
use talkbank_model::model::{
    DeclaredLanguage, DeclaredLanguagesRef, LanguageCode, LanguageSlotRefusal, NonEmptyVec,
    Utterance, Word, WordLanguageMark, WordLanguageMarker,
};
use talkbank_model::validation::{GoverningMark, LanguageResolution};

use crate::language_tagging::Reason;
use crate::language_vetting::{
    BlankText, EvidenceRecord, FileVetting, MainTierLine, NonBlankText, ReadRecord, TextKind,
    VettedItem,
};
use crate::vetted_repair::{Judgement, Scope, Unevidenced, VettedRepair};

/// A word's spelling as a decision names it: the word's cleaned text
/// ([`Word::cleaned_text`]), never blank.
pub type DecidedSpelling = NonBlankText<SpellingText>;

/// A decision named a blank word.
pub type BlankSpelling = BlankText<SpellingText>;

/// The kind of a [`DecidedSpelling`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SpellingText {}

impl TextKind for SpellingText {
    const BLANK: &'static str = "a word decision needs the word's spelling";
}

/// Which word of an utterance a decision is about: its spelling and which
/// occurrence of that spelling, counted from 1 in the order the model walks
/// the utterance's words (a replaced word, then its replacement words).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WordKey {
    /// The spelling.
    pub spelling: DecidedSpelling,
    /// Which occurrence of it.
    pub occurrence: NonZeroUsize,
}

impl std::fmt::Display for WordKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.occurrence.get() {
            1 => write!(f, "{}", self.spelling),
            n => write!(f, "{} (occurrence {n})", self.spelling),
        }
    }
}

impl WordKey {
    /// Whether this names the word a walk reached at `at`.
    fn is(&self, at: WordAt<'_>) -> bool {
        self.occurrence == at.occurrence && self.spelling.as_str() == at.spelling
    }
}

/// A word a walk reached whose spelling a decision names: its text and
/// which occurrence of that text it is. Made only by
/// [`WordOccurrences::next`].
#[derive(Clone, Copy)]
struct WordAt<'w> {
    spelling: &'w str,
    occurrence: NonZeroUsize,
}

/// The one count of which occurrence of its spelling each word is, in the
/// order the model walks an utterance's words. The judge's walk and the
/// writer's walk both count with it, so they number every word alike.
///
/// Only the spellings the decisions name are counted, keyed by borrowing
/// them, so no word's text is copied; a word whose spelling no decision
/// names has no place to stand.
struct WordOccurrences<'k> {
    /// For each decided spelling, which occurrence the next word spelled so
    /// will be.
    next: HashMap<&'k str, NonZeroUsize>,
}

impl<'k> WordOccurrences<'k> {
    /// A count over the spellings `keys` name, none seen yet.
    fn of(keys: impl IntoIterator<Item = &'k WordKey>) -> Self {
        Self {
            next: keys
                .into_iter()
                .map(|key| (key.spelling.as_str(), NonZeroUsize::MIN))
                .collect(),
        }
    }

    /// Count the next word, spelled `text`: where it stands, when a
    /// decision names its spelling.
    fn next<'w>(&mut self, text: &'w str) -> Option<WordAt<'w>> {
        let next = self.next.get_mut(text)?;
        let occurrence = *next;
        *next = next.saturating_add(1);
        Some(WordAt {
            spelling: text,
            occurrence,
        })
    }
}

/// One person's decision about one word, as one item of a
/// `word_decisions` record. An unknown field is refused, so a misspelled
/// field cannot be passed over.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WordDecision {
    /// The utterance's main-tier line in the bytes read.
    pub line: MainTierLine,
    /// The word's spelling.
    pub word: DecidedSpelling,
    /// Which occurrence of that spelling in the utterance.
    pub occurrence: NonZeroUsize,
    /// The language the person decided the word is in.
    pub language: LanguageCode,
    /// Why, in the person's words.
    pub reason: Reason,
}

/// One decided word of a line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecidedWord {
    /// The language decided.
    pub language: LanguageCode,
    /// Why.
    pub reason: Reason,
}

/// What a record decided for one word.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Decided {
    /// One decision, or the same decision more than once.
    Once(DecidedWord),
    /// Two different decisions: the word's line is left.
    Conflicting,
}

impl Decided {
    /// Add another decision about the same word.
    fn and(&mut self, decided: DecidedWord) {
        match self {
            Self::Once(seen) if *seen == decided => {}
            Self::Once(_) | Self::Conflicting => *self = Self::Conflicting,
        }
    }
}

/// Every word decision for one utterance, one per word in key order: the
/// item the engine reads, one per line.
///
/// Made only by [`VettedItem::select`] from the flat items of a record. A
/// word decided twice the same way is one decision; decided two different
/// ways, it is kept as a conflict, and the line is left.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WordDecisions {
    line: MainTierLine,
    words: NonEmptyVec<(WordKey, Decided)>,
}

impl WordDecisions {
    /// Group a record's flat items by line, in line order.
    fn grouped(items: Vec<WordDecision>) -> Vec<Self> {
        let mut by_line: BTreeMap<MainTierLine, NonEmptyVec<(WordKey, Decided)>> = BTreeMap::new();
        for item in items {
            let key = WordKey {
                spelling: item.word,
                occurrence: item.occurrence,
            };
            let decided = DecidedWord {
                language: item.language,
                reason: item.reason,
            };
            match by_line.entry(item.line) {
                Entry::Vacant(line) => {
                    line.insert(NonEmptyVec::new((key, Decided::Once(decided)), []));
                }
                Entry::Occupied(mut line) => {
                    let words = line.get_mut();
                    match words
                        .as_mut_slice()
                        .iter_mut()
                        .find(|(seen, _)| *seen == key)
                    {
                        Some((_, seen)) => seen.and(decided),
                        None => words.push((key, Decided::Once(decided))),
                    }
                }
            }
        }
        by_line
            .into_iter()
            .map(|(line, mut words)| {
                words
                    .as_mut_slice()
                    .sort_unstable_by(|(a, _), (b, _)| a.cmp(b));
                Self { line, words }
            })
            .collect()
    }

    /// The decided word a walk reached at `at`, if any.
    fn key_at(&self, at: WordAt<'_>) -> Option<&WordKey> {
        self.words.iter().map(|(key, _)| key).find(|key| key.is(at))
    }
}

impl VettedItem for WordDecisions {
    const FORMAT: &'static str = "word_decisions";

    fn line(&self) -> MainTierLine {
        self.line
    }

    fn select(record: ReadRecord) -> Option<FileVetting<Self>> {
        match record {
            EvidenceRecord::WordDecisions(vetting) => Some(FileVetting {
                file: vetting.file,
                source: vetting.source,
                items: Self::grouped(vetting.items),
            }),
            EvidenceRecord::Precodes(_)
            | EvidenceRecord::Unmarked(_)
            | EvidenceRecord::Orders(_)
            | EvidenceRecord::Shortcuts(_)
            | EvidenceRecord::ReadDecisions(_)
            | EvidenceRecord::OrderDecision(_)
            | EvidenceRecord::File(_)
            | EvidenceRecord::Summary(_) => None,
        }
    }
}

/// Apply recorded word decisions; the repair the command runs.
#[derive(Clone, Copy, Debug, Default)]
pub struct TagWordLanguages;

/// An utterance in scope whose language `@Languages` declares: what its
/// decided words are judged against.
pub struct SeenUtterance<'d, 'u> {
    declaration: DeclaredLanguagesRef<'d>,
    /// The language the utterance is in: its precode's, or the primary.
    language: DeclaredLanguage<'d>,
    utterance: &'u Utterance,
}

/// The utterance's language is not one `@Languages` declares (its precode
/// names an undeclared code), so no marker can be decided relative to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UndeclaredUtteranceLanguage;

/// One decided word as the judge's walk found it.
enum SeenWord<'u> {
    /// Inside a `<...> [@s]` span, whose marker governs it.
    InSpan,
    /// It cannot take a marker.
    NoSlot(LanguageSlotRefusal),
    /// It can take a marker: the one it has, and what the model resolves it
    /// to now.
    Open {
        marker: Option<&'u WordLanguageMarker>,
        resolved: LanguageResolution,
    },
}

/// Why one decided word kept its line from being changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WordRefusal {
    /// No such occurrence of the spelling in the utterance.
    NotFound,
    /// It sits inside a `<...> [@s]` span, whose marker governs it.
    InSpan,
    /// It cannot take a marker.
    Slot(LanguageSlotRefusal),
    /// The record decides the word two different ways.
    Conflicting,
}

impl std::fmt::Display for WordRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotFound => f.write_str("no such word in the utterance"),
            Self::InSpan => f.write_str("inside a <...> [@s] span, whose marker governs it"),
            Self::Slot(refusal) => refusal.fmt(f),
            Self::Conflicting => f.write_str("decided two different ways"),
        }
    }
}

/// Why a line with decisions was left unchanged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LeftWords {
    /// Every decided word already resolves to its decided language.
    AlreadyRight(NonEmptyVec<WordKey>),
    /// At least one decided word was refused; nothing in the line changed.
    Refused(NonEmptyVec<(WordKey, WordRefusal)>),
    /// The utterance's precode names an undeclared code, so no marker can
    /// be decided relative to it.
    UtteranceLanguageUndeclared,
}

/// Permission to write every decided word of one utterance, made only by
/// [`TagWordLanguages::judge`] once every word was admitted.
pub struct WordLicence {
    writes: NonEmptyVec<WrittenWord>,
    already_right: Vec<WordKey>,
}

/// One word the licence writes, and, once written, what the report says
/// about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WrittenWord {
    /// The word.
    pub key: WordKey,
    /// Its marker before.
    pub before: Option<WordLanguageMarker>,
    /// The marker written.
    pub mark: WordLanguageMark,
    /// The language it now resolves to.
    pub language: LanguageCode,
    /// Why.
    pub reason: Reason,
}

/// What one changed line reports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaggedWords {
    /// The words written, in the order the write walk reached them.
    pub written: Vec<WrittenWord>,
    /// Decided words that already resolved to their language.
    pub already_right: Vec<WordKey>,
    /// Licensed words the write walk did not reach: a defect, never a
    /// property of the file. The judge's proof that each word's slot takes
    /// a marker cannot be carried across the engine's edit of the
    /// utterance, so the writer asks again and reports what it could not
    /// write rather than dropping it.
    pub missed: Vec<WordKey>,
}

impl VettedRepair for TagWordLanguages {
    type Item = WordDecisions;
    type Judged<'d, 'u> = Result<SeenUtterance<'d, 'u>, UndeclaredUtteranceLanguage>;
    type Licence<'d> = WordLicence;
    type Changed = TaggedWords;
    type Left = LeftWords;

    fn scope<'d, 'u>(
        &self,
        utterance: &'u Utterance,
        declaration: DeclaredLanguagesRef<'d>,
    ) -> Scope<Self::Judged<'d, 'u>> {
        let baseline = utterance.baseline_language(Ok(declaration));
        Scope::Judged(
            baseline
                .code()
                .and_then(|code| declaration.member(code))
                .map(|language| SeenUtterance {
                    declaration,
                    language,
                    utterance,
                })
                .ok_or(UndeclaredUtteranceLanguage),
        )
    }

    /// An utterance no decision names is not looked at: it is never
    /// walked, and nothing is reported for it.
    fn unevidenced(&self) -> Unevidenced<Self> {
        Unevidenced::NotLookedAt
    }

    fn judge<'d, 'u>(
        &self,
        seen: Self::Judged<'d, 'u>,
        decisions: &WordDecisions,
    ) -> Judgement<Self::Licence<'d>, LeftWords> {
        let seen = match seen {
            Ok(seen) => seen,
            Err(UndeclaredUtteranceLanguage) => {
                return Judgement::Leave(LeftWords::UtteranceLanguageUndeclared);
            }
        };
        let found = seen.find(decisions);
        let admit = |(key, decided): &(WordKey, Decided)| seen.admit(key, found.get(key), decided);
        let first = decisions.words.first();
        decisions
            .words
            .rest()
            .iter()
            .fold(Verdict::of(&first.0, admit(first)), |verdict, word| {
                verdict.and(&word.0, admit(word))
            })
            .judgement()
    }

    fn apply(&self, licence: WordLicence, utterance: &mut Utterance) -> TaggedWords {
        let WordLicence {
            writes,
            already_right,
        } = licence;
        // Where each word written stands in `writes`, in walk order.
        let mut reached = Vec::new();
        let mut occurrences = WordOccurrences::of(writes.iter().map(|write| &write.key));
        walk_words_mut(
            utterance.edit_tiers().main.content.content.as_mut_slice(),
            None,
            &mut |item| {
                item.for_each_word(|word| {
                    let Some((index, write)) =
                        occurrences.next(word.cleaned_text()).and_then(|at| {
                            writes
                                .iter()
                                .enumerate()
                                .find(|(_, write)| write.key.is(at))
                        })
                    else {
                        return;
                    };
                    // The judge admitted this word's slot on the same
                    // utterance, unchanged since; a refusal here leaves it
                    // unwritten, reported as missed.
                    match word.language_slot_mut() {
                        Ok(slot) => {
                            slot.write_language(&write.mark);
                            reached.push(index);
                        }
                        Err(LanguageSlotRefusal::Phonetic | LanguageSlotRefusal::FormMarker) => {}
                    }
                });
            },
        );
        let mut unwritten: Vec<Option<WrittenWord>> = writes.into_iter().map(Some).collect();
        let written = reached
            .into_iter()
            .filter_map(|index| unwritten.get_mut(index).and_then(Option::take))
            .collect();
        TaggedWords {
            written,
            already_right,
            missed: unwritten
                .into_iter()
                .flatten()
                .map(|write| write.key)
                .collect(),
        }
    }
}

impl<'d, 'u> SeenUtterance<'d, 'u> {
    /// Walk the utterance once and find each decided word, by the key its
    /// decision names.
    fn find<'k>(&self, decisions: &'k WordDecisions) -> BTreeMap<&'k WordKey, SeenWord<'u>> {
        let utterance: &'u Utterance = self.utterance;
        let mut occurrences = WordOccurrences::of(decisions.words.iter().map(|(key, _)| key));
        let mut found = BTreeMap::new();
        walk_words_scoped(&utterance.main.content.content, None, &mut |item, scope| {
            item.for_each_word(|word| {
                if let Some(key) = occurrences
                    .next(word.cleaned_text())
                    .and_then(|at| decisions.key_at(at))
                {
                    found.insert(key, self.see(word, scope));
                }
            });
        });
        found
    }

    /// Classify one decided word; only a word that can take a marker is
    /// resolved.
    fn see(&self, word: &'u Word, scope: LanguageScope<'u>) -> SeenWord<'u> {
        match scope {
            LanguageScope::CodeSwitch(_) => SeenWord::InSpan,
            LanguageScope::Utterance => match word.language_slot() {
                Err(refusal) => SeenWord::NoSlot(refusal),
                Ok(marker) => SeenWord::Open {
                    marker,
                    // Outside any span, only the word's own marker and the
                    // utterance's language govern it.
                    resolved: GoverningMark::of(word, None)
                        .resolve_with_declaration(Some(self.language.code()), Ok(self.declaration))
                        .resolution,
                },
            },
        }
    }

    /// Admit one decided word, or say why not.
    fn admit(
        &self,
        key: &WordKey,
        found: Option<&SeenWord<'u>>,
        decided: &Decided,
    ) -> Result<Admitted, WordRefusal> {
        match decided {
            Decided::Conflicting => Err(WordRefusal::Conflicting),
            Decided::Once(decided) => match found {
                None => Err(WordRefusal::NotFound),
                Some(SeenWord::InSpan) => Err(WordRefusal::InSpan),
                Some(SeenWord::NoSlot(refusal)) => Err(WordRefusal::Slot(*refusal)),
                Some(SeenWord::Open {
                    resolved: LanguageResolution::Single(code),
                    ..
                }) if *code == decided.language => Ok(Admitted::AlreadyRight),
                Some(SeenWord::Open {
                    marker,
                    resolved:
                        LanguageResolution::Single(_)
                        | LanguageResolution::Multiple(_)
                        | LanguageResolution::Ambiguous(_)
                        | LanguageResolution::Unresolved,
                }) => Ok(Admitted::Write(Box::new(WrittenWord {
                    key: key.clone(),
                    before: marker.cloned(),
                    mark: self
                        .declaration
                        .word_mark_for(&decided.language, self.language),
                    language: decided.language.clone(),
                    reason: decided.reason.clone(),
                }))),
            },
        }
    }
}

/// What one admitted decision does.
enum Admitted {
    /// The word already resolves to the decided language.
    AlreadyRight,
    /// The word gets a new marker (boxed: a write is much larger).
    Write(Box<WrittenWord>),
}

/// The judge's verdict on a line's decided words so far, in key order. It
/// starts from the first decision ([`Verdict::of`]) and takes the rest one
/// at a time ([`Verdict::and`]), so no state is ever empty.
enum Verdict {
    /// Every word so far already resolves to its language.
    AlreadyRight(NonEmptyVec<WordKey>),
    /// Some word gets a marker, and none was refused.
    Writes {
        writes: NonEmptyVec<WrittenWord>,
        already_right: Vec<WordKey>,
    },
    /// Some word was refused: the line is left with every refusal.
    Refused(NonEmptyVec<(WordKey, WordRefusal)>),
}

impl Verdict {
    /// The verdict on the first decided word.
    fn of(key: &WordKey, admitted: Result<Admitted, WordRefusal>) -> Self {
        match admitted {
            Ok(Admitted::AlreadyRight) => Self::AlreadyRight(NonEmptyVec::new(key.clone(), [])),
            Ok(Admitted::Write(write)) => Self::Writes {
                writes: NonEmptyVec::new(*write, []),
                already_right: Vec::new(),
            },
            Err(refusal) => Self::Refused(NonEmptyVec::new((key.clone(), refusal), [])),
        }
    }

    /// The verdict with one more decided word.
    fn and(self, key: &WordKey, admitted: Result<Admitted, WordRefusal>) -> Self {
        match (self, admitted) {
            (Self::Refused(mut refused), Err(refusal)) => {
                refused.push((key.clone(), refusal));
                Self::Refused(refused)
            }
            (Self::Refused(refused), Ok(Admitted::AlreadyRight | Admitted::Write(_))) => {
                Self::Refused(refused)
            }
            (Self::AlreadyRight(_) | Self::Writes { .. }, Err(refusal)) => {
                Self::Refused(NonEmptyVec::new((key.clone(), refusal), []))
            }
            (Self::AlreadyRight(mut right), Ok(Admitted::AlreadyRight)) => {
                right.push(key.clone());
                Self::AlreadyRight(right)
            }
            (Self::AlreadyRight(right), Ok(Admitted::Write(write))) => Self::Writes {
                writes: NonEmptyVec::new(*write, []),
                already_right: right.into_vec(),
            },
            (
                Self::Writes {
                    writes,
                    mut already_right,
                },
                Ok(Admitted::AlreadyRight),
            ) => {
                already_right.push(key.clone());
                Self::Writes {
                    writes,
                    already_right,
                }
            }
            (
                Self::Writes {
                    mut writes,
                    already_right,
                },
                Ok(Admitted::Write(write)),
            ) => {
                writes.push(*write);
                Self::Writes {
                    writes,
                    already_right,
                }
            }
        }
    }

    /// What the engine does with the line.
    fn judgement(self) -> Judgement<WordLicence, LeftWords> {
        match self {
            Self::AlreadyRight(words) => Judgement::Leave(LeftWords::AlreadyRight(words)),
            Self::Refused(refused) => Judgement::Leave(LeftWords::Refused(refused)),
            Self::Writes {
                writes,
                already_right,
            } => Judgement::Apply(WordLicence {
                writes,
                already_right,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::run_repair;

    // Test state word-tagging-embedded-bytes: authored CHAT bytes embedded in the test are
    // parsed by the native Tree-sitter parser and bound, through a source-bound edit, to a
    // `word_decisions` evidence text the test writes; nothing touches disk.

    /// Turkish in force, Danish second (what a bare `@s` reaches from Turkish), German third.
    const SOURCE: &str = "@UTF8\n@Begin\n@Languages:\ttur, dan, deu\n\
        @Participants:\tCHI Target_Child\n@ID:\ttur|test|CHI|||||Target_Child|||\n\
        *CHI:\tTürkçe yaparsa@s ben .\n\
        *CHI:\tgidiyor hus .\n\
        *CHI:\tgidiyor Haus .\n\
        *CHI:\tgidiyor hola .\n\
        *CHI:\tgidiyor <bu dag> [@s] .\n\
        *CHI:\tgidiyor kitap .\n\
        *CHI:\tgidiyor yok hola .\n\
        *CHI:\t[- dan] hus gidiyor .\n@End\n";

    /// One flat wire item.
    fn item(line: usize, word: &str, occurrence: usize, language: &str) -> String {
        format!(
            "{{\"line\":{line},\"word\":\"{word}\",\"occurrence\":{occurrence},\
             \"language\":\"{language}\",\"reason\":\"read in context\"}}"
        )
    }

    /// A word key the test names.
    fn key(word: &str, occurrence: usize) -> WordKey {
        WordKey {
            spelling: DecidedSpelling::try_from(word.to_owned()).expect("a spelling"),
            occurrence: NonZeroUsize::new(occurrence).expect("positive"),
        }
    }

    /// Guards: each decided word gets the smallest marker resolving to its language, relative
    ///   to its utterance's language (precode or primary): the language in force loses its
    ///   `@s`, the shortcut alternate gets a bare `@s`, a further declared language and an
    ///   undeclared one get `@s:code` with `@Languages` untouched; a line with a word not
    ///   found or inside a `<...> [@s]` span is left whole with its reason; a word already in
    ///   its language is reported as already right.
    /// Kind: policy
    /// Not a type: the marker is a typed proof (`WordLanguageMark`) made only from the
    ///   declaration; which spelling and occurrence a person meant is evidence from outside
    ///   the model, matched to the utterance's words at run time, and that matching and the
    ///   all-or-nothing rule per line are the policy under test.
    /// State: [word-tagging-embedded-bytes]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn decided_words_get_the_smallest_marker_or_the_line_is_left() {
        let items = [
            item(6, "yaparsa", 1, "tur"),
            item(7, "hus", 1, "dan"),
            item(8, "Haus", 1, "deu"),
            item(9, "hola", 1, "spa"),
            item(10, "dag", 1, "dan"),
            item(11, "kitap", 1, "tur"),
            // One line, two words: the found one is not written alone.
            item(12, "hola", 1, "spa"),
            item(12, "yok", 2, "tur"),
            // A Danish utterance: Turkish is its shortcut alternate.
            item(13, "gidiyor", 1, "tur"),
        ];
        let (outcome, out) = run_repair(&TagWordLanguages, SOURCE, "word_decisions", &items);
        let expected = SOURCE
            .replace("yaparsa@s ben", "yaparsa ben")
            .replace("gidiyor hus .", "gidiyor hus@s .")
            .replace("gidiyor Haus .", "gidiyor Haus@s:deu .")
            .replace("gidiyor hola .", "gidiyor hola@s:spa .")
            .replace("hus gidiyor .", "hus gidiyor@s .");
        assert_eq!(out, expected);

        let changed: Vec<_> = outcome
            .changed
            .iter()
            .map(|spot| {
                let words: Vec<_> = spot
                    .what
                    .written
                    .iter()
                    .map(|word| (word.key.spelling.to_string(), word.mark.to_string()))
                    .collect();
                (spot.line.get().get(), words)
            })
            .collect();
        let word = |w: &str, mark: &str| (w.to_owned(), mark.to_owned());
        assert_eq!(
            changed,
            vec![
                (6, vec![word("yaparsa", "no marker")]),
                (7, vec![word("hus", "@s")]),
                (8, vec![word("Haus", "@s:deu")]),
                (9, vec![word("hola", "@s:spa")]),
                (13, vec![word("gidiyor", "@s")]),
            ]
        );

        let left: Vec<_> = outcome
            .left
            .iter()
            .map(|spot| (spot.line.get().get(), spot.what.clone()))
            .collect();
        assert_eq!(
            left,
            vec![
                (
                    10,
                    LeftWords::Refused(NonEmptyVec::new((key("dag", 1), WordRefusal::InSpan), []))
                ),
                (
                    11,
                    LeftWords::AlreadyRight(NonEmptyVec::new(key("kitap", 1), []))
                ),
                (
                    12,
                    LeftWords::Refused(NonEmptyVec::new(
                        (key("yok", 2), WordRefusal::NotFound),
                        []
                    ))
                ),
            ]
        );
        assert!(outcome.unmatched.is_empty());
    }

    /// Guards: the flat wire items of one record are grouped by line, one item per line for
    ///   the engine; a word decided twice the same way is one decision, decided two ways it is
    ///   a conflict that leaves its line; a blank spelling and an unknown field are refused
    ///   when the file is read.
    /// Kind: wire
    /// Not a type: the record is JSON from a person's file; grouping and the conflict rule
    ///   act on what was written there.
    /// State: [word-tagging-embedded-bytes]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn word_decisions_are_grouped_by_line_and_conflicts_leave_the_line() {
        let items = [
            item(7, "hus", 1, "dan"),
            item(7, "hus", 1, "dan"),
            item(8, "Haus", 1, "deu"),
            item(8, "Haus", 1, "dan"),
        ];
        let (outcome, out) = run_repair(&TagWordLanguages, SOURCE, "word_decisions", &items);
        assert_eq!(out, SOURCE.replace("gidiyor hus .", "gidiyor hus@s ."));
        assert_eq!(
            outcome.left.first().map(|spot| spot.what.clone()),
            Some(LeftWords::Refused(NonEmptyVec::new(
                (key("Haus", 1), WordRefusal::Conflicting),
                []
            )))
        );

        let record = |item: String| {
            format!(
                "{{\"type\":\"word_decisions\",\"source\":\"{}\",\"items\":[{item}]}}",
                crate::language_vetting::SourceDigest::of(SOURCE)
            )
        };
        let read = |text: &str| crate::language_vetting::Vettings::<WordDecisions>::read(text);
        assert!(read(&record(item(7, " ", 1, "dan"))).is_err());
        let misspelled =
            item(7, "hus", 1, "dan").replace("\"reason\"", "\"declare\":true,\"reason\"");
        assert!(read(&record(misspelled)).is_err());
        assert!(read(&record(item(7, "hus", 1, "dan"))).is_ok());
    }
}

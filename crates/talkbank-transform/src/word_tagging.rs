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
//!     U["utterance"] -->|"scope: every word, its occurrence, resolution, span, slot"| S["SeenWords"]
//!     W --> J{"judge"}
//!     S --> J
//!     J -->|"any word refused"| L["left: every reason"]
//!     J -->|"every word already right"| R["left: already right"]
//!     J -->|"WordLicence: one WordLanguageMark per word"| A["apply: LanguageSlot::write_language"]
//! ```

use std::collections::{BTreeMap, HashMap};
use std::num::NonZeroUsize;

use serde::{Deserialize, Serialize};
use talkbank_model::alignment::helpers::{LanguageScope, walk_words_mut, walk_words_scoped};
use talkbank_model::model::{
    DeclaredLanguage, DeclaredLanguagesRef, LanguageCode, LanguageSlotRefusal, Utterance, Word,
    WordLanguageMark, WordLanguageMarker,
};
use talkbank_model::validation::{GoverningMark, LanguageResolution};

use crate::language_tagging::Reason;
use crate::language_vetting::{EvidenceRecord, FileVetting, MainTierLine, ReadRecord, VettedItem};
use crate::retag_language::{for_each_word, for_each_word_mut};
use crate::vetted_repair::{Judgement, Scope, Unevidenced, VettedRepair};

/// A word's spelling as a decision names it: the word's cleaned text
/// ([`Word::cleaned_text`]), never blank.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct DecidedSpelling(String);

/// A decision named a blank word.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("a word decision needs the word's spelling")]
pub struct BlankSpelling;

impl TryFrom<String> for DecidedSpelling {
    type Error = BlankSpelling;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        match text.trim().is_empty() {
            true => Err(BlankSpelling),
            false => Ok(Self(text)),
        }
    }
}

impl From<DecidedSpelling> for String {
    fn from(spelling: DecidedSpelling) -> Self {
        spelling.0
    }
}

impl std::fmt::Display for DecidedSpelling {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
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

/// Every word decision for one utterance, keyed by word: the item the
/// engine reads, one per line.
///
/// Made only by [`VettedItem::select`] from the flat items of a record. A
/// word decided twice the same way is one decision; decided two different
/// ways, it is kept as a conflict, and the line is left.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WordDecisions {
    line: MainTierLine,
    words: BTreeMap<WordKey, Result<DecidedWord, ConflictingDecisions>>,
}

/// One word was decided two different ways in one record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConflictingDecisions;

impl WordDecisions {
    /// Group a record's flat items by line, in line order.
    fn grouped(items: Vec<WordDecision>) -> Vec<Self> {
        let mut by_line: BTreeMap<MainTierLine, Self> = BTreeMap::new();
        for item in items {
            let key = WordKey {
                spelling: item.word,
                occurrence: item.occurrence,
            };
            let decided = DecidedWord {
                language: item.language,
                reason: item.reason,
            };
            let words = &mut by_line
                .entry(item.line)
                .or_insert_with(|| Self {
                    line: item.line,
                    words: BTreeMap::new(),
                })
                .words;
            match words.get(&key) {
                None => {
                    words.insert(key, Ok(decided));
                }
                Some(Ok(seen)) if *seen == decided => {}
                Some(Ok(_) | Err(ConflictingDecisions)) => {
                    words.insert(key, Err(ConflictingDecisions));
                }
            }
        }
        by_line.into_values().collect()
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

/// One word of an utterance as the scope saw it.
#[derive(Clone, Debug)]
pub struct SeenWord {
    /// Its marker as written, for the report.
    marker: Option<WordLanguageMarker>,
    /// What the model resolves it to now.
    resolved: LanguageResolution,
    /// Whether a `<...> [@s]` span encloses it.
    in_span: bool,
    /// Whether it can take a marker.
    slot: Result<(), LanguageSlotRefusal>,
}

/// An utterance in scope: every word, keyed as decisions name them, and
/// the language the utterance is in.
pub struct SeenUtterance<'d> {
    declaration: DeclaredLanguagesRef<'d>,
    /// The utterance's language as a declared code; `None` when its
    /// precode names an undeclared code.
    language: Option<DeclaredLanguage<'d>>,
    words: HashMap<WordKey, SeenWord>,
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
    AlreadyRight(Vec<WordKey>),
    /// At least one decided word was refused; nothing in the line changed.
    Refused(Vec<(WordKey, WordRefusal)>),
    /// The utterance's precode names an undeclared code, so no marker can
    /// be decided relative to it.
    UtteranceLanguageUndeclared,
}

/// One word the licence writes.
#[derive(Clone, Debug)]
struct Write {
    key: WordKey,
    before: Option<WordLanguageMarker>,
    mark: WordLanguageMark,
    language: LanguageCode,
    reason: Reason,
}

/// Permission to write every decided word of one utterance, made only by
/// [`TagWordLanguages::judge`] once every word was admitted.
pub struct WordLicence {
    writes: Vec<Write>,
    already_right: Vec<WordKey>,
}

/// One word written.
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
    /// The words written, in decision order.
    pub written: Vec<WrittenWord>,
    /// Decided words that already resolved to their language.
    pub already_right: Vec<WordKey>,
    /// Licensed words the write walk did not reach: a defect, never a
    /// property of the file.
    pub missed: Vec<WordKey>,
}

impl VettedRepair for TagWordLanguages {
    type Item = WordDecisions;
    type Judged<'d> = SeenUtterance<'d>;
    type Licence<'d> = WordLicence;
    type Changed = TaggedWords;
    type Left = LeftWords;

    fn scope<'d>(
        &self,
        utterance: &Utterance,
        declaration: DeclaredLanguagesRef<'d>,
    ) -> Scope<SeenUtterance<'d>> {
        let baseline = utterance.baseline_language(Ok(declaration));
        let baseline = baseline.code();
        let mut counts: HashMap<&str, usize> = HashMap::new();
        let mut words = HashMap::new();
        walk_words_scoped(&utterance.main.content.content, None, &mut |item, scope| {
            let span = match scope {
                LanguageScope::Utterance => None,
                LanguageScope::CodeSwitch(span) => Some(span),
            };
            for_each_word(item, |word| {
                let text = word.cleaned_text();
                let count = counts.entry(text).or_default();
                *count += 1;
                // A blank cleaned text names no word a decision can.
                let (Ok(spelling), Some(occurrence)) = (
                    DecidedSpelling::try_from(text.to_owned()),
                    NonZeroUsize::new(*count),
                ) else {
                    return;
                };
                let resolved = GoverningMark::of(word, span)
                    .resolve_with_declaration(baseline, Ok(declaration))
                    .resolution;
                words.insert(
                    WordKey {
                        spelling,
                        occurrence,
                    },
                    SeenWord {
                        marker: word.language_marker().cloned(),
                        resolved,
                        in_span: span.is_some(),
                        slot: word.language_slot().map(|_| ()),
                    },
                );
            });
        });
        Scope::Judged(SeenUtterance {
            declaration,
            language: baseline.and_then(|code| declaration.member(code)),
            words,
        })
    }

    /// An utterance no decision names is not looked at: it is never
    /// walked, and nothing is reported for it.
    fn unevidenced(&self) -> Unevidenced<Self> {
        Unevidenced::NotLookedAt
    }

    fn judge<'d>(
        &self,
        seen: Self::Judged<'d>,
        decisions: &WordDecisions,
    ) -> Judgement<Self::Licence<'d>, LeftWords> {
        let Some(utterance_language) = seen.language else {
            return Judgement::Leave(LeftWords::UtteranceLanguageUndeclared);
        };
        let mut writes = Vec::new();
        let mut already_right = Vec::new();
        let mut refused = Vec::new();
        for (key, decided) in &decisions.words {
            match admit(&seen, utterance_language, key, decided) {
                Ok(Admitted::AlreadyRight) => already_right.push(key.clone()),
                Ok(Admitted::Write(write)) => writes.push(*write),
                Err(refusal) => refused.push((key.clone(), refusal)),
            }
        }
        match (refused.is_empty(), writes.is_empty()) {
            (false, _) => Judgement::Leave(LeftWords::Refused(refused)),
            (true, true) => Judgement::Leave(LeftWords::AlreadyRight(already_right)),
            (true, false) => Judgement::Apply(WordLicence {
                writes,
                already_right,
            }),
        }
    }

    fn apply(&self, licence: WordLicence, utterance: &mut Utterance) -> TaggedWords {
        let WordLicence {
            writes,
            already_right,
        } = licence;
        let mut pending: HashMap<WordKey, Write> = writes
            .into_iter()
            .map(|write| (write.key.clone(), write))
            .collect();
        let mut written = Vec::new();
        let mut counts: HashMap<String, usize> = HashMap::new();
        let mut visit = |word: &mut Word| {
            let count = counts.entry(word.cleaned_text().to_owned()).or_default();
            *count += 1;
            let (Ok(spelling), Some(occurrence)) = (
                DecidedSpelling::try_from(word.cleaned_text().to_owned()),
                NonZeroUsize::new(*count),
            ) else {
                return;
            };
            let key = WordKey {
                spelling,
                occurrence,
            };
            // The judge admitted this word's slot on the same utterance,
            // unchanged since; a refusal here leaves it pending, reported
            // as missed.
            if let Some(write) = pending.remove(&key) {
                match word.language_slot_mut() {
                    Ok(slot) => {
                        slot.write_language(&write.mark);
                        written.push(write);
                    }
                    Err(_) => {
                        pending.insert(key, write);
                    }
                }
            }
        };
        walk_words_mut(
            utterance.edit_tiers().main.content.content.as_mut_slice(),
            None,
            &mut |item| for_each_word_mut(item, &mut visit),
        );
        let mut missed: Vec<WordKey> = pending.into_keys().collect();
        missed.sort();
        TaggedWords {
            written: written
                .into_iter()
                .map(|write| WrittenWord {
                    key: write.key,
                    before: write.before,
                    mark: write.mark,
                    language: write.language,
                    reason: write.reason,
                })
                .collect(),
            already_right,
            missed,
        }
    }
}

/// What one admitted decision does.
enum Admitted {
    /// The word already resolves to the decided language.
    AlreadyRight,
    /// The word gets a new marker (boxed: a write is much larger).
    Write(Box<Write>),
}

/// Admit one decided word of an utterance, or say why not.
fn admit(
    seen: &SeenUtterance<'_>,
    utterance_language: DeclaredLanguage<'_>,
    key: &WordKey,
    decided: &Result<DecidedWord, ConflictingDecisions>,
) -> Result<Admitted, WordRefusal> {
    let decided = decided
        .as_ref()
        .map_err(|ConflictingDecisions| WordRefusal::Conflicting)?;
    let word = seen.words.get(key).ok_or(WordRefusal::NotFound)?;
    if word.in_span {
        return Err(WordRefusal::InSpan);
    }
    word.slot.map_err(WordRefusal::Slot)?;
    match &word.resolved {
        LanguageResolution::Single(code) if *code == decided.language => Ok(Admitted::AlreadyRight),
        LanguageResolution::Single(_)
        | LanguageResolution::Multiple(_)
        | LanguageResolution::Ambiguous(_)
        | LanguageResolution::Unresolved => Ok(Admitted::Write(Box::new(Write {
            key: key.clone(),
            before: word.marker.clone(),
            mark: seen
                .declaration
                .word_mark_for(&decided.language, utterance_language),
            language: decided.language.clone(),
            reason: decided.reason.clone(),
        }))),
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
                    LeftWords::Refused(vec![(key("dag", 1), WordRefusal::InSpan)])
                ),
                (11, LeftWords::AlreadyRight(vec![key("kitap", 1)])),
                (
                    12,
                    LeftWords::Refused(vec![(key("yok", 2), WordRefusal::NotFound)])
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
            Some(LeftWords::Refused(vec![(
                key("Haus", 1),
                WordRefusal::Conflicting
            )]))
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

//! The typed contract between the evidence about a file's language labels
//! and the repairs that act on it.
//!
//! # One record type, both directions
//!
//! Each evidence file holds one JSON record per transcript, written and read
//! by the one record type [`EvidenceRecord`]. `chatter-languages`
//! instantiates it with its full verdicts and writes it; a repair in
//! `chatter` instantiates it with the fields it acts on ([`ReadRecord`]) and
//! reads it back, the extra fields passed over. No side declares the JSON a
//! second time.
//!
//! | Written by | Record | Item | Read by |
//! | --- | --- | --- | --- |
//! | `chatter-languages --format precodes` | `precodes` | [`VettedPrecode`] | [`crate::redundant_precode`] |
//! | `chatter-languages --format unmarked` | `unmarked` | [`VettedUnmarked`] | a person, who records decisions |
//! | a person reading each utterance in context | `read_decisions` | [`ReadDecision`] | [`crate::language_tagging`] |
//! | `chatter-languages --format orders` | `orders` | one per file: every `@Languages` order compared | a person, who decides the order |
//! | `chatter-languages --format shortcuts` | `shortcuts` | one per bare-`@s` word, under the transcriber's and the proposed order | a person, who decides the order |
//! | a person deciding a file's `@Languages` order | `order_decision` | one per file: [`OrderDecision`] | [`crate::language_order`] |
//! | a person deciding single words' languages | `word_decisions` | [`WordDecision`], grouped by line | [`crate::word_tagging`] |
//!
//! # Bound to bytes, keyed by utterance
//!
//! A vetting is bound to the exact bytes it judged by [`SourceDigest`], and
//! a file is looked up by its digest, never by its path: a file edited after
//! it was vetted has no vetting and is refused. Within a file every item is
//! keyed by its utterance's [`MainTierLine`], the one key
//! [`UtteranceLines::of`] gives every utterance, used alike by the audit
//! that writes the items and the repairs that read them. The items of one
//! file are indexed by that key once, when the file is read
//! ([`Vettings::read`]), and two different items at one key are refused
//! there, so no repair can silently take the first of two.
//!
//! A repair reaches a file's items only through a [`VettedEdit`]: the
//! editable model, the main-tier line of each of its utterances and the
//! items of its exact bytes, bound together by
//! [`crate::source_edit::SourceBoundEdit::bind`].
//!
//! ```mermaid
//! flowchart LR
//!     S["source bytes"] -->|"SourceDigest::of"| D["digest"]
//!     L["evidence file"] -->|"Vettings::read: one ItemsByLine per digest, conflicts refused"| V["Vettings"]
//!     V --> B{"SourceBoundEdit::bind"}
//!     D --> B
//!     B -->|"no vetting for these bytes"| R["file refused: not vetted"]
//!     B -->|"UtteranceLines::of"| E["VettedEdit: model + lines + items"]
//!     E --> X["crate::vetted_repair::run_vetted_repair"]
//! ```

use std::collections::btree_map::{self, BTreeMap};
use std::collections::hash_map::{self, HashMap};
use std::marker::PhantomData;
use std::num::NonZeroUsize;

use serde::{Deserialize, Serialize};
use talkbank_model::model::{ChatFile, LanguageCode};
use talkbank_model::{ChatFileEdit, SourceIndex};

use crate::language_order::OrderDecision;
use crate::language_tagging::{ReadDecision, VettedUnmarked};
use crate::redundant_precode::VettedPrecode;
use crate::word_tagging::WordDecision;

/// The BLAKE3 digest of a transcript's exact bytes, as lowercase hex.
///
/// Made from bytes by [`Self::of`], or read back from a vetting file, where
/// it must be 64 lowercase hex digits; nothing else constructs one.
///
/// Not `talkbank_cache::ContentHash`, which hashes the same way: that type
/// has no wire form, and its crate (a SQL stack) is optional here and absent
/// from `chatter-languages`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct SourceDigest(String);

/// The text read back as a digest was not 64 lowercase hex digits.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("not a BLAKE3 hex digest: {0:?}")]
pub struct NotADigest(String);

impl SourceDigest {
    /// The digest of `source`.
    #[must_use]
    pub fn of(source: &str) -> Self {
        Self(blake3::hash(source.as_bytes()).to_hex().to_string())
    }
}

impl TryFrom<String> for SourceDigest {
    type Error = NotADigest;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        let well_formed = text.len() == 64
            && text
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
        match well_formed {
            true => Ok(Self(text)),
            false => Err(NotADigest(text)),
        }
    }
}

impl From<SourceDigest> for String {
    fn from(digest: SourceDigest) -> Self {
        digest.0
    }
}

impl std::fmt::Display for SourceDigest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Text a person wrote in a decision that is not blank: a reason, or the
/// spelling of the word decided. `K` says which, and so what a blank one is
/// refused with.
///
/// Made only by [`TryFrom<String>`], which refuses blank text (also when it
/// is read from a decisions file), so a decision can never be recorded
/// without one.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NonBlankText<K>(String, PhantomData<K>);

/// Which text a [`NonBlankText`] holds.
pub trait TextKind {
    /// Why a blank one is refused, for a person.
    const BLANK: &'static str;
}

/// A [`NonBlankText`] of kind `K` was blank.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlankText<K>(PhantomData<K>);

impl<K: TextKind> std::fmt::Display for BlankText<K> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(K::BLANK)
    }
}

impl<K: TextKind + std::fmt::Debug> std::error::Error for BlankText<K> {}

impl<K> NonBlankText<K> {
    /// The text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl<K> TryFrom<String> for NonBlankText<K> {
    type Error = BlankText<K>;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        match text.trim().is_empty() {
            true => Err(BlankText(PhantomData)),
            false => Ok(Self(text, PhantomData)),
        }
    }
}

impl<K> From<NonBlankText<K>> for String {
    fn from(text: NonBlankText<K>) -> Self {
        text.0
    }
}

impl<K> std::fmt::Display for NonBlankText<K> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl<K> Serialize for NonBlankText<K> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl<'de, K: TextKind> Deserialize<'de> for NonBlankText<K> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::try_from(String::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}

/// The 1-based line of an utterance's main tier (`*SPK:`) in the bytes it
/// was parsed from: the one key of an utterance in every evidence file.
///
/// Made from a parse by [`UtteranceLines::of`], or read back from an
/// evidence file, where it is a positive integer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct MainTierLine(NonZeroUsize);

impl MainTierLine {
    /// The line number.
    #[must_use]
    pub const fn get(self) -> NonZeroUsize {
        self.0
    }
}

impl std::fmt::Display for MainTierLine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

/// A parsed utterance with no source location: a parser defect (Chatter's
/// parsers locate every main tier), never a property of a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("internal: an utterance of the parse has no source location")]
pub struct UnlocatedUtterance;

/// The main-tier line of every utterance of one parse, in document order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UtteranceLines(Vec<MainTierLine>);

impl UtteranceLines {
    /// THE ONE place an utterance gets its line key: the line of its main
    /// tier's start in `source`, the bytes `document` was parsed from.
    ///
    /// # Errors
    /// [`UnlocatedUtterance`] when an utterance has no source location.
    pub fn of(document: &ChatFile, source: &str) -> Result<Self, UnlocatedUtterance> {
        let index = SourceIndex::new(source);
        document
            .utterances()
            .map(|utterance| match utterance.main.location.span() {
                Some(span) => Ok(MainTierLine(index.position_of(span.start()).line)),
                // The parser-defect arm: no line can be invented for it.
                None => Err(UnlocatedUtterance),
            })
            .collect::<Result<_, _>>()
            .map(Self)
    }

    /// The lines, one per utterance, in document order.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = MainTierLine> + '_ {
        self.0.iter().copied()
    }
}

/// One file's items, bound to the bytes that were judged.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileVetting<T> {
    /// The transcript's path as the writer was given it, for a person; never
    /// a lookup key. A hand-written decisions file may leave it out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// The digest of the bytes judged.
    pub source: SourceDigest,
    /// The items, one per utterance judged, in file order.
    pub items: Vec<T>,
}

/// One file's readings of its unmarked utterances, with the language they
/// are labelled with by default.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnmarkedFile<T> {
    /// The readings.
    #[serde(flatten)]
    pub vetting: FileVetting<T>,
    /// The primary language, which every unmarked utterance claims.
    pub primary: LanguageCode,
}

/// One line of an evidence file, in either direction.
///
/// The writer names its full item types (`chatter-languages` writes
/// `EvidenceRecord<PrecodeVerdict, UnmarkedVerdict, ...>`); a reader names
/// the fields it acts on ([`ReadRecord`]), and serde passes over the rest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EvidenceRecord<Precode, Unmarked, Orders, Shortcuts, File, Summary> {
    /// One file's vetted precodes (`--format precodes`).
    Precodes(FileVetting<Precode>),
    /// One file's readings of its unmarked utterances (`--format unmarked`).
    Unmarked(UnmarkedFile<Unmarked>),
    /// One file's `@Languages` orders compared (`--format orders`); a whole
    /// record, as the writer defines it.
    Orders(Orders),
    /// One file's bare-`@s` words under two orders (`--format shortcuts`);
    /// a whole record, as the writer defines it.
    Shortcuts(Shortcuts),
    /// One file's reading decisions, recorded by a person.
    ReadDecisions(FileVetting<ReadDecision>),
    /// One file's `@Languages` order, decided by a person.
    OrderDecision(OrderDecision),
    /// One file's word-level language decisions, recorded by a person.
    WordDecisions(FileVetting<WordDecision>),
    /// A file the writer could not read, or a whole-file audit.
    File(File),
    /// The run's totals.
    Summary(Summary),
}

/// An evidence record as a reader sees it: the vetted fields, and the
/// records a repair does not read recognized and passed over, so any other
/// line is an error rather than something skipped.
pub type ReadRecord = EvidenceRecord<
    VettedPrecode,
    VettedUnmarked,
    serde::de::IgnoredAny,
    serde::de::IgnoredAny,
    serde::de::IgnoredAny,
    serde::de::IgnoredAny,
>;

/// What one kind of evidence judges per utterance: the items a repair
/// reads.
///
/// Implemented by [`VettedPrecode`], [`ReadDecision`] and
/// [`crate::word_tagging::WordDecisions`] only, so a repair
/// names the kind it reads in its type, `Vettings<VettedPrecode>`, and can
/// never be handed the other kind's items.
pub trait VettedItem: Sized + PartialEq {
    /// The record type that holds this kind, for messages.
    const FORMAT: &'static str;

    /// The utterance this item is about.
    fn line(&self) -> MainTierLine;

    /// This kind's file vetting, if `record` is of this kind.
    fn select(record: ReadRecord) -> Option<FileVetting<Self>>;
}

impl VettedItem for VettedPrecode {
    const FORMAT: &'static str = "precodes";

    fn line(&self) -> MainTierLine {
        self.line
    }

    fn select(record: ReadRecord) -> Option<FileVetting<Self>> {
        match record {
            EvidenceRecord::Precodes(vetting) => Some(vetting),
            EvidenceRecord::Unmarked(_)
            | EvidenceRecord::Orders(_)
            | EvidenceRecord::Shortcuts(_)
            | EvidenceRecord::ReadDecisions(_)
            | EvidenceRecord::OrderDecision(_)
            | EvidenceRecord::WordDecisions(_)
            | EvidenceRecord::File(_)
            | EvidenceRecord::Summary(_) => None,
        }
    }
}

impl VettedItem for ReadDecision {
    const FORMAT: &'static str = "read_decisions";

    fn line(&self) -> MainTierLine {
        self.line
    }

    fn select(record: ReadRecord) -> Option<FileVetting<Self>> {
        match record {
            EvidenceRecord::ReadDecisions(vetting) => Some(vetting),
            EvidenceRecord::Precodes(_)
            | EvidenceRecord::Unmarked(_)
            | EvidenceRecord::Orders(_)
            | EvidenceRecord::Shortcuts(_)
            | EvidenceRecord::OrderDecision(_)
            | EvidenceRecord::WordDecisions(_)
            | EvidenceRecord::File(_)
            | EvidenceRecord::Summary(_) => None,
        }
    }
}

/// One file's items keyed by their utterance's main-tier line, each line
/// once: the one lookup every repair reads.
///
/// Made only by [`Vettings::read`], which refuses two different items at
/// one line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemsByLine<T>(BTreeMap<MainTierLine, T>);

impl<T: VettedItem> ItemsByLine<T> {
    /// Index `items` by line; the first line holding two different items is
    /// the error. An item repeated identically is one item.
    fn of(items: Vec<T>) -> Result<Self, MainTierLine> {
        let mut by_line = BTreeMap::new();
        for item in items {
            match by_line.entry(item.line()) {
                btree_map::Entry::Vacant(slot) => {
                    slot.insert(item);
                }
                btree_map::Entry::Occupied(seen) => {
                    if *seen.get() != item {
                        return Err(*seen.key());
                    }
                }
            }
        }
        Ok(Self(by_line))
    }
}

impl<T> ItemsByLine<T> {
    /// The item at `line`, if any.
    #[must_use]
    pub fn get(&self, line: MainTierLine) -> Option<&T> {
        self.0.get(&line)
    }

    /// Every keyed line, in order.
    pub fn lines(&self) -> impl Iterator<Item = MainTierLine> + '_ {
        self.0.keys().copied()
    }
}

/// The records of one kind from an evidence file, by the digest of the bytes
/// each judged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Vettings<T>(HashMap<SourceDigest, ItemsByLine<T>>);

/// Why an evidence file could not be read.
#[derive(Debug, thiserror::Error)]
pub enum VettingReadError {
    /// A line is not an evidence record.
    #[error("line {line}: not an evidence record: {error}")]
    Record {
        /// Its 1-based line.
        line: usize,
        /// The parse failure.
        error: serde_json::Error,
    },
    /// One record holds two different items for one utterance, so neither
    /// can be trusted.
    #[error("line {line}: two different items for the utterance at line {utterance}")]
    ItemConflict {
        /// The 1-based line of the record.
        line: usize,
        /// The utterance both items name.
        utterance: MainTierLine,
    },
    /// Two records for identical bytes disagree, so neither can be trusted.
    #[error("line {line}: a second, different record for the bytes with digest {digest}")]
    Conflict {
        /// The 1-based line of the second record.
        line: usize,
        /// The digest they share.
        digest: SourceDigest,
    },
    /// No line is a record of the kind asked for: the output of another
    /// format, or of a run that judged nothing. Read as empty, it would
    /// refuse every file as unvetted.
    #[error("no `{format}` records in the file")]
    NoVettings {
        /// The record type of the kind asked for.
        format: &'static str,
    },
}

impl<T: VettedItem> Vettings<T> {
    /// Read every line of `text`, keeping the records of kind `T`, each
    /// file's items indexed by line.
    ///
    /// # Errors
    /// The first line that is not a record or holds two different items for
    /// one utterance, a second record for the same bytes that disagrees with
    /// the first, or a text with no record of kind `T` at all.
    pub fn read(text: &str) -> Result<Self, VettingReadError> {
        read_by_digest(text, T::FORMAT, |record, line| {
            T::select(record)
                .map(|vetting| {
                    ItemsByLine::of(vetting.items)
                        .map(|items| (vetting.source, items))
                        .map_err(|utterance| VettingReadError::ItemConflict { line, utterance })
                })
                .transpose()
        })
        .map(Self)
    }

    /// The items judged on the bytes `source`, if this evidence covers them.
    #[must_use]
    pub fn of(&self, source: &str) -> Option<&ItemsByLine<T>> {
        self.0.get(&SourceDigest::of(source))
    }
}

/// THE ONE reader of an evidence file: every line is a record
/// ([`ReadRecord`]), `select` keeps those of one kind (given the record and
/// its 1-based line) as the digest of the bytes judged and what was judged,
/// and a second record for the same bytes must say the same.
///
/// # Errors
/// The first line that is not a record or that `select` refuses, a second
/// record for the same bytes that disagrees with the first, or a text with
/// no record of the kind (`format`) at all.
pub(crate) fn read_by_digest<V: PartialEq>(
    text: &str,
    format: &'static str,
    mut select: impl FnMut(ReadRecord, usize) -> Result<Option<(SourceDigest, V)>, VettingReadError>,
) -> Result<HashMap<SourceDigest, V>, VettingReadError> {
    let mut by_digest = HashMap::new();
    for (at, json) in text.lines().enumerate() {
        let line = at + 1;
        let record = serde_json::from_str::<ReadRecord>(json)
            .map_err(|error| VettingReadError::Record { line, error })?;
        let Some((digest, judged)) = select(record, line)? else {
            continue;
        };
        match by_digest.entry(digest) {
            hash_map::Entry::Vacant(slot) => {
                slot.insert(judged);
            }
            hash_map::Entry::Occupied(seen) => {
                if *seen.get() != judged {
                    return Err(VettingReadError::Conflict {
                        line,
                        digest: seen.key().clone(),
                    });
                }
            }
        }
    }
    match by_digest.is_empty() {
        true => Err(VettingReadError::NoVettings { format }),
        false => Ok(by_digest),
    }
}

/// A source-bound edit, the main-tier line of each of its utterances and the
/// items judged on its exact bytes, held together: what a vetted repair
/// edits.
///
/// Made only by [`crate::source_edit::SourceBoundEdit::bind`], from an edit
/// whose bytes the evidence covers, so a repair never matches a digest or
/// maps a position to a line itself.
pub struct VettedEdit<'e, T> {
    model: &'e mut ChatFileEdit,
    lines: UtteranceLines,
    items: &'e ItemsByLine<T>,
}

/// Why a source-bound edit could not be bound to its evidence.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Unbound {
    /// The evidence has no record for these exact bytes: never vetted, or
    /// changed since.
    #[error("not in the evidence as it is now (never vetted, or changed since)")]
    NotVetted,
    /// An utterance of the parse has no line: a parser defect.
    #[error(transparent)]
    Unlocated(#[from] UnlocatedUtterance),
}

impl<'e, T> VettedEdit<'e, T> {
    /// Bind; only [`crate::source_edit::SourceBoundEdit::bind`] calls this.
    pub(crate) const fn new(
        model: &'e mut ChatFileEdit,
        lines: UtteranceLines,
        items: &'e ItemsByLine<T>,
    ) -> Self {
        Self {
            model,
            lines,
            items,
        }
    }

    /// Release the parts to the repair engine.
    pub(crate) fn into_parts(self) -> (&'e mut ChatFileEdit, UtteranceLines, &'e ItemsByLine<T>) {
        (self.model, self.lines, self.items)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language_tagging::{Reading, Reason, UnmarkedEvidence};
    use crate::redundant_precode::PrecodeEvidence;
    use crate::test_support::code;

    const SOURCE: &str = "@UTF8\n@Begin\n@End\n";

    fn line(n: usize) -> MainTierLine {
        MainTierLine(NonZeroUsize::new(n).expect("line"))
    }

    /// Guards: an evidence file is read by its record type: the records of the kind asked for
    ///   are kept by the digest of their bytes, keyed by line, with extra fields ignored; the
    ///   other kinds (an `orders` record among them), the file and the summary records are
    ///   skipped; an unknown record, a
    ///   decision whose reason is blank, and two different items for one utterance are errors
    ///   naming their line; and a text with no record of the kind asked for is refused, naming
    ///   the record type.
    /// Kind: wire
    /// Not a type: the records cross a process boundary as JSON lines written by
    ///   `chatter-languages` or by a reader; their shape is admitted here, where they are read.
    /// State: none
    /// Concurrency: none
    #[test]
    fn evidence_lines_are_read_by_record_type() {
        let digest = SourceDigest::of(SOURCE);
        let text = format!(
            "{{\"type\":\"precodes\",\"file\":\"a.cha\",\"source\":\"{digest}\",\
             \"items\":[{{\"line\":6,\"code\":\"spa\",\"evidence\":\"confirmed\",\
             \"role\":\"primary\",\"text\":\"quiero el perro grande\",\"reading\":\"named\",\
             \"confidence\":0.97}}]}}\n\
             {{\"type\":\"unmarked\",\"source\":\"{digest}\",\"primary\":\"spa\",\
             \"items\":[{{\"line\":7,\"evidence\":\"in_force\"}}]}}\n\
             {{\"type\":\"read_decisions\",\"file\":\"a.cha\",\"source\":\"{digest}\",\
             \"items\":[{{\"line\":7,\"decision\":{{\"tag\":\"eng\"}},\
             \"reason\":\"English, answering the English question before it\",\
             \"detector\":{{\"declared\":\"eng\"}},\"text\":\"I want the ball\"}},\
             {{\"line\":8,\"decision\":\"unclear\",\"reason\":\"no in either language\",\
             \"detector\":null}}]}}\n\
             {{\"type\":\"orders\",\"source\":\"{digest}\",\"declared\":[\"spa\"],\
             \"status\":\"abstained\",\"reason\":\"one_detectable_language\"}}\n\
             {{\"type\":\"file\",\"file\":\"b.cha\",\"status\":\"parse_errors\",\"diagnostics\":2}}\n\
             {{\"type\":\"summary\",\"total_files\":2}}\n"
        );
        let precodes = Vettings::<VettedPrecode>::read(&text).expect("precode records");
        let found = precodes.of(SOURCE).expect("vetted bytes");
        assert_eq!(
            found.get(line(6)),
            Some(&VettedPrecode {
                line: line(6),
                code: code("spa"),
                evidence: PrecodeEvidence::Confirmed,
            })
        );
        assert_eq!(found.lines().count(), 1);
        assert!(precodes.of("other bytes").is_none());
        let decisions = Vettings::<ReadDecision>::read(&text).expect("decision records");
        let found = decisions.of(SOURCE).expect("read bytes");
        let reason = |text: &str| Reason::try_from(text.to_owned()).expect("reason");
        assert_eq!(
            found.get(line(7)),
            Some(&ReadDecision {
                line: line(7),
                decision: Reading::Tag(code("eng")),
                reason: reason("English, answering the English question before it"),
                detector: Some(UnmarkedEvidence::Declared(code("eng"))),
            })
        );
        assert_eq!(
            found.get(line(8)),
            Some(&ReadDecision {
                line: line(8),
                decision: Reading::Unclear,
                reason: reason("no in either language"),
                detector: None,
            })
        );
        // A decision with no reason is not a reading decision.
        let unreasoned = format!(
            "{{\"type\":\"read_decisions\",\"source\":\"{digest}\",\"items\":\
             [{{\"line\":7,\"decision\":{{\"tag\":\"eng\"}},\"reason\":\" \",\"detector\":null}}]}}"
        );
        assert!(matches!(
            Vettings::<ReadDecision>::read(&unreasoned),
            Err(VettingReadError::Record { line: 1, .. })
        ));
        // Two different decisions for one utterance: refused where read.
        let conflicting = format!(
            "{{\"type\":\"read_decisions\",\"source\":\"{digest}\",\"items\":[\
             {{\"line\":7,\"decision\":\"keep\",\"reason\":\"German\",\"detector\":null}},\
             {{\"line\":7,\"decision\":\"unclear\",\"reason\":\"mixed\",\"detector\":null}}]}}"
        );
        assert!(matches!(
            Vettings::<ReadDecision>::read(&conflicting),
            Err(VettingReadError::ItemConflict { line: 1, utterance }) if utterance == line(7)
        ));
        assert!(matches!(
            Vettings::<VettedPrecode>::read("{\"type\":\"surprise\"}\n"),
            Err(VettingReadError::Record { line: 1, .. })
        ));
        // Another format's output holds no record of this kind: refused, not
        // read as an empty vetting that would refuse every file.
        assert!(matches!(
            Vettings::<VettedPrecode>::read("{\"type\":\"summary\",\"total_files\":2}\n"),
            Err(VettingReadError::NoVettings { format: "precodes" })
        ));
        let only_precodes = text.lines().next().expect("first record");
        assert!(matches!(
            Vettings::<ReadDecision>::read(only_precodes),
            Err(VettingReadError::NoVettings {
                format: "read_decisions"
            })
        ));
    }

    /// Guards: a digest read back from a vetting file must be 64 lowercase hex digits, and the
    ///   digest of bytes round-trips through its wire form.
    /// Kind: wire
    /// Not a type: the digest crosses a process boundary as text; its shape is checked where it
    ///   is read back.
    /// State: none
    /// Concurrency: none
    #[test]
    fn digests_admit_only_their_own_wire_form() {
        let digest = SourceDigest::of(SOURCE);
        assert_eq!(
            SourceDigest::try_from(String::from(digest.clone())),
            Ok(digest)
        );
        assert!(SourceDigest::try_from("abc".to_owned()).is_err());
        assert!(SourceDigest::try_from("G".repeat(64)).is_err());
    }
}

//! The typed contract between the evidence about a file's language labels
//! and the repairs that act on it.
//!
//! Each evidence file holds one JSON record per transcript; a repair in
//! `chatter` reads the lines back with the same types that wrote them, so no
//! side parses another's JSON by hand. Two kinds exist, each read by one
//! repair:
//!
//! | Written by | Record | Item | Read by |
//! | --- | --- | --- | --- |
//! | `chatter-languages --format precodes` | `precodes` | [`VettedPrecode`] | [`crate::redundant_precode`] |
//! | a person reading each utterance in context | `read_decisions` | [`ReadDecision`] | [`crate::language_tagging`] |
//!
//! (`chatter-languages --format unmarked` writes detector readings of the
//! unmarked utterances; they are candidates for a reader and evidence
//! recorded beside each decision, never a repair's input.)
//!
//! A vetting is bound to the exact bytes it judged by [`SourceDigest`], and
//! a file is looked up by its digest, never by its path: a file edited after
//! it was vetted has no vetting and is refused, and every line number in a
//! vetting refers to the bytes that were judged.
//!
//! ```mermaid
//! flowchart LR
//!     S["source bytes"] -->|"SourceDigest::of"| D["digest"]
//!     L["precode vetting, or read decisions"] --> V["one record per file: digest + items"]
//!     V -->|"Vettings::read, items of one kind"| M{"vetting with this digest?"}
//!     D --> M
//!     M -->|"no"| R["file refused: not vetted"]
//!     M -->|"yes"| E["the repair, per item"]
//! ```

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use serde::{Deserialize, Serialize};

use crate::language_tagging::{DecisionsFile, ReadDecision};
use crate::redundant_precode::{FileVetting, VettedPrecode};

/// The BLAKE3 digest of a transcript's exact bytes, as lowercase hex.
///
/// Made from bytes by [`Self::of`], or read back from a vetting file, where
/// it must be 64 lowercase hex digits; nothing else constructs one.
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

/// One line of an evidence file: `chatter-languages --format precodes`
/// output, or a file of reading decisions.
///
/// Only the per-file vetting records are read; the records for files that
/// could not be read and the run's summary are recognized and skipped, so
/// any other line is an error rather than something passed over.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum VettingRecord {
    /// One file's vetted precodes (`--format precodes`).
    Precodes(FileVetting),
    /// One file's reading decisions on its unmarked utterances.
    ReadDecisions(DecisionsFile),
    /// A file the audit could not read; it has no vetting.
    File {},
    /// The run's totals.
    Summary {},
}

/// What one kind of vetting judges per file: the items a repair reads.
///
/// Implemented by [`VettedPrecode`] and [`ReadDecision`] only, so a repair
/// names the kind it reads in its type, `Vettings<VettedPrecode>`, and can
/// never be handed the other kind's items.
pub trait VettedItem: Sized + PartialEq {
    /// The record type that holds this kind, for messages.
    const FORMAT: &'static str;

    /// This kind's digest and items, if `record` is of this kind.
    fn select(record: VettingRecord) -> Option<(SourceDigest, Vec<Self>)>;
}

impl VettedItem for VettedPrecode {
    const FORMAT: &'static str = "precodes";

    fn select(record: VettingRecord) -> Option<(SourceDigest, Vec<Self>)> {
        match record {
            VettingRecord::Precodes(vetting) => Some((vetting.source, vetting.precodes)),
            VettingRecord::ReadDecisions(_)
            | VettingRecord::File {}
            | VettingRecord::Summary {} => None,
        }
    }
}

impl VettedItem for ReadDecision {
    const FORMAT: &'static str = "read_decisions";

    fn select(record: VettingRecord) -> Option<(SourceDigest, Vec<Self>)> {
        match record {
            VettingRecord::ReadDecisions(file) => Some((file.source, file.decisions)),
            VettingRecord::Precodes(_) | VettingRecord::File {} | VettingRecord::Summary {} => None,
        }
    }
}

/// The records of one kind from an evidence file, by the digest of the bytes
/// each judged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Vettings<T>(HashMap<SourceDigest, Vec<T>>);

/// Why a vetting file could not be read.
#[derive(Debug, thiserror::Error)]
pub enum VettingReadError {
    /// A line is not an evidence record.
    #[error("line {line}: not a vetting record: {error}")]
    Record {
        /// Its 1-based line.
        line: usize,
        /// The parse failure.
        error: serde_json::Error,
    },
    /// Two records for identical bytes disagree, so neither can be trusted.
    #[error("line {line}: a second, different vetting for the bytes with digest {digest}")]
    Conflict {
        /// The 1-based line of the second record.
        line: usize,
        /// The digest they share.
        digest: SourceDigest,
    },
    /// No line is a vetting of the kind asked for: the output of another
    /// format, or of a run that judged nothing. Read as empty, it would
    /// refuse every file as unvetted.
    #[error("no `{format}` records in the file")]
    NoVettings {
        /// The format that writes the kind asked for.
        format: &'static str,
    },
}

impl<T: VettedItem> Vettings<T> {
    /// Read every line of `text`, keeping the records of kind `T`.
    ///
    /// # Errors
    /// The first line that is not a record, a second record for the same
    /// bytes that disagrees with the first, or a text with no vetting of
    /// kind `T` at all.
    pub fn read(text: &str) -> Result<Self, VettingReadError> {
        let mut vettings = HashMap::new();
        for (at, line) in text.lines().enumerate() {
            let record = serde_json::from_str::<VettingRecord>(line).map_err(|error| {
                VettingReadError::Record {
                    line: at + 1,
                    error,
                }
            })?;
            let Some((digest, items)) = T::select(record) else {
                continue;
            };
            match vettings.entry(digest) {
                Entry::Vacant(slot) => {
                    slot.insert(items);
                }
                Entry::Occupied(seen) => {
                    if *seen.get() != items {
                        return Err(VettingReadError::Conflict {
                            line: at + 1,
                            digest: seen.key().clone(),
                        });
                    }
                }
            }
        }
        match vettings.is_empty() {
            true => Err(VettingReadError::NoVettings { format: T::FORMAT }),
            false => Ok(Self(vettings)),
        }
    }

    /// The vetting of the bytes `source`, if this run judged them.
    #[must_use]
    pub fn of(&self, source: &str) -> Option<&[T]> {
        self.0.get(&SourceDigest::of(source)).map(Vec::as_slice)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language_tagging::{Reading, Reason, UnmarkedEvidence};
    use crate::redundant_precode::PrecodeEvidence;
    use crate::test_support::code;
    use std::num::NonZeroUsize;

    const SOURCE: &str = "@UTF8\n@Begin\n@End\n";

    /// Guards: an evidence file is read by its record type: the records of the kind asked for
    ///   are kept by the digest of their bytes with extra fields ignored; the other kind, the
    ///   not-audited and the summary records are skipped; an unknown record, and a decision
    ///   whose reason is blank, are errors naming their line; and a text with no record of the
    ///   kind asked for is refused, naming the record type.
    /// Kind: wire
    /// Not a type: the records cross a process boundary as JSON lines written by
    ///   `chatter-languages` or by a reader; their shape is admitted here, where they are read.
    /// State: none
    /// Concurrency: none
    #[test]
    fn vetting_lines_are_read_by_record_type() {
        let digest = SourceDigest::of(SOURCE);
        let text = format!(
            "{{\"type\":\"precodes\",\"file\":\"a.cha\",\"source\":\"{digest}\",\"unplaced\":0,\
             \"precodes\":[{{\"line\":6,\"code\":\"spa\",\"evidence\":\"confirmed\",\
             \"role\":\"primary\",\"text\":\"quiero el perro grande\",\"reading\":\"named\",\
             \"confidence\":0.97}}]}}\n\
             {{\"type\":\"read_decisions\",\"file\":\"a.cha\",\"source\":\"{digest}\",\
             \"decisions\":[{{\"line\":7,\"decision\":{{\"tag\":\"eng\"}},\
             \"reason\":\"English, answering the English question before it\",\
             \"detector\":{{\"declared\":\"eng\"}},\"text\":\"I want the ball\"}},\
             {{\"line\":8,\"decision\":\"unclear\",\"reason\":\"no in either language\",\
             \"detector\":null}}]}}\n\
             {{\"type\":\"file\",\"file\":\"b.cha\",\"status\":\"parse_errors\",\"diagnostics\":2}}\n\
             {{\"type\":\"summary\",\"total_files\":2}}\n"
        );
        let line = |n| NonZeroUsize::new(n).expect("line");
        let precodes = Vettings::<VettedPrecode>::read(&text).expect("precode records");
        assert_eq!(
            precodes.of(SOURCE),
            Some(
                &[VettedPrecode {
                    line: line(6),
                    code: code("spa"),
                    evidence: PrecodeEvidence::Confirmed,
                }][..]
            )
        );
        assert_eq!(precodes.of("other bytes"), None);
        let decisions = Vettings::<ReadDecision>::read(&text).expect("decision records");
        let reason = |text: &str| Reason::try_from(text.to_owned()).expect("reason");
        assert_eq!(
            decisions.of(SOURCE),
            Some(
                &[
                    ReadDecision {
                        line: line(7),
                        decision: Reading::Tag(code("eng")),
                        reason: reason("English, answering the English question before it"),
                        detector: Some(UnmarkedEvidence::Declared(code("eng"))),
                    },
                    ReadDecision {
                        line: line(8),
                        decision: Reading::Unclear,
                        reason: reason("no in either language"),
                        detector: None,
                    },
                ][..]
            )
        );
        // A decision with no reason is not a reading decision.
        let unreasoned = format!(
            "{{\"type\":\"read_decisions\",\"source\":\"{digest}\",\"decisions\":\
             [{{\"line\":7,\"decision\":{{\"tag\":\"eng\"}},\"reason\":\" \",\"detector\":null}}]}}"
        );
        assert!(matches!(
            Vettings::<ReadDecision>::read(&unreasoned),
            Err(VettingReadError::Record { line: 1, .. })
        ));
        assert!(matches!(
            Vettings::<VettedPrecode>::read("{\"type\":\"surprise\"}\n"),
            Err(VettingReadError::Record { line: 1, .. })
        ));
        // Another format's output holds no vetting of this kind: refused,
        // not read as an empty vetting that would refuse every file.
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

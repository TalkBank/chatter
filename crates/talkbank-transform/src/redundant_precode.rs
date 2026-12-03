//! Remove `[- code]` precodes that name the language already in force, but
//! only where a language detector has vetted the utterance.
//!
//! # The defect, and why it is not removed blindly
//!
//! A precode naming the primary `@Languages` code repeats the language every
//! unmarked utterance is already in (E780). Removing it changes no word's
//! language, so for a CORRECT header the removal is lossless. But a redundant
//! precode is often the trace of a header listed in the wrong order: a file
//! declaring `nld, fra` that marks its Dutch lines `[- nld]` while its
//! unmarked lines are French. There the precode is the one correct label in
//! the line, and the repair is to swap the header
//! ([`crate::primary_language`]), not to delete it. So each removal needs
//! evidence that the utterance really is in the named language.
//!
//! # Two processes, one typed contract
//!
//! The detector (`lingua`) lives in the separate `chatter-languages` binary,
//! which keeps `chatter` small. That binary writes one [`FileVetting`] per
//! file (`chatter-languages --format precodes`); `chatter experimental
//! transform drop-redundant-precodes --vetting FILE` reads them back with the
//! same types, so neither side parses the other's JSON by hand.
//!
//! A vetting is bound to the exact bytes it judged by [`SourceDigest`], and
//! a file is looked up by its digest, never by its path: a file edited after
//! it was vetted has no vetting and is refused, and a precode's line number
//! always refers to the bytes that were judged.
//!
//! ```mermaid
//! flowchart LR
//!     S["source bytes"] -->|"SourceDigest::of"| D["digest"]
//!     L["chatter-languages --format precodes"] --> V["FileVetting: digest + VettedPrecode per precode"]
//!     D --> M{"vetting with this digest?"}
//!     V --> M
//!     M -->|"no"| R["refused: not vetted"]
//!     M -->|"yes"| E["drop_vetted_precodes"]
//!     E -->|"Confirmed"| X["precode removed"]
//!     E -->|"Contradicted / Unjudged / no record"| K["kept and reported"]
//! ```
//!
//! # What is removed
//!
//! A precode is removed only when all of these hold: the model says it names
//! the primary language (the role is decided by
//! [`talkbank_model::model::DeclaredLanguagesRef::member`], the one owner of
//! that question), the vetting has a record at the precode's line naming the
//! same code, and that record's evidence is [`PrecodeEvidence::Confirmed`].
//! The removal itself goes through the shared language writer
//! ([`talkbank_model::model::TierContent::reexpress_utterance_language`]),
//! the same one `primary-language` uses. Every other redundant precode is
//! kept and reported with the reason.
//!
//! Dependent tiers such as `%mor` are not changed. Removing a redundant
//! precode does not change any word's language, so `%mor` stays correct.

use std::num::NonZeroUsize;

use serde::{Deserialize, Serialize};
use talkbank_model::model::{DeclaredRole, LanguageCode, LanguageDeclarationError};
use talkbank_model::{ChatFileEdit, SourceIndex};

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

/// What the detector's reading of a precoded utterance means for its
/// precode: the part of the reading an edit acts on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrecodeEvidence {
    /// The utterance reads confidently as the language the precode names.
    Confirmed,
    /// The utterance reads confidently as another language, declared or not.
    Contradicted,
    /// The utterance could not be judged (too short, not confident, a
    /// language the detector cannot model or separate).
    Unjudged,
}

/// One precode as the detector vetted it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VettedPrecode {
    /// The 1-based line of the `[- code]` token in the vetted bytes.
    pub line: NonZeroUsize,
    /// The code the precode names.
    pub code: LanguageCode,
    /// What the detector's reading means for it.
    pub evidence: PrecodeEvidence,
}

/// One file's vetted precodes, bound to the bytes that were judged.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileVetting {
    /// The digest of the bytes the vetting judged.
    pub source: SourceDigest,
    /// Every precode of the file, in file order.
    pub precodes: Vec<VettedPrecode>,
}

/// One line of `chatter-languages --format precodes` output.
///
/// Only the per-file precode record is read; the records for files that
/// could not be read and the run's summary are recognized and skipped, so
/// any other line is an error rather than something passed over.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum VettingRecord {
    /// One file's vetted precodes.
    Precodes(FileVetting),
    /// A file the audit could not read; it has no vetting.
    File {},
    /// The run's totals.
    Summary {},
}

/// The vettings of a `chatter-languages --format precodes` run, by the
/// digest of the bytes each judged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Vettings(std::collections::HashMap<SourceDigest, Vec<VettedPrecode>>);

/// Why a vetting file could not be read.
#[derive(Debug, thiserror::Error)]
pub enum VettingReadError {
    /// A line is not a record of `chatter-languages --format precodes`.
    #[error("line {line}: not a precode vetting record: {error}")]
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
    /// No line is a file's precode vetting: the output of another format
    /// (`--format json`), or of a run that judged nothing. Read as empty, it
    /// would refuse every file as unvetted.
    #[error("no precode vetting records; write it with chatter-languages --format precodes")]
    NoVettings,
}

impl Vettings {
    /// Read every line of `text`.
    ///
    /// # Errors
    /// The first line that is not a record, a second record for the same
    /// bytes that disagrees with the first, or a text with no vetting at all.
    pub fn read(text: &str) -> Result<Self, VettingReadError> {
        let mut vettings = std::collections::HashMap::new();
        for (at, line) in text.lines().enumerate() {
            let record = serde_json::from_str::<VettingRecord>(line).map_err(|error| {
                VettingReadError::Record {
                    line: at + 1,
                    error,
                }
            })?;
            let vetting = match record {
                VettingRecord::Precodes(vetting) => vetting,
                VettingRecord::File {} | VettingRecord::Summary {} => continue,
            };
            match vettings.entry(vetting.source) {
                std::collections::hash_map::Entry::Vacant(slot) => {
                    slot.insert(vetting.precodes);
                }
                std::collections::hash_map::Entry::Occupied(seen) => {
                    if *seen.get() != vetting.precodes {
                        return Err(VettingReadError::Conflict {
                            line: at + 1,
                            digest: seen.key().clone(),
                        });
                    }
                }
            }
        }
        match vettings.is_empty() {
            true => Err(VettingReadError::NoVettings),
            false => Ok(Self(vettings)),
        }
    }

    /// The vetting of the bytes `source`, if this run judged them.
    #[must_use]
    pub fn of(&self, source: &str) -> Option<&[VettedPrecode]> {
        self.0.get(&SourceDigest::of(source)).map(Vec::as_slice)
    }
}

/// Why a redundant precode was kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeptReason {
    /// The detector read its utterance as another language.
    Contradicted,
    /// The detector could not judge its utterance.
    Unjudged,
    /// The vetting has no record for it (a vetting made by another version
    /// of the audit, or one that skipped this precode).
    NotVetted,
}

/// A redundant precode left in place, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptPrecode {
    /// Its 1-based line.
    pub line: NonZeroUsize,
    /// The code it names (the primary language).
    pub code: LanguageCode,
    /// Why it stays.
    pub reason: KeptReason,
}

/// A redundant precode removed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemovedPrecode {
    /// Its 1-based line.
    pub line: NonZeroUsize,
    /// The code it named (the primary language).
    pub code: LanguageCode,
}

/// What [`drop_vetted_precodes`] did to one file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DropOutcome {
    /// The redundant precodes removed, in file order.
    pub removed: Vec<RemovedPrecode>,
    /// The redundant precodes kept, in file order.
    pub kept: Vec<KeptPrecode>,
}

/// Why no precode of a file could be removed. The caller writes nothing.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DropRefusal {
    /// The file has no single usable `@Languages` declaration, so no precode
    /// can be called redundant.
    #[error(transparent)]
    Declaration(#[from] LanguageDeclarationError),
    /// A precode the model holds has no source position, so it cannot be
    /// matched to the vetting's line. A parsed file places every precode.
    #[error("a precode has no source position")]
    Unplaced,
    /// Internal: the shared language writer kept a precode the role owner
    /// called redundant, at this line. A defect, never a property of a file.
    #[error("internal: the language writer kept the redundant precode at line {0}")]
    WriterDisagreed(NonZeroUsize),
}

/// Remove the redundant precodes of `file` that `vetted` confirms.
///
/// `source` is the exact text `file` was parsed from, unedited, so precode
/// positions map to the vetting's lines; the caller has already matched
/// `vetted` to it by [`SourceDigest`].
///
/// # Errors
///
/// A file with no usable declaration is refused before any edit. A precode
/// with no source position ([`DropRefusal::Unplaced`]) and
/// [`DropRefusal::WriterDisagreed`] (an internal defect) are found mid-walk;
/// the model may then be partly edited, and the caller must not write it.
pub fn drop_vetted_precodes(
    file: &mut ChatFileEdit,
    source: &str,
    vetted: &[VettedPrecode],
) -> Result<DropOutcome, DropRefusal> {
    let index = SourceIndex::new(source);
    // Owned, so the declaration can be read while utterances are edited.
    let declaration = file.document().language_declaration()?.to_owned();
    let declaration = declaration.as_ref();

    let mut outcome = DropOutcome {
        removed: Vec::new(),
        kept: Vec::new(),
    };
    // One walk: each utterance is decided and, if confirmed, edited in place,
    // so no decision can be paired with the wrong utterance.
    for utterance in file.document_mut().utterances_mut() {
        match decide(utterance, declaration, &index, vetted)? {
            Decision::NoRedundantPrecode => {}
            Decision::Keep(kept) => outcome.kept.push(kept),
            Decision::Remove(removed) => {
                // The shared writer removes a precode naming the language in
                // force; that is exactly the precode this decision found.
                // `edit_tiers` is reached only here, so an utterance left
                // alone keeps its edit metadata.
                match utterance
                    .edit_tiers()
                    .main
                    .content
                    .reexpress_utterance_language(declaration)
                {
                    talkbank_model::model::PrecodeReexpression::Removed => {
                        outcome.removed.push(removed);
                    }
                    // The writer and the decision both ask the declaration's
                    // one role owner, so this is a defect, reported as such;
                    // the caller writes nothing for a refused file.
                    talkbank_model::model::PrecodeReexpression::Absent
                    | talkbank_model::model::PrecodeReexpression::Kept
                    | talkbank_model::model::PrecodeReexpression::Undeclared => {
                        return Err(DropRefusal::WriterDisagreed(removed.line));
                    }
                }
            }
        }
    }
    Ok(outcome)
}

/// Decide one utterance's precode from its role in `declaration` and the
/// vetting's record for its line and code.
fn decide(
    utterance: &talkbank_model::model::Utterance,
    declaration: talkbank_model::model::DeclaredLanguagesRef<'_>,
    index: &SourceIndex,
    vetted: &[VettedPrecode],
) -> Result<Decision, DropRefusal> {
    let Some(precode) = &utterance.main.content.language_code else {
        return Ok(Decision::NoRedundantPrecode);
    };
    let role = declaration
        .member(&precode.code)
        .map(talkbank_model::model::DeclaredLanguage::role);
    match role {
        Some(DeclaredRole::Primary) => {}
        Some(DeclaredRole::Secondary | DeclaredRole::Further) | None => {
            return Ok(Decision::NoRedundantPrecode);
        }
    }
    let line = precode
        .location
        .span()
        .map(|span| index.position_of(span.start()).line)
        .ok_or(DropRefusal::Unplaced)?;
    let record = vetted
        .iter()
        .find(|record| record.line == line && record.code == precode.code);
    let code = precode.code.clone();
    let kept = |reason| {
        Decision::Keep(KeptPrecode {
            line,
            code: code.clone(),
            reason,
        })
    };
    Ok(match record.map(|record| record.evidence) {
        Some(PrecodeEvidence::Confirmed) => Decision::Remove(RemovedPrecode {
            line,
            code: code.clone(),
        }),
        Some(PrecodeEvidence::Contradicted) => kept(KeptReason::Contradicted),
        Some(PrecodeEvidence::Unjudged) => kept(KeptReason::Unjudged),
        None => kept(KeptReason::NotVetted),
    })
}

/// What happens to one utterance's precode.
enum Decision {
    /// It has none, or one that switches languages: not this transform's.
    NoRedundantPrecode,
    /// A redundant precode the vetting confirms: removed.
    Remove(RemovedPrecode),
    /// A redundant precode left in place.
    Keep(KeptPrecode),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{code, parse, render};

    // Test state redundant-precode-embedded-bytes: authored CHAT bytes embedded in the test are
    // parsed by the native Tree-sitter parser into an owned editable model; nothing touches disk.

    // Test concurrency redundant-precode-owned-models: every test parses its own copy of
    // immutable embedded bytes and owns the resulting model; nothing is shared.

    const SOURCE: &str = "@UTF8\n@Begin\n@Languages:\tspa, eng\n\
        @Participants:\tCHI Target_Child\n@ID:\tspa|test|CHI|||||Target_Child|||\n\
        *CHI:\t[- spa] quiero el perro grande .\n\
        *CHI:\t[- spa] I want the big dog .\n\
        *CHI:\t[- spa] no .\n\
        *CHI:\t[- spa] dame la pelota roja .\n\
        *CHI:\t[- eng] I want the ball .\n@End\n";

    fn vetted(line: usize, evidence: PrecodeEvidence) -> VettedPrecode {
        VettedPrecode {
            line: NonZeroUsize::new(line).expect("line"),
            code: code("spa"),
            evidence,
        }
    }

    /// Guards: only redundant precodes whose vetting says Confirmed are removed; one read as
    ///   another language, one too short to judge and one with no record stay and are reported
    ///   with that reason; the switching `[- eng]` precode is never touched.
    /// Kind: policy
    /// Not a type: which precode the detector confirmed is evidence from another process,
    ///   matched to the model by line and code at run time; the evidence enum is typed, the
    ///   pairing of a record with a precode is the rule under test.
    /// State: [redundant-precode-embedded-bytes]
    /// Concurrency: [redundant-precode-owned-models]
    #[test]
    fn removes_only_confirmed_redundant_precodes() {
        let mut file = parse(SOURCE);
        let records = [
            vetted(6, PrecodeEvidence::Confirmed),
            vetted(7, PrecodeEvidence::Contradicted),
            vetted(8, PrecodeEvidence::Unjudged),
        ];
        let outcome = drop_vetted_precodes(&mut file, SOURCE, &records).expect("declared");
        let line = |n| NonZeroUsize::new(n).expect("line");
        assert_eq!(
            outcome.removed,
            vec![RemovedPrecode {
                line: line(6),
                code: code("spa")
            }]
        );
        let kept: Vec<_> = outcome
            .kept
            .iter()
            .map(|kept| (kept.line.get(), kept.reason))
            .collect();
        assert_eq!(
            kept,
            vec![
                (7, KeptReason::Contradicted),
                (8, KeptReason::Unjudged),
                (9, KeptReason::NotVetted)
            ]
        );
        let out = render(&file);
        assert!(out.contains("*CHI:\tquiero el perro grande .\n"), "{out}");
        assert!(
            out.contains("*CHI:\t[- spa] I want the big dog .\n"),
            "{out}"
        );
        assert!(out.contains("*CHI:\t[- eng] I want the ball .\n"), "{out}");
    }

    /// Guards: a record naming another code at a redundant precode's line does not confirm it.
    /// Kind: policy
    /// Not a type: the record and the precode meet only by line and code at run time.
    /// State: [redundant-precode-embedded-bytes]
    /// Concurrency: [redundant-precode-owned-models]
    #[test]
    fn a_record_for_another_code_does_not_confirm() {
        let mut file = parse(SOURCE);
        let records = [VettedPrecode {
            line: NonZeroUsize::new(6).expect("line"),
            code: code("eng"),
            evidence: PrecodeEvidence::Confirmed,
        }];
        let outcome = drop_vetted_precodes(&mut file, SOURCE, &records).expect("declared");
        assert!(outcome.removed.is_empty());
        assert_eq!(outcome.kept.len(), 4);
    }

    /// Guards: a vetting file is read by its record type: a precode record is kept by the digest
    ///   of its bytes with the reading's extra fields ignored, the not-audited and summary records
    ///   are skipped, an unknown record is an error naming its line, and a text with no precode
    ///   record at all is refused.
    /// Kind: wire
    /// Not a type: the records cross a process boundary as JSON lines written by
    ///   `chatter-languages`; their shape is admitted here, where they are read back.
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
             {{\"type\":\"file\",\"file\":\"b.cha\",\"status\":\"parse_errors\",\"diagnostics\":2}}\n\
             {{\"type\":\"summary\",\"total_files\":2}}\n"
        );
        let vettings = Vettings::read(&text).expect("three known records");
        assert_eq!(
            vettings.of(SOURCE),
            Some(&[vetted(6, PrecodeEvidence::Confirmed)][..])
        );
        assert_eq!(vettings.of("other bytes"), None);
        assert!(matches!(
            Vettings::read("{\"type\":\"surprise\"}\n"),
            Err(VettingReadError::Record { line: 1, .. })
        ));
        // Another format's output holds no vetting: refused, not read as an
        // empty vetting that would refuse every file.
        assert!(matches!(
            Vettings::read("{\"type\":\"summary\",\"total_files\":2}\n"),
            Err(VettingReadError::NoVettings)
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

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
//! # Evidence from another process
//!
//! The detector lives in `chatter-languages`; its per-precode verdicts
//! (`--format precodes`) arrive as [`VettedPrecode`] items, read and matched
//! to the file by the digest of its bytes through the shared contract in
//! [`crate::language_vetting`].
//!
//! ```mermaid
//! flowchart LR
//!     V["Vettings of VettedPrecode, matched by digest"] --> E["drop_vetted_precodes"]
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

use crate::language_vetting::SourceDigest;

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
}

//! Remove `[- code]` precodes that name the language already in force, but
//! only where a language detector has vetted the utterance.
//!
//! # The defect, and why it is not removed blindly
//!
//! A precode naming the primary `@Languages` code repeats the language every
//! unmarked utterance is already in (W780). Removing it changes no word's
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
//! (`--format precodes`) arrive as [`VettedPrecode`] items, read, keyed by
//! main-tier line and matched to the file by the digest of its bytes through
//! the shared contract in [`crate::language_vetting`]. The walk, the lookup
//! and the report of unmatched items are the shared engine's
//! ([`crate::vetted_repair`]); this module is only the per-utterance
//! decision.
//!
//! ```mermaid
//! flowchart LR
//!     P["utterance's precode"] -->|"member: InForce"| J{"item at the line"}
//!     P -->|"member: Switch, or undeclared"| S["passed: not redundant"]
//!     J -->|"Confirmed, same code"| X["RemovalLicence: precode removed"]
//!     J -->|"Contradicted / Unjudged / another code / none"| K["kept and reported"]
//! ```
//!
//! # What is removed
//!
//! A precode is removed only when all of these hold: the model's role owner
//! ([`talkbank_model::model::DeclaredLanguagesRef::member`]) proves it names
//! the primary language ([`talkbank_model::model::InForceLanguage`]), the
//! evidence has an item at the utterance's line naming the same code, and
//! that item's evidence is [`PrecodeEvidence::Confirmed`]. The removal
//! itself is the language writer that takes that proof
//! ([`talkbank_model::model::TierContent::write_in_force_language`]), so it
//! cannot disagree with the decision. Every other redundant precode is kept
//! and reported with the reason.
//!
//! Dependent tiers such as `%mor` are not changed. Removing a redundant
//! precode does not change any word's language, so `%mor` stays correct.

use serde::{Deserialize, Serialize};
use talkbank_model::model::{
    DeclaredLanguage, DeclaredLanguagesRef, InForceLanguage, LanguageCode, Utterance,
};

use crate::language_vetting::MainTierLine;
use crate::vetted_repair::{Judgement, Scope, Unevidenced, VettedRepair};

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
    /// The main-tier line of the precoded utterance in the vetted bytes.
    pub line: MainTierLine,
    /// The code the precode names.
    pub code: LanguageCode,
    /// What the detector's reading means for it.
    pub evidence: PrecodeEvidence,
}

/// Why a redundant precode was kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeptReason {
    /// The detector read its utterance as another language.
    Contradicted,
    /// The detector could not judge its utterance.
    Unjudged,
    /// The vetting has no item for its utterance (a vetting made by another
    /// version of the audit, or one that skipped this precode).
    NotVetted,
    /// The vetting's item at its line names another code: evidence about a
    /// different precode, which confirms nothing about this one.
    OtherCode(LanguageCode),
}

/// A redundant precode left in place, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptPrecode {
    /// The code it names (the primary language).
    pub code: LanguageCode,
    /// Why it stays.
    pub reason: KeptReason,
}

/// A redundant precode removed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemovedPrecode {
    /// The code it named (the primary language).
    pub code: LanguageCode,
}

/// The repair: remove each redundant precode the vetting confirms.
#[derive(Clone, Copy, Debug, Default)]
pub struct DropRedundantPrecodes;

/// A redundant precode found by [`DropRedundantPrecodes::scope`]: the
/// proof that it names the language in force.
pub struct RedundantPrecode<'d> {
    language: InForceLanguage<'d>,
}

impl RedundantPrecode<'_> {
    /// The precode kept, for `reason`.
    fn kept(&self, reason: KeptReason) -> KeptPrecode {
        KeptPrecode {
            code: self.language.code().clone(),
            reason,
        }
    }
}

/// Permission to remove one redundant precode, made only by
/// [`DropRedundantPrecodes::judge`] from a confirming item. It carries the
/// proof the writer takes.
pub struct RemovalLicence<'d> {
    language: InForceLanguage<'d>,
}

impl VettedRepair for DropRedundantPrecodes {
    type Item = VettedPrecode;
    type Judged<'d, 'u> = RedundantPrecode<'d>;
    type Licence<'d> = RemovalLicence<'d>;
    type Changed = RemovedPrecode;
    type Left = KeptPrecode;

    fn scope<'d>(
        &self,
        utterance: &Utterance,
        declaration: DeclaredLanguagesRef<'d>,
    ) -> Scope<RedundantPrecode<'d>> {
        let Some(precode) = &utterance.main.content.language_code else {
            return Scope::Outside;
        };
        match declaration.member(&precode.code) {
            Some(DeclaredLanguage::InForce(language)) => {
                Scope::Judged(RedundantPrecode { language })
            }
            // A switching or undeclared precode is not redundant: its item,
            // if any, is evidence the audit gave for every precode.
            Some(DeclaredLanguage::Switch(_)) | None => Scope::Passed,
        }
    }

    fn unevidenced(&self) -> Unevidenced<Self> {
        Unevidenced::Left(|redundant| redundant.kept(KeptReason::NotVetted))
    }

    fn judge<'d, 'u>(
        &self,
        judged: Self::Judged<'d, 'u>,
        item: &VettedPrecode,
    ) -> Judgement<Self::Licence<'d>, Self::Left> {
        if item.code != *judged.language.code() {
            return Judgement::Leave(judged.kept(KeptReason::OtherCode(item.code.clone())));
        }
        match item.evidence {
            PrecodeEvidence::Confirmed => Judgement::Apply(RemovalLicence {
                language: judged.language,
            }),
            PrecodeEvidence::Contradicted => {
                Judgement::Leave(judged.kept(KeptReason::Contradicted))
            }
            PrecodeEvidence::Unjudged => Judgement::Leave(judged.kept(KeptReason::Unjudged)),
        }
    }

    fn apply(&self, licence: RemovalLicence<'_>, utterance: &mut Utterance) -> RemovedPrecode {
        utterance
            .edit_tiers()
            .main
            .content
            .write_in_force_language(licence.language);
        RemovedPrecode {
            code: licence.language.code().clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{code, run_repair};
    use crate::vetted_repair::Spot;

    // Test state redundant-precode-embedded-bytes: authored CHAT bytes embedded in the test are
    // parsed by the native Tree-sitter parser and bound, through a source-bound edit, to an
    // evidence text the test writes; nothing touches disk.

    const SOURCE: &str = "@UTF8\n@Begin\n@Languages:\tspa, eng\n\
        @Participants:\tCHI Target_Child\n@ID:\tspa|test|CHI|||||Target_Child|||\n\
        *CHI:\t[- spa] quiero el perro grande .\n\
        *CHI:\t[- spa] I want the big dog .\n\
        *CHI:\t[- spa] no .\n\
        *CHI:\t[- spa] dame la pelota roja .\n\
        *CHI:\t[- eng] I want the ball .\n\
        *CHI:\tsin marca .\n@End\n";

    /// Guards: only redundant precodes whose vetting says Confirmed for the same code are
    ///   removed; one read as another language, one too short to judge, one with an item for
    ///   another code and one with no item stay and are reported with that reason; the
    ///   switching `[- eng]` precode is never touched and its item is taken silently; an item at
    ///   an unmarked utterance's line is reported unmatched.
    /// Kind: policy
    /// Not a type: which precode the detector confirmed is evidence from another process,
    ///   matched to the model by line at run time; the evidence enum and the removal licence are
    ///   typed, the pairing of an item with a precode is the rule under test.
    /// State: [redundant-precode-embedded-bytes]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn removes_only_confirmed_redundant_precodes() {
        let item = |line: usize, code: &str, evidence: &str| {
            format!("{{\"line\":{line},\"code\":\"{code}\",\"evidence\":\"{evidence}\"}}")
        };
        let items = [
            item(6, "spa", "confirmed"),
            item(7, "spa", "contradicted"),
            item(8, "eng", "confirmed"),
            item(10, "eng", "confirmed"),
            item(11, "spa", "confirmed"),
        ];
        let (outcome, out) = run_repair(&DropRedundantPrecodes, SOURCE, "precodes", &items);
        let line = |n| crate::test_support::line(n);
        assert_eq!(
            outcome.changed,
            vec![Spot {
                line: line(6),
                what: RemovedPrecode { code: code("spa") }
            }]
        );
        let kept: Vec<_> = outcome
            .left
            .iter()
            .map(|kept| (kept.line.get().get(), kept.what.reason.clone()))
            .collect();
        assert_eq!(
            kept,
            vec![
                (7, KeptReason::Contradicted),
                (8, KeptReason::OtherCode(code("eng"))),
                (9, KeptReason::NotVetted)
            ]
        );
        assert_eq!(outcome.unmatched, vec![line(11)]);
        assert!(out.contains("*CHI:\tquiero el perro grande .\n"), "{out}");
        assert!(
            out.contains("*CHI:\t[- spa] I want the big dog .\n"),
            "{out}"
        );
        assert!(out.contains("*CHI:\t[- eng] I want the ball .\n"), "{out}");
    }
}

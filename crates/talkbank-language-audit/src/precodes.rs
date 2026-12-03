//! Check 4, on request: what is each `[- code]` precoded utterance in?
//!
//! The three file checks answer whether a file's labels hold overall. This
//! one answers per precode, which is what a repair needs: a precode naming
//! the primary language (E780) is removable only where its utterance really
//! is in that language, and is often the one correct label in a file whose
//! `@Languages` order is reversed.
//!
//! Each precoded utterance's governed words (not those under their own `@s`
//! or a span) are read twice:
//!
//! 1. by the open detector over every enabled language: a confident language
//!    outside the declaration's families is [`PrecodeReading::Undeclared`];
//! 2. otherwise by the file's detector over its declared languages: the
//!    named language at [`PRECODE_CONFIDENCE`] or more is
//!    [`PrecodeReading::Named`], another declared language at that level is
//!    [`PrecodeReading::OtherDeclared`], anything weaker is
//!    [`PrecodeReading::NotConfident`] with the language it leans to.
//!    A file whose declaration gives the detector only one language (one
//!    code, or several it reads as one, such as `zho` and `yue`) gives that
//!    detector nothing to choose between (it would confirm any text), so
//!    there the open detector's leading family decides instead, at the same
//!    confidence, mapped through the same plan (so Han text in a `zho, yue`
//!    file is undecidable unless the Cantonese rule decides it).
//!
//! An utterance that cannot be read at all (too short, a language the
//! detector does not model or cannot separate) is
//! [`PrecodeReading::NotJudged`] with the reason. Every precode gets exactly
//! one reading; none is dropped.
//!
//! The result is a [`PrecodeVetting`], bound to the judged bytes by their
//! digest. Its records carry the
//! [`talkbank_transform::redundant_precode::VettedPrecode`] fields flattened
//! in, so `chatter experimental transform drop-redundant-precodes` reads the
//! same JSON back with its own types.

use serde::Serialize;
use talkbank_transform::redundant_precode::{PrecodeEvidence, SourceDigest, VettedPrecode};

use super::detectable::{Detectable, coverage};
use super::detector::{Confidence, DetectorFamily, LanguageDetector};
use super::findings::RunAbstention;
use super::plan::{Detected, FilePlan};
use super::policy::{MIN_RUN_LETTERS, UNDECLARED_CONFIDENCE, leading_family};
use super::runs::{PrecodeRole, PrecodedUtterance, TranscriptRuns};
use super::text::Refusal;

/// Confidence a precoded utterance's reading needs, for the named language
/// or for another declared one.
///
/// 0.9, the same bar as overruling a mark ([`super::TAG_MISMATCH_CONFIDENCE`]):
/// confirming a precode licenses deleting it, which is as strong a claim as
/// calling it wrong, and one utterance is the whole evidence.
pub const PRECODE_CONFIDENCE: Confidence = Confidence::threshold(0.9);

/// What the detectors make of one precoded utterance.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "reading", rename_all = "snake_case")]
pub enum PrecodeReading {
    /// Confidently the language the precode names.
    Named {
        /// The file detector's confidence.
        confidence: Confidence,
    },
    /// Confidently another declared language (or one of several the
    /// detector cannot separate, none of them the named one).
    OtherDeclared {
        /// What it reads as.
        detected: Detected,
        /// The file detector's confidence.
        confidence: Confidence,
    },
    /// Confidently a language the file does not declare (open detector).
    Undeclared {
        /// The language, named by its family's best-scored member.
        detected: Detectable,
        /// The family's summed confidence.
        confidence: Confidence,
    },
    /// Read, but below [`PRECODE_CONFIDENCE`].
    NotConfident {
        /// The declared language it leans to.
        leaning: Detected,
        /// The file detector's confidence in it.
        confidence: Confidence,
    },
    /// Not read.
    NotJudged {
        /// Why.
        reason: RunAbstention,
    },
}

impl PrecodeReading {
    /// What this reading means for the precode: the part an edit acts on.
    #[must_use]
    pub const fn evidence(&self) -> PrecodeEvidence {
        match self {
            Self::Named { .. } => PrecodeEvidence::Confirmed,
            Self::OtherDeclared { .. } | Self::Undeclared { .. } => PrecodeEvidence::Contradicted,
            Self::NotConfident { .. } | Self::NotJudged { .. } => PrecodeEvidence::Unjudged,
        }
    }
}

/// One precode, its utterance's text, and the reading.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PrecodeVerdict {
    /// Line, code and evidence: the fields the transform reads back. The
    /// evidence is computed from `reading` when the verdict is made.
    #[serde(flatten)]
    pub vetted: VettedPrecode,
    /// The code's role in `@Languages`; `primary` is E780.
    pub role: PrecodeRole,
    /// The governed words as the detector read them.
    pub text: String,
    /// The reading.
    #[serde(flatten)]
    pub reading: PrecodeReading,
}

impl PrecodeVerdict {
    fn of(utterance: &PrecodedUtterance, reading: PrecodeReading) -> Self {
        Self {
            vetted: VettedPrecode {
                line: utterance.line,
                code: utterance.code.clone(),
                evidence: reading.evidence(),
            },
            role: utterance.role,
            text: utterance.text.as_str().to_owned(),
            reading,
        }
    }
}

/// Every precode of one file, read, and bound to the bytes judged.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PrecodeVetting {
    /// The digest of the judged bytes.
    pub source: SourceDigest,
    /// One verdict per placed precode, in file order.
    pub precodes: Vec<PrecodeVerdict>,
    /// Precodes with no source position, which no verdict can name.
    pub unplaced: usize,
}

/// Which detector decides a file's precoded utterances, chosen once per
/// file from the languages its declaration gives the detector.
enum Reader<'d> {
    /// One detector language (which may stand for several declared codes,
    /// `zho` and `yue`): a detector with one candidate would confirm any
    /// text, so the open detector's leading family decides, mapped back
    /// through the plan like any detection.
    Open(Detectable),
    /// Two or more: the file's detector chooses among them.
    Among(Box<dyn LanguageDetector + 'd>),
}

/// Read every precode of `runs`, from a file whose bytes have `source`.
pub(super) fn vet(
    runs: TranscriptRuns,
    source: SourceDigest,
    detectors: &dyn DetectorFamily,
) -> PrecodeVetting {
    let TranscriptRuns {
        declared,
        precoded,
        unplaced_precodes,
        ..
    } = runs;
    let plan = FilePlan::of(declared);
    let reader = plan.candidates().map(|candidates| {
        let mut languages = candidates.iter();
        match (languages.next(), languages.next()) {
            (Some(only), None) => Reader::Open(only),
            _ => Reader::Among(detectors.among(&candidates)),
        }
    });
    let precodes = precoded
        .iter()
        .map(|utterance| {
            let reading = match &reader {
                Some(reader) => read(&plan, reader, detectors.open(), utterance),
                // The declaration names no language the detector models, so
                // no label can be judged: a code the detector models is not
                // among the declared ones it models, any other is
                // unsupported.
                None => PrecodeReading::NotJudged {
                    reason: match coverage(&utterance.code).detectable() {
                        Some(_) => RunAbstention::NotDeclared,
                        None => RunAbstention::Unsupported,
                    },
                },
            };
            PrecodeVerdict::of(utterance, reading)
        })
        .collect();
    PrecodeVetting {
        source,
        precodes,
        unplaced: unplaced_precodes,
    }
}

/// Read one precoded utterance.
fn read(
    plan: &FilePlan,
    reader: &Reader<'_>,
    open: &dyn LanguageDetector,
    utterance: &PrecodedUtterance,
) -> PrecodeReading {
    let not_judged = |reason| PrecodeReading::NotJudged { reason };
    if let Err(reason) = plan.admit_label(&utterance.code) {
        return not_judged(reason);
    }
    let text = match utterance.text.judgeable(MIN_RUN_LETTERS, plan.scripts()) {
        Ok(text) => text,
        Err(Refusal::TooShort(_)) => return not_judged(RunAbstention::TooShort),
        Err(Refusal::Romanized(_)) => return not_judged(RunAbstention::Romanized),
    };
    // 1. The open detector: a confident undeclared family overrides.
    let open_leader = match open.scores(&text) {
        Ok(Some(scores)) => Some(leading_family(&scores, text.letters())),
        // Nothing scored: the file detector below may still read it.
        Ok(None) => None,
        Err(_) => return not_judged(RunAbstention::DetectorFault),
    };
    if let Some((detected, confidence)) = open_leader
        && !plan.declares_kin_of(detected)
        && confidence.reaches(UNDECLARED_CONFIDENCE)
    {
        return PrecodeReading::Undeclared {
            detected,
            confidence,
        };
    }
    // 2. What the deciding detector reads, as this file's declaration means it.
    let (detected, confidence) = match reader {
        Reader::Open(only) => match open_leader {
            // A declared family is the one declared detector language.
            Some((leader, confidence)) => match plan.declares_kin_of(leader) {
                true => (plan.interpret(*only, text.as_str()), confidence),
                false => (Detected::Outside(leader), confidence),
            },
            None => return not_judged(RunAbstention::NoDetection),
        },
        Reader::Among(among) => match among.scores(&text) {
            Ok(Some(scores)) => {
                let best = scores.best();
                (
                    plan.interpret(best.language.as_read_in(text.letters()), text.as_str()),
                    best.confidence,
                )
            }
            Ok(None) => return not_judged(RunAbstention::NoDetection),
            Err(_) => return not_judged(RunAbstention::DetectorFault),
        },
    };
    let named = match &detected {
        Detected::Language(code) => *code == utterance.code,
        Detected::OneOf(languages) if languages.contains(&utterance.code) => {
            return not_judged(RunAbstention::Undecidable);
        }
        Detected::OneOf(_) | Detected::Outside(_) => false,
    };
    match (confidence.reaches(PRECODE_CONFIDENCE), named) {
        (true, true) => PrecodeReading::Named { confidence },
        (true, false) => PrecodeReading::OtherDeclared {
            detected,
            confidence,
        },
        (false, _) => PrecodeReading::NotConfident {
            leaning: detected,
            confidence,
        },
    }
}

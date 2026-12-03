//! Check 4, on request: what is each utterance in, against the language it
//! is labelled with?
//!
//! The three file checks answer whether a file's labels hold overall. This
//! one answers per utterance, which is what a repair needs. Two readings
//! share one reading function ([`read`]) and one result type
//! ([`LabelReading`]); they differ only in which label is read:
//!
//! - per precode (`--format precodes`, [`vet_precodes`]): each `[- code]`
//!   precoded utterance against the code it names. A precode naming the
//!   primary language (E780) is removable only where its utterance really
//!   is in that language, and is often the one correct label in a file whose
//!   `@Languages` order is reversed.
//! - per unmarked utterance (`--format unmarked`, [`vet_unmarked`]): each
//!   utterance with no precode against the primary language it claims, by
//!   default, to be in. An unmarked utterance confidently in another
//!   declared language is one a repair can tag with that language.
//!
//! The governed words (those in the utterance's own language, not those
//! under their own `@s` or a span) are read twice:
//!
//! 1. by the open detector over every enabled language: a confident language
//!    outside the declaration's families is [`LabelReading::Undeclared`];
//! 2. otherwise by the file's detector over its declared languages: the
//!    labelled language at [`READING_CONFIDENCE`] or more is
//!    [`LabelReading::Named`], another declared language at that level is
//!    [`LabelReading::OtherDeclared`], anything weaker is
//!    [`LabelReading::NotConfident`] with the language it leans to.
//!    A file whose declaration gives the detector only one language (one
//!    code, or several it reads as one, such as `zho` and `yue`) gives that
//!    detector nothing to choose between (it would confirm any text), so
//!    there the open detector's leading family decides instead, at the same
//!    confidence, mapped through the same plan (so Han text in a `zho, yue`
//!    file is undecidable unless the Cantonese rule decides it).
//!
//! An utterance that cannot be read at all (too short, a language the
//! detector does not model or cannot separate) is
//! [`LabelReading::NotJudged`] with the reason. Every utterance read gets
//! exactly one reading; none is dropped.
//!
//! The results are a [`PrecodeVetting`] and an [`UnmarkedVetting`], each
//! bound to the judged bytes by their digest. Their records carry the
//! [`VettedPrecode`] and [`VettedUnmarked`] fields flattened in, so the
//! repairs in `chatter` (`drop-redundant-precodes`, `tag-languages`) read the
//! same JSON back with their own types.

use serde::Serialize;
use talkbank_model::model::LanguageCode;
use talkbank_transform::language_tagging::{UnmarkedEvidence, VettedUnmarked};
use talkbank_transform::language_vetting::SourceDigest;
use talkbank_transform::redundant_precode::{PrecodeEvidence, VettedPrecode};

use super::detectable::{Detectable, coverage};
use super::detector::{Confidence, DetectorFamily, LanguageDetector};
use super::findings::RunAbstention;
use super::plan::{Detected, FilePlan};
use super::policy::{MIN_RUN_LETTERS, UNDECLARED_CONFIDENCE, leading_family};
use super::runs::{PrecodeRole, PrecodedUtterance, TranscriptRuns, UnmarkedUtterance};
use super::text::{Refusal, RunText};

/// Confidence an utterance's reading needs, for its labelled language or for
/// another declared one.
///
/// 0.9, the same bar as overruling a mark ([`super::TAG_MISMATCH_CONFIDENCE`]):
/// confirming a precode licenses deleting it, and reading an unmarked
/// utterance as another language licenses tagging it, each as strong a
/// claim as calling a mark wrong, and one utterance is the whole evidence.
pub const READING_CONFIDENCE: Confidence = Confidence::threshold(0.9);

/// What the detectors make of one utterance, against the language it is
/// labelled with (its precode's code, or the primary for an unmarked one).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "reading", rename_all = "snake_case")]
pub enum LabelReading {
    /// Confidently the labelled language.
    Named {
        /// The file detector's confidence.
        confidence: Confidence,
    },
    /// Confidently another declared language (or one of several the
    /// detector cannot separate, none of them the labelled one).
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
    /// Read, but below [`READING_CONFIDENCE`].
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

impl LabelReading {
    /// What this reading means for a precode: the part an edit acts on.
    #[must_use]
    pub const fn precode_evidence(&self) -> PrecodeEvidence {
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
    pub reading: LabelReading,
}

impl PrecodeVerdict {
    fn of(utterance: &PrecodedUtterance, reading: LabelReading) -> Self {
        Self {
            vetted: VettedPrecode {
                line: utterance.line,
                code: utterance.code.clone(),
                evidence: reading.precode_evidence(),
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

/// The file's plan and deciding detector, chosen once per file.
struct FileReader<'d> {
    plan: FilePlan,
    /// `None` when the declaration names no language the detector models.
    reader: Option<Reader<'d>>,
    open: &'d dyn LanguageDetector,
}

impl<'d> FileReader<'d> {
    fn of(declared: super::runs::Declared, detectors: &'d dyn DetectorFamily) -> Self {
        let plan = FilePlan::of(declared);
        let reader = plan.candidates().map(|candidates| {
            let mut languages = candidates.iter();
            match (languages.next(), languages.next()) {
                (Some(only), None) => Reader::Open(only),
                _ => Reader::Among(detectors.among(&candidates)),
            }
        });
        Self {
            plan,
            reader,
            open: detectors.open(),
        }
    }

    /// Read `text` against its label `code`.
    fn read(&self, code: &LanguageCode, text: &RunText) -> LabelReading {
        match &self.reader {
            Some(reader) => read(&self.plan, reader, self.open, code, text),
            // The declaration names no language the detector models, so no
            // label can be judged: a code the detector models is not among
            // the declared ones it models, any other is unsupported.
            None => LabelReading::NotJudged {
                reason: match coverage(code).detectable() {
                    Some(_) => RunAbstention::NotDeclared,
                    None => RunAbstention::Unsupported,
                },
            },
        }
    }
}

/// Read every precode of `runs`, from a file whose bytes have `source`.
pub(super) fn vet_precodes(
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
    let reader = FileReader::of(declared, detectors);
    let precodes = precoded
        .iter()
        .map(|utterance| {
            PrecodeVerdict::of(utterance, reader.read(&utterance.code, &utterance.text))
        })
        .collect();
    PrecodeVetting {
        source,
        precodes,
        unplaced: unplaced_precodes,
    }
}

/// One unmarked utterance, its text, and the reading against the primary.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct UnmarkedVerdict {
    /// Line and evidence: the fields the transform reads back. The evidence
    /// is computed from `reading` when the verdict is made.
    #[serde(flatten)]
    pub vetted: VettedUnmarked,
    /// The words in the language in force as the detector read them.
    pub text: String,
    /// The reading, against the primary language.
    #[serde(flatten)]
    pub reading: LabelReading,
}

impl LabelReading {
    /// What this reading of an unmarked utterance (labelled, by default,
    /// with the primary) means for it: the part a tag acts on. Only a
    /// confident reading of ONE declared language other than the primary is
    /// [`UnmarkedEvidence::Declared`].
    #[must_use]
    pub fn unmarked_evidence(&self) -> UnmarkedEvidence {
        match self {
            Self::Named { .. } => UnmarkedEvidence::InForce,
            Self::OtherDeclared {
                detected: Detected::Language(code),
                ..
            } => UnmarkedEvidence::Declared(code.clone()),
            Self::OtherDeclared {
                detected: Detected::OneOf(_) | Detected::Outside(_),
                ..
            }
            | Self::Undeclared { .. } => UnmarkedEvidence::Other,
            Self::NotConfident { .. } | Self::NotJudged { .. } => UnmarkedEvidence::Unjudged,
        }
    }
}

/// Every unmarked utterance of one file, read, and bound to the bytes judged.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct UnmarkedVetting {
    /// The digest of the judged bytes.
    pub source: SourceDigest,
    /// The language every unmarked utterance is labelled with.
    pub primary: LanguageCode,
    /// One verdict per placed unmarked utterance, in file order.
    pub utterances: Vec<UnmarkedVerdict>,
    /// Unmarked utterances with no source position, which no verdict can
    /// name.
    pub unplaced: usize,
}

/// Read every unmarked utterance of `runs` against the primary language,
/// from a file whose bytes have `source`.
pub(super) fn vet_unmarked(
    runs: TranscriptRuns,
    source: SourceDigest,
    detectors: &dyn DetectorFamily,
) -> UnmarkedVetting {
    let TranscriptRuns {
        declared,
        unmarked,
        unplaced_unmarked,
        ..
    } = runs;
    let primary = declared.primary().clone();
    let reader = FileReader::of(declared, detectors);
    let utterances = unmarked
        .iter()
        .map(|utterance: &UnmarkedUtterance| {
            let reading = reader.read(&primary, &utterance.text);
            UnmarkedVerdict {
                vetted: VettedUnmarked {
                    line: utterance.line,
                    evidence: reading.unmarked_evidence(),
                },
                text: utterance.text.as_str().to_owned(),
                reading,
            }
        })
        .collect();
    UnmarkedVetting {
        source,
        primary,
        utterances,
        unplaced: unplaced_unmarked,
    }
}

/// Read one utterance's governed words `text` against its label `label`.
fn read(
    plan: &FilePlan,
    reader: &Reader<'_>,
    open: &dyn LanguageDetector,
    label: &LanguageCode,
    text: &RunText,
) -> LabelReading {
    let not_judged = |reason| LabelReading::NotJudged { reason };
    if let Err(reason) = plan.admit_label(label) {
        return not_judged(reason);
    }
    let text = match text.judgeable(MIN_RUN_LETTERS, plan.scripts()) {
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
        return LabelReading::Undeclared {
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
        Detected::Language(code) => code == label,
        Detected::OneOf(languages) if languages.contains(label) => {
            return not_judged(RunAbstention::Undecidable);
        }
        Detected::OneOf(_) | Detected::Outside(_) => false,
    };
    match (confidence.reaches(READING_CONFIDENCE), named) {
        (true, true) => LabelReading::Named { confidence },
        (true, false) => LabelReading::OtherDeclared {
            detected,
            confidence,
        },
        (false, _) => LabelReading::NotConfident {
            leaning: detected,
            confidence,
        },
    }
}

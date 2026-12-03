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
//! The results are written as the shared evidence record
//! ([`talkbank_transform::language_vetting::EvidenceRecord`]): a
//! [`PrecodeVetting`] and an [`UnmarkedVetting`], each bound to the judged
//! bytes by their digest, whose verdicts carry the fields a repair reads
//! ([`VettedPrecode`], [`VettedUnmarked`]) flattened in. A verdict is made
//! only from its reading, so its evidence cannot contradict it.

use serde::Serialize;
use talkbank_model::model::{DeclaredRole, LanguageCode};
use talkbank_transform::language_tagging::{UnmarkedEvidence, VettedUnmarked};
use talkbank_transform::language_vetting::{FileVetting, MainTierLine, SourceDigest, UnmarkedFile};
use talkbank_transform::redundant_precode::{PrecodeEvidence, VettedPrecode};

use super::detectable::{Detectable, coverage};
use super::detector::{Confidence, DetectorFamily, LanguageDetector};
use super::findings::ReadingAbstention;
use super::plan::{Detected, FilePlan};
use super::policy::{UNDECLARED_CONFIDENCE, decidable, judgeable, leading_family, read_among};
use super::runs::{PrecodedUtterance, PrecodedUtterances, UnmarkedUtterance, UnmarkedUtterances};
use super::text::RunText;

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
        reason: ReadingAbstention,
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
///
/// Made only by [`Self::of`], which computes the evidence from the reading,
/// so the two cannot disagree; read through its accessors.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PrecodeVerdict {
    /// Line, code and evidence: the fields the repair reads back.
    #[serde(flatten)]
    vetted: VettedPrecode,
    /// The code's role in `@Languages`; `primary` is E780, `null` an
    /// undeclared code (E755).
    role: Option<DeclaredRole>,
    /// The governed words as the detector read them.
    text: String,
    /// The reading.
    #[serde(flatten)]
    reading: LabelReading,
}

impl PrecodeVerdict {
    fn of(utterance: PrecodedUtterance, reading: LabelReading) -> Self {
        Self {
            vetted: VettedPrecode {
                line: utterance.line,
                code: utterance.code,
                evidence: reading.precode_evidence(),
            },
            role: utterance.role,
            text: utterance.text.into_string(),
            reading,
        }
    }

    /// The precoded utterance's main-tier line.
    #[must_use]
    pub const fn line(&self) -> MainTierLine {
        self.vetted.line
    }

    /// The code the precode names.
    #[must_use]
    pub const fn code(&self) -> &LanguageCode {
        &self.vetted.code
    }

    /// The code's role in `@Languages`; `None` for an undeclared code.
    #[must_use]
    pub const fn role(&self) -> Option<DeclaredRole> {
        self.role
    }

    /// The governed words as the detector read them.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The reading.
    #[must_use]
    pub const fn reading(&self) -> &LabelReading {
        &self.reading
    }

    /// What the reading means for the precode.
    #[must_use]
    pub const fn evidence(&self) -> PrecodeEvidence {
        self.vetted.evidence
    }
}

/// Every precode of one file, read, and bound to the bytes judged: the
/// `precodes` evidence record.
pub type PrecodeVetting = FileVetting<PrecodeVerdict>;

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
        let read = match &self.reader {
            Some(reader) => read(&self.plan, reader, self.open, code, text),
            // The declaration names no language the detector models, so no
            // label can be judged: a code the detector models is not among
            // the declared ones it models, any other is unsupported.
            None => Err(match coverage(code).detectable() {
                Some(_) => ReadingAbstention::NotDeclared,
                None => ReadingAbstention::Unsupported,
            }),
        };
        read.unwrap_or_else(|reason| LabelReading::NotJudged { reason })
    }
}

/// Read every precode of `precoded`, from a file whose bytes have `source`.
pub(super) fn vet_precodes(
    precoded: PrecodedUtterances,
    source: SourceDigest,
    detectors: &dyn DetectorFamily,
) -> PrecodeVetting {
    let PrecodedUtterances {
        declared,
        utterances,
    } = precoded;
    let reader = FileReader::of(declared, detectors);
    let items = utterances
        .into_iter()
        .map(|utterance| {
            let reading = reader.read(&utterance.code, &utterance.text);
            PrecodeVerdict::of(utterance, reading)
        })
        .collect();
    FileVetting {
        file: None,
        source,
        items,
    }
}

/// One unmarked utterance, its text, and the reading against the primary.
///
/// Made only by [`Self::of`], which computes the evidence from the reading,
/// so the two cannot disagree; read through its accessors.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct UnmarkedVerdict {
    /// Line and evidence: the fields a reader's tool reads back.
    #[serde(flatten)]
    vetted: VettedUnmarked,
    /// The words in the language in force as the detector read them.
    text: String,
    /// The reading, against the primary language.
    #[serde(flatten)]
    reading: LabelReading,
}

impl UnmarkedVerdict {
    fn of(utterance: UnmarkedUtterance, reading: LabelReading) -> Self {
        Self {
            vetted: VettedUnmarked {
                line: utterance.line,
                evidence: reading.unmarked_evidence(),
            },
            text: utterance.text.into_string(),
            reading,
        }
    }

    /// The utterance's main-tier line.
    #[must_use]
    pub const fn line(&self) -> MainTierLine {
        self.vetted.line
    }

    /// The words in the language in force as the detector read them.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The reading, against the primary language.
    #[must_use]
    pub const fn reading(&self) -> &LabelReading {
        &self.reading
    }

    /// What the reading means for the utterance.
    #[must_use]
    pub const fn evidence(&self) -> &UnmarkedEvidence {
        &self.vetted.evidence
    }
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

/// Every unmarked utterance of one file, read against the primary, and
/// bound to the bytes judged: the `unmarked` evidence record.
pub type UnmarkedVetting = UnmarkedFile<UnmarkedVerdict>;

/// Read every unmarked utterance of `unmarked` against the primary language,
/// from a file whose bytes have `source`.
pub(super) fn vet_unmarked(
    unmarked: UnmarkedUtterances,
    source: SourceDigest,
    detectors: &dyn DetectorFamily,
) -> UnmarkedVetting {
    let UnmarkedUtterances {
        declared,
        utterances,
    } = unmarked;
    let primary = declared.primary().clone();
    let reader = FileReader::of(declared, detectors);
    let items = utterances
        .into_iter()
        .map(|utterance| {
            let reading = reader.read(&primary, &utterance.text);
            UnmarkedVerdict::of(utterance, reading)
        })
        .collect();
    UnmarkedFile {
        vetting: FileVetting {
            file: None,
            source,
            items,
        },
        primary,
    }
}

/// Read one utterance's governed words `text` against its label `label`.
///
/// The same steps as a run's reading ([`super::policy`]): the label and
/// text admitted by [`judgeable`], the file's detector by [`read_among`],
/// an undecidable reading refused by [`decidable`]; between them, the open
/// detector's say on an undeclared language, and the one-language case.
fn read(
    plan: &FilePlan,
    reader: &Reader<'_>,
    open: &dyn LanguageDetector,
    label: &LanguageCode,
    text: &RunText,
) -> Result<LabelReading, ReadingAbstention> {
    let text = judgeable(plan, label, text)?;
    // 1. The open detector: a confident undeclared family overrides.
    let open_leader = match open.scores(&text) {
        Ok(Some(scores)) => Some(leading_family(&scores, text.letters())),
        // Nothing scored: the file detector below may still read it.
        Ok(None) => None,
        Err(_) => return Err(ReadingAbstention::DetectorFault),
    };
    if let Some((detected, confidence)) = open_leader
        && !plan.declares_kin_of(detected)
        && confidence.reaches(UNDECLARED_CONFIDENCE)
    {
        return Ok(LabelReading::Undeclared {
            detected,
            confidence,
        });
    }
    // 2. What the deciding detector reads, as this file's declaration means it.
    let (detected, confidence) = match reader {
        Reader::Open(only) => match open_leader {
            // A declared family is the one declared detector language.
            Some((leader, confidence)) => match plan.declares_kin_of(leader) {
                true => (plan.interpret(*only, text.as_str()), confidence),
                false => (Detected::Outside(leader), confidence),
            },
            None => return Err(ReadingAbstention::NoDetection),
        },
        Reader::Among(among) => read_among(plan, among.as_ref(), &text)?,
    };
    let detected = decidable(detected, label)?;
    let named = match &detected {
        Detected::Language(code) => code == label,
        Detected::OneOf(_) | Detected::Outside(_) => false,
    };
    Ok(match (confidence.reaches(READING_CONFIDENCE), named) {
        (true, true) => LabelReading::Named { confidence },
        (true, false) => LabelReading::OtherDeclared {
            detected,
            confidence,
        },
        (false, _) => LabelReading::NotConfident {
            leaning: detected,
            confidence,
        },
    })
}

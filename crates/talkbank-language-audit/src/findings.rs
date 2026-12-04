//! What the audit found in one transcript: typed findings, serialized once
//! by the command that renders them.
//!
//! Every check ends in a finding or a typed abstention that says why it could
//! not judge; none is silent. The three checks are independent, so one file
//! can carry several verdicts.

use serde::Serialize;
use talkbank_model::model::{LanguageCode, NonEmptyVec};

use super::detectable::Detectable;
use super::detector::{Confidence, NotAProbability};
use super::plan::{Detected, InseparableLanguages};
use super::runs::{Declared, DetectionRun, RunLabel};
use super::text::TooShort;

/// The audit of one transcript.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LanguageAudit {
    /// The `@Languages` declaration, primary first.
    pub declared: Declared,
    /// Declared codes the detector has no model for.
    pub unsupported: Vec<LanguageCode>,
    /// Check 1: are the unmarked lines in the primary language?
    pub default_language: DefaultLanguageFinding,
    /// Check 2: are the unmarked lines in a declared language at all?
    pub undeclared_language: UndeclaredFinding,
    /// Check 3: are marked runs in the language their mark names?
    pub tags: TagFinding,
    /// What happened to every run.
    pub runs: RunTally,
}

/// A verdict that flags a transcript for review.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// The unmarked lines are clearly in another declared language.
    DefaultLanguageMismatch,
    /// No declared language clearly holds the unmarked lines: many of them
    /// read as a language other than the primary one they are labelled with.
    MixedDefaultLanguage,
    /// The unmarked lines are clearly in a language not declared.
    UndeclaredLanguage,
    /// A marked run is confidently in another declared language.
    TagMismatch,
}

impl Verdict {
    /// The verdict's name, as the report prints it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::DefaultLanguageMismatch => "default-language-mismatch",
            Self::MixedDefaultLanguage => "mixed-default-language",
            Self::UndeclaredLanguage => "undeclared-language",
            Self::TagMismatch => "tag-mismatch",
        }
    }
}

impl Serialize for Verdict {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.name())
    }
}

impl LanguageAudit {
    /// The verdicts that flag this transcript, in check order; empty when
    /// every check agreed or abstained.
    #[must_use]
    pub fn verdicts(&self) -> Vec<Verdict> {
        let default = match &self.default_language {
            DefaultLanguageFinding::Mismatch { .. } => Some(Verdict::DefaultLanguageMismatch),
            DefaultLanguageFinding::Mixed { .. } => Some(Verdict::MixedDefaultLanguage),
            DefaultLanguageFinding::Consistent { .. } | DefaultLanguageFinding::Abstained(_) => {
                None
            }
        };
        let undeclared = match &self.undeclared_language {
            UndeclaredFinding::Undeclared { .. } => Some(Verdict::UndeclaredLanguage),
            UndeclaredFinding::WithinDeclaration { .. }
            | UndeclaredFinding::Unclear { .. }
            | UndeclaredFinding::Abstained(_) => None,
        };
        let tags = match &self.tags {
            TagFinding::Mismatches { .. } => Some(Verdict::TagMismatch),
            TagFinding::NoneFound { .. } | TagFinding::Abstained(_) => None,
        };
        [default, undeclared, tags].into_iter().flatten().collect()
    }
}

/// A run quoted for a person: where it is and what it says.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RunExample {
    /// The main-tier line of its utterance.
    pub line: talkbank_transform::language_vetting::MainTierLine,
    /// The run's cleaned text.
    pub text: String,
}

impl RunExample {
    pub(super) fn of(run: &DetectionRun) -> Self {
        Self {
            line: run.line(),
            text: run.text().as_str().to_owned(),
        }
    }
}

/// How many default runs the detector assigned to one language.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Votes {
    /// The language.
    pub detected: Detected,
    /// Default runs confidently assigned to it.
    pub runs: usize,
}

/// Check 1: the unmarked (default) runs against the primary language.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum DefaultLanguageFinding {
    /// The primary language clearly holds the unmarked lines.
    Consistent {
        /// The votes, most first.
        votes: NonEmptyVec<Votes>,
    },
    /// Another declared language wins clearly: the reversed-`@Languages`
    /// case, tagged or not.
    Mismatch {
        /// The declared primary language.
        primary: LanguageCode,
        /// The language the default runs are in.
        winner: Detected,
        /// The votes, most first.
        votes: NonEmptyVec<Votes>,
        /// A few default runs assigned to the winner.
        examples: Vec<RunExample>,
    },
    /// No declared language clearly holds the unmarked lines. Every unmarked
    /// line is labelled with the primary language, so the ones that read as
    /// another language carry the wrong label (and get the wrong `%mor`
    /// model). The repair is tagging those lines, not reordering
    /// `@Languages`, which is why this is not a mismatch.
    Mixed {
        /// The declared primary language.
        primary: LanguageCode,
        /// The votes, most first.
        votes: NonEmptyVec<Votes>,
        /// A few default runs assigned to a language other than the primary.
        examples: Vec<RunExample>,
    },
    /// The check could not judge this file.
    Abstained(FileAbstention),
}

impl DefaultLanguageFinding {
    /// Whether check 1 finds the primary language clearly wrong (a
    /// mismatch): the evidence a reorder of `@Languages` needs, since a
    /// file whose unmarked lines are mixed is repaired by tagging lines,
    /// not by reordering. Any other finding is returned as the reason.
    ///
    /// # Errors
    /// The finding, when it is not a mismatch.
    pub(super) fn clearly_wrong(self) -> Result<(), NotAMismatch> {
        match self {
            Self::Mismatch { .. } => Ok(()),
            Self::Consistent { .. } | Self::Mixed { .. } | Self::Abstained(_) => {
                Err(NotAMismatch(self))
            }
        }
    }
}

/// A check 1 finding that is not a mismatch: `consistent`, `mixed` or
/// `abstained`, with its votes, as `--format json` writes it.
///
/// Made only by [`DefaultLanguageFinding::clearly_wrong`], so it never holds
/// a mismatch.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(transparent)]
pub struct NotAMismatch(DefaultLanguageFinding);

impl NotAMismatch {
    /// The finding.
    #[must_use]
    pub const fn finding(&self) -> &DefaultLanguageFinding {
        &self.0
    }
}

/// Check 2: the default runs, read by the open detector over every enabled
/// language.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum UndeclaredFinding {
    /// The best language is declared (or kin to a declared one).
    WithinDeclaration {
        /// The best language.
        detected: Detectable,
        /// Its family's combined confidence.
        confidence: Confidence,
    },
    /// The best language is not declared, but not clearly.
    Unclear {
        /// The best language.
        detected: Detectable,
        /// Its family's combined confidence, below the threshold.
        confidence: Confidence,
    },
    /// The default runs are clearly in a language the file does not declare.
    Undeclared {
        /// The language.
        detected: Detectable,
        /// Its family's combined confidence.
        confidence: Confidence,
    },
    /// The check could not judge this file.
    Abstained(FileAbstention),
}

/// One marked run the detector confidently places in another language.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TagMismatch {
    /// The run's mark and the language it names.
    pub label: RunLabel,
    /// The language the detector found.
    pub detected: Detected,
    /// The detector's confidence.
    pub confidence: Confidence,
    /// The run.
    pub example: RunExample,
}

/// Check 3: marked runs (precode, `@s`, span) against their marks.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum TagFinding {
    /// No marked run was confidently in another language.
    NoneFound {
        /// Marked runs in the file.
        tagged_runs: usize,
    },
    /// At least one marked run was.
    Mismatches {
        /// Each mismatch, in file order; at least one.
        mismatches: talkbank_model::model::NonEmptyVec<TagMismatch>,
    },
    /// The check could not judge this file.
    Abstained(FileAbstention),
}

/// Why a check could not judge a whole file.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum FileAbstention {
    /// The detector has no model for this declared language.
    Unsupported {
        /// The language.
        code: LanguageCode,
    },
    /// The text is in Latin script and the file declares a language whose
    /// model reads another script: it may be that language romanized.
    Romanized {
        /// The declared language whose model cannot read Latin script.
        code: LanguageCode,
    },
    /// The primary language is one of several the detector cannot tell
    /// apart (two Sinitic languages in Han characters).
    Undecidable {
        /// The languages.
        languages: InseparableLanguages,
    },
    /// The declaration names fewer than two languages the detector models,
    /// so no other declared language could win.
    OneDetectableLanguage,
    /// The declaration names no language the detector models.
    NoDetectableLanguage,
    /// Too few runs could be judged for a share to mean anything.
    TooFewJudgedRuns {
        /// Runs judged.
        judged: usize,
        /// The minimum.
        required: usize,
    },
    /// Too little default text for the open detector.
    TooShort(TooShort),
    /// The detector scored nothing.
    NoDetection,
    /// The detector returned a score that is not a probability.
    DetectorFault(NotAProbability),
}

/// Why one run was not judged.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RunAbstention {
    /// Fewer letters than [`super::MIN_RUN_LETTERS`].
    TooShort,
    /// Labelled with a language the detector has no model for.
    Unsupported,
    /// Latin script in a file declaring a language whose model reads only
    /// another script: possibly that language romanized.
    Romanized,
    /// Labelled with a language the file does not declare.
    NotDeclared,
    /// Read as one of several declared languages the detector cannot
    /// separate, the label among them.
    Undecidable,
    /// The detector scored nothing.
    NoDetection,
    /// The best language fell below the confidence threshold.
    NotConfident,
    /// The detector returned a score that is not a probability.
    DetectorFault,
}

/// Why one utterance's reading was not judged: every reason a run abstains
/// but a weak score, which a reading reports instead as
/// [`super::LabelReading::NotConfident`] with the language it leans to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReadingAbstention {
    /// Fewer letters than [`super::MIN_RUN_LETTERS`].
    TooShort,
    /// Labelled with a language the detector has no model for.
    Unsupported,
    /// Latin script in a file declaring a language whose model reads only
    /// another script: possibly that language romanized.
    Romanized,
    /// Labelled with a language the file does not declare.
    NotDeclared,
    /// Read as one of several declared languages the detector cannot
    /// separate, the label among them.
    Undecidable,
    /// The detector scored nothing.
    NoDetection,
    /// The detector returned a score that is not a probability.
    DetectorFault,
}

impl From<ReadingAbstention> for RunAbstention {
    /// Total: a run abstains for every reason a reading does.
    fn from(reason: ReadingAbstention) -> Self {
        match reason {
            ReadingAbstention::TooShort => Self::TooShort,
            ReadingAbstention::Unsupported => Self::Unsupported,
            ReadingAbstention::Romanized => Self::Romanized,
            ReadingAbstention::NotDeclared => Self::NotDeclared,
            ReadingAbstention::Undecidable => Self::Undecidable,
            ReadingAbstention::NoDetection => Self::NoDetection,
            ReadingAbstention::DetectorFault => Self::DetectorFault,
        }
    }
}

/// How many items (runs, or words) were not judged, by reason: one counter
/// per [`RunAbstention`], filled only by [`Self::count`], whose exhaustive
/// match makes a new reason a compile error until it has a counter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Unjudged {
    /// Items below the letter minimum.
    pub too_short: usize,
    /// Items whose best language fell below the confidence threshold.
    pub not_confident: usize,
    /// Items the detector could not place between inseparable languages.
    pub undecidable: usize,
    /// Items labelled with a language the detector does not model.
    pub unsupported: usize,
    /// Latin-script items in a file that declares a language whose model
    /// reads another script (possibly that language romanized).
    pub romanized: usize,
    /// Items labelled with a language the file does not declare.
    pub not_declared: usize,
    /// Items the detector scored nothing for.
    pub no_detection: usize,
    /// Items the detector returned a non-probability for (a detector fault).
    pub detector_faults: usize,
}

impl Unjudged {
    /// Count one item's abstention.
    pub(super) fn count(&mut self, reason: RunAbstention) {
        let counter = match reason {
            RunAbstention::TooShort => &mut self.too_short,
            RunAbstention::Unsupported => &mut self.unsupported,
            RunAbstention::Romanized => &mut self.romanized,
            RunAbstention::NotDeclared => &mut self.not_declared,
            RunAbstention::Undecidable => &mut self.undecidable,
            RunAbstention::NoDetection => &mut self.no_detection,
            RunAbstention::NotConfident => &mut self.not_confident,
            RunAbstention::DetectorFault => &mut self.detector_faults,
        };
        *counter += 1;
    }
}

/// What happened to every run of a transcript.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct RunTally {
    /// Runs in the file.
    pub runs: usize,
    /// Runs in the primary language by default.
    pub default_runs: usize,
    /// Runs with a precode, `@s` or span.
    pub tagged_runs: usize,
    /// Runs the detector judged.
    pub judged: usize,
    /// Runs not judged, by reason.
    #[serde(flatten)]
    pub unjudged: Unjudged,
    /// Words with no single resolved language (`@s:eng+spa`, `@s:eng&spa`),
    /// which end a run and are not judged.
    pub unlabelled_words: usize,
}

impl RunTally {
    /// Count one run's abstention.
    pub(super) fn abstained(&mut self, reason: RunAbstention) {
        self.unjudged.count(reason);
    }
}

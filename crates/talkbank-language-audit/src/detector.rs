//! The detector seam: the one place the audit meets a language detector.
//!
//! The verdict policy sees a detector only through [`LanguageDetector`] and
//! [`DetectorFamily`], so it is tested against an authored double, and the
//! real `lingua` adapter ([`super::LinguaDetectors`]) is tested once, on real
//! sentences, as a contract.

use std::collections::BTreeSet;

use serde::Serialize;
use talkbank_model::model::NonEmptyVec;

use super::detectable::Detectable;
use super::text::JudgeableText;

/// A detector's confidence in one language for one text: a probability in
/// `[0, 1]`, never NaN.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct Confidence(f64);

/// A detector returned a value that is not a probability.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error, Serialize)]
#[error("detector confidence {value} is not a probability in [0, 1]")]
pub struct NotAProbability {
    /// The value the detector returned.
    pub value: f64,
}

/// Confidences are kept to this many steps per unit (nine decimal places).
///
/// lingua's values differ between two runs on the same text in the last
/// digits (measured 2026-12-02: `0.9129529850510572` against
/// `0.9129529850510569`), consistent with sums taken in hash-map order. Those
/// digits carry no information, and keeping them made two audits of the same
/// files impossible to compare byte for byte. Nine places keep every
/// distinction a threshold could make.
const CONFIDENCE_STEPS: f64 = 1e9;

impl Confidence {
    /// Admit a detector's value as a probability, rounded to
    /// [`CONFIDENCE_STEPS`] so that the same text always yields the same
    /// confidence.
    ///
    /// # Errors
    /// [`NotAProbability`] for NaN or a value outside `[0, 1]`.
    pub fn new(value: f64) -> Result<Self, NotAProbability> {
        match (0.0..=1.0).contains(&value) {
            true => Ok(Self((value * CONFIDENCE_STEPS).round() / CONFIDENCE_STEPS)),
            false => Err(NotAProbability { value }),
        }
    }

    /// The probability.
    #[must_use]
    pub const fn value(self) -> f64 {
        self.0
    }

    /// Whether this confidence reaches `threshold`.
    #[must_use]
    pub fn reaches(self, threshold: Self) -> bool {
        self.0 >= threshold.0
    }

    /// A probability known at compile time, for the policy's named
    /// thresholds. Only literals in `[0, 1]` are passed.
    pub(super) const fn threshold(value: f64) -> Self {
        Self(value)
    }

    /// The sum of two confidences, capped at certainty (scores of related
    /// languages, which together never exceed one).
    pub(super) fn plus(self, other: Self) -> Self {
        Self((self.0 + other.0).min(1.0))
    }
}

/// One language and the detector's confidence in it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Scored {
    /// The language.
    pub language: Detectable,
    /// The detector's confidence that the text is in it.
    pub confidence: Confidence,
}

/// A detector's scores for one text, best first, at least one.
///
/// Built only by [`Scores::admit`], which admits each value as a probability
/// and sorts, so the best score is first by construction and no consumer
/// re-sorts or re-checks for empty.
#[derive(Clone, Debug, PartialEq)]
pub struct Scores(NonEmptyVec<Scored>);

impl Scores {
    /// Admit a detector's raw `(language, value)` scores, ranked best first;
    /// `Ok(None)` when it scored nothing (a text whose letters no enabled
    /// language uses).
    ///
    /// # Errors
    /// [`NotAProbability`] for the first value outside `[0, 1]`.
    pub fn admit(
        raw: impl IntoIterator<Item = (Detectable, f64)>,
    ) -> Result<Option<Self>, NotAProbability> {
        let mut scores = raw
            .into_iter()
            .map(|(language, value)| {
                Ok(Scored {
                    language,
                    confidence: Confidence::new(value)?,
                })
            })
            .collect::<Result<Vec<_>, NotAProbability>>()?;
        // Best first; equal confidences in language order, so the ranking is
        // a total order and does not follow lingua's own order, which varies
        // between runs (rounded confidences tie more often than raw ones).
        scores.sort_by(|a, b| {
            b.confidence
                .value()
                .total_cmp(&a.confidence.value())
                .then_with(|| a.language.cmp(&b.language))
        });
        Ok(NonEmptyVec::try_from(scores).ok().map(Self))
    }

    /// The best-scored language.
    #[must_use]
    pub fn best(&self) -> Scored {
        *self.0.first()
    }

    /// Every score, best first.
    pub fn iter(&self) -> impl Iterator<Item = &Scored> {
        self.0.iter()
    }
}

/// A language detector restricted to some set of languages.
pub trait LanguageDetector {
    /// Score `text` against this detector's languages; `Ok(None)` when
    /// nothing could be scored.
    ///
    /// # Errors
    /// [`NotAProbability`] when the detector produced a score that is not a
    /// probability: a detector fault, reported, never clamped.
    fn scores(&self, text: &JudgeableText<'_>) -> Result<Option<Scores>, NotAProbability>;
}

/// The languages a per-file detector chooses among: at least one.
///
/// One is enough for a detector to be asked: a `zho, yue` file maps both
/// codes to Chinese, and a Chinese-only detector still says whether a run is
/// Han text, which the Cantonese rule then refines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidates(BTreeSet<Detectable>);

impl Candidates {
    /// The candidates, or `None` when no language is given.
    #[must_use]
    pub fn of(languages: impl IntoIterator<Item = Detectable>) -> Option<Self> {
        let set: BTreeSet<_> = languages.into_iter().collect();
        match set.is_empty() {
            true => None,
            false => Some(Self(set)),
        }
    }

    /// The candidate languages, in a stable order.
    pub fn iter(&self) -> impl Iterator<Item = Detectable> + '_ {
        self.0.iter().copied()
    }

    /// Whether `language` is a candidate.
    #[must_use]
    pub fn contains(&self, language: Detectable) -> bool {
        self.0.contains(&language)
    }
}

/// Where detectors come from: one restricted to a file's declared languages,
/// built per file, and one open detector over every enabled language, built
/// once per process.
pub trait DetectorFamily {
    /// A detector choosing only among `candidates`.
    fn among(&self, candidates: &Candidates) -> Box<dyn LanguageDetector + '_>;

    /// The detector over every language this build enables.
    fn open(&self) -> &dyn LanguageDetector;
}

//! The real detector: the `lingua` crate behind the [`DetectorFamily`] seam.
//!
//! [`Detectable`] is a newtype over `lingua::Language`, so this adapter only
//! builds detectors and admits their scores; there is no language table to
//! keep in step. lingua shares its loaded models across every detector built
//! in the process, so a per-file detector costs only the set of its
//! languages; the models are read once, on first use.

use lingua::LanguageDetectorBuilder;

use super::detectable::Detectable;
use super::detector::{Candidates, DetectorFamily, LanguageDetector, NotAProbability, Scores};
use super::text::JudgeableText;

/// lingua detectors: one open detector over every enabled language, built
/// once, and per-file detectors on request.
pub struct LinguaDetectors {
    open: Lingua,
}

impl LinguaDetectors {
    /// Build the open detector over every language this build enables.
    #[must_use]
    pub fn new() -> Self {
        Self {
            open: Lingua(LanguageDetectorBuilder::from_all_languages().build()),
        }
    }
}

impl Default for LinguaDetectors {
    fn default() -> Self {
        Self::new()
    }
}

impl DetectorFamily for LinguaDetectors {
    fn among(&self, candidates: &Candidates) -> Box<dyn LanguageDetector + '_> {
        let languages: Vec<lingua::Language> =
            candidates.iter().map(Detectable::language).collect();
        // `Candidates` holds at least one language, so lingua's
        // empty-language refusal (a panic) cannot be reached.
        Box::new(Lingua(
            LanguageDetectorBuilder::from_languages(&languages).build(),
        ))
    }

    fn open(&self) -> &dyn LanguageDetector {
        &self.open
    }
}

/// One lingua detector.
struct Lingua(lingua::LanguageDetector);

impl LanguageDetector for Lingua {
    fn scores(&self, text: &JudgeableText<'_>) -> Result<Option<Scores>, NotAProbability> {
        Scores::admit(
            self.0
                .compute_language_confidence_values(text.as_str())
                .into_iter()
                .map(|(language, value)| (Detectable::from(language), value)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detectable::{Coverage, coverage};
    use crate::policy::{UNDECLARED_CONFIDENCE, VOTE_CONFIDENCE};
    use crate::text::{LetterMinimum, RunText, ScriptRule};

    /// Score one sentence with `detector`, returning its best language and
    /// confidence.
    fn best(detector: &dyn LanguageDetector, sentence: &str) -> (Detectable, f64) {
        let text = RunText::of_words(sentence.split(' '));
        let judgeable = text
            .judgeable(LetterMinimum::letters(1), &ScriptRule::AnyScript)
            .expect("sentence has letters");
        let best = detector
            .scores(&judgeable)
            .expect("probabilities")
            .expect("scored")
            .best();
        (best.language, best.confidence.value())
    }

    /// Guards: the real lingua adapter, restricted to a file's declared languages, places
    ///   ordinary child-directed sentences in the right language above the vote threshold, and
    ///   the open detector places a paragraph above the undeclared-language threshold; this is
    ///   what the policy's thresholds assume of it.
    /// Kind: contract
    /// Not a type: detection quality is the external model's behaviour, observable only by
    ///   running it.
    /// State: loads lingua's compiled-in models for German, Italian, English and Spanish into
    ///   its process-wide cache; no files.
    /// Concurrency: lingua's model cache is a thread-safe map shared by every detector in the
    ///   process; this test only reads through it.
    #[test]
    fn lingua_places_real_sentences_in_their_language() {
        let detectors = LinguaDetectors::new();
        let german_italian = Candidates::of([
            Detectable::from(lingua::Language::German),
            Detectable::from(lingua::Language::Italian),
        ])
        .expect("two languages");
        let among = detectors.among(&german_italian);
        for (sentence, language) in [
            (
                "ich will das rote Auto haben",
                Detectable::from(lingua::Language::German),
            ),
            (
                "wir müssen gleich zur Oma fahren",
                Detectable::from(lingua::Language::German),
            ),
            (
                "voglio giocare con il gatto",
                Detectable::from(lingua::Language::Italian),
            ),
            (
                "dove sono le tue scarpe nuove",
                Detectable::from(lingua::Language::Italian),
            ),
        ] {
            let (found, confidence) = best(among.as_ref(), sentence);
            assert_eq!(found, language, "{sentence}");
            assert!(
                confidence >= VOTE_CONFIDENCE.value(),
                "{sentence}: {confidence}"
            );
        }
        let paragraph = "where did you put the ball I want to play with it now can we go \
                         outside and see the dog mommy said we could have ice cream later";
        let (found, confidence) = best(detectors.open(), paragraph);
        assert_eq!(found, Detectable::from(lingua::Language::English));
        assert!(confidence >= UNDECLARED_CONFIDENCE.value(), "{confidence}");
    }

    /// Guards: every enabled lingua language is reached from its own ISO 639-3 code through
    ///   `coverage` (Chinese through the Sinitic rule), so a declared code meets the model lingua
    ///   has for it; this holds `coverage`'s parse of a CHAT code into lingua's code enum.
    /// Kind: contract
    /// Not a type: the spelling of a CHAT code is open text in the model; only parsing it against
    ///   lingua's published codes shows that each one is found.
    /// State: none
    /// Concurrency: none
    #[test]
    fn every_enabled_language_is_reached_by_its_code() {
        for language in lingua::Language::all() {
            let detectable = Detectable::from(language);
            let code = talkbank_model::model::LanguageCode::new(detectable.code().to_string())
                .expect("code");
            let expected = if detectable == Detectable::CHINESE {
                Coverage::Sinitic
            } else {
                Coverage::Detected(detectable)
            };
            assert_eq!(coverage(&code), expected, "{}", detectable.code());
        }
    }
}

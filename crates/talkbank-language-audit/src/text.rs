//! The text a detector judges, and how much of it there must be.
//!
//! A detector asked about two words answers anyway, often wrongly: measured
//! on lingua 1.8.0 between Spanish and English, `come here` scores 0.72
//! English and `ven aca` only 0.63 Spanish, while runs of a dozen letters or
//! more score above 0.8 for the right language. So a run is judged only when
//! it holds enough letters, and the type that a detector accepts,
//! [`JudgeableText`], is made only by that check.

use std::ops::Add;

use serde::Serialize;
use talkbank_model::model::LanguageCode;
use unicode_script::{Script, UnicodeScript};

/// How many letters a text holds, by kind.
///
/// A syllabic character (Han, kana, Hangul) carries about a syllable or a
/// word, where an alphabetic letter carries a sound, so the two are counted
/// apart and weighed when compared with a [`LetterMinimum`]. The Latin and
/// kana counts are subsets of those two, kept for the script rules: made only
/// by [`LetterCount::of`] and by adding counts, so the subsets always hold.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct LetterCount {
    alphabetic: usize,
    syllabic: usize,
    latin: usize,
    kana: usize,
}

/// The script a text is mostly written in, as far as the detector's models
/// care.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Writing {
    /// Latin letters are more than half its weight.
    Latin,
    /// Anything else (another script, or no majority).
    Other,
}

/// How many alphabetic letters one syllabic character counts for.
///
/// Three, because a Han character or Hangul block is roughly one syllable,
/// and a syllable is roughly three letters in the alphabetic languages the
/// corpora hold. With this weight a run of four Han characters meets the
/// same twelve-letter minimum as a short English clause.
const SYLLABIC_WEIGHT: usize = 3;

/// Kana must be at least one in this many syllabic characters for a text to
/// be written as Japanese (see [`LetterCount::written_as_japanese`]).
const KANA_SHARE_DIVISOR: usize = 5;

impl LetterCount {
    /// Count the letters of `text`; punctuation, digits and spaces count for
    /// nothing. Each character's script is looked up once.
    #[must_use]
    pub fn of(text: &str) -> Self {
        text.chars().fold(Self::default(), |mut count, character| {
            match (character.script(), character.is_alphabetic()) {
                (Script::Hiragana | Script::Katakana, _) => {
                    count.syllabic += 1;
                    count.kana += 1;
                }
                (Script::Han | Script::Hangul, _) => count.syllabic += 1,
                (Script::Latin, true) => {
                    count.alphabetic += 1;
                    count.latin += 1;
                }
                (_, true) => count.alphabetic += 1,
                (_, false) => {}
            }
            count
        })
    }

    /// Alphabetic letters (Latin, Cyrillic, Greek, Arabic, Hebrew, Indic and
    /// every other script not counted as syllabic).
    #[must_use]
    pub const fn alphabetic(self) -> usize {
        self.alphabetic
    }

    /// Han characters, Hiragana, Katakana and Hangul.
    #[must_use]
    pub const fn syllabic(self) -> usize {
        self.syllabic
    }

    /// Whether the text is written the way Japanese is: at least a fifth
    /// of its syllabic characters Hiragana or Katakana.
    ///
    /// Running Japanese is mostly kana, with Han characters for content
    /// words; Chinese has none. Any kana at all is not enough: Mandarin
    /// transcripts in the corpus carry a few stray kana among thousands of
    /// Han characters (`就 ノ 像 火 車`, Beijing; 2026-12-03), and with
    /// those the detector's Japanese reading stood.
    #[must_use]
    pub const fn written_as_japanese(self) -> bool {
        self.kana > 0 && self.kana * KANA_SHARE_DIVISOR >= self.syllabic
    }

    /// The count in alphabetic-letter equivalents.
    #[must_use]
    pub const fn weight(self) -> usize {
        self.alphabetic + self.syllabic * SYLLABIC_WEIGHT
    }

    /// The script these letters are mostly in.
    const fn writing(self) -> Writing {
        match self.latin * 2 > self.weight() {
            true => Writing::Latin,
            false => Writing::Other,
        }
    }

    /// Whether this many letters meet `minimum`.
    #[must_use]
    pub const fn meets(self, minimum: LetterMinimum) -> bool {
        self.weight() >= minimum.0
    }
}

impl Add for LetterCount {
    type Output = Self;

    /// The letters of two texts joined by a space, which counts for nothing.
    fn add(self, other: Self) -> Self {
        Self {
            alphabetic: self.alphabetic + other.alphabetic,
            syllabic: self.syllabic + other.syllabic,
            latin: self.latin + other.latin,
            kana: self.kana + other.kana,
        }
    }
}

/// A minimum amount of text, in alphabetic-letter equivalents.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct LetterMinimum(usize);

impl LetterMinimum {
    /// A minimum fixed in the policy.
    pub(super) const fn letters(count: usize) -> Self {
        Self(count)
    }

    /// The minimum, in alphabetic-letter equivalents.
    #[must_use]
    pub const fn count(self) -> usize {
        self.0
    }
}

/// Which scripts a file's detector models can judge, decided once per file
/// by [`super::plan::FilePlan`] and required by [`RunText::judgeable`], so no
/// text reaches a detector without the script rule.
///
/// A lingua model reads only its own script: the Japanese, Chinese, Hebrew,
/// Greek, Arabic or Hindi model scores Latin letters as nothing, so a
/// romanized run would go to whichever Latin-script language fits best. In a
/// file declaring such a language, a Latin-script text may be that language
/// romanized, and is not judged. Text in other scripts is judged as usual:
/// the Latin-script languages are never written in kana or Hebrew letters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum ScriptRule {
    /// Every declared language's model reads Latin script.
    AnyScript,
    /// This declared language's model does not read Latin script.
    NoLatinFor(LanguageCode),
}

/// Why a text is not given to a detector.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Refusal {
    /// It has too few letters.
    TooShort(TooShort),
    /// It is in Latin script and may be this declared language romanized.
    Romanized(LanguageCode),
}

/// The cleaned text of a run, with its letters counted once.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunText {
    text: String,
    letters: LetterCount,
}

impl RunText {
    /// Words joined by single spaces, counted.
    pub(super) fn of_words<'a>(words: impl IntoIterator<Item = &'a str>) -> Self {
        let mut text = String::new();
        for word in words {
            if !text.is_empty() {
                text.push(' ');
            }
            text.push_str(word);
        }
        let letters = LetterCount::of(&text);
        Self { text, letters }
    }

    /// Texts joined by single spaces; their counts are added, not
    /// recounted.
    pub(super) fn join<'a>(texts: impl IntoIterator<Item = &'a Self>) -> Self {
        let mut joined = Self {
            text: String::new(),
            letters: LetterCount::default(),
        };
        for text in texts {
            if !joined.text.is_empty() {
                joined.text.push(' ');
            }
            joined.text.push_str(&text.text);
            joined.letters = joined.letters + text.letters;
        }
        joined
    }

    /// The text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// The text, for a report that keeps it after the count is done.
    #[must_use]
    pub(super) fn into_string(self) -> String {
        self.text
    }

    /// The letters, counted once.
    #[must_use]
    pub const fn letters(&self) -> LetterCount {
        self.letters
    }

    /// This text for a detector, when it meets `minimum` and `scripts`
    /// admits its script: the only way to make a [`JudgeableText`].
    pub(super) fn judgeable(
        &self,
        minimum: LetterMinimum,
        scripts: &ScriptRule,
    ) -> Result<JudgeableText<'_>, Refusal> {
        if !self.letters.meets(minimum) {
            return Err(Refusal::TooShort(TooShort {
                letters: self.letters,
                required: minimum,
            }));
        }
        match (self.letters.writing(), scripts) {
            (Writing::Latin, ScriptRule::NoLatinFor(code)) => Err(Refusal::Romanized(code.clone())),
            (Writing::Latin, ScriptRule::AnyScript) | (Writing::Other, _) => Ok(JudgeableText {
                text: &self.text,
                letters: self.letters,
            }),
        }
    }
}

/// A text with enough letters, in a script the file's models read: the only
/// thing a detector is asked about. Made only by [`RunText::judgeable`].
#[derive(Clone, Copy, Debug)]
pub struct JudgeableText<'a> {
    text: &'a str,
    letters: LetterCount,
}

impl<'a> JudgeableText<'a> {
    /// The text.
    #[must_use]
    pub const fn as_str(self) -> &'a str {
        self.text
    }

    /// Its letters.
    #[must_use]
    pub const fn letters(self) -> LetterCount {
        self.letters
    }
}

/// A text too short to be judged.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct TooShort {
    /// The letters it has.
    pub letters: LetterCount,
    /// The minimum it missed.
    pub required: LetterMinimum,
}

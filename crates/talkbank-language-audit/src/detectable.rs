//! The languages the detector can name, and how a declared CHAT code meets
//! them.
//!
//! # Why a closed type rather than a code string
//!
//! The detector knows a fixed set of languages, chosen at build time (each is
//! a Cargo feature of the `lingua` crate, and each costs megabytes of model
//! data in the binary). A string would let the audit ask about a language the
//! build does not contain and learn so only at run time. [`Detectable`] is
//! that set, as a newtype over `lingua::Language`.
//!
//! The set is the languages lingua 1.8.0 supports that appear in TalkBank
//! `@Languages` declarations, plus Bokmal for the `nor` alias and less
//! Serbian (see the `srp` alias in [`coverage`]). It is not every
//! language lingua offers: each model adds to the binary, and a language no
//! transcript declares only widens the open detector's guesses.
//!
//! # Mapping a declared code
//!
//! [`coverage`] maps a CHAT `@Languages` code to the detector: the Sinitic
//! and alias rules by name, and every other code through lingua's own ISO
//! 639-3 codes, so no table of codes is kept here.

use std::collections::HashSet;
use std::sync::LazyLock;

use lingua::{IsoCode639_3, Language};

use super::text::LetterCount;
use serde::{Serialize, Serializer};
use talkbank_model::model::LanguageCode;

/// A language the detector can name: one of the lingua languages this build
/// enables.
///
/// A newtype over `lingua::Language`, whose variants exist only for enabled
/// features, so the set and its codes are lingua's own and no table here
/// mirrors them. [`Detectable::kinship`] matches it exhaustively, which is
/// what turns a language feature added anywhere in the build into a compile
/// error here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Detectable(Language);

impl From<Language> for Detectable {
    /// Total: every language the build enables is detectable.
    fn from(language: Language) -> Self {
        Self(language)
    }
}

impl Detectable {
    /// Chinese in Han characters; stands for every Sinitic code (see
    /// [`Coverage::Sinitic`]).
    pub const CHINESE: Self = Self(Language::Chinese);

    /// The lingua language.
    #[must_use]
    pub const fn language(self) -> Language {
        self.0
    }

    /// Whether this language's model reads Latin script.
    ///
    /// A model trained on one script cannot judge text in another: lingua's
    /// Japanese, Hebrew, Greek, Arabic, Hindi or Chinese model scores
    /// romanized text as nothing, so a romanized run is placed in whichever
    /// Latin-script language fits best. The corpus run of 2026-12-02 read
    /// romaji Japanese as Swahili and Finnish, romanized Hebrew as Sotho,
    /// jyutping Cantonese as Tswana and romanized Arabic as Dutch or Turkish.
    /// The set is lingua's own (`Language::all_with_latin_script`).
    #[must_use]
    pub fn reads_latin(self) -> bool {
        static LATIN: LazyLock<HashSet<Language>> = LazyLock::new(Language::all_with_latin_script);
        LATIN.contains(&self.0)
    }

    /// This language as a text with `letters` can be in it: Japanese in a
    /// text not written as Japanese (too little kana) is Chinese.
    ///
    /// Japanese and Chinese share Han characters, and Japanese text almost
    /// is mostly Hiragana and Katakana; the detector does not know that,
    /// and read Mandarin transcripts in Han characters (Beijing, Xinjiang)
    /// as Japanese in the corpus run of 2026-12-02. This is a script rule,
    /// like [`Detectable::reads_latin`], not a family: Japanese text in a
    /// Chinese file is still Japanese.
    #[must_use]
    pub fn as_read_in(self, letters: LetterCount) -> Self {
        if self.0 == Language::Japanese && !letters.written_as_japanese() {
            Self::CHINESE
        } else {
            self
        }
    }

    /// The ISO 639-3 code the detector reports this language under.
    #[must_use]
    pub fn code(self) -> IsoCode639_3 {
        self.0.iso_code_639_3()
    }

    /// The family of languages the open detector cannot reliably tell this
    /// one from, for the undeclared-language check.
    ///
    /// Measured on lingua 1.8.0 over all enabled languages: a paragraph of
    /// Croatian scores 0.48 Croatian and 0.47 Bosnian (Serbian, which
    /// TalkBank writes in Latin script, is read by the Croatian model), and a paragraph of
    /// Danish 0.56 Danish and 0.31 Bokmal. Treating each family as one
    /// language keeps a `hrv` file read as Bosnian, or a `dan` file read as
    /// Bokmal, from being reported as undeclared.
    #[must_use]
    pub const fn kinship(self) -> Kinship {
        match self.0 {
            Language::Bosnian | Language::Croatian => Kinship::BosnianCroatian,
            Language::Danish | Language::Bokmal => Kinship::DanishNorwegian,
            Language::Afrikaans
            | Language::Arabic
            | Language::Basque
            | Language::Bulgarian
            | Language::Catalan
            | Language::Chinese
            | Language::Czech
            | Language::Dutch
            | Language::English
            | Language::Estonian
            | Language::Finnish
            | Language::French
            | Language::Georgian
            | Language::German
            | Language::Greek
            | Language::Hebrew
            | Language::Hindi
            | Language::Hungarian
            | Language::Icelandic
            | Language::Indonesian
            | Language::Irish
            | Language::Italian
            | Language::Japanese
            | Language::Kazakh
            | Language::Korean
            | Language::Latin
            | Language::Marathi
            | Language::Persian
            | Language::Polish
            | Language::Portuguese
            | Language::Punjabi
            | Language::Romanian
            | Language::Russian
            | Language::Slovene
            | Language::Sotho
            | Language::Spanish
            | Language::Swahili
            | Language::Swedish
            | Language::Tagalog
            | Language::Tamil
            | Language::Telugu
            | Language::Thai
            | Language::Tswana
            | Language::Turkish
            | Language::Ukrainian
            | Language::Vietnamese
            | Language::Welsh => Kinship::Alone(self),
        }
    }
}

impl Serialize for Detectable {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(&self.code())
    }
}

/// Languages the open detector scores as one, so a score for any member
/// counts for the family.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kinship {
    /// A language the open detector separates from every other.
    Alone(Detectable),
    /// Bosnian and Croatian (and Serbian, which `srp` reads as Croatian).
    BosnianCroatian,
    /// Danish and Norwegian Bokmal.
    DanishNorwegian,
}

/// How one declared CHAT language code meets the detector.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Coverage {
    /// The detector names this language (directly, or through an alias:
    /// `nor` reads as Bokmal, `pes` as Persian and `srp` as Croatian).
    Detected(Detectable),
    /// A Sinitic code (`zho`, `yue`, `nan`, `hak`, `wuu`). The detector has
    /// one Chinese model for all of them, so a Han-script detection stands
    /// for whichever of these the file declares, and is undecidable between
    /// two of them.
    Sinitic,
    /// The detector has no model for this code; it is named in the report,
    /// never guessed.
    Unsupported,
}

impl Coverage {
    /// The detector language a declared code is judged by, if any.
    #[must_use]
    pub const fn detectable(self) -> Option<Detectable> {
        match self {
            Self::Detected(language) => Some(language),
            Self::Sinitic => Some(Detectable::CHINESE),
            Self::Unsupported => None,
        }
    }
}

/// How the declared code `code` meets the detector.
///
/// The Sinitic codes and the three aliases are the rules; every other code is
/// detected exactly when lingua has an enabled language of that ISO 639-3
/// code (its code enum, like its language enum, has variants only for
/// enabled features).
#[must_use]
pub fn coverage(code: &LanguageCode) -> Coverage {
    match code.as_str() {
        "zho" | "yue" | "nan" | "hak" | "wuu" => Coverage::Sinitic,
        // Norwegian (the macrolanguage) is read as Bokmal, the written
        // standard lingua models.
        "nor" => Coverage::Detected(Detectable(Language::Bokmal)),
        // Iranian Persian is read as lingua's Persian.
        "pes" => Coverage::Detected(Detectable(Language::Persian)),
        // Serbian is read by the Croatian model: lingua's Serbian model
        // reads only Cyrillic, and none of the 128 corpus files declaring
        // `srp` has a Cyrillic main tier (counted 2026-12-03); the Latin
        // spelling of Serbian is what the Croatian model knows.
        "srp" => Coverage::Detected(Detectable(Language::Croatian)),
        other => match other.parse::<IsoCode639_3>() {
            Ok(iso) => Language::all()
                .into_iter()
                .find(|language| language.iso_code_639_3() == iso)
                .map_or(Coverage::Unsupported, |language| {
                    Coverage::Detected(Detectable(language))
                }),
            Err(_) => Coverage::Unsupported,
        },
    }
}

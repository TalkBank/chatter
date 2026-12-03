//! A file's declaration, as the detector sees it.
//!
//! The detector names [`Detectable`] languages; a transcript declares CHAT
//! codes. A [`FilePlan`] is the bridge for one file, built once from its
//! declaration: which detector language each declared code is judged by, and
//! which declared code(s) a detection stands for on the way back. Two
//! declared codes can meet in one detector language (`zho` and `yue` in
//! Chinese, `nor` and `nob` in Bokmal); a detection of that language is then
//! [`Detected::OneOf`] those codes, never a guess at one of them.

use std::collections::BTreeMap;

use serde::Serialize;
use talkbank_model::model::LanguageCode;

use super::detectable::{Detectable, coverage};
use super::detector::Candidates;
use super::findings::ReadingAbstention;
use super::runs::Declared;
use super::sinitic::{CANTONESE, CantoneseEvidence};
use super::text::ScriptRule;

/// Two or more declared codes the detector reads as one language. Made only
/// by [`FilePlan`], from a group of codes that met in one detector language
/// and was not a single code.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct InseparableLanguages(Vec<LanguageCode>);

impl InseparableLanguages {
    /// Whether `code` is one of them.
    #[must_use]
    pub fn contains(&self, code: &LanguageCode) -> bool {
        self.0.contains(code)
    }

    /// The codes, in declaration order.
    pub fn iter(&self) -> impl Iterator<Item = &LanguageCode> {
        self.0.iter()
    }
}

/// What a detection means in one file: the declared language it names.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Detected {
    /// One declared language.
    Language(LanguageCode),
    /// One of several declared languages the detector cannot tell apart.
    OneOf(InseparableLanguages),
    /// A language this file does not declare. A per-file detector chooses
    /// only among the declared languages, so this is a detector that
    /// answered outside its candidates; it is reported, not trusted.
    Outside(Detectable),
}

/// Which declared code(s) one detector language stands for in a file.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Reading {
    One(LanguageCode),
    Inseparable(InseparableLanguages),
}

/// How the primary language meets the detector, decided once with the plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum PrimaryReading {
    /// The detector names it, alone.
    Judged,
    /// The detector reads it as one of several declared languages.
    Inseparable(InseparableLanguages),
    /// The detector has no model for it.
    Unsupported(LanguageCode),
}

/// One file's declaration, mapped onto the detector once.
#[derive(Clone, Debug)]
pub(super) struct FilePlan {
    declared: Declared,
    readings: BTreeMap<Detectable, Reading>,
    primary: PrimaryReading,
    unsupported: Vec<LanguageCode>,
    /// Which scripts this file's models can judge (the first declared
    /// language whose model cannot read Latin script, if any).
    scripts: ScriptRule,
}

impl FilePlan {
    /// Map `declared` onto the detector.
    pub(super) fn of(declared: Declared) -> Self {
        let mut grouped: BTreeMap<Detectable, Vec<LanguageCode>> = BTreeMap::new();
        let mut unsupported = Vec::new();
        let mut scripts = ScriptRule::AnyScript;
        for code in declared.iter() {
            match coverage(code).detectable() {
                Some(language) => {
                    if !language.reads_latin() && scripts == ScriptRule::AnyScript {
                        scripts = ScriptRule::NoLatinFor(code.clone());
                    }
                    grouped.entry(language).or_default().push(code.clone());
                }
                None => unsupported.push(code.clone()),
            }
        }
        let mut readings = BTreeMap::new();
        for (language, codes) in grouped {
            // Each group holds at least one code, the one that created it.
            let reading = match <[LanguageCode; 1]>::try_from(codes) {
                Ok([code]) => Reading::One(code),
                Err(codes) => Reading::Inseparable(InseparableLanguages(codes)),
            };
            readings.insert(language, reading);
        }
        // Every code with a detector language is in exactly one group, so
        // the primary has no reading exactly when the detector lacks it.
        let primary = match coverage(declared.primary())
            .detectable()
            .and_then(|language| readings.get(&language))
        {
            None => PrimaryReading::Unsupported(declared.primary().clone()),
            Some(Reading::One(_)) => PrimaryReading::Judged,
            Some(Reading::Inseparable(languages)) => PrimaryReading::Inseparable(languages.clone()),
        };
        Self {
            declared,
            readings,
            primary,
            unsupported,
            scripts,
        }
    }

    /// Which scripts this file's models can judge: what every
    /// [`super::text::RunText::judgeable`] call in the file is given.
    pub(super) const fn scripts(&self) -> &ScriptRule {
        &self.scripts
    }

    /// How the primary language meets the detector.
    pub(super) const fn primary(&self) -> &PrimaryReading {
        &self.primary
    }

    /// The declaration.
    pub(super) const fn declared(&self) -> &Declared {
        &self.declared
    }

    /// Declared codes the detector has no model for, in declaration order.
    pub(super) fn unsupported(&self) -> &[LanguageCode] {
        &self.unsupported
    }

    /// The languages a per-file detector chooses among, when the declaration
    /// names any the detector models.
    pub(super) fn candidates(&self) -> Option<Candidates> {
        Candidates::of(self.readings.keys().copied())
    }

    /// Admit a run labelled `code` for judging, or say why it cannot be.
    pub(super) fn admit_label(&self, code: &LanguageCode) -> Result<(), ReadingAbstention> {
        match coverage(code).detectable() {
            None => Err(ReadingAbstention::Unsupported),
            Some(language) if self.readings.contains_key(&language) => Ok(()),
            Some(_) => Err(ReadingAbstention::NotDeclared),
        }
    }

    /// How many detector languages the declaration names.
    pub(super) fn detectable_count(&self) -> usize {
        self.readings.len()
    }

    /// What a detection of `language` in `text` means in this file.
    ///
    /// The one place the Cantonese rule applies: a Han run that the
    /// detector can only call Chinese, in a file declaring `yue` beside
    /// another Sinitic code, is `yue` when it holds a Cantonese-only
    /// character, and stays undecided otherwise.
    pub(super) fn interpret(&self, language: Detectable, text: &str) -> Detected {
        match self.readings.get(&language) {
            None => Detected::Outside(language),
            Some(Reading::One(code)) => Detected::Language(code.clone()),
            Some(Reading::Inseparable(languages)) => {
                if language == Detectable::CHINESE
                    && let Some(cantonese) =
                        languages.iter().find(|code| code.as_str() == CANTONESE)
                    && CantoneseEvidence::find(text).is_some()
                {
                    return Detected::Language(cantonese.clone());
                }
                Detected::OneOf(languages.clone())
            }
        }
    }

    /// Whether `language` is, or is kin to, a declared language, for the
    /// open detector's undeclared-language check.
    pub(super) fn declares_kin_of(&self, language: Detectable) -> bool {
        self.readings
            .keys()
            .any(|declared| declared.kinship() == language.kinship())
    }
}

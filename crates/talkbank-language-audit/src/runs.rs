//! Runs of words that share one resolved language: what the detector judges.
//!
//! No CHAT walking and no language resolution happen here. Words come from
//! [`talkbank_transform::extract::collect_utterance_content`] (the `%mor` extraction every
//! NLP consumer reads), each word's language from
//! [`talkbank_transform::extract::ExtractedWord::resolve_language`], and the utterance's
//! baseline from [`talkbank_model::Utterance::baseline_language`]. This module
//! only groups: consecutive words of one utterance whose language AND whose
//! reason for that language agree form one run.

use std::num::NonZeroUsize;

use serde::Serialize;
use talkbank_model::alignment::helpers::PositionalDomain;
use talkbank_model::model::{
    DeclaredLanguagesRef, LanguageCode, LanguageDeclarationError, NonEmptyVec,
};
use talkbank_model::validation::LanguageResolution;
use talkbank_model::{GoverningMarkKind, SourceIndex, UtteranceLanguage};

use super::text::RunText;
use talkbank_transform::ErrorFreeSourceChat;
use talkbank_transform::extract::{ExtractedWord, collect_utterance_content};

/// Why a run has the language it is labelled with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Provenance {
    /// No mark: the utterance is in the file's primary language by default.
    Default,
    /// A `[- code]` precode on the utterance.
    Precode,
    /// The word's own `@s` or `@s:code`.
    WordMark,
    /// An enclosing `<...> [@s:code]` span.
    Span,
}

/// A run's language and why it has it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RunLabel {
    /// Why.
    pub provenance: Provenance,
    /// The resolved language.
    pub code: LanguageCode,
}

/// One run of words sharing a label.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DetectionRun {
    label: RunLabel,
    text: RunText,
    line: Option<NonZeroUsize>,
}

impl DetectionRun {
    /// The run's label.
    #[must_use]
    pub const fn label(&self) -> &RunLabel {
        &self.label
    }

    /// Its cleaned text.
    #[must_use]
    pub const fn text(&self) -> &RunText {
        &self.text
    }

    /// The 1-based line of its utterance's main tier; `None` only for an
    /// utterance the model does not place (a parsed file places every one).
    #[must_use]
    pub const fn line(&self) -> Option<NonZeroUsize> {
        self.line
    }
}

/// Why a transcript's `@Languages` declaration could not be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DeclarationProblem {
    /// No `@Languages` header.
    Absent,
    /// A `@Languages` header that could not be read.
    Rejected,
    /// A `@Languages` header with no codes.
    Empty,
    /// More than one `@Languages` header.
    Repeated,
}

impl From<LanguageDeclarationError> for DeclarationProblem {
    /// Total: one problem per refusal, nothing invented.
    fn from(error: LanguageDeclarationError) -> Self {
        match error {
            LanguageDeclarationError::Absent => Self::Absent,
            LanguageDeclarationError::Rejected => Self::Rejected,
            LanguageDeclarationError::Empty => Self::Empty,
            LanguageDeclarationError::Repeated => Self::Repeated,
        }
    }
}

/// The declared languages of a transcript, primary first, each once.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct Declared(NonEmptyVec<LanguageCode>);

impl Declared {
    /// The declaration, with any repeated code kept at its first place.
    fn of(declared: DeclaredLanguagesRef<'_>) -> Self {
        let mut codes = NonEmptyVec::new(declared.primary().clone(), []);
        for code in declared.additional() {
            if !codes.contains(code) {
                codes.push(code.clone());
            }
        }
        Self(codes)
    }

    /// The primary language.
    #[must_use]
    pub fn primary(&self) -> &LanguageCode {
        self.0.first()
    }

    /// Every declared code, primary first.
    pub fn iter(&self) -> impl Iterator<Item = &LanguageCode> {
        self.0.iter()
    }
}

/// A transcript's runs, in file order, with its declaration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TranscriptRuns {
    pub(super) declared: Declared,
    pub(super) runs: Vec<DetectionRun>,
    /// Extracted words with no single resolved language (`@s:eng+spa`,
    /// `@s:eng&spa`, or a mark that could not be resolved). They end a run
    /// and are counted, never judged.
    pub(super) unlabelled_words: usize,
}

impl TranscriptRuns {
    /// The `@Languages` declaration, primary first.
    #[must_use]
    pub const fn declared(&self) -> &Declared {
        &self.declared
    }

    /// The runs, in file order: what any detector, lingua or another, is
    /// asked about.
    #[must_use]
    pub fn runs(&self) -> &[DetectionRun] {
        &self.runs
    }

    /// Group `file`'s words into runs.
    ///
    /// # Errors
    /// The transcript's `@Languages` declaration cannot be used, so no word
    /// has a language to check.
    pub fn of(file: &ErrorFreeSourceChat<'_>) -> Result<Self, DeclarationProblem> {
        let document = file.document();
        let declaration = document.language_declaration()?;
        let index = SourceIndex::new(file.source());
        let mut runs = Vec::new();
        let mut unlabelled_words = 0;
        let mut words = Vec::new();
        for utterance in document.utterances() {
            let line = utterance
                .main
                .location
                .span()
                .map(|span| index.position_of(span.start()).line);
            let baseline = utterance.baseline_language(Ok(declaration));
            words.clear();
            collect_utterance_content(
                &utterance.main.content.content,
                PositionalDomain::Mor,
                &mut words,
            );
            let labelled: Vec<(Option<RunLabel>, &str)> = words
                .iter()
                .map(|word| (label_of(word, &baseline, declaration), word.text.as_str()))
                .collect();
            // A run is a maximal stretch of equal labels; a stretch with no
            // label is counted, never judged.
            for stretch in labelled.chunk_by(|a, b| a.0 == b.0) {
                match stretch.first() {
                    Some((Some(label), _)) => runs.push(DetectionRun {
                        label: label.clone(),
                        text: RunText::of_words(stretch.iter().map(|(_, text)| *text)),
                        line,
                    }),
                    Some((None, _)) => unlabelled_words += stretch.len(),
                    // `chunk_by` never yields an empty stretch.
                    None => {}
                }
            }
        }
        Ok(Self {
            declared: Declared::of(declaration),
            runs,
            unlabelled_words,
        })
    }
}

/// A word's label: its single resolved language and why it has it, or
/// `None` when it has no single language.
fn label_of(
    word: &ExtractedWord,
    baseline: &UtteranceLanguage,
    declaration: DeclaredLanguagesRef<'_>,
) -> Option<RunLabel> {
    let provenance = match (word.language_kind(), baseline) {
        (GoverningMarkKind::Own, _) => Provenance::WordMark,
        (GoverningMarkKind::Span, _) => Provenance::Span,
        (GoverningMarkKind::Utterance, UtteranceLanguage::ResolvedDefault { .. }) => {
            Provenance::Default
        }
        (GoverningMarkKind::Utterance, UtteranceLanguage::ResolvedTierScoped { .. }) => {
            Provenance::Precode
        }
        // An admitted declaration always yields a baseline; nothing to label.
        (GoverningMarkKind::Utterance, UtteranceLanguage::Unresolved) => return None,
    };
    match word
        .resolve_language(baseline.code(), declaration)
        .resolution
    {
        LanguageResolution::Single(code) => Some(RunLabel { provenance, code }),
        LanguageResolution::Multiple(_)
        | LanguageResolution::Ambiguous(_)
        | LanguageResolution::Unresolved => None,
    }
}

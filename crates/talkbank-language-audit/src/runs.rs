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
    DeclaredLanguagesRef, DeclaredRole, LanguageCode, LanguageDeclarationError, NonEmptyVec,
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

/// What a `[- code]` precode's code is in the file's declaration.
///
/// `Primary` is the redundant precode (E780): it names the language every
/// unmarked utterance is already in. The role is the model's own decision
/// ([`DeclaredLanguagesRef::member`]); this only adds the undeclared case.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PrecodeRole {
    /// The first `@Languages` code: the precode is redundant (E780).
    Primary,
    /// The second code: what a bare `@s` switches to from the primary.
    Secondary,
    /// A later code.
    Further,
    /// A code `@Languages` does not declare (E755).
    Undeclared,
}

impl PrecodeRole {
    /// The role of `code` in `declaration`.
    fn of(code: &LanguageCode, declaration: DeclaredLanguagesRef<'_>) -> Self {
        match declaration
            .member(code)
            .map(talkbank_model::model::DeclaredLanguage::role)
        {
            Some(DeclaredRole::Primary) => Self::Primary,
            Some(DeclaredRole::Secondary) => Self::Secondary,
            Some(DeclaredRole::Further) => Self::Further,
            None => Self::Undeclared,
        }
    }
}

/// One utterance with a `[- code]` precode, and the words it governs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrecodedUtterance {
    /// The 1-based line of the precode token itself.
    pub(super) line: NonZeroUsize,
    /// The code it names.
    pub(super) code: LanguageCode,
    /// The code's role in the declaration.
    pub(super) role: PrecodeRole,
    /// The words the precode governs (not those under their own `@s` or a
    /// span), joined in order: what the detector reads.
    pub(super) text: RunText,
}

/// One utterance with no precode, and the words in the language in force.
///
/// What the unmarked reading (`--format unmarked`) judges: whether an
/// utterance that claims, by having no precode, to be in the primary
/// language really is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnmarkedUtterance {
    /// The 1-based line of its main tier (`*SPK:`).
    pub(super) line: NonZeroUsize,
    /// The words in the language in force (not those under their own `@s`
    /// or a span), joined in order: what the detector reads.
    pub(super) text: RunText,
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
    /// Every utterance with a precode, in file order.
    pub(super) precoded: Vec<PrecodedUtterance>,
    /// Precodes the model holds without a source position, so with no line
    /// to report. A parsed file places every precode; counted, not dropped.
    pub(super) unplaced_precodes: usize,
    /// Every utterance with no precode, in file order.
    pub(super) unmarked: Vec<UnmarkedUtterance>,
    /// Utterances with no precode and no source position; counted, not
    /// dropped.
    pub(super) unplaced_unmarked: usize,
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
        let mut precoded = Vec::new();
        let mut unplaced_precodes = 0;
        let mut unmarked = Vec::new();
        let mut unplaced_unmarked = 0;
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
            // The words the utterance's own language governs: those whose
            // label has `governing` provenance (Precode under a precode,
            // Default without one).
            let governed = |governing: Provenance| {
                RunText::of_words(labelled.iter().filter_map(move |(label, text)| {
                    match label.as_ref().map(|label| label.provenance) {
                        Some(provenance) if provenance == governing => Some(*text),
                        Some(_) | None => None,
                    }
                }))
            };
            match &utterance.main.content.language_code {
                Some(precode) => {
                    let placed = precode
                        .location
                        .span()
                        .map(|span| index.position_of(span.start()).line);
                    match placed {
                        Some(line) => precoded.push(PrecodedUtterance {
                            line,
                            code: precode.code.clone(),
                            role: PrecodeRole::of(&precode.code, declaration),
                            text: governed(Provenance::Precode),
                        }),
                        None => unplaced_precodes += 1,
                    }
                }
                None => match line {
                    Some(line) => unmarked.push(UnmarkedUtterance {
                        line,
                        text: governed(Provenance::Default),
                    }),
                    None => unplaced_unmarked += 1,
                },
            }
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
            precoded,
            unplaced_precodes,
            unmarked,
            unplaced_unmarked,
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

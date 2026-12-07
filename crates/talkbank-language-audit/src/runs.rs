//! Runs of words that share one resolved language: what the detector judges.
//!
//! No CHAT walking and no language resolution happen here. Words come from
//! [`talkbank_transform::extract::visit_utterance_words`] (the `%mor` extraction every
//! NLP consumer reads), each word's language from
//! [`talkbank_transform::extract::ExtractedWord::resolve_language`], and the utterance's
//! baseline from [`talkbank_model::Utterance::baseline_language`], and each
//! utterance's line from [`ErrorFreeSourceChat::utterances_at_lines`], the one key the repairs read
//! too. This module only groups: consecutive words of one utterance whose
//! language AND whose reason for that language agree form one run.
//!
//! One walk ([`walk`]) labels each utterance's words; what is collected from
//! it depends on the check asked for, and nothing else is built: the runs
//! ([`TranscriptRuns`]), the precoded utterances ([`PrecodedUtterances`]),
//! the unmarked ones ([`UnmarkedUtterances`]), or what a comparison of
//! `@Languages` orders reads ([`OrderInputs`]). Runs are grouped in one
//! place ([`LabelledUtterance::group`]) whichever collector asks.

use serde::Serialize;
use talkbank_model::alignment::helpers::PositionalDomain;
use talkbank_model::model::{
    DeclaredLanguagesRef, DeclaredRole, LanguageCode, LanguageDeclarationError, NonEmptyVec,
    Utterance,
};
use talkbank_model::validation::LanguageResolution;
use talkbank_model::{GoverningMarkKind, ShortcutScope, UtteranceLanguage};

use super::text::RunText;
use talkbank_transform::ErrorFreeSourceChat;
use talkbank_transform::extract::{ExtractedWord, visit_utterance_words};
use talkbank_transform::language_vetting::{MainTierLine, UnlocatedUtterance};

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
    line: MainTierLine,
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

    /// The main-tier line of its utterance.
    #[must_use]
    pub const fn line(&self) -> MainTierLine {
        self.line
    }
}

/// One utterance with a `[- code]` precode, and the words it governs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrecodedUtterance {
    /// Its main-tier line.
    pub(super) line: MainTierLine,
    /// The code the precode names.
    pub(super) code: LanguageCode,
    /// The code's role in the declaration, from the model's one role owner
    /// ([`DeclaredLanguagesRef::member`]); `None` for a code `@Languages`
    /// does not declare (E755). `Primary` is the redundant precode (W780).
    pub(super) role: Option<DeclaredRole>,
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
    /// Its main-tier line.
    pub(super) line: MainTierLine,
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

    /// The codes, primary first, each once.
    pub(super) const fn codes(&self) -> &NonEmptyVec<LanguageCode> {
        &self.0
    }
}

/// Why a transcript's words could not be grouped.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum RunsRefusal {
    /// The transcript's `@Languages` declaration cannot be used, so no word
    /// has a language to check.
    #[error("no usable @Languages declaration: {0:?}")]
    Declaration(DeclarationProblem),
    /// An utterance has no line: a parser defect, never a property of the
    /// file.
    #[error(transparent)]
    Unlocated(#[from] UnlocatedUtterance),
}

impl From<LanguageDeclarationError> for RunsRefusal {
    fn from(error: LanguageDeclarationError) -> Self {
        Self::Declaration(error.into())
    }
}

/// One utterance as the walk hands it to a collector: its line, the
/// utterance, its words with their labels, and the declaration.
struct LabelledUtterance<'f, 'w> {
    line: MainTierLine,
    utterance: &'f Utterance,
    labelled: &'w mut Vec<LabelledWord>,
    declaration: DeclaredLanguagesRef<'f>,
}

struct LabelledWord {
    label: Option<RunLabel>,
    word: ExtractedWord,
}

impl<'w> LabelledUtterance<'_, 'w> {
    /// The words the utterance's own language governs: those whose label
    /// has `governing` provenance (Precode under a precode, Default without
    /// one).
    fn governed(&self, governing: Provenance) -> RunText {
        RunText::of_words(self.labelled.iter().filter_map(|entry| {
            match entry.label.as_ref().map(|label| label.provenance) {
                Some(provenance) if provenance == governing => Some(entry.word.text.as_str()),
                Some(_) | None => None,
            }
        }))
    }

    /// THE run grouping: hand each maximal stretch of equal labels to `run`
    /// as one run, and return how many words had no label (a stretch with
    /// no label is counted, never judged).
    fn group(&self, mut run: impl FnMut(DetectionRun)) -> usize {
        let mut unlabelled_words = 0;
        for stretch in self.labelled.chunk_by(|a, b| a.label == b.label) {
            match stretch.first() {
                Some(LabelledWord {
                    label: Some(label), ..
                }) => run(DetectionRun {
                    label: label.clone(),
                    text: RunText::of_words(stretch.iter().map(|entry| entry.word.text.as_str())),
                    line: self.line,
                }),
                Some(LabelledWord { label: None, .. }) => unlabelled_words += stretch.len(),
                // `chunk_by` never yields an empty stretch.
                None => {}
            }
        }
        unlabelled_words
    }
    /// Retain selected words after grouping, leaving the scratch allocation
    /// available for the next utterance.
    fn into_words(self) -> impl Iterator<Item = ExtractedWord> + 'w {
        self.labelled.drain(..).map(|entry| entry.word)
    }
}

/// Label every word of every utterance of `file` and hand each utterance to
/// `visit`, in file order; return the declaration.
///
/// # Errors
/// The declaration cannot be used, or an utterance has no line.
fn walk<'f>(
    file: &'f ErrorFreeSourceChat<'_>,
    mut visit: impl FnMut(LabelledUtterance<'f, '_>),
) -> Result<Declared, RunsRefusal> {
    let document = file.document();
    let declaration = document.language_declaration()?;
    let mut labelled = Vec::new();
    for located in file.utterances_at_lines() {
        let located = located?;
        let utterance = located.utterance();
        let baseline = utterance.baseline_language(Ok(declaration));
        labelled.clear();
        visit_utterance_words(
            &utterance.main.content.content,
            PositionalDomain::Mor,
            |word| {
                labelled.push(LabelledWord {
                    label: label_of(&word, &baseline, declaration),
                    word,
                });
            },
        );
        visit(LabelledUtterance {
            line: located.line(),
            utterance,
            labelled: &mut labelled,
            declaration,
        });
    }
    Ok(Declared::of(declaration))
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
    /// The declaration cannot be used, or an utterance has no line.
    pub fn of(file: &ErrorFreeSourceChat<'_>) -> Result<Self, RunsRefusal> {
        let mut runs = Vec::new();
        let mut unlabelled_words = 0;
        let declared = walk(file, |utterance| {
            unlabelled_words += utterance.group(|run| runs.push(run));
        })?;
        Ok(Self {
            declared,
            runs,
            unlabelled_words,
        })
    }
}

/// Every utterance of a transcript with a precode, in file order, with its
/// declaration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrecodedUtterances {
    pub(super) declared: Declared,
    pub(super) utterances: Vec<PrecodedUtterance>,
}

impl PrecodedUtterances {
    /// Collect `file`'s precoded utterances.
    ///
    /// # Errors
    /// The declaration cannot be used, or an utterance has no line.
    pub fn of(file: &ErrorFreeSourceChat<'_>) -> Result<Self, RunsRefusal> {
        let mut utterances = Vec::new();
        let declared = walk(file, |utterance| {
            if let Some(precode) = &utterance.utterance.main.content.language_code {
                utterances.push(PrecodedUtterance {
                    line: utterance.line,
                    code: precode.code.clone(),
                    role: utterance
                        .declaration
                        .member(&precode.code)
                        .map(talkbank_model::model::DeclaredLanguage::role),
                    text: utterance.governed(Provenance::Precode),
                });
            }
        })?;
        Ok(Self {
            declared,
            utterances,
        })
    }
}

/// Every utterance of a transcript with no precode, in file order, with its
/// declaration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnmarkedUtterances {
    pub(super) declared: Declared,
    pub(super) utterances: Vec<UnmarkedUtterance>,
}

impl UnmarkedUtterances {
    /// Collect `file`'s unmarked utterances.
    ///
    /// # Errors
    /// The declaration cannot be used, or an utterance has no line.
    pub fn of(file: &ErrorFreeSourceChat<'_>) -> Result<Self, RunsRefusal> {
        let mut utterances = Vec::new();
        let declared = walk(file, |utterance| {
            if utterance.utterance.main.content.language_code.is_none() {
                utterances.push(UnmarkedUtterance {
                    line: utterance.line,
                    text: utterance.governed(Provenance::Default),
                });
            }
        })?;
        Ok(Self {
            declared,
            utterances,
        })
    }
}

/// One word governed by a bare `@s` (its own `word@s`, or an enclosing
/// `<...> [@s]` span), kept with its utterance so that what it resolves to
/// can be asked under any `@Languages` order ([`Self::under`]).
#[derive(Clone, Debug)]
pub(crate) struct ShortcutWord<'f> {
    /// Its utterance's main-tier line.
    pub(super) line: MainTierLine,
    /// Where the bare `@s` sits.
    pub(super) scope: ShortcutScope,
    /// The word's cleaned text: what the detector reads.
    pub(super) text: RunText,
    utterance: &'f Utterance,
    word: ExtractedWord,
}

/// What one bare-`@s` word is in under one `@Languages` order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ShortcutResolution {
    /// The utterance's language under the order (its precode, or the
    /// order's first code).
    pub(super) utterance: UtteranceLanguage,
    /// The word's single language under the order; `None` when it has
    /// none (a bare `@s` in an utterance whose language is a third or later
    /// code: E248).
    pub(super) word: Option<LanguageCode>,
}

impl ShortcutWord<'_> {
    /// What this word is in under `declaration`, by the model's one
    /// resolution: the utterance's baseline under it
    /// ([`Utterance::baseline_language`]), then the word's governing mark
    /// ([`ExtractedWord::resolve_language`]).
    pub(super) fn under(&self, declaration: DeclaredLanguagesRef<'_>) -> ShortcutResolution {
        let utterance = self.utterance.baseline_language(Ok(declaration));
        let word = match self
            .word
            .resolve_language(utterance.code(), declaration)
            .resolution
        {
            LanguageResolution::Single(code) => Some(code),
            LanguageResolution::Multiple(_)
            | LanguageResolution::Ambiguous(_)
            | LanguageResolution::Unresolved => None,
        };
        ShortcutResolution { utterance, word }
    }
}

/// What a comparison of `@Languages` orders reads from one transcript.
///
/// Two kinds of computed language change with the order, and nothing else
/// does: every unmarked run is in the order's first code, and every
/// bare-`@s` word is in whatever its order makes it. Precoded words and
/// words with an explicit `@s:code` are in the same language under every
/// order, so they cannot tell orders apart and are not collected.
#[derive(Clone, Debug)]
pub(crate) struct OrderInputs<'f> {
    pub(super) declared: Declared,
    /// The runs the one run grouping labels `Default`: whatever the order,
    /// the same words group the same way, since a `Default` run ends at
    /// every word that is not unmarked.
    pub(super) unmarked_runs: Vec<DetectionRun>,
    /// Every bare-`@s` word, in file order.
    pub(super) shortcut_words: Vec<ShortcutWord<'f>>,
}

impl<'f> OrderInputs<'f> {
    /// Collect `file`'s unmarked runs and bare-`@s` words.
    ///
    /// # Errors
    /// The declaration cannot be used, or an utterance has no line.
    pub(crate) fn of(file: &'f ErrorFreeSourceChat<'_>) -> Result<Self, RunsRefusal> {
        let mut unmarked_runs = Vec::new();
        let mut shortcut_words = Vec::new();
        let declared = walk(file, |utterance| {
            utterance.group(|run| match run.label.provenance {
                Provenance::Default => unmarked_runs.push(run),
                Provenance::Precode | Provenance::WordMark | Provenance::Span => {}
            });
            let line = utterance.line;
            let source_utterance = utterance.utterance;
            for word in utterance.into_words() {
                if let Some(scope) = word.shortcut() {
                    shortcut_words.push(ShortcutWord {
                        line,
                        scope,
                        text: RunText::of_words(std::iter::once(word.text.as_str())),
                        utterance: source_utterance,
                        word,
                    });
                }
            }
        })?;
        Ok(Self {
            declared,
            unmarked_runs,
            shortcut_words,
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

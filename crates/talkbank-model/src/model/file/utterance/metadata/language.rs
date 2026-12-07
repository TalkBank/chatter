//! Completed language observations borrow the structure and declaration they read.

use std::convert::Infallible;
use std::ops::ControlFlow;

use serde::{Serialize, Serializer, ser::SerializeSeq};

use super::super::Utterance;
use crate::model::language_metadata::{LanguageMetadataWire, WordLanguageInfo, WordLanguages};
use crate::model::{ChatFile, DeclaredLanguagesRef, LanguageDeclarationError};
use crate::validation::word::language::{
    GoverningMarker, LanguageResolution, LanguageResolutionScope,
};
use crate::{LanguageMetadata, UtteranceLanguage};

/// Completed baseline and per-word resolution for one immutable utterance.
///
/// The private producer computes both payloads together from the retained
/// utterance and declaration. Holding this owner prevents editing either input.
/// Resolution records unresolved outcomes without claiming model validity.
#[derive(Debug)]
#[talkbank_derive::chat_model(infrastructure)]
pub struct ResolvedUtteranceLanguages<'input> {
    input: UtteranceLanguageInput<'input>,
    metadata: LanguageMetadata,
}

impl<'input> ResolvedUtteranceLanguages<'input> {
    /// The exact utterance whose words were resolved.
    #[must_use]
    pub const fn utterance(&self) -> &'input Utterance {
        self.input.utterance
    }

    /// The admitted declaration or its actual refusal.
    pub const fn declaration(
        &self,
    ) -> Result<DeclaredLanguagesRef<'input>, LanguageDeclarationError> {
        self.input.declaration
    }

    /// Completed baseline resolution, including its provenance.
    #[must_use]
    pub const fn baseline(&self) -> &UtteranceLanguage {
        &self.input.baseline
    }

    /// Completed per-word assignments in canonical traversal order.
    #[must_use]
    pub const fn metadata(&self) -> &LanguageMetadata {
        &self.metadata
    }

    /// Detach owned result values, consuming their association with the inputs.
    #[must_use]
    pub fn into_parts(self) -> (UtteranceLanguage, LanguageMetadata) {
        (self.input.baseline, self.metadata)
    }
}

/// Completed language analysis tied to the document's actual current headers.
///
/// Declaration selection runs once. Each utterance is resolved once and its
/// result is retained for repeated readers. The immutable borrow excludes
/// header, order and tier edits while any observation is held. It lends no
/// document back: an analysis of a parse's read-only view
/// ([`crate::ReadOnlyChatFile::analyze_languages`]) must not become a
/// `&ChatFile` of that parse, which would clone into an editable file
/// without the parse's recovery records.
#[derive(Debug)]
#[talkbank_derive::chat_model(infrastructure)]
pub struct DocumentLanguages<'file> {
    declaration: Result<DeclaredLanguagesRef<'file>, LanguageDeclarationError>,
    utterances: Vec<ResolvedUtteranceLanguages<'file>>,
}

impl<'file> DocumentLanguages<'file> {
    /// The declaration selected once from this document's headers.
    pub const fn declaration(
        &self,
    ) -> Result<DeclaredLanguagesRef<'file>, LanguageDeclarationError> {
        self.declaration
    }

    /// Borrow retained results without walking the source words again.
    pub fn utterances(&self) -> impl ExactSizeIterator<Item = &ResolvedUtteranceLanguages<'file>> {
        self.utterances.iter()
    }
}

impl ChatFile {
    /// Resolve language assignments from this immutable document once.
    ///
    /// Default language comes from the same nonempty declaration used for
    /// shortcut and membership resolution. Repeated, rejected, empty and absent
    /// declarations retain their refusal and supply no invented default.
    #[must_use]
    pub fn analyze_languages(&self) -> DocumentLanguages<'_> {
        let declaration = self.language_declaration();
        let utterances = self
            .utterances()
            .map(|utterance| utterance.resolve_languages(declaration))
            .collect();
        DocumentLanguages {
            declaration,
            utterances,
        }
    }
}

/// Convert the language validator's resolution into its public analysis value.
fn resolution_to_metadata_languages(resolution: LanguageResolution) -> WordLanguages {
    match resolution {
        LanguageResolution::Single(code) => WordLanguages::Single(code),
        LanguageResolution::Multiple(codes) => WordLanguages::Multiple(codes),
        LanguageResolution::Ambiguous(codes) => WordLanguages::Ambiguous(codes),
        LanguageResolution::Unresolved => WordLanguages::Unresolved,
    }
}

impl Utterance {
    /// Resolve one immutable utterance under an explicit declaration observation.
    ///
    /// Fragment consumers supply their actual context. Whole-document consumers
    /// use [`ChatFile::analyze_languages`] to bind the declaration automatically.
    /// Both baseline and word assignments belong to the returned completed owner.
    #[must_use]
    pub fn resolve_languages<'input>(
        &'input self,
        declaration: Result<DeclaredLanguagesRef<'input>, LanguageDeclarationError>,
    ) -> ResolvedUtteranceLanguages<'input> {
        let input = self.language_input(declaration);
        let mut metadata = LanguageMetadata::new(input.baseline.code().cloned());
        match input.visit(|word| {
            metadata.push(word);
            ControlFlow::<Infallible>::Continue(())
        }) {
            ControlFlow::Continue(()) => ResolvedUtteranceLanguages { input, metadata },
            ControlFlow::Break(never) => match never {},
        }
    }

    /// The language this utterance's unmarked words are in, with its
    /// provenance (the declaration's primary language, or a precode), decided
    /// without resolving any word.
    ///
    /// The public face of the one baseline decision (`UtteranceBaseline`),
    /// for a consumer that walks the words itself (the language audit pairs
    /// each extracted word with the utterance's baseline) and must not
    /// re-derive "a precode if present, else the primary" by hand.
    #[must_use]
    pub fn baseline_language(
        &self,
        declaration: Result<DeclaredLanguagesRef<'_>, LanguageDeclarationError>,
    ) -> UtteranceLanguage {
        crate::model::UtteranceBaseline::of(self.main.content.language_code.as_ref(), declaration)
            .to_language()
    }

    /// Retain the actual utterance and its language site through a word traversal.
    pub(crate) fn language_input<'input>(
        &'input self,
        declaration: Result<DeclaredLanguagesRef<'input>, LanguageDeclarationError>,
    ) -> UtteranceLanguageInput<'input> {
        UtteranceLanguageInput::new(self, declaration)
    }
}

/// One source-bound language input serves owned analysis and streaming JSON.
#[derive(Debug)]
pub(crate) struct UtteranceLanguageInput<'input> {
    utterance: &'input Utterance,
    declaration: Result<DeclaredLanguagesRef<'input>, LanguageDeclarationError>,
    baseline: UtteranceLanguage,
}

impl<'input> UtteranceLanguageInput<'input> {
    fn new(
        utterance: &'input Utterance,
        declaration: Result<DeclaredLanguagesRef<'input>, LanguageDeclarationError>,
    ) -> Self {
        let baseline = utterance.baseline_language(declaration);
        Self {
            utterance,
            declaration,
            baseline,
        }
    }

    fn visit<B>(
        &self,
        mut visit: impl FnMut(WordLanguageInfo) -> ControlFlow<B>,
    ) -> ControlFlow<B> {
        let resolution = LanguageResolutionScope::new(self.baseline.code(), self.declaration);
        visit_governing_words(self.utterance, |governor| {
            let outcome = governor.resolve_in_scope(&resolution);
            let source = governor.source(&outcome.resolution, &self.baseline);
            visit(WordLanguageInfo::new(
                resolution_to_metadata_languages(outcome.resolution),
                source,
            ))
        })
    }
}

/// Visit canonical words with the mark that governs each one's language.
pub(super) fn visit_governing_words<'word, B>(
    utterance: &'word Utterance,
    mut visit: impl FnMut(GoverningMarker<'word>) -> ControlFlow<B>,
) -> ControlFlow<B> {
    use crate::alignment::helpers::{WordItem, try_walk_words_scoped};

    try_walk_words_scoped(&utterance.main.content.content, None, &mut |leaf, scope| {
        let word = match leaf {
            WordItem::Word(word) => word,
            WordItem::ReplacedWord(replaced) => &replaced.word,
            WordItem::Separator(_) => return ControlFlow::Continue(()),
        };
        visit(GoverningMarker::of(word, scope.span()))
    })
}

impl Serialize for UtteranceLanguageInput<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        LanguageMetadataWire::new(self.baseline.code(), WordAssignments(self)).serialize(serializer)
    }
}

struct WordAssignments<'frame, 'input>(&'frame UtteranceLanguageInput<'input>);

impl Serialize for WordAssignments<'_, '_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut sequence = serializer.serialize_seq(None)?;
        match self
            .0
            .visit(|word| match sequence.serialize_element(&word) {
                Ok(()) => ControlFlow::Continue(()),
                Err(error) => ControlFlow::Break(error),
            }) {
            ControlFlow::Continue(()) => sequence.end(),
            ControlFlow::Break(error) => Err(error),
        }
    }
}

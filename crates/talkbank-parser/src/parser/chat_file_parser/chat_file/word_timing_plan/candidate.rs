//! Consuming word-timing candidate phases keep their model and source context together.

use super::super::replacement::{LoweredAdmission, RemovedTier, ReplacementFailure};
use super::{WordTimingTiers, WordTimingValidation};
use crate::generated_views::ParsedSource;
use talkbank_model::model::{ChatFile, TranscriptName};
use talkbank_model::validation::{TimingRegenerationAdmission, ValidChatFile, ValidationFailure};
use talkbank_model::{ParseError, RuleSelection};

/// Source, decision inputs and receipt maps travel with every model phase.
struct CandidateContext<'source, 'name> {
    source: ParsedSource<'source>,
    name: TranscriptName<'name>,
    parse_diagnostics: Vec<ParseError>,
    tiers: WordTimingTiers,
}

/// One consuming repair candidate, including its current model or verdict.
pub(in super::super) struct WordTimingCandidate<'source, 'name, State> {
    context: CandidateContext<'source, 'name>,
    state: State,
}

/// Native input and a completed repair select distinct admission edges.
pub(in super::super) enum WordTimingInput {
    Parsed(ChatFile),
    Repaired(talkbank_model::ErrorFreeChatFile<talkbank_model::EditedChatFile>),
}

/// Validation transfers the same candidate context into its actual outcome.
pub(in super::super) enum CandidateVerdict<'source, 'name> {
    Admitted(WordTimingCandidate<'source, 'name, TimingRegenerationAdmission>),
    Rejected(WordTimingCandidate<'source, 'name, ValidationFailure>),
}

impl<'source, 'name> WordTimingCandidate<'source, 'name, WordTimingInput> {
    /// The first candidate: the document as the parse assembled it, with
    /// every word tier placed while its utterance was finished.
    pub(in super::super) fn assemble(
        lowered: LoweredAdmission<'source, WordTimingTiers>,
        name: TranscriptName<'name>,
    ) -> Self {
        let (document, source, parse_diagnostics, tiers) = lowered.into_word_parts();
        Self {
            context: CandidateContext {
                source,
                name,
                parse_diagnostics,
                tiers,
            },
            state: WordTimingInput::Parsed(document),
        }
    }

    pub(in super::super) fn validate(self) -> CandidateVerdict<'source, 'name> {
        let Self { context, state } = self;
        let attempt = match context.tiers.removed.validation {
            WordTimingValidation::Complete => state
                .validate_complete(context.name)
                .map(TimingRegenerationAdmission::Ready),
            WordTimingValidation::Regenerating => state.validate_regenerating(context.name),
        };
        match attempt {
            Ok(state) => CandidateVerdict::Admitted(WordTimingCandidate { context, state }),
            Err(state) => CandidateVerdict::Rejected(WordTimingCandidate { context, state }),
        }
    }
}

impl<'source, 'name> WordTimingCandidate<'source, 'name, ValidationFailure> {
    /// Plan against this candidate's rejection, then apply to that same model.
    pub(in super::super) fn reduce(
        self,
    ) -> Result<WordTimingCandidate<'source, 'name, WordTimingInput>, ReplacementFailure> {
        let Self {
            mut context,
            state: failure,
        } = self;
        if context.tiers.inserted.is_empty() {
            return Err(failure.into());
        }
        let planned = failure
            .into_rejection()?
            .plan(|_, diagnostics| context.tiers.attribute(diagnostics))?;
        let repaired =
            planned.apply(|document, attribution| context.tiers.apply(document, attribution))?;
        Ok(WordTimingCandidate {
            context,
            state: WordTimingInput::Repaired(repaired),
        })
    }
}

impl<'source> WordTimingCandidate<'source, '_, TimingRegenerationAdmission> {
    /// Consume the admitted owner at final source/receipt publication.
    pub(in super::super) fn into_parts(
        self,
    ) -> (
        TimingRegenerationAdmission,
        ParsedSource<'source>,
        Vec<RemovedTier>,
        Vec<ParseError>,
    ) {
        let Self { context, state } = self;
        let (removed, retained_diagnostics) = context.tiers.into_parts();
        let mut diagnostics = context.parse_diagnostics;
        diagnostics.extend(retained_diagnostics);
        (state, context.source, removed, diagnostics)
    }
}

impl WordTimingInput {
    fn validate_complete(
        self,
        name: TranscriptName<'_>,
    ) -> Result<ValidChatFile, ValidationFailure> {
        match self {
            Self::Parsed(file) => file.validate_construction(
                RuleSelection::new(),
                &talkbank_model::NullErrorSink,
                name,
            ),
            Self::Repaired(file) => {
                file.validate(RuleSelection::new(), &talkbank_model::NullErrorSink, name)
            }
        }
    }

    // The parser's own document, never a released one: the deprecation
    // addresses callers that hold a model released by `into_unchecked`.
    #[allow(deprecated)]
    fn validate_regenerating(
        self,
        name: TranscriptName<'_>,
    ) -> Result<TimingRegenerationAdmission, ValidationFailure> {
        match self {
            Self::Parsed(file) => {
                file.validate_for_timing_regeneration(&talkbank_model::NullErrorSink, name)
            }
            Self::Repaired(file) => {
                file.validate_for_timing_regeneration(&talkbank_model::NullErrorSink, name)
            }
        }
    }
}

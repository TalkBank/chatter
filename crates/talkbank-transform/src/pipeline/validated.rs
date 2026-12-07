//! Source-bound required validation and consuming writer admission: the
//! library entry points over the shared admission (`admission.rs`) for
//! sanitization, source-preserving writers and the content transforms.

use super::admission::{ValidatedParseError, admit_error_free, parse_validated_with_parser};
use crate::language_vetting::{UnlocatedUtterance, UtteranceAtLine, utterances_at_lines};
use std::borrow::Cow;
use talkbank_model::ErrorSink;
use talkbank_model::RuleSelection;
use talkbank_model::model::TranscriptName;
use talkbank_model::validation::{DeferredTimingChatFile, ValidChatFile, ValidationFailure};
use talkbank_model::{
    DocumentParser, ErrorFreeChatFile, ParseRefusal, SourceBoundParse, SourceChatFile,
    SourceTranscript,
};

/// One source parse, before its admission or release for editing.
/// The source and product can only be paired by the parser entry point.
#[derive(Debug)]
pub struct ParsedSourceChat<'source> {
    parsed: SourceBoundParse<'source>,
}

impl<'source> ParsedSourceChat<'source> {
    /// Inspect the producer's model without mutation or admission authority.
    #[must_use]
    pub const fn document(&self) -> Option<&talkbank_model::ReadOnlyChatFile> {
        self.parsed.document()
    }

    /// Display the parser's model in its exact source, if it built a document.
    /// The view is available before validation and after parser findings.
    #[must_use]
    pub fn source_transcript(&self) -> Option<SourceTranscript<'_>> {
        self.parsed.source_transcript()
    }

    /// The findings collected by this parse, including on an unbuildable input.
    #[must_use]
    pub fn diagnostics(&self) -> &[talkbank_model::ParseError] {
        self.parsed.diagnostics()
    }

    /// Admit this exact parse, including tier alignment, without reparsing.
    /// Callers cannot select a weaker policy for unchanged-output authority.
    ///
    /// The two admissions in sequence: [`Self::admit_error_free`], then
    /// [`SourceChat::admit`].
    ///
    /// # Errors
    /// The producer refused parsing or the model failed complete validation.
    pub fn admit(
        self,
        name: TranscriptName<'_>,
        errors: &impl ErrorSink,
    ) -> Result<AdmittedSourceChat<'source>, ValidatedParseError> {
        Ok(self.admit_error_free(errors)?.admit(name, errors)?)
    }

    /// Admit this exact parse as error-free, before any validation: every
    /// parse diagnostic is forwarded to `errors`, then the parse is refused
    /// for an internal failure, any Error-severity diagnostic, an unbuildable
    /// parse or a model holding a recovery node
    /// ([`ErrorFreeChatFile::admit`]'s checks). The source stays bound to
    /// the parse it produced.
    ///
    /// This is a fact about parsing, not validity: the result can still
    /// break validation rules. Index it ([`SourceChat::index`]) to
    /// read a file that parses cleanly but is not (yet) valid, or advance it
    /// to [`AdmittedSourceChat`] or [`DeferredTimingSourceChat`].
    ///
    /// # Errors
    /// The parse was refused; the refusal retains what the parser produced.
    pub fn admit_error_free(
        self,
        errors: &impl ErrorSink,
    ) -> Result<ErrorFreeSourceChat<'source>, ParseRefusal> {
        let (source, attempt) = self.parsed.into_parts();
        Ok(SourceChat {
            source: Cow::Borrowed(source),
            standing: admit_error_free(attempt, errors)?,
        })
    }

    /// Sanitize this exact source parse only after it is admitted error-free,
    /// validated under `name`, and its unedited serialization retains
    /// ordered, disjoint source-line witnesses (ignoring whitespace).
    ///
    /// Sanitization writes a copy of the transcript, so it takes the
    /// writers' input: a source with parse errors or validation errors is
    /// refused (fix it first), as are internal failures, and the redacted
    /// result is validated again before anything is written. The loss check is about source loss before
    /// intentional redaction, not CHAT validity or semantic equivalence.
    /// Every parse diagnostic is forwarded unchanged.
    ///
    /// # Errors
    /// A parse, validation, loss check or redaction refused the source or output.
    pub fn sanitize(
        self,
        name: TranscriptName<'_>,
        policy: &crate::redact::SanitizationPolicy,
        errors: &impl ErrorSink,
    ) -> Result<crate::redact::SanitizedDocument, crate::redact::SourceSanitizationError> {
        use crate::redact::SourceSanitizationError;
        let (source, attempt) = self.parsed.into_parts();
        let file = admit_error_free(attempt, errors).map_err(|refusal| match refusal {
            ParseRefusal::Internal(refusal) => {
                SourceSanitizationError::Internal(refusal.into_parts().1)
            }
            ParseRefusal::ParseErrors(_) => SourceSanitizationError::ParseErrors,
            ParseRefusal::UnreportedRecovery(refused) => {
                SourceSanitizationError::UnreportedRecovery(refused.into_recovery())
            }
        })?;
        let file = file
            .align()
            .validated(RuleSelection::new(), errors, name)
            .map_err(|failure| SourceSanitizationError::Invalid(Box::new(failure)))?;
        super::Rewrite::of(&file, source)?;
        crate::redact::sanitize(file, policy, errors)
    }
}

/// Source bytes bound to their own parse, at the standing `S` that parse has
/// been admitted to: error-free, validated with its timing deferred, or valid.
///
/// One owner for the three standings, so the source, the model view, the
/// index ([`Self::index`]) and the owned form ([`Self::into_owned`]) are
/// written once. Each standing keeps its own transitions and readers in its
/// own `impl` block below; the aliases [`ErrorFreeSourceChat`],
/// [`DeferredTimingSourceChat`] and [`AdmittedSourceChat`] name the three.
///
/// ```mermaid
/// stateDiagram-v2
///     [*] --> Parsed: parse_source_with_parser
///     Parsed --> ErrorFree: admit_error_free
///     ErrorFree --> Admitted: admit (complete validation)
///     ErrorFree --> Deferred: admit_deferring_timing
///     ErrorFree --> Indexed: index
///     Admitted --> Indexed: index
///     Deferred --> Indexed: index
/// ```
///
/// # What binds the source to its model
///
/// The fields are private, and every owner is made from a parse of these
/// bytes: [`ParsedSourceChat::admit_error_free`] and the transitions after
/// it, or [`AdmittedSourceChat::from_preservation`], which takes the
/// parser's own preservation admission. No constructor takes a source and a
/// model separately, and no caller can assert that a parse did not recover.
///
/// The pairing is exact for Chatter's own parsers. It is not a guarantee
/// against every parser: [`parse_source_with_parser`] accepts any
/// [`DocumentParser`], an open trait, so a caller-written parser can return
/// a model built from other bytes, and the index then checks only that each
/// span it reads lies inside this source on character boundaries. Sealing
/// the parser traits is a recorded follow-up (the design chapter "Admitted
/// Timing and the Indexed Source Parse").
///
/// Guards: downstream callers cannot pair a source with a model of their choosing.
/// Kind: contract
/// Not a type: this negative compiler control detects a future field visibility change that
///   would let a caller build an owner without a parse.
/// State: one downstream caller compiles with a source and a valid model and no external
///   resources.
/// Concurrency: none, the compiler checks an isolated caller.
///
/// ```compile_fail,E0451
/// # fn forge(source: &str, standing: talkbank_model::validation::ValidChatFile) {
/// let _ = talkbank_transform::SourceChat { source: source.into(), standing };
/// # }
/// ```
#[derive(Debug, Clone)]
pub struct SourceChat<'source, S: Standing> {
    /// The original bytes. Borrowed from the caller's buffer, or owned after
    /// [`Self::into_owned`]; every standing stores it the same way.
    source: Cow<'source, str>,
    /// What the parse of `source` has been admitted as.
    standing: S,
}

/// The standing of the model a [`SourceChat`] holds: one of
/// [`ErrorFreeChatFile<SourceChatFile>`] (error-free, not validated),
/// [`DeferredTimingChatFile`] (validated, timing deferred) or
/// [`ValidChatFile`] (valid).
///
/// Sealed: its supertrait is private to this crate, so the three standings
/// are the only ones. A standing is a proof made by a transition of the
/// parse, never a type a caller supplies.
pub trait Standing: standing_sealed::Sealed {}

mod standing_sealed {
    use talkbank_model::ChatFile;

    /// The private half of [`super::Standing`]: how this crate reads the
    /// model a standing holds. Unnameable outside the crate, so nothing else
    /// can implement `Standing` or call this method.
    pub trait Sealed {
        /// The model, read-only.
        fn model(&self) -> &ChatFile;
    }
}

/// Implement [`Standing`] for a standing whose model it reads.
macro_rules! standings {
    ($($standing:ty => |$this:ident| $read:expr;)*) => {
        $(
            impl standing_sealed::Sealed for $standing {
                fn model(&self) -> &talkbank_model::ChatFile {
                    let $this = self;
                    $read
                }
            }
            impl Standing for $standing {}
        )*
    };
}

standings! {
    ErrorFreeChatFile<SourceChatFile> => |file| file.document();
    DeferredTimingChatFile => |file| file.document();
    ValidChatFile => |file| file.document();
}

/// Source bytes bound to their own error-free parse: the parse recorded no
/// error and kept no recovery node, but nothing has validated it.
///
/// Made only by [`ParsedSourceChat::admit_error_free`]. From here a parse is
/// indexed ([`SourceChat::index`]), fully validated
/// ([`SourceChat::admit`]) or validated with its timing deferred
/// ([`SourceChat::admit_deferring_timing`]).
pub type ErrorFreeSourceChat<'source> = SourceChat<'source, ErrorFreeChatFile<SourceChatFile>>;

/// Source bytes bound to their parse, admitted by complete validation save
/// for the timing requirements it defers: the input a structural merge reads,
/// with its source.
///
/// Made only by [`SourceChat::admit_deferring_timing`]. Not valid: read the
/// admission through [`SourceChat::deferred`], which a merge accepts as a
/// [`talkbank_model::validation::DeferredTimingDocument`].
pub type DeferredTimingSourceChat<'source> = SourceChat<'source, DeferredTimingChatFile>;

/// Immutable source bytes coupled to the complete admission of their parse.
/// There is no constructor accepting a separately supplied model and text.
///
/// Made by [`SourceChat::admit`] (what [`ParsedSourceChat::admit`] runs) or
/// [`AdmittedSourceChat::from_preservation`].
pub type AdmittedSourceChat<'source> = SourceChat<'source, ValidChatFile>;

impl<S: Standing> SourceChat<'_, S> {
    /// The original bytes, not a serialization of the model.
    #[must_use]
    pub fn source(&self) -> &str {
        &self.source
    }

    /// The model parsed from [`Self::source`], read-only, at this owner's
    /// standing: error-free on every route, and valid only for an
    /// [`AdmittedSourceChat`].
    #[must_use]
    pub fn document(&self) -> &talkbank_model::ChatFile {
        self.standing.model()
    }

    /// Walk utterances in file order, with each main tier's line in the
    /// producing source. An unlocated utterance returns an error in its place.
    pub fn utterances_at_lines(
        &self,
    ) -> impl Iterator<Item = Result<UtteranceAtLine<&talkbank_model::Utterance>, UnlocatedUtterance>> + '_
    {
        utterances_at_lines(self.document().utterances(), self.source())
    }

    /// Own the source, keeping the standing, for storage or an asynchronous
    /// output boundary.
    #[must_use]
    pub fn into_owned(self) -> SourceChat<'static, S> {
        SourceChat {
            source: Cow::Owned(self.source.into_owned()),
            standing: self.standing,
        }
    }

    /// Consume the binding and return the original bytes, reusing owned
    /// storage. Callers needing write authority must retain the owner until
    /// that boundary.
    #[must_use]
    pub fn into_source(self) -> String {
        self.source.into_owned()
    }
}

impl<'source> SourceChat<'source, ErrorFreeChatFile<SourceChatFile>> {
    /// Warning-severity diagnostics of the parse.
    #[must_use]
    pub fn warnings(&self) -> &[talkbank_model::ParseError] {
        self.standing.warnings()
    }

    /// Validate this parse completely under the default rules and `name`,
    /// keeping the source bound to it: the transition [`ParsedSourceChat::admit`]
    /// runs after its own error-free admission. Callers cannot select a
    /// weaker policy for this unchanged-output authority.
    ///
    /// # Errors
    /// The model failed complete validation; the failure retains it.
    pub fn admit(
        self,
        name: TranscriptName<'_>,
        errors: &impl ErrorSink,
    ) -> Result<AdmittedSourceChat<'source>, ValidationFailure> {
        self.admit_with_rules(RuleSelection::new(), name, errors)
    }

    /// Align and validate this parse under `rules`: the one sequence behind
    /// [`Self::admit`] (default rules) and
    /// [`super::parse_validated_with_parser`] (caller rules).
    ///
    /// Crate-private because an [`AdmittedSourceChat`] is unchanged-output
    /// authority, which no caller may reach under a weaker policy: the
    /// caller-rules route releases only the [`ValidChatFile`], which records
    /// its rules.
    pub(super) fn admit_with_rules(
        self,
        rules: RuleSelection,
        name: TranscriptName<'_>,
        errors: &impl ErrorSink,
    ) -> Result<AdmittedSourceChat<'source>, ValidationFailure> {
        let standing = self.standing.align().validate(rules, errors, name)?;
        Ok(SourceChat {
            source: self.source,
            standing,
        })
    }

    /// Validate this parse under `rules` and `name` for a successor
    /// transform (a structural merge), with its timing requirements kept as
    /// obligations instead of findings
    /// ([`ErrorFreeChatFile::validate_deferring_timing`]), keeping the source
    /// bound to it. The source-bound counterpart of
    /// [`talkbank_model::ChatFile::validate_construction_deferring_timing`].
    ///
    /// # Errors
    /// The model is invalid for a reason other than the deferred timing
    /// requirements; the failure retains it.
    pub fn admit_deferring_timing(
        self,
        rules: RuleSelection,
        name: TranscriptName<'_>,
        errors: &impl ErrorSink,
    ) -> Result<DeferredTimingSourceChat<'source>, ValidationFailure> {
        let standing = self
            .standing
            .align()
            .validate_deferring_timing(rules, errors, name)?;
        Ok(SourceChat {
            source: self.source,
            standing,
        })
    }
}

impl SourceChat<'_, DeferredTimingChatFile> {
    /// The admission with its deferred timing obligations, read-only.
    #[must_use]
    pub const fn deferred(&self) -> &DeferredTimingChatFile {
        &self.standing
    }

    /// Consume the source binding and keep only the deferred admission.
    #[must_use]
    pub fn into_deferred(self) -> DeferredTimingChatFile {
        self.standing
    }
}

impl<'source> SourceChat<'source, ValidChatFile> {
    /// Retain complete source admission from the same producer-selected plan.
    /// Replacement admission alone cannot enter this unchanged-output boundary.
    ///
    /// ```compile_fail,E0308
    /// # use talkbank_transform::AdmittedSourceChat;
    /// # fn preserve(replacement: talkbank_parser::AdmittedReplacement<'_>) {
    /// let _ = AdmittedSourceChat::from_preservation(replacement);
    /// # }
    /// ```
    #[must_use]
    pub fn from_preservation(admitted: talkbank_parser::AdmittedPreservation<'source>) -> Self {
        let (standing, source) = admitted.into_parts();
        Self {
            source: Cow::Borrowed(source),
            standing,
        }
    }

    /// The validation proof itself, for a reader whose answer depends on
    /// the file being valid (the overlap query's admitted state).
    pub(crate) const fn valid_file(&self) -> &ValidChatFile {
        &self.standing
    }

    /// Consume the source binding and retain only model admission.
    #[must_use]
    pub fn into_valid_file(self) -> ValidChatFile {
        self.standing
    }
}

/// Parse source once, retaining an opaque source/product pair for policy
/// selection before admission. This does not certify validity or recovery.
pub fn parse_source_with_parser<'source>(
    parser: &impl DocumentParser,
    source: &'source str,
) -> ParsedSourceChat<'source> {
    ParsedSourceChat {
        parsed: SourceBoundParse::parse(parser, source),
    }
}

/// Parse content with a fresh native parser and require full validation
/// under the default rules and `name`: the input edge of the content-level
/// transforms (speaker relabeling, rediarization), which read only valid
/// transcripts because they write one.
///
/// # Errors
/// Parse errors, validation errors or an internal failure, with diagnostics.
pub fn parse_valid(
    content: &str,
    name: TranscriptName<'_>,
) -> Result<ValidChatFile, crate::PipelineError> {
    let parser = talkbank_parser::TreeSitterParser::new()
        .map_err(|e| crate::PipelineError::ParserCreation(format!("{e}")))?;
    Ok(parse_validated_with_parser(
        &parser,
        content,
        RuleSelection::new(),
        name,
        &talkbank_model::NullErrorSink,
    )?)
}

/// Parse and validate, keeping the parse proof: the writers' entry point
/// for a document that must also pass validation.
///
/// # Errors
/// The producer refused parsing or the model failed validation.
pub fn parse_error_free_validated(
    parser: &impl DocumentParser,
    content: &str,
    rules: RuleSelection,
    name: TranscriptName<'_>,
    errors: &impl ErrorSink,
) -> Result<ErrorFreeChatFile<ValidChatFile>, ValidatedParseError> {
    // The same parse and error-free admission as every source-bound route;
    // only the validation keeps the parse's warnings beside the proof.
    let error_free = parse_source_with_parser(parser, content).admit_error_free(errors)?;
    Ok(error_free.standing.align().validated(rules, errors, name)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    use talkbank_model::ReadChatFile as _;
    use talkbank_model::{ErrorCollector, NullErrorSink, RuleSelection};
    use talkbank_parser::TreeSitterParser;

    const SOURCE: &str =
        include_str!("../../../../corpus/reference/languages/eng-conversation.cha");

    // Test state pipeline-validated-state: an embedded canonical source and a malformed byte
    // string exercise the parser. Faulted admissions emit controlled diagnostics into private sinks.

    enum FaultingParser<'a> {
        Builds(&'a TreeSitterParser),
        Rejects,
    }

    impl DocumentParser for FaultingParser<'_> {
        fn parse_document(
            &self,
            source: &str,
            errors: &impl ErrorSink,
        ) -> talkbank_model::ParseOutcome<talkbank_model::LenientChatFile> {
            errors.report(tool_fault());
            match self {
                Self::Builds(parser) => parser.parse_document(source, errors),
                Self::Rejects => talkbank_model::ParseOutcome::Rejected,
            }
        }
    }

    fn tool_fault() -> talkbank_model::ParseError {
        talkbank_model::ParseError::at_span(
            talkbank_model::ErrorCode::InternalError,
            talkbank_model::Span::new(0, 1),
            "producer fault",
        )
    }

    /// Guards: Producer faults stop sanitization, source review and admission, and preserve
    ///   the producing diagnostics independently of whether a model was built.
    /// Kind: boundary
    /// Not a type: The actual diagnostic code must identify an intrinsic
    ///   fault whether the producer built the source model or returned no document.
    /// State: An authored conversation and a parser double emitting one fault at a known range.
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn internal_failure_retains_product_and_blocks_admission() {
        let parser = TreeSitterParser::new().unwrap();
        for fault in [FaultingParser::Builds(&parser), FaultingParser::Rejects] {
            let sanitizer_errors = ErrorCollector::new();
            let Err(crate::redact::SourceSanitizationError::Internal(internal)) =
                parse_source_with_parser(&fault, SOURCE).sanitize(
                    TranscriptName::Anonymous,
                    &crate::redact::SanitizationPolicy::strict(),
                    &sanitizer_errors,
                )
            else {
                panic!("intrinsic faults must keep their phase");
            };
            assert_eq!(internal.diagnostics(), &[tool_fault()]);
            assert_eq!(sanitizer_errors.into_vec(), [tool_fault()]);

            let Err(talkbank_model::SourceReviewError::ParseFailure(failure)) =
                SourceBoundParse::parse(&fault, SOURCE)
                    .review_with_policy(RuleSelection::new(), TranscriptName::Anonymous)
            else {
                panic!("a producer fault must stop source review before semantic findings");
            };
            assert_eq!(failure.diagnostics(), &[tool_fault()]);

            let sink = ErrorCollector::new();
            let result = parse_validated_with_parser(
                &fault,
                SOURCE,
                RuleSelection::new(),
                TranscriptName::Anonymous,
                &sink,
            );
            let Err(ValidatedParseError::Refused(ParseRefusal::Internal(refusal))) = result else {
                panic!("a producer fault must never become a validity verdict");
            };
            let expected = match fault {
                FaultingParser::Builds(_) => Some(SOURCE),
                FaultingParser::Rejects => None,
            };
            assert_eq!(
                refusal
                    .document()
                    .map(|file| file.unvalidated_text().into_unvalidated_string())
                    .as_deref(),
                expected
            );
            assert_eq!(refusal.failure().diagnostics(), &[tool_fault()]);
            assert_eq!(sink.into_vec(), [tool_fault()]);
        }
    }

    fn parse() -> ErrorFreeChatFile<ValidChatFile> {
        parse_error_free_validated(
            &TreeSitterParser::new().unwrap(),
            SOURCE,
            RuleSelection::new(),
            TranscriptName::Anonymous,
            &NullErrorSink,
        )
        .unwrap()
    }

    /// Guards: the combined admission retains computed alignments and refuses an emptied document after consuming validity.
    /// Kind: boundary
    /// Not a type: method availability prevents editing a checked owner, while readmission must judge the concrete edited line sequence.
    /// State: [pipeline-validated-state]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn editing_consumes_proof_and_invalid_output_cannot_regain_it() {
        let checked = parse();
        let policy = checked.validation().rules();
        let raw = checked.validation().clone().into_unchecked();

        assert!(
            raw.utterances()
                .all(|utterance| utterance.parse_health().is_unknown()
                    && utterance.alignments().is_none())
        );
        let parsed = TreeSitterParser::new().unwrap().parse_chat_file(SOURCE);
        let raw = ErrorFreeChatFile::admit(parsed).unwrap().into_document();

        assert!(
            raw.utterances()
                .all(|utterance| utterance.parse_health().is_unknown())
        );
        let edited = checked
            .into_editable()
            .admit()
            .expect("completed recovery-free edit");

        assert!(
            edited
                .utterances()
                .all(|utterance| utterance.parse_health().is_unknown()
                    && utterance.alignments().is_none())
        );
        let checked = edited
            .validated(policy, &NullErrorSink, TranscriptName::Anonymous)
            .expect("typed construction regains validity under the same policy");
        assert_eq!(checked.validation().rules(), policy);
        assert!(checked.utterances().all(|utterance| matches!(
            utterance.parse_health(),
            talkbank_model::model::ParseHealthState::Constructed
        )));
        let mut editable = checked.into_editable();
        *editable.lines_mut() = Vec::new().into();
        let completed = editable
            .admit()
            .expect("empty structure has no recovery marker");
        assert!(
            completed
                .validated(policy, &NullErrorSink, TranscriptName::Anonymous)
                .is_err()
        );
    }

    /// Guards: malformed source fails required validation and reports errors to its collector.
    /// Kind: boundary
    /// Not a type: external source bytes must be parsed and classified before any private validation proof can exist.
    /// State: [pipeline-validated-state]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn rejected_source_is_retained_even_when_caller_discards_diagnostics() {
        let errors = ErrorCollector::new();
        let result = parse_validated_with_parser(
            &TreeSitterParser::new().unwrap(),
            "not a CHAT document",
            RuleSelection::new(),
            TranscriptName::Anonymous,
            &errors,
        );
        assert!(result.is_err());
        assert!(errors.has_errors());
    }
}

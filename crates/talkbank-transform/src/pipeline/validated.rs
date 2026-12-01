//! Source-bound required validation and consuming writer admission: the
//! library entry points over the shared admission (`admission.rs`) for
//! sanitization, source-preserving writers and the content transforms.

use super::admission::{
    ValidatedParseError, admit_error_free, admit_source, parse_validated_with_parser,
};
use std::borrow::Cow;
use talkbank_model::ErrorSink;
use talkbank_model::RuleSelection;
use talkbank_model::model::TranscriptName;
use talkbank_model::validation::ValidChatFile;
use talkbank_model::{DocumentParser, ErrorFreeChatFile, ParseRefusal, SourceParseAttempt};

/// One source parse, before its admission or release for editing.
/// The source and product can only be paired by the parser entry point.
#[derive(Debug)]
pub struct ParsedSourceChat<'source> {
    source: &'source str,
    parsed: SourceParseAttempt,
}

impl<'source> ParsedSourceChat<'source> {
    /// Inspect the producer's model without mutation or admission authority.
    #[must_use]
    pub const fn document(&self) -> Option<&talkbank_model::ReadOnlyChatFile> {
        self.parsed.document()
    }

    /// Admit this exact parse, including tier alignment, without reparsing.
    /// Callers cannot select a weaker policy for unchanged-output authority.
    ///
    /// # Errors
    /// The producer refused parsing or the model failed complete validation.
    pub fn admit(
        self,
        name: TranscriptName<'_>,
        errors: &impl ErrorSink,
    ) -> Result<AdmittedSourceChat<'source>, ValidatedParseError> {
        let file = admit_source(
            self.parsed,
            talkbank_model::RuleSelection::new(),
            name,
            errors,
        )?;
        Ok(AdmittedSourceChat {
            source: Cow::Borrowed(self.source),
            file,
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
        let file = admit_error_free(self.parsed, errors).map_err(|refusal| match refusal {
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
        super::Rewrite::of(&file, self.source)?;
        crate::redact::sanitize(file, policy, errors)
    }
}

/// Immutable source bytes coupled to the complete admission of their parse.
/// There is no constructor accepting a separately supplied model and text.
///
/// ```compile_fail,E0451
/// # fn forge(source: &str, file: talkbank_model::validation::ValidChatFile) {
/// let _ = talkbank_transform::AdmittedSourceChat { source: source.into(), file };
/// # }
/// ```
#[derive(Debug, Clone)]
pub struct AdmittedSourceChat<'source> {
    source: Cow<'source, str>,
    file: ValidChatFile,
}

impl<'source> AdmittedSourceChat<'source> {
    /// Retain complete source admission from the same producer-selected plan.
    /// Replacement admission alone cannot enter this unchanged-output boundary.
    ///
    /// ```compile_fail,E0308
    /// # use talkbank_transform::AdmittedSourceChat;
    /// # fn preserve(replacement: talkbank_parser::AdmittedReplacement<'_>) {
    /// let _ = AdmittedSourceChat::from_preservation(replacement);
    /// # }
    /// ```
    pub fn from_preservation(admitted: talkbank_parser::AdmittedPreservation<'source>) -> Self {
        let (file, source) = admitted.into_parts();
        Self {
            source: Cow::Borrowed(source),
            file,
        }
    }

    /// Original bytes, not a serialization of the admitted model.
    pub fn source(&self) -> &str {
        self.source.as_ref()
    }

    /// The admitted model, without mutation authority.
    pub fn document(&self) -> &talkbank_model::ChatFile {
        self.file.document()
    }

    /// Own the source for storage or an asynchronous output boundary.
    pub fn into_owned(self) -> AdmittedSourceChat<'static> {
        AdmittedSourceChat {
            source: Cow::Owned(self.source.into_owned()),
            file: self.file,
        }
    }

    /// Consume the source binding and retain only model admission.
    pub fn into_valid_file(self) -> ValidChatFile {
        self.file
    }

    /// Consume the proof and return its original bytes, reusing owned storage.
    /// Callers needing write authority must retain the proof until that boundary.
    pub fn into_source(self) -> String {
        self.source.into_owned()
    }
}

/// Parse source once, retaining an opaque source/product pair for policy
/// selection before admission. This does not certify validity or recovery.
pub fn parse_source_with_parser<'source>(
    parser: &impl DocumentParser,
    source: &'source str,
) -> ParsedSourceChat<'source> {
    ParsedSourceChat {
        source,
        parsed: SourceParseAttempt::parse(parser, source),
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
    Ok(
        admit_error_free(SourceParseAttempt::parse(parser, content), errors)?
            .align()
            .validated(rules, errors, name)?,
    )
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

    /// Guards: Producer faults stop sanitization and preserve the producing validation evidence.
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

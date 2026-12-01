//! Parse/validate pipeline entry points for CHAT content.
//!
//! This module provides pipeline functions that compose parsing and validation.
//! Most callers should use `parse_and_validate()` or `parse_and_validate_streaming()`.
//! For batch workflows where parser construction overhead matters, use the
//! `_with_parser` variants that accept a caller-provided `ChatParser`.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#File_Format>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

use talkbank_model::ParseValidateOptions;
use talkbank_model::validation::ReportCoverage;
use talkbank_model::validation::ValidChatFile;
use talkbank_model::{ChatParser, CompletedDiagnostics, ParseOutcome, ParseProduct};
use talkbank_model::{
    ErrorFreeChatFile, LenientChatFile, ParseRefusal, ParsedChatFile, SourceParseAttempt,
};
use talkbank_model::{ErrorSink, FragmentRangeError, FragmentSource, NullErrorSink, ParseErrors};
use talkbank_parser::TreeSitterParser;

use super::error::PipelineError;
use talkbank_model::model::TranscriptName;

/// Parse CHAT content and optionally validate.
///
/// This is the core pipeline function that:
/// 1. Creates a TreeSitterParser
/// 2. Parses CHAT content to ChatFile
/// 3. Optionally validates the data model
/// 4. Optionally validates tier alignment
///
/// # Arguments
///
/// * `content` - The CHAT file content as a string
/// * `options` - Parsing and validation options
///
/// # Returns
///
/// * `Ok(ParsedChatFile)` - An admitted parse retaining the completed validation
///   record when requested
/// * `Err(PipelineError)` - Parse or validation errors
///
/// # Example
///
/// ```no_run
/// use talkbank_transform::{parse_and_validate, PipelineError};
/// use talkbank_model::ParseValidateOptions;
///
/// # fn parse_example() -> Result<(), PipelineError> {
/// let content = "*CHI:\thello world .";
/// let options = ParseValidateOptions::default().with_validation();
/// let chat_file = parse_and_validate(content, options)?;
/// # let _ = chat_file;
/// # Ok(())
/// # }
/// ```
pub fn parse_and_validate(
    content: &str,
    options: ParseValidateOptions,
) -> Result<ParsedChatFile, PipelineError> {
    let parser =
        TreeSitterParser::new().map_err(|e| PipelineError::ParserCreation(format!("{e}")))?;
    parse_and_validate_with_parser(&parser, content, options)
}

/// Parse CHAT content and optionally validate using a caller-provided ChatParser.
///
/// This avoids per-call parser construction, which is useful for batch workflows.
pub fn parse_and_validate_with_parser(
    parser: &impl ChatParser,
    content: &str,
    options: ParseValidateOptions,
) -> Result<ParsedChatFile, PipelineError> {
    parse_and_validate_named(parser, content, options, TranscriptName::Anonymous)
}

/// Parse and validate content whose transcript name is known.
///
/// The name decides whether the rules that compare the transcript against its
/// own file name run, E531 above all. The content-only entry points above pass
/// [`TranscriptName::Anonymous`], which is correct for a string that came from
/// nowhere in particular; [`super::io::parse_file_and_validate`] reads from
/// disk and passes the real one.
///
/// This exists because `parse_and_validate*` used to pass `None` and carry a
/// FOLLOW-UP comment saying E531 therefore did not run for `to-json` or any
/// other pipeline consumer. The comment stood in place of the fix for as long
/// as it existed, which is the failure mode a hazard note always has.
pub fn parse_and_validate_named(
    parser: &impl ChatParser,
    content: &str,
    options: ParseValidateOptions,
    name: TranscriptName<'_>,
) -> Result<ParsedChatFile, PipelineError> {
    if let Some(policy) = options.validation_policy() {
        return required_validation(parser, content, policy, name, &NullErrorSink)
            .map(ParsedChatFile::Validated);
    }
    SourceParseAttempt::parse(parser, content)
        .admit()
        .map(ParsedChatFile::Parsed)
        .map_err(ParseRefusal::from)
        .map_err(PipelineError::from)
}

/// Parse CHAT content and optionally validate with streaming error reporting.
///
/// Parse-only recovery forwards diagnostics as the parser emits them, while
/// retaining a copy to detect internal failures even if the sink discards them.
/// Required-validation calls collect parse diagnostics before admission and
/// then report validation findings. This API does not provide cancellation or
/// a bounded-memory guarantee.
///
/// # Arguments
///
/// * `content` - The CHAT file content as a string
/// * `options` - Parsing and validation options
/// * `errors` - ErrorSink that receives errors as they're discovered
///
/// # Returns
///
/// * `Ok(StreamedChatFile)` - [`StreamedChatFile::Validated`] when validation
///   is required (the document is admitted error-free and valid), else
///   [`StreamedChatFile::Lenient`], the parse's read-only model, possibly
///   recovered
/// * `Err(PipelineError)` - Source admission or required validation failed
///
/// # Example
///
/// ```no_run
/// use talkbank_transform::parse_and_validate_streaming;
/// use talkbank_model::ParseValidateOptions;
/// use talkbank_model::ErrorCollector;
///
/// let content = "*CHI:\thello world .";
/// let options = ParseValidateOptions::default().with_validation();
/// let errors = ErrorCollector::new();
/// let chat_file = parse_and_validate_streaming(content, options, &errors);
/// // Errors are in the sink; source admission and required validation can fail.
/// ```
pub fn parse_and_validate_streaming(
    content: &str,
    options: ParseValidateOptions,
    errors: &impl ErrorSink,
) -> Result<StreamedChatFile, PipelineError> {
    let parser =
        TreeSitterParser::new().map_err(|e| PipelineError::ParserCreation(format!("{e}")))?;
    parse_and_validate_streaming_with_parser(&parser, content, options, errors)
}

/// Streaming variant that reuses a caller-provided parser instance.
pub fn parse_and_validate_streaming_with_parser(
    parser: &impl ChatParser,
    content: &str,
    options: ParseValidateOptions,
    errors: &impl ErrorSink,
) -> Result<StreamedChatFile, PipelineError> {
    parse_and_validate_streaming_named(parser, content, options, errors, TranscriptName::Anonymous)
}

/// Streaming variant that names the transcript after the file it came from.
///
/// The convenience the CLI wants: it already holds the path, and should not
/// have to construct a parser just to say what the transcript is called.
pub fn parse_and_validate_streaming_for_path(
    path: &std::path::Path,
    content: &str,
    options: ParseValidateOptions,
    errors: &impl ErrorSink,
) -> Result<StreamedChatFile, PipelineError> {
    let stored = crate::paths::StoredTranscript::resolve(path)?;
    let parser =
        TreeSitterParser::new().map_err(|e| PipelineError::ParserCreation(format!("{e}")))?;
    parse_and_validate_streaming_named(&parser, content, options, errors, stored.name())
}

/// Streaming variant for a transcript whose name is known.
///
/// See [`parse_and_validate_named`] for why the name is a parameter rather
/// than an `Option` filled in with `None`.
pub fn parse_and_validate_streaming_named(
    parser: &impl ChatParser,
    content: &str,
    options: ParseValidateOptions,
    errors: &impl ErrorSink,
    name: TranscriptName<'_>,
) -> Result<StreamedChatFile, PipelineError> {
    if let Some(policy) = options.validation_policy() {
        return required_validation(parser, content, policy, name, errors)
            .map(StreamedChatFile::Validated);
    }
    let source =
        FragmentSource::new(content, 0).map_err(|error| report_source_rejection(error, errors))?;
    CompletedParse::try_from(ParseProduct::parse_streaming(
        parser,
        source.input(),
        errors,
    ))?
    .into_recovered()
    .map(StreamedChatFile::Lenient)
}

/// What a streaming parse returns, by what it proves: a document admitted
/// error-free and validated, or a parse's read-only model, which may hold
/// recovered content. Two types, so an admitted document never travels as a
/// possibly recovered one, nor the other way.
#[derive(Debug)]
pub enum StreamedChatFile {
    /// Required validation ran: the document is admitted and valid. The
    /// variant holds the validated type itself, so a parse-only admission
    /// cannot be labelled valid.
    Validated(ErrorFreeChatFile<ValidChatFile>),
    /// Parse only: the read-only model, possibly recovered.
    Lenient(LenientChatFile),
}

impl StreamedChatFile {
    /// The model, borrowed read-only, of either kind.
    #[must_use]
    pub fn document(&self) -> talkbank_model::model::ChatFileRef<'_> {
        match self {
            Self::Validated(valid) => valid.document().into(),
            Self::Lenient(lenient) => lenient.into(),
        }
    }
}

/// A complete producer attempt, with internal failures excluded at its only
/// construction edge, for the recovery entry points. Error-free admission is
/// [`SourceParseAttempt::admit`], which is a separate transition; neither
/// claims model validity.
struct CompletedParse {
    outcome: ParseOutcome<LenientChatFile>,
    diagnostics: CompletedDiagnostics,
}

impl TryFrom<ParseProduct> for CompletedParse {
    type Error = PipelineError;

    fn try_from(product: ParseProduct) -> Result<Self, Self::Error> {
        match product {
            ParseProduct::Built { file, diagnostics } => Ok(Self {
                outcome: ParseOutcome::Parsed(file),
                diagnostics: CompletedDiagnostics::admit(diagnostics)
                    .map_err(PipelineError::InternalFailure)?,
            }),
            ParseProduct::Unbuildable { diagnostics } => Ok(Self {
                outcome: ParseOutcome::Rejected,
                diagnostics: CompletedDiagnostics::admit(diagnostics)
                    .map_err(PipelineError::InternalFailure)?,
            }),
        }
    }
}

impl CompletedParse {
    fn into_recovered(self) -> Result<LenientChatFile, PipelineError> {
        match self.outcome {
            ParseOutcome::Parsed(file) => Ok(file),
            ParseOutcome::Rejected => Err(PipelineError::Parse(ParseErrors::from(
                self.diagnostics.into_diagnostics(),
            ))),
        }
    }
}

/// Preserve the admission owner's diagnostic in both the stream and return value.
fn report_source_rejection(error: FragmentRangeError, errors: &impl ErrorSink) -> PipelineError {
    let diagnostic = error.into_diagnostic();
    errors.report(diagnostic.clone());
    PipelineError::Parse(ParseErrors::from(vec![diagnostic]))
}

/// Required validation keeps the parse proof: the document is admitted
/// error-free first, then validated, through the one admission the
/// validated entry points share.
fn required_validation(
    parser: &impl ChatParser,
    content: &str,
    coverage: ReportCoverage,
    name: TranscriptName<'_>,
    errors: &impl ErrorSink,
) -> Result<ErrorFreeChatFile<ValidChatFile>, PipelineError> {
    // A proof always covers alignment; the options' coverage contributes
    // only its rules.
    super::validated::parse_error_free_validated(parser, content, coverage.rules(), name, errors)
        .map_err(PipelineError::from)
}

#[cfg(test)]
mod tests {
    use super::{PipelineError, parse_and_validate, parse_and_validate_with_parser};
    use talkbank_model::ErrorCode;
    use talkbank_model::ParseValidateOptions;
    use talkbank_parser::TreeSitterParser;
    use talkbank_parser_tests::test_error::ParseProductTestExt;

    // Test concurrency pipeline-parse-isolation: independent parser owners and collectors isolate
    // calls without filesystem or process mutation.

    // Test state pipeline-parse-state: native parser and immutable CHAT source are local; injected
    // product cases own their completed diagnostic values.

    /// Guards: Optional completion cannot turn a producer fault into a recovered success.
    /// Kind: boundary
    /// Not a type: CompletedParse admits the entire producer diagnostic batch and ParsedChatFile
    ///   retains the selected parse or validation capability. Source extent rejection is admitted
    ///   before native parsing. Injected E001 warnings in both product shapes must yield
    ///   InternalFailure while an empty unbuildable product remains a Parse refusal.
    /// State: [pipeline-parse-state]
    /// Concurrency: [pipeline-parse-isolation]
    #[test]
    fn optional_completion_refuses_internal_failure_in_either_product_shape() {
        use talkbank_model::{DiagnosticLocation, ErrorContext, ParseError, ParseProduct, Span};
        let source = include_str!("../../../../corpus/reference/core/basic-conversation.cha");
        let file = TreeSitterParser::new()
            .expect("grammar")
            .parse_chat_file(source)
            .expect_built();
        let failure = ParseError::new(
            ErrorCode::InternalError,
            DiagnosticLocation::from_offsets(0, 1),
            ErrorContext::new(source, Span::new(0, 1), source),
            "injected producer fault",
        );
        for product in [
            ParseProduct::Built {
                file,
                diagnostics: vec![failure.clone()],
            },
            ParseProduct::Unbuildable {
                diagnostics: vec![failure],
            },
        ] {
            assert!(matches!(
                super::CompletedParse::try_from(product),
                Err(PipelineError::InternalFailure(_))
            ));
        }
        assert!(matches!(
            super::CompletedParse::try_from(ParseProduct::Unbuildable {
                diagnostics: vec![]
            })
            .expect("no internal failure")
            .into_recovered(),
            Err(PipelineError::Parse(_))
        ));
    }

    /// Guards: Oversized source admission reports one consistent location-free parse refusal.
    /// Kind: boundary
    /// Not a type: CompletedParse admits the entire producer diagnostic batch and ParsedChatFile
    ///   retains the selected parse or validation capability. Source extent rejection is admitted
    ///   before native parsing. The u32-max-plus-one extent must produce exactly one streamed and
    ///   returned ParseFailed finding with the same message.
    /// State: [pipeline-parse-state]
    /// Concurrency: [pipeline-parse-isolation]
    #[test]
    fn source_rejection_is_reported_once_as_a_parse_failure() {
        let errors = talkbank_model::ErrorCollector::new();
        let rejection = talkbank_model::FragmentRangeError::check(0, u32::MAX as usize + 1)
            .expect_err("oversized source");
        let PipelineError::Parse(returned) = super::report_source_rejection(rejection, &errors)
        else {
            panic!("source rejection is not parser creation failure");
        };
        let streamed = errors.into_vec();
        assert_eq!(streamed.len(), 1);
        assert_eq!(returned.errors.len(), 1);
        assert_eq!(streamed[0].code, ErrorCode::ParseFailed);
        assert_eq!(
            streamed[0].location,
            talkbank_model::DiagnosticLocation::Unlocated
        );
        assert_eq!(streamed[0].message, returned.errors[0].message);
    }

    /// Guards: Missing-terminator pipeline refusal retains the actual main-tier source span.
    /// Kind: boundary
    /// Not a type: CompletedParse admits the entire producer diagnostic batch and ParsedChatFile
    ///   retains the selected parse or validation capability. Source extent rejection is admitted
    ///   before native parsing. The incomplete hello-world line must report one E305 covering its
    ///   own source text rather than pass through an unrelated-code branch.
    /// State: [pipeline-parse-state]
    /// Concurrency: [pipeline-parse-isolation]
    #[test]
    fn test_span_preserved_through_pipeline() {
        let content = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Target_Child\n@ID:\teng|test|CHI|||||Target_Child|||\n*CHI:\thello world\n@End\n";
        let Err(PipelineError::Validation(errors)) =
            parse_and_validate(content, ParseValidateOptions::default().with_validation())
        else {
            panic!("the missing terminator must refuse required validation");
        };
        let findings: Vec<_> = errors
            .iter()
            .filter(|error| error.code == ErrorCode::MissingTerminator)
            .collect();
        let [finding] = findings.as_slice() else {
            panic!("one missing-terminator finding");
        };
        let span = finding.location.span().expect("native tier location");
        assert_eq!(span.start(), content.find("*CHI:").unwrap());
        assert_eq!(
            content.get(span.start()..span.end()).map(str::trim_end),
            Some("*CHI:\thello world")
        );
    }

    /// Guards: The parse-only convenience entry admits the empty complete document.
    /// Kind: boundary
    /// Not a type: CompletedParse admits the entire producer diagnostic batch and ParsedChatFile
    ///   retains the selected parse or validation capability. Source extent rejection is admitted
    ///   before native parsing. Actual UTF8 Begin End bytes must enter the public pipeline without
    ///   requesting semantic validation.
    /// State: [pipeline-parse-state]
    /// Concurrency: [pipeline-parse-isolation]
    #[test]
    fn test_parse_and_validate_simple() {
        let content = "@UTF8\n@Begin\n@End\n";
        let options = ParseValidateOptions::default();
        let result = parse_and_validate(content, options);
        assert!(result.is_ok());
    }

    /// Guards: Required validation refuses a complete document missing required metadata.
    /// Kind: boundary
    /// Not a type: CompletedParse admits the entire producer diagnostic batch and ParsedChatFile
    ///   retains the selected parse or validation capability. Source extent rejection is admitted
    ///   before native parsing. The same header-only source must return nonempty validation
    ///   findings rather than either success or failure being accepted.
    /// State: [pipeline-parse-state]
    /// Concurrency: [pipeline-parse-isolation]
    #[test]
    fn test_parse_and_validate_with_validation() {
        let content = "@UTF8\n@Begin\n@End\n";
        let Err(PipelineError::Validation(errors)) =
            parse_and_validate(content, ParseValidateOptions::default().with_validation())
        else {
            panic!("header-only input without languages and participants is invalid");
        };
        assert!(!errors.is_empty());
    }

    /// Guards: The parser-reusing pipeline admits a complete header-only source.
    /// Kind: boundary
    /// Not a type: CompletedParse admits the entire producer diagnostic batch and ParsedChatFile
    ///   retains the selected parse or validation capability. Source extent rejection is admitted
    ///   before native parsing. A caller-owned native parser must drive the same parse-only
    ///   boundary successfully.
    /// State: [pipeline-parse-state]
    /// Concurrency: [pipeline-parse-isolation]
    #[test]
    fn test_with_explicit_parser() -> Result<(), PipelineError> {
        let content = "@UTF8\n@Begin\n@End\n";
        let options = ParseValidateOptions::default();

        let parser = TreeSitterParser::new()
            .map_err(|err| PipelineError::ParserCreation(format!("{:?}", err)))?;
        let result = parse_and_validate_with_parser(&parser, content, options);

        assert!(result.is_ok());

        Ok(())
    }
}

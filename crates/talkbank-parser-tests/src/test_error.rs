//! Shared error type for parser-test binaries and integration tests.
//!
//! Unifies IO, parsing, serialisation, and assertion failures into a single
//! `Result` type so test functions can use `?` throughout.

use thiserror::Error;

/// Explicit fixture-only extraction; not part of the production parse API.
/// A built model may still carry diagnostics and be invalid CHAT.
pub trait ParseProductTestExt {
    /// Take a fixture's built model, discarding its parse diagnostics.
    ///
    /// # Panics
    /// Panics with retained diagnostics when the fixture built no model.
    fn expect_built(self) -> talkbank_model::LenientChatFile;

    /// Admit a fixture that must parse without error. Parse admission alone
    /// is not a writer's or transform's input; see [`Self::expect_valid`].
    ///
    /// # Panics
    /// Panics with the refusal when the fixture's parse reported an error.
    fn expect_error_free(self) -> talkbank_model::ErrorFreeChatFile;

    /// Admit, align and validate a fixture that must be a valid transcript
    /// under the default rules and no name: the input the writer and the
    /// transcript-producing transforms take.
    ///
    /// # Panics
    /// Panics with the refusal or the validation diagnostics.
    fn expect_valid(
        self,
    ) -> talkbank_model::ErrorFreeChatFile<talkbank_model::validation::ValidChatFile>;
}

impl ParseProductTestExt for talkbank_model::ParseProduct {
    #[allow(clippy::panic)] // Explicit fixture assertion in the test-support crate.
    #[track_caller]
    fn expect_built(self) -> talkbank_model::LenientChatFile {
        match self {
            Self::Built { file, .. } => file,
            Self::Unbuildable { diagnostics } => {
                panic!("ParseProduct::expect_built called on Unbuildable: {diagnostics:?}")
            }
        }
    }

    #[allow(clippy::panic)] // Explicit fixture assertion in the test-support crate.
    #[track_caller]
    fn expect_error_free(self) -> talkbank_model::ErrorFreeChatFile {
        match talkbank_model::ErrorFreeChatFile::admit(self) {
            Ok(file) => file,
            Err(refusal) => panic!(
                "fixture is not error-free: {refusal}: {:?}",
                refusal.diagnostics()
            ),
        }
    }

    #[allow(clippy::panic)] // Explicit fixture assertion in the test-support crate.
    #[track_caller]
    fn expect_valid(
        self,
    ) -> talkbank_model::ErrorFreeChatFile<talkbank_model::validation::ValidChatFile> {
        match self.expect_error_free().align().validated(
            talkbank_model::RuleSelection::new(),
            &talkbank_model::NullErrorSink,
            talkbank_model::model::TranscriptName::Anonymous,
        ) {
            Ok(file) => file,
            Err(failure) => panic!(
                "fixture is not a valid transcript: {:?}",
                failure.diagnostics()
            ),
        }
    }
}

/// Shared failure modes for parser-test binaries and integration suites.
#[derive(Debug, Error)]
pub enum TestError {
    /// The runtime source checkout could not be admitted.
    #[error(transparent)]
    Checkout(#[from] talkbank_repo::NotARepoRoot),
    /// A shared canonical fixture snapshot retained its original admission failure.
    #[error("canonical corpus admission failed: {0}")]
    CanonicalCorpus(#[source] std::sync::Arc<TestError>),
    /// File system operation failed.
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    /// String formatting failed.
    #[error("Format error: {0}")]
    Fmt(#[from] std::fmt::Error),
    /// Required environment variable missing or invalid.
    #[error("Env var error: {0}")]
    EnvVar(#[from] std::env::VarError),
    /// CHAT parsing produced errors.
    #[error("Parse error: {0}")]
    Parse(#[from] talkbank_model::ParseErrors),
    /// Tree-sitter parser failed to initialise.
    #[error("Parser init error: {0}")]
    ParserInit(String),
    /// Snapshot serialization or deserialization failed.
    #[error("Snapshot serialization error: {0}")]
    Snapshot(#[from] serde_json::Error),
    /// Model JSON was refused before validation (malformed, or describing a
    /// file with parse errors).
    #[error("JSON import refused: {0}")]
    JsonImport(#[from] talkbank_model::validation::JsonImportRefusal),
    /// General test assertion failure with message.
    #[error("Test failure: {0}")]
    Failure(String),
}

impl From<talkbank_parser::ParserInitError> for TestError {
    /// Convert parser initialization failures into `TestError`.
    fn from(err: talkbank_parser::ParserInitError) -> Self {
        TestError::ParserInit(err.to_string())
    }
}

/// Convert a [`talkbank_parser::ParseProduct`] into the strict-parse
/// contract, through the model's one error-free admission
/// ([`talkbank_model::ErrorFreeChatFile::admit`]): a
/// [`talkbank_parser::ParseProduct::Built`] that carries an internal fault or
/// error-severity diagnostic is treated as a failure, the same as
/// [`talkbank_parser::ParseProduct::Unbuildable`].
/// An internal fault is refused before input errors are counted. Rejections retain
/// the complete diagnostic batch; this adapter does not certify CHAT validity.
///
/// Spec-generated construct/error tests (see `spec/tools/src/output/rust_test.rs`)
/// and hand-written parser-suite tests that assert a fixture parses
/// completely cleanly use this, rather than
/// [`ParseProductTestExt::expect_built`] alone, which only
/// answers "was a model built," not "was it built without error
/// diagnostics." Kept in this test-support crate (never in
/// `talkbank-parser` itself): a convenience that silently discards a
/// built model on any diagnostic is exactly the footgun `ParseProduct`
/// exists to make impossible to reach for by accident in production code.
pub fn strict_parse(
    product: talkbank_parser::ParseProduct,
) -> Result<talkbank_model::ErrorFreeChatFile, talkbank_model::ParseErrors> {
    talkbank_model::ErrorFreeChatFile::admit(product)
        .map_err(talkbank_model::ParseRefusal::into_parse_errors)
}

/// [`strict_parse`], then alignment and validation under the default rules
/// and no name: the fixture form of a writer's or transform's input.
///
/// # Errors
/// The parse errors, or the validation diagnostics, as parse errors.
pub fn strict_valid(
    product: talkbank_parser::ParseProduct,
) -> Result<
    talkbank_model::ErrorFreeChatFile<talkbank_model::validation::ValidChatFile>,
    talkbank_model::ParseErrors,
> {
    strict_parse(product)?
        .align()
        .validated(
            talkbank_model::RuleSelection::new(),
            &talkbank_model::NullErrorSink,
            talkbank_model::model::TranscriptName::Anonymous,
        )
        .map_err(|failure| talkbank_model::ParseErrors::from(failure.diagnostics().to_vec()))
}

/// Read model JSON that validation must refuse, returning the failure: the
/// model as it was decoded and every diagnostic of the attempt.
///
/// Model JSON enters only through `ValidChatFile::from_json`, so this is how
/// a test observes what an invalid document decodes to and what validation
/// says about it. A document that is accepted, or refused before validation
/// (malformed, or holding a line that did not parse), fails the test.
///
/// # Panics
///
/// When the import is not a validation refusal.
#[allow(clippy::panic)] // Explicit fixture assertion in the test-support crate.
pub fn rejected_json_import(
    json: &str,
    name: talkbank_model::model::TranscriptName<'_>,
) -> talkbank_model::validation::ValidationFailure {
    use talkbank_model::validation::{JsonImportRefusal, ValidChatFile};
    match ValidChatFile::from_json(json, name) {
        Err(JsonImportRefusal::Rejected(failure)) => *failure,
        Ok(_) => panic!("model JSON was expected to fail validation, and passed"),
        Err(other) => panic!("model JSON was expected to fail validation, not: {other}"),
    }
}

/// The model `ValidChatFile::from_json` decodes from `json`, whether
/// validation accepted it or refused it.
///
/// Model JSON enters only through that door. A test about what the wire
/// carries (that a construct survives serialization and decoding) observes
/// the decoded model this way, for valid and invalid documents alike: a
/// validation refusal still holds the model it decoded. The model comes back
/// released from its proof, as a raw `ChatFile`, so it grants no authority.
///
/// # Errors
///
/// The refusal when the JSON is malformed or describes a file with parse
/// errors: then there is no decoded model.
pub fn json_import(
    json: &str,
) -> Result<talkbank_model::ChatFile, talkbank_model::validation::JsonImportRefusal> {
    use talkbank_model::validation::{JsonImportRefusal, ValidChatFile};
    match ValidChatFile::from_json(json, talkbank_model::model::TranscriptName::Anonymous) {
        Ok(valid) => Ok(valid.into_unchecked()),
        Err(JsonImportRefusal::Rejected(failure)) => Ok(failure.into_unchecked()),
        Err(refused) => Err(refused),
    }
}

/// [`json_import`], where a file holding a line that did not parse gives
/// `None`: such a file has no import at all.
///
/// # Errors
///
/// The refusal when the JSON is malformed.
pub fn json_import_unless_recovered(
    json: &str,
) -> Result<Option<talkbank_model::ChatFile>, talkbank_model::validation::JsonImportRefusal> {
    match json_import(json) {
        Ok(model) => Ok(Some(model)),
        Err(talkbank_model::validation::JsonImportRefusal::Recovered(_)) => Ok(None),
        Err(refused) => Err(refused),
    }
}

/// Parse `text` with a fresh native parser and require a valid transcript
/// (default rules, no name): the fixture form of the input the writer and
/// the transcript-producing transforms take.
///
/// # Panics
/// Panics with the refusal or the validation diagnostics.
#[track_caller]
#[allow(clippy::expect_used)] // Explicit fixture assertion in the test-support crate.
pub fn valid_fixture(
    text: &str,
) -> talkbank_model::ErrorFreeChatFile<talkbank_model::validation::ValidChatFile> {
    talkbank_parser::TreeSitterParser::new()
        .expect("native parser")
        .parse_chat_file(text)
        .expect_valid()
}

/// Parse `text`, require standalone validation (default rules, no name) to
/// refuse it for invalidity, and admit the model with its timing
/// requirements deferred, by the direct route every merge input takes
/// (`ChatFile::validate_construction_deferring_timing`): the fixture form of
/// a merge input that is valid save for timing the merge will supply or
/// repair. Returns the deferral (the deferred input, or its own refusal for
/// a model invalid for any other reason) and the standalone refusal's
/// diagnostics, for comparing the two.
///
/// # Panics
/// Panics when the parse is not error-free, standalone validation accepts
/// the fixture, or refuses it for a reason other than invalidity.
#[track_caller]
#[allow(clippy::expect_used, clippy::panic)] // Explicit fixture assertions in the test-support crate.
pub fn deferred_timing_fixture(
    text: &str,
) -> (
    Result<
        talkbank_model::validation::DeferredTimingChatFile,
        talkbank_model::validation::ValidationFailure,
    >,
    Vec<talkbank_model::ParseError>,
) {
    let parse = || {
        talkbank_parser::TreeSitterParser::new()
            .expect("native parser")
            .parse_chat_file(text)
            .expect_error_free()
    };
    let rules = talkbank_model::RuleSelection::new();
    let name = talkbank_model::model::TranscriptName::Anonymous;
    let standalone = match parse()
        .align()
        .validated(rules, &talkbank_model::NullErrorSink, name)
    {
        Ok(_) => panic!("fixture unexpectedly validates standalone"),
        Err(failure) => match failure.classify() {
            talkbank_model::validation::ClassifiedFailure::Invalid(model) => {
                model.failure().diagnostics().to_vec()
            }
            talkbank_model::validation::ClassifiedFailure::Internal(failure)
            | talkbank_model::validation::ClassifiedFailure::Incomplete(failure) => {
                panic!("fixture refused other than for invalidity: {failure}")
            }
        },
    };
    let deferral = parse()
        .into_document()
        .validate_construction_deferring_timing(rules, &talkbank_model::NullErrorSink, name);
    (deferral, standalone)
}

/// Validate a completed fixture edit (default rules, no name): the only route
/// from an edit back to a writer's or transform's input.
///
/// # Panics
/// Panics when the edit holds recovery or the edited model does not validate.
#[track_caller]
#[allow(clippy::panic)] // Explicit fixture assertion in the test-support crate.
pub fn valid_edit(
    edit: talkbank_model::ChatFileEdit,
) -> talkbank_model::ErrorFreeChatFile<talkbank_model::validation::ValidChatFile> {
    let admitted = match edit.admit() {
        Ok(admitted) => admitted,
        Err(refused) => panic!("fixture edit holds recovery: {}", refused.recovered()),
    };
    match admitted.validated(
        talkbank_model::RuleSelection::new(),
        &talkbank_model::NullErrorSink,
        talkbank_model::model::TranscriptName::Anonymous,
    ) {
        Ok(file) => file,
        Err(failure) => panic!(
            "fixture edit is not a valid transcript: {:?}",
            failure.diagnostics()
        ),
    }
}

/// One of the files a wire round-trip test checks: the parse itself, or the
/// model that JSON import decoded from the parse's wire form. A parse is
/// read only through its view and reported on as an owned
/// [`talkbank_model::LenientChatFile`] copy, so it never becomes a whole
/// [`talkbank_model::ChatFile`] missing its file-level record.
#[derive(Clone, Copy, Debug)]
pub enum RoundTripFile<'file> {
    /// The parse, with its file-level record.
    Parse(&'file talkbank_model::LenientChatFile),
    /// The model JSON import decoded.
    Imported(&'file talkbank_model::ChatFile),
}

impl<'file> RoundTripFile<'file> {
    /// The parse, then the import when there is one.
    pub fn both(
        parse: &'file talkbank_model::LenientChatFile,
        imported: Option<&'file talkbank_model::ChatFile>,
    ) -> impl Iterator<Item = Self> {
        std::iter::once(Self::Parse(parse)).chain(imported.map(Self::Imported))
    }

    /// The file, read-only.
    #[must_use]
    pub fn view(self) -> talkbank_model::ChatFileRef<'file> {
        match self {
            Self::Parse(parse) => talkbank_model::ChatFileRef::from(parse),
            Self::Imported(file) => talkbank_model::ChatFileRef::from(file),
        }
    }

    /// Report on an owned copy of the file into `errors`; this one is
    /// unchanged.
    pub fn report_copy(
        self,
        coverage: talkbank_model::validation::ReportCoverage,
        errors: &impl talkbank_model::ErrorSink,
        name: talkbank_model::model::TranscriptName<'_>,
    ) {
        match self {
            Self::Parse(parse) => parse.clone().report(coverage, errors, name),
            Self::Imported(file) => file.clone().report(coverage, errors, name),
        }
    }
}

/// Validate an owned copy of a parse-admitted fixture (default rules, no
/// name), for a transform that takes only a valid transcript.
///
/// # Panics
/// Panics with the validation diagnostics.
#[track_caller]
pub fn valid_copy<D: talkbank_model::AdmittedDocument>(
    file: &talkbank_model::ErrorFreeChatFile<D>,
) -> talkbank_model::ErrorFreeChatFile<talkbank_model::validation::ValidChatFile> {
    valid_edit(file.edit_copy())
}

/// Assert that a fixture edit is NOT a valid transcript, returning the
/// diagnostics: the edited model cannot reach a transform that reads only
/// valid transcripts, so the refusal is the transform's whole contract for it.
///
/// # Panics
/// Panics when the edit holds recovery or validates.
#[track_caller]
#[allow(clippy::panic)] // Explicit fixture assertion in the test-support crate.
pub fn refused_by_validation(
    edit: talkbank_model::ChatFileEdit,
) -> Vec<talkbank_model::ParseError> {
    let admitted = match edit.admit() {
        Ok(admitted) => admitted,
        Err(refused) => panic!("fixture edit holds recovery: {}", refused.recovered()),
    };
    match admitted.validated(
        talkbank_model::RuleSelection::new(),
        &talkbank_model::NullErrorSink,
        talkbank_model::model::TranscriptName::Anonymous,
    ) {
        Ok(_) => panic!("fixture edit unexpectedly validates"),
        Err(failure) => failure.diagnostics().to_vec(),
    }
}

/// A recovery finding for a test that simulates parser recovery on a model
/// it did not parse: the proof every parse-health taint takes. It is
/// made the only way any finding is, by reporting an error, here an E316
/// into a sink that keeps nothing, since the test asserts on the taint and
/// not on the report.
///
/// # Panics
///
/// When E316 is not an error-severity code.
#[allow(clippy::expect_used)] // Explicit fixture assertion in the test-support crate.
pub fn simulated_recovery() -> talkbank_model::RecoveryFinding {
    talkbank_model::RecoveryFinding::report(
        &talkbank_model::NullErrorSink,
        talkbank_model::ParseError::at_span(
            talkbank_model::ErrorCode::UnparsableContent,
            talkbank_model::Span::new(0, 0),
            "simulated recovery",
        ),
    )
    .expect("E316 is an error")
}

/// Run one fragment entry point ([`talkbank_model::ChatParser`]) for a test
/// and return its value when nothing at all was reported, or every
/// diagnostic it reported otherwise. A warning beside an admitted value is
/// therefore never dropped: the test sees it as a failure, and a test that
/// expects one collects the diagnostics itself.
///
/// # Errors
/// Every diagnostic, when the fragment was refused or came with warnings.
pub fn fragment_result<T>(
    parse: impl FnOnce(&talkbank_model::ErrorCollector) -> talkbank_model::ParseOutcome<T>,
) -> Result<T, talkbank_model::ParseErrors> {
    let errors = talkbank_model::ErrorCollector::new();
    let outcome = parse(&errors);
    let reported = errors.into_vec();
    match outcome {
        talkbank_model::ParseOutcome::Parsed(value) if reported.is_empty() => Ok(value),
        talkbank_model::ParseOutcome::Parsed(_) | talkbank_model::ParseOutcome::Rejected => {
            Err(talkbank_model::ParseErrors::from(reported))
        }
    }
}

/// The input-relative, `Result`-shaped form of the common fragment entry
/// points, for tests: each runs the shared [`talkbank_model::ChatParser`]
/// entry point at offset 0 through [`fragment_result`], so a warning is a
/// failure the test sees.
pub trait FragmentResults: talkbank_model::ChatParser {
    /// [`talkbank_model::ChatParser::parse_word`] as a `Result`.
    ///
    /// # Errors
    /// Every diagnostic, when the fragment was refused or came with warnings.
    fn word_result(
        &self,
        input: &str,
    ) -> Result<talkbank_model::Word, talkbank_model::ParseErrors> {
        fragment_result(|errors| self.parse_word(input, 0, errors))
    }

    /// [`talkbank_model::ChatParser::parse_main_tier`] as a `Result`.
    ///
    /// # Errors
    /// Every diagnostic, when the fragment was refused or came with warnings.
    fn main_tier_result(
        &self,
        input: &str,
    ) -> Result<talkbank_model::MainTier, talkbank_model::ParseErrors> {
        fragment_result(|errors| self.parse_main_tier(input, 0, errors))
    }

    /// [`talkbank_model::ChatParser::parse_utterance`] as a `Result`.
    ///
    /// # Errors
    /// Every diagnostic, when the fragment was refused or came with warnings.
    fn utterance_result(
        &self,
        input: &str,
    ) -> Result<talkbank_model::Utterance, talkbank_model::ParseErrors> {
        fragment_result(|errors| self.parse_utterance(input, 0, errors))
    }

    /// [`talkbank_model::ChatParser::parse_header`] as a `Result`.
    ///
    /// # Errors
    /// Every diagnostic, when the fragment was refused or came with warnings.
    fn header_result(
        &self,
        input: &str,
    ) -> Result<talkbank_model::Header, talkbank_model::ParseErrors> {
        fragment_result(|errors| self.parse_header(input, 0, errors))
    }
}

impl<P: talkbank_model::ChatParser> FragmentResults for P {}

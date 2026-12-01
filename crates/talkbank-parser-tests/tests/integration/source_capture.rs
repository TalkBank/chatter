//! Retain native source, completed diagnostics and a consuming JSON replay
//! through the one import door, `ValidChatFile::from_json`.
use talkbank_model::validation::{JsonImportRefusal, ValidChatFile, ValidationFailure};
use talkbank_model::{
    ChatFile, ChatParser, CompletedDiagnostics, ErrorCollector, ErrorFreeChatFile, LenientChatFile,
    ParseError, Span,
};

struct SourceCoordinates<'source> {
    source: &'source str,
    origin: usize,
}
impl SourceCoordinates<'_> {
    fn text(&self, span: Span) -> Option<&str> {
        self.source
            .get(span.start().checked_sub(self.origin)?..span.end().checked_sub(self.origin)?)
    }
}

pub(crate) struct NativeCapture<'source> {
    coordinates: SourceCoordinates<'source>,
    document: LenientChatFile,
    diagnostics: CompletedDiagnostics,
}
impl<'source> NativeCapture<'source> {
    pub(crate) fn observe(parser: &impl ChatParser, source: &'source str, origin: usize) -> Self {
        let coordinates = SourceCoordinates { source, origin };
        let errors = ErrorCollector::new();
        let outcome = parser.parse_chat_file(coordinates.source, coordinates.origin, &errors);
        let diagnostics = CompletedDiagnostics::admit(errors.into_vec())
            .expect("native source observation must complete without an internal fault");
        let document = outcome
            .into_option()
            .expect("authored source retains a native model");
        Self {
            coordinates,
            document,
            diagnostics,
        }
    }
    pub(crate) fn document(&self) -> &talkbank_model::ReadOnlyChatFile {
        self.document.document()
    }
    pub(crate) fn native_text(&self, span: Span) -> Option<&str> {
        self.coordinates.text(span)
    }
    pub(crate) fn diagnostics(&self) -> &[ParseError] {
        self.diagnostics.diagnostics()
    }
    pub(crate) fn review(self, policy: talkbank_model::RuleSelection) -> ReviewedCapture<'source> {
        let review = self
            .document
            .review_with_policy(policy, talkbank_model::TranscriptName::Anonymous)
            .expect("source model review completes");
        ReviewedCapture {
            coordinates: self.coordinates,
            review,
            diagnostics: self.diagnostics,
        }
    }
    pub(crate) fn replay(self) -> RawReplay<'source> {
        let json = serde_json::to_vec(&self.document).expect("actual native model JSON");
        RawReplay {
            replay: ReplayedSource::of(self.coordinates, self.document, json),
            diagnostics: self.diagnostics,
        }
    }
    pub(crate) fn admit(self) -> AdmittedCapture<'source> {
        let document =
            talkbank_model::ErrorFreeChatFile::admit(talkbank_model::ParseProduct::Built {
                file: self.document,
                diagnostics: self.diagnostics.into_diagnostics(),
            })
            .expect("authored parse has no input errors and no hidden recovery");
        AdmittedCapture {
            coordinates: self.coordinates,
            document,
        }
    }
}

pub(crate) struct AdmittedCapture<'source> {
    coordinates: SourceCoordinates<'source>,
    document: ErrorFreeChatFile,
}
impl<'source> AdmittedCapture<'source> {
    pub(crate) fn replay(self) -> ReplayedSource<'source, ErrorFreeChatFile> {
        // An admitted parse grants no JSON; its source model is what replays.
        let json = serde_json::to_vec(self.document.document()).expect("actual native model JSON");
        ReplayedSource::of(self.coordinates, self.document, json)
    }
}

/// Source-bound semantic findings are available only after parse admission.
pub(crate) struct AdmittedReview<'source> {
    coordinates: SourceCoordinates<'source>,
    owner: ErrorFreeChatFile<talkbank_model::ValidationAttempt>,
}

impl<'source> AdmittedReview<'source> {
    pub(crate) fn parse(
        parser: &impl ChatParser,
        source: &'source str,
        rules: talkbank_model::RuleSelection,
    ) -> Self {
        let parse = talkbank_model::SourceParseAttempt::parse(parser, source)
            .admit()
            .expect("authored CHAT admits its native parse");
        Self {
            coordinates: SourceCoordinates { source, origin: 0 },
            owner: parse.align().observe_validation(
                rules,
                &talkbank_model::NullErrorSink,
                talkbank_model::TranscriptName::Anonymous,
            ),
        }
    }

    pub(crate) fn findings(&self) -> impl Iterator<Item = (&ParseError, Option<&str>)> {
        self.owner.validation_diagnostics().iter().map(|finding| {
            let text = finding
                .location
                .span()
                .and_then(|span| self.coordinates.text(span));
            (finding, text)
        })
    }

    pub(crate) fn document(&self) -> &ChatFile {
        self.owner.document()
    }
}

pub(crate) struct ReplayedSource<'source, Document = ChatFile> {
    coordinates: SourceCoordinates<'source>,
    native: Document,
    json: Vec<u8>,
    /// What `ValidChatFile::from_json` made of `json`: the one door model
    /// JSON has back into the model.
    imported: Result<ValidChatFile, JsonImportRefusal>,
}
impl<'source, Document> ReplayedSource<'source, Document> {
    /// Import the JSON encoded once from the native source model.
    fn of(coordinates: SourceCoordinates<'source>, native: Document, json: Vec<u8>) -> Self {
        let imported = ValidChatFile::from_json(
            std::str::from_utf8(&json).expect("serde writes UTF-8"),
            talkbank_model::TranscriptName::Anonymous,
        );
        Self {
            coordinates,
            native,
            json,
            imported,
        }
    }
    pub(crate) fn native(&self) -> &Document {
        &self.native
    }
    /// The import of the native model's JSON, accepted or refused.
    pub(crate) fn imported(&self) -> &Result<ValidChatFile, JsonImportRefusal> {
        &self.imported
    }
    /// The import's validation refusal: the model it decoded and every
    /// diagnostic. Any other outcome fails the test.
    pub(crate) fn rejected(&self) -> &ValidationFailure {
        match &self.imported {
            Err(JsonImportRefusal::Rejected(failure)) => failure,
            Ok(_) => panic!("the JSON was expected to fail validation, and passed"),
            Err(other) => panic!("the JSON was expected to fail validation, not: {other}"),
        }
    }
    pub(crate) fn source(&self) -> &str {
        self.coordinates.source
    }
    pub(crate) fn json(&self) -> &[u8] {
        &self.json
    }
    pub(crate) fn native_text(&self, span: Span) -> Option<&str> {
        self.coordinates.text(span)
    }
}
pub(crate) struct RawReplay<'source> {
    replay: ReplayedSource<'source, LenientChatFile>,
    diagnostics: CompletedDiagnostics,
}
impl RawReplay<'_> {
    pub(crate) fn diagnostics(&self) -> &[ParseError] {
        self.diagnostics.diagnostics()
    }
}
impl<'source> std::ops::Deref for RawReplay<'source> {
    type Target = ReplayedSource<'source, LenientChatFile>;
    fn deref(&self) -> &Self::Target {
        &self.replay
    }
}

/// Completed native parsing and model review retain a single source association.
pub(crate) struct ReviewedCapture<'source> {
    coordinates: SourceCoordinates<'source>,
    review: talkbank_model::validation::ModelReview<LenientChatFile>,
    diagnostics: CompletedDiagnostics,
}
impl ReviewedCapture<'_> {
    pub(crate) fn document(&self) -> &talkbank_model::ReadOnlyChatFile {
        self.review.document()
    }
    pub(crate) fn diagnostics(&self) -> impl Iterator<Item = &ParseError> {
        self.diagnostics
            .diagnostics()
            .iter()
            .chain(self.review.diagnostics())
    }
    pub(crate) fn native_text(&self, span: Span) -> Option<&str> {
        self.coordinates.text(span)
    }
}

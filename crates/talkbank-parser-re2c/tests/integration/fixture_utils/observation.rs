//! Source-bound native fixture observations with consuming admission states.

/// One source owner whose operations depend on its admitted observation state.
pub struct NativeObservation<'source, State> {
    source: talkbank_model::FragmentSource<'source>,
    state: State,
}

/// Source extent admission precedes every native parser operation.
pub struct Unparsed;

#[derive(Debug, thiserror::Error)]
pub enum ObservationFailure {
    #[error(transparent)]
    Source(#[from] talkbank_model::FragmentRangeError),
    #[error(transparent)]
    Tool(#[from] talkbank_model::InternalFailure),
}

pub type NativeSource<'source> = NativeObservation<'source, Unparsed>;

/// A completed native attempt may retain ordinary recovery or rejection.
#[derive(Debug)]
pub struct Completed<T> {
    outcome: talkbank_model::ParseOutcome<T>,
    diagnostics: talkbank_model::CompletedDiagnostics,
}

/// The native operation produced a model with no parser findings.
#[derive(Debug)]
pub struct Clean<T>(T);

/// The native operation rejected its input and reported an ordinary error.
#[derive(Debug)]
pub struct ReportedRefusal(talkbank_model::CompletedDiagnostics);

/// Completed model review retains parse findings and computed validation artifacts.
#[derive(Debug)]
pub struct Reviewed {
    parsing: talkbank_model::CompletedDiagnostics,
    review: talkbank_model::validation::ModelReview<talkbank_model::LenientChatFile>,
}

#[derive(Debug)]
pub struct ReviewFault {
    parsing: talkbank_model::CompletedDiagnostics,
    failure: talkbank_model::InternalFailure,
}

#[derive(Debug, thiserror::Error)]
pub enum ReviewFailure<'source> {
    #[error("native parsing rejected before model review: {0:?}")]
    NoModel(Box<CompletedNative<'source, talkbank_model::LenientChatFile>>),
    #[error("native model review failed: {0:?}")]
    Fault(Box<NativeObservation<'source, ReviewFault>>),
}

pub type CompletedNative<'source, T> = NativeObservation<'source, Completed<T>>;
pub type CleanNative<'source, T> = NativeObservation<'source, Clean<T>>;
pub type RefusedNative<'source> = NativeObservation<'source, ReportedRefusal>;
pub type ReviewedNative<'source> = NativeObservation<'source, Reviewed>;

impl<State: std::fmt::Debug> std::fmt::Debug for NativeObservation<'_, State> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("NativeObservation")
            .field("source", &self.source.input())
            .field("extent", &self.source.whole_span())
            .field("state", &self.state)
            .finish()
    }
}

impl<'source, State> NativeObservation<'source, State> {
    pub const fn source(&self) -> talkbank_model::FragmentSource<'source> {
        self.source
    }
}

impl<'source> NativeObservation<'source, Unparsed> {
    pub fn new(
        input: &'source str,
        origin: usize,
    ) -> Result<Self, talkbank_model::FragmentRangeError> {
        Ok(Self {
            source: talkbank_model::FragmentSource::new(input, origin)?,
            state: Unparsed,
        })
    }

    fn capture<T>(
        self,
        parse: impl FnOnce(
            &str,
            usize,
            &talkbank_model::ErrorCollector,
        ) -> talkbank_model::ParseOutcome<T>,
    ) -> Result<CompletedNative<'source, T>, talkbank_model::InternalFailure> {
        let sink = talkbank_model::ErrorCollector::new();
        let outcome = parse(self.source.input(), self.source.whole_span().start(), &sink);
        let diagnostics = talkbank_model::CompletedDiagnostics::admit(sink.into_vec())?;
        Ok(NativeObservation {
            source: self.source,
            state: Completed {
                outcome,
                diagnostics,
            },
        })
    }

    pub fn file(
        self,
        parser: &impl talkbank_model::ChatParser,
    ) -> Result<
        CompletedNative<'source, talkbank_model::LenientChatFile>,
        talkbank_model::InternalFailure,
    > {
        self.capture(|input, origin, sink| parser.parse_chat_file(input, origin, sink))
    }

    pub fn main(
        self,
        parser: &impl talkbank_model::ChatParser,
    ) -> Result<CompletedNative<'source, talkbank_model::MainTier>, talkbank_model::InternalFailure>
    {
        self.capture(|input, origin, sink| parser.parse_main_tier(input, origin, sink))
    }

    pub fn utterance(
        self,
        parser: &impl talkbank_model::ChatParser,
    ) -> Result<CompletedNative<'source, talkbank_model::Utterance>, talkbank_model::InternalFailure>
    {
        self.capture(|input, origin, sink| parser.parse_utterance(input, origin, sink))
    }

    pub fn dependent(
        self,
        parser: &impl talkbank_model::ChatParser,
    ) -> Result<
        CompletedNative<'source, talkbank_model::DependentTier>,
        talkbank_model::InternalFailure,
    > {
        self.capture(|input, origin, sink| parser.parse_dependent_tier(input, origin, sink))
    }

    pub fn local_native_mor_tier(
        input: &'source str,
    ) -> Result<CompletedNative<'source, talkbank_model::MorTier>, ObservationFailure> {
        Ok(NativeSource::new(input, 0)?.capture(|input, _, sink| {
            talkbank_model::ChatParser::parse_mor_tier(
                &talkbank_parser_re2c::Re2cParser,
                input,
                0,
                sink,
            )
        })?)
    }

    pub fn local_primary_file(
        input: &'source str,
        parser: &talkbank_parser::TreeSitterParser,
    ) -> Result<CompletedNative<'source, talkbank_model::LenientChatFile>, ObservationFailure> {
        Ok(NativeSource::new(input, 0)?.capture(|input, _, sink| {
            talkbank_model::ParseOutcome::Parsed(parser.parse_chat_file_streaming(input, sink))
        })?)
    }

    pub fn local_native_mor_word(
        input: &'source str,
    ) -> Result<CompletedNative<'source, talkbank_model::MorWord>, ObservationFailure> {
        Ok(NativeSource::new(input, 0)?.capture(|input, _, sink| {
            talkbank_model::ChatParser::parse_mor_word(
                &talkbank_parser_re2c::Re2cParser,
                input,
                0,
                sink,
            )
        })?)
    }
}

impl<'source, T> NativeObservation<'source, Completed<T>> {
    pub fn discard_model(self) -> CompletedNative<'source, ()> {
        NativeObservation {
            source: self.source,
            state: Completed {
                outcome: self.state.outcome.map(|_| ()),
                diagnostics: self.state.diagnostics,
            },
        }
    }

    pub const fn outcome(&self) -> &talkbank_model::ParseOutcome<T> {
        &self.state.outcome
    }
    pub fn findings(&self) -> &[talkbank_model::ParseError] {
        self.state.diagnostics.diagnostics()
    }

    pub const fn recovered_model(&self) -> Option<&T> {
        match &self.state.outcome {
            talkbank_model::ParseOutcome::Parsed(model) => Some(model),
            talkbank_model::ParseOutcome::Rejected => None,
        }
    }

    pub fn clean(self) -> Result<CleanNative<'source, T>, Self> {
        match self {
            Self {
                source,
                state:
                    Completed {
                        outcome: talkbank_model::ParseOutcome::Parsed(model),
                        diagnostics,
                    },
            } if diagnostics.diagnostics().is_empty() => Ok(NativeObservation {
                source,
                state: Clean(model),
            }),
            refused => Err(refused),
        }
    }

    pub fn rejection(self) -> Result<RefusedNative<'source>, Self> {
        if self.state.outcome.is_rejected()
            && self.findings().iter().any(|finding| finding.is_error())
        {
            Ok(NativeObservation {
                source: self.source,
                state: ReportedRefusal(self.state.diagnostics),
            })
        } else {
            Err(self)
        }
    }
}

impl<T> NativeObservation<'_, Clean<T>> {
    pub const fn model(&self) -> &T {
        &self.state.0
    }
}

impl<'source> NativeObservation<'source, Completed<talkbank_model::LenientChatFile>> {
    pub fn review_with_alignment(
        self,
        name: talkbank_model::model::TranscriptName<'_>,
    ) -> Result<ReviewedNative<'source>, ReviewFailure<'source>> {
        let Self {
            source,
            state: Completed {
                outcome,
                diagnostics,
            },
        } = self;
        let talkbank_model::ParseOutcome::Parsed(file) = outcome else {
            return Err(ReviewFailure::NoModel(Box::new(NativeObservation {
                source,
                state: Completed {
                    outcome,
                    diagnostics,
                },
            })));
        };
        let policy = talkbank_model::RuleSelection::new();
        match file.review_with_policy(policy, name) {
            Ok(review) => Ok(NativeObservation {
                source,
                state: Reviewed {
                    parsing: diagnostics,
                    review,
                },
            }),
            Err(failure) => Err(ReviewFailure::Fault(Box::new(NativeObservation {
                source,
                state: ReviewFault {
                    parsing: diagnostics,
                    failure,
                },
            }))),
        }
    }
}

impl NativeObservation<'_, Reviewed> {
    pub fn model(&self) -> &talkbank_model::ReadOnlyChatFile {
        self.state.review.document()
    }
    pub fn parse_findings(&self) -> &[talkbank_model::ParseError] {
        self.state.parsing.diagnostics()
    }
    pub fn validation_findings(&self) -> &[talkbank_model::ParseError] {
        self.state.review.diagnostics()
    }
}

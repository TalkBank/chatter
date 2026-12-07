//! Read-only source and model pairs for transcript display.

use crate::model::{
    ChatFileRef, DependentTierEntry, FileRecordLine, HeaderLine, Line, TranscriptName,
    UnreadableLine,
};
use crate::validation::ModelReview;
use crate::{
    CompletedDiagnostics, InternalFailure, Location, ParseError, ReadOnlyChatFile, RuleSelection,
    Span, Utterance,
};

use super::{DocumentParser, ParseOutcome, SourceChatFile, SourceParseAttempt};

/// A parser's read-only result and the exact input it consumed.
///
/// This entry point works with either backend and carries both built and
/// unbuildable attempts. The transcript view can only be made from this owner.
#[derive(Debug)]
pub struct SourceBoundParse<'source> {
    source: &'source str,
    attempt: SourceParseAttempt,
}

impl<'source> SourceBoundParse<'source> {
    /// Parse once, retaining the exact source and the producer's findings.
    pub fn parse(parser: &impl DocumentParser, source: &'source str) -> Self {
        Self {
            source,
            attempt: SourceParseAttempt::parse(parser, source),
        }
    }

    /// The read-only model, if the producer built one.
    #[must_use]
    pub const fn document(&self) -> Option<&ReadOnlyChatFile> {
        self.attempt.document()
    }

    /// The producing diagnostics, including on an unbuildable input.
    #[must_use]
    pub fn diagnostics(&self) -> &[ParseError] {
        self.attempt.diagnostics()
    }

    /// Display the built model in the source that produced it.
    #[must_use]
    pub fn source_transcript(&self) -> Option<SourceTranscript<'_>> {
        self.document()
            .map(|document| SourceTranscript::of(self.source, document))
    }

    /// Review the producing model once with alignment and the supplied name.
    ///
    /// The result retains the original source, both diagnostic batches and
    /// the computed alignment for read-only display, including for invalid CHAT.
    ///
    /// # Errors
    /// The parser built no model, or parsing or model review had an internal fault.
    pub fn review_with_policy(
        self,
        rules: RuleSelection,
        name: TranscriptName<'_>,
    ) -> Result<SourceBoundReview<'source>, SourceReviewError> {
        let (outcome, findings) = self.attempt.into_report();
        let parse_diagnostics =
            CompletedDiagnostics::admit(findings).map_err(SourceReviewError::ParseFailure)?;
        let ParseOutcome::Parsed(file) = outcome else {
            return Err(SourceReviewError::Unbuildable(parse_diagnostics));
        };
        match file.review_with_policy(rules, name) {
            Ok(review) => Ok(SourceBoundReview {
                source: self.source,
                parse_diagnostics,
                review,
            }),
            Err(failure) => Err(SourceReviewError::ReviewFailure {
                parse_diagnostics,
                failure,
            }),
        }
    }

    /// Consume display access and release the producing input and attempt.
    /// The attempt retains its own diagnostics and admission transitions.
    #[must_use]
    pub fn into_parts(self) -> (&'source str, SourceParseAttempt) {
        (self.source, self.attempt)
    }
}

/// A completed semantic review bound to the original parse and source.
#[derive(Debug)]
pub struct SourceBoundReview<'source> {
    source: &'source str,
    parse_diagnostics: CompletedDiagnostics,
    review: ModelReview<SourceChatFile>,
}

impl SourceBoundReview<'_> {
    /// The model with its retained alignment, findings and review policy.
    #[must_use]
    pub const fn model_review(&self) -> &ModelReview<SourceChatFile> {
        &self.review
    }

    /// Intrinsic parser findings from the producing attempt.
    #[must_use]
    pub fn parse_diagnostics(&self) -> &[ParseError] {
        self.parse_diagnostics.diagnostics()
    }

    /// Display the reviewed model in its exact original source.
    #[must_use]
    pub fn source_transcript(&self) -> SourceTranscript<'_> {
        SourceTranscript::of(self.source, self.review.document())
    }
}

/// A source attempt that could not produce a completed semantic review.
#[derive(Debug, thiserror::Error)]
pub enum SourceReviewError {
    /// The parser produced findings without a model to review.
    #[error("the parser did not build a document")]
    Unbuildable(CompletedDiagnostics),
    /// An internal failure occurred during parsing.
    #[error("parsing failed internally: {0}")]
    ParseFailure(InternalFailure),
    /// An internal failure occurred while reviewing a completed parse.
    #[error("model review failed internally: {failure}")]
    ReviewFailure {
        /// Findings from parsing, before semantic review ran.
        parse_diagnostics: CompletedDiagnostics,
        /// The review's findings, including its internal failure.
        failure: InternalFailure,
    },
}

/// A source range and the text it covers.
///
/// Private construction checks the range against the producing input once,
/// including its UTF-8 boundaries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceText<'source> {
    span: Span,
    text: &'source str,
}

impl<'source> SourceText<'source> {
    /// Read a location from the supplied source.
    ///
    /// # Errors
    /// The location is unavailable or its range cannot be read from the source.
    pub fn locate(source: &'source str, location: Location) -> Result<Self, SourceTextError> {
        let span = location.span().ok_or(SourceTextError::Unlocated)?;
        let text = source
            .get(span.to_range())
            .ok_or(SourceTextError::OutsideSource(span))?;
        Ok(Self { span, text })
    }

    /// The byte span in the original source.
    #[must_use]
    pub const fn span(self) -> Span {
        self.span
    }

    /// The source bytes the span covers.
    #[must_use]
    pub const fn text(self) -> &'source str {
        self.text
    }
}

/// Why an observed model location cannot lend its source bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SourceTextError {
    /// The producer recorded no location for this part of the model.
    #[error("no source location was recorded")]
    Unlocated,
    /// The recorded span exceeds the source or splits a UTF-8 character.
    #[error("source span {}..{} cannot be read from its source", .0.start(), .0.end())]
    OutsideSource(Span),
}

/// Borrowed display access to a document and the source that produced it.
#[derive(Debug, Clone, Copy)]
pub struct SourceTranscript<'source> {
    source: &'source str,
    lines: &'source [Line],
}

impl<'source> SourceTranscript<'source> {
    fn of(source: &'source str, document: &'source ReadOnlyChatFile) -> Self {
        Self {
            source,
            lines: ChatFileRef::from(document).lines(),
        }
    }

    /// Visit the model sequence, with source-aware utterance entries.
    pub fn lines(self) -> impl ExactSizeIterator<Item = SourceLine<'source>> {
        self.lines.iter().map(move |line| match line {
            Line::Header(header) => SourceLine::Header(header),
            Line::Utterance(utterance) => SourceLine::Utterance(SourceUtterance {
                source: self.source,
                utterance,
            }),
            Line::Unreadable(line) => SourceLine::Unreadable(line),
            Line::Record(record) => SourceLine::Record(record),
        })
    }
}

/// An entry in a source transcript, in model order.
#[derive(Debug, Clone, Copy)]
pub enum SourceLine<'source> {
    /// A header with its original model provenance.
    Header(&'source HeaderLine),
    /// An utterance with its own source binding.
    Utterance(SourceUtterance<'source>),
    /// Source kept as unreadable by the parser.
    Unreadable(&'source UnreadableLine),
    /// A parser finding with no source line assigned to it.
    Record(&'source FileRecordLine),
}

/// A main tier and its dependent tiers, bound to their producing input.
#[derive(Debug, Clone, Copy)]
pub struct SourceUtterance<'source> {
    source: &'source str,
    utterance: &'source Utterance,
}

impl<'source> SourceUtterance<'source> {
    /// The utterance this view describes.
    #[must_use]
    pub const fn utterance(self) -> &'source Utterance {
        self.utterance
    }

    /// The body at the parser-recorded main-tier content location.
    ///
    /// # Errors
    /// The body location is unavailable or cannot be read from its source.
    pub fn main_body(self) -> Result<SourceText<'source>, SourceTextError> {
        SourceText::locate(self.source, self.utterance.main.content.location)
    }

    /// Every dependent tier in model order, each still bound to this source.
    pub fn dependent_tiers(self) -> impl ExactSizeIterator<Item = SourceDependentTier<'source>> {
        self.utterance
            .dependent_tiers
            .iter()
            .map(move |entry| SourceDependentTier {
                source: self.source,
                entry,
            })
    }
}

/// A dependent-tier entry paired with the input that supplied its locations.
#[derive(Debug, Clone, Copy)]
pub struct SourceDependentTier<'source> {
    source: &'source str,
    entry: &'source DependentTierEntry,
}

impl<'source> SourceDependentTier<'source> {
    /// The original dependent-tier entry, including its typed label.
    #[must_use]
    pub const fn entry(self) -> &'source DependentTierEntry {
        self.entry
    }

    /// The exact dependent-tier body. A written empty body has an empty range.
    ///
    /// # Errors
    /// The body location is unavailable or cannot be read from its source.
    pub fn body(self) -> Result<SourceText<'source>, SourceTextError> {
        let location = self
            .entry
            .content_span()
            .map_or(Location::Unlocated, Location::Located);
        SourceText::locate(self.source, location)
    }
}

//! Own the source/token/span relationship for source-aware file parsing.

use std::ops::Range;

use crate::lexer::{Lexer, LexerSpan};
use crate::source_text::{InvalidSourcePartition, SourcePartition, SourceSpanSlice, SourceText};
use crate::token::Token;

mod cursor;
pub(crate) use cursor::{TokenCursor, continuation_ending};
mod region;
use region::RegionFault;
pub(crate) use region::{NonEmptyRegion, ReportedRegionFailure};

/// A token selection admitted by its immutable lexer owner. Empty selections
/// are legitimate; tokens, spans and diagnostic source cannot be substituted
/// independently by consumers.
pub(crate) struct LocatedTokens<'tokens, 'source> {
    tokens: &'tokens [Token<'source>],
    ranges: SourceSpanSlice<'tokens, 'source>,
}

impl<'tokens, 'source> LocatedTokens<'tokens, 'source> {
    pub(crate) const fn source_text(&self) -> crate::source_text::SourceText<'source> {
        self.ranges.source()
    }

    pub(crate) fn source(&self) -> &'source str {
        self.source_text().whole_slice().text()
    }

    pub(crate) const fn tokens(&self) -> &'tokens [Token<'source>] {
        self.tokens
    }

    /// The maximal stretches of tokens between `separates` tokens, each with
    /// its byte span (its first token's start through its last token's end).
    /// Separator tokens belong to no stretch.
    pub(crate) fn runs(
        &self,
        separates: fn(&Token<'source>) -> bool,
    ) -> impl Iterator<Item = (&'tokens [Token<'source>], talkbank_model::Span)> + use<'tokens, 'source>
    {
        let spans = self.ranges.spans();
        let mut first = 0;
        self.tokens
            .chunk_by(move |left, right| separates(left) == separates(right))
            .filter_map(move |chunk| {
                let start = first;
                first += chunk.len();
                match chunk.first().map(separates) {
                    Some(false) => Some((
                        chunk,
                        talkbank_model::Span::new(spans[start].start, spans[first - 1].end),
                    )),
                    Some(true) | None => None,
                }
            })
    }

    /// Each token with its span, without consuming the selection.
    pub(crate) fn located(
        &self,
    ) -> impl DoubleEndedIterator<Item = (&'tokens Token<'source>, LexerSpan)> + use<'tokens, 'source>
    {
        self.tokens.iter().zip(self.ranges.spans().iter().cloned())
    }
}

/// Only lexing constructs this immutable owner of parallel token/span storage.
pub(crate) struct LexedSource<'source> {
    tokens: Vec<Token<'source>>,
    ranges: SourcePartition<'source>,
}

impl<'source> LexedSource<'source> {
    pub(crate) fn new(
        source: &'source str,
        condition: crate::lexer::StartCondition,
    ) -> Result<Self, InvalidSourcePartition> {
        Self::from_tokens(source, Lexer::new(source, condition))
    }

    fn from_tokens(
        source: &'source str,
        emissions: impl IntoIterator<Item = (Token<'source>, LexerSpan)>,
    ) -> Result<Self, InvalidSourcePartition> {
        let mut tokens = Vec::new();
        let ranges = SourcePartition::admit(
            SourceText::new(source),
            emissions.into_iter().map(|(token, span)| {
                tokens.push(token);
                span
            }),
        )?;
        Ok(Self { tokens, ranges })
    }

    pub(crate) fn admit(
        source: &'source str,
        condition: crate::lexer::StartCondition,
        errors: &impl talkbank_model::ErrorSink,
    ) -> talkbank_model::ParseOutcome<Self> {
        match Self::new(source, condition) {
            Ok(lexed) => talkbank_model::ParseOutcome::Parsed(lexed),
            Err(error) => {
                errors.report(talkbank_model::ParseError::at_location(
                    talkbank_model::ErrorCode::InternalError,
                    talkbank_model::DiagnosticLocation::Unlocated,
                    error.to_string(),
                ));
                talkbank_model::ParseOutcome::Rejected
            }
        }
    }

    pub(crate) fn source(&self) -> &'source str {
        self.ranges.source().whole_slice().text()
    }

    /// The text the tokens borrow from, for the parsers that slice it (the
    /// word parsers) and the converter that places against it. Minting it
    /// here keeps the tokens and the text one pairing.
    pub(crate) const fn source_text(&self) -> crate::source_text::SourceText<'source> {
        self.ranges.source()
    }

    pub(crate) fn tokens(&self) -> &[Token<'source>] {
        &self.tokens
    }

    /// Admit one nonempty cursor region from this immutable lexer run.
    /// Invalid producer indices report an internal failure, never bad CHAT.
    pub(crate) fn admit_region(
        &self,
        range: Range<usize>,
        errors: &impl talkbank_model::ErrorSink,
    ) -> Result<NonEmptyRegion<'_, 'source>, ReportedRegionFailure> {
        NonEmptyRegion::from_range(self, range).map_err(|fault| fault.report(errors))
    }

    /// All lexer tokens when there are any. Empty fragment input is an
    /// ordinary absence, not an invalid nonempty cursor selection. A tier
    /// fragment's body (`%wor`) is reported on it.
    pub(crate) fn whole_region(&self) -> Option<NonEmptyRegion<'_, 'source>> {
        NonEmptyRegion::whole(self)
    }

    /// A cursor region that may be empty: `None` for an empty selection,
    /// an internal failure for an invalid one.
    pub(crate) fn optional_region(
        &self,
        range: Range<usize>,
        errors: &impl talkbank_model::ErrorSink,
    ) -> Result<Option<NonEmptyRegion<'_, 'source>>, ReportedRegionFailure> {
        match NonEmptyRegion::from_range(self, range) {
            Ok(region) => Ok(Some(region)),
            Err(RegionFault::Empty { .. }) => Ok(None),
            Err(fault @ RegionFault::Outside { .. }) => Err(fault.report(errors)),
        }
    }

    /// Start a cursor whose iterator and source have this single owner.
    pub(crate) fn cursor(&self) -> TokenCursor<'_, 'source> {
        TokenCursor::new(self)
    }

    /// Whole-stream inspection has no caller-supplied range to validate.
    pub(crate) fn located(&self) -> impl DoubleEndedIterator<Item = (&Token<'source>, LexerSpan)> {
        self.whole_tokens().located()
    }

    pub(crate) fn whole_tokens(&self) -> LocatedTokens<'_, 'source> {
        LocatedTokens {
            tokens: &self.tokens,
            ranges: self.ranges.whole(),
        }
    }

    /// Select tokens once at their owner, before source-aware consumers run.
    pub(crate) fn admit_tokens(
        &self,
        range: Range<usize>,
        errors: &impl talkbank_model::ErrorSink,
    ) -> Result<LocatedTokens<'_, 'source>, ReportedRegionFailure> {
        self.select_range(range)
            .map_err(|fault| fault.report(errors))
    }

    fn select_range(&self, range: Range<usize>) -> Result<LocatedTokens<'_, 'source>, RegionFault> {
        let fault = || RegionFault::Outside {
            start: range.start,
            end: range.end,
            tokens: self.tokens.len(),
        };
        let ranges = self.ranges.select(range.clone()).ok_or_else(fault)?;
        // Collection established equal lengths. The admitted range selects
        // the corresponding token storage without a second admission branch.
        let tokens = &self.tokens[range];
        Ok(LocatedTokens { tokens, ranges })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use talkbank_model::{ErrorCode, ErrorCollector};

    fn reference_source() -> &'static str {
        include_str!("../../../../corpus/reference/annotation/retrace.cha")
    }

    /// Guards: invalid token selections report internal faults without fabricating source locations.
    /// Kind: boundary
    /// Not a type: source partition admission fixes lexer ranges while caller-provided token indices remain dynamic.
    /// State: [re2c-compiled-in-inputs]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn region_admission_refuses_empty_and_outside_producer_ranges_as_internal_faults()
    -> Result<(), Box<dyn std::error::Error>> {
        let input = reference_source();
        let lexed = LexedSource::new(input, crate::lexer::COND_INITIAL)?;
        let sink = ErrorCollector::new();
        assert!(lexed.admit_region(0..0, &sink).is_err());
        assert!(
            lexed
                .admit_region(0..lexed.tokens().len() + 1, &sink)
                .is_err()
        );
        let findings = sink.into_vec();
        assert_eq!(findings.len(), 2);
        assert!(
            findings
                .iter()
                .all(|finding| finding.code == ErrorCode::InternalError
                    && finding.location.span().is_none())
        );
        Ok(())
    }

    /// Guards: a selected reference region quotes its exact source extent when reporting a finding.
    /// Kind: contract
    /// Not a type: the partition fixes source ownership while emitted diagnostic coordinates and bytes remain observable adapter behavior.
    /// State: [re2c-compiled-in-inputs]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn admitted_region_retains_original_bytes_and_diagnostic_extent()
    -> Result<(), Box<dyn std::error::Error>> {
        let input = reference_source();
        let lexed = LexedSource::new(input, crate::lexer::COND_INITIAL)?;
        let sink = ErrorCollector::new();
        let region = lexed.admit_region(0..lexed.tokens().len(), &sink)?;
        assert_eq!(region.extent(), talkbank_model::Span::new(0, input.len()));
        assert_eq!(region.tokens().len(), lexed.tokens().len());
        region.report_error(
            ErrorCode::UnparsableContent,
            "region boundary control",
            &sink,
        );
        let findings = sink.into_vec();
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].location.span(), Some(region.extent()));
        Ok(())
    }

    /// Guards: an empty optional selection is an absence, reported as nothing, while
    ///   invalid indices report an internal failure (header content relies on the first).
    /// Kind: boundary
    /// Not a type: partition admission cannot decide a later caller token-range request.
    /// State: [re2c-compiled-in-inputs]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn optional_selection_distinguishes_empty_input_from_invalid_indices()
    -> Result<(), Box<dyn std::error::Error>> {
        let input = reference_source();
        let lexed = LexedSource::new(input, crate::lexer::COND_INITIAL)?;
        let sink = ErrorCollector::new();
        assert!(lexed.optional_region(0..0, &sink)?.is_none());
        assert!(sink.into_vec().is_empty());

        let sink = ErrorCollector::new();
        let outside = lexed.tokens().len() + 1;
        assert!(lexed.optional_region(outside..outside, &sink).is_err());
        let findings = sink.into_vec();
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].code, ErrorCode::InternalError);
        assert!(findings[0].location.span().is_none());
        Ok(())
    }

    /// Guards: raw lexer ranges must be ordered, complete UTF-8 slices before a source owner exists.
    /// Kind: boundary
    /// Not a type: generated lexer offsets are raw integers whose actual bytes must be admitted before any immutable proof can exist.
    /// State: synthetic lexer emissions in memory, with no filesystem or process effects.
    /// Concurrency: none, each admission consumes its own emission iterator.
    #[test]
    fn lexer_admission_refuses_invalid_emissions_before_region_selection()
    -> Result<(), Box<dyn std::error::Error>> {
        for (start, end) in [(0, 3), (1, 2), (2, 1)] {
            assert!(matches!(
                LexedSource::from_tokens("é", [(Token::Newline("é"), start..end)]),
                Err(InvalidSourcePartition::Range(_))
            ));
        }
        assert!(matches!(
            LexedSource::from_tokens("ab", [(Token::Newline("b"), 1..2)]),
            Err(InvalidSourcePartition::Discontinuous { .. })
        ));
        assert!(matches!(
            LexedSource::from_tokens("ab", [(Token::Newline("a"), 0..1)]),
            Err(InvalidSourcePartition::Incomplete { .. })
        ));
        let empty = LexedSource::new("", crate::lexer::COND_INITIAL)?;
        assert!(empty.whole_region().is_none());
        Ok(())
    }

    /// An empty body is admitted; invalid producer coordinates report an
    /// internal fault rather than panicking or becoming an empty body.
    /// Guards: empty token bodies retain source identity and invalid token requests reject.
    /// Kind: boundary
    /// Not a type: dynamic caller indices cross the immutable owner selection boundary after lexer admission.
    /// State: [re2c-compiled-in-inputs]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn token_selection_distinguishes_empty_bodies_from_invalid_ranges()
    -> Result<(), Box<dyn std::error::Error>> {
        let input = reference_source();
        let lexed = LexedSource::new(input, crate::lexer::COND_INITIAL)?;
        let count = lexed.tokens().len();
        let sink = ErrorCollector::new();
        for at in [0, count] {
            let selected = lexed.admit_tokens(at..at, &sink)?;
            assert!(std::ptr::eq(selected.source(), input));
            assert!(selected.tokens().is_empty());
        }
        assert!(sink.is_empty());
        for (start, end) in [(count + 1, count + 1), (1, 0), (0, count + 1)] {
            let errors = ErrorCollector::new();
            assert!(lexed.admit_tokens(start..end, &errors).is_err());
            let findings = errors.into_vec();
            assert_eq!(findings.len(), 1);
            assert_eq!(findings[0].code, ErrorCode::InternalError);
        }
        Ok(())
    }
}

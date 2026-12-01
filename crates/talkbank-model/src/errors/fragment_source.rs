//! Admitted caller source and its document coordinate range.

use super::{ErrorCode, ErrorSink, ParseError, Span, SpanShift};

/// The largest input a parser accepts: tree-sitter stores byte offsets as
/// `uint32_t`, so a longer input cannot be parsed faithfully.
pub const MAX_PARSER_INPUT_BYTES: usize = u32::MAX as usize;

/// Why a fragment cannot be admitted. Two distinct facts, never conflated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum FragmentRangeError {
    /// The input is longer than a parser can represent.
    #[error("input of {len} bytes exceeds the {MAX_PARSER_INPUT_BYTES}-byte parser input limit")]
    InputTooLarge {
        /// Length of the offered input in bytes.
        len: usize,
    },
    /// `origin + len` does not exist as a byte offset.
    #[error("document range starting at {origin} with length {len} overflows")]
    RangeOverflows {
        /// Requested document origin.
        origin: usize,
        /// Length of the offered input in bytes.
        len: usize,
    },
}

impl FragmentRangeError {
    /// Can `len` bytes placed at `origin` be parsed and located?
    ///
    /// # Why the arithmetic is separate from the value it guards
    ///
    /// So it can be TESTED. The failing input-size case through
    /// [`FragmentSource::new`] needs four gibibytes of text; split out, it is
    /// `check(0, MAX_PARSER_INPUT_BYTES + 1)` and costs nothing.
    ///
    /// # Errors
    ///
    /// [`InputTooLarge`](Self::InputTooLarge) when the input exceeds the parser
    /// limit; [`RangeOverflows`](Self::RangeOverflows) when its end offset does
    /// not exist.
    pub const fn check(origin: usize, len: usize) -> Result<(), Self> {
        if len > MAX_PARSER_INPUT_BYTES {
            return Err(Self::InputTooLarge { len });
        }
        match origin.checked_add(len) {
            Some(_) => Ok(()),
            None => Err(Self::RangeOverflows { origin, len }),
        }
    }

    /// No document location can be fabricated for an unrepresentable range.
    #[must_use]
    pub fn into_diagnostic(self) -> ParseError {
        ParseError::at_location(
            ErrorCode::ParseFailed,
            crate::DiagnosticLocation::Unlocated,
            self.to_string(),
        )
    }
}

/// Why a value cannot move from its fragment coordinates into the document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum FragmentRebaseError {
    /// An offered model span includes bytes the caller did not supply.
    #[error("span {span:?} is outside fragment input {input:?}")]
    OutsideInput {
        /// Offered coordinates, before translation.
        span: Span,
        /// The complete caller input in the producer's coordinate space.
        input: Span,
    },
}

/// A producer coordinate range cannot contain the admitted caller input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("fragment input starting at {input_start} with length {input_len} overflows")]
pub struct FragmentCoordinateError {
    /// Requested start in the producer coordinate space.
    pub input_start: usize,
    /// Length of the already admitted caller input.
    pub input_len: usize,
}

impl FragmentCoordinateError {
    /// Report a producer-coordinate fault without inventing a document location.
    #[must_use]
    pub fn into_diagnostic(self) -> ParseError {
        ParseError::at_location(
            ErrorCode::InternalError,
            crate::DiagnosticLocation::Unlocated,
            self.to_string(),
        )
    }
}

/// Both coordinate ranges exist. Only contained spans may cross this boundary.
#[derive(Clone, Copy)]
pub struct FragmentCoordinates<'a> {
    source: FragmentSource<'a>,
    input: Span,
}

impl<'a> FragmentCoordinates<'a> {
    /// Admit the producer range once, before any model is rebased.
    fn new(
        source: FragmentSource<'a>,
        input_start: usize,
    ) -> Result<Self, FragmentCoordinateError> {
        let input_end =
            input_start
                .checked_add(source.input.len())
                .ok_or(FragmentCoordinateError {
                    input_start,
                    input_len: source.input.len(),
                })?;
        Ok(Self {
            source,
            input: Span::new(input_start, input_end),
        })
    }

    /// Caller source whose admitted document range this map retains.
    #[must_use]
    pub const fn source(self) -> FragmentSource<'a> {
        self.source
    }

    /// Caller input in the producer coordinate space.
    #[must_use]
    pub const fn input_span(self) -> Span {
        self.input
    }

    /// Move a model through this admitted map, refusing out-of-input spans.
    pub fn rebase<T: SpanShift>(&self, value: T) -> Result<T, FragmentRebaseError> {
        value.try_map_spans(&mut |span| self.rebase_span(span))
    }

    /// Project a wrapper-owned diagnostic extent onto the caller input.
    /// Unlike model rebasing, this deliberately clips bytes outside the input.
    #[must_use]
    pub fn project_span(self, span: Span) -> Span {
        let start = span
            .start()
            .saturating_sub(self.input.start())
            .min(self.source.input.len());
        let end = span
            .end()
            .saturating_sub(self.input.start())
            .min(self.source.input.len());
        Span::new(self.source.origin + start, self.source.origin + end)
    }

    const fn rebase_span(&self, span: Span) -> Result<Span, FragmentRebaseError> {
        if span.start() < self.input.start() || span.end() > self.input.end() {
            return Err(FragmentRebaseError::OutsideInput {
                span,
                input: self.input,
            });
        }
        // Containment and admission of both coordinate ranges prove these
        // subtractions and additions exist and preserve the span's width.
        Ok(Span::new(
            self.source.origin + (span.start() - self.input.start()),
            self.source.origin + (span.end() - self.input.start()),
        ))
    }
}

impl FragmentRebaseError {
    /// Report failed model admission without inventing a document location.
    #[must_use]
    pub fn into_diagnostic(self) -> ParseError {
        ParseError::at_location(
            ErrorCode::InternalError,
            crate::DiagnosticLocation::Unlocated,
            self.to_string(),
        )
    }
}

/// The one line a line fragment (a header, a tier) may be: its text and at
/// most one line ending (`\n`, `\r\n` or `\r`), nothing after it. Shared by
/// both backends, so a fragment followed by a blank line is refused alike
/// rather than read as the line it precedes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FragmentLine<'a> {
    text: &'a str,
}

impl<'a> FragmentLine<'a> {
    /// Split off at most one final line ending. `None` when another line
    /// ending stands before it: the input holds a blank line after its
    /// line. A continuation (a line ending then a tab) inside the text is
    /// part of the line and stays.
    #[must_use]
    pub fn of(input: &'a str) -> Option<Self> {
        let text = input
            .strip_suffix("\r\n")
            .or_else(|| input.strip_suffix('\n'))
            .or_else(|| input.strip_suffix('\r'))
            .unwrap_or(input);
        match text.ends_with(['\n', '\r']) {
            true => None,
            false => Some(Self { text }),
        }
    }

    /// The line's text, without its line ending.
    #[must_use]
    pub const fn text(self) -> &'a str {
        self.text
    }
}

/// A fragment that a parser can read and whose document range exists.
#[derive(Clone, Copy)]
pub struct FragmentSource<'a> {
    input: &'a str,
    origin: usize,
}

impl<'a> FragmentSource<'a> {
    /// Reject an unparseable or unlocatable range before invoking a parser.
    pub fn new(input: &'a str, origin: usize) -> Result<Self, FragmentRangeError> {
        FragmentRangeError::check(origin, input.len())?;
        Ok(Self { input, origin })
    }

    /// Admit at a streaming parser boundary, reporting failure exactly once.
    pub fn admit(
        input: &'a str,
        origin: usize,
        errors: &impl ErrorSink,
    ) -> crate::ParseOutcome<Self> {
        match Self::new(input, origin) {
            Ok(source) => crate::ParseOutcome::parsed(source),
            Err(error) => {
                errors.report(error.into_diagnostic());
                crate::ParseOutcome::rejected()
            }
        }
    }

    /// Original caller text admitted with this origin.
    #[must_use]
    pub const fn input(self) -> &'a str {
        self.input
    }

    /// The complete admitted document range, including a known empty range.
    #[must_use]
    pub const fn whole_span(self) -> Span {
        // Admission proved `origin + len` exists.
        Span::new(self.origin, self.origin + self.input.len())
    }

    /// Retain a reusable mapping from producer coordinates into this document.
    pub fn coordinates_at(
        self,
        input_start: usize,
    ) -> Result<FragmentCoordinates<'a>, FragmentCoordinateError> {
        FragmentCoordinates::new(self, input_start)
    }

    /// Move input-relative model spans into the admitted document range.
    /// Reject any span outside the caller input; never clamp model coordinates.
    pub fn rebase<T: SpanShift>(self, value: T) -> Result<T, FragmentRebaseError> {
        self.relative_coordinates().rebase(value)
    }

    const fn relative_coordinates(self) -> FragmentCoordinates<'a> {
        FragmentCoordinates {
            source: self,
            input: Span::new(0, self.input.len()),
        }
    }

    /// Streaming parser boundary: report failed admission once and return no model.
    pub fn rebase_reporting<T: SpanShift>(
        self,
        value: T,
        errors: &impl ErrorSink,
    ) -> crate::ParseOutcome<T> {
        match self.rebase(value) {
            Ok(value) => crate::ParseOutcome::parsed(value),
            Err(error) => {
                errors.report(error.into_diagnostic());
                crate::ParseOutcome::rejected()
            }
        }
    }

    /// Rebase locations and labels, retaining snippet-relative context spans.
    pub fn error_sink<S: ErrorSink>(self, inner: &S) -> impl ErrorSink {
        FragmentSink {
            source: self,
            inner,
        }
    }
}

struct FragmentSink<'a, 's, S> {
    source: FragmentSource<'s>,
    inner: &'a S,
}

impl<S: ErrorSink> ErrorSink for FragmentSink<'_, '_, S> {
    fn report(&self, error: ParseError) {
        let coordinates = self.source.relative_coordinates();
        self.inner.report(super::span_shift::translate_diagnostic(
            error,
            &mut |span| {
                if self.source.input.is_empty() {
                    // An empty caller input owns its sole insertion point.
                    Ok(self.source.whole_span())
                } else {
                    coordinates.rebase_span(span)
                }
            },
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Test state errors-fragment-source-state: raw in-memory coordinate or diagnostic
    // observations, with no filesystem or process effects.

    /// An input longer than the parser limit is refused, at origin zero.
    ///
    /// SURVIVES the type change to `usize` spans: this is the tree-sitter
    /// input limit, which no span type expresses. Origin zero is the
    /// whole-file case that `parse_chat_file_streaming` admits.
    /// Guards: the parser-size admission boundary accepts its exact limit and refuses the next byte.
    /// Kind: wire
    /// Not a type: external input lengths must be checked before a `FragmentSource` can exist, and the arithmetic seam avoids allocating four GiB.
    /// State: [errors-fragment-source-state]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn an_input_past_the_parser_limit_is_refused() {
        assert!(FragmentRangeError::check(0, MAX_PARSER_INPUT_BYTES).is_ok());
        assert_eq!(
            FragmentRangeError::check(0, MAX_PARSER_INPUT_BYTES + 1),
            Err(FragmentRangeError::InputTooLarge {
                len: MAX_PARSER_INPUT_BYTES + 1
            })
        );
    }

    /// A range whose end cannot be computed at all is refused, not wrapped.
    /// Guards: document and producer admission reject ranges whose ends overflow.
    /// Kind: boundary
    /// Not a type: external origins remain raw machine integers before either coordinate proof is constructed.
    /// State: [errors-fragment-source-state]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn a_range_whose_end_overflows_is_refused() -> Result<(), Box<dyn std::error::Error>> {
        let source =
            FragmentSource::new("abc", 10).map_err(|error| format!("source: {error:?}"))?;
        assert!(matches!(
            source.coordinates_at(usize::MAX),
            Err(FragmentCoordinateError {
                input_start: usize::MAX,
                input_len: 3
            })
        ));
        assert_eq!(
            FragmentRangeError::check(usize::MAX, 1),
            Err(FragmentRangeError::RangeOverflows {
                origin: usize::MAX,
                len: 1
            })
        );
        Ok(())
    }

    /// Rebasing moves spans by the full signed distance, in both directions.
    /// Guards: a retained coordinate map preserves exact span width in both translation directions.
    /// Kind: contract
    /// Not a type: admission proves representable ranges while arithmetic must still implement the intended coordinate translation.
    /// State: [errors-fragment-source-state]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn rebasing_moves_spans_by_the_signed_distance() -> Result<(), Box<dyn std::error::Error>> {
        let source =
            FragmentSource::new("abc", 10).map_err(|error| format!("admitted: {error:?}"))?;
        assert_eq!(
            source
                .rebase(Span::new(1, 2))
                .map_err(|error| format!("contained span: {error:?}"))?,
            Span::new(11, 12)
        );
        assert_eq!(
            source
                .coordinates_at(12)
                .map_err(|error| format!("producer coordinates: {error:?}"))?
                .rebase(Span::new(14, 15))
                .map_err(|error| format!("contained span: {error:?}"))?,
            Span::new(12, 13)
        );
        Ok(())
    }

    /// Source admission cannot certify spans outside that source, even when
    /// their translated offsets would happen to fit in a machine integer.
    /// Guards: rebasing rejects model spans that extend outside either admitted input range.
    /// Kind: boundary
    /// Not a type: the map admits its ranges while an independently supplied `SpanShift` value can carry out-of-input spans.
    /// State: [errors-fragment-source-state]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn rebasing_rejects_spans_outside_the_admitted_source() -> Result<(), Box<dyn std::error::Error>>
    {
        let source =
            FragmentSource::new("abc", 10).map_err(|error| format!("admitted: {error:?}"))?;
        assert!(matches!(
            source.rebase(Span::new(0, 4)),
            Err(FragmentRebaseError::OutsideInput { .. })
        ));
        let coordinates = source
            .coordinates_at(12)
            .map_err(|error| format!("producer coordinates: {error:?}"))?;
        assert!(coordinates.rebase(Span::new(11, 13)).is_err());
        assert!(coordinates.rebase(Span::new(12, 16)).is_err());
        Ok(())
    }

    /// A contained span rebases exactly up to the maximum document offset.
    /// (An uncontained one is refused by the containment comparison before
    /// any offset arithmetic, as `rebasing_rejects_spans_outside_the_admitted_source`
    /// shows, so the origin cannot turn it into a clamped value.)
    /// Guards: contained model spans translate through the largest representable document endpoint.
    /// Kind: boundary
    /// Not a type: admission proves range existence while exact endpoint arithmetic remains an executable contract.
    /// State: [errors-fragment-source-state]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn rebasing_reaches_the_address_limit_exactly() -> Result<(), Box<dyn std::error::Error>> {
        let source = FragmentSource::new("a", usize::MAX - 1)
            .map_err(|error| format!("admitted: {error:?}"))?;
        assert_eq!(
            source
                .rebase(Span::new(0, 1))
                .map_err(|error| format!("contained span: {error:?}"))?,
            Span::new(usize::MAX - 1, usize::MAX)
        );
        Ok(())
    }

    /// Guards: invalid secondary spans reject diagnostic admission while preserving original message and snippet evidence.
    /// Kind: wire
    /// Not a type: external diagnostic payloads can contain an out-of-input label before the source-bound sink admits them.
    /// State: [errors-fragment-source-state]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn fragment_diagnostic_rejection_preserves_the_message_and_snippet()
    -> Result<(), Box<dyn std::error::Error>> {
        use crate::{DiagnosticLocation, ErrorCollector, ErrorContext, ErrorLabel};
        let source =
            FragmentSource::new("abc", 10).map_err(|error| format!("source: {error:?}"))?;
        let original = ParseError::new(
            ErrorCode::TestError,
            DiagnosticLocation::new(Span::new(0, 1)),
            ErrorContext::new("abc", Span::new(0, 1), "a"),
            "original failure",
        )
        .with_label(ErrorLabel::new(Span::new(2, 4), "invalid related extent"));
        let errors = ErrorCollector::new();
        source.error_sink(&errors).report(original.clone());
        let received = errors.into_vec();
        assert_eq!(received.len(), 1);
        assert_eq!(received[0].code, ErrorCode::InternalError);
        assert_eq!(received[0].location, DiagnosticLocation::Unlocated);
        assert_eq!(
            received[0].labels,
            [] as [crate::errors::source_location::ErrorLabel; 0]
        );
        assert_eq!(received[0].context, original.context);
        assert!(crate::CompletedDiagnostics::admit(received.clone()).is_err());
        assert!(received[0].message.contains("original failure"));
        assert!(received[0].message.contains("end: 3"));
        Ok(())
    }

    /// An empty input's only point rebases, whatever the producer offset.
    /// Guards: empty inputs retain their sole insertion point at arbitrary producer origins.
    /// Kind: policy
    /// Not a type: the empty source owns one point while mapping that point to the caller origin remains semantic behavior.
    /// State: [errors-fragment-source-state]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn empty_model_points_rebase_without_translation() -> Result<(), Box<dyn std::error::Error>> {
        let source = FragmentSource::new("", 0).map_err(|error| format!("source: {error:?}"))?;
        assert_eq!(source.rebase(Span::at(0)), Ok(Span::at(0)));
        assert_eq!(
            source
                .coordinates_at(usize::MAX)
                .map_err(|error| format!("empty producer range: {error:?}"))?
                .rebase(Span::at(usize::MAX)),
            Ok(Span::at(0))
        );
        Ok(())
    }
}

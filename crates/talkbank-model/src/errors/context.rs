//! Rich source snippets and expectations attached to parse diagnostics.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#File_Format>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>

use super::{FragmentRangeError, FragmentSource, Span};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::num::NonZeroUsize;

/// Source excerpt admission failed before a diagnostic context was constructed.
#[derive(Debug, Clone, Copy, thiserror::Error)]
pub enum SourceExcerptError {
    /// The requested range is reversed, outside the source, or splits UTF-8.
    #[error("excerpt range {start}..{end} is not a UTF-8 slice of source length {source_len}")]
    InvalidRange {
        /// Requested start byte.
        start: usize,
        /// Requested exclusive end byte.
        end: usize,
        /// Original source length in bytes.
        source_len: usize,
    },
    /// The excerpt cannot fit the model's snippet-coordinate space.
    #[error(transparent)]
    Unrepresentable(#[from] FragmentRangeError),
}

/// Rich error context for helpful error messages
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ErrorContext {
    /// The source text containing the error
    pub source_text: String,
    /// Byte offset span highlighting the error (relative to `source_text`)
    #[serde(flatten)]
    pub span: Span,
    /// What was actually found
    pub found: String,
}

impl miette::SourceCode for ErrorContext {
    fn read_span<'a>(
        &'a self,
        span: &miette::SourceSpan,
        context_lines_before: usize,
        context_lines_after: usize,
    ) -> Result<Box<dyn miette::SpanContents<'a> + 'a>, miette::MietteError> {
        read_source_span(
            "input",
            &self.source_text,
            NonZeroUsize::MIN,
            span,
            context_lines_before,
            context_lines_after,
        )
    }
}

/// Read a borrowed snippet without duplicating its mutable source/offset state.
pub(super) fn read_source_span<'a>(
    name: &str,
    source: &'a str,
    line_offset: NonZeroUsize,
    span: &miette::SourceSpan,
    context_lines_before: usize,
    context_lines_after: usize,
) -> Result<Box<dyn miette::SpanContents<'a> + 'a>, miette::MietteError> {
    let contents = miette::SourceCode::read_span(
        source.as_bytes(),
        span,
        context_lines_before,
        context_lines_after,
    )?;
    let line = (line_offset.get() - 1)
        .checked_add(contents.line())
        .ok_or(miette::MietteError::OutOfBounds)?;
    // Handlers add one-based line numbers and walk the entire returned context.
    // miette's line_count counts separators, not a final unterminated line.
    let trailing_line = usize::from(!matches!(contents.data().last(), Some(b'\n' | b'\r')));
    let extent = contents
        .line_count()
        .checked_add(trailing_line)
        .ok_or(miette::MietteError::OutOfBounds)?
        .max(1);
    line.checked_add(extent)
        .ok_or(miette::MietteError::OutOfBounds)?;
    Ok(Box::new(miette::MietteSpanContents::new_named(
        name.to_owned(),
        contents.data(),
        *contents.span(),
        line,
        contents.column(),
        contents.line_count(),
    )))
}

impl ErrorContext {
    /// Create error context from source text and byte span
    pub fn new(source_text: impl Into<String>, span: Span, found: impl Into<String>) -> Self {
        Self {
            source_text: source_text.into(),
            span,
            found: found.into(),
        }
    }

    /// Create error context from full source text and byte span, calculating line offset automatically
    ///
    /// This extracts a snippet around the span and calculates which line number it starts at
    ///
    /// Invalid byte ranges and unrepresentable snippet coordinates are errors,
    /// never substituted with an empty snippet. Valid zero-width ranges remain valid.
    pub fn from_source_with_span(
        full_source: &str,
        span_start: usize,
        span_end: usize,
        found: impl Into<String>,
    ) -> Result<Self, SourceExcerptError> {
        let text =
            full_source
                .get(span_start..span_end)
                .ok_or(SourceExcerptError::InvalidRange {
                    start: span_start,
                    end: span_end,
                    source_len: full_source.len(),
                })?;
        let admitted = FragmentSource::new(text, 0)?;

        let source_text = admitted.input().to_owned();

        // Create context with relative span (0..length within the snippet)
        let relative_span = Span::new(0, source_text.len());

        Ok(Self {
            source_text,
            span: relative_span,
            found: found.into(),
        })
    }
}

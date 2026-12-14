//! Post-processing helpers that enrich diagnostics with line/column and snippet context.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#File_Format>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

use crate::chat_formatting::{PlainDisplayResult, process_for_plain_display_mapped};
use crate::{
    DiagnosticContext, DiagnosticLabel, DiagnosticLocation, DiagnosticPresentation,
    DiagnosticSourceError, DisplaySpan, ErrorCode, LineColumn, ParseError, Span,
};

/// Check if an error code requires raw source display (no CHAT formatting)
///
/// Errors about formatting characters themselves should show raw control characters
/// so users can see what's wrong. For example:
/// - E356/E357: Unmatched underline markers
/// - E360: Invalid bullet delimiters
const fn requires_raw_display(code: &ErrorCode) -> bool {
    matches!(
        code,
        ErrorCode::UnmatchedUnderlineBegin
            | ErrorCode::UnmatchedUnderlineEnd
            | ErrorCode::InvalidMediaBullet
    )
}

/// Project errors against the full source they were reported in, each named
/// with that source's name.
///
/// Builds a source-bound index once for the batch, on the first finding.
/// Construction is O(source bytes), followed by one label-admission pass and
/// a fixed number of O(log lines) lookups per diagnostic. Display projection
/// additionally walks the selected snippet.
pub fn enhance_errors_with_source<'a>(
    errors: &'a [ParseError],
    full_source: &'a str,
    name: crate::SourceName,
) -> super::DisplayDiagnostics<'a> {
    super::DisplayDiagnostics::from_unpositioned(errors, full_source, name)
}

/// Admit all absolute ranges before computing the display window.
pub(super) fn project(
    error: &ParseError,
    index: &super::SourceIndex<'_>,
    observed: Option<LineColumn>,
) -> Result<DiagnosticPresentation, DiagnosticSourceError> {
    let full_source = index.source();
    let primary = match error.location {
        DiagnosticLocation::Known { span, .. } => span,
        DiagnosticLocation::Unlocated => return Err(DiagnosticSourceError::Unlocated),
    };
    if observed.is_none() && full_source.get(primary.to_range()).is_none() {
        return Err(DiagnosticSourceError::PrimaryRange {
            span: primary,
            source_len: full_source.len(),
        });
    }
    let mut min_byte = primary.start;
    let mut max_byte = primary.end;
    // Zero-width positions belong to their own line (including final empty EOF).
    let mut last_byte = if primary.is_empty() {
        primary.start
    } else {
        primary.end - 1
    };
    for (label_index, label) in error.labels.iter().enumerate() {
        if full_source.get(label.span.to_range()).is_none() {
            return Err(DiagnosticSourceError::LabelRange {
                index: label_index,
                span: label.span,
                source_len: full_source.len(),
            });
        }
        min_byte = min_byte.min(label.span.start);
        max_byte = max_byte.max(label.span.end);
        last_byte = last_byte.max(if label.span.is_empty() {
            label.span.start
        } else {
            label.span.end - 1
        });
    }
    if full_source.is_empty() {
        return Err(DiagnosticSourceError::EmptySource);
    }

    let position = observed.unwrap_or_else(|| index.position_of(primary.start));
    let (first_row, first_line) = index.line_containing(min_byte);
    let context_start = first_line.start();
    // The last line's content, without its terminator, unless a span
    // reaches into the terminator: an admitted span is never shortened,
    // including one ending inside CRLF.
    let context_end = index.line_containing(last_byte).1.end().max(max_byte);
    let context_text = &full_source[context_start..context_end];
    let mapped = if requires_raw_display(&error.code) {
        PlainDisplayResult::unformatted(context_text)
    } else {
        process_for_plain_display_mapped(context_text)
    };
    let project_span = |span: Span| {
        let projected = mapped.project_range(span.start - context_start, span.end - context_start);
        DisplaySpan::from_projected(if span.is_empty() {
            projected.collapsed()
        } else {
            projected
        })
    };
    let display_span = project_span(primary);
    let labels = error
        .labels
        .iter()
        .map(|label| DiagnosticLabel {
            span: project_span(label.span),
            message: label.message.clone(),
        })
        .collect();
    let context = DiagnosticContext {
        source_text: mapped.into_text(),
        span: display_span,
        first_line: LineColumn::from_zero_based(first_row, 0).line,
    };
    Ok(DiagnosticPresentation::new(
        primary, position, context, labels,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DiagnosticLocation, ErrorLabel, SourceDiagnostic, SourceIndex};

    fn render(source: &str, start: usize, end: usize, code: ErrorCode) -> SourceDiagnostic {
        let raw = ParseError::new(
            code,
            DiagnosticLocation::from_offsets(start, end),
            "Test error",
        );
        SourceDiagnostic::with_index(raw, &SourceIndex::new(source))
    }

    /// Guards: LF, CRLF and CR excerpts retain referenced terminator bytes.
    /// Kind: boundary
    /// Not a type: `SourceDiagnostic` admits all ranges and `SourceIndex::line_containing` binds
    ///   physical-window bounds to the immutable source. Range admission cannot choose which unreferenced final terminator
    ///   bytes display.
    /// State: none
    /// Concurrency: none
    #[test]
    fn physical_terminators_preserve_excerpt_and_admitted_spans()
    -> Result<(), Box<dyn std::error::Error>> {
        for ending in ["\n", "\r\n", "\r"] {
            let source = format!("first{ending}érror{ending}last");
            let start = "first".len() + ending.len();
            for end in start + "érror".len()..=start + "érror".len() + ending.len() {
                let rendered = render(&source, start, end, ErrorCode::UnknownError);
                let presentation = rendered
                    .presentation()
                    .map_err(|error| format!("admitted range: {error:?}"))?;
                assert_eq!(
                    presentation.position(),
                    crate::LineColumn::from_zero_based(1, 0)
                );
                assert_eq!(presentation.context().first_line(), 2);
                assert_eq!(presentation.context().source_text(), &source[start..end]);
                assert_eq!(presentation.context().span().to_range(), 0..end - start);
            }
        }
        Ok(())
    }

    /// Guards: Source projection supplies the second-line excerpt without changing the raw finding.
    /// Kind: boundary
    /// Not a type: `SourceDiagnostic` admits all ranges and `SourceIndex::line_containing` binds
    ///   physical-window bounds to the immutable source. The actual offsets and source bytes determine the rendered
    ///   window.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_enhance_errors_with_empty_context() -> Result<(), Box<dyn std::error::Error>> {
        let source = "line 1\nline 2 with error\nline 3\n";
        let raw = ParseError::build(ErrorCode::UnknownError)
            .at(14, 19)
            .message("Test error")
            .finish();
        let rendered = SourceDiagnostic::with_index(raw.clone(), &SourceIndex::new(source));
        assert_eq!(rendered.original(), &raw);
        let p = rendered
            .presentation()
            .map_err(|error| format!("source admission: {error:?}"))?;
        assert_eq!((p.position().line.get(), p.position().column.get()), (2, 8));
        assert_eq!(p.context().source_text(), "line 2 with error");
        assert_eq!(p.context().first_line(), 2);
        assert_eq!(p.context().span().to_range(), 7..12);
        Ok(())
    }

    /// Guards: Display uses a complete source line while retaining the original partial producer
    ///   context.
    /// Kind: boundary
    /// Not a type: `SourceDiagnostic` admits all ranges and `SourceIndex::line_containing` binds
    ///   physical-window bounds to the immutable source. The two observable representations have distinct output
    ///   obligations.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_enhance_errors_replaces_partial_context_with_full_line()
    -> Result<(), Box<dyn std::error::Error>> {
        let rendered = render(
            "line 1\nline 2 with error\nline 3\n",
            14,
            19,
            ErrorCode::UnknownError,
        );
        let context = rendered
            .context()
            .map_err(|error| format!("source admission: {error:?}"))?;
        assert_eq!(context.source_text(), "line 2 with error");
        Ok(())
    }

    /// Guards: The first-line finding renders at one-based position one.
    /// Kind: boundary
    /// Not a type: `SourceDiagnostic` admits all ranges and `SourceIndex::line_containing` binds
    ///   physical-window bounds to the immutable source. The external source prefix must map to the intended visible
    ///   position.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_enhance_errors_handles_first_line() -> Result<(), Box<dyn std::error::Error>> {
        let rendered = render("error first\nsecond\n", 0, 5, ErrorCode::UnknownError);
        let p = rendered
            .presentation()
            .map_err(|error| format!("source admission: {error:?}"))?;
        assert_eq!((p.position().line.get(), p.position().column.get()), (1, 1));
        assert_eq!(p.context().source_text(), "error first");
        assert_eq!(p.context().first_line(), 1);
        Ok(())
    }

    /// Guards: An unterminated last line retains its entire excerpt.
    /// Kind: boundary
    /// Not a type: `SourceDiagnostic` admits all ranges and `SourceIndex::line_containing` binds
    ///   physical-window bounds to the immutable source. EOF source bytes still determine final display geometry.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_enhance_errors_handles_last_line() -> Result<(), Box<dyn std::error::Error>> {
        let source = "first\nlast error";
        let start = source.find("error").ok_or("error")?;
        let rendered = render(source, start, source.len(), ErrorCode::UnknownError);
        let p = rendered
            .presentation()
            .map_err(|error| format!("source admission: {error:?}"))?;
        assert_eq!((p.position().line.get(), p.position().column.get()), (2, 6));
        assert_eq!(p.context().source_text(), "last error");
        assert_eq!(p.context().first_line(), 2);
        Ok(())
    }

    /// Guards: Marker-error excerpts preserve raw underline control characters.
    /// Kind: policy
    /// Not a type: `SourceDiagnostic` admits all ranges and `SourceIndex::line_containing` binds
    ///   physical-window bounds to the immutable source. The diagnostic-code-specific raw-display policy is semantic.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_enhance_preserves_raw_formatting_for_marker_errors()
    -> Result<(), Box<dyn std::error::Error>> {
        let source = "hello \u{0002}\u{0001}bad\u{0002}\u{0002} world\n";
        let rendered = render(source, 6, 8, ErrorCode::UnmatchedUnderlineBegin);
        let context = rendered
            .context()
            .map_err(|error| format!("source admission: {error:?}"))?;
        assert_eq!(context.source_text(), source.trim_end_matches('\n'));
        assert_eq!(context.span().to_range(), 6..8);
        Ok(())
    }

    /// Guards: Ordinary excerpts remove controls and map the highlight into display bytes.
    /// Kind: boundary
    /// Not a type: `SourceDiagnostic` admits all ranges and `SourceIndex::line_containing` binds
    ///   physical-window bounds to the immutable source. The actual normalization and offset mapping require observable
    ///   output.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_enhance_applies_formatting_for_normal_errors() -> Result<(), Box<dyn std::error::Error>>
    {
        let source = "hello \u{0002}\u{0001}bad\u{0002}\u{0002} world\n";
        let rendered = render(source, 14, 19, ErrorCode::UnknownError);
        let context = rendered
            .context()
            .map_err(|error| format!("source admission: {error:?}"))?;
        assert_eq!(context.source_text(), "hello bad world");
        assert_eq!(context.span().to_range(), 10..15);
        Ok(())
    }

    /// Guards: Main and secondary tier labels share one formatted multi-line context.
    /// Kind: boundary
    /// Not a type: `SourceDiagnostic` admits all ranges and `SourceIndex::line_containing` binds
    ///   physical-window bounds to the immutable source. Admitted ranges cannot establish that every projected label
    ///   selects its intended text.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_enhance_multi_line_context_with_label() -> Result<(), Box<dyn std::error::Error>> {
        let source = "line 1\n*CHI:\thello world .\n%wor:\thello world\nline 4\n";
        let main = source.find("*CHI:").ok_or("main tier")?;
        let wor = source.find("%wor:").ok_or("wor tier")?;
        let end = source[wor..].find('\n').ok_or("wor end")? + wor;
        let raw = ParseError::build(ErrorCode::PhoCountMismatchTooFew)
            .at(main, wor - 1)
            .message("Alignment mismatch")
            .label(ErrorLabel::new(Span::new(wor, end), "%wor tier"))
            .finish();
        let rendered = SourceDiagnostic::with_index(raw.clone(), &SourceIndex::new(source));
        let p = rendered
            .presentation()
            .map_err(|error| format!("source admission: {error:?}"))?;
        let text = p.context().source_text();
        assert!(text.contains("*CHI:") && text.contains("%wor:"));
        assert_eq!(p.context().first_line(), 2);
        let label_text = &text[p.labels()[0].span().to_range()];
        assert!(label_text.starts_with("%wor:") && label_text.ends_with("hello world"));
        assert!(
            !label_text.contains('\t'),
            "labels use formatted display bytes, not raw tabbed offsets"
        );
        assert!(p.labels()[0].span().start() > p.context().span().start());
        assert_eq!(rendered.original(), &raw, "absolute labels remain intact");
        Ok(())
    }

    /// Guards: A backward label expands the context to preceding lines.
    /// Kind: boundary
    /// Not a type: `SourceDiagnostic` admits all ranges and `SourceIndex::line_containing` binds
    ///   physical-window bounds to the immutable source. The window must include the actual earlier referenced range.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_enhance_label_before_primary() -> Result<(), Box<dyn std::error::Error>> {
        let source = "alpha\nbeta\ngamma error\ndelta\n";
        let gamma = source.find("gamma").ok_or("gamma")?;
        let raw = ParseError::build(ErrorCode::UnknownError)
            .at(gamma, gamma + 11)
            .message("Error with backward label")
            .label(ErrorLabel::new(Span::new(0, 5), "related"))
            .finish();
        let rendered = SourceDiagnostic::with_index(raw, &SourceIndex::new(source));
        let p = rendered
            .presentation()
            .map_err(|error| format!("source admission: {error:?}"))?;
        assert_eq!(p.context().source_text(), "alpha\nbeta\ngamma error");
        assert_eq!(p.context().first_line(), 1);
        assert_eq!(p.labels()[0].span().to_range(), 0..5);
        Ok(())
    }

    /// Guards: The per-line view the TUI draws splits the display window by
    ///   LF, CRLF and CR, numbers lines from the file, and puts the primary
    ///   span's part on each line it covers: after a multibyte word and an
    ///   expanded tab on the first line, from the start of the second, and as
    ///   an empty point for a zero-width span.
    /// Kind: boundary
    /// Not a type: `ContextLine` is built only from an admitted projection;
    ///   the claim is the splitting and intersection arithmetic on actual
    ///   bytes with each terminator.
    /// State: none
    /// Concurrency: none
    #[test]
    fn context_lines_carry_each_lines_part_of_the_span() -> Result<(), Box<dyn std::error::Error>> {
        for ending in ["\n", "\r\n", "\r"] {
            let source = format!("@Begin{ending}*CHI:\tcafé x .{ending}%mor:\tn|x .{ending}@End");
            let start = source.find("x .").ok_or("x")?;
            let end = source.find("n|x").ok_or("n|x")? + "n|x".len();
            let spanning = render(&source, start, end, ErrorCode::UnknownError);
            let lines: Vec<_> = spanning
                .context()
                .map_err(|e| e.to_string())?
                .lines()
                .collect();
            let seen: Vec<_> = lines
                .iter()
                .map(|line| (line.number().get(), line.highlight()))
                .collect();
            assert_eq!(
                seen,
                [
                    (2, Some(("*CHI:   café ", "x ."))),
                    (3, Some(("", "%mor:   n|x"))),
                ],
                "{ending:?}"
            );
            let point = render(&source, start, start, ErrorCode::UnknownError);
            let lines: Vec<_> = point
                .context()
                .map_err(|e| e.to_string())?
                .lines()
                .collect();
            assert_eq!(lines.len(), 1);
            assert_eq!(lines[0].highlight(), Some(("*CHI:   café ", "")));
        }
        Ok(())
    }
}

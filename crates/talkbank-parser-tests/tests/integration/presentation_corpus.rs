//! Presentation consumes computed spec diagnostics; it never certifies validity.
use super::*;
use talkbank_model::{CompletedDiagnostics, Severity};
use talkbank_transform::SuppressedCodes;

/// Guards: Reference display processing preserves styles and UTF8 source-to-display coordinates.
/// Kind: contract
/// Not a type: SourceIndex owns immutable source geometry and diagnostic display mapping retains
///   its producing source. Consumers use the public index and mapped display APIs after internal
///   line-end selection became source-owned. Actual reference tabs timing bullets underline markers
///   multibyte text collapsed selections and out-of-source offsets must retain complete display
///   ranges and event positions.
/// State: ChatCorpus reads immutable authored reference files through the admitted runtime
///   checkout. Each file produces local source indexes processors and mapped display text. No file
///   is modified.
/// Concurrency: The corpus and all processor state belong to this test. Shared source files are
///   read-only.
#[test]
fn reference_display_events_preserve_style_and_byte_mapping() {
    use talkbank_model::errors::chat_formatting::{
        ChatTextProcessor, DisplayEvent, process_for_plain_display_mapped,
    };
    let corpus = ChatCorpus::reference().expect("reference corpus");
    let mut style_events = [0; 2];
    for fixture in corpus.fixtures() {
        let source = fixture.source();
        let index = talkbank_model::errors::line_map::SourceIndex::new(source);
        let source_len = source.len();
        let (mut line, mut column) = (0, 0);
        for (offset, byte) in source.bytes().enumerate() {
            assert_eq!(index.line_col_of(offset), (line, column));
            if byte == b'\n' {
                line += 1;
                column = 0;
            } else {
                column += 1;
            }
        }
        assert_eq!(index.line_col_of(source_len), (line, column));
        // Out-of-source offsets select the final line; columns remain byte
        // distances rather than silently becoming a clamped source position.
        assert_eq!(
            index.line_col_of(usize::MAX),
            (line, usize::MAX - (source_len - column))
        );
        let mapped = process_for_plain_display_mapped(source);
        let mut processor = ChatTextProcessor::new(source);
        let mut display = String::new();
        let mut underlined = false;
        assert_eq!(
            mapped.map_offset(0),
            0,
            "origin is fixed even without a stored breakpoint"
        );
        while let Some(event) = processor.next_event() {
            match event {
                DisplayEvent::Char(ch) => display.push(ch),
                DisplayEvent::TabSpaces(count) => {
                    assert_eq!(count, 8 - display.len() % 8);
                    display.extend(std::iter::repeat_n(' ', count));
                }
                DisplayEvent::Bullet => display.push('•'),
                DisplayEvent::UnderlineBegin => {
                    underlined = true;
                    style_events[0] += 1;
                    assert!(source[..processor.char_pos()].ends_with("\u{0002}\u{0001}"));
                }
                DisplayEvent::UnderlineEnd => {
                    underlined = false;
                    style_events[1] += 1;
                    assert!(source[..processor.char_pos()].ends_with("\u{0002}\u{0002}"));
                }
            }
            assert_eq!(processor.is_underlined(), underlined);
            assert!(source.is_char_boundary(processor.char_pos()));
            assert_eq!(processor.display_pos(), display.len());
            assert_eq!(mapped.map_offset(processor.char_pos()), display.len());
        }
        assert_eq!(processor.char_pos(), source.len());
        assert_eq!(mapped.text(), display);
        // Presentation accepts byte spans from external clients. Interior
        // UTF-8 bytes and collapsed/reversed selections still need a usable
        // display range, not a slicing panic or partial rendered character.
        for offset in 0..=source.len() {
            for end in [
                offset,
                offset.saturating_sub(1),
                (offset + 1).min(source.len()),
            ] {
                let (start, end) = mapped.map_span(offset, end);
                assert!(start <= end && end <= display.len());
                let selected = display
                    .get(start..end)
                    .expect("whole UTF-8 display characters");
                assert_eq!(selected.is_empty(), start == display.len());
            }
        }
        assert_eq!(
            mapped.map_span(source.len(), source.len()),
            (display.len(), display.len())
        );
        assert_eq!(
            mapped.map_span(usize::MAX, usize::MAX),
            (display.len(), display.len()),
            "out-of-source spans clamp to the owned display's EOF"
        );
        assert_eq!(mapped.into_text(), display);
    }
    assert!(
        style_events.iter().all(|count| *count > 0),
        "both style transitions need reference witnesses"
    );
}

// Test concurrency talkbank-parser-tests-presentation-corpus-isolation: each delivery mode owns
// its collector. They share immutable source findings and have no background producer.

// Test state talkbank-parser-tests-presentation-corpus-state: repository-authored specimens
// supply real parser and validation findings. A local collector captures delivery.

/// Guards: Completed spec findings retain exact evidence through presentation policies.
/// Kind: contract
/// Not a type: CompletedDiagnostics retains intrinsic provenance, severity is derived from each
///   code, and View selects a closed suppression. Actual source findings must preserve code,
///   order, multiplicity and source context, and lose exactly the suppressed code. Wire cases pin the kind vocabulary.
/// State: [talkbank-parser-tests-presentation-corpus-state]
/// Concurrency: [talkbank-parser-tests-presentation-corpus-isolation]
#[test]
fn spec_findings_preserve_evidence_through_presentation_policies() {
    #[derive(Clone, Copy)]
    enum View {
        Original,
        Disable,
    }
    impl View {
        fn policy(self, target: talkbank_model::ErrorCode) -> SuppressedCodes {
            match self {
                Self::Original => SuppressedCodes::default(),
                Self::Disable => SuppressedCodes::of(&[target]),
            }
        }
    }
    use talkbank_model::DiagnosticKind;
    use talkbank_model::errors::codes::CheckStatus;
    for (kind, kind_wire) in [
        (DiagnosticKind::InternalFailure, "internal_failure"),
        (DiagnosticKind::Invalidity, "invalidity"),
        (DiagnosticKind::Deprecation, "deprecation"),
        (DiagnosticKind::Style, "style"),
        (DiagnosticKind::Unmodeled, "unmodeled"),
    ] {
        let wire = serde_json::to_value(kind).expect("public kind wire");
        assert_eq!(wire, serde_json::json!(kind_wire));
        let restored: DiagnosticKind =
            serde_json::from_value(wire).expect("public kind reconstruction");
        assert_eq!(restored, kind);
    }
    let parser = TreeSitterParser::new().expect("parser");
    let corpus = ChatCorpus::specification().expect("canonical spec corpus");
    let mut observed = [0; 2];
    let mut interior_span_witnesses = 0;
    let mut context_source_witnesses = 0;
    for fixture in corpus.fixtures() {
        let errors = ErrorCollector::new();
        let mut file = parser.parse_chat_file_streaming(fixture.source(), &errors);
        file.report(
            talkbank_model::validation::ReportCoverage::complete(),
            &errors,
            TranscriptName::Anonymous,
        );
        let completed = CompletedDiagnostics::admit(errors.into_vec())
            .expect("presentation producer completed");
        let computed = completed.diagnostics();
        let Some(first) = computed.first() else {
            continue;
        };
        let target = first.code;
        for finding in computed {
            // Raw diagnostics lend their current immutable context directly.
            context_source_witnesses +=
                usize::from(miette::Diagnostic::source_code(finding).is_some());
            assert_ne!(
                finding.code.check_status(),
                CheckStatus::Planned,
                "a producer cannot emit an unimplemented rule: {}",
                finding.code
            );
            let span = finding
                .location
                .span()
                .unwrap_or_else(|| panic!("located diagnostic: {finding:?}"));
            let byte_range: std::ops::Range<usize> = span.into();
            assert_eq!(byte_range, span.to_range());
            assert_eq!(talkbank_model::Span::try_from(byte_range), Ok(span));
            assert!(span.contains_span(span));
            assert_eq!(span.contains_offset(span.start()), !span.is_empty());
            assert!(!span.contains_offset(span.end()));
            if span.len() > 1 {
                let point = talkbank_model::Span::new(span.start() + 1, span.start() + 1);
                assert!(span.contains_span(point));
                assert!(point.is_empty());
                assert!(
                    !span.overlaps(point),
                    "empty insertion span covers no bytes"
                );
                assert!(!point.overlaps(span), "overlap is symmetric");
                let byte = talkbank_model::Span::new(point.start(), point.end() + 1);
                assert!(
                    span.overlaps(byte) && byte.overlaps(span),
                    "a widened point covers a byte"
                );
                interior_span_witnesses += 1;
            }
            observed[usize::from(finding.severity() == Severity::Warning)] += 1;
            // Offset/span entry points cannot invent line/column metadata.
            for located in [
                talkbank_model::ParseError::build(finding.code)
                    .message(finding.message.clone())
                    .at(
                        finding.location.span().expect("located diagnostic").start(),
                        finding.location.span().expect("located diagnostic").end(),
                    ),
                talkbank_model::ParseError::build(finding.code)
                    .at_span(finding.location.span().expect("located diagnostic"))
                    .message(finding.message.clone()),
            ] {
                let located = located.finish();
                assert_eq!(
                    located.location.span().expect("located diagnostic"),
                    finding.location.span().expect("located diagnostic")
                );
                assert_eq!(located.location.position().map(|p| p.line.get()), None);
                assert_eq!(located.location.position().map(|p| p.column.get()), None);
            }
            if let Some(context) = &finding.context {
                let contextual = talkbank_model::ParseError::build(finding.code)
                    .message(finding.message.clone())
                    .location(finding.location)
                    .context_from_source(
                        context.source_text.clone(),
                        context.span.start()..context.span.end(),
                        context.found.clone(),
                    )
                    .finish();
                let actual = contextual.context.expect("requested source context");
                assert_eq!(actual.source_text, context.source_text);
                assert_eq!(actual.span, context.span);
                assert_eq!(actual.found, context.found);
                let from_span = talkbank_model::ParseError::from_source_span(
                    finding.code,
                    context.span,
                    context.source_text.clone(),
                    context.found.clone(),
                    finding.message.clone(),
                );
                assert_eq!(from_span.context, Some(actual));
                assert_eq!(
                    from_span.location.span().expect("located diagnostic"),
                    context.span
                );
                assert_eq!(from_span.severity(), finding.severity());
                assert_eq!(from_span.message, finding.message);
            }
            // Reconstruct actual producer findings through the public builder.
            // Only the complete message/location state permits `finish`.
            let mut builder = talkbank_model::ParseError::build(finding.code)
                .location(finding.location)
                .message(finding.message.clone());
            if let Some(context) = &finding.context {
                builder = builder.context(context.clone());
            }
            if let Some(suggestion) = &finding.suggestion {
                builder = builder.suggestion(suggestion.clone());
            }
            for label in &finding.labels {
                builder = builder.label(label.clone());
            }
            let rebuilt = builder.finish();
            // The builder cannot attach a speaker timing finding: only the
            // walk over a parsed file makes one. Every other field must match.
            let mut producer = serde_json::to_value(finding).expect("producer diagnostic wire");
            if let Some(fields) = producer.as_object_mut() {
                fields.remove("speaker_timing");
            }
            assert_eq!(
                serde_json::to_value(&rebuilt).expect("rebuilt diagnostic wire"),
                producer,
                "{}: builder preserves every wire field",
                fixture.path().display()
            );
        }
        for view in [View::Original, View::Disable] {
            let policy = view.policy(target);
            let expected: Vec<_> = computed
                .iter()
                .filter(|finding| match view {
                    View::Disable => finding.code != target,
                    View::Original => true,
                })
                .cloned()
                .collect();
            assert_eq!(
                policy.apply_all(computed.to_vec()),
                expected,
                "{}",
                fixture.path().display()
            );
        }
    }
    eprintln!(
        "presentation producer findings: {}; kind wire rows: 5",
        observed.iter().sum::<usize>()
    );
    assert!(
        observed.iter().all(|count| *count > 0),
        "need computed errors and warnings: {observed:?}"
    );
    assert!(
        interior_span_witnesses > 0,
        "spec diagnostics must witness an interior insertion point"
    );
    assert!(
        context_source_witnesses > 0,
        "spec diagnostics must exercise current source-context borrowing"
    );
}

/// Guards: Missing-end insertion remains valid at exact source EOF
/// Kind: contract
/// Not a type: CompletedDiagnostics admits intrinsic producer completion before rendering or policy
///   selection. Raw ParseError now borrows its current ErrorContext and has no rendering cache, so
///   two finding clones, three Debug renders and two JSON snapshots per finding are removed. Closed
///   View derives its concrete policy, five kind wire rows run once, and expected
///   severity counts are retained across all delivery adapters. The E502 no-end-header example with and without its final
///   newline must retain exactly one EOF insertion diagnostic and enrich it with the independently
///   computed one-based line/column and readable display context.
/// State: [talkbank-parser-tests-presentation-corpus-state]
/// Concurrency: [talkbank-parser-tests-presentation-corpus-isolation]
#[test]
fn missing_end_spec_keeps_its_legitimate_eof_location_when_rendered() {
    use talkbank_model::model::TranscriptName;
    use talkbank_model::{ErrorCollector, SourceIndex, enhance_errors_with_index};
    use talkbank_parser::TreeSitterParser;
    let fixture = include_str!("../../../../spec/rules/E502/no-end-header.cha");
    let parser = TreeSitterParser::new().expect("parser");
    for source in [fixture, fixture.strip_suffix('\n').expect("final newline")] {
        let sink = ErrorCollector::new();
        let mut file = parser.parse_chat_file_streaming(source, &sink);
        file.report(
            talkbank_model::validation::ReportCoverage::new(
                talkbank_model::RuleSelection::new(),
                talkbank_model::validation::AlignmentValidation::Structure,
            ),
            &sink,
            TranscriptName::Anonymous,
        );
        let completed =
            CompletedDiagnostics::admit(sink.into_vec()).expect("EOF diagnosis completed");
        let diagnostics = completed.diagnostics();
        let [error] = diagnostics else {
            panic!("one missing-end diagnosis")
        };
        assert_eq!(error.code.as_str(), "E502");
        let span = error.location.span().expect("located diagnostic");
        assert_eq!(span.start(), source.len());
        assert_eq!(span.start(), span.end());
        let index = SourceIndex::new(source);
        let (line, column) = index.line_col_of(span.start());
        let rendered: Vec<_> = enhance_errors_with_index(diagnostics, &index).collect();
        let rendered = &rendered[0];
        assert_eq!(
            rendered
                .location()
                .expect("admitted EOF")
                .span()
                .expect("located diagnostic"),
            span,
            "EOF is not an out-of-bounds offset"
        );
        assert_eq!(
            rendered
                .location()
                .expect("admitted EOF")
                .position()
                .map(|p| p.line.get()),
            Some(line + 1)
        );
        assert_eq!(
            rendered
                .location()
                .expect("admitted EOF")
                .position()
                .map(|p| p.column.get()),
            Some(column + 1)
        );
        let context = rendered.context().expect("display context");
        assert!(
            context
                .source_text()
                .get(context.span().to_range())
                .is_some()
        );
    }
}

/// Guards: Deleting a real revision preserves complete diagnostics without fabricated context
/// Kind: journey
/// Not a type: CompletedDiagnostics admits intrinsic producer completion before rendering or policy
///   selection. Raw ParseError now borrows its current ErrorContext and has no rendering cache, so
///   two finding clones, three Debug renders and two JSON snapshots per finding are removed. Closed
///   View derives its concrete policy, five kind wire rows run once, and expected
///   severity counts are retained across all delivery adapters. A native incremental deletion from
///   The E502 no-end-header example to empty source must keep nonempty completed ordinary findings and preserve their
///   original JSON while every source-presentation attempt refuses missing bytes. Initial and
///   updated revision findings are now intrinsically admitted.
/// State: [talkbank-parser-tests-presentation-corpus-state]
/// Concurrency: [talkbank-parser-tests-presentation-corpus-isolation]
#[test]
fn deleting_spec_buffer_preserves_empty_source_diagnostics_when_rendered() {
    use talkbank_model::model::TranscriptName;
    use talkbank_model::{ErrorCollector, SourceIndex, enhance_errors_with_index};
    use talkbank_parser::TreeSitterParser;

    let fixture = include_str!("../../../../spec/rules/E502/no-end-header.cha");
    let parser = TreeSitterParser::new().expect("parser");
    let initial = ErrorCollector::new();
    let (_, previous) = parser.parse_chat_file_revision(fixture.to_owned(), None, &initial);
    drop(CompletedDiagnostics::admit(initial.into_vec()).expect("initial revision completed"));
    let sink = ErrorCollector::new();
    let (mut file, _) = parser.parse_chat_file_revision(String::new(), previous.ok(), &sink);
    file.report(
        talkbank_model::validation::ReportCoverage::new(
            talkbank_model::RuleSelection::new(),
            talkbank_model::validation::AlignmentValidation::Structure,
        ),
        &sink,
        TranscriptName::Anonymous,
    );
    let completed = CompletedDiagnostics::admit(sink.into_vec()).expect("empty revision completed");
    let diagnostics = completed.diagnostics();
    assert!(
        !diagnostics.is_empty(),
        "deleting all text must not certify valid CHAT"
    );
    let original = serde_json::to_value(diagnostics).expect("diagnostic JSON");
    let rendered: Vec<_> = enhance_errors_with_index(diagnostics, &SourceIndex::new("")).collect();
    assert_eq!(
        serde_json::to_value(
            rendered
                .iter()
                .map(|diagnostic| diagnostic.original())
                .collect::<Vec<_>>()
        )
        .expect("diagnostic JSON"),
        original,
        "without source bytes, display enrichment must not invent coordinates or context"
    );
    assert!(
        rendered
            .iter()
            .all(|diagnostic| diagnostic.presentation().is_err())
    );
}

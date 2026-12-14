//! Authored header contracts through both public file and fragment parsers.
#![allow(clippy::unwrap_used)]
use talkbank_model::{ChatParser, ErrorCode, ErrorCollector, Span, model::TranscriptName};

/// Guards: Missing UTF8 preserves speech and emits exactly one end-boundary diagnostic.
/// Kind: boundary
/// Not a type: `CompletedDiagnostics` admits backend findings, source-bound spans preserve origins,
///   and rejected headers retain explicit unknown source. Parse recovery and model validity remain
///   distinct phases. E503 absent/present controls at three origins independently fix E503
///   multiplicity and location for both backends.
/// State: [native-parser-embedded-bytes]
/// Concurrency: none
#[test]
fn missing_encoding_keeps_the_document_and_locates_the_single_refusal()
-> Result<(), Box<dyn std::error::Error>> {
    const MISSING: &str = include_str!("../../../spec/rules/E503/no-utf8-header.cha");
    const DECLARED: &str = include_str!("../../../spec/rules/E503/utf8-header-present.cha");
    fn check(parser: &impl ChatParser) -> Result<(), Box<dyn std::error::Error>> {
        for (input, missing) in [(MISSING, true), (DECLARED, false)] {
            for offset in [0, 200, u32::MAX as usize - input.len()] {
                let errors = ErrorCollector::new();
                let mut file = parser
                    .parse_chat_file(input, offset, &errors)
                    .into_option()
                    .unwrap();
                assert_eq!(
                    file.utterances().count(),
                    1,
                    "{} must retain spoken content",
                    parser.parser_name()
                );
                file.report(
                    talkbank_model::validation::ReportCoverage::new(
                        talkbank_model::RuleSelection::new(),
                        talkbank_model::validation::AlignmentValidation::Structure,
                    ),
                    &errors,
                    TranscriptName::Anonymous,
                );
                let errors = errors.into_vec();
                if missing {
                    assert_eq!(errors.len(), 1, "{}: {errors:?}", parser.parser_name());
                    assert_eq!(errors[0].code, ErrorCode::MissingUTF8Header);
                    assert_eq!(
                        errors[0]
                            .location
                            .span()
                            .ok_or("expected a located diagnostic")?,
                        Span::at(offset + input.len()),
                        "{}",
                        parser.parser_name()
                    );
                } else {
                    assert!(errors.is_empty(), "{}: {errors:?}", parser.parser_name());
                }
            }
        }
        Ok(())
    }
    check(&talkbank_parser::TreeSitterParser::new().unwrap())?;
    check(&crate::Re2cParser::new())?;
    Ok(())
}

/// Guards: Missing End is reported without spurious syntax findings.
/// Kind: boundary
/// Not a type: `CompletedDiagnostics` admits backend findings, source-bound spans preserve origins,
///   and rejected headers retain explicit unknown source. Parse recovery and model validity remain
///   distinct phases. The E502 source with and without its last newline must produce only
///   `MissingEndHeader` through both backends.
/// State: [native-parser-embedded-bytes]
/// Concurrency: none
#[test]
fn missing_end_has_no_spurious_syntax_error_with_or_without_final_newline() {
    fn check(parser: &impl ChatParser) {
        let source = include_str!("../../../spec/rules/E502/no-end-header.cha");
        for input in [source, source.trim_end_matches('\n')] {
            let errors = ErrorCollector::new();
            let mut file = parser
                .parse_chat_file(input, 0, &errors)
                .into_option()
                .unwrap();
            file.report(
                talkbank_model::validation::ReportCoverage::new(
                    talkbank_model::RuleSelection::new(),
                    talkbank_model::validation::AlignmentValidation::Structure,
                ),
                &errors,
                TranscriptName::Anonymous,
            );
            let codes: Vec<_> = errors
                .into_vec()
                .into_iter()
                .map(|error| error.code)
                .collect();
            assert_eq!(
                codes,
                [ErrorCode::MissingEndHeader],
                "{}",
                parser.parser_name()
            );
        }
    }
    check(&talkbank_parser::TreeSitterParser::new().unwrap());
    check(&crate::Re2cParser::new());
}

/// Guards: Lowered header extents preserve physical line bytes and caller origin.
/// Kind: contract
/// Not a type: `CompletedDiagnostics` admits backend findings, source-bound spans preserve origins,
///   and rejected headers retain explicit unknown source. Parse recovery and model validity remain
///   distinct phases. The compiled valid header control, LF/CRLF encodings and origin 200
///   independently specify every source-line header span.
/// State: [native-parser-embedded-bytes]
/// Concurrency: none
#[test]
fn header_lexer_extents_survive_file_lowering_and_rebasing() {
    use talkbank_model::model::Line;
    let original = include_str!("../../../spec/rules/E503/utf8-header-present.cha");
    for newline in ["\n", "\r\n"] {
        let input = original.replace('\n', newline);
        let offset = 200;
        let errors = ErrorCollector::new();
        let file = crate::Re2cParser::new()
            .parse_chat_file(&input, offset, &errors)
            .into_option()
            .unwrap();
        let actual: Vec<_> = file
            .lines()
            .iter()
            .filter_map(|line| match line {
                Line::Header(header) => Some(header.location()),
                // Neither is a header; the span comparison names what is missing.
                Line::Utterance(_) | Line::Unreadable(_) | Line::Record(_) => None,
            })
            .collect();
        let expected: Vec<_> = input
            .split_inclusive('\n')
            .scan(offset, |start, text| {
                let span = Span::new(*start, *start + text.len());
                *start += text.len();
                Some((text, span))
            })
            .filter_map(|(text, span)| {
                text.starts_with('@')
                    .then_some(talkbank_model::Location::Located(span))
            })
            .collect();
        assert_eq!(actual, expected);
        assert!(errors.is_empty());
    }
}

/// New authored optional-field controls must mean the same thing through both APIs.
/// Guards: Optional ID field controls retain valid semantics across public backends.
/// Kind: contract
/// Not a type: `CompletedDiagnostics` admits backend findings, source-bound spans preserve origins,
///   and rejected headers retain explicit unknown source. Parse recovery and model validity remain
///   distinct phases. Two E514 examples at origins zero/25 must agree semantically and pass model
///   validation without diagnostics.
/// State: [native-parser-embedded-bytes]
/// Concurrency: none
#[test]
fn structured_id_specs_preserve_legal_semantics_across_backends() {
    use talkbank_model::model::{ChatFile, SemanticEq};
    fn parse_clean(parser: &impl ChatParser, input: &str, origin: usize) -> ChatFile {
        let errors = ErrorCollector::new();
        let file = parser
            .parse_chat_file(input, origin, &errors)
            .into_option()
            .unwrap();
        assert!(
            errors.is_empty(),
            "{}: {:?}",
            parser.parser_name(),
            errors.into_vec()
        );
        file.into_editable().unwrap()
    }
    let tree = talkbank_parser::TreeSitterParser::new().unwrap();
    let re2c = crate::Re2cParser::new();
    for input in [
        include_str!("../../../spec/rules/E514/all-fields-populated.cha"),
        include_str!("../../../spec/rules/E514/unicode-optional-fields.cha"),
    ] {
        for origin in [0, 25] {
            let left = parse_clean(&tree, input, origin);
            let right = parse_clean(&re2c, input, origin);
            assert!(left.semantic_eq(&right), "supported ID semantics agree");
            for file in [left, right] {
                let errors = ErrorCollector::new();
                file.validate_construction(
                    talkbank_model::RuleSelection::new(),
                    &errors,
                    TranscriptName::Anonymous,
                )
                .unwrap();
                assert!(errors.is_empty());
            }
        }
    }
}

/// Detection needs an error, not warning-only output or an internal tool failure.
/// Guards: Invalid structured ID controls retain error-level detection.
/// Kind: boundary
/// Not a type: `CompletedDiagnostics` admits backend findings, source-bound spans preserve origins,
///   and rejected headers retain explicit unknown source. Parse recovery and model validity remain
///   distinct phases. The E511/E515 examples must reject model admission or parsing with an
///   admitted actual error batch in each backend.
/// State: [native-parser-embedded-bytes]
/// Concurrency: none
#[test]
fn structured_id_specs_require_error_level_invalidity_from_each_backend() {
    fn check(parser: &impl ChatParser, input: &str, origin: usize) {
        let errors = ErrorCollector::new();
        if let Some(file) = parser.parse_chat_file(input, origin, &errors).into_option() {
            // A parse that recorded recovery has no editable model, so it
            // cannot reach construction admission at all.
            if let Ok(file) = file.into_editable() {
                assert!(
                    file.validate_construction(
                        talkbank_model::RuleSelection::new(),
                        &errors,
                        TranscriptName::Anonymous
                    )
                    .is_err(),
                    "{}: invalid ID cannot gain validity",
                    parser.parser_name()
                );
            }
        }
        let completed = talkbank_model::CompletedDiagnostics::admit(errors.into_vec()).unwrap();
        assert!(
            completed.diagnostics().iter().any(|error| error.is_error()),
            "{}: warnings or silence do not satisfy detection",
            parser.parser_name()
        );
    }
    let tree = talkbank_parser::TreeSitterParser::new().unwrap();
    let re2c = crate::Re2cParser::new();
    for input in [
        include_str!("../../../spec/rules/E511/empty-speaker-in-full-id.cha"),
        include_str!("../../../spec/rules/E515/empty-role-in-full-id.cha"),
    ] {
        for origin in [0, 25] {
            check(&tree, input, origin);
            check(&re2c, input, origin);
        }
    }
}

/// Guards: Valid metadata headers retain file/fragment semantics and source-relative boundaries.
/// Kind: contract
/// Not a type: `CompletedDiagnostics` admits backend findings, source-bound spans preserve origins,
///   and rejected headers retain explicit unknown source. Parse recovery and model validity remain
///   distinct phases. Two controls, two newline encodings and two origins exercise three original
///   Languages/Types/Situation headers through both APIs/backends.
/// State: [native-parser-embedded-bytes]
/// Concurrency: none
#[test]
fn metadata_headers_legal_specs_agree_through_files_and_fragments()
-> Result<(), Box<dyn std::error::Error>> {
    use talkbank_model::model::{Header, Line, SemanticEq};
    let tree = talkbank_parser::TreeSitterParser::new().unwrap();
    let re2c = crate::Re2cParser::new();
    for source in [
        include_str!(
            "../../../spec/rules/E316/multilingual-metadata-with-unicode-situation-text.cha"
        ),
        include_str!(
            "../../../spec/rules/E316/optional-types-comma-whitespace-preserves-the-same-fields.cha"
        ),
    ] {
        for newline in ["\n", "\r\n"] {
            let source = source.replace('\n', newline);
            for origin in [0, 25] {
                let left_errors = ErrorCollector::new();
                let left = ChatParser::parse_chat_file(&tree, &source, origin, &left_errors)
                    .into_option()
                    .unwrap();
                let right_errors = ErrorCollector::new();
                let right = re2c
                    .parse_chat_file(&source, origin, &right_errors)
                    .into_option()
                    .unwrap();
                assert!(
                    left.semantic_eq(&right),
                    "supported metadata semantics agree ({newline:?}, origin {origin}):\nleft: {:?}\nright: {:?}",
                    left.headers().collect::<Vec<_>>(),
                    right.headers().collect::<Vec<_>>()
                );
                let left = left
                    .into_editable()
                    .unwrap()
                    .validate_construction(
                        talkbank_model::RuleSelection::new(),
                        &left_errors,
                        TranscriptName::Anonymous,
                    )
                    .unwrap();
                right
                    .into_editable()
                    .unwrap()
                    .validate_construction(
                        talkbank_model::RuleSelection::new(),
                        &right_errors,
                        TranscriptName::Anonymous,
                    )
                    .unwrap();
                assert!(left_errors.is_empty(), "{:?}", left_errors.to_vec());
                assert!(right_errors.is_empty(), "{:?}", right_errors.to_vec());
                let mut compared = 0;
                for line in left.document().lines() {
                    let Line::Header(header) = line else {
                        continue;
                    };
                    let span = header.location();
                    if !matches!(
                        header.as_ref(),
                        Header::Languages { .. } | Header::Types(_) | Header::Situation { .. }
                    ) {
                        continue;
                    }
                    let header_span = span.span().ok_or("expected a located header")?;
                    let input = &source[header_span.start() - origin..header_span.end() - origin];
                    let left_errors = ErrorCollector::new();
                    let left_fragment =
                        ChatParser::parse_header(&tree, input, origin, &left_errors)
                            .into_option()
                            .unwrap();
                    let right_errors = ErrorCollector::new();
                    let right_fragment = re2c
                        .parse_header(input, origin, &right_errors)
                        .into_option()
                        .unwrap();
                    assert!(left_fragment.semantic_eq(&right_fragment));
                    assert!(header.as_ref().semantic_eq(&left_fragment));
                    assert!(left_errors.is_empty());
                    assert!(right_errors.is_empty());
                    compared += 1;
                }
                assert_eq!(compared, 3);
            }
        }
    }
    Ok(())
}

/// Guards: Malformed metadata files require an actual error in each backend.
/// Kind: boundary
/// Not a type: `CompletedDiagnostics` admits backend findings, source-bound spans preserve origins,
///   and rejected headers retain explicit unknown source. Parse recovery and model validity remain
///   distinct phases. Eight authored separator/field/emptiness examples at both transports/origins
///   cannot pass by warning or silence.
/// State: [native-parser-embedded-bytes]
/// Concurrency: none
#[test]
fn metadata_headers_invalid_specs_require_error_level_file_detection() {
    fn check(parser: &impl ChatParser, input: &str, origin: usize) {
        let errors = ErrorCollector::new();
        if let Some(mut file) = parser.parse_chat_file(input, origin, &errors).into_option() {
            // Preserve parse diagnostics alongside model validation. A
            // salvaged model does not certify the original source bytes.
            file.report(
                talkbank_model::validation::ReportCoverage::new(
                    talkbank_model::RuleSelection::new(),
                    talkbank_model::validation::AlignmentValidation::Structure,
                ),
                &errors,
                TranscriptName::Anonymous,
            );
        }
        let completed = talkbank_model::CompletedDiagnostics::admit(errors.into_vec()).unwrap();
        assert!(
            completed.diagnostics().iter().any(|error| error.is_error()),
            "{}: warnings or silence cannot satisfy detection",
            parser.parser_name()
        );
    }
    let tree = talkbank_parser::TreeSitterParser::new().unwrap();
    let re2c = crate::Re2cParser::new();
    for input in [
        include_str!(
            "../../../spec/rules/E316/truncating-types-after-design-removes-the-required-activity.cha"
        ),
        include_str!("../../../spec/rules/E316/internal-whitespace-is-not-an-activity-atom.cha"),
        include_str!("../../../spec/rules/E316/punctuation-is-not-part-of-a-types-group-atom.cha"),
        include_str!(
            "../../../spec/rules/E316/unicode-free-text-cannot-extend-a-types-group-atom.cha"
        ),
        include_str!("../../../spec/rules/E316/replace-a-language-list-comma-with-a-semicolon.cha"),
        include_str!("../../../spec/rules/E316/duplicate-a-language-list-comma.cha"),
        include_str!("../../../spec/rules/E507/tab-and-nothing.cha"),
        include_str!("../../../spec/rules/E519/unknown-code-in-languages.cha"),
    ] {
        for newline in ["\n", "\r\n"] {
            let input = input.replace('\n', newline);
            for origin in [0, 25] {
                check(&tree, &input, origin);
                check(&re2c, &input, origin);
            }
        }
    }
}

/// Guards: Typed CST field mutations preserve authored whole bytes and cause fragment errors.
/// Kind: boundary
/// Not a type: `CompletedDiagnostics` admits backend findings, source-bound spans preserve origins,
///   and rejected headers retain explicit unknown source. Parse recovery and model validity remain
///   distinct phases. Four Types field edits use generated source slots, match their authored
///   invalid files and retain located errors in both backends.
/// State: [native-parser-embedded-bytes]
/// Concurrency: none
#[test]
fn metadata_headers_types_mutations_detect_faults_through_isolated_headers()
-> Result<(), Box<dyn std::error::Error>> {
    use talkbank_parser::generated_views::{AsRawNode, SourceMember, TypesHeaderNode};
    fn check(
        parser: &impl ChatParser,
        input: &str,
        origin: usize,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let errors = ErrorCollector::new();
        let _outcome = parser.parse_header(input, origin, &errors);
        let completed = talkbank_model::CompletedDiagnostics::admit(errors.into_vec()).unwrap();
        assert!(completed.diagnostics().iter().any(|error| error.is_error()));
        for error in completed.diagnostics() {
            let span = error
                .location
                .span()
                .ok_or("expected a located diagnostic")?;
            assert!(span.start() >= origin);
            assert!(span.end() <= origin + input.len());
        }
        Ok(())
    }
    let tree = talkbank_parser::TreeSitterParser::new().unwrap();
    let re2c = crate::Re2cParser::new();
    let control = include_str!(
        "../../../spec/rules/E316/multilingual-metadata-with-unicode-situation-text.cha"
    );
    for newline in ["\n", "\r\n"] {
        let source = control.replace('\n', newline);
        let parsed = tree.parse_source(&source).unwrap();
        let mut mutations = 0;
        for node in parsed.root().unwrap().descendants() {
            let node = node.unwrap();
            let Some(types) = node.typed::<TypesHeaderNode>() else {
                continue;
            };
            let mut cursor = types.raw_node().walk();
            let view =
                talkbank_parser::generated_views::types_header::SourceView::of(types, &mut cursor)
                    .map_err(|fault| format!("types placement: {fault:?}"))?;
            let fields = view.body().part2().ok_or("expected control types fields")?;
            let SourceMember::Present(design) = fields.types_design() else {
                return Err("missing control design".into());
            };
            let SourceMember::Present(group) = fields.types_group() else {
                return Err("missing control group".into());
            };
            let SourceMember::Present(activity) = fields.types_activity() else {
                return Err("missing control activity".into());
            };
            let start = types.raw_node().start_byte();
            let end = types.raw_node().end_byte();
            for (range, replacement, authored) in [
                (
                    design.raw_node().end_byte()..group.raw_node().end_byte(),
                    "",
                    include_str!(
                        "../../../spec/rules/E316/truncating-types-after-design-removes-the-required-activity.cha"
                    ),
                ),
                (
                    activity.raw_node().byte_range(),
                    "toy play",
                    include_str!(
                        "../../../spec/rules/E316/internal-whitespace-is-not-an-activity-atom.cha"
                    ),
                ),
                (
                    group.raw_node().byte_range(),
                    "T-D",
                    include_str!(
                        "../../../spec/rules/E316/punctuation-is-not-part-of-a-types-group-atom.cha"
                    ),
                ),
                (
                    group.raw_node().byte_range(),
                    "TDé",
                    include_str!(
                        "../../../spec/rules/E316/unicode-free-text-cannot-extend-a-types-group-atom.cha"
                    ),
                ),
            ] {
                let mut whole = source.clone();
                whole.replace_range(range.clone(), replacement);
                assert_eq!(
                    whole,
                    authored.replace('\n', newline),
                    "only the admitted field range changes"
                );
                let mut fragment = source[start..end].to_owned();
                fragment.replace_range(range.start - start..range.end - start, replacement);
                for origin in [0, 25] {
                    check(&tree, &fragment, origin)?;
                    check(&re2c, &fragment, origin)?;
                }
                mutations += 1;
            }
        }
        assert_eq!(mutations, 4);
    }
    Ok(())
}

/// Guards: Rejected Types/media headers retain their full original line through JSON.
/// Kind: wire
/// Not a type: `CompletedDiagnostics` admits backend findings, source-bound spans preserve origins,
///   and rejected headers retain explicit unknown source. Parse recovery and model validity remain
///   distinct phases. Three authored rejected lines, three transports and two origins must preserve
///   Unknown header text and error-level validation; JSON import refuses the lenient parse as a
///   recovery, since the parse reported an error on the header, and the header fragment alone is
///   refused rather than returned as parsed.
/// State: [native-parser-embedded-bytes]
/// Concurrency: none
#[test]
fn rejected_headers_preserve_original_source_through_model_and_json()
-> Result<(), Box<dyn std::error::Error>> {
    use talkbank_model::model::{Header, Line, WriteChat};
    const TYPES: &str = include_str!(
        "../../../spec/rules/E316/truncating-types-after-design-removes-the-required-activity.cha"
    );
    const PARTIAL_MEDIA: &str = include_str!(
        "../../../spec/rules/E342/deleting-the-media-status-retains-its-introducing-separator.cha"
    );
    const PARTIAL_TYPES: &str = include_str!(
        "../../../spec/rules/E316/unicode-free-text-cannot-extend-a-types-group-atom.cha"
    );
    // A header written with nothing after its separator is empty content
    // (E553), not a rejected header; these are headers with malformed content.
    for (original, prefix) in [
        (TYPES, "@Types:"),
        (PARTIAL_MEDIA, "@Media:"),
        (PARTIAL_TYPES, "@Types:"),
    ] {
        for newline in ["\n", "\r\n", "\r"] {
            let input = original.replace('\n', newline);
            let expected = original
                .lines()
                .find(|line| line.starts_with(prefix))
                .unwrap();
            for offset in [0, 200] {
                // The fragment needed recovery, so it is refused, never
                // returned as a parsed header; its error is reported.
                let fragment_errors = ErrorCollector::new();
                assert!(
                    crate::Re2cParser::new()
                        .parse_header(expected, offset, &fragment_errors)
                        .is_rejected(),
                    "{prefix}: a recovered header fragment is refused"
                );
                assert!(fragment_errors.has_errors(), "{prefix}");
                let errors = ErrorCollector::new();
                let file = crate::Re2cParser::new()
                    .parse_chat_file(&input, offset, &errors)
                    .into_option()
                    .ok_or("expected a retained document")?;
                // Model JSON of the file is refused on import as a recovered
                // parse (the header's reported error is recorded on it), so
                // no decoded model exists; the parsed model keeps the header.
                let json = serde_json::to_string(&file)?;
                let Err(refusal) = talkbank_model::validation::ValidChatFile::from_json(
                    &json,
                    TranscriptName::Anonymous,
                ) else {
                    return Err("expected an unknown header to be refused on import".into());
                };
                let talkbank_model::validation::JsonImportRefusal::Recovered(_) = refusal else {
                    return Err(format!("a reported header error is a recovery: {refusal}").into());
                };
                let model = &file;
                let recovered = model
                    .lines()
                    .iter()
                    .find_map(|line| match line {
                        Line::Header(header)
                            if matches!(header.as_ref(), Header::Unknown { .. }) =>
                        {
                            Some(header)
                        }
                        Line::Header(_)
                        | Line::Utterance(_)
                        | Line::Unreadable(_)
                        | Line::Record(_) => None,
                    })
                    .ok_or("expected an explicit rejected header")?;
                assert_eq!(recovered.header().to_chat_string(), expected, "{prefix}");
                let validation = ErrorCollector::new();
                model.clone().report(
                    talkbank_model::validation::ReportCoverage::new(
                        talkbank_model::RuleSelection::new(),
                        talkbank_model::validation::AlignmentValidation::Structure,
                    ),
                    &validation,
                    TranscriptName::Anonymous,
                );
                assert!(
                    validation
                        .into_vec()
                        .iter()
                        .any(|error| error.code == ErrorCode::UnknownHeader)
                );
            }
        }
    }
    Ok(())
}

/// Unknown names cannot inherit a known header's payload or parser policy.
/// Guards: Header-name extensions remain unknown with unchanged source.
/// Kind: boundary
/// Not a type: `CompletedDiagnostics` admits backend findings, source-bound spans preserve origins,
///   and rejected headers retain explicit unknown source. Parse recovery and model validity remain
///   distinct phases. Commentary/DateExtra/OptionsExtra/BgExtra controls must retain exactly one
///   original unknown line and spoken content in both backends.
/// State: [native-parser-embedded-bytes]
/// Concurrency: none
#[test]
fn header_name_prefixes_preserve_unknown_source_and_refuse_validation()
-> Result<(), Box<dyn std::error::Error>> {
    fn check(
        parser: &impl ChatParser,
        original: &str,
        name: &str,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let expected = original
            .lines()
            .find(|line| line.starts_with(name))
            .ok_or("expected a line with the header name")?;
        for newline in ["\n", "\r\n", "\r"] {
            let input = original.replace('\n', newline);
            for origin in [0, 200] {
                let errors = ErrorCollector::new();
                let mut file = parser
                    .parse_chat_file(&input, origin, &errors)
                    .into_option()
                    .unwrap();

                let unknown: Vec<_> = file
                    .lines()
                    .iter()
                    .filter_map(|line| {
                        if let talkbank_model::model::Line::Header(header) = line
                            && let talkbank_model::Header::Unknown { text, .. } = header.as_ref()
                        {
                            Some(text.as_str().trim_end_matches(['\r', '\n']))
                        } else {
                            None
                        }
                    })
                    .collect();
                assert_eq!(unknown, [expected], "{}: {name}", parser.parser_name());
                assert_eq!(file.utterances().count(), 1);
                file.report(
                    talkbank_model::validation::ReportCoverage::new(
                        talkbank_model::RuleSelection::new(),
                        talkbank_model::validation::AlignmentValidation::Structure,
                    ),
                    &errors,
                    TranscriptName::Anonymous,
                );
                assert!(
                    errors
                        .into_vec()
                        .iter()
                        .any(|error| error.code == ErrorCode::UnknownHeader),
                    "{}: {name} must remain unsupported",
                    parser.parser_name()
                );
            }
        }
        Ok(())
    }
    let tree = talkbank_parser::TreeSitterParser::new().unwrap();
    let native = crate::Re2cParser::new();
    for (source, name) in [
        (
            include_str!("../../../spec/rules/E525/comment-with-extra-letters.cha"),
            "@Commentary:",
        ),
        (
            include_str!("../../../spec/rules/E525/date-with-extra-letters.cha"),
            "@DateExtra:",
        ),
        (
            include_str!("../../../spec/rules/E525/options-with-extra-letters.cha"),
            "@OptionsExtra:",
        ),
        (
            include_str!("../../../spec/rules/E525/bg-with-extra-letters.cha"),
            "@BgExtra:",
        ),
    ] {
        check(&tree, source, name)?;
        check(&native, source, name)?;
    }
    Ok(())
}

/// Guards: An extra Types triple cannot become an admitted structured header.
/// Kind: boundary
/// Not a type: `CompletedDiagnostics` admits backend findings, source-bound spans preserve origins,
///   and rejected headers retain explicit unknown source. Parse recovery and model validity remain
///   distinct phases. The authored doubled-triple example must emit errors through file/fragment
///   APIs, the recovered fragment must be refused, and the file must retain Unknown text over both
///   transports/origins.
/// State: [native-parser-embedded-bytes]
/// Concurrency: none
#[test]
fn types_header_requires_one_complete_triple() -> Result<(), Box<dyn std::error::Error>> {
    fn check(parser: &impl ChatParser, source: &str, fragment: &str, origin: usize) {
        #[derive(Debug, Clone, Copy)]
        enum Input<'a> {
            File(&'a str),
            Fragment(&'a str),
        }
        for input in [Input::File(source), Input::Fragment(fragment)] {
            let errors = ErrorCollector::new();
            match input {
                Input::Fragment(text) => {
                    let _ = parser.parse_header(text, origin, &errors);
                }
                Input::File(text) => {
                    let _ = parser.parse_chat_file(text, origin, &errors);
                }
            }
            let completed = talkbank_model::CompletedDiagnostics::admit(errors.into_vec()).unwrap();
            assert!(
                completed
                    .diagnostics()
                    .iter()
                    .any(|error| { error.is_error() }),
                "extra Types triple must be rejected ({input:?}, origin={origin})"
            );
        }
    }
    let tree = talkbank_parser::TreeSitterParser::new().unwrap();
    let native = crate::Re2cParser::new();
    let authored = include_str!(
        "../../../spec/rules/E316/a-continuation-cannot-add-a-second-types-triple.cha"
    );
    for newline in ["\n", "\r\n"] {
        let source = authored.replace('\n', newline);
        let start = source.find("@Types:").unwrap();
        let end = source.find("@Situation:").unwrap();
        let fragment = &source[start..end];
        for origin in [0, 37] {
            check(&tree, &source, fragment, origin);
            check(&native, &source, fragment, origin);
            // The fragment is refused; the whole-file parse keeps the
            // rejected header, read-only, as Unknown text.
            let errors = ErrorCollector::new();
            assert!(native.parse_header(fragment, origin, &errors).is_rejected());
            let errors = ErrorCollector::new();
            let file = native
                .parse_chat_file(&source, origin, &errors)
                .into_option()
                .ok_or("the document parses leniently")?;
            let text = file
                .lines()
                .iter()
                .find_map(|line| match line {
                    talkbank_model::Line::Header(header) => {
                        if let talkbank_model::Header::Unknown { text, .. } = header.header() {
                            Some(text.as_str())
                        } else {
                            None
                        }
                    }
                    talkbank_model::Line::Utterance(_)
                    | talkbank_model::Line::Unreadable(_)
                    | talkbank_model::Line::Record(_) => None,
                })
                .ok_or("a rejected Types body must not become a valid triple")?;
            assert_eq!(text, fragment.trim_end_matches(['\r', '\n']));
        }
    }
    Ok(())
}

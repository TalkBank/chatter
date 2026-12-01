use super::*;
use crate::backend::LspBackendError;
use tower_lsp::lsp_types::NumberOrString;

/// Guards: The LSP publishes the shared validator E752 timing diagnostic.
/// Kind: wire
/// Not a type: Private shared-state constructors prevent forged rejection records, while the public E752 bytes must still yield their diagnostic and retain the actual computed model across analysis-owner retirement.
/// State: A private parser and backend analysis over a read-only public error reference.
/// Concurrency: No shared files or live editor.
#[test]
fn reports_file_level_timing_rule_from_shared_validator() {
    let source = include_str!("../../../../../spec/rules/E752/bullet-without-media.cha");
    let parser = TreeSitterParser::new().unwrap();
    let uri = Url::parse("file:///timing.cha").unwrap();
    let analysis = DocumentAnalysis::parse(
        &parser,
        &uri,
        crate::backend::utils::SourceCoordinates::new(source.into()),
        None,
    );
    assert!(analysis.diagnostics().iter().any(
        |diagnostic| diagnostic.protocol().code == Some(NumberOrString::String("E752".into()))
    ));
    let AnalysisModel::Parsed(parsed) = &analysis.model else {
        panic!("the E752 model retains its rejection record");
    };
    let rejected = parsed
        .validation_result()
        .expect_err("retained E752 rejection");
    assert!(!rejected.has_internal_failure());
    assert!(!rejected.has_incomplete_parse());
    assert!(
        rejected
            .diagnostics()
            .iter()
            .any(|finding| finding.code.as_str() == "E752")
    );
    let shared = rejected.clone();
    let super::super::SharedDocument::Admitted(file) = analysis.file() else {
        panic!("the E752 model is an admitted parse");
    };
    let writer = analysis
        .writer()
        .expect("E752 input remains syntactically admitted");
    assert!(writer.file().validation_result().is_err());
    assert!(Arc::ptr_eq(file.shared(), &writer.file().shared_document()));
    assert!(Arc::ptr_eq(file.shared(), &shared.shared_document()));
    assert!(
        file.utterances()
            .all(|u| u.parse_health().permits_validation())
    );
    assert!(file.utterances().all(|u| u.alignments().is_some()));
    drop(analysis);
    assert!(Arc::ptr_eq(file.shared(), &shared.shared_document()));
    assert!(!shared.diagnostics().is_empty());
}

const REFERENCE: &str = include_str!("../../../../../corpus/reference/core/basic-conversation.cha");

// Differential contract: edited tree-sitter reuse and fresh parsing must agree
// on the complete model (including spans) and the published diagnostics.
/// Guards: Incremental edits agree with fresh models, diagnostics and dependency graphs while repeat projections share the completed graph outcome.
/// Kind: contract
/// Not a type: The immutable analysis owns sparse once-computed graph outcomes and private parse phases. Tree-sitter edits still require native comparison with a fresh parse, and repeated nested projections must observe the same completed object after the cache-map guard is released.
/// State: A private parser and retained prior analysis, with deterministic edits to a public reference.
/// Concurrency: No sleeps, shared state or filesystem mutation.
#[test]
fn edit_sequence_matches_fresh_analysis() {
    let parser = TreeSitterParser::new().unwrap();
    let uri = Url::parse("file:///basic-conversation.cha").unwrap();
    let mut previous = DocumentAnalysis::parse(
        &parser,
        &uri,
        crate::backend::utils::SourceCoordinates::new(REFERENCE.into()),
        None,
    );
    for (name, source) in [
        ("same shape word", REFERENCE.replace("want", "need")),
        ("Unicode length", REFERENCE.replace("cookies", "café😀")),
        (
            "line insertion",
            REFERENCE.replace("*CHI:\tI", "@Comment:\tnew line\n*CHI:\tI"),
        ),
        ("header deletion", REFERENCE.replacen("@UTF8\n", "", 1)),
        ("recovery suffix", format!("{REFERENCE}oops")),
        ("repair", REFERENCE.to_owned()),
    ] {
        let incremental = DocumentAnalysis::parse(
            &parser,
            &uri,
            crate::backend::utils::SourceCoordinates::new(source.clone().into()),
            Some(Superseded::new(&previous)),
        );
        let fresh = DocumentAnalysis::parse(
            &parser,
            &uri,
            crate::backend::utils::SourceCoordinates::new(source.into()),
            None,
        );
        assert_eq!(incremental.diagnostics(), fresh.diagnostics(), "{name}");
        assert_eq!(incremental.file(), fresh.file(), "{name}: model and spans");
        let line = incremental
            .source()
            .lines()
            .position(|line| line.starts_with('*'))
            .unwrap();
        let position = tower_lsp::lsp_types::Position::new(line as u32, 0);
        let observed = incremental
            .with_dependency_graph(position, |response| response.clone())
            .unwrap();
        let expected = fresh
            .with_dependency_graph(position, |response| response.clone())
            .unwrap();
        assert_eq!(observed, expected, "{name}: graph response");
        assert!(
            incremental
                .with_dependency_graph(position, |first| {
                    incremental
                        .with_dependency_graph(position, |second| std::ptr::eq(first, second))
                        .unwrap()
                })
                .unwrap(),
            "{name}: the same completed graph is retained"
        );
        previous = incremental;
    }
}

// Manual measurement, excluded from CI. Uses the normal analysis path and
// reports computation separately from the editor's fixed debounce delay.
/// Guards: The real analysis path reports latency distributions for admitted workloads.
/// Kind: measurement
/// Not a type: Execution duration depends on the host and input size after source and revision ownership have been established.
/// State: Private parser, timing samples and an optional read-only benchmark source path.
/// Concurrency: Manual ignored probe, no environment writes or concurrent shared parser.
#[test]
#[ignore = "manual analysis latency measurement; no machine-specific CI threshold"]
fn measure_analysis_latency() {
    use std::time::Instant;
    let parser = TreeSitterParser::new().unwrap();
    let uri = Url::parse("file:///basic-conversation.cha").unwrap();
    let (headers, _) = REFERENCE.split_once("*CHI:").unwrap();
    let workloads = match std::env::var("TALKBANK_LSP_BENCH_SOURCE") {
        Ok(path) => vec![std::fs::read_to_string(path).unwrap()],
        Err(std::env::VarError::NotPresent) => [100, 1_000, 5_000]
            .into_iter()
            .map(|utterances| {
                format!(
                    "{headers}{}@End\n",
                    "*CHI:\tI want some cookies .\n".repeat(utterances)
                )
            })
            .collect(),
        Err(error) => panic!("invalid benchmark source path: {error}"),
    };
    for source in workloads {
        let utterances = source.lines().filter(|line| line.starts_with('*')).count();
        let other = source.replacen("@Begin\n", "@Begin\n@Comment:\tlatency probe\n", 1);
        assert_ne!(source, other, "benchmark input needs @Begin");
        let mut previous = DocumentAnalysis::parse(
            &parser,
            &uri,
            crate::backend::utils::SourceCoordinates::new(source.clone().into()),
            None,
        );
        let mut durations = Vec::new();
        for index in 0..21 {
            let text = if index % 2 == 0 { &other } else { &source };
            let start = Instant::now();
            let current = DocumentAnalysis::parse(
                &parser,
                &uri,
                crate::backend::utils::SourceCoordinates::new(text.as_str().into()),
                Some(Superseded::new(&previous)),
            );
            let micros = start.elapsed().as_micros();
            std::hint::black_box(current.diagnostics.len());
            if index != 0 {
                durations.push(micros);
            }
            previous = current;
        }
        durations.sort_unstable();
        eprintln!(
            "analysis_latency utterances={utterances} bytes={} samples={} p50_us={} p95_us={} max_us={}",
            source.len(),
            durations.len(),
            durations[9],
            durations[18],
            durations[19]
        );
    }
}

/// Guards: parser diagnostics retain warning presentation while intrinsic tool faults and parse errors withhold completed-model admission.
/// Kind: boundary
/// Not a type: BuiltSourceParse owns the actual producer's model and findings, and each finding's
///   severity is derived from its code. Protocol severity, presentation order and the refusal
///   exposed to writer callers still depend on the reported evidence. A producer double reports warning, input error or tool failure while reading the
///   same authored conversation.
/// State: Local parser and producer double. The native revision and each emitted finding come
///   from one observation. No editor or filesystem resource.
/// Concurrency: isolated synchronous parser and value-only cases, with no filesystem or editor process.
#[test]
fn parser_findings_admit_before_validation_and_survive_presentation() {
    use talkbank_model::{DiagnosticLocation, ErrorCode, ParseError};
    use tower_lsp::lsp_types::DiagnosticSeverity;

    enum RejectedFinding {
        InternalFailure,
        ParseErrors,
    }
    enum Finding {
        Warning,
        Refused(RejectedFinding),
    }
    let parser = TreeSitterParser::new().unwrap();
    let uri = Url::parse("file:///basic-conversation.cha").unwrap();
    for finding in [
        Finding::Warning,
        Finding::Refused(RejectedFinding::InternalFailure),
        Finding::Refused(RejectedFinding::ParseErrors),
    ] {
        let (code, severity) = match finding {
            Finding::Warning => (
                ErrorCode::UnresolvedOverlapStart,
                DiagnosticSeverity::WARNING,
            ),
            Finding::Refused(RejectedFinding::InternalFailure) => {
                (ErrorCode::InternalError, DiagnosticSeverity::ERROR)
            }
            Finding::Refused(RejectedFinding::ParseErrors) => {
                (ErrorCode::SyntaxError, DiagnosticSeverity::ERROR)
            }
        };
        let coordinates = crate::backend::utils::SourceCoordinates::new(REFERENCE.into());
        let (phase, revision) =
            BuiltSourceParse::observe(coordinates.source_arc(), |source, sink| {
                use talkbank_model::ErrorSink as _;
                let (file, revision) =
                    parser.parse_chat_file_revision(source.as_ref().to_owned(), None, sink);
                let produced = (file, revision.ok().map(Arc::new));
                let has_input_errors =
                    matches!(finding, Finding::Refused(RejectedFinding::ParseErrors));
                if has_input_errors {
                    sink.report(ParseError::at_location(
                        ErrorCode::UnresolvedOverlapStart,
                        DiagnosticLocation::Unlocated,
                        "preceding warning",
                    ));
                }
                sink.report(ParseError::at_location(
                    code,
                    DiagnosticLocation::Unlocated,
                    "recorded producer finding",
                ));
                if has_input_errors {
                    sink.report(ParseError::at_location(
                        ErrorCode::SyntaxError,
                        DiagnosticLocation::Unlocated,
                        "second input error",
                    ));
                }
                produced
            });
        let input = ParsedAnalysis {
            uri: &uri,
            revision,
            coordinates,
            phase,
        };
        let analysis = match input.admit() {
            Ok(completed) => completed.validate(),
            Err(refused) => refused.reject(),
        }
        .into_analysis();
        let (count, primary) = match finding {
            Finding::Refused(RejectedFinding::ParseErrors) => (3, 1),
            Finding::Warning | Finding::Refused(RejectedFinding::InternalFailure) => (1, 0),
        };
        assert_eq!(analysis.diagnostics().len(), count);
        let diagnostic = analysis.diagnostics()[primary].protocol();
        assert_eq!(
            diagnostic.code,
            Some(NumberOrString::String(code.to_string()))
        );
        assert_eq!(diagnostic.message, "recorded producer finding");
        assert_eq!(diagnostic.severity, Some(severity));
        match finding {
            Finding::Warning => {
                assert!(analysis.accepted().is_some());
                assert_eq!(
                    analysis
                        .writer()
                        .expect("retained writer proof")
                        .file()
                        .warnings()
                        .len(),
                    1
                );
                assert!(analysis.is_parsed());
                assert!(
                    analysis
                        .document()
                        .utterances()
                        .all(|utterance| utterance.alignments().is_some())
                );
            }
            Finding::Refused(refusal) => {
                assert!(analysis.accepted().is_none());
                let failure = analysis
                    .writer()
                    .expect_err("refused parser cannot reach a writer");
                match refusal {
                    RejectedFinding::InternalFailure => assert!(matches!(
                        failure,
                        LspBackendError::ParseFailure { count: 1, .. }
                    )),
                    RejectedFinding::ParseErrors => assert!(
                        matches!(failure, LspBackendError::DocumentHasParseErrors { count: 2, first_message: Some(message) } if message == "recorded producer finding")
                    ),
                }
                assert!(!analysis.is_parsed());
                assert!(
                    analysis
                        .document()
                        .utterances()
                        .all(|utterance| utterance.alignments().is_none())
                );
            }
        }
    }
}

/// Guards: Removing the End header reports the original editor EOF.
/// Kind: wire
/// Not a type: The revision and aligned model retain source extent, but the LSP adapter
///   must project that byte into the correct UTF-16 EOF after the actual edit.
/// State: Local native parser, authored conversation and its held prior revision.
/// Concurrency: No filesystem or live editor process.
#[test]
fn deleted_end_header_reports_the_new_source_end() {
    use tower_lsp::lsp_types::{Position, Range};

    let parser = TreeSitterParser::new().expect("grammar");
    let uri = Url::parse("file:///basic-conversation.cha").expect("test URI");
    let initial = DocumentAnalysis::parse(
        &parser,
        &uri,
        crate::backend::utils::SourceCoordinates::new(REFERENCE.into()),
        None,
    );
    let source = REFERENCE.strip_suffix("@End\n").expect("authored End");
    let revised = DocumentAnalysis::parse(
        &parser,
        &uri,
        crate::backend::utils::SourceCoordinates::new(source.into()),
        Some(Superseded::new(&initial)),
    );
    let ending = Position::new(u32::try_from(source.lines().count()).expect("few lines"), 0);
    let diagnostics = revised.diagnostics();
    let [finding] = diagnostics else {
        panic!("one missing End finding: {diagnostics:?}");
    };
    let finding = finding.protocol();
    assert_eq!(finding.code, Some(NumberOrString::String("E502".into())));
    assert_eq!(finding.range, Range::new(ending, ending));
    assert!(revised.writer().is_ok());
}

use super::super::{CompletedSurvey, Failure, run};
use super::*;
use talkbank_model::{ErrorCode, ErrorSink, ParseError, Span};

const REFERENCE: &str = include_str!("../../../../corpus/reference/core/basic-conversation.cha");

/// A single source observation is reused when exercising synthetic diagnostic
/// effects. The double cannot invent either backend's model.
struct ReferenceModels {
    tree_sitter: LenientChatFile,
    re2c: LenientChatFile,
}

impl ReferenceModels {
    fn parse() -> Result<Self, Failure> {
        let pair = CompletedParserPair::parse(
            Path::new("reference.cha"),
            REFERENCE,
            &TreeSitterParser::new()?,
            &Re2cParser::new(),
        )?;
        let ParseOutcome::Parsed(re2c) = pair.re2c else {
            return Err("the canonical fixture did not produce a native model".into());
        };
        Ok(Self {
            tree_sitter: pair.tree_sitter,
            re2c,
        })
    }

    fn admit(
        &self,
        path: &Path,
        primary: ErrorCollector,
        native: ErrorCollector,
    ) -> Result<CompletedParserPair, ParserPairFailure> {
        CompletedParserPair::admit(
            path,
            self.tree_sitter.clone(),
            primary,
            ParseOutcome::Parsed(self.re2c.clone()),
            native,
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FaultSite {
    TreeSitter,
    Re2c,
    Both,
}

impl FaultSite {
    fn findings(self) -> (ErrorCollector, ErrorCollector) {
        fn input_findings() -> ErrorCollector {
            let findings = ErrorCollector::new();
            findings.report(ParseError::at_span(
                ErrorCode::SyntaxError,
                Span::new(0, 1),
                "ordinary input finding",
            ));
            findings
        }

        let primary = input_findings();
        let native = input_findings();
        let fault = ParseError::internal("injected producer fault", Span::new(0, 1));
        match self {
            Self::TreeSitter => primary.report(fault),
            Self::Re2c => native.report(fault),
            Self::Both => {
                primary.report(fault.clone());
                native.report(fault);
            }
        }
        (primary, native)
    }
}

/// Guards: Intrinsic faults preserve the source identity and exact producer batches.
/// Kind: policy
/// Not a type: A completed pair can only be built by admitting both batches.
///   Producer diagnostics are runtime data. Their concrete code must trigger
///   rejection at either source and retain ordinary findings.
/// State: Both in-memory models are parsed once from the canonical fixture.
///   Typed fault inputs exercise the real admission transition without I/O.
/// Concurrency: The models and diagnostic batches belong to this test.
#[test]
fn intrinsic_faults_retain_the_producer_batches() -> Result<(), Failure> {
    let models = ReferenceModels::parse()?;
    let path = Path::new("reference.cha");
    for site in [FaultSite::TreeSitter, FaultSite::Re2c, FaultSite::Both] {
        {
            let (primary, native) = site.findings();
            let Err(error) = models.admit(path, primary, native) else {
                return Err("intrinsic failure admitted a pair".into());
            };
            assert_eq!(error.path, path);

            let check = |failure: &InternalFailure| {
                assert!(
                    failure
                        .diagnostics()
                        .iter()
                        .any(|finding| finding.code == ErrorCode::InternalError)
                );
                assert!(
                    failure
                        .diagnostics()
                        .iter()
                        .any(|finding| finding.code == ErrorCode::SyntaxError)
                );
            };
            let actual_site = match &error.failure {
                FailedParsers::TreeSitter(batch) => {
                    check(batch);
                    FaultSite::TreeSitter
                }
                FailedParsers::Re2c(batch) => {
                    check(batch);
                    FaultSite::Re2c
                }
                FailedParsers::Both { tree_sitter, re2c } => {
                    check(tree_sitter);
                    check(re2c);
                    FaultSite::Both
                }
            };
            assert_eq!(actual_site, site);
        }
    }
    Ok(())
}

/// Guards: A survey only publishes after complete discovery, reads and parser
///   attempts, and a completed native rejection reaches the report wire form.
/// Kind: contract
/// Not a type: The completed-survey capability gates publication. Filesystem
///   discovery, path reads, rename failure and producer faults still arrive at
///   runtime. A source-backed double supplies the late fault and native rejection.
/// State: Canonical CHAT is written to a private temporary tree. Exact existing
///   and newly published bytes exercise the real atomic report adapter. Unix
///   creates a symlink to exercise a source alias of the report path.
/// Concurrency: The source tree, parser instances and destination are test-local.
#[test]
fn survey_publication_requires_every_selected_source() -> Result<(), Failure> {
    let tree = tempfile::tempdir()?;
    let root = tree.path();
    let input = root.join("reference.cha");
    let missing = root.join("missing.cha");
    let output = root.join("report.json");
    std::fs::write(&output, b"previous report")?;
    for source in [root, &missing] {
        assert!(run(source, &output).is_err());
        assert_eq!(std::fs::read(&output)?, b"previous report");
    }

    std::fs::write(&input, REFERENCE)?;
    run(&input, &output)?;
    assert_eq!(std::fs::read(&output)?, b"[]");
    let wrong_kind = root.join("folder.json");
    std::fs::create_dir(&wrong_kind)?;
    assert!(run(&input, &wrong_kind).is_err());
    assert_eq!(std::fs::read(&output)?, b"[]");

    let models = ReferenceModels::parse()?;
    let later = root.join("later.cha");
    std::fs::write(&later, REFERENCE)?;
    const PRIOR_REPORT: &[u8] = b"retained report before fault";
    std::fs::write(&output, PRIOR_REPORT)?;
    let files = [input.clone(), later.clone()].into_iter().map(Ok);
    let failure = CompletedSurvey::observe(root, files, |path, _source| {
        let (primary, native) = if path == later {
            FaultSite::Re2c.findings()
        } else {
            (ErrorCollector::new(), ErrorCollector::new())
        };
        Ok(models.admit(path, primary, native)?)
    })
    .and_then(|complete| complete.write(&output));
    let Err(error) = failure else {
        return Err("late producer fault published a partial report".into());
    };
    assert_eq!(error.downcast::<ParserPairFailure>()?.path, later);
    assert_eq!(std::fs::read(&output)?, PRIOR_REPORT);

    // A real read error is distinct from traversal refusing a missing root.
    let unreadable = CompletedSurvey::observe(root, [Ok(missing)], |path, _source| {
        Ok(models.admit(path, ErrorCollector::new(), ErrorCollector::new())?)
    });
    assert!(unreadable.is_err());
    assert_eq!(std::fs::read(&output)?, PRIOR_REPORT);

    CompletedSurvey::observe(root, [Ok(input)], |path, _source| {
        let findings = ErrorCollector::new();
        findings.report(ParseError::at_span(
            ErrorCode::SyntaxError,
            Span::new(0, 1),
            "ordinary input rejection",
        ));
        Ok(CompletedParserPair::admit(
            path,
            models.tree_sitter.clone(),
            ErrorCollector::new(),
            ParseOutcome::Rejected,
            findings,
        )?)
    })?
    .write(&output)?;
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&std::fs::read(&output)?)?,
        serde_json::json!([{ "file": "reference.cha", "kind": "re2c_rejected" }])
    );

    let entries = std::fs::read_dir(root)?
        .map(|entry| entry.map(|entry| entry.file_name()))
        .collect::<Result<std::collections::BTreeSet<_>, _>>()?;
    assert_eq!(
        entries,
        ["folder.json", "later.cha", "reference.cha", "report.json"]
            .into_iter()
            .map(std::ffi::OsString::from)
            .collect(),
        "failed publication removes its stage"
    );

    #[cfg(unix)]
    {
        let target = root.join("transcript.json");
        std::fs::write(&target, REFERENCE)?;
        let alias = root.join("alias.cha");
        std::os::unix::fs::symlink(&target, &alias)?;
        assert!(run(&alias, &target).is_err());
        assert_eq!(std::fs::read_to_string(target)?, REFERENCE);
    }
    Ok(())
}

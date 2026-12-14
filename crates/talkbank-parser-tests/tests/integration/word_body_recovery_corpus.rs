//! Prefixes and suffixes cannot substitute for a missing word body.

use talkbank_model::ReadChatFile as _;
use talkbank_model::model::{
    ParseHealthTier, SemanticEq, TranscriptName, UtteranceContent, Word, WordContent,
};
use talkbank_model::{
    ChatParser, DiagnosticLocation, ErrorCode, ErrorCollector, Location, ParseOutcome, Span,
};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_re2c::Re2cParser;

#[derive(Clone, Copy)]
enum Case {
    MissingReplacementBody,
    MissingSuffixBody,
    Replacement(Replacement),
    CompleteSuffix,
}

#[derive(Clone, Copy)]
enum Replacement {
    Omitted,
    Spoken,
}

impl Replacement {
    fn spelling(self) -> &'static str {
        match self {
            Self::Omitted => "0go",
            Self::Spoken => "go",
        }
    }
}

impl Case {
    /// The specimen, relative to the workspace root.
    fn fixture(self) -> &'static str {
        match self {
            Self::MissingReplacementBody => {
                "spec/rules/E342/a-replacement-of-a-bare-omission-marker.cha"
            }
            Self::MissingSuffixBody => "spec/rules/E316/a-language-suffix-with-no-word.cha",
            Self::Replacement(Replacement::Omitted) => {
                "spec/rules/E390/a-replacement-holding-an-omitted-word.cha"
            }
            Self::Replacement(Replacement::Spoken) => {
                "spec/rules/E390/a-replacement-supplies-a-complete-non-omitted-word.cha"
            }
            Self::CompleteSuffix => "spec/rules/E342/a-language-suffix-has-an-actual-base-word.cha",
        }
    }
}

struct Observation<'source> {
    source: &'source str,
    file: talkbank_model::LenientChatFile,
    parsed: talkbank_model::CompletedDiagnostics,
}

impl<'source> Observation<'source> {
    fn parse(parser: &impl ChatParser, source: &'source str) -> Self {
        let sink = ErrorCollector::new();
        let ParseOutcome::Parsed(file) = parser.parse_chat_file(source, 0, &sink) else {
            panic!("spec file must retain a model: {:?}", sink.to_vec());
        };
        Self {
            source,
            file,
            parsed: talkbank_model::CompletedDiagnostics::admit(sink.into_vec())
                .expect("word body producer completed"),
        }
    }

    fn span(&self, spelling: &str) -> Span {
        let start = self.source.find(spelling).expect("authored spelling");
        Span::new(start, start + spelling.len())
    }

    fn content(&self) -> &[UtteranceContent] {
        self.file
            .utterances()
            .next()
            .expect("one utterance")
            .main
            .content
            .content
            .as_slice()
    }

    fn check_word(&self, word: &Word, spelling: &str, body: &str) {
        assert_eq!(word.location, Location::Located(self.span(spelling)));
        assert_eq!(word.raw_text(), spelling);
        assert_eq!(word.cleaned_text(), body);
        let [WordContent::Text(text)] = word.content() else {
            panic!(
                "expected only the actual word body, got {:?}",
                word.content()
            );
        };
        assert_eq!(text.as_ref(), body);
    }
}

/// Guards: Recovered affixes retain real spoken bodies and source locations
/// Kind: contract
/// Not a type: The source-owning observation retains native model and completed findings. Closed
///   case roles select actual spec files; missing spoken content cannot be supplied by suffix or
///   replacement metadata. E342 and E390 bytes must retain their authored replacement, omission,
///   suffix, taint and validation outcomes through both producers.
/// State: Read-only generated spec fixture files and independently owned in-process native parsers.
/// Concurrency: Each case owns its model and findings; reference reads are immutable.
#[test]
fn recovered_affixes_never_become_spoken_word_bodies() {
    let parser = TreeSitterParser::new().expect("grammar");
    let native = Re2cParser::new();
    for case in [
        Case::MissingReplacementBody,
        Case::MissingSuffixBody,
        Case::Replacement(Replacement::Omitted),
        Case::Replacement(Replacement::Spoken),
        Case::CompleteSuffix,
    ] {
        let source = std::fs::read_to_string(
            talkbank_parser_tests::repo_paths::workspace_root().join(case.fixture()),
        )
        .expect("generated spec fixture");
        let mut observed = Observation::parse(&parser, &source);
        let health = observed
            .file
            .utterances()
            .next()
            .expect("one utterance")
            .parse_health();
        match case {
            Case::MissingReplacementBody | Case::MissingSuffixBody => {
                assert!(health.is_tier_tainted(ParseHealthTier::Main));
            }
            Case::Replacement(Replacement::Omitted)
            | Case::Replacement(Replacement::Spoken)
            | Case::CompleteSuffix => {
                assert!(health.is_tier_clean(ParseHealthTier::Main));
            }
        }
        match case {
            Case::MissingReplacementBody => {
                let mut codes: Vec<_> = observed
                    .parsed
                    .diagnostics()
                    .iter()
                    .map(|e| e.code)
                    .collect();
                codes.sort_by_key(|code| code.as_str());
                assert_eq!(
                    codes,
                    [
                        ErrorCode::MissingRequiredElement,
                        ErrorCode::ReplacementContainsOmission
                    ]
                );
                let omission = observed
                    .parsed
                    .diagnostics()
                    .iter()
                    .find(|e| e.code == ErrorCode::ReplacementContainsOmission)
                    .unwrap();
                assert_eq!(
                    omission.location,
                    DiagnosticLocation::new(observed.span("0"))
                );
                // The refused replacement keeps its own bytes as one
                // unreadable stretch; it must never become a word.
                let [
                    UtteranceContent::Word(base),
                    UtteranceContent::Unreadable(_),
                    UtteranceContent::Word(following),
                ] = observed.content()
                else {
                    panic!(
                        "no replacement Word may be invented: {:?}",
                        observed.content()
                    );
                };
                observed.check_word(base, "helo", "helo");
                observed.check_word(following, "world", "world");
            }
            Case::MissingSuffixBody => {
                let [error] = observed.parsed.diagnostics() else {
                    panic!(
                        "expected missing-body recovery: {:?}",
                        observed.parsed.diagnostics()
                    );
                };
                // The suffix with no word is kept as the unreadable stretch it
                // is, so the parse-stage finding is that stretch's E316; the
                // model's missing-element rule still rejects the file.
                assert_eq!(error.code, ErrorCode::UnparsableContent);
                // A suffix is not a spoken word: the refused item is kept as
                // the unreadable bytes it is, never as a Word.
                let [UtteranceContent::Unreadable(kept)] = observed.content() else {
                    panic!("a suffix is not a spoken word: {:?}", observed.content());
                };
                assert_eq!(kept.text(), "@s:eng");
            }
            Case::Replacement(replacement) => {
                assert!(
                    observed.parsed.diagnostics().is_empty(),
                    "{:?}",
                    observed.parsed.diagnostics()
                );
                let [UtteranceContent::ReplacedWord(replaced)] = observed.content() else {
                    panic!("expected complete replacement");
                };
                observed.check_word(&replaced.word, "went", "went");
                let [word] = replaced.replacement.words.as_slice() else {
                    panic!("expected one replacement word");
                };
                observed.check_word(word, replacement.spelling(), "go");
            }
            Case::CompleteSuffix => {
                assert!(
                    observed.parsed.diagnostics().is_empty(),
                    "{:?}",
                    observed.parsed.diagnostics()
                );
                let [
                    UtteranceContent::Word(word),
                    UtteranceContent::Word(following),
                ] = observed.content()
                else {
                    panic!("expected complete suffixed word");
                };
                observed.check_word(word, "hello@s:eng", "hello");
                observed.check_word(following, "world", "world");
                let sink = ErrorCollector::new();
                let ParseOutcome::Parsed(fragment) = ChatParser::parse_word(
                    &parser,
                    "hello@s:eng",
                    observed.span("hello@s:eng").start(),
                    &sink,
                ) else {
                    panic!("complete word fragment: {:?}", sink.to_vec());
                };
                assert!(sink.is_empty());
                observed.check_word(&fragment, "hello@s:eng", "hello");
            }
        }
        let validation = ErrorCollector::new();
        observed.file.report(
            talkbank_model::validation::ReportCoverage::complete(),
            &validation,
            TranscriptName::Anonymous,
        );
        let completed = talkbank_model::CompletedDiagnostics::admit(validation.into_vec())
            .expect("word body validation completed");
        let errors = completed.diagnostics();
        match case {
            Case::Replacement(Replacement::Omitted) => {
                let [error] = errors else {
                    panic!("{:?}", errors);
                };
                assert_eq!(error.code, ErrorCode::ReplacementContainsOmission);
                assert_eq!(
                    error.location,
                    DiagnosticLocation::new(observed.span("0go"))
                );
            }
            Case::MissingReplacementBody
            | Case::MissingSuffixBody
            | Case::Replacement(Replacement::Spoken)
            | Case::CompleteSuffix => assert!(errors.is_empty(), "{errors:?}"),
        }
        match case {
            Case::Replacement(Replacement::Omitted)
            | Case::Replacement(Replacement::Spoken)
            | Case::CompleteSuffix => {
                assert_eq!(
                    observed.file.unvalidated_text().into_unvalidated_string(),
                    source
                );
                let native = Observation::parse(&native, &source);
                assert!(
                    native.parsed.diagnostics().is_empty(),
                    "{:?}",
                    native.parsed.diagnostics()
                );
                assert!(observed.file.semantic_eq(&native.file));
            }
            // Recovery models need not match backends or reproduce rejected syntax.
            Case::MissingReplacementBody | Case::MissingSuffixBody => {}
        }
    }
}

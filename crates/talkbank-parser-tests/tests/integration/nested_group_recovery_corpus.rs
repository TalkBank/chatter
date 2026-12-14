//! Missing inner annotations retain typed groups inside enclosing constructs.

use talkbank_model::model::{
    BracketedContent, BracketedItem, ContentAnnotation, Group, SemanticEq, TranscriptName,
    UtteranceContent, WriteChat,
};
use talkbank_model::{
    ChatParser, DiagnosticLocation, ErrorCode, ErrorCollector, Location, ParseOutcome, Span,
};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_re2c::Re2cParser;

#[derive(Clone, Copy, Debug)]
enum Enclosure {
    Quotation,
    Phonological,
    Sign,
}

#[derive(Clone, Copy)]
enum Example {
    Control,
    MissingAnnotation,
}

impl Enclosure {
    /// The example's source. The quotation control is held out of the
    /// specification until its CHECK disagreement is ruled on; it is its
    /// mutant with the inner `[?]` restored, so it is rebuilt from that.
    fn source(self, example: Example) -> String {
        let read = talkbank_parser_tests::repo_paths::spec_example;
        match (self, example) {
            (Self::Quotation, Example::Control) => {
                read("rules/E342/delete-only-the-inner-annotation-inside-a-quotation.cha")
                    .replace("“<hello> ” .", "“<hello> [?]” .")
            }
            (Self::Quotation, Example::MissingAnnotation) => {
                read("rules/E342/delete-only-the-inner-annotation-inside-a-quotation.cha")
            }
            (Self::Phonological, Example::Control) => {
                read("rules/E342/an-annotated-inner-scope-inside-a-phonological-group.cha")
            }
            (Self::Phonological, Example::MissingAnnotation) => {
                read("rules/E342/delete-only-the-inner-annotation-inside-a-phonological-group.cha")
            }
            (Self::Sign, Example::Control) => {
                read("rules/E342/an-annotated-inner-scope-inside-a-sign-group.cha")
            }
            (Self::Sign, Example::MissingAnnotation) => {
                read("rules/E342/delete-only-the-inner-annotation-inside-a-sign-group.cha")
            }
        }
    }

    fn contents(self, item: &UtteranceContent) -> &BracketedContent {
        match self {
            Self::Quotation => {
                let UtteranceContent::Quotation(value) = item else {
                    panic!("expected quotation, got {item:?}");
                };
                &value.content
            }
            Self::Phonological => {
                let UtteranceContent::PhoGroup(value) = item else {
                    panic!("expected phonological group, got {item:?}");
                };
                &value.content
            }
            Self::Sign => {
                let UtteranceContent::SinGroup(value) = item else {
                    panic!("expected sign group, got {item:?}");
                };
                &value.content
            }
        }
    }

    fn delimiters(self) -> (&'static str, &'static str) {
        match self {
            Self::Quotation => ("“", "”"),
            Self::Phonological => ("‹", "›"),
            Self::Sign => ("〔", "〕"),
        }
    }
}

/// Retain the parser-produced model beside its exact source and diagnostics.
struct Observation<'source> {
    source: &'source str,
    review: talkbank_model::validation::ModelReview<talkbank_model::LenientChatFile>,
    diagnostics: talkbank_model::CompletedDiagnostics,
}

impl<'source> Observation<'source> {
    fn parse(parser: &impl ChatParser, source: &'source str) -> Self {
        let errors = ErrorCollector::new();
        let ParseOutcome::Parsed(file) = parser.parse_chat_file(source, 0, &errors) else {
            panic!(
                "the authored file must retain a model: {:?}",
                errors.to_vec()
            );
        };
        let diagnostics = talkbank_model::CompletedDiagnostics::admit(errors.into_vec())
            .expect("native parse completes");
        let review = file
            .review_with_policy(
                talkbank_model::RuleSelection::new(),
                TranscriptName::Anonymous,
            )
            .expect("authored model review completes");
        Self {
            source,
            review,
            diagnostics,
        }
    }

    fn span(&self, spelling: &str) -> Span {
        let start = self
            .source
            .find(spelling)
            .expect("unique authored spelling");
        Span::new(start, start + spelling.len())
    }

    fn check_group(&self, group: &Group) {
        assert_eq!(group.location, Location::Located(self.span("<hello>")));
        let [BracketedItem::Word(word)] = group.content.content.as_slice() else {
            panic!("the inner group must retain exactly its spoken word");
        };
        assert_eq!(word.cleaned_text(), "hello");
        assert_eq!(word.location, Location::Located(self.span("hello")));
        assert_eq!(group.to_chat_string(), "<hello>");
    }

    fn outer(&self) -> &UtteranceContent {
        let utterance = self
            .review
            .document()
            .utterances()
            .next()
            .expect("one utterance");
        let [outer] = utterance.main.content.content.as_slice() else {
            panic!("the enclosing construct must survive whole");
        };
        outer
    }

    fn check_control(&self, enclosure: Enclosure) {
        let inner = enclosure.contents(self.outer()).content.as_slice();
        let [BracketedItem::AnnotatedGroup(wrapper)] = inner else {
            panic!("expected annotated inner group, got {inner:?}");
        };
        self.check_group(&wrapper.inner);
        assert_eq!(
            wrapper.scoped_annotations.iter().collect::<Vec<_>>(),
            [&ContentAnnotation::Uncertain]
        );
        assert_eq!(
            wrapper.location,
            Location::Located(self.span("<hello> [?]"))
        );
        assert_eq!(
            self.review
                .document()
                .unvalidated_text()
                .into_unvalidated_string(),
            self.source
        );
    }
}

/// Guards: A missing nested marker retains the bare inner group and both exact parse/validation
///   positions
/// Kind: boundary
/// Not a type: The private Observation constructor admits intrinsic parser completion before
///   consuming its actual model into ModelReview. Completed native and validation findings remain
///   with the same source and immutable reviewed model. Later observation methods cannot mutate the
///   associated source or lose completed computations.  Three authored enclosure families must
///   preserve exact bracket and word spans missing-marker point and native control equality. The
///   primary parser missing-token recovery path retains its independent expected shape. Actual
///   grammar recovery and renderer output remain beyond model review construction.
/// State: [spec-registry-inputs]
/// Concurrency: [spec-registry-inputs-isolation]
#[test]
fn missing_inner_annotation_retains_bare_group_and_exact_recovery_position() {
    let parser = TreeSitterParser::new().expect("grammar");
    let native_parser = Re2cParser::new();
    for enclosure in [
        Enclosure::Quotation,
        Enclosure::Phonological,
        Enclosure::Sign,
    ] {
        for example in [Example::Control, Example::MissingAnnotation] {
            let source = enclosure.source(example);
            let observed = Observation::parse(&parser, &source);
            match example {
                Example::Control => assert!(observed.diagnostics.diagnostics().is_empty()),
                Example::MissingAnnotation => {
                    let [diagnostic] = observed.diagnostics.diagnostics() else {
                        panic!(
                            "expected only missing-annotation recovery: {:?}",
                            observed.diagnostics
                        );
                    };
                    assert_eq!(diagnostic.code, ErrorCode::MissingRequiredElement);
                    // No MISSING marker node exists now: the bare group is
                    // refused at the group itself, before the outer close.
                    let point = observed.span("<hello>").end();
                    assert_eq!(
                        diagnostic.location,
                        DiagnosticLocation::new(Span::new(point, point)),
                        "the missing marker is before the outer closing delimiter"
                    );
                }
            }
            let validation = observed.review.diagnostics();
            match example {
                Example::Control => assert!(validation.is_empty(), "{:?}", validation.to_vec()),
                Example::MissingAnnotation => {
                    let diagnostics = validation;
                    let [diagnostic] = diagnostics else {
                        panic!("expected retained missing-annotation invalidity: {diagnostics:?}");
                    };
                    assert_eq!(diagnostic.code, ErrorCode::MissingRequiredElement);
                    assert_eq!(
                        diagnostic.location,
                        DiagnosticLocation::new(observed.span("<hello>"))
                    );
                }
            }
            let outer = observed.outer();
            let inner = enclosure.contents(outer).content.as_slice();
            match example {
                Example::Control => {
                    observed.check_control(enclosure);
                    let native = Observation::parse(&native_parser, &source);
                    assert!(
                        native.diagnostics.diagnostics().is_empty(),
                        "{:?}",
                        native.diagnostics
                    );
                    let native_validation = native.review.diagnostics();
                    assert!(
                        native_validation.is_empty(),
                        "{:?}",
                        native_validation.to_vec()
                    );
                    native.check_control(enclosure);
                    assert!(
                        observed
                            .review
                            .document()
                            .semantic_eq(native.review.document())
                    );
                }
                Example::MissingAnnotation => {
                    let [BracketedItem::Group(group)] = inner else {
                        panic!(
                            "expected bare group, without invented marker or retrace: {inner:?}"
                        );
                    };
                    observed.check_group(group);
                    let (open, close) = enclosure.delimiters();
                    let mut rendered = String::new();
                    outer.write_chat(&mut rendered).expect("CHAT rendering");
                    assert_eq!(rendered, format!("{open}<hello>{close}"));
                }
            }
        }
    }
}

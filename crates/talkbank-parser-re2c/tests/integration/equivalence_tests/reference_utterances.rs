//! Original whole-utterance slices retain the meaning of their reference document.

use super::comparison::{compare_main, compare_utterance};
use super::{ComparisonBatch, LineEnding, both_parsers};
use talkbank_model::{
    ChatParser, CompletedDiagnostics, DiagnosticKind, ErrorCollector, ErrorFreeChatFile,
    ErrorFreeUtterance, FragmentSemanticContext, kind_of,
};
use talkbank_parser_tests::chat_corpus::ChatCorpus;
use talkbank_parser_tests::test_error::strict_parse;

mod original_source {
    use super::*;
    /// The reference source and the model parsed from those exact bytes stay paired.
    pub(super) struct ReferenceDocument<'a> {
        source: &'a str,
        file: ErrorFreeChatFile,
        context: FragmentSemanticContext,
    }

    impl<'a> ReferenceDocument<'a> {
        pub(super) fn parse(
            source: &'a str,
            parser: &talkbank_parser::TreeSitterParser,
        ) -> Result<Self, String> {
            let file =
                strict_parse(parser.parse_chat_file(source)).map_err(|error| error.to_string())?;
            let context = FragmentSemanticContext::from_flags(file.option_flags());
            Ok(Self {
                source,
                file,
                context,
            })
        }

        pub(super) fn utterances(
            &self,
        ) -> impl Iterator<Item = Result<OriginalUtterance<'_>, String>> {
            self.file.error_free_utterances().map(|expected| {
                if !expected.preceding_headers.is_empty() {
                    return Err("preceding headers require an original source extent".to_owned());
                }
                let main = expected.main.location.span().ok_or("unlocated main tier")?;
                let mut end = main.end();
                for entry in &expected.dependent_tiers {
                    let span = entry
                        .tier
                        .location()
                        .span()
                        .ok_or("unlocated dependent tier")?;
                    if span.start() < main.start() {
                        return Err("dependent tier precedes its main tier".to_owned());
                    }
                    end = end.max(span.end());
                }
                let input = self
                    .source
                    .get(main.start()..end)
                    .ok_or("utterance outside source")?;
                Ok(OriginalUtterance {
                    input,
                    origin: main.start(),
                    expected,
                    context: &self.context,
                    main_expectation: match expected.dependent_tiers.split_first() {
                        None => MainTierExpectation::Accepted(expected),
                        Some(_) => MainTierExpectation::RefusedAttachedTiers,
                    },
                })
            })
        }
    }

    /// A complete source slice with its document meaning and interpretation options.
    pub(super) struct OriginalUtterance<'a> {
        input: &'a str,
        origin: usize,
        expected: ErrorFreeUtterance<'a>,
        context: &'a FragmentSemanticContext,
        main_expectation: MainTierExpectation<'a>,
    }

    /// The admitted document determines shape before either fragment API runs.
    enum MainTierExpectation<'a> {
        Accepted(ErrorFreeUtterance<'a>),
        RefusedAttachedTiers,
    }

    impl OriginalUtterance<'_> {
        const fn offset(&self, origin: Origin) -> usize {
            match origin {
                Origin::Local => 0,
                Origin::Document => self.origin,
            }
        }
        pub(super) const fn origin(&self) -> usize {
            self.origin
        }
        pub(super) fn attached_tiers(&self) -> usize {
            self.expected.dependent_tiers.len()
        }
        pub(super) fn has_continuation(&self) -> bool {
            self.input.contains("\n\t") || self.input.contains("\r\t")
        }
        pub(super) const fn contextual(&self) -> bool {
            matches!(
                self.context.conversation_mode(),
                talkbank_model::validation::ConversationMode::Ca
            )
        }
        pub(super) const fn main_only(&self) -> bool {
            matches!(self.main_expectation, MainTierExpectation::Accepted(_))
        }
        pub(super) fn check_utterance(
            &self,
            parser: &impl ChatParser,
            origin: Origin,
        ) -> Result<(), String> {
            compare_utterance(self.expected, |errors| {
                parser.parse_utterance_with_context(
                    self.input,
                    self.offset(origin),
                    self.context,
                    errors,
                )
            })
        }

        pub(super) fn check_main_boundary(
            &self,
            parser: &impl ChatParser,
            origin: Origin,
        ) -> Result<(), String> {
            let offset = self.offset(origin);
            match self.main_expectation {
                MainTierExpectation::Accepted(expected) => compare_main(expected, |errors| {
                    parser.parse_main_tier_with_context(self.input, offset, self.context, errors)
                }),
                MainTierExpectation::RefusedAttachedTiers => {
                    let errors = ErrorCollector::new();
                    let outcome = parser.parse_main_tier_with_context(
                        self.input,
                        offset,
                        self.context,
                        &errors,
                    );
                    let completed = CompletedDiagnostics::admit(errors.into_vec())
                        .map_err(|failure| format!("internal fragment failure: {failure:?}"))?;
                    let diagnostics = completed.diagnostics();
                    if outcome.is_parsed() {
                        return Err(
                            "main-tier API returned a model for an utterance with attached tiers"
                                .to_owned(),
                        );
                    }
                    if !diagnostics
                        .iter()
                        .any(|error| kind_of(error.code) == DiagnosticKind::Invalidity)
                    {
                        return Err(format!(
                            "shape refusal has no invalidity error: {diagnostics:?}"
                        ));
                    }
                    for error in diagnostics {
                        let span = error
                            .location
                            .span()
                            .ok_or("shape diagnostic is unlocated")?;
                        let start = span
                            .start()
                            .checked_sub(offset)
                            .ok_or("diagnostic precedes input")?;
                        let end = span
                            .end()
                            .checked_sub(offset)
                            .ok_or("diagnostic precedes input")?;
                        self.input
                            .get(start..end)
                            .ok_or("diagnostic extends beyond caller bytes")?;
                    }
                    Ok(())
                }
            }
        }
    }
}

use original_source::ReferenceDocument;

#[derive(Clone, Copy, Debug)]
enum Origin {
    Local,
    Document,
}

#[derive(Clone, Copy, Debug)]
enum Backend {
    Primary,
    Native,
}

/// Guards: Original utterance extents preserve document meaning and main-tier boundaries
/// Kind: contract
/// Not a type: `ReferenceDocument` retains `ErrorFreeChatFile` with its exact source and typed context.
///   `OriginalUtterance` carries `ErrorFreeUtterance` directly; borrowed comparisons consume that
///   capability without recreating a clean parse or cloning its model. Complete diagnostics precede
///   shape and range judgments. The actual 2,556 transported source utterances must preserve
///   meaning in both backends at both offsets, while 945 attached-tier shapes refuse the main-only
///   API with ordinary located findings.
/// State: Immutable reference inputs and real native fragment parsers. Actual source extents,
///   attached tiers, continuations and contextual interpretation are the contract.
/// Concurrency: Each document owner retains its source and admitted model through all borrowed
///   comparisons; native calls use separate local diagnostic collectors.
#[test]
fn reference_original_utterance_fragments_preserve_document_meaning() -> Result<(), String> {
    let (primary, native) = both_parsers();
    let corpus = ChatCorpus::reference().map_err(|error| error.to_string())?;
    let mut batch = ComparisonBatch::default();
    let mut utterances = 0;
    let mut attached_tiers = 0;
    let mut continuations = 0;
    let mut contextual = 0;
    let mut main_controls = 0;
    let mut main_refusals = 0;
    for fixture in corpus.fixtures() {
        for ending in LineEnding::ALL {
            let source = ending.apply(fixture.source());
            let document = ReferenceDocument::parse(&source, &primary)
                .map_err(|error| format!("{} {ending:?}: {error}", fixture.path().display()))?;
            for original in document.utterances() {
                let original = original
                    .map_err(|error| format!("{} {ending:?}: {error}", fixture.path().display()))?;
                for origin in [Origin::Local, Origin::Document] {
                    for backend in [Backend::Primary, Backend::Native] {
                        batch.record(
                            format!(
                                "{} {ending:?} main boundary {} {origin:?} {backend:?}",
                                fixture.path().display(),
                                original.origin()
                            ),
                            match backend {
                                Backend::Primary => original.check_main_boundary(&primary, origin),
                                Backend::Native => original.check_main_boundary(&native, origin),
                            },
                        );
                        batch.record(
                            format!(
                                "{} {ending:?} utterance {} {origin:?} {backend:?}",
                                fixture.path().display(),
                                original.origin()
                            ),
                            match backend {
                                Backend::Primary => original.check_utterance(&primary, origin),
                                Backend::Native => original.check_utterance(&native, origin),
                            },
                        );
                    }
                }
                if original.main_only() {
                    main_controls += 1;
                } else {
                    main_refusals += 1;
                }
                utterances += 1;
                attached_tiers += original.attached_tiers();
                continuations += usize::from(original.has_continuation());
                contextual += usize::from(original.contextual());
            }
        }
    }
    eprintln!(
        "original utterances: {utterances}; attached tiers: {attached_tiers}; continuations: {continuations}; contextual: {contextual}"
    );
    assert!(
        attached_tiers > 0 && continuations > 0 && contextual > 0,
        "reference utterance boundary witnesses remain present"
    );
    eprintln!(
        "main-tier shape controls: {main_controls}; refused attached-tier inputs: {main_refusals}"
    );
    assert!(
        main_controls > 0 && main_refusals > 0,
        "both admitted source shapes are witnessed"
    );
    batch.finish()
}

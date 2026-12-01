//! Shared helpers for `talkbank-parser` integration tests.
//!
//! Cargo treats `tests/common/mod.rs` as a regular module (not its own
//! test binary), so each test file in `tests/` can `mod common;` and
//! pull these in without paying the per-binary parse cost.
//!
//! Each integration-test binary compiles this module INDEPENDENTLY, so a
//! helper used by one binary registers as dead code in every binary that
//! does not call it; the allow below silences that structural false
//! positive (it is not a license to keep genuinely unused helpers: a
//! helper no test file references at all should be deleted).
#![allow(dead_code)]

use talkbank_model::model::TranscriptName;
use talkbank_model::model::Utterance;
use talkbank_model::{CompletedDiagnostics, ErrorCollector, ParseError};
use talkbank_parser::TreeSitterParser;

/// One diagnostic as surfaced at the streaming boundary:
/// `(code, span start, span end, message)`.
pub type DiagRecord = (String, usize, usize, String);

/// Parse `input` through `TreeSitterParser::parse_chat_file_streaming`
/// and return every collected diagnostic.
pub fn parse_and_collect_errors(input: &str) -> Vec<ParseError> {
    let parser = TreeSitterParser::new().expect("grammar loads");
    let errors = ErrorCollector::new();
    let _ = parser.parse_chat_file_streaming(input, &errors);
    errors.into_vec()
}

/// Parse `input` as a CHAT file fragment and then run typed-model validation,
/// returning every (error code, message) pair from both phases.
///
/// Native streaming production and model review retain one source-associated
/// observation. Intrinsic parser or validation failure refuses this instrument
/// before findings can be mistaken for ordinary CHAT rejection.
///
/// The `name` decides whether rules about the transcript's own file name
/// (E531) run; most fixtures are strings with no name and pass
/// `TranscriptName::Anonymous`. The parameter used to be called `corpus_tag`
/// and typed `Option<&str>`, which described it as a label rather than as the
/// transcript's name, so nothing suggested it switched a rule on or off.
///
/// The old doc said the tag does not
/// affect which errors are emitted.
pub fn parse_validate_and_collect_diagnostics(
    input: &str,
    name: TranscriptName<'_>,
) -> Vec<(String, String)> {
    let parser = TreeSitterParser::new().expect("grammar loads");
    SourceObservation::observe(&parser, input)
        .review(name)
        .diagnostics()
        .map(|error| (error.code.as_str().to_owned(), error.message.clone()))
        .collect()
}

/// A source-associated observation whose payload carries its completed phase.
/// Fields are private, so raw model construction cannot forge source provenance.
pub struct SourceObservation<'source, Model> {
    source: &'source str,
    parsed: CompletedDiagnostics,
    model: Model,
}

impl<'source, Model> SourceObservation<'source, Model> {
    pub fn source(&self) -> &'source str {
        self.source
    }
    pub fn model(&self) -> &Model {
        &self.model
    }
    pub fn parse_diagnostics(&self) -> &[ParseError] {
        self.parsed.diagnostics()
    }
}

impl<'source> SourceObservation<'source, talkbank_model::LenientChatFile> {
    /// Capture one native result whose source, model and completed diagnostics stay together.
    pub fn capture(source: &'source str) -> Self {
        let parser = TreeSitterParser::new().expect("grammar loads");
        Self::observe(&parser, source)
    }

    /// Borrow the actual utterance after establishing that its source produced exactly one.
    pub fn single_utterance(&self) -> &Utterance {
        let mut utterances = self.model.utterances();
        match (utterances.next(), utterances.next()) {
            (Some(utterance), None) => utterance,
            (None, _) => panic!("native fixture produced no utterance"),
            (Some(_), Some(_)) => panic!("native fixture produced multiple utterances"),
        }
    }

    pub fn observe(parser: &TreeSitterParser, source: &'source str) -> Self {
        let findings = ErrorCollector::new();
        let model = parser.parse_chat_file_streaming(source, &findings);
        let parsed = CompletedDiagnostics::admit(findings.into_vec())
            .expect("native parsing completed without an internal fault");
        Self {
            source,
            parsed,
            model,
        }
    }

    pub fn diagnostic_records(&self) -> Vec<DiagRecord> {
        self.parse_diagnostics()
            .iter()
            .map(|error| {
                let span = error.location.span().expect("located native diagnostic");
                (
                    error.code.as_str().to_owned(),
                    span.start(),
                    span.end(),
                    error.message.clone(),
                )
            })
            .collect()
    }

    /// Consumes unreviewed raw input and retains its real validation computation.
    pub fn review(
        self,
        name: TranscriptName<'_>,
    ) -> SourceObservation<
        'source,
        talkbank_model::validation::ModelReview<talkbank_model::LenientChatFile>,
    > {
        let model = self
            .model
            .review_with_policy(talkbank_model::RuleSelection::new(), name)
            .expect("model review completed without an internal fault");
        SourceObservation {
            source: self.source,
            parsed: self.parsed,
            model,
        }
    }

    pub fn dependent_tiers(&self) -> impl Iterator<Item = &talkbank_model::DependentTier> {
        self.model
            .utterances()
            .flat_map(|utterance| &utterance.dependent_tiers)
            .map(|entry| &entry.tier)
    }
}

impl
    SourceObservation<'_, talkbank_model::validation::ModelReview<talkbank_model::LenientChatFile>>
{
    pub fn document(&self) -> &talkbank_model::ReadOnlyChatFile {
        self.model.document()
    }
    pub fn diagnostics(&self) -> impl Iterator<Item = &ParseError> {
        self.parsed
            .diagnostics()
            .iter()
            .chain(self.model.diagnostics())
    }
}

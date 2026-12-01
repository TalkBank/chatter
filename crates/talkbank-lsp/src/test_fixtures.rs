//! Shared test-fixture helpers for the LSP crate.
//!
//! Before this module existed, ~15 `#[cfg(test)] mod tests` blocks each
//! redefined their own `parse_chat` / `parse_tree` /
//! `parse_chat_with_alignments` helpers with identical bodies. That
//! pattern is banned going forward, add a helper here and call it from
//! the test module.
//!
//! Source-bound feature fixtures use [`document_analysis`] and its retained
//! native syntax. [`has_syntax_error`] is reserved for checking the
//! grammar's response to newly edited output bytes.

use talkbank_model::model::{
    ChatFile, LenientChatFile, Line, ReadChatFile, ReadOnlyChatFile, TranscriptName, Utterance,
};
use talkbank_parser::{ParseProduct, TreeSitterParser};
use talkbank_parser_tests::test_error::ParseProductTestExt;

/// Parse a CHAT source string into a `ChatFile`, panicking on failure.
///
/// Callers get a sharp panic (`ParseProductTestExt::expect_built`) when no model
/// could be built, because a test that can't parse its own fixture has
/// nothing useful to say.
pub(crate) fn parse_chat(content: &str) -> LenientChatFile {
    let parser = TreeSitterParser::new().unwrap();
    parser.parse_chat_file(content).expect_built()
}

/// [`parse_chat`] + compute per-utterance alignment metadata.
///
/// Default `parse_chat` leaves `utterance.alignments() = None`. Tests
/// that need main↔mor / %mor↔%gra / main↔%pho / main↔%sin /
/// main↔`WorTimingSidecar` populated must call this variant so
/// `AlignmentSet` is built on each utterance.
pub(crate) fn parse_chat_with_alignments(content: &str) -> ChatFile {
    let mut chat_file = parse_chat(content).into_editable().expect("clean fixture");
    compute_all_alignments(&mut chat_file);
    chat_file
}

/// Compute every utterance's alignment metadata in place, as
/// `ChatFile::validate_with_alignment` does before validating.
fn compute_all_alignments(chat_file: &mut ChatFile) {
    for line in chat_file.lines_mut() {
        if let Line::Utterance(utterance) = line {
            utterance.compute_alignments();
        }
    }
}

/// A diagnostic-free review retaining the model's actual alignment computation.
/// Private construction admits native findings and completed model findings once.
/// Read-only dereferencing never grants mutation or raw model ownership.
pub(crate) struct QuietChatReview {
    review: talkbank_model::validation::ModelReview<LenientChatFile>,
}

impl std::ops::Deref for QuietChatReview {
    type Target = ReadOnlyChatFile;
    fn deref(&self) -> &ReadOnlyChatFile {
        self.review.document()
    }
}

impl QuietChatReview {
    pub(crate) fn first_utterance(&self) -> Result<&Utterance, String> {
        self.review
            .document()
            .utterances()
            .next()
            .ok_or_else(|| "the fixture built no utterance".to_owned())
    }
}

fn quiet_review(content: &str) -> Result<QuietChatReview, String> {
    let parser = TreeSitterParser::new().map_err(|err| format!("parser init: {err}"))?;
    let file = match parser.parse_chat_file(content) {
        ParseProduct::Built { file, diagnostics } if diagnostics.is_empty() => file,
        ParseProduct::Built { diagnostics, .. } | ParseProduct::Unbuildable { diagnostics } => {
            return Err(format!(
                "fixture {content:?} did not parse cleanly: {diagnostics:?}"
            ));
        }
    };
    let review = file
        .review_with_policy(
            talkbank_model::RuleSelection::new(),
            TranscriptName::Anonymous,
        )
        .map_err(|failure| format!("fixture review failed: {failure:?}"))?;
    if !review.diagnostics().is_empty() {
        return Err(format!(
            "fixture {content:?} is not quiet valid CHAT: {:?}",
            review.diagnostics()
        ));
    }
    Ok(QuietChatReview { review })
}

/// Review once, then withdraw computed evidence for a parse-only feature fixture.
/// Native source health is retained by the consuming model-owned withdrawal.
pub(crate) fn valid_chat(content: &str) -> Result<LenientChatFile, String> {
    Ok(quiet_review(content)?.review.into_uncomputed().0)
}

/// Retain the completed diagnostic-free review and its actual alignments.
pub(crate) fn valid_chat_with_alignments(content: &str) -> Result<QuietChatReview, String> {
    quiet_review(content)
}

/// The first utterance of a parsed file, for a fixture written around one.
pub(crate) fn first_utterance(
    chat_file: &(impl ReadChatFile + ?Sized),
) -> Result<Utterance, String> {
    // Borrowing iteration: `ChatFile` hands out no owned lines, so the
    // first utterance is cloned out of the parsed file.
    chat_file
        .lines()
        .iter()
        .find_map(|line| match line {
            Line::Utterance(utterance) => Some(utterance.as_ref().clone()),
            Line::Header(_) | Line::Unreadable(_) | Line::Record(_) => None,
        })
        .ok_or_else(|| "the fixture built no utterance".to_string())
}

/// Parse written bytes through the native parser and report whether the tree
/// holds recovery. This adapter observes grammar acceptance after actual
/// source edits.
pub(crate) fn has_syntax_error(input: &str) -> bool {
    let parser = TreeSitterParser::new().unwrap();
    parser
        .parse_source(input)
        .unwrap()
        .root_node()
        .node()
        .has_error()
}

/// Build the source-owned analysis consumed by features that need exact ranges.
pub(crate) fn document_analysis(
    uri: &tower_lsp::lsp_types::Url,
    source: &str,
) -> crate::backend::diagnostics::DocumentAnalysis {
    crate::backend::diagnostics::DocumentAnalysis::parse(
        &TreeSitterParser::new().unwrap(),
        uri,
        crate::backend::utils::SourceCoordinates::new(std::sync::Arc::from(source)),
        None,
    )
}

/// A completed native analysis admitted only when all retained findings are quiet.
/// Its read-only owner preserves the source, CST, validation and alignment work.
/// Refusal returns that completed producer, allowing recovery readers to reuse it.
pub(crate) struct QuietAnalysis {
    analysis: crate::backend::diagnostics::DocumentAnalysis,
}

impl QuietAnalysis {
    pub(crate) fn admit(
        analysis: crate::backend::diagnostics::DocumentAnalysis,
    ) -> Result<Self, Box<crate::backend::diagnostics::DocumentAnalysis>> {
        if !analysis.diagnostics().is_empty() {
            return Err(Box::new(analysis));
        }
        Ok(Self { analysis })
    }
}

impl std::ops::Deref for QuietAnalysis {
    type Target = crate::backend::diagnostics::DocumentAnalysis;

    fn deref(&self) -> &Self::Target {
        &self.analysis
    }
}

/// Complete the normal analysis phases with anonymous transcript-name policy.
/// The URI is an identifier and performs no filesystem access.
pub(crate) fn anonymous_analysis(source: &str) -> crate::backend::diagnostics::DocumentAnalysis {
    document_analysis(
        &tower_lsp::lsp_types::Url::parse("untitled:fixture").expect("fixture URI"),
        source,
    )
}

/// Capture a real source-bound revision for read-only feature projection contracts.
/// The local service supplies its native producer; response freshness belongs to
/// the normal request adapter and its real protocol journeys.
pub(crate) fn analyzed_revision(
    uri: &tower_lsp::lsp_types::Url,
    source: &str,
) -> crate::backend::documents::AnalyzedRevision {
    use crate::backend::documents::{AnalyzedRevision, DocumentSession, OpenDocument};
    use std::sync::Arc;

    let (service, _socket) = tower_lsp::LspService::new(crate::backend::Backend::new);
    let backend = service.inner();
    backend.documents.insert(
        uri.clone(),
        DocumentSession::Synchronized(Arc::new(OpenDocument::new(
            uri.clone(),
            Arc::from(source),
            1,
        ))),
    );
    AnalyzedRevision::resolve(backend, uri)
        .expect("native analysis")
        .expect("retained revision")
}

/// Canonical read-only observations shared across native relationship contracts.
/// Session-changing tests retain their independent backend/session producers.
#[derive(Clone, Copy)]
pub(crate) enum AlignmentReference {
    Clitics,
    Comments,
    Pauses,
}
impl AlignmentReference {
    pub(crate) fn analysis(self) -> &'static QuietAnalysis {
        use std::sync::OnceLock;
        static CLITICS: OnceLock<QuietAnalysis> = OnceLock::new();
        static COMMENTS: OnceLock<QuietAnalysis> = OnceLock::new();
        static PAUSES: OnceLock<QuietAnalysis> = OnceLock::new();
        let (cell, source) = match self {
            Self::Clitics => (
                &CLITICS,
                include_str!("../../../corpus/reference/edge-cases/clitics-and-compounds.cha"),
            ),
            Self::Comments => (
                &COMMENTS,
                include_str!("../../../corpus/reference/edge-cases/multi-tier-alignment.cha"),
            ),
            Self::Pauses => (
                &PAUSES,
                include_str!("../../../corpus/reference/languages/deu-conversation.cha"),
            ),
        };
        cell.get_or_init(|| {
            quiet_analysis(source)
                .unwrap_or_else(|failure| panic!("canonical fixture admission: {failure}"))
        })
    }
}

/// One source-bound producer supplies parse, model findings and native syntax.
pub(crate) fn quiet_analysis(source: &str) -> Result<QuietAnalysis, String> {
    QuietAnalysis::admit(anonymous_analysis(source))
        .map_err(|refused| format!("fixture findings: {:?}", refused.diagnostics()))
}

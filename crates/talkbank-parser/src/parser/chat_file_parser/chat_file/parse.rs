//! Strict chat-file parse entry points.
//!
//! `parse_chat_file` returns [`ParseProduct`]: it always hands back a model
//! it managed to build, alongside whatever diagnostics fired, rather than
//! discarding the model on any error-level diagnostic the way a
//! `ParseResult<ChatFile>` return would. `parse_source` returns
//! `ParseResult` (CST-only callers); it is out of scope for the
//! `ParseProduct` migration.
//!
//! CHAT reference anchors:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Headers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

use super::ParseProduct;
use super::helpers::{lower_observed_lines, parse_lines_with_removal};
use super::plan_decision::{PlanDecision, PlanEntry};
use super::source_admission::{ObservedFileSource, Produced};
use super::tier_plan::RetainAll;
use crate::error::{
    DiagnosticLocation, ErrorCode, ErrorContext, ErrorSink, ParseError, ParseErrors, ParseResult,
};
use crate::generated_views::ParsedSource;
use crate::model::LenientChatFile;
use crate::parser::TreeSitterParser;
use talkbank_model::FragmentSource;
use tracing::{debug, info};

impl TreeSitterParser {
    /// Lower an existing source-bound tree after reporting lexical findings
    /// from its own bytes. No independently supplied text can enter here.
    pub(crate) fn lower_parsed_chat_file(
        parsed: ParsedSource<'_>,
        errors: &impl ErrorSink,
    ) -> LenientChatFile {
        talkbank_model::ParseFindings::parse::<Self, _>(
            crate::api::TreeSitterFunnelKey::new(),
            errors,
            |findings| {
                let observed = ObservedFileSource::from_parsed(parsed, findings);
                lower_observed_lines(observed, PlanEntry::decided(RetainAll)).0
            },
        )
    }

    /// Parse while retaining the producer-owned source association.
    ///
    /// Unlike the `parse_chat_file*` family, this method does **not** build a
    /// `ChatFile` model: it returns the concrete syntax tree bound to the
    /// text it was parsed from. The returned owner cannot be paired with
    /// unrelated text or edited while its nodes are borrowed. A source with
    /// syntax errors still yields a tree, holding ERROR and MISSING nodes.
    ///
    /// For an editor's sequence of revisions, which reuses the previous
    /// tree, use [`Self::parse_chat_file_revision`].
    ///
    /// # Errors
    ///
    /// Returns `ParseErrors` when the input exceeds tree-sitter's 32-bit
    /// coordinate space, and with a `ParseFailed` error code when the native
    /// parser returns no tree.
    #[tracing::instrument(skip(self, input), fields(input_size = input.len()))]
    pub fn parse_source<'source>(&self, input: &'source str) -> ParseResult<ParsedSource<'source>> {
        let source = FragmentSource::new(input, 0)
            .map_err(|error| ParseErrors::from(vec![error.into_diagnostic()]))?;
        self.parse_admitted_source(source)
    }

    /// Produce a source-bound CST from already admitted parser coordinates.
    ///
    /// Whole-file observation enters here after its lexical pass. Raw-text
    /// callers must use `parse_source`, which owns their admission; this
    /// private producer does not repeat that check or certify lexical
    /// validity.
    pub(super) fn parse_admitted_source<'source>(
        &self,
        source: FragmentSource<'source>,
    ) -> ParseResult<ParsedSource<'source>> {
        let input = source.input();
        debug!("Parsing CHAT file to CST ({} bytes)", input.len());
        self.parser
            .borrow_mut()
            .parse(input)
            .ok_or_else(|| ParseErrors::from(vec![no_tree(input)]))
    }

    /// Parse a CHAT file in strict mode.
    ///
    /// Delegates to the streaming parse path and reports whatever
    /// diagnostics fired, but never discards a model it managed to build:
    /// the return type is [`ParseProduct`], not a `Result`, precisely so a
    /// document that built a `ChatFile` always hands that `ChatFile` back,
    /// even when diagnostics are also present. A document that could not
    /// build a model at all comes back as [`ParseProduct::Unbuildable`].
    ///
    /// Callers that need incremental reparsing or a raw `ErrorSink` should
    /// use `parse_chat_file_streaming()` instead; that method already
    /// always returns a `ChatFile` and is unaffected by this one.
    #[tracing::instrument(skip(self, input), fields(input_size = input.len()))]
    pub fn parse_chat_file(&self, input: &str) -> ParseProduct {
        ParseProduct::parse(self, input)
    }

    /// Parse once and retain the exact source-bound CST used to lower the model.
    ///
    /// This is a recovery-capable boundary, not a validity certificate. Callers
    /// must inspect diagnostics and validate the model before transformation.
    /// Source-bound generated traversal can locate fields without reparsing or
    /// interpreting raw CHAT text. No independently supplied tree is accepted.
    pub fn parse_chat_file_with_source<'source>(
        &self,
        input: &'source str,
        errors: &impl ErrorSink,
    ) -> (LenientChatFile, Option<ParsedSource<'source>>) {
        let (file, lowered) =
            self.parse_chat_file_bound_with_removal(input, errors, PlanEntry::decided(RetainAll));
        (file, lowered.map(|(source, RetainAll)| source))
    }

    /// Parse and lower under a dependent-tier plan. The decided plan comes
    /// back beside the producing source, which exists exactly when lowering
    /// ran.
    pub(super) fn parse_chat_file_bound_with_removal<'source, P: PlanDecision>(
        &self,
        input: &'source str,
        errors: &impl ErrorSink,
        entry: PlanEntry<'_, P>,
    ) -> (LenientChatFile, Option<(ParsedSource<'source>, P::Lowered)>) {
        debug!("Parsing CHAT file streaming ({} bytes)", input.len());

        // Every error this parse reports, from the lexical scan of the whole
        // source on, is kept with where it stands, so the model records a
        // recovery for each one (see `ReportedParseErrors`).
        let (file, produced) = talkbank_model::ParseFindings::parse::<crate::TreeSitterParser, _>(
            crate::api::TreeSitterFunnelKey::new(),
            errors,
            |findings| {
                let (lines, produced) = parse_lines_with_removal(self, input, findings, entry);
                info!("Streaming parse completed: {} lines", lines.len());
                (lines, produced)
            },
        );
        let lowered = produced.and_then(|(Produced(source), plan)| Some((source, plan?)));
        (file, lowered)
    }
}

/// The one internal diagnostic for a text the native parser returned no tree
/// for. It says nothing about the text's validity, and processing of other
/// inputs continues.
pub(crate) fn no_tree(input: &str) -> ParseError {
    ParseError::new(
        ErrorCode::ParseFailed,
        DiagnosticLocation::from_offsets(0, input.len()),
        ErrorContext::new(input, talkbank_model::Span::new(0, input.len()), input),
        "Tree-sitter parse failed for chat file",
    )
}

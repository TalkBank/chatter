//! Shared low-level routines used by CHAT file parsing.
//!
//! This layer handles line iteration, selective top-level error recovery, and
//! conversion into `Line` values before participant synthesis and normalization.
//!
//! CHAT reference anchors:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Headers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

use crate::error::{DiagnosticLocation, ErrorCode, ErrorSink, ParseError};
use crate::parser::TreeSitterParser;
use crate::parser::document_root::DocumentRoot;
use talkbank_model::DocumentLines;
use tracing::{debug, info, trace};

use super::document_lowering::DocumentLowering;
use super::plan_decision::{PlanDecision, PlanEntry};
use super::recovery_coverage::RecoveryRecorder;
use super::source_admission::{ObservedFileSource, Produced, ProducedSyntax};
use super::tier_plan::LoweredPlan;
use crate::generated_views::{AsRawNode, ParsedSource};

/// What whole-file lowering returns: the lines, the producing tree handed
/// back, and the decided plan, which exists exactly when lowering ran, so a
/// plan can never be read before its decision.
pub(super) type Lowered<T, P> = (DocumentLines, ProducedPlan<T, P>);

/// The producing tree handed back, with the decided plan when lowering ran.
pub(super) type ProducedPlan<T, P> = (Produced<T>, Option<<P as PlanDecision>::Lowered>);

/// One source producer and lowering path for retained and complete documents.
///
/// `None` when no tree was produced at all: the input's coordinates were
/// refused or the native parser returned no tree, each already reported.
///
/// The sink is the parse's `ParseFindings`, by type: the funnel's closure
/// cannot hand this its caller's outer sink, so every error reported from
/// here on reaches a model record.
pub(super) fn parse_lines_with_removal<'source, P: PlanDecision, S: ErrorSink + ?Sized>(
    parser: &TreeSitterParser,
    input: &'source str,
    errors: &talkbank_model::ParseFindings<'_, S>,
    entry: PlanEntry<'_, P>,
) -> (
    DocumentLines,
    Option<ProducedPlan<ParsedSource<'source>, P>>,
) {
    debug!("Parsing CHAT file ({} bytes)", input.len());

    let observed = match ObservedFileSource::parse(parser, input, errors) {
        Ok(observed) => observed,
        Err(failure) => {
            for error in failure.into_error_vec() {
                errors.report(error);
            }
            return (DocumentLines::default(), None);
        }
    };

    let (lines, lowered) = lower_observed_lines(observed, entry);
    (lines, Some(lowered))
}

/// Lower only after the complete producing source has been lexically observed.
/// The carrier supplies its own diagnostic sink, so lexical and structural
/// findings cannot accidentally be split between different callers.
pub(crate) fn lower_observed_lines<T: ProducedSyntax, P: PlanDecision>(
    observed: ObservedFileSource<'_, impl talkbank_model::FunnelSink, T>,
    entry: PlanEntry<'_, P>,
) -> Lowered<T, P> {
    let (tree, errors) = observed.into_parts();
    let (lines, plan) = lower_tree(&tree, errors, entry);
    (lines, (Produced(tree), plan))
}

/// Lower one produced tree, borrowed: its owner goes back to the caller.
fn lower_tree<P: PlanDecision>(
    tree: &impl ProducedSyntax,
    errors: &impl talkbank_model::FunnelSink,
    entry: PlanEntry<'_, P>,
) -> (DocumentLines, Option<P::Lowered>) {
    // The sink is the parse's `ParseFindings` (the entry function's
    // parameter type), made before the lexical scan, so every error below
    // reaches a model record.
    let input = tree.text();

    trace!("Tree-sitter parse completed");
    // One cursor for the whole document: Tree-sitter resets it to each node
    // whose children are read, so every walk below borrows this one instead
    // of allocating its own.
    let mut cursor = tree.root_node().raw_node().walk();
    // One owner of "where is the document, and what did it turn out to be".
    let classified = tree
        .root()
        .map_err(crate::CstFailure::from)
        .and_then(|slice| DocumentRoot::classify_root(slice, &mut cursor));
    let root = match classified {
        Ok(root) => root,
        Err(error) => {
            crate::parser::typed_cst::report_cst_failure(tree.root_node().node(), error, errors);
            return (DocumentLines::default(), None);
        }
    };
    let root_node = root.node();

    // Check if the root node itself has errors AND is empty (e.g., empty file)
    if root_node.has_error() && root_node.child_count() == 0 {
        let span = talkbank_model::Span::new(0, input.len());
        errors.report(
            ParseError::new(
                ErrorCode::UnparsableContent,
                DiagnosticLocation::new(span),
                "Unparsable content: file is empty or contains no recognizable CHAT structure",
            )
            .with_suggestion("CHAT files must contain at minimum @UTF8, @Begin, and @End headers"),
        );
        return (DocumentLines::default(), None);
    }

    // Whether the parser RECOVERED at the document position, needed after the
    // loop to report a file from which no valid lines came back. Read off the
    // classification rather than re-derived with a second `is_error()`, which
    // had to agree with whether the recovery reconstruction was attempted.
    let root_is_error = root.recovered_at_root();
    // Record only the coverage needed by an admitted backstop. Normal CST
    // lowering can forward its own diagnostics without a second collector.
    let recording = RecoveryRecorder::new(errors, root.syntax_recovery());
    let (lines, plan) = DocumentLowering::lower(root, &recording, entry, &mut cursor);

    // When the root IS an ERROR node and the loop couldn't recover any valid
    // lines, the file is completely unparsable.  Report this so the strict caller
    // returns Err.  When the root is ERROR but children ARE valid structures
    // (e.g., missing @End), the loop recovers lines and the validation layer
    // can catch the missing header.
    if root_is_error && lines.is_empty() {
        recording.report(
            ParseError::new(
                ErrorCode::UnparsableContent,
                DiagnosticLocation::from_offsets(0, input.len().max(1)),
                "Unparsable content: file structure is not valid CHAT and no lines could be recovered",
            )
            .with_suggestion("CHAT files must contain @UTF8, @Begin, @Participants, @Languages, and @End headers"),
        );
    }

    // Consume region evidence before visiting the original recovery scope.
    // Withheld tiers are excluded by their exact CST identities.
    // Parsing continues past an error: a line recovery read into the line
    // before it is flagged, never left unread and unreported.
    let swallowed = super::swallowed_lines::swallowed_lines(root_node, input);
    recording.finish(plan.withheld_nodes(), swallowed);

    info!("Parsed {} lines", lines.len());

    (lines, Some(plan))
}

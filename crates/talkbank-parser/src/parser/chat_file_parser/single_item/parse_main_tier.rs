//! Parse isolated main-tier lines via multi-root grammar.
//!
//! With multi-root, `*CHI:\thello .` is parsed directly as a main_tier
//! fragment, no synthetic full-document wrapper needed.
//!
//! CHAT reference anchors:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>

use super::TreeSitterParser;
use super::helpers::{FragmentChoice, FragmentRoot};
use crate::api::fragment::reported;
use crate::api::fragment::{ParsedFragment, WrappedFragment};
use crate::error::{
    DiagnosticLocation, ErrorCode, ErrorContext, ParseError, ParseErrors, ParseResult,
};
use crate::generated_views::{AsRawNode, MainTierNode, SourceBound};
use crate::model::MainTier;
use crate::parser::tree_parsing::helpers::analyze_bound_error_node;
use crate::parser::tree_parsing::main_tier::structure::convert_main_tier_node;
use talkbank_model::{ErrorSink, ParseOutcome};

/// Lower one main tier line into `MainTier`, in input coordinates.
///
/// With multi-root grammar, the input (e.g., `*CHI:\thello .`) is parsed
/// directly as a main_tier fragment. Admission requires the typed main tier
/// to account for the entire `source_file`. Every diagnostic reaches
/// `errors`; a tier lowered past one is still returned, for the fragment
/// admission to refuse.
pub(super) fn lower_main_tier(
    parser: &TreeSitterParser,
    input: &str,
    errors: &impl ErrorSink,
) -> ParseOutcome<MainTier> {
    // Multi-root needs only a line terminator, never document scaffolding.
    let newline = if input.ends_with('\n') { "" } else { "\n" };
    let ParseOutcome::Parsed(fragment) =
        reported(WrappedFragment::local(&[], input, newline), errors)
    else {
        return ParseOutcome::Rejected;
    };
    let ParseOutcome::Parsed(parsed) = reported(fragment.parse(parser), errors) else {
        return ParseOutcome::Rejected;
    };
    match MainTierFragment::admit(&parsed) {
        Ok(admitted) => admitted.lower(errors),
        Err(refused) => {
            errors.report_vec(refused.into_error_vec());
            ParseOutcome::Rejected
        }
    }
}

/// Evidence that the typed main-tier node accounts for the complete parse source.
/// The source and original input travel with it so lowering cannot accidentally
/// expose the synthetic line terminator as a caller-owned byte.
struct MainTierFragment<'tree, 'source, 'input> {
    source: SourceBound<'tree, 'source, MainTierNode<'tree>>,
    parsed: &'tree ParsedFragment<'source, 'input>,
}

impl<'tree, 'source, 'input> MainTierFragment<'tree, 'source, 'input> {
    fn admit(parsed_fragment: &'tree ParsedFragment<'source, 'input>) -> ParseResult<Self> {
        let parsed = parsed_fragment.parsed_source();
        let fragment = parsed_fragment.fragment();
        let failure = |code, message: &str| {
            ParseErrors::from(vec![fragment.whole_input_error(
                code,
                fragment.input(),
                message,
            )])
        };
        let root = FragmentRoot::inspect(parsed)
            .map_err(|error| {
                failure(
                    ErrorCode::InternalError,
                    &format!("Main-tier root is unreadable: {error}"),
                )
            })?
            .ok_or_else(|| failure(ErrorCode::TreeParsingError, "Expected source_file root"))?;
        let Some(FragmentChoice::MainTier(node)) = root.choice() else {
            return Err(failure(
                ErrorCode::MissingMainTier,
                "Expected exactly one complete main-tier fragment",
            ));
        };
        if root.has_surplus()
            || !fragment.covers_whole_source(parsed_fragment.node_span(node.raw_node()))
        {
            return Err(failure(
                ErrorCode::MissingMainTier,
                "Expected exactly one complete main-tier fragment",
            ));
        }
        Ok(Self {
            source: node,
            parsed: parsed_fragment,
        })
    }

    fn lower(self, errors: &impl ErrorSink) -> ParseOutcome<MainTier> {
        // A tree with recovery nodes reports them, located in the caller's
        // input, and is not lowered: the recovery nodes are the finding.
        if self.source.raw_node().has_error() {
            let found = self.collect_errors();
            if found.is_empty() {
                // A recovery node the walk could not describe: this
                // backend's defect, reported as one, never a silent lowering
                // of a recovered tree.
                let _ = talkbank_model::RecoveryFinding::report_tool_failure(
                    errors,
                    talkbank_model::Span::new(0, self.parsed.fragment().input().len()),
                    "a main-tier fragment holds recovery that no diagnostic describes",
                );
            } else {
                errors.report_vec(found.into_error_vec());
            }
            return ParseOutcome::Rejected;
        }
        let Self { source, parsed } = self;
        let fragment = parsed.fragment();
        // Convert the main_tier node to MainTier model; its spans are
        // synthetic until the wrapper projects them. Every diagnostic of the
        // conversion reaches the caller; a tier lowered past an error is
        // returned for the fragment admission to refuse.
        let main_tier =
            parsed.lowered(convert_main_tier_node(source, &fragment.error_sink(errors)));
        match main_tier.try_map(|lowered| lowered.map_err(drop)) {
            Ok(main_tier) => reported(fragment.rebase_main_tier(main_tier), errors),
            // A rejection carries evidence that its producer already reported
            // a diagnostic to this sink. No synthetic fallback is needed.
            Err(()) => ParseOutcome::Rejected,
        }
    }

    /// Recovery can walk only the admitted main tier's canonical descendants.
    /// There is no independent node, source or wrapper offset for a caller to
    /// mismatch. Only the synthetic final newline may lie beyond caller input.
    fn collect_errors(&self) -> ParseErrors {
        let fragment = self.parsed.fragment();
        let input = fragment.input();
        let mut errors = ParseErrors::new();
        for bound in self.source.descendants() {
            let bound = match bound {
                Ok(bound) => bound,
                Err(error) => {
                    errors.push(fragment.whole_input_error(
                        ErrorCode::InternalError,
                        input,
                        format!("Main-tier recovery source binding failed: {error}"),
                    ));
                    continue;
                }
            };
            let node = bound.raw_node();
            // The node's synthetic span, clamped into the caller's input and
            // expressed in input coordinates: the snippet below is cut from
            // the caller's text, so no synthetic byte may reach it.
            let in_input = fragment.input_span(self.parsed.node_span(node));
            let (start, end) = (in_input.start(), in_input.end());
            if node.is_missing() {
                errors.push(
                    ParseError::new(
                        ErrorCode::MissingNode,
                        DiagnosticLocation::from_offsets(start, start),
                        ErrorContext::new(input, talkbank_model::Span::new(start, start), ""),
                        format!("Missing '{}'", node.kind()),
                    )
                    .with_suggestion(format!("Add missing {}", node.kind())),
                );
            }
            if node.is_error() {
                match input.get(start..end) {
                    Some(found) => {
                        let mut error = analyze_bound_error_node(bound, "parse tree");
                        error.location = DiagnosticLocation::from_offsets(start, end);
                        error.context = Some(ErrorContext::new(
                            input,
                            talkbank_model::Span::new(start, end),
                            found,
                        ));
                        errors.push(error);
                    }
                    None => errors.push(fragment.whole_input_error(
                        ErrorCode::InternalError,
                        input,
                        "Main-tier recovery range is not a UTF-8 slice of its caller input",
                    )),
                }
            }
        }
        errors
    }
}

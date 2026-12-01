//! Producer-owned incremental source revisions.
//!
//! An editor's document is a sequence of whole texts. Each revision owns its
//! text together with the tree parsed from exactly that text (the grammar
//! runtime's `Document`), and the next revision is made by consuming it: the
//! runtime derives the edit between the two texts, reparses with the old
//! tree and hands back the owner of the new text. No caller supplies an edit
//! or a tree, so neither can be wrong.
//!
//! ```mermaid
//! flowchart LR
//!     text["new text"] --> revise["parse_chat_file_revision"]
//!     previous["previous ParsedRevision, by value"] --> revise
//!     revise -->|tree produced| next["ParsedRevision of the new text"]
//!     revise -->|no tree| refused["RefusedRevision: the previous revision, intact, and the text"]
//! ```

use super::helpers::lower_observed_lines;
use super::parse::no_tree;
use super::plan_decision::PlanEntry;
use super::source_admission::{ObservedFileSource, Produced};
use super::tier_plan::RetainAll;
use crate::TreeSitterParser;
use crate::generated_views::{Document, ReplaceRefusal, Unopened, Unreplaced};
use talkbank_model::{DocumentLines, ErrorSink, FragmentSource};

/// An exact source revision and its parser-produced reusable CST.
///
/// Fields are private: callers cannot install a tree from another source or
/// skip the edit required when moving to a new revision. This is source/cache
/// identity, not syntax validity; recovered input can also have a reusable CST.
pub struct ParsedRevision {
    /// The text and the tree parsed from exactly that text.
    document: Document,
    /// Whether whole-file lowering read this tree.
    lowering: RevisionLowering,
}

/// Whether a revision's tree was lowered into its model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RevisionLowering {
    /// Lowering read the tree: the revision's model describes it.
    Ran,
    /// The tree holds no recognizable document (an empty file, a root that
    /// could not be classified), which was reported. The model holds no
    /// lines, and the tree is kept as the baseline for the next revision.
    Withheld,
}

impl ParsedRevision {
    /// The immutable source that produced this revision.
    pub fn source(&self) -> &str {
        self.document.text()
    }

    /// The root of this revision's tree, for structural queries. The node
    /// borrows the revision, so it is never read against another text.
    pub fn root_node(&self) -> tree_sitter::Node<'_> {
        self.document.root_node().node()
    }

    /// Whether this revision's model was lowered from its tree. A reader
    /// that pairs tree positions with the model asks this first.
    pub const fn lowering(&self) -> RevisionLowering {
        self.lowering
    }
}

/// A revision that was not made: the native parser produced no tree for the
/// text, or the text exceeds the parser's coordinate space. The failure was
/// reported as a diagnostic. Nothing is lost: the previous revision comes
/// back unchanged, with the text that was offered.
pub struct RefusedRevision {
    /// The revision that was offered as the baseline, intact and usable.
    pub previous: Option<ParsedRevision>,
    /// The text that was offered.
    pub source: String,
}

/// The revision a parse hands back beside its model: parse residue.
struct RevisionOutcome(Result<ParsedRevision, RefusedRevision>);

impl talkbank_model::ParseResidue for RevisionOutcome {}

impl TreeSitterParser {
    /// Parse a complete revision, deriving any incremental edit from its owner.
    ///
    /// The previous revision supplies both its tree and the source it parsed,
    /// and is consumed: the caller supplies only the new source, never an
    /// independent edit or tree. Skipped intermediate editor revisions
    /// therefore use the correct baseline. Diagnostics and recovery match
    /// streaming cold parsing.
    ///
    /// A text with syntax errors is still a revision: its tree holds ERROR
    /// nodes and every error is reported. Only a text the native parser
    /// returns no tree for is refused, with one internal diagnostic and an
    /// empty model, and the previous revision is handed back unchanged.
    pub fn parse_chat_file_revision(
        &self,
        source: String,
        previous: Option<ParsedRevision>,
        errors: &impl ErrorSink,
    ) -> (
        talkbank_model::LenientChatFile,
        Result<ParsedRevision, RefusedRevision>,
    ) {
        let (file, RevisionOutcome(revision)) = talkbank_model::ParseFindings::parse::<Self, _>(
            crate::api::TreeSitterFunnelKey::new(),
            errors,
            |findings| {
                // Coordinates are admitted, and the whole text observed,
                // before anything is parsed, as for a cold parse.
                if let Err(error) = FragmentSource::new(&source, 0) {
                    findings.report(error.into_diagnostic());
                    return (
                        DocumentLines::default(),
                        RevisionOutcome(Err(RefusedRevision { previous, source })),
                    );
                }
                let document = match self.revise(source, previous) {
                    Ok(document) => document,
                    Err(refused) => {
                        talkbank_model::validation::report_control_characters(
                            &refused.source,
                            findings,
                        );
                        findings.report(no_tree(&refused.source));
                        return (DocumentLines::default(), RevisionOutcome(Err(refused)));
                    }
                };
                let observed = ObservedFileSource::from_parsed(document, findings);
                let (lines, (Produced(document), plan)) =
                    lower_observed_lines(observed, PlanEntry::decided(RetainAll));
                let lowering = match plan {
                    Some(RetainAll) => RevisionLowering::Ran,
                    None => RevisionLowering::Withheld,
                };
                (
                    lines,
                    RevisionOutcome(Ok(ParsedRevision { document, lowering })),
                )
            },
        );
        (file, revision)
    }

    /// The document of `source`: the previous one's replacement when there
    /// is one, else a fresh parse.
    fn revise(
        &self,
        source: String,
        previous: Option<ParsedRevision>,
    ) -> Result<Document, RefusedRevision> {
        let mut parser = self.parser.borrow_mut();
        let Some(ParsedRevision { document, lowering }) = previous else {
            return parser
                .open(source)
                .map_err(|Unopened { text }| RefusedRevision {
                    previous: None,
                    source: text,
                });
        };
        document.replace(source, &mut parser).map_err(
            |Unreplaced {
                 document,
                 text,
                 reason,
             }| {
                // The edit is derived, never claimed, and every parser of
                // this process is of the one linked language; whichever
                // reason the runtime gives, the previous revision is intact.
                let (ReplaceRefusal::Edit(_)
                | ReplaceRefusal::Unavailable
                | ReplaceRefusal::ForeignParser) = reason;
                RefusedRevision {
                    previous: Some(ParsedRevision { document, lowering }),
                    source: text,
                }
            },
        )
    }
}

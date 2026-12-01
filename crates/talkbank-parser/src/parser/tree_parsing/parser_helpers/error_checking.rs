//! Recursive traversal helpers for collecting tree-sitter recovery errors.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

use crate::error::{DiagnosticLocation, ErrorCode, ErrorContext, ParseError};
use crate::generated_views::{
    HeaderSepNode, LanguageNode, SourceBindingError, TabNode, ValueHeaderSepNode,
};
use crate::node_types::NEWLINE;
use crate::parser::typed_cst::same_tree;
use tree_sitter::{Node, TreeCursor};

use crate::parser::node_span::span_of;
use crate::parser::tree_parsing::helpers::ReadableRecovery;

/// Admit a header separator's generated MISSING-tab slot before diagnosing it.
/// Other missing tokens remain the generic recovery backstop's responsibility.
fn missing_header_tab_error(node: LanguageNode<'_>, source: &str) -> Option<ParseError> {
    let parent = same_tree(node, node.node().parent()?)?;
    // Both separator rules have one TAB position. Its actual MISSING
    // native child and declared parent already establish that position.
    if !node.node().is_missing()
        || node.typed::<TabNode>().is_none()
        || (parent.typed::<HeaderSepNode>().is_none()
            && parent.typed::<ValueHeaderSepNode>().is_none())
    {
        return None;
    }
    let missing = node.node();
    Some(
        ParseError::new(
            ErrorCode::SyntaxError,
            DiagnosticLocation::new(span_of(missing)),
            ErrorContext::new(source, span_of(missing), "header separator"),
            "Header colon must be followed by a TAB; tree-sitter inserted the missing separator",
        )
        .with_suggestion("Insert a TAB immediately after the header colon"),
    )
}

/// Collect findings below one node. Local lowering and the whole-document
/// backstop share this walk. A clean branch is discarded before opening its
/// child cursor, including when the surrounding document needed recovery.
pub(crate) fn collect_recovery_nodes(
    node: LanguageNode<'_>,
    source: &str,
    mut emit: impl FnMut(ParseError),
) {
    if let Some(recovery) = RecoverySubtree::classify(node, source) {
        recovery.report(&mut emit);
    }
}

/// A node whose Tree-sitter summary establishes syntax recovery. Its shape
/// records which local admission already succeeded.
pub(crate) struct RecoverySubtree<'tree, 'source> {
    shape: RecoveryShape<'tree>,
    source: &'source str,
}

enum RecoveryShape<'tree> {
    Error(ErrorSite<'tree>),
    Missing(LanguageNode<'tree>),
    Descendants(LanguageNode<'tree>),
}

/// An actual ERROR node. Ancestors marked by descendant recovery cannot enter
/// document-wrapper admission or dedicated leaf classification.
struct ErrorSite<'tree>(LanguageNode<'tree>);

impl<'tree> RecoveryShape<'tree> {
    fn classify(node: LanguageNode<'tree>) -> Option<Self> {
        // The pinned engine assigns nonzero error cost to MISSING nodes and
        // propagates recovery through ancestors. ERROR itself is explicit.
        let native = node.node();
        if !native.has_error() {
            return None;
        }
        Some(if native.is_error() {
            Self::Error(ErrorSite(node))
        } else if native.is_missing() {
            Self::Missing(node)
        } else {
            Self::Descendants(node)
        })
    }
}

impl<'tree, 'source> RecoverySubtree<'tree, 'source> {
    pub(crate) fn classify(node: LanguageNode<'tree>, source: &'source str) -> Option<Self> {
        Some(Self {
            shape: RecoveryShape::classify(node)?,
            source,
        })
    }

    fn node(&self) -> Node<'tree> {
        match &self.shape {
            RecoveryShape::Error(ErrorSite(node))
            | RecoveryShape::Missing(node)
            | RecoveryShape::Descendants(node) => node.node(),
        }
    }

    /// Offer findings in source order. A retain policy excludes an exact
    /// producer-owned subtree before traversing its children.
    pub(crate) fn report_retaining(
        self,
        emit: &mut dyn FnMut(ParseError),
        retain: &dyn Fn(Node<'tree>) -> bool,
    ) {
        if !retain(self.node()) {
            return;
        }
        match self.shape {
            RecoveryShape::Error(site) => {
                if let Some(wrapper) = site.document_wrapper(self.source) {
                    wrapper.report(emit, retain);
                } else {
                    emit(site.diagnostic(self.source));
                }
            }
            RecoveryShape::Missing(node) => {
                if let Some(diagnostic) = missing_diagnostic(node, self.source) {
                    emit(diagnostic);
                }
            }
            RecoveryShape::Descendants(node) => report_children(node, self.source, emit, retain),
        }
    }

    pub(crate) fn report(self, emit: &mut dyn FnMut(ParseError)) {
        self.report_retaining(emit, &|_| true);
    }
}

fn report_children<'tree>(
    node: LanguageNode<'tree>,
    source: &str,
    emit: &mut dyn FnMut(ParseError),
    retain: &dyn Fn(Node<'tree>) -> bool,
) {
    let mut cursor = node.node().walk();
    for child in node.node().children(&mut cursor) {
        if let Some(recovery) =
            same_tree(node, child).and_then(|child| RecoverySubtree::classify(child, source))
        {
            recovery.report_retaining(emit, retain);
        }
    }
}

impl ErrorSite<'_> {
    fn diagnostic(&self, source: &str) -> ParseError {
        use super::error_analysis::dedicated::{QuotationDelimiterScan, scan_quotation_delimiters};

        if let QuotationDelimiterScan::Unbalanced(finding) =
            scan_quotation_delimiters(self.0.node())
        {
            return finding.into_diagnostic(source);
        }

        let Some(readable) = ReadableRecovery::admit(self.0.node(), source) else {
            return crate::parser::typed_cst::cst_failure_diagnostic(
                self.0.node(),
                source,
                SourceBindingError::InvalidRange,
            );
        };
        // The model's one E316 for a stretch no production read, the one
        // both parsers report for an unreadable main-tier item.
        match talkbank_model::UnreadableStretch::new(span_of(readable.node()), readable.text()) {
            Some(stretch) => stretch.diagnostic(),
            // An ERROR node always covers text, so an empty one is a
            // producer fault, not a stretch.
            None => crate::parser::typed_cst::cst_failure_diagnostic(
                self.0.node(),
                source,
                SourceBindingError::InvalidRange,
            ),
        }
    }
}

fn missing_diagnostic(admitted: LanguageNode<'_>, source: &str) -> Option<ParseError> {
    let node = admitted.node();
    // An omitted final line ending is legal. A missing line ending between
    // headers or utterances is a grammar error and remains located.
    if node.kind() == NEWLINE
        && let MissingNewline::AtEndOfInput = MissingNewline::classify(node, source)
    {
        return None;
    }
    if let Some(error) = missing_header_tab_error(admitted, source) {
        return Some(error);
    }
    Some(
        ParseError::new(
            ErrorCode::MissingRequiredElement,
            DiagnosticLocation::new(span_of(node)),
            ErrorContext::new(source, span_of(node), ""),
            format!(
                "Missing required '{}': the document is incomplete here and was only \
                 parsed via tree-sitter recovery (recovery is not validity)",
                node.kind()
            ),
        )
        .with_suggestion("Supply the element required by the CHAT grammar at this position"),
    )
}

/// Where Tree-sitter inserted a MISSING line ending.
enum MissingNewline {
    /// After the last line, with only horizontal whitespace following: the
    /// final line ending CHAT files may omit.
    AtEndOfInput,
    /// Before more content: two lines were joined.
    BetweenLines,
}

impl MissingNewline {
    fn classify(node: Node<'_>, source: &str) -> Self {
        match source.get(node.end_byte()..) {
            Some(rest) if rest.trim_matches([' ', '\t']).is_empty() => Self::AtEndOfInput,
            _ => Self::BetweenLines,
        }
    }
}

/// Report displaced nodes from admitted source ranges.
pub(crate) fn surface_source_displaced(
    unexpected: &[crate::generated_views::SourceSlice<'_, '_>],
    context: &str,
    errors: &impl crate::error::ErrorSink,
) {
    for node in unexpected {
        surface_displaced_node(node.language_node(), node.source(), context, errors);
    }
}

/// Report children the deterministic walk could not place.
pub(crate) fn surface_view_displaced<R>(
    walk: &crate::generated_views::SourceWalk<'_, '_, R>,
    context: &str,
    errors: &impl crate::error::ErrorSink,
) {
    surface_listed_children(walk.children(), context, errors);
}

/// Report the children of one walk that it listed without placing.
pub(crate) fn surface_listed_children(
    children: &[(
        crate::generated_views::SourceSlice<'_, '_>,
        crate::generated_views::Placement,
    )],
    context: &str,
    errors: &impl crate::error::ErrorSink,
) {
    for &(child, placement) in children {
        if let crate::generated_views::Placement::Listed(_) = placement {
            surface_displaced_node(child.language_node(), child.source(), context, errors);
        }
    }
}

pub(crate) fn surface_displaced_node(
    admitted: LanguageNode<'_>,
    source: &str,
    context: &str,
    errors: &impl crate::error::ErrorSink,
) {
    let node = admitted.node();
    let span = node.byte_range();
    if source
        .get(span)
        .is_some_and(|text| text.trim_end_matches(['\r', '\n']) == "@End")
    {
        return;
    }
    match RecoverySubtree::classify(admitted, source) {
        Some(recovery) => recovery.report(&mut |diagnostic| errors.report(diagnostic)),
        None => errors.report(crate::parser::tree_parsing::helpers::unexpected_node_error(
            node, source, context,
        )),
    }
}

/// An ERROR whose children account for the document. Keep the cursor at its
/// first nested recovery, if present, so reporting can skip the clean prefix.
struct DocumentRecoveryWrapper<'tree, 'source> {
    source: &'source str,
    recovery: Option<RecoveryTail<'tree>>,
}

/// A source-order suffix starting at already classified recovery.
struct RecoveryTail<'tree> {
    first: RecoveryShape<'tree>,
    /// The ERROR wrapper whose children the cursor walks.
    wrapper: LanguageNode<'tree>,
    remaining: TreeCursor<'tree>,
}

impl<'tree> RecoveryTail<'tree> {
    fn observe(
        destination: &mut Option<Self>,
        wrapper: LanguageNode<'tree>,
        child: LanguageNode<'tree>,
        cursor: &TreeCursor<'tree>,
    ) {
        if destination.is_none()
            && let Some(first) = RecoveryShape::classify(child)
        {
            *destination = Some(Self {
                first,
                wrapper,
                remaining: cursor.clone(),
            });
        }
    }

    fn report(
        mut self,
        source: &str,
        emit: &mut dyn FnMut(ParseError),
        retain: &dyn Fn(Node<'tree>) -> bool,
    ) {
        RecoverySubtree {
            shape: self.first,
            source,
        }
        .report_retaining(emit, retain);
        while self.remaining.goto_next_sibling() {
            if let Some(recovery) = same_tree(self.wrapper, self.remaining.node())
                .and_then(|sibling| RecoverySubtree::classify(sibling, source))
            {
                recovery.report_retaining(emit, retain);
            }
        }
    }
}

impl<'tree> DocumentRecoveryWrapper<'tree, '_> {
    fn report(self, emit: &mut dyn FnMut(ParseError), retain: &dyn Fn(Node<'tree>) -> bool) {
        if let Some(recovery) = self.recovery {
            recovery.report(self.source, emit, retain);
        }
    }
}

impl<'tree> ErrorSite<'tree> {
    fn document_wrapper<'source>(
        &self,
        source: &'source str,
    ) -> Option<DocumentRecoveryWrapper<'tree, 'source>> {
        use crate::generated_views::SourceFileNode;

        let wrapper = self.0;
        let node = wrapper.node();
        // A stray region beside a complete document keeps its own diagnostic.
        if let Some(parent) = node.parent()
            && (same_tree(wrapper, parent)
                .and_then(|parent| parent.typed::<SourceFileNode>())
                .is_none()
                || parent.child_count() != 1)
        {
            return None;
        }
        let mut cursor = node.walk();
        if !cursor.goto_first_child() {
            return None;
        }
        let mut structure = None;
        let mut recovery = None;
        loop {
            let child = same_tree(wrapper, cursor.node())?;
            RecoveryTail::observe(&mut recovery, wrapper, child, &cursor);
            // Local recovery still belongs to the backstop. Extra nodes are
            // grammar-owned trivia.
            let native = child.node();
            if !(native.is_error() || native.is_missing() || native.is_extra()) {
                if is_document_child(child) {
                    structure = Some(child);
                } else {
                    structure?;
                    // A missing final line ending can flatten the complete
                    // terminal tier. Observe recovery while its shape consumes
                    // the remaining siblings.
                    let remaining = std::iter::from_fn(|| {
                        if !cursor.goto_next_sibling() {
                            return None;
                        }
                        let child = same_tree(wrapper, cursor.node())?;
                        RecoveryTail::observe(&mut recovery, wrapper, child, &cursor);
                        Some(child)
                    });
                    return crate::parser::terminal_main_tier::is_flattened_terminal(
                        child, remaining, source,
                    )
                    .then_some(DocumentRecoveryWrapper { source, recovery });
                }
            }
            if !cursor.goto_next_sibling() {
                return structure.map(|_| DocumentRecoveryWrapper { source, recovery });
            }
        }
    }
}

fn is_document_child(child: LanguageNode<'_>) -> bool {
    use crate::generated_views::{
        BeginHeaderNode, EndHeaderNode, FullDocumentNode, HeaderChoice, LineNode, MainTierNode,
        PreBeginHeaderChoice, Utf8HeaderNode, UtteranceNode,
    };
    child.typed::<FullDocumentNode>().is_some()
        || child.typed::<LineNode>().is_some()
        || child.typed::<MainTierNode>().is_some()
        || child.typed::<UtteranceNode>().is_some()
        || child.typed::<HeaderChoice>().is_some()
        || child.typed::<PreBeginHeaderChoice>().is_some()
        || child.typed::<Utf8HeaderNode>().is_some()
        || child.typed::<BeginHeaderNode>().is_some()
        || child.typed::<EndHeaderNode>().is_some()
}

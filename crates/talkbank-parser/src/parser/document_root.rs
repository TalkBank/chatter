//! One classification owns document lowering and whole-input diagnostics.
//!
//! Tree-sitter can place recovery siblings before or after a complete document.
//! Selecting the first source child loses a later document; examining only the
//! selected document loses errors outside it. Keep both scopes in one owner.

use crate::generated_views::{
    AsRawNode, ErrorSource, FullDocumentNode, ParsedSource, Placement, Recovery, SourceBound,
    SourceFileNode, SourceSelectedMember, SourceSlice, Verdict, full_document, source_file,
};
use crate::node_types::SOURCE_FILE;
use crate::parser::tree_parsing::parser_helpers::error_checking::RecoverySubtree;
use crate::parser::typed_cst::CstFailure;

use tree_sitter::{Node, TreeCursor};

/// The document position and its complete syntax-error scope, classified once.
///
/// Private fields prevent combining a document with an unrelated syntax root.
/// Construct through [`Self::classify`]; use [`Self::node`] for document-local
/// traversal and the consuming part visitor for lowering.
#[derive(Debug)]
pub struct DocumentRoot<'tree> {
    /// The whole syntax tree's root, with the text it was parsed from.
    syntax_root: SourceSlice<'tree, 'tree>,
    document: DocumentShape<'tree>,
}

// This short-lived classification is built once and consumed immediately.
// Boxing the recovered carrier would add a per-document allocation to avoid
// moving it once; it is not stored in a collection.
#[allow(clippy::large_enum_variant)]
#[derive(Debug)]
enum DocumentShape<'tree> {
    Complete {
        document: SourceBound<'tree, 'tree, FullDocumentNode<'tree>>,
        /// The admitted source-file parent when it has other children.
        siblings: Option<source_file::SourceView<'tree, 'tree>>,
    },
    Recovered {
        error: ErrorSource<'tree, 'tree>,
    },
    NotADocument {
        node: SourceSlice<'tree, 'tree>,
    },
}

/// A source-ordered part of the classified root. Recovery nodes are siblings
/// of the selected document from the same immutable producer, not arbitrary
/// nodes supplied alongside a separately selected document.
#[allow(clippy::large_enum_variant)] // Borrowed generated carrier; keep root iteration allocation-free.
pub(crate) enum DocumentPart<'tree> {
    Document(full_document::SourceView<'tree, 'tree>),
    Recovered(full_document::RecoveredView<'tree, 'tree>),
    Recovery(SourceSlice<'tree, 'tree>),
}

impl<'tree> DocumentRoot<'tree> {
    /// Locate a complete document even when recovery precedes it.
    ///
    /// The source grammar selects one document or fragment. A complete
    /// document takes precedence over a recovery sibling; otherwise preserve
    /// the existing recovery classification at the document position. Every
    /// path retains the original syntax root for whole-input diagnostics.
    pub fn classify(
        parsed: &'tree ParsedSource<'tree>,
        cursor: &mut TreeCursor<'tree>,
    ) -> Result<Self, CstFailure> {
        Self::classify_root(parsed.root()?, cursor)
    }

    /// Classify from the root of any produced tree, bound to its own text.
    pub(crate) fn classify_root(
        syntax_root: SourceSlice<'tree, 'tree>,
        cursor: &mut TreeCursor<'tree>,
    ) -> Result<Self, CstFailure> {
        let document = if let Some(file) = syntax_root.typed::<SourceFileNode>() {
            let view = source_file::SourceView::of(file, cursor)?;
            match view.body() {
                source_file::Choice0::Alternative0(SourceSelectedMember::Present(document)) => {
                    let document = document
                        .typed::<FullDocumentNode>()
                        .ok_or(CstFailure::DeterministicRuleMismatch { rule: SOURCE_FILE })?;
                    let siblings = (view.walk().children().len() > 1).then_some(view);
                    DocumentShape::Complete { document, siblings }
                }
                source_file::Choice0::Alternative0(SourceSelectedMember::Missing(_))
                | source_file::Choice0::Alternative1(_)
                | source_file::Choice0::Alternative2(_)
                | source_file::Choice0::Alternative3(_)
                | source_file::Choice0::Alternative4(_)
                | source_file::Choice0::Alternative5(_)
                | source_file::Choice0::Alternative6(_)
                | source_file::Choice0::Absent => Self::recover(
                    view.walk()
                        .children()
                        .first()
                        .map_or(syntax_root, |(child, _)| *child),
                ),
            }
        } else if let Some(document) = syntax_root.typed::<FullDocumentNode>() {
            DocumentShape::Complete {
                document,
                siblings: None,
            }
        } else {
            Self::recover(syntax_root)
        };
        Ok(Self {
            syntax_root,
            document,
        })
    }

    fn recover(node: SourceSlice<'tree, 'tree>) -> DocumentShape<'tree> {
        match node.error() {
            Some(error) => DocumentShape::Recovered { error },
            None => DocumentShape::NotADocument { node },
        }
    }

    /// The selected native `full_document`, with its retained source admission.
    ///
    /// Recovered and non-document root shapes return `None`. Reading the cached
    /// complete carrier performs no root scan or repeated kind/range admission.
    pub fn full_document(&self) -> Option<SourceBound<'tree, 'tree, FullDocumentNode<'tree>>> {
        match &self.document {
            DocumentShape::Complete { document, .. } => Some(*document),
            DocumentShape::Recovered { .. } | DocumentShape::NotADocument { .. } => None,
        }
    }

    /// The selected document or recovery node for document-local traversal.
    /// This scope deliberately excludes recovery siblings; diagnostics use the
    /// separately retained whole syntax root.
    #[must_use]
    pub fn node(&self) -> Node<'tree> {
        match &self.document {
            DocumentShape::Complete { document, .. } => document.raw_node(),
            DocumentShape::Recovered { error } => error.raw_node(),
            DocumentShape::NotADocument { node } => node.raw_node(),
        }
    }

    /// Classify the complete syntax tree while retaining its source.
    pub(crate) fn syntax_recovery(&self) -> Option<RecoverySubtree<'tree, 'tree>> {
        RecoverySubtree::classify(self.syntax_root.language_node(), self.syntax_root.source())
    }

    /// Whether the document position required structural recovery.
    #[must_use]
    pub fn recovered_at_root(&self) -> bool {
        matches!(self.document, DocumentShape::Recovered { .. })
    }

    /// Consume the classification without discarding outer recovery. The
    /// whole-tree backstop remains responsible for other missing/nested nodes.
    pub(crate) fn for_each_part(
        self,
        cursor: &mut TreeCursor<'tree>,
        mut visit: impl FnMut(DocumentPart<'tree>, &mut TreeCursor<'tree>),
    ) -> Result<(), CstFailure> {
        const RULE: &str = "full_document";
        let (document, siblings) = match self.document {
            DocumentShape::Complete { document, siblings } => (document, siblings),
            DocumentShape::Recovered { error } => {
                let view = full_document::RecoveredView::from_error(error, cursor)?;
                visit(DocumentPart::Recovered(view), cursor);
                return Ok(());
            }
            DocumentShape::NotADocument { .. } => return Ok(()),
        };
        let selected = document.raw_node();
        let view = crate::generated_views::full_document::SourceView::of(document, cursor)
            .map_err(crate::CstFailure::from)?;
        if view.walk().verdict() == Verdict::Disagrees && !selected.has_error() {
            return Err(CstFailure::DeterministicRuleMismatch { rule: RULE });
        }
        let part = DocumentPart::Document(view);
        let Some(parent) = siblings else {
            visit(part, cursor);
            return Ok(());
        };

        let mut pending = Some(part);
        for &(child, placement) in parent.walk().children() {
            if child.raw_node() == selected {
                if let Some(part) = pending.take() {
                    visit(part, cursor);
                }
            } else if let Placement::Listed(Recovery::Error) = placement {
                visit(DocumentPart::Recovery(child), cursor);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::TreeSitterParser;
    use talkbank_model::{ErrorCode, ErrorCollector, Span};

    const DOCUMENT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../corpus/reference/core/basic-conversation.cha"
    ));

    // Test state parser-document-root-state: a real Tree-sitter grammar parses test-owned memory.
    // Native CST recovery, generated lowering and exact diagnostic source positions are the
    // observed effects and cannot be replaced with fabricated model values.

    /// Guards: Recovery siblings preserve canonical speech and exact outer diagnostic ranges.
    /// Kind: contract
    /// Not a type: DocumentRoot retains the original syntax scope through RecoverySubtree.
    ///   Mutations before and after the authored conversation still have to reproduce their
    ///   canonical bytes and at least one located syntax or duplicate-header finding.
    /// State: [parser-document-root-state]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn recovery_siblings_preserve_the_document_and_remain_diagnostic()
    -> Result<(), Box<dyn std::error::Error>> {
        let cases = [
            (
                format!("{DOCUMENT}oops"),
                DOCUMENT.len(),
                DOCUMENT.len() + 4,
                ErrorCode::UnparsableContent,
            ),
            (
                format!("@End\n{DOCUMENT}"),
                0,
                5,
                ErrorCode::UnparsableContent,
            ),
        ];
        let parser = TreeSitterParser::new()?;
        for (input, start, end, expected_code) in cases {
            let errors = ErrorCollector::new();
            let file = parser.parse_chat_file_streaming(&input, &errors);
            // The stray line is kept as an unreadable line, so the
            // model writes the input back, with the line ending every
            // written line gets.
            let written = match input.ends_with('\n') {
                true => input.clone(),
                false => format!("{input}\n"),
            };
            assert!(
                file.reproduces(&written),
                "recovered document for {input:?}"
            );
            let errors = errors.into_vec();
            if input.starts_with("@End\n") {
                assert!(
                    errors
                        .iter()
                        .any(|error| error.code == ErrorCode::DuplicateHeader),
                    "prefix End and final End produce a duplicate-header finding: {errors:?}"
                );
                continue;
            }
            let [error] = errors.as_slice() else {
                return Err(format!("expected one outer recovery finding: {errors:?}").into());
            };
            assert_eq!(error.code, expected_code);
            assert_eq!(error.location.span(), Some(Span::new(start, end)));
        }
        Ok(())
    }

    // Spec boundary: a missing document terminator must not discard speech.
    /// Guards: Truncated canonical source retains speech and locates missing End at EOF.
    /// Kind: contract
    /// Not a type: DocumentRoot retains the canonical document node and syntax root under the
    ///   parser-produced source owner. The E502 specimen with and without final LF must yield
    ///   exactly one validation finding at its actual byte length.
    /// State: [parser-document-root-state]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn truncated_spec_retains_speech_without_final_newline()
    -> Result<(), Box<dyn std::error::Error>> {
        let source = include_str!("../../../../spec/rules/E502/no-end-header.cha");
        let parser = TreeSitterParser::new()?;
        for input in [source, source.trim_end_matches('\n')] {
            let parse = ErrorCollector::new();
            let mut file = parser.parse_chat_file_streaming(input, &parse);
            assert!(file.reproduces(source), "retained document for {input:?}");
            let parse = parse.into_vec();
            assert!(parse.is_empty(), "{parse:?}");
            let errors = ErrorCollector::new();
            file.report(
                talkbank_model::validation::ReportCoverage::complete(),
                &errors,
                talkbank_model::model::TranscriptName::Anonymous,
            );
            let errors = errors.into_vec();
            let [error] = errors.as_slice() else {
                return Err(format!("expected one missing-End finding: {errors:?}").into());
            };
            assert_eq!(error.code, ErrorCode::MissingEndHeader);
            assert_eq!(
                error.location.span().map(|span| span.start()),
                Some(input.len()),
            );
        }
        Ok(())
    }

    /// Guards: Recovered terminal speech rebases all main-tier locations to the caller origin.
    /// Kind: contract
    /// Not a type: DocumentRoot retains the canonical document node and syntax root under the
    ///   parser-produced source owner. The exact E502 source at zero thirty-seven and the last
    ///   representable native origin must retain its real speaker and extent.
    /// State: [parser-document-root-state]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn recovered_terminal_speech_keeps_caller_coordinates() -> Result<(), Box<dyn std::error::Error>>
    {
        use talkbank_model::ChatParser;
        let source =
            include_str!("../../../../spec/rules/E502/no-end-header.cha").trim_end_matches('\n');
        let parser = TreeSitterParser::new()?;
        let speaker = source.find("*CHI").ok_or("spec has no child utterance")?;
        for origin in [0, 37, u32::MAX as usize - source.len()] {
            let errors = ErrorCollector::new();
            let file = ChatParser::parse_chat_file(&parser, source, origin, &errors)
                .into_option()
                .ok_or("no recovered document")?;
            let utterance = file.utterances().next().ok_or("missing retained speech")?;
            assert_eq!(
                utterance.main.location.span(),
                Some(Span::new(origin + speaker, origin + source.len())),
            );
            assert_eq!(
                utterance
                    .main
                    .speaker_location
                    .span()
                    .map(|span| span.start()),
                Some(origin + speaker + 1),
            );
            assert!(errors.into_vec().is_empty());
        }
        Ok(())
    }
}

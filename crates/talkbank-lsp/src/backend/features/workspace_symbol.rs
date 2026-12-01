//! Workspace navigation over source-bound parsed headers and utterances.

use talkbank_model::Line;
use tower_lsp::lsp_types::*;

use crate::backend::diagnostics::DocumentAnalysis;
use crate::backend::utils::protocol_lines;

/// Present only model-owned symbols, using their own source for editor ranges.
/// A recovered analysis can still expose the healthy structures it retained.
pub(crate) fn workspace_symbols_for_document(
    uri: &Url,
    analysis: &DocumentAnalysis,
    query: &str,
) -> Vec<SymbolInformation> {
    let query_lower = query.to_lowercase();
    let document = analysis.source();
    let index = analysis.line_index();
    let shared = analysis.file();
    let file = shared.file();
    file.lines()
        .iter()
        .filter_map(|entry| {
            let span = entry.location().span()?;
            let source = document.get(span.start()..span.end())?;
            let first_line = protocol_lines(source).next()?.text();
            let (name, kind) = match entry {
                Line::Header(_) => {
                    // This is a display label for an already-parsed header, not
                    // an independent classifier for arbitrary @-prefixed text.
                    let label = first_line
                        .split_once('\t')
                        .map_or(first_line, |(label, _)| label);
                    (label.to_owned(), SymbolKind::PROPERTY)
                }
                Line::Utterance(utterance) => (
                    format!("*{}:", utterance.main.speaker),
                    SymbolKind::FUNCTION,
                ),
                // A refused line names nothing.
                Line::Unreadable(_) | Line::Record(_) => return None,
            };
            if !name.to_lowercase().contains(&query_lower) {
                return None;
            }
            #[allow(deprecated)]
            Some(SymbolInformation {
                name,
                kind,
                tags: None,
                deprecated: None,
                location: Location {
                    uri: uri.clone(),
                    range: Range::new(
                        index.offset_to_position(span.start()),
                        index.offset_to_position(span.start() + first_line.len()),
                    ),
                },
                container_name: None,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use talkbank_parser::TreeSitterParser;

    const SOURCE: &str =
        include_str!("../../../../../corpus/reference/core/basic-conversation.cha");

    fn symbols(source: &str, query: &str) -> Vec<SymbolInformation> {
        let uri = Url::parse("file:///reference.cha").unwrap();
        let parser = TreeSitterParser::new().unwrap();
        let analysis = DocumentAnalysis::parse(
            &parser,
            &uri,
            crate::backend::utils::SourceCoordinates::new(Arc::from(source)),
            None,
        );
        workspace_symbols_for_document(&uri, &analysis, query)
    }

    // Test concurrency features-workspace-symbol-isolation: all source snapshots query values and
    // results are independent; no shared editor session or mutable cache is used.

    // Test state features-workspace-symbol-state: each query owns its native document analysis and
    // source-indexed symbol population; no workspace files are opened.

    /// Guards: Workspace symbol identity and ranges survive protocol line-ending changes.
    /// Kind: boundary
    /// Not a type: Workspace symbol projection consumes retained source-bound document indexes and
    ///   compares the query to typed symbol names. Protocol coordinates come from the same analyzed
    ///   source. The actual source rewritten from LF to CRLF and CR must retain the complete
    ///   independently observed symbol list.
    /// State: [features-workspace-symbol-state]
    /// Concurrency: [features-workspace-symbol-isolation]
    #[test]
    fn protocol_line_endings_keep_workspace_symbol_ranges() {
        let expected = symbols(SOURCE, "");
        assert!(!expected.is_empty());
        for ending in ["\r\n", "\r"] {
            assert_eq!(symbols(&SOURCE.replace('\n', ending), ""), expected);
        }
    }

    /// Guards: Workspace symbol search distinguishes header names and speaker turns.
    /// Kind: boundary
    /// Not a type: Workspace symbol projection consumes retained source-bound document indexes and
    ///   compares the query to typed symbol names. Protocol coordinates come from the same analyzed
    ///   source. The actual source must yield thirteen symbols and exactly two CHI-name results
    ///   without matching header payloads.
    /// State: [features-workspace-symbol-state]
    /// Concurrency: [features-workspace-symbol-isolation]
    #[test]
    fn test_workspace_symbols_finds_headers_and_speakers() {
        let all = symbols(SOURCE, "");
        assert_eq!(all.len(), 13); // Nine headers and four utterances.
        let chi_only = symbols(SOURCE, "CHI");
        assert_eq!(chi_only.len(), 2); // Header payloads are not symbol names.
        assert!(chi_only.iter().all(|symbol| symbol.name == "*CHI:"));
    }

    /// Guards: Workspace symbol query matching ignores letter case.
    /// Kind: boundary
    /// Not a type: Workspace symbol projection consumes retained source-bound document indexes and
    ///   compares the query to typed symbol names. Protocol coordinates come from the same analyzed
    ///   source. The actual CHI and chi queries must select equal results from the same source
    ///   index.
    /// State: [features-workspace-symbol-state]
    /// Concurrency: [features-workspace-symbol-isolation]
    #[test]
    fn workspace_symbols_query_is_case_insensitive() {
        assert_eq!(symbols(SOURCE, "CHI"), symbols(SOURCE, "chi"));
    }

    /// Guards: Header and speech symbols retain their respective protocol kinds.
    /// Kind: boundary
    /// Not a type: Workspace symbol projection consumes retained source-bound document indexes and
    ///   compares the query to typed symbol names. Protocol coordinates come from the same analyzed
    ///   source. The actual nine header-name results must be PROPERTY and four speaker-turn results
    ///   must be FUNCTION.
    /// State: [features-workspace-symbol-state]
    /// Concurrency: [features-workspace-symbol-isolation]
    #[test]
    fn workspace_symbols_assigns_correct_kinds() {
        let headers = symbols(SOURCE, "@");
        assert_eq!(headers.len(), 9);
        assert!(
            headers
                .iter()
                .all(|symbol| symbol.kind == SymbolKind::PROPERTY)
        );
        let speakers = symbols(SOURCE, "*");
        assert_eq!(speakers.len(), 4);
        assert!(
            speakers
                .iter()
                .all(|symbol| symbol.kind == SymbolKind::FUNCTION)
        );
    }

    /// Guards: Workspace symbol origins retain exact reference line positions.
    /// Kind: boundary
    /// Not a type: Workspace symbol projection consumes retained source-bound document indexes and
    ///   compares the query to typed symbol names. Protocol coordinates come from the same analyzed
    ///   source. The actual UTF8 Begin first CHI and End names must start at lines zero one eight
    ///   and twelve with column zero.
    /// State: [features-workspace-symbol-state]
    /// Concurrency: [features-workspace-symbol-isolation]
    #[test]
    fn workspace_symbols_line_positions_are_correct() {
        let all = symbols(SOURCE, "");
        for (name, line) in [("@UTF8", 0), ("@Begin", 1), ("*CHI:", 8), ("@End", 12)] {
            let symbol = all.iter().find(|symbol| symbol.name == name).unwrap();
            assert_eq!(symbol.location.range.start, Position::new(line, 0));
        }
    }
}

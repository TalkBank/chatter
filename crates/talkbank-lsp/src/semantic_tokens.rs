//! Semantic tokens provider for syntax highlighting in LSP
//!
//! This module provides LSP semantic tokens that map tree-sitter highlight
//! tokens to LSP token types for syntax highlighting in editors.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#File_Format>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Headers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

use crate::backend::LspBackendError;
use crate::backend::utils::{LineCursor, LineIndex};
use crate::highlight::{HighlightConfig, HighlightedText, TokenType};
use talkbank_model::PhysicalLines;
use tower_lsp::lsp_types::*;

/// Lift a stringly error from the `tree-sitter-highlight` boundary into
/// the typed [`LspBackendError::HighlightFailed`] variant. Kept as a
/// single helper so the wrapping pattern is uniform across the two
/// public entry points on [`SemanticTokensProvider`].
fn lift_highlight_error(reason: String) -> LspBackendError {
    LspBackendError::HighlightFailed { reason }
}

// A single declaration assigns every representable kind its legend position.
// There is no separately authored numeric index or independently sized table.
macro_rules! semantic_legend {
    ($($kind:ident => $wire:expr),+ $(,)?) => {
        enum LegendKind { $($kind),+ }
        impl LegendKind {
            fn legend() -> Vec<SemanticTokenType> { vec![$($wire),+] }
        }
    };
}

semantic_legend! {
    Keyword => SemanticTokenType::KEYWORD,
    Variable => SemanticTokenType::VARIABLE,
    String => SemanticTokenType::STRING,
    Comment => SemanticTokenType::COMMENT,
    Type => SemanticTokenType::TYPE,
    Operator => SemanticTokenType::OPERATOR,
    Number => SemanticTokenType::NUMBER,
    Function => SemanticTokenType::FUNCTION,
    Tag => SemanticTokenType::new("tag"),
    Punctuation => SemanticTokenType::new("punctuation"),
    Error => SemanticTokenType::new("error"),
}

impl From<TokenType> for LegendKind {
    fn from(token: TokenType) -> Self {
        match token {
            TokenType::Keyword | TokenType::KeywordDirective => Self::Keyword,
            TokenType::Variable => Self::Variable,
            TokenType::String | TokenType::StringSpecial => Self::String,
            TokenType::Comment => Self::Comment,
            TokenType::Type | TokenType::TypeBuiltin => Self::Type,
            TokenType::Operator => Self::Operator,
            TokenType::Number => Self::Number,
            TokenType::Function => Self::Function,
            TokenType::Tag => Self::Tag,
            TokenType::Punctuation => Self::Punctuation,
            TokenType::Error => Self::Error,
        }
    }
}

/// Semantic tokens provider
pub struct SemanticTokensProvider {
    config: HighlightConfig,
}

enum TokenSelection {
    Full,
    Overlapping { start: usize, end: usize },
}

impl TokenSelection {
    fn includes(&self, capture: &HighlightedText<'_>) -> bool {
        match *self {
            Self::Full => true,
            Self::Overlapping { start, end } => capture.end() > start && capture.start() < end,
        }
    }
}

/// Encode the ordered capture stream using the geometry of its exact source.
struct TokenEncoder<'index, 'source> {
    index: &'index LineIndex<'source>,
    previous: Option<LineCursor<'source>>,
    tokens: Vec<SemanticToken>,
}

impl TokenEncoder<'_, '_> {
    fn append(&mut self, capture: HighlightedText<'_>) -> Result<(), String> {
        let token_type = LegendKind::from(capture.token_type()) as u32;
        for part in PhysicalLines::new(capture.text()) {
            let text = part.text();
            if text.is_empty() {
                continue;
            }

            let offset = capture.start() + part.start();
            if self
                .previous
                .is_some_and(|previous| offset < previous.offset())
            {
                return Err(format!(
                    "Native highlights are out of order at byte {offset}"
                ));
            }
            let cursor = self
                .previous
                .and_then(|previous| previous.advance_on_line(offset))
                .or_else(|| self.index.exact_cursor(offset))
                .ok_or_else(|| format!("Cannot encode highlight position at byte {offset}"))?;
            let position = cursor.position();
            let previous = self
                .previous
                .map_or_else(Position::default, LineCursor::position);
            let length = u32::try_from(text.encode_utf16().count()).map_err(|_| {
                format!("Highlight length exceeds UTF-16 wire limits at byte {offset}")
            })?;
            self.tokens.push(SemanticToken {
                delta_line: position.line - previous.line,
                delta_start: if position.line == previous.line {
                    position.character - previous.character
                } else {
                    position.character
                },
                length,
                token_type,
                token_modifiers_bitset: 0,
            });
            self.previous = Some(cursor);
        }
        Ok(())
    }
}

impl SemanticTokensProvider {
    /// Create a new semantic tokens provider.
    ///
    /// Builds the `HighlightConfig` so we can expose semantic tokens that match the manual’s documented
    /// token hierarchy via the `tree-sitter` capture sets.
    pub fn new() -> Result<Self, LspBackendError> {
        Ok(Self {
            config: HighlightConfig::new().map_err(lift_highlight_error)?,
        })
    }

    /// Generate semantic tokens for the entire document.
    ///
    /// Converts the offset spans returned by `HighlightConfig` into delta-encoded LSP semantic tokens so
    /// editors receive the full CHAT token stream described in the File Format/Headers/Main Tier sections.
    pub fn semantic_tokens_full(
        &mut self,
        index: &LineIndex<'_>,
    ) -> Result<Vec<SemanticToken>, LspBackendError> {
        self.encode(index, TokenSelection::Full)
    }

    /// Highlight tokens overlapping a byte range, encoded in UTF-16 units.
    ///
    /// Captures may include line endings or span lines. Split them into legal
    /// single-line tokens; clients need not advertise multiline-token support.
    pub fn semantic_tokens_range(
        &mut self,
        index: &LineIndex<'_>,
        start_offset: usize,
        end_offset: usize,
    ) -> Result<Vec<SemanticToken>, LspBackendError> {
        self.encode(
            index,
            TokenSelection::Overlapping {
                start: start_offset,
                end: end_offset,
            },
        )
    }

    fn encode(
        &mut self,
        index: &LineIndex<'_>,
        selection: TokenSelection,
    ) -> Result<Vec<SemanticToken>, LspBackendError> {
        let mut encoder = TokenEncoder {
            index,
            previous: None,
            tokens: Vec::new(),
        };
        self.config
            .walk(index.source(), |capture| {
                if selection.includes(&capture) {
                    encoder.append(capture)?;
                }
                Ok(())
            })
            .map_err(lift_highlight_error)?;
        Ok(encoder.tokens)
    }

    /// Get the semantic token legend for LSP initialization.
    ///
    /// The legend lists the token kinds used in `semantic_tokens_full` so the LSP client can colorize them
    /// consistent with the manual’s semantic layers.
    pub fn legend() -> SemanticTokensLegend {
        SemanticTokensLegend {
            token_types: LegendKind::legend(),
            token_modifiers: vec![],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REFERENCE: &str = include_str!("../../../corpus/reference/core/basic-conversation.cha");

    /// Guards: A range selects whole overlapping native captures and resets the delta origin.
    /// Kind: wire
    /// Not a type: Source-bound captures and cursors preserve provenance. The native query must
    ///   still produce the two actual boundary headers, and the range policy must include a
    ///   header when the request overlaps only one of its bytes.
    /// State: The provider walks real grammar captures over the embedded reference transcript.
    /// Concurrency: The provider and its immutable index are local to this test.
    #[test]
    fn semantic_token_ranges_select_complete_boundary_headers() {
        let mut provider = SemanticTokensProvider::new().expect("native highlight configuration");
        let index = LineIndex::new(REFERENCE);
        let tail = REFERENCE.rfind("@End").expect("final header");
        for (start, end, line, length) in [(1, 2, 0, 5), (tail + 1, tail + 2, 12, 4)] {
            assert_eq!(
                provider
                    .semantic_tokens_range(&index, start, end)
                    .expect("selected tokens"),
                [SemanticToken {
                    delta_line: line,
                    delta_start: 0,
                    length,
                    token_type: LegendKind::Keyword as u32,
                    token_modifiers_bitset: 0,
                }],
            );
        }
        let end = REFERENCE.len();
        assert!(
            provider
                .semantic_tokens_range(&index, end, end + 1)
                .expect("EOF range")
                .is_empty()
        );
    }

    /// Guards: The ordered legend and each lexical-to-protocol category preserve their published
    ///   wire meaning.
    /// Kind: wire
    /// Not a type: The declaration guarantees that every closed kind has a slot. Its wire names,
    ///   ordering and lexical mappings are independent protocol policy checked against the expected
    ///   labels for all fourteen token types.
    /// State: Pure lexical kinds and the published legend, with no native parser.
    /// Concurrency: none
    #[test]
    fn test_legend_contains_standard_and_custom_types() {
        let legend = SemanticTokensProvider::legend();
        let type_names: Vec<&str> = legend.token_types.iter().map(|t| t.as_str()).collect();
        assert_eq!(
            type_names,
            [
                "keyword",
                "variable",
                "string",
                "comment",
                "type",
                "operator",
                "number",
                "function",
                "tag",
                "punctuation",
                "error"
            ]
        );
        for (token, expected) in [
            (TokenType::Keyword, "keyword"),
            (TokenType::KeywordDirective, "keyword"),
            (TokenType::Variable, "variable"),
            (TokenType::String, "string"),
            (TokenType::StringSpecial, "string"),
            (TokenType::Comment, "comment"),
            (TokenType::Type, "type"),
            (TokenType::TypeBuiltin, "type"),
            (TokenType::Operator, "operator"),
            (TokenType::Number, "number"),
            (TokenType::Function, "function"),
            (TokenType::Tag, "tag"),
            (TokenType::Punctuation, "punctuation"),
            (TokenType::Error, "error"),
        ] {
            assert_eq!(type_names[LegendKind::from(token) as usize], expected);
        }
    }

    /// Guards: Empty source yields an empty native semantic-token population.
    /// Kind: boundary
    /// Not a type: A borrowed UTF-8 source can be empty. The actual native parser and query must
    ///   complete on that input without producing a wire token or a highlight error.
    /// State: A local native provider observes zero source bytes.
    /// Concurrency: The provider and index belong to the test.
    #[test]
    fn test_semantic_tokens_empty_input() {
        let mut provider =
            SemanticTokensProvider::new().expect("linked native highlight configuration");

        let tokens = provider
            .semantic_tokens_full(&LineIndex::new(""))
            .expect("empty input should not error");

        assert!(
            tokens.is_empty(),
            "Empty input should produce no tokens, got {}",
            tokens.len()
        );
    }

    /// Guards: Native deltas reconstruct in-bounds ranges and every authored speaker position.
    /// Kind: wire
    /// Not a type: The retained line cursor guarantees one source and forward movement. The
    ///   real capture stream must still name each speaker at UTF-16 column one and keep every
    ///   encoded range within its physical source line.
    /// State: One native provider visits the embedded multi-speaker transcript; independent
    ///   line and column expectations come from those authored bytes.
    /// Concurrency: The provider, index and emitted results are local to this test.
    #[test]
    fn semantic_tokens_decode_within_source_lines() {
        let mut provider = SemanticTokensProvider::new().expect("native highlight configuration");
        let tokens = provider
            .semantic_tokens_full(&LineIndex::new(REFERENCE))
            .expect("native tokens");
        let lines: Vec<_> = REFERENCE.lines().collect();
        let mut expected_speakers = lines
            .iter()
            .enumerate()
            .filter_map(|(row, line)| line.starts_with('*').then_some(row));
        let mut position = Position::default();
        for token in tokens {
            position = Position::new(
                position.line + token.delta_line,
                if token.delta_line == 0 {
                    position.character + token.delta_start
                } else {
                    token.delta_start
                },
            );
            let row = position.line as usize;
            let line = lines.get(row).expect("token line belongs to source");
            assert!(token.length > 0);
            assert!(
                u64::from(position.character) + u64::from(token.length)
                    <= line.encode_utf16().count() as u64
            );
            if token.token_type == LegendKind::Variable as u32 && line.starts_with('*') {
                assert_eq!(expected_speakers.next(), Some(row));
                assert_eq!(position.character, 1);
                assert_eq!(token.length, 3);
            }
        }
        assert_eq!(
            expected_speakers.next(),
            None,
            "every speaker occurred in the stream"
        );
    }
}

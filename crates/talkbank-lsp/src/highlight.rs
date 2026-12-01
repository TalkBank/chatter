//! Syntax highlighting for CHAT format transcripts.
//!
//! This module turns CHAT text into a flat sequence of typed, byte-offset
//! tokens suitable for colorizing editors and terminal output. It uses
//! `tree-sitter-highlight` and the `tree-sitter-talkbank` grammar to parse the
//! supplied source and apply CHAT capture rules.
//!
//! # Architecture
//!
//! ```text
//! ┌──────────────┐     ┌─────────────────────────┐     ┌──────────────┐
//! │ CHAT source  │────▶│ tree-sitter-highlight   │────▶│ Source-bound │
//! │  (UTF-8)     │     │ + highlights.scm queries │     │ capture walk │
//! └──────────────┘     └─────────────────────────┘     └──────────────┘
//! ```
//!
//! [`HighlightConfig`] encapsulates the tree-sitter language, the
//! `highlights.scm` query file (bundled at compile time via `include_str!`),
//! and a reusable [`Highlighter`] instance. The capture walk borrows each
//! highlighted source segment. [`HighlightConfig::highlight`] collects the
//! segments as byte-offset tokens for standalone callers.
//!
//! # Token types
//!
//! Every token is classified into one of the [`TokenType`] variants. The table
//! below shows the mapping from CHAT constructs to token types:
//!
//! | `TokenType`        | CHAT construct                                   | Example              |
//! |--------------------|--------------------------------------------------|----------------------|
//! | `Keyword`          | Structural headers                               | `@UTF8`, `@Begin`    |
//! | `KeywordDirective` | Metadata headers                                 | `@Participants`, `@ID` |
//! | `Variable`         | Speaker codes on main tiers                      | `*CHI:`, `*MOT:`     |
//! | `String`           | Words on the main tier                            | `hello`, `go`        |
//! | `StringSpecial`    | Replacement text `[: ...]` and alternatives       | `[: went]`           |
//! | `Comment`          | Comment tiers, pauses, explanations              | `%com:`, `(.)`, `[= ...]` |
//! | `Tag`              | Events and actions                                | `&=laughs`, `[* ...]` |
//! | `Function`         | Action/coding dependent tiers                    | `%act:`, `%cod:`     |
//! | `Type`             | Structured dependent tier names, morphology words | `%mor:`, `%gra:`     |
//! | `TypeBuiltin`      | Morphological POS tags and features               | `VERB`, `-PAST`      |
//! | `Operator`         | Scoped symbols and postcodes                     | `@s`, `@l`, `[!]`   |
//! | `Number`           | Numeric values and timing bullets                | `12345`, bullet marks |
//! | `Punctuation`      | Utterance terminators and delimiters             | `.`, `?`, `!`        |
//! | `Error`            | Error annotations and error tiers                | `[* s:r]`, `%err:`   |
//!
//! # LSP integration
//!
//! The [`SemanticTokensProvider`](crate::semantic_tokens::SemanticTokensProvider) converts
//! borrowed source segments directly into delta-encoded LSP semantic tokens. The LSP
//! legend maps each [`TokenType`] to a standard (or custom) LSP
//! `SemanticTokenType`, so VS Code and other editors receive syntax colors that
//! are consistent with the CHAT manual's lexical categories.
//!
//! # Examples
//!
//! Highlight a minimal CHAT transcript and inspect the resulting tokens:
//!
//! ```
//! use talkbank_lsp::highlight::{HighlightConfig, TokenType};
//!
//! let mut config = HighlightConfig::new().expect("grammar loaded");
//!
//! let chat = "@UTF8\n@Begin\n*CHI:\thello .\n@End\n";
//! let tokens = config.highlight(chat).expect("highlight succeeded");
//!
//! // The first token covers the @UTF8 header keyword.
//! assert_eq!(tokens[0].token_type, TokenType::Keyword);
//! assert!(chat[tokens[0].start..tokens[0].end].contains("@UTF8"));
//!
//! // Every token carries byte offsets into the original source.
//! for tok in &tokens {
//!     let text = &chat[tok.start..tok.end];
//!     println!("{:?}  {:>3}..{:<3}  {:?}", tok.token_type, tok.start, tok.end, text);
//! }
//! ```
//!
//! # Module map
//!
//! This module exports three public items:
//!
//! - [`TokenType`] -- enum of highlight classifications
//! - [`HighlightToken`] -- a typed span `(start, end, token_type)`
//! - [`HighlightConfig`] -- grammar + query wrapper with [`highlight()`](HighlightConfig::highlight)
//!
//! The `queries/highlights.scm` file (included at compile time) contains the
//! tree-sitter capture patterns that drive classification. It covers headers,
//! main tier words, dependent tiers, morphology elements, grammar relations,
//! terminators, and overlap markers.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#Headers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

use tree_sitter_highlight::{HighlightConfiguration, HighlightEvent, Highlighter};

/// Token types that map to both LSP and GUI themes and align to CHAT constructs.
///
/// Each variant represents a high-level CHAT concept the manual highlights: headers (`Keyword`/`KeywordDirective`),
/// utterance words (`String`), actions/events, terminators, and errors. This label set feeds both the LSP semantic
/// legend and GUI theming so editors highlight the same structures described in the CHAT manual.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TokenType {
    /// Keywords: @UTF8, @Begin, @End
    Keyword,
    /// Header directives: @Participants, @ID, etc.
    KeywordDirective,
    /// Speaker codes
    Variable,
    /// Words in main tier
    String,
    /// Replacement text
    StringSpecial,
    /// Comments and pauses
    Comment,
    /// Events [* ...]
    Tag,
    /// Actions &=...
    Function,
    /// Tier names (%mor, %gra)
    Type,
    /// Mor categories (det, n, v)
    TypeBuiltin,
    /// Scoped symbols @s, @l
    Operator,
    /// Numbers
    Number,
    /// Terminators
    Punctuation,
    /// Error annotations
    Error,
}

/// Highlight token with start/end offsets and a typed classification.
///
/// Standalone consumers can retain these offsets and render the source with
/// the same lexical categories used by the editor's native capture walk.
#[derive(Debug, Clone)]
pub struct HighlightToken {
    /// Start byte offset
    pub start: usize,
    /// End byte offset
    pub end: usize,
    /// Token type
    pub token_type: TokenType,
}

/// One native capture checked and borrowed from the exact input to the walk.
pub(crate) struct HighlightedText<'source> {
    start: usize,
    text: &'source str,
    token_type: TokenType,
}

impl<'source> HighlightedText<'source> {
    pub(crate) fn start(&self) -> usize {
        self.start
    }

    pub(crate) fn end(&self) -> usize {
        self.start + self.text.len()
    }

    pub(crate) fn text(&self) -> &'source str {
        self.text
    }

    pub(crate) fn token_type(&self) -> TokenType {
        self.token_type
    }
}

/// Highlight configuration that loads tree-sitter queries and exposes semantic tokens.
///
/// This struct wraps the `HighlightConfiguration` for the CHAT grammar so the CLI consistently
/// produces the same capture names referenced in the manual’s syntax sections. It also holds the
/// `Highlighter` instance required by both the LSP and GUI.
pub struct HighlightConfig {
    config: HighlightConfiguration,
    highlighter: Highlighter,
}

impl HighlightConfig {
    /// Create a new highlight configuration for CHAT syntax highlighting.
    ///
    /// Loads the `tree-sitter-talkbank` language and the `queries/highlights.scm` captures so the
    /// resulting highlight set mirrors the categories discussed in the manual (headers, tiers, events).
    pub fn new() -> Result<Self, String> {
        // Load tree-sitter-talkbank language
        let language = tree_sitter_talkbank::LANGUAGE.into();

        // Load highlights.scm from the grammar repository
        let highlights_query = include_str!("../queries/highlights.scm");

        let mut config = HighlightConfiguration::new(
            language,
            "talkbank",
            highlights_query,
            "", // no injections
            "", // no locals
        )
        .map_err(|e| format!("Failed to load highlight config: {:?}", e))?;

        // Map capture names to indices (must match order in highlights.scm)
        config.configure(&[
            "keyword",
            "keyword.directive",
            "variable.builtin",
            "string",
            "string.special",
            "comment",
            "comment.block",
            "tag",
            "function",
            "function.method",
            "type",
            "type.builtin",
            "type.qualifier",
            "operator",
            "number",
            "punctuation.special",
            "punctuation.delimiter",
            "punctuation.bracket",
            "string.delimiter",
            "error",
            "constant",
            "constant.language",
            "attribute",
            "keyword.control",
        ]);

        Ok(Self {
            config,
            highlighter: Highlighter::new(),
        })
    }

    /// Highlight CHAT text and return the resulting tokens.
    ///
    /// Walks the capture stream produced by tree-sitter-highlight, maps capture indices to `TokenType`,
    /// and tracks the active capture stack so the result mirrors the concrete syntax the CHAT manual
    /// describes (keywords, headers, events, overlapped tokens, etc.).
    ///
    /// # Arguments
    /// * `text` - The CHAT format text to highlight
    ///
    /// # Returns
    /// Vector of highlight tokens with positions and types
    pub fn highlight(&mut self, text: &str) -> Result<Vec<HighlightToken>, String> {
        let mut tokens = Vec::new();
        self.walk(text, |capture| {
            tokens.push(HighlightToken {
                start: capture.start(),
                end: capture.end(),
                token_type: capture.token_type(),
            });
            Ok(())
        })?;
        Ok(tokens)
    }

    /// Deliver each admitted source segment while consuming the native events.
    pub(crate) fn walk<'source>(
        &mut self,
        source: &'source str,
        mut visit: impl FnMut(HighlightedText<'source>) -> Result<(), String>,
    ) -> Result<(), String> {
        let highlights = self
            .highlighter
            .highlight(&self.config, source.as_bytes(), None, None, |_| None)
            .map_err(|e| format!("Highlight failed: {:?}", e))?;

        let mut highlight_stack: Vec<TokenType> = Vec::new();

        for event in highlights {
            match event.map_err(|e| format!("Event error: {:?}", e))? {
                HighlightEvent::Source { start, end } => {
                    if let Some(&token_type) = highlight_stack.last() {
                        let text = source.get(start..end).ok_or_else(|| {
                            format!("Native highlight has invalid source range {start}..{end}")
                        })?;
                        visit(HighlightedText {
                            start,
                            text,
                            token_type,
                        })?;
                    }
                }

                HighlightEvent::HighlightStart(capture) => {
                    let token_type = Self::capture_to_token_type(capture.0);
                    highlight_stack.push(token_type);
                }

                HighlightEvent::HighlightEnd => {
                    highlight_stack.pop();
                }
            }
        }

        Ok(())
    }

    /// Map a tree-sitter capture index to the `TokenType` that tracks CHAT syntax categories.
    ///
    /// The capture order matches the categories described in `queries/highlights.scm` (keywords, directives,
    /// words, punctuation, errors), so this translation maps them to the enum used by both GUI and LSP.
    fn capture_to_token_type(capture: usize) -> TokenType {
        match capture {
            0 => TokenType::Keyword,
            1 => TokenType::KeywordDirective,
            2 => TokenType::Variable,
            3 => TokenType::String,
            4 => TokenType::StringSpecial,
            5 | 6 => TokenType::Comment, // comment, comment.block
            7 => TokenType::Tag,
            8 | 9 => TokenType::Function, // function, function.method
            10 => TokenType::Type,
            11 | 12 => TokenType::TypeBuiltin, // type.builtin, type.qualifier
            13 => TokenType::Operator,
            14 => TokenType::Number,
            15..=18 => TokenType::Punctuation, // punctuation variants
            19 => TokenType::Error,
            20 | 21 => TokenType::String, // constant variants
            22 => TokenType::Operator,    // attribute
            23 => TokenType::Keyword,     // keyword.control
            _ => TokenType::String,       // fallback
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tests basic highlighting.
    /// Guards: The linked CHAT query set emits multiple actual highlight categories.
    /// Kind: boundary
    /// Not a type: HighlightConfig admits the actual native query set and retains its reusable
    ///   highlighter. Capture events produce typed lexical categories over exact source byte spans.
    ///   The supplied UTF8 Begin CHI hello End source must produce nonempty captures with more than
    ///   one token kind.
    /// State: The contract owns one real Tree-sitter highlighter and query configuration because
    ///   native capture behavior is observed.
    /// Concurrency: The highlighter and input buffer are local mutable owners with no shared
    ///   configuration or storage.
    #[test]
    fn test_basic_highlighting() -> Result<(), String> {
        let mut config = HighlightConfig::new()
            .map_err(|err| format!("Failed to create HighlightConfig: {err}"))?;

        let text = "@UTF8\n@Begin\n*CHI:\thello .\n@End\n";
        let tokens = config
            .highlight(text)
            .map_err(|err| format!("Failed to highlight text: {err}"))?;

        // Should have some tokens
        assert!(!tokens.is_empty(), "No tokens generated");

        // Check that we have different token types
        let mut token_types = std::collections::HashSet::new();
        for token in &tokens {
            token_types.insert(token.token_type);
        }

        assert!(token_types.len() > 1, "Should have multiple token types");
        Ok(())
    }
}

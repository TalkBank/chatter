//! Parser object construction and initialization errors.
//!
//! CHAT reference anchors:
//! - <https://talkbank.org/0info/manuals/CHAT.html#File_Format>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Headers>

use crate::generated_views::{Grammar, GrammarError, GrammarParser};
use std::cell::RefCell;
use thiserror::Error;
use tracing::debug;

/// Tree-sitter based CHAT parser.
///
/// Create one per entry point and reuse it for all parsing in that scope.
/// Pass `&TreeSitterParser` to functions that need parsing, do not create
/// a new parser per file or per word.
///
/// The parser is `Send` but not `Sync` (it uses a `RefCell` internally). For
/// multi-threaded work, make one parser per thread with [`Self::another`],
/// which shares this parser's grammar admission, and move it in.
pub struct TreeSitterParser {
    /// The grammar's own parser: made only by admitting the linked CHAT
    /// language, so every tree it produces carries that admission.
    pub(crate) parser: RefCell<GrammarParser>,
}

/// Errors that can occur when initializing the tree-sitter parser.
#[derive(Debug, Error)]
pub enum ParserInitError {
    /// The linked tree-sitter-talkbank language is not the grammar the
    /// generated views were written for, or this Tree-sitter build cannot
    /// parse with it.
    #[error("Failed to admit the tree-sitter-talkbank grammar: {0}")]
    Grammar(#[from] GrammarError),
}

impl TreeSitterParser {
    /// Create a new `TreeSitterParser` by admitting the tree-sitter-talkbank
    /// grammar against the generated views.
    ///
    /// Admission compares the linked language's node kinds with the generated
    /// catalogue, binds each to its kind number and configures the native
    /// parser. The resulting parser can then be used for all CHAT parsing
    /// operations (files, utterances, tiers, words).
    ///
    /// # Errors
    ///
    /// Returns [`ParserInitError::Grammar`] if the linked language differs
    /// from the grammar the views were generated for, or its ABI version is
    /// outside the range the tree-sitter runtime reads.
    ///
    /// In practice this cannot fail: the bundled `tree-sitter-talkbank`
    /// grammar, the generated views and the `tree-sitter` runtime are
    /// compiled together and version-locked by Cargo. The fallible signature
    /// exists because the runtime reports the check's result; treating
    /// construction as infallible at an application boundary (an `expect` in
    /// `main`-adjacent setup code) is reasonable.
    ///
    /// Direct construction is appropriate when you need a long-lived parser
    /// instance (e.g., per-worker-thread in batch processing, LSP backend).
    #[tracing::instrument(name = "TreeSitterParser::new")]
    pub fn new() -> Result<Self, ParserInitError> {
        debug!("Creating TreeSitterParser");
        let (_, parser) = Grammar::admit(&tree_sitter_talkbank::LANGUAGE.into())?;
        debug!("TreeSitterParser created successfully");
        Ok(Self {
            parser: RefCell::new(parser),
        })
    }

    /// Another parser of this parser's grammar admission, for a caller that
    /// parses on several threads: make one per thread and move it in. The
    /// kind bindings are shared, not computed again.
    ///
    /// # Errors
    ///
    /// Returns [`ParserInitError::Grammar`] if the native parser will not
    /// take the language this parser already parses with, which is not
    /// expected: the signature is fallible because Tree-sitter's is.
    pub fn another(&self) -> Result<Self, ParserInitError> {
        Ok(Self {
            parser: RefCell::new(self.parser.borrow().another()?),
        })
    }
}

/// One admission of the CHAT grammar for a pool of threads.
///
/// Shared by reference across the pool; each thread asks it for its own
/// [`TreeSitterParser`], so the grammar is admitted once however many
/// threads parse. The lock is held only while a parser is made.
pub struct ParserSeed {
    /// The parser admission returned: every other parser is made from it.
    seed: std::sync::Mutex<GrammarParser>,
}

impl ParserSeed {
    /// Admit the linked CHAT grammar once.
    ///
    /// # Errors
    ///
    /// As [`TreeSitterParser::new`].
    pub fn new() -> Result<Self, ParserInitError> {
        let (_, parser) = Grammar::admit(&tree_sitter_talkbank::LANGUAGE.into())?;
        Ok(Self {
            seed: std::sync::Mutex::new(parser),
        })
    }

    /// A parser of this admission, for the calling thread to own.
    ///
    /// # Errors
    ///
    /// As [`TreeSitterParser::another`].
    pub fn parser(&self) -> Result<TreeSitterParser, ParserInitError> {
        // Making a parser only reads the seed, so a panic elsewhere while
        // the lock was held left nothing half-done.
        let seed = self
            .seed
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Ok(TreeSitterParser {
            parser: RefCell::new(seed.another()?),
        })
    }
}

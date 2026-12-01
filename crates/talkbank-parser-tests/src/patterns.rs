//! What one CHAT text exercises, in the terms coverage is decided in.
//!
//! A *pattern* is something an example can witness and another cannot:
//!
//! - a grammar pair: a named Tree-sitter node written directly inside
//!   another (`group` inside `main_tier`), the granularity at which parser
//!   defects have lived (see [`crate::construct_coverage`]);
//! - a diagnostic code that validating the text reports.
//!
//! [`PatternReader::read`] is the one definition. The example-file
//! specification's redundancy check measures examples with it, and the
//! one-time corpus bootstrap measured the production corpora with the same
//! reader, so "a pattern no example covers" means the same thing on both
//! sides.

use std::collections::BTreeSet;

use talkbank_model::model::TranscriptName;
use talkbank_model::{CompletedDiagnostics, ErrorCode, ErrorCollector, RuleSelection};
use talkbank_parser::TreeSitterParser;

use crate::test_error::TestError;

/// One thing a CHAT text exercises.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Pattern {
    /// A named grammar node written directly inside another.
    Pair {
        /// The enclosing node's kind.
        parent: String,
        /// The enclosed node's kind.
        child: String,
    },
    /// A diagnostic code that validating the text reports.
    Code(ErrorCode),
}

impl std::fmt::Display for Pattern {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Pair { parent, child } => write!(f, "{parent} > {child}"),
            Self::Code(code) => write!(f, "{code}"),
        }
    }
}

/// Whether the text is valid CHAT: no diagnostic of severity error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Validity {
    /// No error; warnings allowed.
    Valid,
    /// At least one error.
    Invalid,
}

/// The patterns one text exercises, and whether it is valid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Patterns {
    /// Every pattern, once.
    pub patterns: BTreeSet<Pattern>,
    /// Whether the text is valid.
    pub validity: Validity,
}

/// Reads texts into [`Patterns`]. Holds its parsers so a caller reading many
/// texts on one thread builds them once.
pub struct PatternReader {
    language: tree_sitter::Language,
    chat: TreeSitterParser,
}

impl PatternReader {
    /// Both parsers, ready to read.
    pub fn new() -> Result<Self, TestError> {
        let language: tree_sitter::Language = tree_sitter_talkbank::LANGUAGE.into();
        let chat =
            TreeSitterParser::new().map_err(|error| TestError::ParserInit(error.to_string()))?;
        Ok(Self { language, chat })
    }

    /// The patterns `source` exercises, validated as the file `name` (rules
    /// such as E531 compare the transcript with its own file name), under the
    /// default rules `chatter validate` runs.
    pub fn read(&mut self, source: &str, name: TranscriptName<'_>) -> Result<Patterns, TestError> {
        let tree = self
            .chat
            .parse_source(source)
            .map_err(|_| TestError::Failure("the grammar returned no tree".to_owned()))?;
        // Kind IDs while walking (no allocation per node), names once per
        // distinct pair.
        let mut ids = BTreeSet::new();
        pairs(tree.root_node().node(), &mut ids);
        let mut patterns = BTreeSet::new();
        for (parent, child) in ids {
            patterns.insert(Pattern::Pair {
                parent: self.kind_name(parent)?.to_owned(),
                child: self.kind_name(child)?.to_owned(),
            });
        }

        let parsed = ErrorCollector::new();
        let document = self.chat.parse_chat_file_streaming(source, &parsed);
        let parsed = CompletedDiagnostics::admit(parsed.into_vec())
            .map_err(|failure| TestError::Failure(failure.to_string()))?;
        let model = document
            .review_with_policy(RuleSelection::new(), name)
            .map_err(|failure| TestError::Failure(failure.to_string()))?;
        let mut validity = Validity::Valid;
        for diagnostic in parsed.diagnostics().iter().chain(model.diagnostics()) {
            patterns.insert(Pattern::Code(diagnostic.code));
            if diagnostic.is_error() {
                validity = Validity::Invalid;
            }
        }
        Ok(Patterns { patterns, validity })
    }

    /// The grammar's name for a node kind; every kind a tree holds has one.
    fn kind_name(&self, id: u16) -> Result<&str, TestError> {
        self.language
            .node_kind_for_id(id)
            .ok_or_else(|| TestError::Failure(format!("node kind {id} has no name in the grammar")))
    }
}

/// Record each named child's kind against its parent's, then descend.
fn pairs(node: tree_sitter::Node<'_>, into: &mut BTreeSet<(u16, u16)>) {
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        into.insert((node.kind_id(), child.kind_id()));
        pairs(child, into);
    }
}

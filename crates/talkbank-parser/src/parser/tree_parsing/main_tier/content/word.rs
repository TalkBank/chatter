//! Parsing for `standalone_word` content items.
//!
//! A word's replacement and annotations are separate items of `contents` since
//! the lenient main-tier grammar; the typed pass attaches them. This module
//! lowers the word alone.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#Words>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Group_Scopes>

use crate::error::ErrorSink;
use crate::generated_views::{SourceBound, StandaloneWordNode};
use talkbank_model::ParseOutcome;
use tree_sitter::TreeCursor;

use super::super::word::convert_word_node;
use super::Lowered;
use super::marker_chain::MarkerSeed;

/// Lower one `standalone_word` to the pass's host item.
pub(crate) fn parse_standalone_word<'tree>(
    typed: SourceBound<'tree, '_, StandaloneWordNode<'tree>>,
    errors: &impl ErrorSink,
    cursor: &mut TreeCursor<'tree>,
) -> ParseOutcome<Lowered> {
    match convert_word_node(typed, errors, cursor) {
        Ok(lowered) => match lowered.into_word() {
            ParseOutcome::Parsed(word) => {
                ParseOutcome::parsed(Lowered::Host(MarkerSeed::Word(Box::new(word))))
            }
            ParseOutcome::Rejected => ParseOutcome::Rejected,
        },
        Err(_reported) => ParseOutcome::Rejected,
    }
}

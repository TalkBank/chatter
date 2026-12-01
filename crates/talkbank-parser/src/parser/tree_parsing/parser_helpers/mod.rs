//! Helper functions for tree-sitter parser
//!
//! This module contains utility functions extracted from the main parser
//! to keep individual files manageable:
//! - `error_checking` - Recursive error checking in parse trees
//! - `error_analysis` - Analysis and classification of ERROR nodes
//! - `node_dispatch` - Node kind dispatch helpers (separators, CA elements)
//! - `cst_assertions` - CST structure validation (REQUIRED for robustness)
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#File_Format>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Headers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

pub(crate) mod cst_assertions;
pub(crate) mod error_analysis;
pub(crate) mod error_checking;
mod header_slots;
pub(crate) mod node_dispatch;

// Re-export commonly used functions
#[allow(unused_imports)]
pub(crate) use cst_assertions::{check_not_missing, extract_utf8_text, find_child_by_kind};
pub(crate) use error_analysis::{analyze_dependent_tier_error_with_context, analyze_error_node};
pub(crate) use error_checking::{
    collect_recovery_nodes, surface_displaced_node, surface_source_displaced,
    surface_view_displaced,
};
pub(crate) use header_slots::{
    Body, ContentReadError, ContentSlot, HeaderSite, read_empty_body, read_view_body,
    read_view_content, unsupported_header_from_node,
};
// The CA helpers dispatch through the GENERATED `from_char` tables. The word
// converter is their caller: until 2026-09-09 it carried its own copies of
// both tables while this file said the helpers had been removed, and the
// module holding them was not even declared, so the generated tables had no
// caller and the hand-written copies had no check.
pub(crate) use node_dispatch::{
    parse_ca_delimiter_node, parse_ca_element_node, parse_pause_node, parse_separator_node,
};

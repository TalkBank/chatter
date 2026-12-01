//! LSP feature implementations.
//!
//! These modules implement individual LSP features (hover, completion, diagnostics,
//! highlights, inlay hints, etc.). They keep feature-specific logic out of the core
//! backend router so testing and documentation can focus on one feature at a time.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#File_Format>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Headers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

mod code_action;
pub mod code_lens;
mod completion;
mod document_link;
mod document_symbol;
mod folding_range;
mod gem_navigation;
mod highlights;
mod hover;
mod inlay_hints;
pub mod linked_editing;
mod on_type_formatting;
pub mod references;
pub mod rename;
mod selection_range;
pub(crate) mod speaker_occurrence;
mod workspace_symbol;

pub(crate) use code_action::{QuickFixScope, prepare_code_actions};
pub(crate) use completion::completion;
pub(crate) use document_link::document_links;
pub(crate) use document_symbol::document_symbol;
pub(crate) use folding_range::folding_range;
pub(crate) use highlights::document_highlights;
pub(crate) use hover::hover;
pub(crate) use inlay_hints::generate_alignment_hints;
pub(crate) use linked_editing::linked_editing_ranges;
pub use on_type_formatting::on_type_formatting;
pub use selection_range::selection_range;
pub(crate) use workspace_symbol::workspace_symbols_for_document;

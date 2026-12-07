//! Module declarations and re-exports for this subsystem.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

mod admission;
mod convert;
mod error;
mod indexed;
mod io;
mod normalize;
mod parse;
mod validated;
pub use admission::{ValidatedParseError, parse_validated_with_parser};
pub use validated::{
    AdmittedSourceChat, DeferredTimingSourceChat, ErrorFreeSourceChat, ParsedSourceChat,
    SourceChat, Standing, parse_error_free_validated, parse_source_with_parser, parse_valid,
};
pub(crate) mod rewrite;

pub use convert::{InternalCause, JsonRefusal, chat_to_json};
pub use error::PipelineError;
pub use indexed::{
    IndexedConstruct, IndexedFreecode, IndexedHeader, IndexedLine, IndexedRetrace,
    IndexedSourceChat, IndexedUtterance, ModelLineIdx, SourceIndexRefusal, TimedBullet,
};
pub use io::parse_file_and_validate;
pub use normalize::{NormalizationSource, normalize_chat};
pub use parse::{
    StreamedChatFile, parse_and_validate, parse_and_validate_named, parse_and_validate_streaming,
    parse_and_validate_streaming_for_path, parse_and_validate_streaming_named,
    parse_and_validate_streaming_with_parser, parse_and_validate_with_parser,
};
pub use rewrite::{DroppedContent, Rewrite};
pub use talkbank_model::SourceText;

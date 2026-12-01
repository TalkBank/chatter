//! Streaming CHAT parse entry points.
//!
//! These APIs keep the same recovery behavior as strict parsing but route diagnostics through an
//! `ErrorSink` so callers can surface errors incrementally.
//!
//! CHAT reference anchors:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Headers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

use crate::error::ErrorSink;
use crate::model::LenientChatFile;
use crate::parser::TreeSitterParser;

impl TreeSitterParser {
    /// Parse a complete CHAT transcript file with streaming error output.
    ///
    /// Errors are reported to the `errors` sink as they're discovered, enabling:
    /// - Early cancellation when user has seen enough errors
    /// - Real-time error display in GUI applications
    /// - Memory-efficient processing of large files
    ///
    /// Unlike `parse_chat_file()`, this method always returns a model (with error recovery),
    /// read-only since it may hold recovered content, and streams errors via
    /// the sink instead of returning them.
    #[tracing::instrument(skip(self, input, errors), fields(input_size = input.len()))]
    pub fn parse_chat_file_streaming(
        &self,
        input: &str,
        errors: &impl ErrorSink,
    ) -> LenientChatFile {
        self.parse_chat_file_with_source(input, errors).0
    }
}

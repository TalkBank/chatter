//! Normalization: parse, validate and write a transcript back canonically
//! (`chatter format`). A transform over a valid file, built on the writers'
//! admission in `validated.rs`.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#File_Format>

use super::error::PipelineError;
use super::rewrite::Rewrite;
use talkbank_model::model::TranscriptName;
use talkbank_model::{NullErrorSink, RuleSelection};

/// Source text together with its transcript identity for normalization.
///
/// Normalization cannot infer whether text came from a named file. Its caller
/// must retain that identity or explicitly choose [`TranscriptName::Anonymous`]
/// for content without a name. No bare-string conversion silently chooses the
/// latter and disables filename-dependent validation.
#[derive(Debug)]
pub struct NormalizationSource<'source> {
    content: &'source str,
    name: TranscriptName<'source>,
}

impl<'source> NormalizationSource<'source> {
    /// Bind source bytes to the identity supplied by their owner.
    ///
    /// For file input, derive `name` from the same path used to read `content`
    /// with [`TranscriptName::for_path`]. Anonymous text remains an explicit
    /// choice for fragments or unsaved buffers.
    pub fn new(content: &'source str, name: TranscriptName<'source>) -> Self {
        Self { content, name }
    }
}

/// Parse, validate and rewrite CHAT into canonical serialized form.
///
/// Normalization is an edit of the source model (the identity edit: the
/// parsed model is written back canonically) followed by validation, and it
/// writes only a valid result:
/// 1. Parses CHAT content and admits it error-free
/// 2. Aligns and fully validates it under the default rules and the source's
///    own name
/// 3. Serializes the valid transcript, requiring that no source line was lost
///    ([`Rewrite`])
///
/// An invalid transcript is not rewritten: its diagnostics come back as the
/// error, and the caller writes nothing.
///
/// # Arguments
///
/// * `source` - The CHAT content and its explicit transcript identity
///
/// # Returns
///
/// * `Ok(Rewrite)` - Canonical CHAT text of a valid transcript, admitted by
///   the line-presence loss guard
/// * `Err(PipelineError)` - Parse errors, validation errors or content loss
///
/// # Example
///
/// ```no_run
/// use talkbank_transform::{NormalizationSource, normalize_chat};
/// use talkbank_model::model::TranscriptName;
///
/// # fn normalize() -> Result<(), talkbank_transform::PipelineError> {
/// let content = "*CHI:\thello world .";
/// let source = NormalizationSource::new(content, TranscriptName::Anonymous);
/// let _normalized = normalize_chat(source)?;
/// # Ok(())
/// # }
/// ```
///
/// Supplying bare text cannot silently skip filename-dependent validation:
///
/// ```compile_fail
/// use talkbank_transform::normalize_chat;
/// normalize_chat("content without an identity");
/// ```
pub fn normalize_chat(source: NormalizationSource<'_>) -> Result<Rewrite, PipelineError> {
    let parser = talkbank_parser::TreeSitterParser::new()
        .map_err(|e| PipelineError::ParserCreation(format!("{e}")))?;
    let valid = super::validated::parse_error_free_validated(
        &parser,
        source.content,
        RuleSelection::new(),
        source.name,
        &NullErrorSink,
    )?;
    Rewrite::of(&valid, source.content).map_err(PipelineError::DroppedContent)
}

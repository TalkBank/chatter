//! Backend-independent whole-file parse products.
//!
//! A built model and its diagnostics remain together, even after recovery.
//! Neither product variant certifies validity. Both parser backends use this
//! type through the shared `ChatParser` contract.

use super::{ChatParser, ParseOutcome, SourceParseAttempt};
use crate::errors::ParseError;
use crate::model::LenientChatFile;
use crate::{ErrorSink, NullErrorSink};

/// The product of parsing a whole CHAT document.
///
/// There is deliberately no variant meaning "a model was built but you do
/// not get it": every case that built a model hands it back, read-only, along
/// with whatever diagnostics fired while building it. A caller that needs a
/// document free of parse errors (every writer does) admits the product
/// through [`crate::ErrorFreeChatFile::admit`], the one check, rather than
/// the type silently making that call on the caller's behalf.
///
/// Production callers must handle both variants. The fixture-unwrapping
/// extension is available only from the separate parser-test support crate:
///
/// ```compile_fail
/// use talkbank_model::{LenientChatFile, ParseProduct};
/// fn discard_failure(product: ParseProduct) -> LenientChatFile {
///     product.expect_built()
/// }
/// ```
#[derive(Debug, Clone, PartialEq)]
pub enum ParseProduct {
    /// A model was built.
    Built {
        /// The parsed document, read-only: it may hold recovered content.
        /// Admit the product ([`crate::ErrorFreeChatFile::admit`]) to edit it.
        file: LenientChatFile,
        /// Diagnostics collected while building `file`, in emission order.
        /// May be empty (a clean parse) or non-empty: a document that
        /// needed recovery is invalid, and the caller decides what to do
        /// about that, but parsing does not lose the model in the process.
        diagnostics: Vec<ParseError>,
    },
    /// No model could be built at all.
    Unbuildable {
        /// Diagnostics explaining why no model could be built.
        /// [`ParseProduct::parse`] emits an explicit
        /// [`crate::errors::ErrorCode::ParseFailed`] if a backend rejects
        /// without a diagnostic. Direct enum construction does not enforce
        /// a nonempty collection; rejection remains explicit in the variant.
        diagnostics: Vec<ParseError>,
    },
}

impl ParseProduct {
    /// Parse a whole document at origin zero using either backend.
    /// Retain the actual model and every emitted diagnostic. A rejection
    /// without diagnostics is made explicit as `ParseFailed`, never a model.
    pub fn parse(parser: &impl ChatParser, input: &str) -> Self {
        Self::parse_streaming(parser, input, &NullErrorSink)
    }

    /// Parse while forwarding each diagnostic to the caller and retaining it
    /// in the returned product. The sink cannot suppress the retained evidence.
    /// Diagnostics are retained in memory even when the caller discards them.
    pub fn parse_streaming(parser: &impl ChatParser, input: &str, errors: &impl ErrorSink) -> Self {
        let (outcome, diagnostics) =
            SourceParseAttempt::parse_streaming(parser, input, errors).into_report();
        match outcome {
            ParseOutcome::Parsed(file) => Self::Built {
                file: file.into_document(),
                diagnostics,
            },
            ParseOutcome::Rejected => Self::Unbuildable { diagnostics },
        }
    }

    /// `true` for [`ParseProduct::Built`], regardless of whether its
    /// diagnostics are empty.
    #[inline]
    #[must_use]
    pub const fn is_built(&self) -> bool {
        matches!(self, Self::Built { .. })
    }

    /// The diagnostics collected during the parse, regardless of variant.
    #[inline]
    #[must_use]
    pub fn diagnostics(&self) -> &[ParseError] {
        match self {
            Self::Built { diagnostics, .. } | Self::Unbuildable { diagnostics } => diagnostics,
        }
    }

    /// Consume the parse product and release the original diagnostics.
    #[must_use]
    pub fn into_diagnostics(self) -> Vec<ParseError> {
        match self {
            Self::Built { diagnostics, .. } | Self::Unbuildable { diagnostics } => diagnostics,
        }
    }

    /// `true` if any collected diagnostic has [`crate::Severity::Error`].
    ///
    /// A [`ParseProduct::Built`] can still have error-severity diagnostics;
    /// this exists for callers that want to ask "was this clean" without
    /// losing the model in order to ask the question.
    #[inline]
    #[must_use]
    pub fn has_error_diagnostics(&self) -> bool {
        self.diagnostics().iter().any(|d| d.is_error())
    }
}

//! Parser-attempt admission shared by corpus comparison reporters.

use std::path::{Path, PathBuf};

use talkbank_model::{
    ChatParser, CompletedDiagnostics, ErrorCollector, InternalFailure, LenientChatFile,
    ParseOutcome,
};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_re2c::Re2cParser;

/// The only parser results a reporter may classify.
pub(super) enum ComparisonModels<'a> {
    /// Both attempts completed, but the native parser rejected the input.
    NativeRejected,
    /// Both attempts completed with models, including ordinary input recovery.
    Built {
        tree_sitter: &'a LenientChatFile,
        re2c: &'a LenientChatFile,
    },
}

/// Both unsuppressed diagnostic batches have passed internal-failure admission.
pub(super) struct CompletedParserPair {
    tree_sitter: LenientChatFile,
    re2c: ParseOutcome<LenientChatFile>,
}

/// Failed attempts retain their complete diagnostic batch, including input findings.
#[derive(Debug, thiserror::Error)]
enum FailedParsers {
    #[error("Tree-sitter: {0}")]
    TreeSitter(InternalFailure),
    #[error("re2c: {0}")]
    Re2c(InternalFailure),
    #[error("Tree-sitter: {tree_sitter}; re2c: {re2c}")]
    Both {
        tree_sitter: InternalFailure,
        re2c: InternalFailure,
    },
}

/// A producer failure belongs to its selected source, never a data category.
#[derive(Debug, thiserror::Error)]
#[error("parser attempt failed for {}: {failure}", path.display())]
pub(super) struct ParserPairFailure {
    path: PathBuf,
    failure: FailedParsers,
}

impl CompletedParserPair {
    /// Parse and admit both attempts before exposing either model or rejection.
    pub(super) fn parse(
        path: &Path,
        source: &str,
        tree_sitter: &TreeSitterParser,
        re2c: &Re2cParser,
    ) -> Result<Self, ParserPairFailure> {
        let primary_findings = ErrorCollector::new();
        let primary = tree_sitter.parse_chat_file_streaming(source, &primary_findings);
        let native_findings = ErrorCollector::new();
        let native = re2c.parse_chat_file(source, 0, &native_findings);
        Self::admit(path, primary, primary_findings, native, native_findings)
    }

    fn admit(
        path: &Path,
        tree_sitter: LenientChatFile,
        primary_findings: ErrorCollector,
        re2c: ParseOutcome<LenientChatFile>,
        native_findings: ErrorCollector,
    ) -> Result<Self, ParserPairFailure> {
        // Evaluate both complete batches, even if the first contains a fault.
        let primary = CompletedDiagnostics::admit(primary_findings.into_vec());
        let native = CompletedDiagnostics::admit(native_findings.into_vec());
        let failure = match (primary, native) {
            (Ok(_), Ok(_)) => return Ok(Self { tree_sitter, re2c }),
            (Err(failure), Ok(_)) => FailedParsers::TreeSitter(failure),
            (Ok(_), Err(failure)) => FailedParsers::Re2c(failure),
            (Err(tree_sitter), Err(re2c)) => FailedParsers::Both { tree_sitter, re2c },
        };
        Err(ParserPairFailure {
            path: path.to_owned(),
            failure,
        })
    }

    /// Borrow the models admitted by both completed producer batches.
    pub(super) const fn models(&self) -> ComparisonModels<'_> {
        match &self.re2c {
            ParseOutcome::Parsed(re2c) => ComparisonModels::Built {
                tree_sitter: &self.tree_sitter,
                re2c,
            },
            ParseOutcome::Rejected => ComparisonModels::NativeRejected,
        }
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

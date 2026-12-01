//! Shared roundtrip testing logic.
//!
//! The roundtrip test verifies serialization idempotency:
//!   1. Validate original → serialize → text_A
//!   2. Parse text_A → validate → serialize → text_B
//!   3. If text_A == text_B, the roundtrip passes
//!
//! This approach is robust to tier materialization: since both passes go
//! through the same pipeline, any normalization is transparent.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#File_Format>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

use talkbank_model::validation::{FailureOutcome, ValidChatFile};
use talkbank_model::{
    BuiltParseRefusal, ChatWriter, DocumentParser, InternalFailure, NullErrorSink,
    ParseDiagnosticRefusal, SourceParseAttempt, SourceParseRefusal, WriteChat,
};

/// Result of a roundtrip test on a single file.
///
/// Until 2026-09-09 this was `{ passed: bool, failure_reason: Option<String>,
/// diff: Option<String> }`, three fields whose agreement nothing held: a
/// failure without a reason was representable, and the runner invented one
/// ("Roundtrip failed") for it. A failure carries its reason now.
#[derive(Debug)]
pub enum RoundtripResult {
    /// Serialization is idempotent.
    Passed,
    /// It is not, or could not be tried.
    Failed(RoundtripFailure),
}

/// Why a roundtrip failed.
#[derive(Debug)]
pub enum RoundtripFailure {
    /// The first serialization failed parse admission or model validation.
    Reparse {
        /// Findings refer to the serialized text, not the original input.
        diagnostics: Vec<talkbank_model::ParseError>,
    },
    /// The two passes serialized differently.
    Mismatch {
        /// The first few differing lines, from [`build_text_diff`].
        diff: String,
    },
}

impl RoundtripFailure {
    /// The failure as one line for a report.
    #[must_use]
    pub fn reason(&self) -> String {
        match self {
            Self::Reparse { diagnostics } => {
                let mut reason = "Roundtrip reparse rejected the serialized output".to_owned();
                for diagnostic in diagnostics {
                    reason.push('\n');
                    reason.push_str(diagnostic.code.as_str());
                    reason.push_str(": ");
                    reason.push_str(&diagnostic.message);
                }
                reason
            }
            Self::Mismatch { .. } => {
                "Roundtrip mismatch (serialization not idempotent)".to_string()
            }
        }
    }

    /// The text diff, which only a mismatch has.
    #[must_use]
    pub fn diff(&self) -> Option<&str> {
        match self {
            Self::Reparse { .. } => None,
            Self::Mismatch { diff } => Some(diff),
        }
    }
}

/// Run roundtrip test: serialize → re-parse → validate → serialize → compare.
///
/// Takes the validity proof the runner just made, since only a valid
/// transcript is written. The re-parse is validated under the same rules
/// and name before its own serialization: the written form of a valid
/// transcript must itself be valid, so a re-parse that fails validation is a
/// roundtrip failure with its diagnostics.
pub(super) fn run_roundtrip(
    valid: &ValidChatFile,
    parser: &impl DocumentParser,
) -> Result<RoundtripResult, InternalFailure> {
    // Pass 1: serialize the valid transcript
    let serialized_a = valid.to_chat_string();

    let failed = |diagnostics| RoundtripResult::Failed(RoundtripFailure::Reparse { diagnostics });
    let reparsed = match SourceParseAttempt::parse(parser, &serialized_a).admit() {
        Ok(reparsed) => reparsed,
        Err(SourceParseRefusal::Unbuildable(findings)) => {
            return Ok(failed(findings.into_diagnostics()));
        }
        Err(SourceParseRefusal::Internal(failure))
        | Err(SourceParseRefusal::Built(BuiltParseRefusal::Findings {
            findings: ParseDiagnosticRefusal::Internal(failure),
            ..
        })) => return Err(failure),
        Err(SourceParseRefusal::Built(BuiltParseRefusal::Findings {
            findings: ParseDiagnosticRefusal::Errors(errors),
            ..
        })) => return Ok(failed(errors.into_diagnostics())),
        Err(SourceParseRefusal::Built(BuiltParseRefusal::Unreported(refused))) => {
            return Err(refused.into_internal_failure());
        }
    };
    let validated =
        reparsed
            .align()
            .observe_validation(valid.rules(), &NullErrorSink, valid.name());
    let reparsed = match validated.into_validation_result() {
        Ok(reparsed) => reparsed,
        Err(rejected) => {
            let (failure, mut warnings) = rejected.into_validation_failure();
            return match failure.into_outcome() {
                FailureOutcome::Invalid { failure, .. } => {
                    warnings.extend(failure.into_diagnostics());
                    Ok(failed(warnings))
                }
                FailureOutcome::Undetermined(failure) => Err(failure),
            };
        }
    };

    // Successful roundtrips need only equality. Capture full text for a
    // mismatch, when its diff is the output of the operation.
    let mut expected = MatchingSerialization::Remaining(&serialized_a);
    let compared = reparsed
        .write_chat(&mut expected)
        .and_then(|()| expected.finish());
    match compared {
        Ok(()) => Ok(RoundtripResult::Passed),
        Err(SerializationDiverged) => {
            let serialized_b = reparsed.to_chat_string();
            Ok(RoundtripResult::Failed(RoundtripFailure::Mismatch {
                diff: build_text_diff(&serialized_a, &serialized_b),
            }))
        }
    }
}

/// The unwritten suffix of the first serialization. Each successful write
/// advances the comparison by the exact appended UTF-8 bytes.
enum MatchingSerialization<'source> {
    Remaining(&'source str),
    Diverged,
}

struct SerializationDiverged;

impl ChatWriter for MatchingSerialization<'_> {
    type Error = SerializationDiverged;

    fn write_str(&mut self, text: &str) -> Result<(), Self::Error> {
        if let Self::Remaining(remaining) = self
            && let Some(suffix) = remaining.strip_prefix(text)
        {
            *self = Self::Remaining(suffix);
            return Ok(());
        }
        *self = Self::Diverged;
        Err(SerializationDiverged)
    }
}

impl MatchingSerialization<'_> {
    fn finish(self) -> Result<(), SerializationDiverged> {
        match self {
            Self::Remaining("") => Ok(()),
            Self::Remaining(_) | Self::Diverged => Err(SerializationDiverged),
        }
    }
}

/// Build a human-readable text diff showing the first few differences
/// between two strings, line by line.
pub fn build_text_diff(text_a: &str, text_b: &str) -> String {
    let lines_a: Vec<&str> = text_a.lines().collect();
    let lines_b: Vec<&str> = text_b.lines().collect();
    let mut diffs = Vec::new();
    let max_diffs = 5;

    let max_len = lines_a.len().max(lines_b.len());
    for i in 0..max_len {
        // Presence is a fact, not the printable text of a magic sentinel.
        let line_a = lines_a.get(i).copied();
        let line_b = lines_b.get(i).copied();
        if line_a == line_b {
            continue;
        }
        if diffs.len() >= max_diffs {
            diffs.push(format!(
                "  ... and more (total lines: pass1={}, pass2={})",
                lines_a.len(),
                lines_b.len()
            ));
            break;
        }
        diffs.push(format!(
            "  line {}:
    pass1: {}
    pass2: {}",
            i + 1,
            render_line(line_a),
            render_line(line_b)
        ));
    }

    if diffs.is_empty() {
        "no text differences found (possible trailing newline difference)".to_string()
    } else {
        diffs.join("\n")
    }
}

/// Quoted present text cannot be mistaken for the absent-line indicator.
fn render_line(line: Option<&str>) -> String {
    match line {
        Some(text) => format!("{text:?}"),
        None => "<missing>".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::{RoundtripFailure, RoundtripResult, run_roundtrip};
    use talkbank_model::{
        ChatParser, DocumentParser, ErrorCode, ErrorSink, LenientChatFile, ParseError,
        ParseOutcome, Span, model::TranscriptName,
    };
    use talkbank_parser::TreeSitterParser;

    /// The producer built a usable-looking model and also reported damage.
    struct DiagnosedReparse(TreeSitterParser);

    impl DocumentParser for DiagnosedReparse {
        fn parse_document(
            &self,
            source: &str,
            errors: &impl ErrorSink,
        ) -> ParseOutcome<LenientChatFile> {
            let file = ChatParser::parse_chat_file(&self.0, source, 0, errors);
            errors.report(ParseError::at_span(
                ErrorCode::UnparsableUtterance,
                Span::new(0, 1),
                "producer reported a damaged roundtrip",
            ));
            file
        }
    }

    /// Guards: A successfully built reparse with an intrinsic error cannot pass roundtrip.
    /// Kind: boundary
    /// Not a type: SourceParseAttempt retains a producer's model and findings and only admitted
    ///   parses reach alignment. The producer may still build a clean-looking model and report
    ///   an error. This double pairs that report with a reparse of the original authored bytes
    ///   and checks that the roundtrip returns the original finding instead of serializing again.
    /// State: A local parser reads one immutable authored conversation. The double adds one finding
    ///   while producing its model. No cache, files, or subprocesses are used.
    /// Concurrency: All parsers and sinks belong to the invocation.
    #[test]
    fn roundtrip_refuses_built_reparse_with_an_error() {
        let source = include_str!("../../../../corpus/reference/core/basic-conversation.cha");
        let valid =
            crate::parse_valid(source, TranscriptName::Anonymous).expect("authored control");
        let producer = DiagnosedReparse(TreeSitterParser::new().expect("pinned grammar"));
        let result = run_roundtrip(&valid, &producer).expect("ordinary producer finding");
        assert!(matches!(
            result,
            RoundtripResult::Failed(RoundtripFailure::Reparse { diagnostics })
                if matches!(diagnostics.as_slice(), [finding]
                    if finding.code == ErrorCode::UnparsableUtterance
                        && finding.message == "producer reported a damaged roundtrip")
        ));
    }

    struct AlteredReparse(TreeSitterParser);

    impl DocumentParser for AlteredReparse {
        fn parse_document(
            &self,
            source: &str,
            errors: &impl ErrorSink,
        ) -> ParseOutcome<LenientChatFile> {
            let altered = source.replacen("chocolate", "vanilla", 1);
            ChatParser::parse_chat_file(&self.0, &altered, 0, errors)
        }
    }

    /// Guards: A valid reparse whose serialized text changes still yields the exact roundtrip diff.
    /// Kind: boundary
    /// Not a type: Parse and validation proofs admit both output models. MatchingSerialization
    ///   consumes the actual writer chunks; those chunks can still differ. The scripted producer
    ///   changes one word in an authored conversation to another valid word so the runner must
    ///   report which line changed after successful reparse admission.
    /// State: A local native parser and an immutable authored conversation, with a value-only
    ///   producer double. No cache or filesystem operations.
    /// Concurrency: The producer, writer and input are private to this invocation.
    #[test]
    fn a_changed_valid_reparse_still_produces_the_line_diff() {
        let source = include_str!("../../../../corpus/reference/core/basic-conversation.cha");
        let valid =
            crate::parse_valid(source, TranscriptName::Anonymous).expect("authored control");
        let producer = AlteredReparse(TreeSitterParser::new().expect("pinned grammar"));
        let result = run_roundtrip(&valid, &producer).expect("completed reparse");
        assert!(matches!(
            result,
            RoundtripResult::Failed(RoundtripFailure::Mismatch { diff })
                if diff.contains("the chocolate ones !")
                    && diff.contains("the vanilla ones !")
        ));
    }
}

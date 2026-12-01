//! Parse isolated utterances via whole-file recovery plus extraction.
//!
//! CHAT reference anchors:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

use super::TreeSitterParser;
use super::helpers::{FragmentRoot, MINIMAL_CHAT_PREFIX, MINIMAL_CHAT_SUFFIX};
use crate::api::fragment::{ParsedFragment, WrappedFragment, reported};
use crate::error::ErrorCode;
use talkbank_model::{
    ErrorSink, FragmentFindings, ParseOutcome, SingleUtterance, TierFindings,
    UtteranceCardinalityError,
};

/// A complete document keeps its parsed tree. A bare utterance keeps the
/// admitted caller coordinates for assembly of a different envelope.
enum UtteranceInput<'source, 'input> {
    Complete(ParsedFragment<'source, 'input>),
    NeedsWrapper(&'source WrappedFragment<'input>),
}

impl<'source, 'input> UtteranceInput<'source, 'input> {
    fn classify(parsed: ParsedFragment<'source, 'input>) -> Result<Self, crate::CstFailure> {
        let kind = FragmentRoot::inspect(parsed.parsed_source())?;
        if kind.is_some_and(|root| root.is_document()) {
            Ok(Self::Complete(parsed))
        } else {
            Ok(Self::NeedsWrapper(parsed.fragment()))
        }
    }
}

/// Lower one utterance fragment, in input coordinates.
///
/// This path intentionally reuses whole-file recovery so fragment parsing stays
/// aligned with normal utterance construction, including preceding headers and
/// attached dependent tiers. Every diagnostic of that parse reaches `errors`;
/// a recovered utterance is still returned, and the fragment admission
/// (`findings`), which has its error, refuses it.
pub(super) fn lower_utterance<'admission, S: ErrorSink>(
    parser: &TreeSitterParser,
    input: &str,
    findings: &'admission FragmentFindings<'_, S>,
    errors: &impl ErrorSink,
) -> ParseOutcome<SingleUtterance<'admission>> {
    let newline = if input.ends_with('\n') { "" } else { "\n" };
    let ParseOutcome::Parsed(probe) = reported(WrappedFragment::local(&[], input, newline), errors)
    else {
        return ParseOutcome::Rejected;
    };
    let ParseOutcome::Parsed(parsed) = reported(probe.parse(parser), errors) else {
        return ParseOutcome::Rejected;
    };
    let recorder = TierFindings::new(errors);
    let wrapped;
    let input_kind = match UtteranceInput::classify(parsed) {
        Ok(kind) => kind,
        Err(fault) => {
            errors.report(talkbank_model::ParseError::at_span(
                ErrorCode::InternalError,
                talkbank_model::Span::new(0, input.len()),
                fault.to_string(),
            ));
            return ParseOutcome::Rejected;
        }
    };
    let (fragment, file) = match input_kind {
        UtteranceInput::Complete(parsed) => (parsed.fragment(), parsed.lower_file(&recorder)),
        UtteranceInput::NeedsWrapper(probe) => {
            let ParseOutcome::Parsed(admitted) = reported(
                probe.rewrap(
                    &[MINIMAL_CHAT_PREFIX],
                    &format!("{newline}{MINIMAL_CHAT_SUFFIX}"),
                ),
                errors,
            ) else {
                return ParseOutcome::Rejected;
            };
            wrapped = admitted;
            (&wrapped, wrapped.parse_file(parser, &recorder))
        }
    };
    let parse = recorder.finish();
    let refuse = |code: ErrorCode, reason: UtteranceCardinalityError| {
        errors.report(fragment.whole_input_error(code, input, reason.to_string()));
    };
    match file.try_map(|file| findings.single_utterance(file)) {
        Ok(utterance) => reported(fragment.rebase_utterance(utterance), errors),
        // A missing utterance after a reported error is that error's
        // consequence (the recovery kept no main tier): no cascade.
        Err(reason @ UtteranceCardinalityError::Missing) => {
            parse.report_consequence(|| refuse(ErrorCode::MissingMainTier, reason));
            ParseOutcome::Rejected
        }
        // A second utterance is the caller's own defect, whatever the first
        // one's parse reported.
        Err(reason @ UtteranceCardinalityError::Multiple) => {
            refuse(ErrorCode::UnparsableContent, reason);
            ParseOutcome::Rejected
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guards: A complete notrans document cannot fabricate a single utterance.
    /// Kind: contract
    /// Not a type: The input owner carries the source and its tree. The reference
    ///   bytes determine that the admitted document has no turn and must report
    ///   MissingMainTier with the whole caller range.
    /// State: [native-tree-identity]
    /// Concurrency: [native-tree-isolation]
    #[test]
    fn complete_notrans_document_is_not_a_single_utterance() {
        let source = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../corpus/reference/core/headers-media-notrans.cha"
        ));
        let parser = TreeSitterParser::new().expect("grammar");
        let collected = talkbank_model::ErrorCollector::new();
        let outcome = talkbank_model::ChatParser::parse_utterance(&parser, source, 0, &collected);
        assert!(matches!(outcome, ParseOutcome::Rejected), "no utterance");
        let errors = collected.into_vec();
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].code, ErrorCode::MissingMainTier);
        assert_eq!(
            errors[0].location.span().expect("located diagnostic"),
            crate::error::Span::new(0, source.len())
        );
    }
}

//! Shared implementation helpers behind `TreeSitterParser` tier fragment methods.
//!
//! The key mechanism here is the "minimal CHAT wrapper" pattern: synthesize a
//! tiny valid file around one tier, parse it through the full parser pipeline,
//! and then project just the requested tier back out with corrected spans.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#File_Format>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

use super::tier_fragment::{TierFragment, TierProjectionError, TierSuffix};
use crate::api::fragment::{Synthetic, WrappedFragment, reported};
use crate::api::single_item::SingleItem;
use talkbank_model::ParseOutcome;
use talkbank_model::dependent_tier::DependentTier;
use talkbank_model::model::Line;
use talkbank_model::{
    ErrorCode, ErrorSink, FragmentSource, ParseError, SpanShift, TierFindings, TierParse,
};

use crate::parser::TreeSitterParser;
use crate::parser::chat_file_parser::{MINIMAL_CHAT_PREFIX, MINIMAL_CHAT_SUFFIX};

// =========================================================================
// Wrapper Parsing Infrastructure
// =========================================================================

/// Main tier line used in minimal wrappers.
const MAIN_TIER_LINE: &str = "*CHI:\thello .\n";

/// Parse a standard tier or one of its fragment shapes. The shape selects
/// the registry label, any synthetic suffix and the payload it can project.
pub(in crate::api) fn wrapper_parse_tier<Shape: TierFragment>(
    parser: &TreeSitterParser,
    input: &str,
    offset: usize,
    errors: &impl ErrorSink,
) -> ParseOutcome<Shape::Output> {
    let ParseOutcome::Parsed(source) = FragmentSource::admit(input, offset, errors) else {
        return ParseOutcome::rejected();
    };
    // Caller line endings are source evidence too. Supply a wrapper newline
    // only if the original input did not supply one; never shorten the owner's
    // admitted range merely to avoid an artificial blank line. Appended tier
    // text always needs the newline after it.
    let suffix = match Shape::SUFFIX {
        TierSuffix::CallerLineEnding => tier_suffix(source.input()),
        TierSuffix::MorWordTerminator => {
            std::borrow::Cow::Owned(format!(" .\n{MINIMAL_CHAT_SUFFIX}"))
        }
    };

    // Build the minimal CHAT wrapper
    let ParseOutcome::Parsed(fragment) = reported(
        WrappedFragment::new(
            &[
                MINIMAL_CHAT_PREFIX,
                MAIN_TIER_LINE,
                "%",
                Shape::KIND.key(),
                ":\t",
            ],
            source,
            &suffix,
        ),
        errors,
    ) else {
        return ParseOutcome::rejected();
    };

    match CompleteTierFragment::parse(parser, &fragment, errors) {
        ParseOutcome::Parsed(tier) => tier.project(Shape::project, errors),
        ParseOutcome::Rejected => ParseOutcome::Rejected,
    }
}

/// Parse a generic dependent tier (where input includes the header).
///
/// Unlike `wrapper_parse_tier`, this function expects the input to already
/// include the tier header (e.g., `"%mor:\tpro|I v|want ."`).
///
/// Used by `parse_dependent_tier()` for parsing unknown tier types.
pub(crate) fn wrapper_parse_generic_tier(
    parser: &TreeSitterParser,
    input: &str,
    offset: usize,
    errors: &impl ErrorSink,
) -> ParseOutcome<DependentTier> {
    // Preserve the complete original line, including its caller-owned ending.
    let ParseOutcome::Parsed(source) = talkbank_model::FragmentSource::admit(input, offset, errors)
    else {
        return ParseOutcome::rejected();
    };
    let suffix = tier_suffix(source.input());

    // Build wrapper (input already has tier header)
    let ParseOutcome::Parsed(fragment) = reported(
        WrappedFragment::new(&[MINIMAL_CHAT_PREFIX, MAIN_TIER_LINE], source, &suffix),
        errors,
    ) else {
        return ParseOutcome::rejected();
    };

    match CompleteTierFragment::parse(parser, &fragment, errors) {
        ParseOutcome::Parsed(tier) => tier.project(Ok, errors),
        ParseOutcome::Rejected => ParseOutcome::Rejected,
    }
}

/// Do not synthesize a line terminator that the caller already supplied.
/// LF/CRLF bytes stay in the owned input; an actual extra blank line survives.
fn tier_suffix(input: &str) -> std::borrow::Cow<'static, str> {
    if input.ends_with('\n') {
        std::borrow::Cow::Borrowed(MINIMAL_CHAT_SUFFIX)
    } else {
        std::borrow::Cow::Owned(format!("\n{MINIMAL_CHAT_SUFFIX}"))
    }
}

/// The single tier lowered from this wrapper, covering all caller content.
/// Parsing constructs the source/model association; projection cannot replace it.
struct CompleteTierFragment<'fragment, 'input> {
    fragment: &'fragment WrappedFragment<'input>,
    tier: Synthetic<DependentTier>,
    /// Whether the wrapper's parse reported an error. A tier of another kind
    /// than the label selects is then the parser's recovered form of the
    /// damaged tier, already reported, not a fault of the wrapper.
    parse: TierParse,
}

impl<'fragment, 'input> CompleteTierFragment<'fragment, 'input> {
    fn parse(
        parser: &TreeSitterParser,
        fragment: &'fragment WrappedFragment<'input>,
        errors: &impl ErrorSink,
    ) -> ParseOutcome<Self> {
        // `parse_file` translates every diagnostic into the caller's
        // coordinates. Whether a tier lowered past an error reaches the
        // caller is the fragment admission's decision, not this one's, and
        // a warning never refuses it; the recorder only tells a recovered
        // tier of another kind from a wrapper fault (`project`).
        let recorder = TierFindings::new(errors);
        let file = fragment.parse_file(parser, &recorder);
        let parse = recorder.finish();
        // Exactly one tier, located, covering the whole caller input.
        let entry = file.try_map(|file| {
            // An unreadable line is not a tier, so the fragment is refused
            // whether it stands alone or beside one.
            if file.lines().iter().any(Line::is_unreadable) {
                return Err(());
            }
            // Borrowing iteration: `ChatFile` hands out no owned lines, so
            // the one admitted tier is cloned after cardinality is settled.
            let entries = file
                .lines()
                .iter()
                .filter_map(|line| match line {
                    Line::Utterance(utterance) => Some(utterance.tiers().dependent_tiers.iter()),
                    Line::Header(_) | Line::Unreadable(_) | Line::Record(_) => None,
                })
                .flatten();
            SingleItem::admit(entries)
                .map(SingleItem::into_inner)
                .cloned()
                .map_err(drop)
        });
        let Ok(entry) = entry else {
            return Self::refuse(fragment, parse, errors);
        };
        let Some(span) = entry.project(|entry| entry.location().span()).transpose() else {
            return Self::refuse(fragment, parse, errors);
        };
        if fragment.require_complete_labelled_input(span).is_err() {
            return Self::refuse(fragment, parse, errors);
        }
        ParseOutcome::Parsed(Self {
            fragment,
            tier: entry.map(|entry| entry.tier),
            parse,
        })
    }

    /// The refusal points at the caller's whole input, in the caller's
    /// coordinates, through the caller's own sink. A parse that already
    /// reported an error is refused with nothing more: the shape it left is
    /// the recovery's consequence, and a second diagnostic would be a
    /// cascade.
    fn refuse(
        fragment: &WrappedFragment<'_>,
        parse: TierParse,
        errors: &impl ErrorSink,
    ) -> ParseOutcome<Self> {
        parse.report_consequence(|| {
            errors.report(ParseError::at_span(
                ErrorCode::ParseFailed,
                fragment.input_document_span(),
                "Expected exactly one dependent tier covering the complete fragment",
            ));
        });
        ParseOutcome::Rejected
    }

    /// Select the caller-owned payload while it remains synthetic. A wrong
    /// tier kind is an internal wrapper failure; a refused item shape is an
    /// input finding. Only the selected payload undergoes checked rebasing.
    fn project<T: SpanShift>(
        self,
        extractor: impl FnOnce(DependentTier) -> Result<T, TierProjectionError>,
        errors: &impl ErrorSink,
    ) -> ParseOutcome<T> {
        // Select the caller-owned payload before translating. In particular,
        // a lone MOR word never returns its wrapper's companion terminator.
        let selected = self.fragment.project_tier(self.tier).try_map(extractor);
        match selected {
            Ok(value) => match self.fragment.rebase(value) {
                Ok(value) => ParseOutcome::Parsed(value),
                Err(failure) => {
                    errors.report_vec(failure.into_error_vec());
                    ParseOutcome::Rejected
                }
            },
            Err(reason) => {
                // The recovered form of a tier whose error is reported, or a
                // shape a reported recovery left, is that error's consequence.
                self.parse.report_consequence(|| {
                    let (code, message) = match reason {
                        TierProjectionError::WrongKind => (
                            ErrorCode::InternalError,
                            "The tier wrapper lowered a dependent tier of a different kind than its label selects",
                        ),
                        TierProjectionError::InvalidShape(message) => {
                            (ErrorCode::InvalidWordFormat, message)
                        }
                    };
                    errors.report(self.fragment.whole_input_error(
                        code,
                        self.fragment.input(),
                        message,
                    ));
                });
                ParseOutcome::Rejected
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use talkbank_model::ErrorCollector;
    use talkbank_model::model::MorTier;

    /// Guards: One authored trailing LF parses, and a second LF emits E747.
    /// Kind: contract
    /// Not a type: The typed MOR request fixes the label and output. Native
    ///   Tree-sitter still must distinguish a caller's terminator from a real
    ///   blank line when the complete fragment passes through the wrapper.
    /// State: One native parser reads immutable test-owned morphology text.
    /// Concurrency: The parser and diagnostic collectors are test-local.
    #[test]
    fn caller_line_ending_preserves_a_real_blank_line() -> Result<(), String> {
        let parser = TreeSitterParser::new().map_err(|err| err.to_string())?;
        let errors = ErrorCollector::new();
        let admitted =
            wrapper_parse_tier::<MorTier>(&parser, "pro|I v|want n|cookie-PL .\n", 0, &errors)
                .into_option()
                .ok_or_else(|| {
                    format!("expected a complete MOR fragment: {:?}", errors.to_vec())
                })?;
        assert!(errors.is_empty());
        assert_eq!(admitted.items().len(), 3);

        let errors = ErrorCollector::new();
        let refused =
            wrapper_parse_tier::<MorTier>(&parser, "pro|I v|want n|cookie-PL .\n\n", 0, &errors);
        assert!(matches!(refused, ParseOutcome::Rejected));
        assert!(
            errors
                .to_vec()
                .iter()
                .any(|finding| finding.code.as_str() == "E747")
        );
        Ok(())
    }
}

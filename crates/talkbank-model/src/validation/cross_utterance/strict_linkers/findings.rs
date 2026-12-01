//! Source locations and messages for refusals issued by the linker pass.

use crate::{ErrorCode, ParseError};

use super::Turn;
use crate::model::Utterance;

pub(super) enum QuotationRefusal<'a> {
    MissingFollowingSpeaker,
    MissingFollowingQuote,
    Mixed(&'a Utterance),
    MissingPrecedingQuote,
    MissingAttribution,
}

impl QuotationRefusal<'_> {
    pub(super) fn diagnostic(self, turn: Turn<'_>) -> ParseError {
        let location = turn.utterance.main.location;
        let speaker = turn.speaker();
        match self {
            Self::MissingFollowingSpeaker => ParseError::at_location(
                ErrorCode::UnbalancedQuotationCrossUtterance,
                location,
                format!(
                    "Quotation follows terminator (+\"/. ) not followed by any subsequent utterance from same speaker ({speaker})"
                ),
            )
            .with_suggestion(format!(
                "Add at least one utterance by {speaker} starting with +\" to provide the quoted content"
            )),
            Self::MissingFollowingQuote => ParseError::at_location(
                ErrorCode::UnbalancedQuotationCrossUtterance,
                location,
                format!(
                    "Quotation follows terminator (+\"/. ) not followed by quoted utterance (+\") from same speaker ({speaker})"
                ),
            )
            .with_suggestion(format!(
                "Add +\" linker to the next utterance by {speaker} to mark it as quoted speech"
            )),
            Self::Mixed(mixed) => ParseError::at_location(
                ErrorCode::UnbalancedQuotationCrossUtterance,
                mixed.main.location,
                "Mixed quotation patterns - cannot use both +\"/. (quotation follows) and +\". (quotation precedes) in same sequence",
            )
            .with_suggestion("Use normal terminator (., ?, !) for quoted utterances in quotation follows pattern"),
            Self::MissingPrecedingQuote => ParseError::at_location(
                ErrorCode::InvalidContentAnnotationNesting,
                location,
                format!(
                    "Quotation precedes terminator (+\". ) without preceding quoted utterances (+\") from same speaker ({speaker})"
                ),
            )
            .with_suggestion(format!(
                "Add +\" linker to preceding utterance(s) by {speaker} to mark them as quoted speech"
            )),
            Self::MissingAttribution => ParseError::at_location(
                ErrorCode::UnmatchedContentAnnotationEnd,
                location,
                format!(
                    "Quotation precedes pattern missing required terminator (+\". ) from speaker {speaker}"
                ),
            )
            .with_suggestion(format!(
                "End the quotation sequence with +\". terminator in a later utterance by {speaker}"
            )),
        }
    }
}

pub(super) enum SelfCompletionRefusal {
    NoPriorTurn,
    NoPendingInterruption,
}

impl SelfCompletionRefusal {
    pub(super) fn diagnostic(self, turn: Turn<'_>) -> ParseError {
        let speaker = turn.speaker();
        let location = turn.utterance.main.location;
        match self {
            Self::NoPriorTurn => ParseError::at_location(
                ErrorCode::SelfCompletionWithoutEarlierTurn,
                location,
                format!(
                    "Self-completion linker (+,) without any preceding utterance from same speaker ({speaker})"
                ),
            )
            .with_suggestion("Self-completion is used to resume an interrupted utterance; ensure there's a prior interrupted utterance with +/. terminator"),
            Self::NoPendingInterruption => ParseError::at_location(
                ErrorCode::SelfCompletionWithoutInterruption,
                location,
                format!(
                    "Self-completion linker (+,) but preceding same-speaker utterance doesn't end with +/. (interruption terminator) from speaker {speaker}"
                ),
            )
            .with_suggestion("Change the preceding utterance terminator to +/. to mark it as interrupted"),
        }
    }
}

pub(super) enum OtherCompletionRefusal<'a> {
    NoPriorTurn,
    SameSpeaker,
    MissingTrailingOff(&'a str),
}

impl OtherCompletionRefusal<'_> {
    pub(super) fn diagnostic(self, turn: Turn<'_>) -> ParseError {
        let speaker = turn.speaker();
        let location = turn.utterance.main.location;
        match self {
            Self::NoPriorTurn => ParseError::at_location(
                ErrorCode::OtherCompletionWithoutEarlierTurn,
                location,
                "Other-completion linker (++) without any preceding utterance from different speaker",
            )
            .with_suggestion("Other-completion is used to finish another speaker's incomplete thought; ensure there's a prior incomplete utterance with +... terminator from a different speaker"),
            Self::SameSpeaker => ParseError::at_location(
                ErrorCode::OtherCompletionOfSameSpeaker,
                location,
                format!(
                    "Other-completion linker (++) but preceding utterance is from same speaker ({speaker}); use +, for self-completion"
                ),
            )
            .with_suggestion("Change ++ to +, when completing your own interrupted utterance"),
            Self::MissingTrailingOff(previous) => ParseError::at_location(
                ErrorCode::OtherCompletionWithoutTrailingOff,
                location,
                format!(
                    "Other-completion linker (++) but preceding different-speaker utterance (by {previous}) doesn't end with +... (trailing off terminator)"
                ),
            )
            .with_suggestion(format!(
                "Change the preceding utterance by {previous} to end with +... to mark it as trailing off/incomplete"
            )),
        }
    }
}

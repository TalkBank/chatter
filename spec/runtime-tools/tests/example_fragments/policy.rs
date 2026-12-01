//! Fragment invocations carry the effective conversation mode.

use talkbank_model::FragmentSemanticContext;
use talkbank_model::validation::ConversationMode;

#[derive(Clone, Copy, Debug)]
pub(super) enum Invocation {
    Implicit,
    Explicit(ConversationMode),
}

impl Invocation {
    pub(super) const ALL: [Self; 3] = [
        Self::Implicit,
        Self::Explicit(ConversationMode::Standard),
        Self::Explicit(ConversationMode::Ca),
    ];

    /// Whether this invocation states the conversation mode a file declares.
    /// The implicit invocation is the standard mode.
    pub(super) const fn fits(self, mode: ConversationMode) -> bool {
        match (self, mode) {
            (
                Self::Implicit | Self::Explicit(ConversationMode::Standard),
                ConversationMode::Standard,
            )
            | (Self::Explicit(ConversationMode::Ca), ConversationMode::Ca) => true,
            (Self::Implicit | Self::Explicit(ConversationMode::Standard), ConversationMode::Ca)
            | (Self::Explicit(ConversationMode::Ca), ConversationMode::Standard) => false,
        }
    }

    pub(super) const fn context(self) -> Option<FragmentSemanticContext> {
        match self {
            Self::Implicit => None,
            Self::Explicit(mode) => Some(FragmentSemanticContext::for_mode(mode)),
        }
    }
}

/// A source-owned witness makes dropping CA context observable even if both
/// backends make the same mistake. This is separate from peer equality.
#[derive(Clone, Copy, Debug)]
enum WordMeaning {
    Shortening,
    CaOmission,
}

impl WordMeaning {
    fn for_invocation(invocation: Invocation) -> Self {
        match invocation {
            Invocation::Implicit | Invocation::Explicit(ConversationMode::Standard) => {
                Self::Shortening
            }
            Invocation::Explicit(ConversationMode::Ca) => Self::CaOmission,
        }
    }

    fn check(self, word: &talkbank_model::Word) -> Result<(), String> {
        use talkbank_model::{WordCategory, WordContent};
        let shortenings = word
            .content()
            .iter()
            .filter(|item| matches!(item, WordContent::Shortening(_)))
            .count();
        let accepted =
            match self {
                Self::Shortening => word.category().is_none() && shortenings == 1,
                Self::CaOmission => word.category() == Some(&WordCategory::CAOmission)
                    && shortenings == 0
                    && word.content().iter().any(
                        |item| matches!(item, WordContent::Text(text) if text.as_ref() == "maybe"),
                    ),
            };
        if accepted {
            Ok(())
        } else {
            Err(format!("expected {self:?}, observed {word:?}"))
        }
    }
}

/// Guards: Authored parenthetical meaning follows the exact ordinary or CA context
/// Kind: policy
/// Not a type: A fragment invocation carries its effective mode.
///   CleanModel consumes intrinsic completion and ParseWarnings
///   admission before comparison while retaining that evidence. The exact reference token must
///   retain Shortening under ordinary policy and CAOmission under CA policy across both backends
///   origins and all invocations. Real opposite-policy controls pin meaning independently of peer
///   equality.
/// State: [example-deck-inputs]
/// Concurrency: [example-deck-isolation]
#[test]
fn context_invocations_preserve_the_authored_parenthetical_policy() -> Result<(), super::Failure> {
    use super::Placement;
    use super::observation::check_parse;
    use talkbank_model::ChatParser;

    const SOURCE: &str =
        include_str!("../../../../corpus/reference/word-features/ca-omission-combinations.cha");
    // Quote the exact reference word; do not normalize or regenerate its bytes.
    let start = SOURCE
        .find("⌈(maybe)")
        .ok_or("missing parenthetical source witness")?;
    let input = &SOURCE[start..start + "⌈(maybe)".len()];
    let primary = talkbank_parser::TreeSitterParser::new()?;
    let native = talkbank_parser_re2c::Re2cParser::new();
    fn check(
        parser: &impl ChatParser,
        input: &str,
        invocation: Invocation,
        placement: Placement,
    ) -> Result<(), String> {
        let context = invocation.context();
        check_parse(
            |sink| match &context {
                None => parser.parse_word(input, placement.offset(), sink),
                Some(context) => {
                    parser.parse_word_with_context(input, placement.offset(), context, sink)
                }
            },
            |word| WordMeaning::for_invocation(invocation).check(word),
        )
    }
    for invocation in Invocation::ALL {
        for placement in [Placement::Start, Placement::Embedded] {
            check(&primary, input, invocation, placement)?;
            check(&native, input, invocation, placement)?;
        }
    }
    // Planted policy reversal must fail in both directions. A successful parse
    // or two agreeing parsers cannot certify the intended interpretation.
    for expected in [WordMeaning::Shortening, WordMeaning::CaOmission] {
        let opposite = match expected {
            WordMeaning::Shortening => Invocation::Explicit(ConversationMode::Ca),
            WordMeaning::CaOmission => Invocation::Explicit(ConversationMode::Standard),
        }
        .context()
        .ok_or("explicit policy witness")?;
        assert!(
            check_parse(
                |sink| primary.parse_word_with_context(input, 0, &opposite, sink),
                |word| expected.check(word)
            )
            .is_err()
        );
        assert!(
            check_parse(
                |sink| native.parse_word_with_context(input, 0, &opposite, sink),
                |word| expected.check(word)
            )
            .is_err()
        );
    }
    Ok(())
}

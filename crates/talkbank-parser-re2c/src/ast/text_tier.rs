//! Immutable text projection retained beside the tokens needed by bullet tiers.

use std::{borrow::Cow, cell::OnceCell};

use crate::{source_text::SourceText, token::Token};
use serde::Serialize;

/// Diagnosed text-tier content, with its semantic spelling computed once.
///
/// Adjacent original token payloads borrow their source bytes. Extracted or
/// discontinuous payloads retain the token projection as owned text instead.
/// The debugging JSON remains the token sequence; neither view is mutable.
#[derive(Debug, Clone, Serialize)]
#[serde(transparent)]
pub struct TextTierContent<'source> {
    tokens: Vec<Token<'source>>,
    #[serde(skip)]
    source: SourceText<'source>,
    #[serde(skip)]
    text: OnceCell<Cow<'source, str>>,
}

impl PartialEq for TextTierContent<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.tokens == other.tokens
    }
}

impl<'source> TextTierContent<'source> {
    pub(crate) const fn from_tokens(
        tokens: Vec<Token<'source>>,
        source: SourceText<'source>,
    ) -> Self {
        Self {
            tokens,
            source,
            text: OnceCell::new(),
        }
    }

    /// The semantic token spelling, borrowed when it is one original slice.
    pub fn text(&self) -> &str {
        self.text
            .get_or_init(|| project_text(&self.tokens, self.source))
    }

    /// Original tokens retained for structured bullet-content lowering.
    pub fn tokens(&self) -> &[Token<'source>] {
        &self.tokens
    }
}

fn project_text<'source>(
    tokens: &[Token<'source>],
    source: SourceText<'source>,
) -> Cow<'source, str> {
    let Some((first, rest)) = tokens.split_first() else {
        return Cow::Borrowed("");
    };
    let contiguous = source.span_of(first.text()).and_then(|first| {
        let end = rest.iter().try_fold(first.end(), |end, token| {
            let next = source.span_of(token.text())?;
            (next.start() == end).then_some(next.end())
        })?;
        source.slice(first.start()..end).ok()
    });
    match contiguous {
        Some(slice) => Cow::Borrowed(slice.text()),
        None => Cow::Owned(tokens.iter().map(Token::text).collect()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::{DependentTierParsed, Line};

    // Test state re2c-compiled-in-inputs: compiled-in reference bytes or local synthetic
    // observations with independent in-memory owners, with no filesystem or process effects.

    /// Guards: real text-tier projections preserve token JSON and borrow contiguous source bytes.
    /// Kind: wire
    /// Not a type: the native entry owns the source. The actual token payloads determine whether its requested text can borrow those bytes or must reconstruct a semantic view.
    /// State: [re2c-compiled-in-inputs]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn reference_bodies_retain_exact_projection_borrows_and_token_json()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut borrowed = 0;
        let mut reconstructed = 0;
        for authored in [
            include_str!("../../../../corpus/reference/core/multiline-continuation.cha"),
            include_str!("../../../../corpus/reference/tiers/comment-media-segments.cha"),
            include_str!(
                "../../../../spec/rules/E772/all-companions-share-the-same-admitted-sources.cha"
            ),
        ] {
            for newline in ["\n", "\r\n", "\r"] {
                let source = authored.replace('\n', newline);
                let file = crate::parser::parse_chat_file_streaming(
                    &source,
                    &talkbank_model::ErrorCollector::new(),
                )
                .into_option()
                .ok_or("expected the reference source to be admitted by the lexer")?;
                for line in file.lines() {
                    let Line::Utterance(utterance) = line else {
                        continue;
                    };
                    for tier in utterance.dependent_tiers() {
                        let DependentTierParsed::Text { content, .. } = tier.tier() else {
                            continue;
                        };
                        let expected: String = content.tokens().iter().map(Token::text).collect();
                        assert_eq!(content.text(), expected);
                        assert_eq!(
                            serde_json::to_value(content)?,
                            serde_json::to_value(content.tokens())?
                        );
                        match content
                            .text
                            .get()
                            .ok_or("expected a text projection after content.text()")?
                        {
                            Cow::Borrowed(text) => {
                                assert!(SourceText::new(&source).span_of(text).is_some());
                                borrowed += 1;
                            }
                            Cow::Owned(_) => reconstructed += 1,
                        }
                    }
                }
            }
        }
        assert!(
            borrowed > 0,
            "real contiguous bodies must avoid reconstruction"
        );
        assert!(
            reconstructed > 0,
            "extracted payloads still need their semantic projection"
        );
        Ok(())
    }
}

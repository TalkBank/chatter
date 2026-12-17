//! Admission of an OpenAI-compatible completion body.
//!
//! A response body says both what the model wrote and why it stopped. Text
//! that was cut off can still parse as a judgment, so the stop reason decides
//! first. [`JudgedReply::admit`] is the only way from a body to a judgment,
//! whether the body came from the endpoint or the cache, and the provider
//! stores only bodies that passed it.

use serde::Deserialize;

use talkbank_transform::speaker_id::{HolisticJudgment, JudgmentError};

/// A response body together with the judgment read from it.
#[derive(Debug)]
pub(super) struct JudgedReply {
    /// The whole response body, as the cache stores it.
    body: String,
    /// What the model decided.
    judgment: HolisticJudgment,
}

impl JudgedReply {
    /// Consume a checked reply without writing to the cache.
    pub(super) fn into_judgment(self) -> HolisticJudgment {
        self.judgment
    }

    /// Publish the exact body that yielded this judgment before returning it.
    pub(super) fn store(
        self,
        cache: &crate::ResponseCache,
        key: &str,
    ) -> Result<HolisticJudgment, JudgmentError> {
        cache
            .put(key, self.body)
            .map_err(|e| JudgmentError::Provider(format!("cache: {e}")))?;
        Ok(self.judgment)
    }

    /// Read the judgment out of a response body whose first choice ran to its
    /// natural end.
    ///
    /// # Errors
    ///
    /// [`JudgmentError::Provider`] when the body is not a completion, holds no
    /// choice or no text, or stopped for any reason other than `stop`. A
    /// missing reason is refused too: the endpoint has not said that the
    /// reply is whole. [`JudgmentError::MalformedResponse`] when the finished
    /// text is not a self-consistent [`HolisticJudgment`].
    pub(super) fn admit(body: String) -> Result<Self, JudgmentError> {
        let envelope: ChatCompletionResponse = serde_json::from_str(&body)
            .map_err(|e| JudgmentError::Provider(format!("malformed completion envelope: {e}")))?;
        let first = envelope
            .choices
            .into_iter()
            .next()
            .ok_or_else(|| JudgmentError::Provider("no choices in response".into()))?;
        let text = match first.finish_reason {
            Some(FinishReason::Stop) => first
                .message
                .content
                .ok_or_else(|| JudgmentError::Provider("the reply holds no text".into()))?,
            Some(FinishReason::Other(reason)) => {
                return Err(JudgmentError::Provider(format!(
                    "the model did not finish its reply (finish_reason `{reason}`)"
                )));
            }
            None => {
                return Err(JudgmentError::Provider(
                    "the endpoint did not say whether the reply is complete (no finish_reason)"
                        .into(),
                ));
            }
        };
        let judgment = serde_json::from_str(&text)
            .map_err(|e| JudgmentError::MalformedResponse(e.to_string()))?;
        Ok(Self { body, judgment })
    }
}

/// The `/chat/completions` response envelope (only the fields we use).
#[derive(Debug, Deserialize)]
struct ChatCompletionResponse {
    /// Completion choices; we use the first one.
    choices: Vec<Choice>,
}

/// One completion choice.
#[derive(Debug, Deserialize)]
struct Choice {
    /// The assistant message; its `content` is the holistic JSON.
    message: ChoiceMessage,
    /// Why the model stopped. Required by the API's specification, but some
    /// compatible servers leave it null or out.
    finish_reason: Option<FinishReason>,
}

/// An incoming chat message. Only `content` is read; the endpoint-chosen
/// `role` is an unknown field and serde ignores it.
#[derive(Debug, Deserialize)]
struct ChoiceMessage {
    /// The text the model produced; null when it produced none.
    content: Option<String>,
}

/// Why the model stopped. Only [`FinishReason::Stop`] marks a whole reply.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum FinishReason {
    /// The model reached its natural end.
    Stop,
    /// Any other reason, kept as written for the error message: `length` (cut
    /// off by a token limit), `content_filter`, or a server's own.
    #[serde(untagged)]
    Other(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guards: Empty choices, missing completion evidence and missing text are
    ///   provider failures. Only a finished reply can fail judgment decoding.
    /// Kind: wire
    /// Not a type: The endpoint controls the choices array, nullable text and
    ///   finish reason. Even a stop can carry malformed JSON. Admission decides
    ///   which failure to report before a JudgedReply can exist.
    /// State: none
    /// Concurrency: none
    #[test]
    fn distinguish_provider_refusals_from_malformed_judgments() {
        for (choices, expected) in [
            ("", "no choices in response"),
            (
                r#"{"message":{"content":"{}"},"finish_reason":"length"}"#,
                "`length`",
            ),
            (
                r#"{"message":{"content":"{}"},"finish_reason":null}"#,
                "no finish_reason",
            ),
            (r#"{"message":{"content":"{}"}}"#, "no finish_reason"),
            (
                r#"{"message":{"content":null},"finish_reason":"stop"}"#,
                "no text",
            ),
        ] {
            let refusal = JudgedReply::admit(format!(r#"{{"choices":[{choices}]}}"#));
            assert!(
                matches!(&refusal, Err(JudgmentError::Provider(reason)) if reason.contains(expected)),
                "{choices}: {refusal:?}"
            );
        }
        for text in ["not json", "  "] {
            let body = format!(
                r#"{{"choices":[{{"message":{{"content":"{text}"}},"finish_reason":"stop"}}]}}"#
            );
            assert!(matches!(
                JudgedReply::admit(body),
                Err(JudgmentError::MalformedResponse(_))
            ));
        }
    }
}

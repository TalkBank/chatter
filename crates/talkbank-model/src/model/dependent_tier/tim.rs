//! Typed model for `%tim` (timing) dependent tier.
//!
//! Reference: <https://talkbank.org/0info/manuals/CHAT.html#Timing_Tier>

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talkbank_derive::{SemanticEq, SpanShift, ValidationTagged};

use crate::model::TimeValue;
use crate::model::header::parse_time_value;
use crate::model::{NonEmptyString, NonEmptyVec, RecoveryText};

/// A time segment in a `%tim` tier: single time or range.
#[derive(Debug, Clone, PartialEq, Eq, Hash, SemanticEq, SpanShift)]
pub enum TimSegment {
    /// A single time point (e.g. `7:55`).
    Single(TimeValue),
    /// A range between two time points (e.g. `00:01:30-00:02:00`).
    Range {
        /// Start of the range.
        start: TimeValue,
        /// End of the range.
        end: TimeValue,
    },
}

/// Timing tier content from `%tim`.
///
/// Time-like content (tokens with colons and digits, e.g. `7:55` or
/// `00:01:30-00:02:00`) is parsed into structured `TimSegment`s.
/// Free-text descriptions (e.g. `afternoon session`) are stored as
/// unsupported and flagged by validation (E603).
/// A tier line that declares nothing has a separate empty state: it is neither
/// a time nor free text. E756 judges it. Construction owns this classification;
/// callers cannot supply or mutate derived segments independently of the text.
///
/// The parsed classification and its derived segments must agree with the text.
///
/// ```compile_fail
/// use talkbank_model::model::{NonEmptyString, ValidationTagged};
/// use talkbank_model::model::dependent_tier::TimTier;
/// let tier = TimTier::Parsed {
///     segments: Vec::new(),
///     content: NonEmptyString::new("afternoon session").unwrap(),
///     location: talkbank_model::Location::Unlocated,
/// };
/// assert!(tier.has_validation_issue());
/// ```
///
/// ```compile_fail
/// use talkbank_model::model::{NonEmptyString, RecoveryText, ValidationTagged};
/// use talkbank_model::model::dependent_tier::TimTier;
/// let mut tier = TimTier::from_text(
///     talkbank_model::Location::Unlocated,
///     RecoveryText::new("7:55").unwrap(),
/// );
/// if let TimTier::Parsed { content, .. } = &mut tier {
///     *content = NonEmptyString::new("afternoon session").unwrap();
/// }
/// assert!(tier.has_validation_issue());
/// ```
///
/// Reference: <https://talkbank.org/0info/manuals/CHAT.html#Timing_Tier>
#[derive(Clone, Debug, PartialEq, SemanticEq, SpanShift)]
pub struct TimTier {
    /// Classification and derived timing have one constructor and no mutation route.
    #[span_shift(skip)]
    state: TimState,
    /// Source location does not affect the declared timing semantics.
    #[semantic_eq(skip)]
    location: crate::Location,
}

/// The actual non-time text that the timing constructor retained.
pub(crate) struct UnsupportedTim<'a> {
    content: &'a NonEmptyString,
    location: crate::Location,
}

impl UnsupportedTim<'_> {
    pub(crate) fn report(self, errors: &impl crate::ErrorSink) {
        errors.report(
            crate::ParseError::at_location(
                crate::ErrorCode::InvalidTimTierFormat,
                self.location,
                format!(
                    "Invalid %tim tier format: '{}'",
                    self.content.as_str().trim()
                ),
            )
            .with_suggestion("Expected time format: HH:MM:SS or HH:MM:SS.mmm"),
        );
    }
}

/// Only `TimTier::from_text` constructs a content-bearing state.
#[derive(Clone, Debug, PartialEq, SemanticEq, ValidationTagged)]
enum TimState {
    Parsed {
        segments: NonEmptyVec<TimSegment>,
        content: NonEmptyString,
    },
    Unsupported {
        content: NonEmptyString,
    },
    /// E756 owns absent content; it is not an E603 unsupported-time payload.
    #[validation_tag(clean)]
    Empty,
}

impl crate::model::ValidationTagged for TimTier {
    fn validation_tag(&self) -> crate::model::ValidationTag {
        crate::model::ValidationTagged::validation_tag(&self.state)
    }
}

impl TimTier {
    pub(crate) const fn unsupported(&self) -> Option<UnsupportedTim<'_>> {
        match &self.state {
            TimState::Unsupported { content } => Some(UnsupportedTim {
                content,
                location: self.location,
            }),
            TimState::Parsed { .. } | TimState::Empty => None,
        }
    }

    /// Retain a `%tim` tier that declares nothing, for E756 validation.
    /// Empty recovery is distinct from non-time text and does not invent a time.
    #[must_use]
    pub fn empty(location: impl Into<crate::Location>) -> Self {
        Self::from_text(location, RecoveryText::Empty)
    }

    /// The raw text this tier declared, or `None` when it declared nothing.
    /// Unlike `as_str`, this preserves the distinction between absent content
    /// and a content-bearing tier for dependent-tier validation.
    #[must_use]
    pub fn declared_content(&self) -> Option<&str> {
        match &self.state {
            TimState::Parsed { content, .. } | TimState::Unsupported { content } => {
                Some(content.as_str())
            }
            TimState::Empty => None,
        }
    }

    /// Classify the body and derive its time segments together.
    /// Explicit empty recovery remains empty; nonempty unsupported text is
    /// retained for E603 rather than promoted to parsed timing.
    pub fn from_text(location: impl Into<crate::Location>, content: RecoveryText) -> Self {
        let state = match content {
            RecoveryText::Empty => TimState::Empty,
            RecoveryText::NonEmpty(content) => match parse_tim_segments(&content) {
                Some(segments) => TimState::Parsed { segments, content },
                None => TimState::Unsupported { content },
            },
        };
        Self {
            state,
            location: location.into(),
        }
    }

    /// Raw content, or an empty string for a declaration with no body.
    /// Consumers deciding absence use `declared_content` instead.
    #[must_use]
    pub fn as_str(&self) -> &str {
        match &self.state {
            TimState::Parsed { content, .. } | TimState::Unsupported { content } => {
                content.as_str()
            }
            TimState::Empty => "",
        }
    }

    /// Re-express the tier's location without changing its admitted content.
    #[must_use]
    pub fn map_location(mut self, project: impl FnOnce(crate::Span) -> crate::Span) -> Self {
        self.location = self.location.map(project);
        self
    }

    /// Returns the source location.
    #[must_use]
    pub const fn location(&self) -> crate::Location {
        self.location
    }

    /// Structured times, empty for unsupported text or an absent body.
    #[must_use]
    pub fn segments(&self) -> &[TimSegment] {
        match &self.state {
            TimState::Parsed { segments, .. } => segments.as_slice(),
            TimState::Unsupported { .. } | TimState::Empty => &[],
        }
    }
}

/// Admit the first segment before accumulating the rest. A failed token
/// discards the entire sequence before the tier can enter its parsed state.
fn parse_tim_segments(content: &NonEmptyString) -> Option<NonEmptyVec<TimSegment>> {
    let mut tokens = content.as_str().split_whitespace();
    let first = parse_tim_segment(tokens.next()?)?;
    let mut segments = NonEmptyVec::new(first, []);
    for token in tokens {
        segments.push(parse_tim_segment(token)?);
    }
    Some(segments)
}

/// Admit both endpoints before constructing a range segment.
fn parse_tim_segment(token: &str) -> Option<TimSegment> {
    match token.split_once('-') {
        Some((left, right)) => Some(TimSegment::Range {
            start: parse_time_value(left)?,
            end: parse_time_value(right)?,
        }),
        None => parse_time_value(token).map(TimSegment::Single),
    }
}

impl std::fmt::Display for TimTier {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

// Canonical wire stores source text; construction derives timing classification.

impl Serialize for TimTier {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for TimTier {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let content = RecoveryText::deserialize(deserializer)?;
        Ok(Self::from_text(crate::Location::Unlocated, content))
    }
}

impl JsonSchema for TimTier {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "TimTier".into()
    }

    fn json_schema(_generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({ "type": "string" })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ValidationTagged;

    /// Guards: An empty timing declaration remains absent and serializes as an empty string.
    /// Kind: wire
    /// Not a type: `TimTier` privately owns explicit empty, completely parsed or unsupported states
    ///   with source-bound derived segments. Raw recovery input and the external JSON spelling
    ///   still need the intended absence policy.
    /// State: none
    /// Concurrency: none
    #[test]
    fn explicit_empty_recovery_has_no_unsupported_time_diagnostic_state()
    -> Result<(), Box<dyn std::error::Error>> {
        let tier = TimTier::from_text(crate::Location::Unlocated, RecoveryText::Empty);
        assert_eq!(tier.declared_content(), None);
        assert_eq!(serde_json::to_string(&tier)?, "\"\"");
        Ok(())
    }

    /// Guards: afternoon session remains unsupported without fabricated time segments.
    /// Kind: boundary
    /// Not a type: `TimTier` privately owns explicit empty, completely parsed or unsupported states
    ///   with source-bound derived segments. A nonempty body does not prove that its raw tokens are
    ///   numerical times.
    /// State: none
    /// Concurrency: none
    #[test]
    fn unsupported_free_text() -> Result<(), Box<dyn std::error::Error>> {
        let content = RecoveryText::new("afternoon session")?;
        let tim = TimTier::from_text(crate::Location::Unlocated, content);
        assert!(tim.has_validation_issue());
        assert_eq!(tim.segments().len(), 0);
        Ok(())
    }

    /// Guards: Timing JSON rederives the same classification and segments while withdrawing source
    ///   locations.
    /// Kind: wire
    /// Not a type: `TimTier` privately owns explicit empty, completely parsed or unsupported states
    ///   with source-bound derived segments. External text must pass normal construction, and
    ///   location withdrawal is an explicit serialization policy.
    /// State: none
    /// Concurrency: none
    #[test]
    fn wire_readback_preserves_classification_and_derived_segments()
    -> Result<(), Box<dyn std::error::Error>> {
        use crate::model::{SemanticEq, ValidationTag};
        for (text, tag, segments) in [
            ("", ValidationTag::Clean, 0),
            ("afternoon session", ValidationTag::Warning, 0),
            ("   ", ValidationTag::Warning, 0),
            ("7:55", ValidationTag::Clean, 1),
            ("00:01:30-00:02:00", ValidationTag::Clean, 1),
            ("7:55 8:00", ValidationTag::Clean, 2),
            (" 7:55 ", ValidationTag::Clean, 1),
        ] {
            let content = RecoveryText::new(text).unwrap_or(RecoveryText::Empty);
            let tier = TimTier::from_text(crate::Span::new(5, 5 + text.len()), content);
            let encoded = serde_json::to_string(&tier)?;
            assert_eq!(encoded, serde_json::to_string(text)?);
            let restored: TimTier = serde_json::from_str(&encoded)?;
            assert_eq!(restored.validation_tag(), tag);
            assert_eq!(restored.segments().len(), segments);
            assert_eq!(restored.location(), crate::Location::Unlocated);
            assert!(tier.semantic_eq(&restored));
        }
        Ok(())
    }
}

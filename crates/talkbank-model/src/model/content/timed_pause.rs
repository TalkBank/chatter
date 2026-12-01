//! Lexical admission for timed CHAT pauses, independent of numeric range.

use super::PauseTimedDuration;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talkbank_derive::{SemanticEq, SpanShift};

/// A timed CHAT pause spelling with an optional machine-sized projection.
///
/// The decimal point is mandatory; minutes and fractional digits are optional,
/// and the seconds field may be empty before fractional digits (`.5`).
/// Numeric overflow preserves the admitted spelling without a projection.
///
/// ```compile_fail
/// use talkbank_model::model::{PauseDuration, PauseTimedDuration};
/// let pause = PauseDuration::Timed(PauseTimedDuration::new("arbitrary text"));
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, SemanticEq, SpanShift)]
#[serde(transparent)]
pub struct TimedPause(PauseTimedDuration);

/// Text does not have the lexical form of a timed CHAT pause payload.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error(
    "expected optional minutes and a colon, then seconds with a decimal point and optional fractional digits, or a decimal point and fractional digits"
)]
pub struct InvalidTimedPauseSpelling;

impl TimedPause {
    /// Admit source spelling before attempting its optional numeric projection.
    pub fn new(text: impl Into<smol_str::SmolStr>) -> Result<Self, InvalidTimedPauseSpelling> {
        let text = text.into();
        let (whole, fraction) = text.split_once('.').ok_or(InvalidTimedPauseSpelling)?;
        let all_digits = |part: &str| part.bytes().all(|b| b.is_ascii_digit());
        let digits = |part: &str| !part.is_empty() && all_digits(part);
        // The seconds field may be empty only before fractional digits:
        // `.5` and `1:.5` are half a second past the minute, `.` is not timed.
        let seconds_valid =
            |seconds: &str| digits(seconds) || (seconds.is_empty() && digits(fraction));
        let whole_valid = match whole.split_once(':') {
            Some((minutes, seconds)) => digits(minutes) && seconds_valid(seconds),
            None => seconds_valid(whole),
        };
        if !whole_valid || !all_digits(fraction) {
            return Err(InvalidTimedPauseSpelling);
        }
        Ok(Self(PauseTimedDuration::new(text)))
    }

    /// Authored spelling, including all fractional precision.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// Numeric projection; unsupported range does not invalidate CHAT syntax.
    #[must_use]
    pub const fn projection(&self) -> &PauseTimedDuration {
        &self.0
    }

    /// Milliseconds when the authored duration has a machine-sized projection.
    #[must_use]
    pub fn total_millis(&self) -> Option<u64> {
        self.0.total_millis()
    }
}

impl<'de> Deserialize<'de> for TimedPause {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Wire {
            seconds: String,
        }
        let wire = Wire::deserialize(deserializer)?;
        Self::new(wire.seconds).map_err(serde::de::Error::custom)
    }
}

impl JsonSchema for TimedPause {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "TimedPause".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "type": "object",
            "properties": {
                "seconds": {
                    "type": "string",
                    "pattern": "^([0-9]+:)?([0-9]+\\.[0-9]*|\\.[0-9]+)$",
                    "not": { "pattern": "[^0-9:.]" }
                }
            },
            "required": ["seconds"]
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guards: CHAT pause spelling survives JSON even when its numeric projection overflows.
    /// Kind: wire
    /// Not a type: `TimedPause` privately retains an admitted CHAT spelling with an optional checked
    ///   numeric projection. Raw syntax admission and finite numeric conversion remain separate
    ///   actual computations.
    /// State: none
    /// Concurrency: none
    #[test]
    fn admission_and_wire_keep_syntax_separate_from_numeric_range()
    -> Result<(), Box<dyn std::error::Error>> {
        for (text, millis) in [
            ("0.", Some(0)),
            ("7:1.234567", Some(421_234)),
            ("4294967296.5", None),
            ("71582788:16.0", None),
            (".5", Some(500)),
            ("1:.25", Some(60_250)),
        ] {
            let pause =
                TimedPause::new(text).map_err(|error| format!("valid CHAT spelling: {error:?}"))?;
            assert_eq!(pause.as_str(), text);
            assert_eq!(pause.total_millis(), millis);
            let wire = serde_json::json!({ "seconds": text });
            assert_eq!(serde_json::to_value(&pause)?, wire);
            assert_eq!(serde_json::from_value::<TimedPause>(wire)?, pause);
        }
        for text in [
            "", "2", "1:2", "+1.5", "-1.5", ".", "1:.", ":5.", ":.5", "1:2:3.4", "1.2.3", "1.5\n",
            "１.5", "1.5)",
        ] {
            assert!(TimedPause::new(text).is_err(), "admitted {text:?}");
        }
        assert_eq!(PauseTimedDuration::new("2").total_millis(), Some(2000));
        Ok(())
    }
}

//! Pause tokens used in CHAT main-tier content.
//!
//! The model preserves both symbolic pause forms (`.`, `..`, `...`) and raw
//! numeric text for timed pauses so serialization roundtrips exactly.
//!
//! # CHAT Manual Reference
//!
//! - [Pauses](https://talkbank.org/0info/manuals/CHAT.html#Pause_Marker)
//!
//! # Examples
//!
//! ```text
//! *CHI: I want (.) cookie .           # Short pause
//! *CHI: I (..) um .                   # Medium pause
//! *CHI: I (...) forgot .              # Long pause
//! *CHI: I (2.0) forgot .              # 2-second pause
//! ```

use super::{TimedPause, WriteChat};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talkbank_derive::{SemanticEq, SpanShift};

/// Encoded pause payload written inside `(...)`.
///
/// # CHAT Format Examples
///
/// ```text
/// *CHI: I want (.) cookie .              # Short pause
/// *CHI: I (..) um .                      # Medium pause
/// *CHI: I (...) forgot .                 # Long pause
/// *CHI: I (2.0) forgot .                 # 2-second pause
/// *CHI: I (0.5) think (.) so .           # Mixed pause types
/// ```
///
/// # Usage
///
/// - **Short** (`.`): Brief hesitation, typical in natural speech
/// - **Medium** (`..`): Moderate pause, often before a thought
/// - **Long** (`...`): Extended pause, significant hesitation
/// - **Timed** (numeric): Precise duration in seconds for detailed transcription
///
/// # References
///
/// - [Pauses](https://talkbank.org/0info/manuals/CHAT.html#Pause_Marker)
#[derive(
    Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift,
)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum PauseDuration {
    /// `.` short pause.
    Short,

    /// `..` medium pause.
    Medium,

    /// `...` long pause.
    Long,

    /// Numeric pause value preserved as source text (for example `1.5`, `2.0`).
    #[serde(rename = "timed")]
    Timed(TimedPause),
}

impl PauseDuration {
    /// The pause a whole written token spells, `(.)`, `(..)`, `(...)` or a
    /// timed `(1.5)`, or `None` for any other token. For free-text tiers
    /// that may hold a pause among plain words (`%flo`); the parsers read
    /// main-tier pauses from their own tokens.
    #[must_use]
    pub fn of_token(token: &str) -> Option<Self> {
        let payload = token.strip_prefix('(')?.strip_suffix(')')?;
        match payload {
            "." => Some(Self::Short),
            ".." => Some(Self::Medium),
            "..." => Some(Self::Long),
            timed => TimedPause::new(timed).ok().map(Self::Timed),
        }
    }
}

/// Pause marker serialized as `(payload)`.
///
/// # Duration Types
///
/// - **Short** (`.`): Brief pause
/// - **Medium** (`..`): Moderate pause
/// - **Long** (`...`): Extended pause
/// - **Timed** (`1.5`, `2.0`, etc.): Pause duration in seconds
///
/// # CHAT Manual Reference
///
/// - [Pause Markers](https://talkbank.org/0info/manuals/CHAT.html#Pause_Marker)
///
/// # Examples
///
/// ```
/// use talkbank_model::Location;
/// use talkbank_model::model::{Pause, PauseDuration, TimedPause};
///
/// // Short pause
/// let pause = Pause::new(Location::Unlocated, PauseDuration::Short);
/// assert_eq!(pause.to_string(), "(.)");
///
/// // Medium pause
/// let pause = Pause::new(Location::Unlocated, PauseDuration::Medium);
/// assert_eq!(pause.to_string(), "(..)");
///
/// // Long pause
/// let pause = Pause::new(Location::Unlocated, PauseDuration::Long);
/// assert_eq!(pause.to_string(), "(...)");
///
/// // Timed pause (2.5 seconds)
/// let pause = Pause::new(Location::Unlocated, PauseDuration::Timed(TimedPause::new("2.5").unwrap()));
/// assert_eq!(pause.to_string(), "(2.5)");
/// ```
#[derive(
    Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift,
)]
pub struct Pause {
    /// Serialized payload between the parentheses.
    pub duration: PauseDuration,

    /// Source location metadata for diagnostics (not serialized).
    #[serde(skip, default = "crate::Location::unlocated")]
    #[schemars(skip)]
    pub location: crate::Location,
}

impl Pause {
    /// Build a pause token with dummy span metadata.
    ///
    /// Parser pipelines commonly construct with this first, then attach source
    /// spans after token boundaries are finalized.
    pub fn new(location: impl Into<crate::Location>, duration: PauseDuration) -> Self {
        Self {
            duration,
            location: location.into(),
        }
    }
}

impl WriteChat for Pause {
    /// Serializes canonical CHAT pause syntax (`(.)`, `(..)`, `(1.5)`, ...).
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        w.write_char('(')?;
        match &self.duration {
            PauseDuration::Short => w.write_char('.')?,
            PauseDuration::Medium => w.write_str("..")?,
            PauseDuration::Long => w.write_str("...")?,
            PauseDuration::Timed(duration) => w.write_str(duration.as_str())?,
        }
        w.write_char(')')
    }
}

/// Timed pause payload with typed integer components.
///
/// Preserves the raw source text for exact roundtrip while also parsing typed
/// numeric components (seconds + optional milliseconds) for programmatic access.
/// No floating-point values are stored, durations are integer-decomposed.
///
/// # Formats
///
/// ```text
/// spelling   seconds()   millis()
/// "1.5"      1           Some(500)
/// "2"        2           None
/// "0.5"      0           Some(500)
/// "3."       3           None
/// "7:1.5"    421         Some(500)
/// "abc"      Unsupported("abc")
/// ```
///
/// References:
/// - <https://talkbank.org/0info/manuals/CHAT.html#Pause_Numeric>
/// - <https://talkbank.org/0info/manuals/CHAT.html#Duration_Scope>
#[derive(Clone, Debug, PartialEq, Eq, SemanticEq, SpanShift, talkbank_derive::ValidationTagged)]
pub enum PauseTimedDuration {
    /// Successfully parsed duration: whole seconds + optional milliseconds.
    Parsed(ParsedPauseDuration),
    /// Unrecognized duration text, preserved for roundtrip.
    Unsupported(String),
}

/// Checked numeric projection of a preserved timed-pause spelling.
///
/// Construct through [`PauseTimedDuration::new`]; components cannot be changed
/// independently of the spelling that produced them.
#[derive(Clone, Debug, PartialEq, Eq, SemanticEq, SpanShift)]
pub struct ParsedPauseDuration {
    seconds: u32,
    millis: Option<u32>,
    raw: smol_str::SmolStr,
}

impl ParsedPauseDuration {
    /// Total whole seconds, including any authored minutes.
    #[must_use]
    pub const fn seconds(&self) -> u32 {
        self.seconds
    }

    /// Fractional milliseconds under the existing truncation policy.
    #[must_use]
    pub const fn millis(&self) -> Option<u32> {
        self.millis
    }

    /// Original spelling, including precision beyond milliseconds.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.raw
    }
}

impl PauseTimedDuration {
    /// Parse a timed duration string into typed components.
    ///
    /// Handles formats: `"1.5"`, `"2"`, `"3."`, `"0.5"`, `"7:1.5"` (min:sec).
    /// Falls back to `Unsupported` for non-numeric text.
    pub fn new(text: impl Into<smol_str::SmolStr>) -> Self {
        let raw: smol_str::SmolStr = text.into();
        match Self::parse_components(&raw) {
            Some((secs, millis)) => Self::Parsed(ParsedPauseDuration {
                seconds: secs,
                millis,
                raw,
            }),
            None => Self::Unsupported(raw.to_string()),
        }
    }

    /// Returns the raw source text for serialization.
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::Parsed(parsed) => parsed.as_str(),
            Self::Unsupported(s) => s,
        }
    }

    /// Returns total duration in milliseconds, or `None` for unsupported values.
    #[must_use]
    pub fn total_millis(&self) -> Option<u64> {
        match self {
            Self::Parsed(parsed) => {
                let fractional = match parsed.millis() {
                    Some(millis) => u64::from(millis),
                    None => 0, // An integer spelling has no fractional contribution.
                };
                Some(u64::from(parsed.seconds()) * 1000 + fractional)
            }
            Self::Unsupported(_) => None,
        }
    }

    /// Parse `"1.5"` → `(1, Some(500))`, `"2"` → `(2, None)`, `"7:1.5"` → `(421, Some(500))`.
    fn parse_components(text: &str) -> Option<(u32, Option<u32>)> {
        // Handle colon format: "M:S" or "M:S.F"
        if let Some((minutes_str, rest)) = text.split_once(':') {
            let minutes: u32 = minutes_str.parse().ok()?;
            let (secs, millis) = Self::parse_seconds_frac(rest)?;
            // Numeric projection is optional; an admitted CHAT spelling must
            // never panic or wrap while entering the Parsed state.
            let total_seconds = minutes.checked_mul(60)?.checked_add(secs)?;
            return Some((total_seconds, millis));
        }

        Self::parse_seconds_frac(text)
    }

    /// Parse `"1.5"` → `(1, Some(500))`, `"2"` → `(2, None)`, `"3."` → `(3, None)`.
    fn parse_seconds_frac(text: &str) -> Option<(u32, Option<u32>)> {
        if let Some((whole, frac)) = text.split_once('.') {
            // An empty seconds field before fractional digits (`.5`) is
            // zero whole seconds, as the spelling reads; `.` alone is not.
            let secs: u32 = match (whole, frac) {
                ("", "") => return None,
                ("", _) => 0,
                _ => whole.parse().ok()?,
            };
            if frac.is_empty() {
                // "3.", trailing dot, no fractional part
                Some((secs, None))
            } else {
                let millis = Self::frac_to_millis(frac)?;
                Some((secs, Some(millis)))
            }
        } else {
            // Pure integer: "2"
            let secs: u32 = text.parse().ok()?;
            Some((secs, None))
        }
    }

    /// Convert fractional digits to milliseconds: "5" → 500, "50" → 500, "500" → 500, "25" → 250.
    fn frac_to_millis(frac: &str) -> Option<u32> {
        if !frac.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        // The immutable spelling is entirely ASCII digits. Accumulate exactly
        // three places, padding short fractions with zeros. Each intermediate
        // is at most 999; no integer parse or UTF-8 slice can fail here.
        // Validate the entire spelling above, including truncated digits.
        let millis = frac
            .bytes()
            .map(|byte| u32::from(byte - b'0'))
            .chain(std::iter::repeat(0))
            .take(3)
            .fold(0, |value, digit| value * 10 + digit);
        Some(millis)
    }
}

impl Serialize for PauseTimedDuration {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // The duration records its observed seconds spelling.
        #[derive(Serialize)]
        struct Helper<'a> {
            seconds: &'a str,
        }
        Helper {
            seconds: self.as_str(),
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for PauseTimedDuration {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Helper {
            seconds: String,
        }
        let h = Helper::deserialize(deserializer)?;
        Ok(Self::new(h.seconds))
    }
}

impl JsonSchema for PauseTimedDuration {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "PauseTimedDuration".into()
    }

    fn json_schema(_generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "type": "object",
            "properties": {
                "seconds": { "type": "string" }
            },
            "required": ["seconds"]
        })
    }
}

impl std::fmt::Display for Pause {
    /// Formats a pause exactly as CHAT text (e.g., `(.)`, `(..)`, `(1.5)`).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.write_chat(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Round-trips the short pause form `(.)`.
    /// Guards: The short-pause variant writes (.).
    /// Kind: wire
    /// Not a type: `TimedPause` and `ParsedPauseDuration` privately retain admitted spellings and
    ///   numeric evidence. A closed variant cannot prove the exact emitted punctuation.
    /// State: none
    /// Concurrency: none
    #[test]
    fn pause_short_roundtrip() {
        let pause = Pause::new(crate::Location::Unlocated, PauseDuration::Short);
        let output = pause.to_string();
        assert_eq!(output, "(.)", "Short pause roundtrip failed");
    }

    /// Round-trips the medium pause form `(..)`.
    /// Guards: The medium-pause variant writes (..).
    /// Kind: wire
    /// Not a type: `TimedPause` and `ParsedPauseDuration` privately retain admitted spellings and
    ///   numeric evidence. The required two-dot output is a serialization choice.
    /// State: none
    /// Concurrency: none
    #[test]
    fn pause_medium_roundtrip() {
        let pause = Pause::new(crate::Location::Unlocated, PauseDuration::Medium);
        let output = pause.to_string();
        assert_eq!(output, "(..)", "Medium pause roundtrip failed");
    }

    /// Round-trips the long pause form `(...)`.
    /// Guards: The long-pause variant writes (...).
    /// Kind: wire
    /// Not a type: `TimedPause` and `ParsedPauseDuration` privately retain admitted spellings and
    ///   numeric evidence. The required three-dot output is determined by CHAT serialization.
    /// State: none
    /// Concurrency: none
    #[test]
    fn pause_long_roundtrip() {
        let pause = Pause::new(crate::Location::Unlocated, PauseDuration::Long);
        let output = pause.to_string();
        assert_eq!(output, "(...)", "Long pause roundtrip failed");
    }

    /// Round-trips a numeric pause duration.
    /// Guards: An admitted 1.5-second pause writes (1.5).
    /// Kind: wire
    /// Not a type: `TimedPause` and `ParsedPauseDuration` privately retain admitted spellings and
    ///   numeric evidence. Wrapping the original numeric spelling in parentheses remains observable
    ///   output.
    /// State: none
    /// Concurrency: none
    #[test]
    fn pause_numeric_roundtrip() -> Result<(), Box<dyn std::error::Error>> {
        let pause = Pause::new(
            crate::Location::Unlocated,
            PauseDuration::Timed(TimedPause::new("1.5")?),
        );
        let output = pause.to_string();
        assert_eq!(output, "(1.5)", "Numeric pause roundtrip failed");
        Ok(())
    }

    /// Guards: 1.5 projects to one second and 500 milliseconds while retaining its spelling.
    /// Kind: boundary
    /// Not a type: `TimedPause` and `ParsedPauseDuration` privately retain admitted spellings and
    ///   numeric evidence. The decimal-to-millisecond conversion must agree with incoming digits.
    /// State: none
    /// Concurrency: none
    #[test]
    fn timed_duration_decimal() {
        let d = PauseTimedDuration::new("1.5");
        assert!(matches!(
            &d,
            PauseTimedDuration::Parsed(parsed)
                if parsed.seconds() == 1 && parsed.millis() == Some(500)
        ));
        assert_eq!(d.as_str(), "1.5");
        assert_eq!(d.total_millis(), Some(1500));
    }

    /// Guards: Integer 2 projects to 2000 milliseconds without a fractional component.
    /// Kind: boundary
    /// Not a type: `TimedPause` and `ParsedPauseDuration` privately retain admitted spellings and
    ///   numeric evidence. The numeric projection of an external integer remains a computation.
    /// State: none
    /// Concurrency: none
    #[test]
    fn timed_duration_integer() {
        let d = PauseTimedDuration::new("2");
        assert!(matches!(
            &d,
            PauseTimedDuration::Parsed(parsed)
                if parsed.seconds() == 2 && parsed.millis().is_none()
        ));
        assert_eq!(d.total_millis(), Some(2000));
    }

    /// Guards: 3. retains its trailing dot and has no fractional component.
    /// Kind: policy
    /// Not a type: `TimedPause` and `ParsedPauseDuration` privately retain admitted spellings and
    ///   numeric evidence. Permissive numeric projection deliberately distinguishes an absent
    ///   fraction from zero digits.
    /// State: none
    /// Concurrency: none
    #[test]
    fn timed_duration_trailing_dot() {
        let d = PauseTimedDuration::new("3.");
        assert!(matches!(
            &d,
            PauseTimedDuration::Parsed(parsed)
                if parsed.seconds() == 3 && parsed.millis().is_none()
        ));
        assert_eq!(d.as_str(), "3.");
    }

    /// Guards: 7:1.5 projects to 421500 milliseconds and preserves the source.
    /// Kind: policy
    /// Not a type: `TimedPause` and `ParsedPauseDuration` privately retain admitted spellings and
    ///   numeric evidence. The minutes/seconds unit choice for the colon format remains semantic.
    /// State: none
    /// Concurrency: none
    #[test]
    fn timed_duration_colon_format() {
        let d = PauseTimedDuration::new("7:1.5");
        assert!(matches!(
            &d,
            PauseTimedDuration::Parsed(parsed)
                if parsed.seconds() == 421 && parsed.millis() == Some(500)
        ));
        assert_eq!(d.as_str(), "7:1.5");
        assert_eq!(d.total_millis(), Some(421_500));
    }

    /// Guards: 0.5 retains a 500-millisecond subsecond projection.
    /// Kind: boundary
    /// Not a type: `TimedPause` and `ParsedPauseDuration` privately retain admitted spellings and
    ///   numeric evidence. A private result cannot establish scaling of an external fractional
    ///   spelling.
    /// State: none
    /// Concurrency: none
    #[test]
    fn timed_duration_zero_point_five() {
        let d = PauseTimedDuration::new("0.5");
        assert!(matches!(
            &d,
            PauseTimedDuration::Parsed(parsed)
                if parsed.seconds() == 0 && parsed.millis() == Some(500)
        ));
        assert_eq!(d.total_millis(), Some(500));
    }

    /// Guards: abc remains unsupported with its original text and no numeric projection.
    /// Kind: boundary
    /// Not a type: `TimedPause` and `ParsedPauseDuration` privately retain admitted spellings and
    ///   numeric evidence. Raw nonnumeric bytes must be classified before a parsed proof exists.
    /// State: none
    /// Concurrency: none
    #[test]
    fn timed_duration_unsupported() {
        let d = PauseTimedDuration::new("abc");
        assert!(matches!(d, PauseTimedDuration::Unsupported(_)));
        assert_eq!(d.as_str(), "abc");
        assert_eq!(d.total_millis(), None);
    }

    /// Guards: Numeric projection and unsupported text select the intended validation tags.
    /// Kind: contract
    /// Not a type: `TimedPause` and `ParsedPauseDuration` privately retain admitted spellings and
    ///   numeric evidence. The derived `ValidationTagged` adapter must map these concrete states to
    ///   its public result.
    /// State: none
    /// Concurrency: none
    #[test]
    fn timed_duration_has_validation_issue() {
        use crate::model::ValidationTagged;
        let parsed = PauseTimedDuration::new("1.5");
        assert!(!parsed.has_validation_issue());
        let unsupported = PauseTimedDuration::new("abc");
        assert!(unsupported.has_validation_issue());
    }
    /// Guards: Pause JSON rejects integers, signs, colon projections and injected CHAT delimiters.
    /// Kind: wire
    /// Not a type: `TimedPause` and `ParsedPauseDuration` privately retain admitted spellings and
    ///   numeric evidence. A numeric projection alone cannot certify the stricter main-tier
    ///   timed-pause spelling in imported JSON.
    /// State: none
    /// Concurrency: none
    #[test]
    fn pause_model_wire_requires_chat_spelling_not_just_projection() {
        for text in ["", "2", "+1.5", "1:2", "abc", "1.5) hello (2.0", "1.5\n"] {
            let wire = serde_json::json!({ "duration": { "type": "timed", "seconds": text } });
            assert!(
                serde_json::from_value::<Pause>(wire).is_err(),
                "admitted {text:?}"
            );
        }
    }
}

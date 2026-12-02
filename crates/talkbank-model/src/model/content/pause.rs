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

/// The numeric projection of an admitted timed-pause spelling.
///
/// Only [`TimedPause`] makes one: [`TimedPause::new`] from an admitted
/// spelling, [`TimedPause::from_length`] from a [`super::PauseLength`]. There
/// is no route from arbitrary text, so neither variant can hold a spelling
/// the grammar would not read as a pause.
///
/// ```text
/// spelling          variant            seconds()  millis()
/// "1.5"             Parsed             1          Some(500)
/// "3."              Parsed             3          None
/// ".5"              Parsed             0          Some(500)
/// "7:1.5"           Parsed             421        Some(500)
/// "71582788:16.0"   BeyondProjection   (whole seconds exceed u32)
/// ```
///
/// References:
/// - <https://talkbank.org/0info/manuals/CHAT.html#Pause_Numeric>
/// - <https://talkbank.org/0info/manuals/CHAT.html#Duration_Scope>
#[derive(Clone, Debug, PartialEq, Eq, SemanticEq, SpanShift)]
pub enum PauseTimedDuration {
    /// The duration in whole seconds (minutes included) and fractional
    /// milliseconds, beside the spelling it was read from.
    Parsed(ParsedPauseDuration),
    /// An admitted spelling whose whole seconds do not fit the projection
    /// (`u32`). It is valid CHAT (numeric range is not a CHAT syntax
    /// restriction, and validation does not report it); only its length
    /// cannot be computed, so none is invented.
    BeyondProjection(BeyondProjectionSpelling),
}

/// An admitted timed-pause spelling whose whole seconds exceed the
/// projection. Its field is private and only [`TimedPause::new`] makes one,
/// from a spelling it admitted, so no text that is not a pause can be
/// stated as one.
///
/// ```compile_fail
/// use talkbank_model::model::{BeyondProjectionSpelling, PauseTimedDuration};
/// let pause = PauseTimedDuration::BeyondProjection(BeyondProjectionSpelling("abc".into()));
/// ```
#[derive(Clone, Debug, PartialEq, Eq, SemanticEq, SpanShift)]
pub struct BeyondProjectionSpelling(smol_str::SmolStr);

impl BeyondProjectionSpelling {
    /// The spelling `TimedPause::new` admitted and found beyond the projection.
    pub(super) const fn new(spelling: smol_str::SmolStr) -> Self {
        Self(spelling)
    }

    /// The admitted spelling, as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Checked numeric projection of a preserved timed-pause spelling.
///
/// Made only with the spelling it was computed from; components cannot be
/// changed independently of that spelling.
#[derive(Clone, Debug, PartialEq, Eq, SemanticEq, SpanShift)]
pub struct ParsedPauseDuration {
    seconds: u32,
    millis: Option<u32>,
    raw: smol_str::SmolStr,
}

impl ParsedPauseDuration {
    /// The projection of `raw`, computed by [`TimedPause`] from the fields
    /// it admitted: whole seconds, and the fraction's milliseconds when the
    /// spelling has fractional digits.
    pub(super) const fn new(raw: smol_str::SmolStr, seconds: u32, millis: Option<u32>) -> Self {
        Self {
            seconds,
            millis,
            raw,
        }
    }

    /// Total whole seconds, including any authored minutes.
    #[must_use]
    pub const fn seconds(&self) -> u32 {
        self.seconds
    }

    /// Fractional milliseconds: the first three fractional digits, padded
    /// with zeros (`.5` is 500, `.1234` is 123). `None` when the spelling
    /// has no fractional digits (`3.`).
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
    /// Returns the admitted spelling for serialization.
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::Parsed(parsed) => parsed.as_str(),
            Self::BeyondProjection(spelling) => spelling.as_str(),
        }
    }

    /// Returns total duration in milliseconds, or `None` for a spelling
    /// beyond the projection.
    #[must_use]
    pub fn total_millis(&self) -> Option<u64> {
        match self {
            Self::Parsed(parsed) => {
                let fractional = match parsed.millis() {
                    Some(millis) => u64::from(millis),
                    None => 0, // A spelling with no fractional digits adds none.
                };
                Some(u64::from(parsed.seconds()) * 1000 + fractional)
            }
            Self::BeyondProjection(_) => None,
        }
    }
}

impl Serialize for PauseTimedDuration {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // The duration records its observed seconds spelling. It is read
        // back only through `TimedPause`'s reader, which admits the spelling.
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

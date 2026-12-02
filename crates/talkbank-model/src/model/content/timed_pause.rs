//! Timed CHAT pauses: the one admission of a pause spelling, and the one
//! writer of a pause from a length.
//!
//! ```text
//! text        --TimedPause::new--------> TimedPause   (spelling admitted, projection computed)
//! PauseLength --TimedPause::from_length-> TimedPause   (spelling written, projection known)
//! ```
//!
//! Both routes end in the same value, so a pause built from a length equals
//! the pause either parser reads from its written form.

use super::{BeyondProjectionSpelling, ParsedPauseDuration, PauseTimedDuration};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talkbank_derive::{SemanticEq, SpanShift};

/// A timed CHAT pause: its admitted spelling and that spelling's numeric
/// projection.
///
/// The decimal point is mandatory; minutes and fractional digits are optional,
/// and the seconds field may be empty before fractional digits (`.5`).
/// Numeric overflow preserves the admitted spelling without a projection
/// ([`PauseTimedDuration::BeyondProjection`]).
///
/// No route builds the projection from arbitrary text: the projection has
/// no public constructor, and neither has its overflow state's spelling
/// ([`BeyondProjectionSpelling`]).
///
/// ```compile_fail
/// use talkbank_model::model::PauseTimedDuration;
/// let projection = PauseTimedDuration::new("arbitrary text");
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

/// The three fields of an admitted pause spelling, borrowed from it:
/// `minutes:seconds.fraction`. Made only by [`Self::admit`], so every field
/// is ASCII digits, `minutes` (when present) is nonempty, and `seconds` is
/// empty only when `fraction` is not.
struct SpellingFields<'text> {
    minutes: Option<&'text str>,
    seconds: &'text str,
    fraction: &'text str,
}

impl<'text> SpellingFields<'text> {
    /// Admit `text` as a pause payload and split it into its fields.
    fn admit(text: &'text str) -> Result<Self, InvalidTimedPauseSpelling> {
        let (whole, fraction) = text.split_once('.').ok_or(InvalidTimedPauseSpelling)?;
        let all_digits = |part: &str| part.bytes().all(|b| b.is_ascii_digit());
        let digits = |part: &str| !part.is_empty() && all_digits(part);
        // The seconds field may be empty only before fractional digits:
        // `.5` and `1:.5` are half a second past the minute, `.` is not timed.
        let seconds_valid =
            |seconds: &str| digits(seconds) || (seconds.is_empty() && digits(fraction));
        let (minutes, seconds) = match whole.split_once(':') {
            Some((minutes, seconds)) if digits(minutes) => (Some(minutes), seconds),
            Some(_) => return Err(InvalidTimedPauseSpelling),
            None => (None, whole),
        };
        if !seconds_valid(seconds) || !all_digits(fraction) {
            return Err(InvalidTimedPauseSpelling);
        }
        Ok(Self {
            minutes,
            seconds,
            fraction,
        })
    }

    /// The whole seconds (minutes included), or `None` when they do not
    /// fit `u32`. Each field is ASCII digits, so a parse fails only on
    /// overflow; minutes are multiplied and added with checks, so an
    /// overflow is never wrapped into a plausible length.
    fn whole_seconds(&self) -> Option<u32> {
        let seconds = match self.seconds {
            // An empty seconds field before fractional digits (`.5`) is
            // zero whole seconds, as the spelling reads.
            "" => 0,
            seconds => seconds.parse::<u32>().ok()?,
        };
        match self.minutes {
            None => Some(seconds),
            Some(minutes) => minutes
                .parse::<u32>()
                .ok()?
                .checked_mul(60)?
                .checked_add(seconds),
        }
    }

    /// The fraction's milliseconds: its first three digits, padded with
    /// zeros (`5` is 500, `25` is 250, `1234` is 123), or `None` when the
    /// spelling has no fractional digits (`3.`). Digits beyond the third
    /// stay in the spelling and are not projected.
    fn fraction_millis(&self) -> Option<u32> {
        if self.fraction.is_empty() {
            return None;
        }
        // Each step's value is at most 999, so nothing can overflow.
        Some(
            self.fraction
                .bytes()
                .map(|byte| u32::from(byte - b'0'))
                .chain(std::iter::repeat(0))
                .take(3)
                .fold(0, |value, digit| value * 10 + digit),
        )
    }
}

impl TimedPause {
    /// Admit a pause spelling (the text between the parentheses) and compute
    /// its projection from the fields the admission split it into.
    ///
    /// # Errors
    /// [`InvalidTimedPauseSpelling`] when `text` is not a timed-pause payload.
    pub fn new(text: impl Into<smol_str::SmolStr>) -> Result<Self, InvalidTimedPauseSpelling> {
        let text = text.into();
        let fields = SpellingFields::admit(&text)?;
        let projection = match fields.whole_seconds() {
            Some(seconds) => {
                let millis = fields.fraction_millis();
                PauseTimedDuration::Parsed(ParsedPauseDuration::new(text, seconds, millis))
            }
            None => PauseTimedDuration::BeyondProjection(BeyondProjectionSpelling::new(text)),
        };
        Ok(Self(projection))
    }

    /// The pause of `length`, written as CHAT writes a timed pause: seconds
    /// below a minute as `S.F` (`5.0`, `0.25`); otherwise minutes, a colon
    /// and two-digit seconds, `M:SS.F` (`1:05.0`, `75:00.5`), since the
    /// grammar reads no hour field. The fraction is the length's
    /// milliseconds with trailing zeros dropped and at least one digit kept.
    ///
    /// This is the one writer of a pause from a length. Its spelling reads
    /// back, through either parser, as a pause equal to this one.
    #[must_use]
    pub fn from_length(length: PauseLength) -> Self {
        let PauseLength {
            whole_seconds,
            subsecond_millis: millis,
        } = length;
        // The fraction with its trailing zeros dropped and one digit kept,
        // since the grammar needs a digit or the point alone (`5.`), and
        // `5.0` is how CHAT writes a whole second: 0 and 500 have one
        // digit, 250 two, 125 three.
        let (fraction, width) = if millis % 100 == 0 {
            (millis / 100, 1)
        } else if millis % 10 == 0 {
            (millis / 10, 2)
        } else {
            (millis, 3)
        };
        // At most 15 characters (`71582788:15.999`), so it is held inline.
        let spelling = if whole_seconds < 60 {
            smol_str::format_smolstr!("{whole_seconds}.{fraction:0width$}")
        } else {
            smol_str::format_smolstr!(
                "{}:{:02}.{fraction:0width$}",
                whole_seconds / 60,
                whole_seconds % 60
            )
        };
        Self(PauseTimedDuration::Parsed(ParsedPauseDuration::new(
            spelling,
            whole_seconds,
            Some(millis),
        )))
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

/// A pause length [`TimedPause::from_length`] can write: whole seconds that
/// fit the projection (`u32`) and milliseconds within the second.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PauseLength {
    whole_seconds: u32,
    /// Below 1000: the constructors make it zero or a remainder by 1000.
    subsecond_millis: u32,
}

/// A length in milliseconds whose whole seconds do not fit the pause
/// projection (`u32` seconds, about 136 years).
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("a pause of {millis} ms exceeds the pause projection's whole seconds (u32)")]
pub struct PauseLengthBeyondProjection {
    /// The refused length.
    pub millis: u64,
}

impl PauseLength {
    /// A length of whole seconds: every `u32` is one.
    #[must_use]
    pub const fn from_whole_seconds(seconds: u32) -> Self {
        Self {
            whole_seconds: seconds,
            subsecond_millis: 0,
        }
    }

    /// A length in milliseconds.
    ///
    /// # Errors
    /// [`PauseLengthBeyondProjection`] when the whole seconds do not fit `u32`.
    pub fn from_millis(millis: u64) -> Result<Self, PauseLengthBeyondProjection> {
        let whole_seconds =
            u32::try_from(millis / 1000).map_err(|_| PauseLengthBeyondProjection { millis })?;
        // The remainder by 1000 is below 1000, so it fits `u32` exactly.
        #[allow(
            clippy::cast_possible_truncation,
            reason = "a remainder by 1000 is below 1000"
        )]
        let subsecond = (millis % 1000) as u32;
        Ok(Self {
            whole_seconds,
            subsecond_millis: subsecond,
        })
    }

    /// The length in milliseconds.
    #[must_use]
    pub const fn total_millis(self) -> u64 {
        self.whole_seconds as u64 * 1000 + self.subsecond_millis as u64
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

    /// Guards: CHAT pause spelling survives JSON even when its numeric projection overflows, and
    ///   each admitted spelling projects to the whole seconds and fractional milliseconds it reads.
    /// Kind: wire
    /// Not a type: `TimedPause` privately retains an admitted CHAT spelling with an optional checked
    ///   numeric projection. Raw syntax admission and finite numeric conversion remain separate
    ///   actual computations.
    /// State: none
    /// Concurrency: none
    #[test]
    fn admission_and_wire_keep_syntax_separate_from_numeric_range()
    -> Result<(), Box<dyn std::error::Error>> {
        for (text, parts, millis) in [
            ("0.", Some((0, None)), Some(0)),
            ("1.5", Some((1, Some(500))), Some(1500)),
            ("3.", Some((3, None)), Some(3000)),
            ("7:1.234567", Some((421, Some(234))), Some(421_234)),
            ("4294967296.5", None, None),
            ("71582788:16.0", None, None),
            (".5", Some((0, Some(500))), Some(500)),
            ("1:.25", Some((60, Some(250))), Some(60_250)),
        ] {
            let pause =
                TimedPause::new(text).map_err(|error| format!("valid CHAT spelling: {error:?}"))?;
            assert_eq!(pause.as_str(), text);
            assert_eq!(pause.total_millis(), millis);
            match (pause.projection(), parts) {
                (PauseTimedDuration::Parsed(parsed), Some((seconds, fraction))) => {
                    assert_eq!((parsed.seconds(), parsed.millis()), (seconds, fraction));
                }
                (PauseTimedDuration::BeyondProjection(spelling), None) => {
                    assert_eq!(spelling.as_str(), text);
                }
                (projection, parts) => {
                    return Err(format!("{text:?}: {projection:?} for {parts:?}").into());
                }
            }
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
        Ok(())
    }

    /// Guards: A length is written as CHAT writes a timed pause (seconds below a minute, minutes
    ///   and two-digit seconds from a minute up, hours as minutes, the fraction's trailing zeros
    ///   dropped with one digit kept), and the written spelling is admitted back as the same pause.
    /// Kind: wire
    /// Not a type: `PauseLength` bounds the length and `from_length` is the only writer, but the
    ///   exact characters it writes are a serialization choice, and that `TimedPause::new` reads
    ///   them back to the same projection is the agreement of two computations.
    /// State: none
    /// Concurrency: none
    #[test]
    fn a_length_is_written_once_and_read_back_as_itself() -> Result<(), Box<dyn std::error::Error>>
    {
        for (millis, written) in [
            (0, "0.0"),
            (250, "0.25"),
            (5_000, "5.0"),
            (1_005, "1.005"),
            (59_900, "59.9"),
            (60_000, "1:00.0"),
            (61_005, "1:01.005"),
            (3_599_999, "59:59.999"),
            (3_600_000, "60:00.0"),
            (4_500_500, "75:00.5"),
            (4_294_967_295_999, "71582788:15.999"),
        ] {
            let length = PauseLength::from_millis(millis)?;
            assert_eq!(length.total_millis(), millis);
            let built = TimedPause::from_length(length);
            assert_eq!(built.as_str(), written);
            assert_eq!(built.total_millis(), Some(millis));
            assert_eq!(TimedPause::new(written)?, built, "{written}");
        }
        assert_eq!(
            TimedPause::from_length(PauseLength::from_whole_seconds(90)).as_str(),
            "1:30.0"
        );
        assert_eq!(
            PauseLength::from_millis(4_294_967_296_000),
            Err(PauseLengthBeyondProjection {
                millis: 4_294_967_296_000
            })
        );
        Ok(())
    }
}

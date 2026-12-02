//! Typed time values for `@Time Duration` and `@Time Start` headers.
//!
//! Shared types: [`TimeValue`] represents a single parsed time point,
//! [`TimeSegment`] represents a single time or a range, and both are
//! re-used by `@Time Duration`, `@Time Start`, and the `%tim` tier.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Time_Duration_Header>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Time_Start_Header>

use crate::model::{HeaderText, NonEmptyString};
use smol_str::SmolStr;
use talkbank_derive::{SemanticEq, SpanShift, ValidationTagged};

// ---------------------------------------------------------------------------
// Shared structured time types
// ---------------------------------------------------------------------------

/// A single parsed time point (e.g. `01:23:45` or `23:45.678`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, SemanticEq, SpanShift)]
pub struct TimeValue {
    /// Hours component (0 for `MM:SS` format).
    #[span_shift(skip)]
    pub hours: u32,
    /// Minutes component.
    #[span_shift(skip)]
    pub minutes: u32,
    /// Seconds component.
    #[span_shift(skip)]
    pub seconds: u32,
    /// Optional milliseconds component.
    #[span_shift(skip)]
    pub millis: Option<u32>,
}

impl TimeValue {
    /// Returns true if every component is a legal clock value: hours 0-23,
    /// minutes 0-59, seconds 0-59, milliseconds 0-999.
    ///
    /// CLAN's `@t<hh:mm:ss>` time template treats these fields as clock values,
    /// not free integers: verified empirically, CLAN `check` reports error 35
    /// ("illegal time representation") for `25:00:00`, `12:60:00`, `12:00:60`,
    /// and `99:99:99`, while accepting `23:59:59`. A well-formed shape can still
    /// carry an out-of-range component, so this is checked separately from the
    /// depfile-pattern (shape) check.
    #[must_use]
    pub fn is_in_clock_range(&self) -> bool {
        self.hours <= 23
            && self.minutes <= 59
            && self.seconds <= 59
            && self.millis.is_none_or(|m| m <= 999)
    }
}

/// A time segment: either a single time or a range of two times.
#[derive(Debug, Clone, PartialEq, Eq, Hash, SemanticEq, SpanShift)]
pub enum TimeSegment {
    /// A single time point (e.g. `01:23:45`).
    Single(TimeValue),
    /// A range between two time points (e.g. `00:00:00-01:30:00`).
    Range {
        /// Start of the range.
        start: TimeValue,
        /// End of the range.
        end: TimeValue,
    },
}

// ---------------------------------------------------------------------------
// TimeDurationValue
// ---------------------------------------------------------------------------

/// Duration value from `@Time Duration`.
///
/// Formats: `HH:MM:SS`, `HH:MM:SS-HH:MM:SS`, `HH:MM-HH:MM`,
/// comma-separated combinations, and ranges with `;` separator.
///
/// Reference: <https://talkbank.org/0info/manuals/CHAT.html#Time_Duration_Header>
/// Constructors own agreement between text and time components.
///
/// ```compile_fail
/// use talkbank_model::model::TimeDurationValue;
/// let value = TimeDurationValue::Parsed {
///     segments: Vec::new(), raw: "25:00:00".into(),
/// };
/// assert!(value.has_out_of_range_component());
/// ```
#[derive(Clone, PartialEq, Eq, Hash, SemanticEq, SpanShift)]
pub struct TimeDurationValue {
    state: TimeDurationState,
}

impl std::fmt::Debug for TimeDurationValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(&self.state, f)
    }
}

impl crate::model::ValidationTagged for TimeDurationValue {
    fn validation_tag(&self) -> crate::model::ValidationTag {
        crate::model::ValidationTagged::validation_tag(&self.state)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, SemanticEq, SpanShift, ValidationTagged)]
enum TimeDurationState {
    /// Successfully parsed time duration with structured segments.
    Parsed {
        /// Structured time segments extracted from the text.
        #[span_shift(skip)]
        segments: ParsedDurationSegments,
        /// Policy facts computed when the segments were admitted.
        #[semantic_eq(skip)]
        #[span_shift(skip)]
        assessment: HeaderTimeAssessment,
        /// Original text preserved for roundtrip.
        #[semantic_eq(skip)]
        #[span_shift(skip)]
        raw: SmolStr,
    },
    /// Unrecognized nonempty value preserved for validation.
    Unsupported(NonEmptyString),
}

/// Refusal evidence issued only after duration shape and clock assessment.
/// Its text cannot be detached from the assessed value or replaced by a caller.
pub(crate) struct InvalidTimeDuration<'a> {
    text: &'a str,
}

impl<'a> InvalidTimeDuration<'a> {
    pub(crate) const fn into_text(self) -> &'a str {
        self.text
    }
}

impl TimeDurationValue {
    /// Assess shape and clock range, issuing a refusal for an invalid value.
    pub(crate) fn invalidity(&self) -> Option<InvalidTimeDuration<'_>> {
        let text = match &self.state {
            TimeDurationState::Parsed { assessment, .. } if assessment.accepted() => return None,
            TimeDurationState::Parsed { raw, .. } => raw.as_str(),
            TimeDurationState::Unsupported(raw) => raw.as_str(),
        };
        Some(InvalidTimeDuration { text })
    }

    /// Parse CHAT time duration content.
    ///
    /// The text is parsed or retained as unsupported; a duration header with
    /// nothing after its colon is `Header::EmptyContent`, never this value.
    /// Every comma-separated segment must parse; an empty or malformed segment
    /// retains the entire value as unsupported rather than exposing a partial list.
    #[must_use]
    pub fn from_content(value: HeaderText<'_>) -> Self {
        let state = match ParsedDurationSegments::parse(value.as_str()) {
            Some((segments, assessment)) => TimeDurationState::Parsed {
                segments,
                assessment,
                raw: SmolStr::from(value.as_str()),
            },
            None => TimeDurationState::Unsupported(value.as_non_empty().into_owned()),
        };
        Self { state }
    }

    /// Returns the time duration as a string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        match &self.state {
            TimeDurationState::Parsed { raw, .. } => raw.as_str(),
            TimeDurationState::Unsupported(s) => s.as_str(),
        }
    }

    /// Returns the structured segments (empty for unsupported text).
    #[must_use]
    pub fn segments(&self) -> &[TimeSegment] {
        match &self.state {
            TimeDurationState::Parsed { segments, .. } => segments.as_slice(),
            TimeDurationState::Unsupported(_) => &[],
        }
    }

    /// Returns true if any parsed time component is outside clock range
    /// (hours 0-23, minutes/seconds 0-59), except that a range's end may be
    /// exactly `24:00` or `24:00:00`, the end of the day (a start never may,
    /// and no other hour-24 time is in range). The shape may be well-formed
    /// (`HH:MM:SS`) yet carry impossible values like `99:99:99`; CLAN flags
    /// these as error 35 ("illegal time representation"), so this is a separate
    /// check from [`violates_depfile_pattern`](Self::violates_depfile_pattern).
    #[must_use]
    pub const fn has_out_of_range_component(&self) -> bool {
        matches!(
            &self.state,
            TimeDurationState::Parsed {
                assessment: HeaderTimeAssessment {
                    bounds: ClockBounds::OutOfRange,
                    ..
                },
                ..
            }
        )
    }

    /// Returns true when a structurally-parseable duration does not match
    /// any of the three patterns that CLAN's authoritative `depfile.cut`
    /// declares legal for `@Time Duration`:
    ///
    /// ```text
    /// @t<hh:mm-hh:mm>  @t<hh:mm:ss-hh:mm:ss>  @t<hh:mm:ss>
    /// ```
    ///
    /// Concretely, the raw text must be exactly one of:
    ///
    /// - `HH:MM:SS`
    /// - `HH:MM-HH:MM`
    /// - `HH:MM:SS-HH:MM:SS`
    ///
    /// Anything else, semicolon separator, comma-joined multi-segment
    /// values, `MM:SS` two-component form, is rejected by CLAN CHECK,
    /// and this predicate mirrors that. Unsupported text has no parsed shape,
    /// so this method returns `false` for it.
    ///
    /// The clock template accepts both one-digit and two-digit components.
    #[must_use]
    pub const fn violates_depfile_pattern(&self) -> bool {
        matches!(
            &self.state,
            TimeDurationState::Parsed {
                assessment: HeaderTimeAssessment {
                    template: TemplateFit::Outside,
                    ..
                },
                ..
            }
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum TemplateFit {
    Fits,
    Outside,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum ClockBounds {
    InRange,
    OutOfRange,
}

impl ClockBounds {
    fn of(value: TimeValue) -> Self {
        if value.is_in_clock_range() {
            Self::InRange
        } else {
            Self::OutOfRange
        }
    }

    /// The bounds of a range's end. Besides every in-range clock time, an end
    /// may be exactly `24:00` (or `24:00:00`): the end of the day, as ISO 8601
    /// writes it, so a day-long recording reads `00:00-24:00` (maintainer
    /// ruling, 2026-12-02). Only an end may be 24:00; a start never is, and no
    /// other hour-24 time is.
    fn of_range_end(value: TimeValue) -> Self {
        match value {
            TimeValue {
                hours: 24,
                minutes: 0,
                seconds: 0,
                millis: None,
            } => Self::InRange,
            _ => Self::of(value),
        }
    }

    const fn combine(self, other: Self) -> Self {
        match (self, other) {
            (Self::InRange, Self::InRange) => Self::InRange,
            (Self::OutOfRange, _) | (_, Self::OutOfRange) => Self::OutOfRange,
        }
    }
}

/// The template and component bounds are independent facts about parsed text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct HeaderTimeAssessment {
    template: TemplateFit,
    bounds: ClockBounds,
}

impl HeaderTimeAssessment {
    const fn accepted(self) -> bool {
        matches!(
            self,
            Self {
                template: TemplateFit::Fits,
                bounds: ClockBounds::InRange
            }
        )
    }
}

/// Parse comma-separated time segments from a duration string.
/// Complete, nonempty segment admission. No mutable view can empty this proof.
#[derive(Clone, PartialEq, Eq, Hash, SemanticEq)]
struct ParsedDurationSegments(Box<[TimeSegment]>);

impl ParsedDurationSegments {
    fn parse(duration: &str) -> Option<(Self, HeaderTimeAssessment)> {
        let mut parts = duration.split(',');
        let (first, mut assessment) = parse_duration_segment(parts.next()?)?;
        let mut segments = vec![first];
        for part in parts {
            let (segment, observed) = parse_duration_segment(part)?;
            assessment.template = TemplateFit::Outside;
            assessment.bounds = assessment.bounds.combine(observed.bounds);
            segments.push(segment);
        }
        Some((Self(segments.into_boxed_slice()), assessment))
    }

    fn as_slice(&self) -> &[TimeSegment] {
        &self.0
    }
}

impl std::fmt::Debug for ParsedDurationSegments {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(&self.0, f)
    }
}

fn parse_duration_segment(text: &str) -> Option<(TimeSegment, HeaderTimeAssessment)> {
    let segment = text.trim();
    let outer_fit = if segment.len() == text.len() {
        TemplateFit::Fits
    } else {
        TemplateFit::Outside
    };
    if let Some((left, right)) = segment.split_once('-') {
        return parse_duration_range(left, right, outer_fit);
    }
    if let Some((left, right)) = segment.split_once(';') {
        return parse_duration_range(left, right, TemplateFit::Outside);
    }
    let point = HeaderTimeReading::parse(segment, TimePairMeaning::MinutesSeconds)?;
    let template = match point.spelling {
        TimeSpelling::ThreeFields => outer_fit,
        TimeSpelling::TwoFields | TimeSpelling::Outside => TemplateFit::Outside,
    };
    Some((
        TimeSegment::Single(point.value),
        HeaderTimeAssessment {
            template,
            bounds: ClockBounds::of(point.value),
        },
    ))
}

fn parse_duration_range(
    left: &str,
    right: &str,
    outer_fit: TemplateFit,
) -> Option<(TimeSegment, HeaderTimeAssessment)> {
    let start = HeaderTimeReading::parse(left, TimePairMeaning::HoursMinutes)?;
    let end = HeaderTimeReading::parse(right, TimePairMeaning::HoursMinutes)?;
    let template = match (start.spelling, end.spelling) {
        (TimeSpelling::TwoFields, TimeSpelling::TwoFields)
        | (TimeSpelling::ThreeFields, TimeSpelling::ThreeFields) => outer_fit,
        (TimeSpelling::Outside, _)
        | (_, TimeSpelling::Outside)
        | (TimeSpelling::TwoFields, TimeSpelling::ThreeFields)
        | (TimeSpelling::ThreeFields, TimeSpelling::TwoFields) => TemplateFit::Outside,
    };
    Some((
        TimeSegment::Range {
            start: start.value,
            end: end.value,
        },
        HeaderTimeAssessment {
            template,
            bounds: ClockBounds::of(start.value).combine(ClockBounds::of_range_end(end.value)),
        },
    ))
}

/// Parse a single `HH:MM:SS`, `MM:SS`, bare `SS`, or any with `.mmm` millis.
///
/// depfile.cut defines `@t<ss>` (bare seconds) as valid for `%tim`, so we
/// accept 1-part, 2-part, and 3-part time values.
#[must_use]
pub(crate) fn parse_time_value(s: &str) -> Option<TimeValue> {
    let point = WrittenTimePoint::parse(s, |field| field.parse().ok())?;
    Some(point.into_time(TimePairMeaning::MinutesSeconds, std::convert::identity))
}

/// The owning time field selects the meaning before components are constructed.
/// A two-component duration endpoint cannot silently inherit `%tim` semantics.
#[derive(Clone, Copy)]
enum TimePairMeaning {
    HoursMinutes,
    MinutesSeconds,
}

/// The numeric point and the shape of the source that produced it.
struct HeaderTimeReading {
    value: TimeValue,
    spelling: TimeSpelling,
}

impl HeaderTimeReading {
    fn parse(text: &str, pair: TimePairMeaning) -> Option<Self> {
        let point = WrittenTimePoint::parse(text, HeaderTimeField::read)?;
        Some(Self {
            spelling: point.spelling(),
            value: point.into_time(pair, |field| field.value),
        })
    }
}

/// Header-eligible arities, or a point outside all header templates.
#[derive(Clone, Copy)]
enum TimeSpelling {
    TwoFields,
    ThreeFields,
    Outside,
}

impl TimeSpelling {
    fn with_fields<const N: usize>(self, fields: [&HeaderTimeField; N]) -> Self {
        if fields
            .into_iter()
            .all(|field| field.fit == TemplateFit::Fits)
        {
            self
        } else {
            Self::Outside
        }
    }
}

/// The numeric field and its fit to the header template, read from one token.
struct HeaderTimeField {
    value: u32,
    fit: TemplateFit,
}

impl HeaderTimeField {
    fn read(field: &str) -> Option<Self> {
        let value = field.parse().ok()?;
        // A successful u32 conversion has only ASCII digits and an optional
        // plus sign. The CHECK clock template accepts one or two digits.
        let fit = if field.starts_with('+') || field.len() > 2 {
            TemplateFit::Outside
        } else {
            TemplateFit::Fits
        };
        Some(Self { value, fit })
    }
}

/// A complete point read with the field evidence its destination requests.
struct WrittenTimePoint<Field> {
    components: TimeComponents<Field>,
    millis: Option<u32>,
}

/// Complete components, admitted before assigning field-specific units.
enum TimeComponents<Field> {
    Seconds(Field),
    Pair(Field, Field),
    HoursMinutesSeconds(Field, Field, Field),
}

impl<Field> WrittenTimePoint<Field> {
    fn parse(text: &str, read: impl Fn(&str) -> Option<Field>) -> Option<Self> {
        let (fields, millis) = match text.split_once('.') {
            Some((fields, millis)) => (fields, Some(millis.parse().ok()?)),
            None => (text, None),
        };
        let mut parts = fields.split(':');
        let leading = read(parts.next()?)?;
        let components = match (parts.next(), parts.next(), parts.next()) {
            (None, None, None) => TimeComponents::Seconds(leading),
            (Some(second), None, None) => TimeComponents::Pair(leading, read(second)?),
            (Some(second), Some(third), None) => {
                TimeComponents::HoursMinutesSeconds(leading, read(second)?, read(third)?)
            }
            _ => return None,
        };
        Some(Self { components, millis })
    }

    fn into_time(self, pair: TimePairMeaning, value: impl Fn(Field) -> u32) -> TimeValue {
        let Self { components, millis } = self;
        let (hours, minutes, seconds) = match components {
            TimeComponents::Seconds(seconds) => (0, 0, value(seconds)),
            TimeComponents::Pair(first, second) => match pair {
                TimePairMeaning::HoursMinutes => (value(first), value(second), 0),
                TimePairMeaning::MinutesSeconds => (0, value(first), value(second)),
            },
            TimeComponents::HoursMinutesSeconds(hours, minutes, seconds) => {
                (value(hours), value(minutes), value(seconds))
            }
        };
        TimeValue {
            hours,
            minutes,
            seconds,
            millis,
        }
    }
}

impl WrittenTimePoint<HeaderTimeField> {
    fn spelling(&self) -> TimeSpelling {
        if self.millis.is_some() {
            return TimeSpelling::Outside;
        }
        match &self.components {
            TimeComponents::Seconds(_) => TimeSpelling::Outside,
            TimeComponents::Pair(first, second) => {
                TimeSpelling::TwoFields.with_fields([first, second])
            }
            TimeComponents::HoursMinutesSeconds(hours, minutes, seconds) => {
                TimeSpelling::ThreeFields.with_fields([hours, minutes, seconds])
            }
        }
    }
}

crate::header_content_admission!(TimeDurationValue, render, schema);

// ---------------------------------------------------------------------------
// TimeStartValue
// ---------------------------------------------------------------------------

/// Starting time value from `@Time Start`.
///
/// Formats: `MM:SS`, `HH:MM:SS`, or either with `.mmm` milliseconds.
///
/// Reference: <https://talkbank.org/0info/manuals/CHAT.html#Time_Start_Header>
/// Constructors own agreement between text and time components.
///
/// ```compile_fail
/// use talkbank_model::model::TimeStartValue;
/// let value = TimeStartValue::Parsed {
///     hours: 0, minutes: 0, seconds: 0, millis: None,
///     raw: "25:00:00".into(),
/// };
/// assert_eq!(Ok(value), TimeStartValue::try_new(value.as_str()));
/// ```
#[derive(Clone, PartialEq, Eq, Hash, SemanticEq, SpanShift)]
pub struct TimeStartValue {
    state: TimeStartState,
}

impl std::fmt::Debug for TimeStartValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(&self.state, f)
    }
}

impl crate::model::ValidationTagged for TimeStartValue {
    fn validation_tag(&self) -> crate::model::ValidationTag {
        crate::model::ValidationTagged::validation_tag(&self.state)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, SemanticEq, SpanShift, ValidationTagged)]
enum TimeStartState {
    /// Successfully parsed time start.
    Parsed {
        /// The numeric point admitted from the source.
        #[span_shift(skip)]
        clock: TimeValue,
        /// Policy facts computed as the point was admitted.
        #[semantic_eq(skip)]
        #[span_shift(skip)]
        assessment: HeaderTimeAssessment,
        /// Original text preserved for roundtrip.
        #[semantic_eq(skip)]
        #[span_shift(skip)]
        raw: SmolStr,
    },
    /// Unrecognized nonempty value preserved for validation.
    Unsupported(NonEmptyString),
}

/// Refusal evidence issued only by the time-start assessment.
/// The borrowed text stays associated with the value that was assessed.
pub(crate) struct InvalidTimeStart<'a> {
    text: &'a str,
}

impl<'a> InvalidTimeStart<'a> {
    pub(crate) const fn into_text(self) -> &'a str {
        self.text
    }
}

impl TimeStartValue {
    /// Assess syntax and clock bounds without discarding recovery text.
    pub(crate) fn invalidity(&self) -> Option<InvalidTimeStart<'_>> {
        let text = match &self.state {
            TimeStartState::Parsed { assessment, .. } if assessment.accepted() => return None,
            TimeStartState::Parsed { raw, .. } => raw.as_str(),
            TimeStartState::Unsupported(raw) => raw.as_str(),
        };
        Some(InvalidTimeStart { text })
    }

    /// Parse CHAT time start content (`MM:SS`, `HH:MM:SS`, or either with
    /// `.mmm`).
    ///
    /// The text is parsed or retained as unsupported; a start header with
    /// nothing after its colon is `Header::EmptyContent`, never this value.
    #[must_use]
    pub fn from_content(value: HeaderText<'_>) -> Self {
        let state = match HeaderTimeReading::parse(value.as_str(), TimePairMeaning::MinutesSeconds)
        {
            Some(reading) => TimeStartState::Parsed {
                clock: reading.value,
                assessment: HeaderTimeAssessment {
                    template: match reading.spelling {
                        TimeSpelling::TwoFields | TimeSpelling::ThreeFields => TemplateFit::Fits,
                        TimeSpelling::Outside => TemplateFit::Outside,
                    },
                    bounds: ClockBounds::of(reading.value),
                },
                raw: SmolStr::from(value.as_str()),
            },
            None => TimeStartState::Unsupported(value.as_non_empty().into_owned()),
        };
        Self { state }
    }

    /// Parsed components, absent for unsupported text.
    /// The returned copy cannot change the source value's classification.
    #[must_use]
    pub const fn time(&self) -> Option<TimeValue> {
        match &self.state {
            TimeStartState::Parsed { clock, .. } => Some(*clock),
            TimeStartState::Unsupported(_) => None,
        }
    }

    /// Returns the time start as a string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        match &self.state {
            TimeStartState::Parsed { raw, .. } => raw.as_str(),
            TimeStartState::Unsupported(s) => s.as_str(),
        }
    }

    /// Returns true when a structurally-parseable start time does not
    /// match either of the two patterns that CLAN's authoritative
    /// `depfile.cut` declares legal for `@Time Start`:
    ///
    /// ```text
    /// @t<hh:mm:ss>  @t<mm:ss>
    /// ```
    ///
    /// Concretely, the raw text must be exactly one of:
    ///
    /// - `HH:MM:SS`
    /// - `MM:SS`
    ///
    /// Anything else, millisecond suffix, range form, bare seconds,
    /// is rejected by CLAN CHECK. Unsupported text has no parsed shape,
    /// so this method returns `false` for it.
    #[must_use]
    pub const fn violates_depfile_pattern(&self) -> bool {
        matches!(
            &self.state,
            TimeStartState::Parsed {
                assessment: HeaderTimeAssessment {
                    template: TemplateFit::Outside,
                    ..
                },
                ..
            }
        )
    }
}

crate::header_content_admission!(TimeStartValue, render, schema);

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests;

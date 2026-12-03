//! Typed age value for `@ID` header field 4.
//!
//! Format: `years;months.days` (e.g., `3;06.15`, `2;08`, `1;04.`).
//!
//! Reference: <https://talkbank.org/0info/manuals/CHAT.html#Age_Field>

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use smol_str::SmolStr;
use talkbank_derive::{SemanticEq, SpanShift};

/// Age string recorded in `@ID` (field 4, format `years;months.days`).
///
/// An age read from text holds typed parts (whole years, then months 0 to
/// 11 and days 0 to 30) together with the text it was read from. Text whose
/// parts are not digits, or are too large to hold, is kept as unreadable;
/// text whose months or days lie outside those ranges is kept as out of
/// range; both are kept byte for byte so validation can report them (E517).
///
/// Reference: <https://talkbank.org/0info/manuals/CHAT.html#Age_Field>
///
/// Parsed components cannot be paired with unrelated serialized text.
///
/// ```compile_fail
/// use talkbank_model::model::AgeValue;
/// let contradictory = AgeValue::Valid {
///     years: 1, months: Some(0), days: None, raw: "60;00.".into(),
/// };
/// ```
#[derive(Clone, PartialEq, Eq, Hash, SemanticEq, SpanShift)]
pub struct AgeValue {
    state: AgeState,
}

/// The months of an age past its whole years: 0 to 11 (Franklin's ruling,
/// 2026-12-03: "Months 0-11, days 0-30"). Admit one with
/// `AgeMonthPart::new(months)` (an `Option`) or `TryFrom<u8>`.
pub type AgeMonthPart = deranged::RangedU8<0, 11>;

/// The days of an age past its whole years and months: 0 to 30.
pub type AgeDayPart = deranged::RangedU8<0, 30>;

/// How much of an age is written past its years. Days come only with
/// months, so "days without months" has no variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, SemanticEq)]
pub enum AgePrecision {
    /// Whole years only (`2;`).
    Years,
    /// Years and months (`2;06.`).
    Months(AgeMonthPart),
    /// Years, months and days (`2;06.15`).
    MonthsAndDays(AgeMonthPart, AgeDayPart),
}

/// The typed parts of an age: whole years and how precise the rest is.
/// The one representation, built by both the text reader and the parts
/// builder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, SemanticEq, SpanShift)]
pub struct AgeComponents {
    #[span_shift(skip)]
    years: u16,
    #[span_shift(skip)]
    precision: AgePrecision,
}

impl AgeComponents {
    /// Declared whole years.
    #[must_use]
    pub const fn years(&self) -> u16 {
        self.years
    }
    /// How much past the years is declared.
    #[must_use]
    pub const fn precision(&self) -> AgePrecision {
        self.precision
    }
    /// Declared months, or absence when only years are written.
    #[must_use]
    pub const fn months(&self) -> Option<AgeMonthPart> {
        match self.precision {
            AgePrecision::Years => None,
            AgePrecision::Months(months) | AgePrecision::MonthsAndDays(months, _) => Some(months),
        }
    }
    /// Declared days, or absence when they are not written.
    #[must_use]
    pub const fn days(&self) -> Option<AgeDayPart> {
        match self.precision {
            AgePrecision::Years | AgePrecision::Months(_) => None,
            AgePrecision::MonthsAndDays(_, days) => Some(days),
        }
    }
}

/// Why an `@ID` age is invalid; each is reported as E517.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgeProblem {
    /// Not `years;months.days` in digits that fit: no semicolon, a letter,
    /// days without months, or a part too large to hold.
    Unreadable,
    /// Months above 11 or days above 30.
    OutOfRange,
    /// Readable parts, but not spelled `Y;`, `Y;MM.` or `Y;MM.DD` with
    /// two-digit months and days (CLAN's depfile patterns).
    Spelling,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum AgeSpelling {
    YearsOnly,
    MonthsOnly,
    MonthsAndDays {
        month_width: usize,
        day_width: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, SemanticEq, SpanShift)]
enum AgeState {
    Valid {
        components: AgeComponents,
        #[semantic_eq(skip)]
        #[span_shift(skip)]
        spelling: AgeSpelling,
        #[semantic_eq(skip)]
        #[span_shift(skip)]
        raw: SmolStr,
    },
    /// Readable digits whose months or days are outside the ruled ranges.
    OutOfRange(String),
    Unsupported(String),
}

impl std::fmt::Debug for AgeValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.state {
            AgeState::Valid {
                components, raw, ..
            } => f
                .debug_struct("Valid")
                .field("years", &components.years)
                .field("months", &components.months().map(|months| months.get()))
                .field("days", &components.days().map(|days| days.get()))
                .field("raw", raw)
                .finish(),
            AgeState::OutOfRange(raw) => f.debug_tuple("OutOfRange").field(raw).finish(),
            AgeState::Unsupported(raw) => f.debug_tuple("Unsupported").field(raw).finish(),
        }
    }
}

/// An age component whose text is not digits, or whose digits do not fit
/// in `u8`. One variant: neither can be stored, and the unreadable state
/// keeps the original text byte for byte either way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Unrepresentable;

/// Parse one `;`/`.` separated age component: absent (`Ok(None)`, legal:
/// `1;` has no months, `2;08.` no days), digits that fit `u8`, or
/// [`Unrepresentable`].
fn age_component(text: &str) -> Result<Option<u8>, Unrepresentable> {
    if text.is_empty() {
        return Ok(None);
    }
    if !text.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Unrepresentable);
    }
    // All digits, so `parse` fails only above `u8::MAX`.
    text.parse::<u8>().map(Some).map_err(|_| Unrepresentable)
}

/// What the numbers of an age's text amount to, before the range rule.
enum ReadParts {
    /// Parts within the ruled ranges.
    InRange(AgePrecision),
    /// A month above 11 or a day above 30.
    OutOfRange,
    /// Days written without months.
    DaysWithoutMonths,
}

/// Admit read months and days as typed parts: the range rule lives here,
/// once, for every age read from text.
fn read_parts(months: Option<u8>, days: Option<u8>) -> ReadParts {
    let months = months.map(|months| AgeMonthPart::new(months).ok_or(()));
    let days = days.map(|days| AgeDayPart::new(days).ok_or(()));
    match (months, days) {
        (None, None) => ReadParts::InRange(AgePrecision::Years),
        (None, Some(_)) => ReadParts::DaysWithoutMonths,
        (Some(Ok(months)), None) => ReadParts::InRange(AgePrecision::Months(months)),
        (Some(Ok(months)), Some(Ok(days))) => {
            ReadParts::InRange(AgePrecision::MonthsAndDays(months, days))
        }
        (Some(Err(())), _) | (Some(Ok(_)), Some(Err(()))) => ReadParts::OutOfRange,
    }
}

impl AgeState {
    fn from_text(value: &str) -> Self {
        let unsupported = || Self::Unsupported(value.to_string());
        let Some((years_str, rest)) = value.split_once(';') else {
            return unsupported();
        };
        if years_str.is_empty() || !years_str.bytes().all(|b| b.is_ascii_digit()) {
            return unsupported();
        }
        let Ok(years) = years_str.parse::<u16>() else {
            return unsupported();
        };
        let (months, days, spelling) = match rest.split_once('.') {
            Some((months_str, days_str)) => {
                match (age_component(months_str), age_component(days_str)) {
                    (Ok(months), Ok(days)) => (
                        months,
                        days,
                        AgeSpelling::MonthsAndDays {
                            month_width: months_str.len(),
                            day_width: days_str.len(),
                        },
                    ),
                    _ => return unsupported(),
                }
            }
            None => match age_component(rest) {
                Ok(months) => (
                    months,
                    None,
                    if rest.is_empty() {
                        AgeSpelling::YearsOnly
                    } else {
                        AgeSpelling::MonthsOnly
                    },
                ),
                Err(Unrepresentable) => return unsupported(),
            },
        };
        match read_parts(months, days) {
            ReadParts::InRange(precision) => Self::Valid {
                components: AgeComponents { years, precision },
                spelling,
                raw: SmolStr::from(value),
            },
            ReadParts::OutOfRange => Self::OutOfRange(value.to_string()),
            ReadParts::DaysWithoutMonths => unsupported(),
        }
    }

    /// An admitted age of typed parts, in the spelling CLAN's depfile
    /// declares legal for that much precision: `Y;`, `Y;MM.` or `Y;MM.DD`.
    fn from_parts(years: u16, precision: AgePrecision) -> Self {
        let (spelling, raw) = match precision {
            AgePrecision::Years => (
                AgeSpelling::YearsOnly,
                smol_str::format_smolstr!("{years};"),
            ),
            AgePrecision::Months(months) => (
                AgeSpelling::MonthsAndDays {
                    month_width: 2,
                    day_width: 0,
                },
                smol_str::format_smolstr!("{years};{:02}.", months.get()),
            ),
            AgePrecision::MonthsAndDays(months, days) => (
                AgeSpelling::MonthsAndDays {
                    month_width: 2,
                    day_width: 2,
                },
                smol_str::format_smolstr!("{years};{:02}.{:02}", months.get(), days.get()),
            ),
        };
        Self::Valid {
            components: AgeComponents { years, precision },
            spelling,
            raw,
        }
    }
}

impl AgeValue {
    /// Read an age from its text: typed parts and spelling together, or
    /// the text kept as unreadable or out of range for validation to flag.
    #[must_use]
    pub fn from_text(value: &str) -> Self {
        Self {
            state: AgeState::from_text(value),
        }
    }

    /// An age of typed parts, written `Y;`, `Y;MM.` or `Y;MM.DD` (for
    /// example `20;`, `2;06.`, `2;06.15`).
    #[must_use]
    pub fn from_parts(years: u16, precision: AgePrecision) -> Self {
        Self {
            state: AgeState::from_parts(years, precision),
        }
    }

    /// The typed parts, or `None` for an unreadable or out-of-range age,
    /// which has no numeric projection.
    #[must_use]
    pub const fn components(&self) -> Option<&AgeComponents> {
        match &self.state {
            AgeState::Valid { components, .. } => Some(components),
            AgeState::OutOfRange(_) | AgeState::Unsupported(_) => None,
        }
    }

    /// Returns the age as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        match &self.state {
            AgeState::Valid { raw, .. } => raw.as_str(),
            AgeState::OutOfRange(s) | AgeState::Unsupported(s) => s.as_str(),
        }
    }

    /// Why this age is invalid, or `None` for a valid one: the one question
    /// validation asks (E517), answered by an exhaustive match.
    ///
    /// A readable age is spelled legally exactly when it matches one of the
    /// three patterns CLAN's `depfile.cut` declares for `@ID` field 4
    /// (`@d<yy;>  @d<yy;mm.>  @d<yy;mm.dd>`): `YY;`, `YY;MM.` or `YY;MM.DD`,
    /// with two-digit months and days. CLAN CHECK rejects other spellings
    /// as its error 34 ("Illegal date representation").
    #[must_use]
    pub const fn problem(&self) -> Option<AgeProblem> {
        match &self.state {
            AgeState::Unsupported(_) => Some(AgeProblem::Unreadable),
            AgeState::OutOfRange(_) => Some(AgeProblem::OutOfRange),
            AgeState::Valid { spelling, .. } => match spelling {
                AgeSpelling::YearsOnly => None,
                AgeSpelling::MonthsOnly => Some(AgeProblem::Spelling),
                AgeSpelling::MonthsAndDays {
                    month_width,
                    day_width,
                } => {
                    if *month_width == 2 && matches!(day_width, 0 | 2) {
                        None
                    } else {
                        Some(AgeProblem::Spelling)
                    }
                }
            },
        }
    }
}

impl std::fmt::Display for AgeValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl crate::model::WriteChat for AgeValue {
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        w.write_str(self.as_str())
    }
}

impl Serialize for AgeValue {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for AgeValue {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        Ok(Self::from_text(&s))
    }
}

impl JsonSchema for AgeValue {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "AgeValue".into()
    }

    fn json_schema(_generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({ "type": "string" })
    }
}

impl From<String> for AgeValue {
    fn from(value: String) -> Self {
        Self::from_text(&value)
    }
}

impl From<&str> for AgeValue {
    fn from(value: &str) -> Self {
        Self::from_text(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The parts of an age read back as plain numbers, for comparison.
    fn numbers(age: &AgeValue) -> Option<(u16, Option<u8>, Option<u8>)> {
        age.components().map(|parts| {
            (
                parts.years(),
                parts.months().map(|months| months.get()),
                parts.days().map(|days| days.get()),
            )
        })
    }

    /// Guards: An age built from typed parts is spelled in one of CLAN's depfile age patterns and
    ///   reads back through the parser as the same admitted age, so a writer never formats and
    ///   re-parses an age.
    /// Kind: wire
    /// Not a type: the parts are typed, but the `Y;`, `Y;MM.` and `Y;MM.DD` spellings are text
    ///   the parser and the depfile check must accept; each precision, both ends of each part's
    ///   range and the largest year go through the real `from_text`.
    /// State: none
    /// Concurrency: none
    #[test]
    fn age_from_parts_reads_back_through_the_parser() -> Result<(), Box<dyn std::error::Error>> {
        let mut built = Vec::new();
        for years in [0, 20, 60, u16::MAX] {
            built.push(AgeValue::from_parts(years, AgePrecision::Years));
            for months in [0, 6, 11] {
                let months = AgeMonthPart::try_from(months)?;
                built.push(AgeValue::from_parts(years, AgePrecision::Months(months)));
                for days in [0, 15, 30] {
                    let days = AgeDayPart::try_from(days)?;
                    built.push(AgeValue::from_parts(
                        years,
                        AgePrecision::MonthsAndDays(months, days),
                    ));
                }
            }
        }
        for age in built {
            let read = AgeValue::from_text(age.as_str());
            assert_eq!(read, age, "{age}");
            assert_eq!(read.problem(), None, "{age}");
        }
        assert_eq!(
            AgeValue::from_parts(20, AgePrecision::Years).as_str(),
            "20;"
        );
        assert_eq!(
            AgeValue::from_parts(
                2,
                AgePrecision::MonthsAndDays(AgeMonthPart::try_from(6)?, AgeDayPart::try_from(5)?)
            )
            .as_str(),
            "2;06.05"
        );
        Ok(())
    }

    /// An age component too large for its type must not come back as a
    /// different number: `2;300.` once parsed as two years and no months.
    /// Such text is kept byte for byte as unreadable, and the validator
    /// reports it.
    /// Guards: Overflowing age components remain unreadable with their original JSON bytes.
    /// Kind: boundary
    /// Not a type: `AgeValue` privately binds admitted components, spelling evidence and exact
    ///   source, with unreadable overflow retained explicitly. Outside decimal input must be
    ///   refused at numeric admission instead of manufacturing zero components.
    /// State: none
    /// Concurrency: none
    #[test]
    fn a_component_too_large_for_its_type_is_unsupported_not_zero()
    -> Result<(), Box<dyn std::error::Error>> {
        for text in [
            "2;300.",
            "2;300",
            "3;06.999",
            "1;256.",
            "1;06.256",
            "65536;",
            "65536;06.05",
            "999999999999999999999999;00.00",
        ] {
            let age = AgeValue::from_text(text);
            assert!(age.components().is_none(), "{text}");
            assert_eq!(age.as_str(), text);
            assert_eq!(age.problem(), Some(AgeProblem::Unreadable), "{text}");
            let wire = serde_json::to_string(&age)?;
            assert_eq!(wire, serde_json::to_string(text)?);
            let restored: AgeValue = serde_json::from_str(&wire)?;
            assert!(restored.components().is_none());
            assert_eq!(restored.as_str(), text);
        }
        Ok(())
    }

    /// Guards: The ruled ranges (months 0 to 11, days 0 to 30) are applied to every age read
    ///   from text, at both edges, and an out-of-range age keeps its text and JSON.
    /// Kind: policy
    /// Not a type: the parts are ranged types, but text from a file is outside them until read;
    ///   this checks that the reader sorts each edge to the right side and keeps the bytes.
    /// State: none
    /// Concurrency: none
    #[test]
    fn months_and_days_obey_the_ruled_ranges() -> Result<(), Box<dyn std::error::Error>> {
        for (text, expected) in [
            ("2;11.", (2, Some(11), None)),
            ("2;06.30", (2, Some(6), Some(30))),
            ("0;00.", (0, Some(0), None)),
            ("65535;11.30", (65535, Some(11), Some(30))),
        ] {
            let age = AgeValue::from_text(text);
            assert_eq!(numbers(&age), Some(expected), "{text}");
            assert_eq!(age.problem(), None, "{text}");
        }
        for text in [
            "2;12.",
            "2;45.",
            "2;06.31",
            "2;06.45",
            "2;99.99",
            "1;255.255",
        ] {
            let age = AgeValue::from_text(text);
            assert_eq!(age.problem(), Some(AgeProblem::OutOfRange), "{text}");
            assert!(age.components().is_none(), "{text}");
            let restored: AgeValue = serde_json::from_str(&serde_json::to_string(&age)?)?;
            assert_eq!(restored, age);
            assert_eq!(restored.as_str(), text);
        }
        Ok(())
    }

    /// Guards: Conventional age spellings retain years and genuine month/day absence.
    /// Kind: boundary
    /// Not a type: `AgeValue` privately binds admitted components, spelling evidence and exact
    ///   source. The raw semicolon and dot grammar must preserve these specific optional
    ///   components.
    /// State: none
    /// Concurrency: none
    #[test]
    fn conventional_ages_are_unaffected() {
        for (text, expected) in [
            ("3;06.15", (3, Some(6), Some(15))),
            ("2;08.", (2, Some(8), None)),
            ("1;", (1, None, None)),
            ("0;11.30", (0, Some(11), Some(30))),
        ] {
            let age = AgeValue::from_text(text);
            assert_eq!(numbers(&age), Some(expected), "{text}");
            assert_eq!(age.as_str(), text);
        }
    }

    /// Guards: Age spelling evidence preserves depfile width policy and exact JSON for accepted and
    ///   refused shapes; days written without months are unreadable.
    /// Kind: wire
    /// Not a type: `AgeValue` privately binds admitted components, spelling evidence and exact
    ///   source. Private source association prevents mutation, while external spelling widths and
    ///   output bytes remain observable choices.
    /// State: none
    /// Concurrency: none
    #[test]
    fn admitted_spelling_keeps_the_depfile_policy_and_wire()
    -> Result<(), Box<dyn std::error::Error>> {
        for (texts, problem) in [
            (&["1;", "2;08.", "3;06.15", "0003;00.00"][..], None),
            (
                &[
                    "1;.", "3;0", "2;06", "3;0.15", "3;06.5", "3;006.", "3;06.005",
                ][..],
                Some(AgeProblem::Spelling),
            ),
            (
                &[
                    "", ";", "x;", "1;x.", "1;00.x", "1;00.00.", "65536;", "1;.03", "2;.15",
                ][..],
                Some(AgeProblem::Unreadable),
            ),
        ] {
            for text in texts {
                let age = AgeValue::from_text(text);
                assert_eq!(age.problem(), problem, "{text}");
                assert_eq!(
                    age.components().is_some(),
                    problem != Some(AgeProblem::Unreadable),
                    "{text}"
                );
                assert_eq!(age.as_str(), *text);
                let restored: AgeValue = serde_json::from_str(&serde_json::to_string(&age)?)?;
                assert_eq!(restored, age);
            }
        }
        Ok(())
    }
}

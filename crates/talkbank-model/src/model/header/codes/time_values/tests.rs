use super::*;
use crate::model::BlankContent;

/// Guards: A standalone clock assigns numeric units by arity, retains fractional seconds,
///   and rejects incomplete, overflowing, or excess fields.
/// Kind: boundary
/// Not a type: The arity of an admitted clock fixes unit assignment. The parser must still
///   select arity and decode each external digit, including a one-field fraction. This
///   shared numeric lexer serves `%tim`, which permits spellings excluded from the headers.
/// State: none
/// Concurrency: none
#[test]
fn clock_point_retains_units_and_fraction() -> Result<(), Box<dyn std::error::Error>> {
    for (text, expected) in [
        ("01:23:45", (1, 23, 45, None)),
        ("23:45", (0, 23, 45, None)),
        ("45", (0, 0, 45, None)),
        ("45.678", (0, 0, 45, Some(678))),
        ("01:23:45.678", (1, 23, 45, Some(678))),
    ] {
        let time = parse_time_value(text).ok_or("clock point")?;
        assert_eq!(
            (time.hours, time.minutes, time.seconds, time.millis),
            expected,
            "{text}"
        );
    }
    for text in [
        "",
        ":",
        "1:",
        ":2",
        "1::3",
        "1:2:3:4",
        "4294967296",
        "1.2.3",
    ] {
        assert!(parse_time_value(text).is_none(), "{text:?}");
    }
    Ok(())
}

/// Guards: Malformed comma segments refuse the whole duration while preserving exact CHAT and JSON
///   bytes.
/// Kind: wire
/// Not a type: Private time states retain their source and completed components. An immutable state
///   rules out partial mutation, while delimiter admission and exact emitted bytes remain dynamic.
/// State: none
/// Concurrency: none
#[test]
fn duration_admission_requires_every_segment_and_preserves_rejected_text()
-> Result<(), Box<dyn std::error::Error>> {
    use crate::model::{SemanticEq, WriteChat};

    let clock =
        TimeDurationValue::try_new("00:00:00").map_err(|error| format!("nonempty: {error:?}"))?;
    // Blank text is no duration at all: the header carrying it is
    // `Header::EmptyContent`, so no route admits it as a value.
    assert_eq!(TimeDurationValue::try_new(" "), Err(BlankContent));
    for text in [
        ",",
        " , ",
        ",00:00:00",
        "00:00:00,",
        "00:00:00, ,01:00:00",
        "00:00:00,broken",
        "broken,00:00:00",
    ] {
        let value =
            TimeDurationValue::try_new(text).map_err(|error| format!("nonempty: {error:?}"))?;
        assert!(value.segments().is_empty(), "partial admission: {text:?}");
        assert!(!value.semantic_eq(&clock), "recovery became a clock");
        assert_eq!(
            value
                .invalidity()
                .ok_or("`invalidity` was None")?
                .into_text(),
            text
        );
        assert_eq!(value.to_chat_string(), text);
        let wire = serde_json::to_string(&value)?;
        assert_eq!(wire, serde_json::to_string(text)?);
        let restored: TimeDurationValue = serde_json::from_str(&wire)?;
        assert_eq!(restored, value);
        assert_eq!(restored.segments(), []);
    }
    // The order, delimiter and numbers of complete segments survive model JSON.
    let clock = |hours, minutes| TimeValue {
        hours,
        minutes,
        seconds: 0,
        millis: None,
    };
    for (text, expected) in [
        (
            " 00:00:00 , 01:00:00 ",
            vec![
                TimeSegment::Single(clock(0, 0)),
                TimeSegment::Single(clock(1, 0)),
            ],
        ),
        (
            "01:00:00, 02:00:00-03:00:00",
            vec![
                TimeSegment::Single(clock(1, 0)),
                TimeSegment::Range {
                    start: clock(2, 0),
                    end: clock(3, 0),
                },
            ],
        ),
        (
            "00:00-01:00,02:00;03:00",
            vec![
                TimeSegment::Range {
                    start: clock(0, 0),
                    end: clock(1, 0),
                },
                TimeSegment::Range {
                    start: clock(2, 0),
                    end: clock(3, 0),
                },
            ],
        ),
    ] {
        let wire = serde_json::to_string(text)?;
        let value: TimeDurationValue = serde_json::from_str(&wire)?;
        assert_eq!(value.segments(), expected);
        assert_eq!(value.to_chat_string(), text);
        assert_eq!(serde_json::to_string(&value)?, wire);
        assert!(value.violates_depfile_pattern());
        assert!(!value.has_out_of_range_component());
    }
    Ok(())
}

/// Guards: Time JSON import preserves depfile assessments, exact spellings and blank rejection.
/// Kind: wire
/// Not a type: Private time states retain their source and completed components. Serde reads
///   external strings. Both independent assessments and the emitted strings need concrete
///   controls, including an out-of-range component in a non-template spelling.
/// State: none
/// Concurrency: none
#[test]
fn wire_admission_preserves_clock_assessment_and_refuses_empty()
-> Result<(), Box<dyn std::error::Error>> {
    use crate::model::{SemanticEq, WriteChat};
    #[derive(Clone, Copy)]
    enum Reading {
        Accepted,
        OffTemplate,
        OutOfRange,
        Both,
        Unsupported,
    }

    use Reading::*;
    for (text, duration_status, start_status) in [
        ("00:00:00", Accepted, Accepted),
        ("23:59:59", Accepted, Accepted),
        ("25:00:00", OutOfRange, OutOfRange),
        ("12:60:00", OutOfRange, OutOfRange),
        ("12:00:60", OutOfRange, OutOfRange),
        ("17:30-18:00", Accepted, Unsupported),
        ("00:00:00-23:59:59", Accepted, Unsupported),
        ("00:00:00-25:00:00", OutOfRange, Unsupported),
        ("00:00:00-25:00", Both, Unsupported),
        ("00:00:00,25:00:00", Both, Unsupported),
        ("59:59", OffTemplate, Accepted),
        ("01:23:45.678", OffTemplate, OffTemplate),
        ("1:+2:03", OffTemplate, OffTemplate),
        ("1:2:+60", Both, Both),
        ("afternoon", Unsupported, Unsupported),
        (" 01:23:45 ", OffTemplate, Unsupported),
    ] {
        let wire = serde_json::to_string(text)?;
        let duration =
            TimeDurationValue::try_new(text).map_err(|error| format!("nonempty: {error:?}"))?;
        let restored: TimeDurationValue = serde_json::from_str(&wire)?;
        assert_eq!(restored, duration);
        assert!(restored.semantic_eq(&duration));
        assert_eq!(
            restored.invalidity().map(InvalidTimeDuration::into_text),
            (!matches!(duration_status, Accepted)).then_some(text),
            "{text}"
        );
        assert_eq!(
            restored.segments().is_empty(),
            matches!(duration_status, Unsupported)
        );
        assert_eq!(
            restored.violates_depfile_pattern(),
            matches!(duration_status, OffTemplate | Both)
        );
        assert_eq!(
            restored.has_out_of_range_component(),
            matches!(duration_status, OutOfRange | Both)
        );
        assert_eq!(serde_json::to_string(&restored)?, wire);
        assert_eq!(restored.to_chat_string(), text);
        let start =
            TimeStartValue::try_new(text).map_err(|error| format!("nonempty: {error:?}"))?;
        let restored: TimeStartValue = serde_json::from_str(&wire)?;
        assert_eq!(restored, start);
        assert!(restored.semantic_eq(&start));
        assert_eq!(
            restored.invalidity().map(InvalidTimeStart::into_text),
            (!matches!(start_status, Accepted)).then_some(text),
            "{text}"
        );
        assert_eq!(
            restored.time().is_none(),
            matches!(start_status, Unsupported)
        );
        assert_eq!(
            restored.violates_depfile_pattern(),
            matches!(start_status, OffTemplate | Both)
        );
        assert_eq!(serde_json::to_string(&restored)?, wire);
        assert_eq!(restored.to_chat_string(), text);
    }
    // An empty value is not a time value at all: the header carrying it is
    // `Header::EmptyContent`. The wire refuses it as the constructor does.
    assert_eq!(TimeStartValue::try_new(""), Err(BlankContent));
    assert!(serde_json::from_str::<TimeStartValue>("\"\"").is_err());
    assert!(serde_json::from_str::<TimeDurationValue>("\"\"").is_err());
    // Blank is refused the same way: whitespace alone is no content.
    assert_eq!(TimeStartValue::try_new(" \t"), Err(BlankContent));
    assert!(serde_json::from_str::<TimeStartValue>("\" \"").is_err());
    assert!(serde_json::from_str::<TimeDurationValue>("\" \"").is_err());
    for wire in ["0", "null", "[]", "{}"] {
        assert!(serde_json::from_str::<TimeDurationValue>(wire).is_err());
        assert!(serde_json::from_str::<TimeStartValue>(wire).is_err());
    }
    Ok(())
}

//! Authored clock values checked on the already validated reference models.

use std::path::Path;
use talkbank_model::model::dependent_tier::TimSegment;
use talkbank_model::model::{ChatFile, DependentTier, Header, TimeSegment, TimeValue};

pub(super) enum ClockClaim {
    Start(&'static str, TimeValue),
    Duration(&'static str, TimeSegment),
    Timing(&'static str, &'static [TimSegment]),
}

impl ClockClaim {
    pub(super) fn for_fixture(path: &Path) -> &'static [Self] {
        const SHORT_RANGE: TimeSegment = TimeSegment::Range {
            start: clock(17, 30, 0),
            end: clock(18, 0, 0),
        };
        const TIMING_TIER: &[TimSegment] = &[
            TimSegment::Single(clock(0, 0, 45)),
            TimSegment::Range {
                start: clock(1, 1, 30),
                end: clock(1, 2, 0),
            },
            TimSegment::Range {
                start: clock(0, 17, 30),
                end: clock(0, 18, 0),
            },
            TimSegment::Single(clock(0, 59, 59)),
        ];
        const CLOCK_CONTEXTS: &[ClockClaim] = &[
            ClockClaim::Start("59:59", clock(0, 59, 59)),
            ClockClaim::Duration("17:30-18:00", SHORT_RANGE),
            ClockClaim::Timing("45 01:01:30-01:02:00 17:30-18:00 59:59", TIMING_TIER),
        ];
        const TIME_AND_TYPES: &[ClockClaim] = &[
            ClockClaim::Start("8:30:31", clock(8, 30, 31)),
            ClockClaim::Duration("17:30-18:00", SHORT_RANGE),
        ];
        const SINGLE: &[ClockClaim] = &[ClockClaim::Duration(
            "23:59:59",
            TimeSegment::Single(clock(23, 59, 59)),
        )];
        const LONG_RANGE: &[ClockClaim] = &[ClockClaim::Duration(
            "00:00:00-23:59:59",
            TimeSegment::Range {
                start: clock(0, 0, 0),
                end: clock(23, 59, 59),
            },
        )];
        match path.file_name().and_then(|name| name.to_str()) {
            Some("clock-contexts.cha") => CLOCK_CONTEXTS,
            Some("headers-time-and-types.cha") => TIME_AND_TYPES,
            Some("time-duration-single.cha") => SINGLE,
            Some("time-duration-range.cha") => LONG_RANGE,
            _ => &[],
        }
    }

    pub(super) fn check(&self, files: [&ChatFile; 3], outputs: [&str; 2]) {
        let (prefix, text) = match self {
            Self::Start(text, expected) => {
                for file in files {
                    let Some(start) = file.headers().find_map(|header| {
                        if let Header::TimeStart { start } = header {
                            Some(start)
                        } else {
                            None
                        }
                    }) else {
                        panic!("missing authored time start");
                    };
                    assert_eq!(start.time(), Some(*expected));
                    assert_eq!(start.as_str(), *text);
                }
                ("@Time Start:	", *text)
            }
            Self::Duration(text, expected) => {
                for file in files {
                    let Some(duration) = file.headers().find_map(|header| {
                        if let Header::TimeDuration { duration } = header {
                            Some(duration)
                        } else {
                            None
                        }
                    }) else {
                        panic!("missing authored time duration");
                    };
                    assert_eq!(duration.segments(), std::slice::from_ref(expected));
                    assert_eq!(duration.as_str(), *text);
                }
                ("@Time Duration:	", *text)
            }
            Self::Timing(text, expected) => {
                for file in files {
                    let Some(tier) = file
                        .utterances()
                        .flat_map(|turn| &turn.dependent_tiers)
                        .find_map(|entry| {
                            if let DependentTier::Tim(tier) = &entry.tier {
                                Some(tier)
                            } else {
                                None
                            }
                        })
                    else {
                        panic!("missing authored timing tier");
                    };
                    assert_eq!(tier.segments(), *expected);
                    assert_eq!(tier.as_str(), *text);
                }
                ("%tim:	", *text)
            }
        };
        for output in outputs {
            assert_eq!(
                output.lines().find_map(|line| line.strip_prefix(prefix)),
                Some(text)
            );
        }
    }
}

const fn clock(hours: u32, minutes: u32, seconds: u32) -> TimeValue {
    TimeValue {
        hours,
        minutes,
        seconds,
        millis: None,
    }
}

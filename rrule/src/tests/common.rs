#![allow(dead_code, reason = "not every test file uses every helper")]

use crate::{RRule, RRuleError, RRuleSet, Unvalidated};
use jiff::ZonedDateTime;
use jiff::civil::date;
use jiff::tz::TimeZone;
use std::fmt::Debug;

/// A UTC date-time. Panics on a date that doesn't exist.
pub fn ymd_hms(
    year: i32,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
    second: u32,
) -> ZonedDateTime {
    zoned(&TimeZone::UTC, year, month, day, hour, minute, second)
}

/// A date-time in `tz`. Panics on a date that doesn't exist.
pub fn zoned(
    tz: &TimeZone,
    year: i32,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
    second: u32,
) -> ZonedDateTime {
    date(
        i16::try_from(year).unwrap(),
        i8::try_from(month).unwrap(),
        i8::try_from(day).unwrap(),
    )
    .at(
        i8::try_from(hour).unwrap(),
        i8::try_from(minute).unwrap(),
        i8::try_from(second).unwrap(),
        0,
    )
    .to_zoned_datetime(tz.clone())
    .unwrap()
}

/// A zone from the bundled time zone database.
pub fn tz(name: &str) -> TimeZone {
    TimeZone::get(name).unwrap()
}

pub fn test_recurring_rrule(
    rrule: RRule<Unvalidated>,
    limited: bool,
    dt_start: ZonedDateTime,
    expected_dates: &[ZonedDateTime],
) {
    let rrule_set = rrule
        .build(dt_start)
        .map_err(|e| match e {
            RRuleError::ParserError(e) => e.to_string(),
            RRuleError::ValidationError(e) => e.to_string(),
            RRuleError::IterError(e) => e,
        })
        .unwrap();
    let res = if limited {
        rrule_set.all(u16::MAX).dates
    } else {
        rrule_set.all_unchecked()
    };

    println!("Actual: {res:?}");
    println!("Expected: {expected_dates:?}");
    assert_eq!(
        res.len(),
        expected_dates.len(),
        "Expected number of returned dates to be equal to the expected"
    );

    for (actual, expected) in res.iter().zip(expected_dates) {
        assert_eq!(actual, expected);
    }
}

pub fn test_recurring_rrule_set(rrule_set: RRuleSet, expected_dates: &[ZonedDateTime]) {
    let res = rrule_set.all(u16::MAX).dates;

    println!("Actual: {res:?}");
    println!("Expected: {expected_dates:?}");
    assert_eq!(
        res.len(),
        expected_dates.len(),
        "Expected number of returned dates to be equal to the expected"
    );

    for (actual, expected) in res.iter().zip(expected_dates) {
        assert_eq!(actual, expected);
    }
}

/// Print and compare 2 lists of dates and panic it they are not the same.
///
/// `expected` holds RFC 3339 strings, like `1997-09-02T09:00:00-04:00`; both the instant
/// and the offset must match.
pub fn check_occurrences<S: AsRef<str> + Debug>(occurrences: &[ZonedDateTime], expected: &[S]) {
    let formatter =
        |dt: &ZonedDateTime| -> String { format!("    \"{}\",\n", crate::core::rfc3339(dt)) };
    println!(
        "Given: [\n{}]\nExpected: {:#?}",
        occurrences.iter().map(formatter).collect::<String>(),
        expected
    );
    assert_eq!(occurrences.len(), expected.len(), "List sizes don't match");
    for (given, expected) in occurrences.iter().zip(expected.iter()) {
        // Compare items and check if in the same offset/timezone
        assert_eq!(
            crate::core::rfc3339(given),
            expected.as_ref(),
            "Dates not in same timezone"
        );
    }
}

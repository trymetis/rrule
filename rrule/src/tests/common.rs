#![allow(dead_code, reason = "not every test file uses every helper")]

use crate::iter::rrule_iter::WasLimited;
use crate::{RRule, RRuleError, RRuleResult, RRuleSet, Unvalidated};
use jiff::civil::date;
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp, ZonedDateTime};
use std::fmt::Debug;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use tracing::{Event, Level, Metadata, span};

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
    assert_iter_from_matches(&rrule_set);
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
    assert_iter_from_matches(&rrule_set);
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

/// `all` and `all_unchecked` that first check [`RRuleSet::iter_from`] against the set, see
/// [`assert_iter_from_matches`]. Every fixture reads its occurrences through these.
pub trait CheckIterFrom {
    fn checked_all(self, limit: u16) -> RRuleResult;
    fn checked_all_unchecked(self) -> Vec<ZonedDateTime>;
}

impl CheckIterFrom for RRuleSet {
    fn checked_all(self, limit: u16) -> RRuleResult {
        assert_iter_from_matches(&self);
        self.all(limit)
    }

    fn checked_all_unchecked(self) -> Vec<ZonedDateTime> {
        assert_iter_from_matches(&self);
        self.all_unchecked()
    }
}

/// How many occurrences of the full iteration pick the starts to check.
const SAMPLE: usize = 300;
/// How many occurrences each start compares.
const COMPARED: usize = 60;

/// Checks `iter_from(t)` against the full iteration filtered to `>= t`, for `t` a day before
/// `DTSTART`, at `DTSTART`, at and between each of the first occurrences, and just past the
/// last occurrence sampled.
pub fn assert_iter_from_matches(set: &RRuleSet) {
    let set = set.clone().limit();
    let full: Vec<_> = set.into_iter().take(SAMPLE).collect();

    let dt_start = set.get_dt_start();
    let mut starts = vec![dt_start.clone()];
    starts.extend(dt_start.checked_sub(SignedDuration::from_hours(24)).ok());
    for pair in full.windows(2).take(40) {
        starts.push(pair[0].clone());
        starts.push(midpoint(&pair[0], &pair[1]));
    }
    if let Some(last) = full.last() {
        starts.extend(last.checked_add(SignedDuration::from_secs(1)).ok());
    }

    for start in &starts {
        assert_iter_from_matches_at(&set, start);
    }
}

/// Checks `iter_from(start)` against the full iteration filtered to `>= start`: the same
/// occurrences, in the same order and zone. When the full iteration stops at its loop limit,
/// what it did yield must still come first.
pub fn assert_iter_from_matches_at(set: &RRuleSet, start: &ZonedDateTime) {
    let mut full = set.into_iter();
    let expected: Vec<_> = full
        .by_ref()
        .filter(|dt| dt >= start)
        .take(COMPARED)
        .map(|dt| described(&dt))
        .collect();
    let actual: Vec<_> = set
        .iter_from(start)
        .take(COMPARED)
        .map(|dt| described(&dt))
        .collect();

    if full.was_limited() {
        assert!(
            actual.starts_with(&expected),
            "iter_from({start}) of\n{set}\ndoesn't start with the limited full iteration\n  actual:   {actual:?}\n  expected: {expected:?}"
        );
    } else {
        assert_eq!(actual, expected, "iter_from({start}) of\n{set}");
    }
}

/// An occurrence with its offset and zone, so a comparison catches either changing.
fn described(dt: &ZonedDateTime) -> String {
    dt.to_string()
}

fn midpoint(a: &ZonedDateTime, b: &ZonedDateTime) -> ZonedDateTime {
    let seconds = (a.timestamp().as_second() + b.timestamp().as_second()).div_euclid(2);
    Timestamp::from_second(seconds)
        .unwrap()
        .to_zoned_datetime(a.time_zone().clone())
}

/// Runs `f`, counting the `tracing` events at `WARN` or above that it emits on this thread.
pub fn count_warnings<T>(f: impl FnOnce() -> T) -> (T, usize) {
    let count = Arc::new(AtomicUsize::new(0));
    let result = tracing::subscriber::with_default(WarningCounter(Arc::clone(&count)), f);
    (result, count.load(Ordering::SeqCst))
}

struct WarningCounter(Arc<AtomicUsize>);

impl tracing::Subscriber for WarningCounter {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }

    fn new_span(&self, _: &span::Attributes<'_>) -> span::Id {
        span::Id::from_u64(1)
    }

    fn record(&self, _: &span::Id, _: &span::Record<'_>) {}

    fn record_follows_from(&self, _: &span::Id, _: &span::Id) {}

    fn event(&self, event: &Event<'_>) {
        // Levels order from verbose to severe: `WARN` and `ERROR` are at most `WARN`.
        if *event.metadata().level() <= Level::WARN {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    fn enter(&self, _: &span::Id) {}

    fn exit(&self, _: &span::Id) {}
}

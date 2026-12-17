//! Starting an iteration at a given instant instead of at `DTSTART`.
//!
//! A rule without `COUNT` repeats on a fixed grid: period `k` starts `k * INTERVAL` units of
//! its frequency after `DTSTART`'s period, counted on the wall clock, with weeks aligned to
//! `WKST`. What a period yields depends only on that period and the validated rule, whose
//! `BYxxx` parts already hold everything `DTSTART` implies. So the iterator can be put
//! straight on the last period that could hold an occurrence at or after the start, instead
//! of walking every period before it.

use super::counter_date::DateTimeIter;
use super::utils::{date_from_ordinal, days_since_unix_epoch};
use crate::core::WeekdayExt;
use crate::{Frequency, RRule};
use jiff::civil::{Date, DateTime};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};

/// How far either side of the start the zone's offsets are read. Offsets span 26 hours
/// (UTC-12 to UTC+14), so two days covers any change.
const OFFSET_WINDOW: SignedDuration = SignedDuration::from_hours(48);

const UNIX_EPOCH: DateTime = DateTime::constant(1970, 1, 1, 0, 0, 0, 0);

/// The earliest wall-clock time in `tz` that any instant at or after `start` can come from.
///
/// An occurrence is a wall-clock time placed in the zone, and the instant does not always grow
/// with the wall clock: a time in a daylight saving gap moves forward by the gap, past later
/// wall-clock times. So an occurrence at or after `start` can have a wall clock earlier than
/// `start`'s own, by up to the largest drop in offset around `start`. Reading `start` with the
/// smallest offset in effect nearby gives a wall clock no such occurrence is earlier than.
pub(crate) fn earliest_wall_clock(tz: &TimeZone, start: Timestamp) -> DateTime {
    let from = start.saturating_sub(OFFSET_WINDOW).unwrap_or(start);
    let until = start.saturating_add(OFFSET_WINDOW).unwrap_or(start);
    let lowest = tz
        .following(from)
        .take_while(|transition| transition.timestamp() <= until)
        .map(|transition| transition.offset())
        .fold(tz.to_offset(from), Ord::min);
    lowest.to_datetime(start)
}

/// The counter of the last period that starts at or before `wall`.
///
/// `None` when that is `DTSTART`'s own period (or an earlier one), where the iterator starts
/// anyway, or when the period can't be represented.
pub(crate) fn counter_at(
    rrule: &RRule,
    dt_start: DateTime,
    wall: DateTime,
) -> Option<DateTimeIter> {
    let interval = i64::from(rrule.interval);
    let time = |date: Date| date.to_datetime(dt_start.time());

    let counter = match rrule.freq {
        Frequency::Yearly => {
            let first = i64::from(dt_start.year());
            let k = periods(i64::from(wall.year()) - first, interval)?;
            let mut counter = DateTimeIter::from_civil(dt_start);
            counter.year = i32::try_from(first + k * interval).ok()?;
            // The walk keeps `DTSTART`'s month and day, moving a 29th of February on.
            counter.fix_day().ok()?;
            counter
        }
        Frequency::Monthly => {
            let month_index = |dt: DateTime| i64::from(dt.year()) * 12 + i64::from(dt.month()) - 1;
            let first = month_index(dt_start);
            let index = first + periods(month_index(wall) - first, interval)? * interval;
            // The walk keeps `DTSTART`'s day, even past the end of a short month; the
            // monthly day set never reads it.
            let mut counter = DateTimeIter::from_civil(dt_start);
            counter.year = i32::try_from(index.div_euclid(12)).ok()?;
            counter.month = u32::try_from(index.rem_euclid(12) + 1).ok()?;
            counter
        }
        Frequency::Weekly => {
            // `DTSTART`'s period runs to the next week start; every later one is a whole week
            // from a week start.
            let back = (dt_start.weekday().num_days_from_monday() + 7
                - rrule.week_start.num_days_from_monday())
                % 7;
            let week_start = days_since_unix_epoch(dt_start.date()) - i64::from(back);
            let length = 7 * interval;
            let k = periods(days_since_unix_epoch(wall.date()) - week_start, length)?;
            DateTimeIter::from_civil(time(date_from_ordinal(week_start + k * length)))
        }
        Frequency::Daily => {
            let first = days_since_unix_epoch(dt_start.date());
            let k = periods(days_since_unix_epoch(wall.date()) - first, interval)?;
            DateTimeIter::from_civil(time(date_from_ordinal(first + k * interval)))
        }
        Frequency::Hourly | Frequency::Minutely | Frequency::Secondly => {
            let unit = match rrule.freq {
                Frequency::Hourly => 3600,
                Frequency::Minutely => 60,
                _ => 1,
            };
            let seconds = |dt: DateTime| dt.duration_since(UNIX_EPOCH).as_secs();
            let first = seconds(dt_start);
            let k = periods(
                seconds(wall).div_euclid(unit) - first.div_euclid(unit),
                interval,
            )?;
            let at = UNIX_EPOCH
                .checked_add(SignedDuration::from_secs(first + k * interval * unit))
                .ok()?;
            DateTimeIter::from_civil(at)
        }
    };
    Some(counter)
}

/// Whole periods of `length` in `distance`, when that is past the first period.
fn periods(distance: i64, length: i64) -> Option<i64> {
    let k = distance.div_euclid(length);
    (k >= 1).then_some(k)
}

use std::ops;

use jiff::ZonedDateTime;
use jiff::civil::{Date, Time};
use jiff::tz::TimeZone;

const DAY_SECS: i64 = 24 * 60 * 60;
const UNIX_EPOCH: Date = Date::constant(1970, 1, 1);

/// A civil date from the counter's parts, if it exists.
pub(crate) fn civil_date(year: i32, month: u32, day: u32) -> Option<Date> {
    Date::new(
        i16::try_from(year).ok()?,
        i8::try_from(month).ok()?,
        i8::try_from(day).ok()?,
    )
    .ok()
}

/// January 1st of `year`. The year is always within `YEAR_RANGE`, checked while iterating.
pub(crate) fn first_day_of_year(year: i32) -> Date {
    civil_date(year, 1, 1).expect("year is within YEAR_RANGE, so January 1st exists")
}

/// Converts number of days since unix epoch to a (naive) date.
pub(crate) fn date_from_ordinal(ordinal: i64) -> Date {
    UNIX_EPOCH
        .checked_add(jiff::Span::new().days(ordinal))
        .expect("ordinal stays within YEAR_RANGE, so the date exists")
}

/// Returns number of days since unix epoch (rounded down)
pub(crate) fn days_since_unix_epoch(date: Date) -> i64 {
    date.duration_since(UNIX_EPOCH)
        .as_secs()
        .div_euclid(DAY_SECS)
}

/// Returns true if given year is a leap year
pub(crate) fn is_leap_year(year: i32) -> bool {
    // Every 4 years, and every 100 years,
    // but not if dividable by 400.
    year.trailing_zeros() >= 2 && (year % 25 != 0 || year.trailing_zeros() >= 4)
}

/// Returns number of days in year,
/// So 365 or 366 depending on the year
pub(crate) fn get_year_len(year: i32) -> u16 {
    if is_leap_year(year) { 366 } else { 365 }
}

pub(crate) trait DifferentSigns {
    fn different_sign(a: Self, b: Self) -> bool;
}

macro_rules! impl_different_signs {
    ($($ty:ty),*) => {
        $(
        impl DifferentSigns for $ty {
            fn different_sign(a: Self, b: Self) -> bool {
                a > 0 && b < 0 || a < 0 && b > 0
            }
        })*
    };
    (@unsigned, $($ty:ty),*) => {
        $(
        impl DifferentSigns for $ty {
            fn different_sign(_: Self, _: Self) -> bool {
                false
            }
        })*
    };
}
impl_different_signs!(isize, i32, i16);
impl_different_signs!(@unsigned, usize, u32, u16, u8);

pub(crate) fn pymod<T>(a: T, b: T) -> T
where
    T: DifferentSigns + Copy + ops::Rem<Output = T> + ops::Add<Output = T>,
{
    let r = a % b;
    // If r and b differ in sign, add b to wrap the result to the correct sign.
    if T::different_sign(r, b) { r + b } else { r }
}

/// Places a wall-clock `date` and `time` in `tz`.
///
/// A time in a daylight saving gap moves forward by the length of the gap, and a time
/// in a fold takes the earlier of its two instants, as RFC 5545 section 3.3.5 asks.
pub(crate) fn add_time_to_date(tz: &TimeZone, date: Date, time: Time) -> Option<ZonedDateTime> {
    tz.to_ambiguous_zoned_datetime(date.to_datetime(time))
        .compatible()
        .ok()
}

#[cfg(test)]
mod test {

    use super::*;
    use jiff::ToSpan;
    use jiff::civil::{date, time};

    fn tz(name: &str) -> TimeZone {
        TimeZone::get(name).unwrap()
    }

    #[test]
    fn naive_date_from_ordinal() {
        let tests = [
            (-1, date(1969, 12, 31)),
            (0, date(1970, 1, 1)),
            (1, date(1970, 1, 2)),
            (10, date(1970, 1, 11)),
            (365, date(1971, 1, 1)),
            (19877, date(2024, 6, 3)),
        ];

        for (days, expected) in tests {
            assert_eq!(date_from_ordinal(days), expected, "seconds: {}", days);
        }
    }

    #[test]
    fn python_mod() {
        assert_eq!(pymod(2, -3), -1);
        assert_eq!(pymod(-2, 3), 1);
        assert_eq!(pymod(-2, -3), -2);
        assert_eq!(pymod(-3, -3), 0);
        assert_eq!(pymod(0, 3), 0);
        assert_eq!(pymod(1, 3), 1);
        assert_eq!(pymod(2, 3), 2);
        assert_eq!(pymod(3, 3), 0);
        assert_eq!(pymod(4, 3), 1);
        assert_eq!(pymod(6, 3), 0);
        assert_eq!(pymod(-6, 3), 0);
        assert_eq!(pymod(-6, -3), 0);
        assert_eq!(pymod(6, -3), 0);
    }

    #[test]
    fn leap_year() {
        let tests = [
            (2015, false),
            (2016, true),
            (2017, false),
            (2018, false),
            (2019, false),
            (2020, true),
            (2021, false),
        ];

        for (year, expected_output) in tests {
            let res = is_leap_year(year);
            assert_eq!(res, expected_output);
        }
    }

    #[test]
    fn year_length() {
        let tests = [(2015, 365), (2016, 366)];

        for (year, expected_output) in tests {
            let res = get_year_len(year);
            assert_eq!(res, expected_output);
        }
    }

    #[test]
    fn adds_time_to_date() {
        let tests = [
            (
                TimeZone::UTC,
                date(2017, 1, 1),
                time(1, 15, 30, 0),
                Some(
                    date(2017, 1, 1)
                        .at(1, 15, 30, 0)
                        .to_zoned_datetime(TimeZone::UTC)
                        .unwrap(),
                ),
            ),
            (
                tz("America/Vancouver"),
                date(2021, 3, 14),
                time(2, 22, 10, 0),
                Some(
                    date(2021, 3, 14)
                        .to_zoned_datetime(tz("America/Vancouver"))
                        .unwrap()
                        .checked_add(2.hours().minutes(22).seconds(10))
                        .unwrap(),
                ),
            ),
            (
                tz("America/New_York"),
                date(1997, 10, 26),
                time(9, 0, 0, 0),
                Some(
                    date(1997, 10, 26)
                        .at(9, 0, 0, 0)
                        .to_zoned_datetime(tz("America/New_York"))
                        .unwrap(),
                ),
            ),
        ];

        for (tz, date, time, expected_output) in tests {
            let res = add_time_to_date(&tz, date, time);
            assert_eq!(res, expected_output);
        }
    }
}

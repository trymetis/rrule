use jiff::ZonedDateTime;
use jiff::civil::Weekday;
use jiff::tz::TimeZone;

pub(crate) fn get_month(dt: &ZonedDateTime) -> u8 {
    u8::try_from(dt.month()).expect("month is between 1-12 which is covered by u8")
}

pub(crate) fn get_day(dt: &ZonedDateTime) -> i8 {
    dt.day()
}

pub(crate) fn get_hour(dt: &ZonedDateTime) -> u8 {
    u8::try_from(dt.hour()).expect("hour is between 0-23 which is covered by u8")
}

pub(crate) fn get_minute(dt: &ZonedDateTime) -> u8 {
    u8::try_from(dt.minute()).expect("minute is between 0-59 which is covered by u8")
}

pub(crate) fn get_second(dt: &ZonedDateTime) -> u8 {
    u8::try_from(dt.second()).expect("second is between 0-59 which is covered by u8")
}

/// The zone used for floating date-times: an iCalendar value with neither a `TZID`
/// nor a trailing `Z`.
///
/// Floating values are expanded on the wall clock alone, so they never hit a daylight
/// saving gap or fold. Use [`ZonedDateTime::datetime`] on a result to get the civil value,
/// and place it in whatever zone the reader is in.
#[must_use]
pub const fn floating() -> TimeZone {
    TimeZone::unknown()
}

/// Whether `tz` is the floating zone, see [`floating`].
#[must_use]
pub fn is_floating(tz: &TimeZone) -> bool {
    tz.is_unknown()
}

/// Whether `tz` is UTC, the zone a `Z` suffix stands for.
pub(crate) fn is_utc(tz: &TimeZone) -> bool {
    tz.iana_name() == Some("UTC")
}

/// Name of a zone for error messages.
pub(crate) fn tz_name(tz: &TimeZone) -> String {
    if is_floating(tz) {
        "Floating".into()
    } else {
        tz.iana_name()
            .map_or_else(|| format!("{tz:?}"), ToString::to_string)
    }
}

/// RFC 3339 form, like `2012-02-01T09:30:00+01:00`, for messages.
pub(crate) fn rfc3339(dt: &ZonedDateTime) -> String {
    dt.strftime("%Y-%m-%dT%H:%M:%S%:z").to_string()
}

/// Wall-clock part of an iCalendar date-time, like `19970714T173000`.
fn ical_wall_clock(dt: &ZonedDateTime) -> String {
    dt.strftime("%Y%m%dT%H%M%S").to_string()
}

/// Generates an iCalendar date-time string format with the prefix symbols.
/// Like: `:19970714T173000Z` or `;TZID=America/New_York:19970714T133000`
/// ref: <https://tools.ietf.org/html/rfc5545#section-3.3.5>
///
/// A zone without an IANA name (a fixed offset, say) can't be written as a `TZID`, so
/// the value is written in UTC instead, which keeps the instant.
pub(crate) fn datetime_to_ical_format(dt: &ZonedDateTime) -> String {
    let tz = dt.time_zone();
    if is_floating(tz) {
        format!(":{}", ical_wall_clock(dt))
    } else if is_utc(tz) {
        format!(":{}Z", ical_wall_clock(dt))
    } else if let Some(name) = tz.iana_name() {
        format!(";TZID={name}:{}", ical_wall_clock(dt))
    } else {
        format!(":{}", datetime_to_ical_utc_or_floating(dt))
    }
}

/// A date-time value for `UNTIL`, `RDATE` and `EXDATE`: the wall clock when it is
/// floating, otherwise the instant in UTC with a `Z`.
pub(crate) fn datetime_to_ical_utc_or_floating(dt: &ZonedDateTime) -> String {
    if is_floating(dt.time_zone()) {
        ical_wall_clock(dt)
    } else {
        format!("{}Z", ical_wall_clock(&dt.with_time_zone(TimeZone::UTC)))
    }
}

/// Day numbering as chrono had it: Monday is `0`, Sunday is `6`.
pub(crate) trait WeekdayExt {
    fn num_days_from_monday(self) -> u32;
}

impl WeekdayExt for Weekday {
    fn num_days_from_monday(self) -> u32 {
        u32::from(self.to_monday_zero_offset().unsigned_abs())
    }
}

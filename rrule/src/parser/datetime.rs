use super::{ParseError, regex::ParsedDateString};
use crate::NWeekday;
use crate::core::floating;
use jiff::ZonedDateTime;
use jiff::civil::{DateTime, Weekday};
use jiff::tz::{AmbiguousOffset, TimeZone};

/// Attempts to convert a `str` to a [`TimeZone`], looked up by its IANA name.
pub(crate) fn parse_timezone(tz: &str) -> Result<TimeZone, ParseError> {
    TimeZone::get(tz).map_err(|_| ParseError::InvalidTimezone(tz.into()))
}

/// Convert a datetime string and a timezone to a [`ZonedDateTime`].
/// If the string specifies a zulu timezone with `Z`, then the timezone
/// argument will be ignored. With neither, the value is floating, see [`floating`].
pub(crate) fn datestring_to_date(
    dt: &str,
    tz: Option<&TimeZone>,
    property: &str,
) -> Result<ZonedDateTime, ParseError> {
    let invalid = || ParseError::InvalidDateTime {
        value: dt.into(),
        property: property.into(),
    };
    let ParsedDateString {
        year,
        month,
        day,
        time,
        flags,
    } = ParsedDateString::from_ical_datetime(dt).map_err(|_| invalid())?;

    // Spec defines this is a date-time OR date
    // So the time can will be set to 0:0:0 if only a date is given.
    // https://icalendar.org/iCalendar-RFC-5545/3-8-2-4-date-time-start.html
    let (hour, min, sec) = time.map_or((0, 0, 0), |time| (time.hour, time.min, time.sec));
    let datetime = DateTime::new(
        i16::try_from(year).map_err(|_| invalid())?,
        i8::try_from(month).map_err(|_| invalid())?,
        i8::try_from(day).map_err(|_| invalid())?,
        i8::try_from(hour).map_err(|_| invalid())?,
        i8::try_from(min).map_err(|_| invalid())?,
        i8::try_from(sec).map_err(|_| invalid())?,
        0,
    )
    .map_err(|_| invalid())?;

    // Apply timezone appended to the datetime before converting to UTC.
    // For more info https://icalendar.org/iCalendar-RFC-5545/3-3-5-date-time.html
    let tz = if flags.zulu_timezone_set {
        // If a `Z` is present, UTC should be used.
        TimeZone::UTC
    } else {
        tz.cloned().unwrap_or_else(floating)
    };

    let ambiguous = tz.to_ambiguous_zoned_datetime(datetime);
    match ambiguous.offset() {
        AmbiguousOffset::Unambiguous { .. } => ambiguous.unambiguous().map_err(|_| invalid()),
        AmbiguousOffset::Gap { .. } => Err(ParseError::InvalidDateTimeInLocalTimezone {
            value: dt.into(),
            property: property.into(),
        }),
        AmbiguousOffset::Fold { before, after } => {
            let at = |offset: jiff::tz::Offset| {
                offset.to_timestamp(datetime).map_or_else(
                    |_| datetime.to_string(),
                    |ts| ts.display_with_offset(offset).to_string(),
                )
            };
            Err(ParseError::DateTimeInLocalTimezoneIsAmbiguous {
                value: dt.into(),
                property: property.into(),
                date1: at(before),
                date2: at(after),
            })
        }
    }
}

/// Attempts to convert a `str` to a `Weekday`.
pub(crate) fn str_to_weekday(d: &str) -> Result<Weekday, ParseError> {
    let day = match &d.to_uppercase()[..] {
        "MO" => Weekday::Monday,
        "TU" => Weekday::Tuesday,
        "WE" => Weekday::Wednesday,
        "TH" => Weekday::Thursday,
        "FR" => Weekday::Friday,
        "SA" => Weekday::Saturday,
        "SU" => Weekday::Sunday,
        _ => return Err(ParseError::InvalidWeekday(d.to_string())),
    };
    Ok(day)
}

/// Parse the "BYWEEKDAY" and "BYDAY" values
/// Example: `SU,MO,TU,WE,TH,FR` or `4MO` or `-1WE`
/// > For example, within a MONTHLY rule, +1MO (or simply 1MO) represents the first Monday
/// > within the month, whereas -1MO represents the last Monday of the month.
pub(crate) fn parse_weekdays(val: &str) -> Result<Vec<NWeekday>, ParseError> {
    let mut wdays = vec![];
    // Separate all days
    for day in val.split(',') {
        let wday = day.parse::<NWeekday>()?;
        wdays.push(wday);
    }
    Ok(wdays)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::common::ymd_hms;
    use jiff::civil::date;

    fn los_angeles() -> TimeZone {
        TimeZone::get("America/Los_Angeles").unwrap()
    }

    #[test]
    fn parses_valid_nweekdays() {
        let tests = [
            ("SU", vec![NWeekday::Every(Weekday::Sunday)]),
            ("-12TU", vec![NWeekday::Nth(-12, Weekday::Tuesday)]),
            (
                "MO,WE",
                vec![
                    NWeekday::Every(Weekday::Monday),
                    NWeekday::Every(Weekday::Wednesday),
                ],
            ),
            (
                "MO,WE,3TU,-4SA",
                vec![
                    NWeekday::Every(Weekday::Monday),
                    NWeekday::Every(Weekday::Wednesday),
                    NWeekday::Nth(3, Weekday::Tuesday),
                    NWeekday::Nth(-4, Weekday::Saturday),
                ],
            ),
        ];

        for (input, expected_output) in tests {
            let output = parse_weekdays(input);
            assert_eq!(output, Ok(expected_output));
        }
    }

    #[test]
    fn rejects_invalid_nweekdays() {
        let tests = ["", "    ", "fjoasfjapsjop", "MONDAY", "MONDAY, TUESDAY"];

        for input in tests {
            let res = parse_weekdays(input);
            assert!(res.is_err());
        }
    }

    #[test]
    fn parses_valid_weekdays() {
        let tests = [
            ("MO", Weekday::Monday),
            ("TU", Weekday::Tuesday),
            ("WE", Weekday::Wednesday),
            ("TH", Weekday::Thursday),
            ("FR", Weekday::Friday),
            ("SA", Weekday::Saturday),
            ("SU", Weekday::Sunday),
        ];

        for (input, expected_output) in tests {
            let output = str_to_weekday(input);
            assert_eq!(output, Ok(expected_output));
        }
    }

    #[test]
    fn rejects_invalid_weekdays() {
        let tests = ["", "    ", "fjoasfjapsjop", "MONDAY", "MONDAY, TUESDAY"];

        for input in tests {
            let res = str_to_weekday(input);
            assert!(res.is_err());
        }
    }

    #[test]
    fn parses_valid_datestime_str() {
        let tests = [
            ("19970902T090000Z", None, ymd_hms(1997, 9, 2, 9, 0, 0)),
            (
                "19970902T090000",
                Some(TimeZone::UTC),
                ymd_hms(1997, 9, 2, 9, 0, 0),
            ),
            (
                "19970902T090000",
                Some(los_angeles()),
                date(1997, 9, 2)
                    .at(9, 0, 0, 0)
                    .to_zoned_datetime(los_angeles())
                    .unwrap(),
            ),
            (
                "19970902T090000Z",
                Some(los_angeles()),
                // Timezone is overwritten by the zulu specified in the datetime string
                ymd_hms(1997, 9, 2, 9, 0, 0),
            ),
        ];

        for (datetime_str, timezone, expected_output) in tests {
            let output = datestring_to_date(datetime_str, timezone.as_ref(), "DTSTART").unwrap();
            assert_eq!(output, expected_output);
            assert_eq!(output.time_zone(), expected_output.time_zone());
        }
    }

    #[test]
    fn parses_floating_datetime_on_the_wall_clock() {
        let output = datestring_to_date("19970902T090000", None, "DTSTART").unwrap();
        assert!(crate::is_floating(output.time_zone()));
        assert_eq!(output.datetime(), date(1997, 9, 2).at(9, 0, 0, 0));
    }

    #[test]
    fn rejects_datetime_in_a_gap_or_fold() {
        let new_york = TimeZone::get("America/New_York").unwrap();
        assert!(matches!(
            datestring_to_date("20210314T023000", Some(&new_york), "DTSTART"),
            Err(ParseError::InvalidDateTimeInLocalTimezone { .. })
        ));
        assert!(matches!(
            datestring_to_date("20211107T013000", Some(&new_york), "DTSTART"),
            Err(ParseError::DateTimeInLocalTimezoneIsAmbiguous { .. })
        ));
    }

    #[test]
    fn rejects_invalid_datetime_str() {
        let tests = [
            ("", None),
            ("TZID=America/New_York:19970902T090000", None),
            ("19970902T09", None),
            ("19970902T09", Some(los_angeles())),
        ];

        for (datetime_str, timezone) in tests {
            let res = datestring_to_date(datetime_str, timezone.as_ref(), "DTSTART");
            assert!(res.is_err());
        }
    }
}

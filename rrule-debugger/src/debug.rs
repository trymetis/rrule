#![allow(
    dead_code,
    reason = "scratch functions, switched on by hand while debugging"
)]

use jiff::ZonedDateTime;
use jiff::civil::date;
use jiff::tz::TimeZone;
use rrule::{Frequency, RRule, RRuleSet, Weekday};

/// This function can be used to test anything and can be changes as you wish.
pub fn run_debug_function() {
    test_from_string();
    // test_parsed_rrule();
}

fn test_from_string() {
    let rrule: RRuleSet = "DTSTART;TZID=America/New_York:19970519T090000\n\
    RRULE:FREQ=YEARLY;BYDAY=20MO"
        .parse()
        .unwrap();
    println!("RRule: {rrule:#?}");
    let result = rrule.all(20);
    println!("Limited: {}", result.limited);
    crate::print_all_datetimes(&result.dates);
}

fn test_parsed_rrule() {
    let properties = RRule::new(Frequency::Daily)
        .count(20)
        .week_start(Weekday::Sunday)
        .by_hour(vec![9])
        .by_minute(vec![0])
        .by_second(vec![0]);

    let rrule = properties.build(ymd_hms(1997, 9, 2, 9, 0, 0)).unwrap();
    let result = rrule.all(50);

    println!("Limited: {}", result.limited);
    crate::print_all_datetimes(&result.dates);
}

fn ymd_hms(year: i16, month: i8, day: i8, hour: i8, minute: i8, second: i8) -> ZonedDateTime {
    date(year, month, day)
        .at(hour, minute, second, 0)
        .to_zoned_datetime(TimeZone::UTC)
        .unwrap()
}

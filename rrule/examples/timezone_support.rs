//! # Timezone Support
//!
//! This examples uses `RRuleSet` with one `RRule` that yields recurrences
//! in the Europe/Berlin timezone, and one EXDATE that is specified
//! in UTC and collides with one of those recurrences.

use jiff::ZonedDateTime;
use jiff::civil::date;
use jiff::tz::TimeZone;
use rrule::{Frequency, RRule};

fn main() {
    let berlin = TimeZone::get("Europe/Berlin").expect("Europe/Berlin is in the bundled database");
    let start_date = date(2020, 1, 1)
        .at(9, 0, 0, 0)
        .to_zoned_datetime(berlin)
        .expect("2020-01-01T09:00 exists in Berlin");
    let exdate = date(2020, 1, 2)
        .at(8, 0, 0, 0)
        .to_zoned_datetime(TimeZone::UTC)
        .expect("2020-01-02T08:00 exists in UTC");

    // Build an rrule set that occurs daily at 9:00 for 4 times
    let rrule_set = RRule::default()
        .count(4)
        .freq(Frequency::Daily)
        .build(start_date)
        .expect("RRule invalid")
        // Exdate in the UTC at 8:00 which is 9:00 in Berlin and therefore
        // collides with the second rrule occurrence.
        .exdate(exdate);

    let recurrences = rrule_set.all_unchecked();
    // RRule contained 4 recurrences but 1 was filtered away by the exdate
    assert_eq!(recurrences.len(), 3);

    // Every recurrence is a `jiff::ZonedDateTime` in the zone of `DTSTART`. To see them in
    // another zone, convert each one with `with_time_zone` (or `in_tz` by name).
    let moscow = TimeZone::get("Europe/Moscow").expect("Europe/Moscow is in the bundled database");
    let recurrences_in_moscow: Vec<ZonedDateTime> = recurrences
        .iter()
        .map(|d| d.with_time_zone(moscow.clone()))
        .collect();
    assert_eq!(recurrences_in_moscow[0].hour(), 11);

    println!("Done, everything worked.");
}

use crate::tests::common;
use crate::{Frequency, RRule, RRuleSet, Unvalidated};

#[test]
fn issue_34() {
    let dates = "DTSTART;TZID=America/New_York:19970929T090000
RRULE:FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-2"
        .parse::<RRuleSet>()
        .unwrap()
        .all(7)
        .dates;
    common::check_occurrences(
        &dates,
        &[
            "1997-09-29T09:00:00-04:00",
            "1997-10-30T09:00:00-05:00",
            "1997-11-27T09:00:00-05:00",
            "1997-12-30T09:00:00-05:00",
            "1998-01-29T09:00:00-05:00",
            "1998-02-26T09:00:00-05:00",
            "1998-03-30T09:00:00-05:00",
        ],
    );
}

#[test]
fn issue_49() {
    let rrule_set = "DTSTART:20211214T091500\nEXDATE:20211228T091500,20220104T091500\nRRULE:FREQ=WEEKLY;UNTIL=20220906T091500;INTERVAL=1;BYDAY=TU;WKST=MO"
        .parse::<RRuleSet>()
        .expect("The RRule is not valid");

    let res = rrule_set.all(1).dates;
    assert!(!res.is_empty());
    // Check that result datetime is floating, not in UTC
    assert!(crate::is_floating(res[0].time_zone()));
}

#[test]
fn issue_61() {
    let rrule_set = "DTSTART;TZID=Europe/Berlin:18930401T010000\nRRULE:FREQ=DAILY"
        .parse::<RRuleSet>()
        .expect("The RRule is not valid");

    let res = rrule_set.all(10).dates;
    assert_eq!(res.len(), 10);
}

// Frequency should be capitalized
#[test]
fn issue_97() {
    let rrule = RRule::new(Frequency::Yearly)
        .by_month_day((24..=26).collect())
        .by_month(vec![12]);

    assert_eq!(
        rrule.to_string(),
        "FREQ=YEARLY;BYMONTH=12;BYMONTHDAY=24,25,26"
    );
}

#[test]
fn issue_111() {
    let rrule = "RRULE:FREQ=WEEKLY;INTERVAL=1;BYDAY=TU;WKST=SU".parse::<RRule<Unvalidated>>();

    // Convert to string...
    let rrule_str = format!("{}", rrule.unwrap());
    assert!(rrule_str.contains("WKST=SU"));
}

// A zoned EXDATE/RDATE is written as its UTC instant. It used to be written as its wall
// clock with a `Z` appended, so re-parsing the string moved it by the zone's offset.
#[test]
fn zoned_exdate_round_trips_as_its_utc_instant() {
    let set = "DTSTART;TZID=Europe/Berlin:20120201T090000\n\
        RRULE:FREQ=DAILY;COUNT=3\n\
        EXDATE;TZID=Europe/Berlin:20120202T090000"
        .parse::<RRuleSet>()
        .unwrap();
    let written = set.to_string();
    assert!(
        written.contains("EXDATE;VALUE=DATE-TIME:20120202T080000Z"),
        "{written}"
    );

    let again = written.parse::<RRuleSet>().unwrap();
    common::check_occurrences(
        &again.all(10).dates,
        &["2012-02-01T09:00:00+01:00", "2012-02-03T09:00:00+01:00"],
    );
}

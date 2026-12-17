//! `RRuleSet::iter_from(t)` yields exactly what the full iteration yields at or after `t`, in
//! the same order. The fixtures check it through `common::CheckIterFrom`; this file adds
//! daylight saving cases, a property test, and a check that a far start doesn't walk.

use crate::Frequency;
use crate::tests::common::{assert_iter_from_matches, assert_iter_from_matches_at, tz};
use crate::{NWeekday, RRule, RRuleSet, Weekday};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp, ZonedDateTime};
use proptest::prelude::*;

fn set(rule: &str) -> RRuleSet {
    rule.parse().unwrap()
}

fn at(text: &str) -> ZonedDateTime {
    text.parse().unwrap()
}

/// New York springs forward at 02:00 on 2021-03-14. The 02:30 occurrence lands at 03:30 EDT,
/// later than a start of 03:10 EDT although its wall clock is earlier, so the start can't
/// simply jump to the 03:00 period.
#[test]
fn keeps_a_gap_occurrence_whose_wall_clock_is_before_the_start() {
    let set = set("DTSTART;TZID=America/New_York:20210301T003000\nRRULE:FREQ=HOURLY;BYMINUTE=30");
    let start = at("2021-03-14T03:10:00-04:00[America/New_York]");
    let first: Vec<_> = set
        .iter_from(&start)
        .take(2)
        .map(|dt| dt.to_string())
        .collect();
    assert_eq!(
        first,
        [
            "2021-03-14T03:30:00-04:00[America/New_York]",
            "2021-03-14T03:30:00-04:00[America/New_York]",
        ]
    );
    assert_iter_from_matches_at(&set.clone().limit(), &start);
}

/// Lord Howe Island moves its clocks by 30 minutes, from 02:00 to 02:30 on 2021-10-03.
#[test]
fn keeps_a_half_hour_gap_occurrence_whose_wall_clock_is_before_the_start() {
    let set =
        set("DTSTART;TZID=Australia/Lord_Howe:20211003T000000\nRRULE:FREQ=MINUTELY;INTERVAL=10");
    for start in [
        "2021-10-03T02:30:00+11:00[Australia/Lord_Howe]",
        "2021-10-03T02:35:00+11:00[Australia/Lord_Howe]",
        "2021-10-03T02:55:00+11:00[Australia/Lord_Howe]",
    ] {
        assert_iter_from_matches_at(&set.clone().limit(), &at(start));
    }
    assert_iter_from_matches(&set);
}

/// Every minute from 2015: the first occurrence at or after 2026 is found without walking
/// the 5.8 million minutes in between.
#[test]
fn a_far_start_does_not_walk() {
    let set = set("DTSTART:20150101T000000Z\nRRULE:FREQ=MINUTELY");
    let start = at("2026-01-01T00:00:00[UTC]");

    let rrule = &set.get_rrule()[0];
    let mut iter = rrule.iter_with_ctx(set.get_dt_start(), Some(&start), true);
    assert_eq!(iter.next(), Some(start.clone()));
    assert!(
        iter.periods <= 10,
        "walked {} periods to reach the start",
        iter.periods
    );

    let result = set.after(start.clone()).all(3);
    assert_eq!(result.dates[0], start);
    assert!(!result.limited || result.dates.len() == 3);
}

/// A rule with `COUNT` walks from `DTSTART`, so its count is right at the start.
#[test]
fn a_counted_rule_keeps_its_count() {
    let set = set("DTSTART:20200101T000000Z\nRRULE:FREQ=DAILY;COUNT=10");
    let start = at("2020-01-08T12:00:00[UTC]");
    let dates: Vec<_> = set.iter_from(&start).map(|dt| dt.to_string()).collect();
    assert_eq!(
        dates,
        [
            "2020-01-09T00:00:00+00:00[UTC]",
            "2020-01-10T00:00:00+00:00[UTC]"
        ]
    );
}

#[test]
fn a_start_past_until_yields_nothing() {
    let set = set("DTSTART:20200101T000000Z\nRRULE:FREQ=SECONDLY;UNTIL=20200102T000000Z");
    assert_eq!(set.iter_from(&at("2030-01-01T00:00:00[UTC]")).next(), None);
}

#[test]
fn several_rules_rdates_and_exdates() {
    let set = set("DTSTART;TZID=Europe/Lisbon:20210320T013000\n\
        RRULE:FREQ=DAILY;INTERVAL=2;BYHOUR=1,2,3;BYMINUTE=30\n\
        RRULE:FREQ=WEEKLY;BYDAY=SU;BYHOUR=1;BYMINUTE=15\n\
        RDATE;TZID=Europe/Lisbon:20210328T021500,20210401T120000\n\
        EXDATE;TZID=Europe/Lisbon:20210330T023000");
    assert_iter_from_matches(&set);
}

const ZONES: [&str; 5] = [
    "UTC",
    "America/New_York",
    "Europe/Lisbon",
    "Australia/Lord_Howe",
    "floating",
];

const FREQUENCIES: [Frequency; 7] = [
    Frequency::Yearly,
    Frequency::Monthly,
    Frequency::Weekly,
    Frequency::Daily,
    Frequency::Hourly,
    Frequency::Minutely,
    Frequency::Secondly,
];

fn zone(name: &str) -> TimeZone {
    if name == "floating" {
        crate::floating()
    } else {
        tz(name)
    }
}

/// Seconds in one period of `freq`, roughly.
fn period_seconds(freq: Frequency) -> i64 {
    match freq {
        Frequency::Yearly => 365 * 86_400,
        Frequency::Monthly => 30 * 86_400,
        Frequency::Weekly => 7 * 86_400,
        Frequency::Daily => 86_400,
        Frequency::Hourly => 3_600,
        Frequency::Minutely => 60,
        Frequency::Secondly => 1,
    }
}

#[derive(Debug, Clone)]
struct RuleSpec {
    freq: usize,
    interval: u16,
    count: Option<u32>,
    until_periods: Option<i64>,
    by_month: Vec<u8>,
    by_month_day: Vec<i8>,
    by_year_day: Vec<i16>,
    by_week_no: Vec<i8>,
    by_weekday: Vec<(i16, i8)>,
    by_hour: Vec<u8>,
    by_minute: Vec<u8>,
    by_second: Vec<u8>,
    by_set_pos: Vec<i32>,
    week_start: i8,
}

fn nonzero<T: Copy + PartialEq + Default + std::fmt::Debug>(
    values: impl Strategy<Value = T>,
) -> impl Strategy<Value = T> {
    values.prop_filter("zero is not a valid position", |value| {
        *value != T::default()
    })
}

/// A `BYxxx` list: usually empty, so a rule often still fires around a transition, otherwise
/// up to `max` values.
fn by_list<T: std::fmt::Debug + Clone>(
    values: impl Strategy<Value = T> + 'static,
    max: usize,
) -> impl Strategy<Value = Vec<T>> {
    prop_oneof![3 => Just(Vec::new()), 1 => prop::collection::vec(values, 1..=max)]
}

fn rule_spec() -> impl Strategy<Value = RuleSpec> {
    (
        (
            0..FREQUENCIES.len(),
            prop_oneof![4 => 1u16..=3, 1 => 4u16..=13],
            prop_oneof![3 => Just(None), 1 => (1u32..200).prop_map(Some)],
            prop_oneof![2 => Just(None), 1 => (-5i64..80).prop_map(Some)],
            0i8..7,
        ),
        (
            by_list(1u8..=12, 2),
            by_list(nonzero(-31i8..=31), 2),
            by_list(nonzero(-366i16..=366), 1),
            by_list(nonzero(-53i8..=53), 1),
            by_list((-5i16..=5, 0i8..7), 2),
        ),
        (
            by_list(0u8..24, 2),
            by_list(0u8..60, 2),
            by_list(0u8..60, 2),
            by_list(nonzero(-3i32..=3), 1),
        ),
    )
        .prop_map(
            |(
                (freq, interval, count, until_periods, week_start),
                (by_month, by_month_day, by_year_day, by_week_no, by_weekday),
                (by_hour, by_minute, by_second, by_set_pos),
            )| RuleSpec {
                freq,
                interval,
                count,
                until_periods,
                by_month,
                by_month_day,
                by_year_day,
                by_week_no,
                by_weekday,
                by_hour,
                by_minute,
                by_second,
                by_set_pos,
                week_start,
            },
        )
}

impl RuleSpec {
    fn freq(&self) -> Frequency {
        FREQUENCIES[self.freq]
    }

    /// The rule, with parts its frequency can't take dropped. `None` when it doesn't
    /// validate.
    fn build(&self, dt_start: &ZonedDateTime, pivot: Timestamp) -> Option<RRule> {
        let freq = self.freq();
        let weekday = |index: i8| Weekday::from_monday_zero_offset(index).unwrap();
        let nth_allowed = matches!(freq, Frequency::Yearly | Frequency::Monthly);
        let mut rule = RRule::new(freq)
            .interval(self.interval)
            .week_start(weekday(self.week_start))
            .by_month(self.by_month.clone())
            .by_weekday(
                self.by_weekday
                    .iter()
                    .map(|&(n, day)| {
                        NWeekday::new((nth_allowed && n != 0).then_some(n), weekday(day))
                    })
                    .collect(),
            )
            .by_hour(self.by_hour.clone())
            .by_minute(self.by_minute.clone())
            .by_second(self.by_second.clone())
            .by_set_pos(self.by_set_pos.clone());
        if freq != Frequency::Weekly {
            rule = rule.by_month_day(self.by_month_day.clone());
        }
        if matches!(
            freq,
            Frequency::Yearly | Frequency::Hourly | Frequency::Minutely | Frequency::Secondly
        ) {
            rule = rule.by_year_day(self.by_year_day.clone());
        }
        if freq == Frequency::Yearly {
            rule = rule.by_week_no(self.by_week_no.clone());
        }
        if let Some(count) = self.count {
            rule = rule.count(count);
        }
        if let Some(periods) = self.until_periods {
            let seconds = periods * period_seconds(freq) * i64::from(self.interval);
            let until = pivot
                .checked_add(SignedDuration::from_secs(seconds))
                .ok()?
                .to_zoned_datetime(TimeZone::UTC);
            rule = rule.until(until);
        }
        rule.validate(dt_start).ok()
    }
}

/// How many occurrences of a set the property test reads to pick its starts. Every walk
/// it makes stays within these, so a case costs the same whatever the rule's density.
const SAMPLE: usize = 300;

/// Periods without an occurrence a rule may take before the case is skipped as too sparse
/// to check cheaply: each walk would otherwise run the full iteration limit.
const DENSITY_LOOPS: u32 = 2_000;

#[derive(Debug, Clone)]
struct StartSpec {
    kind: u8,
    occurrence: prop::sample::Index,
    jitter: i64,
    pivot_periods: i64,
}

#[derive(Debug, Clone)]
struct SetSpec {
    zone: usize,
    year: i16,
    /// Which daylight saving transition of the year the case is built around.
    transition: usize,
    /// Seconds from the pivot to `DTSTART`, in the shortest period of the rules.
    lead_periods: i64,
    lead_jitter: i64,
    starts: Vec<StartSpec>,
    rules: Vec<RuleSpec>,
    rdates: Vec<i64>,
    /// Indexes into the full iteration, so the exdates hit occurrences.
    exdates: Vec<usize>,
}

fn start_spec() -> impl Strategy<Value = StartSpec> {
    (
        // Half the starts land just after a transition.
        prop_oneof![1 => 0u8..6, 1 => 6u8..8],
        any::<prop::sample::Index>(),
        0i64..i64::from(u32::MAX),
        -60i64..80,
    )
        .prop_map(|(kind, occurrence, jitter, pivot_periods)| StartSpec {
            kind,
            occurrence,
            jitter,
            pivot_periods,
        })
}

fn set_spec() -> impl Strategy<Value = SetSpec> {
    (
        // Mostly the zones with daylight saving.
        prop_oneof![1 => Just(0), 3 => 1..=3usize, 1 => Just(4)],
        2019i16..=2023,
        0usize..2,
        0i64..40,
        0i64..3_600,
        prop::collection::vec(start_spec(), 1..=5),
        prop::collection::vec(rule_spec(), 1..=2),
        prop::collection::vec(-20i64..60, 0..=2),
        prop::collection::vec(0usize..20, 0..=2),
    )
        .prop_map(
            |(
                zone,
                year,
                transition,
                lead_periods,
                lead_jitter,
                starts,
                rules,
                rdates,
                exdates,
            )| {
                SetSpec {
                    zone,
                    year,
                    transition,
                    lead_periods,
                    lead_jitter,
                    starts,
                    rules,
                    rdates,
                    exdates,
                }
            },
        )
}

impl SetSpec {
    /// A daylight saving transition of the zone in `year`, or the middle of the year for a
    /// zone without one.
    fn pivot(&self, tz: &TimeZone) -> Timestamp {
        let new_year = jiff::civil::date(self.year, 1, 1)
            .to_zoned_datetime(TimeZone::UTC)
            .unwrap()
            .timestamp();
        tz.following(new_year)
            .nth(self.transition)
            .map(|transition| transition.timestamp())
            .filter(|at| at.to_zoned_datetime(TimeZone::UTC).year() == self.year)
            .unwrap_or_else(|| new_year + SignedDuration::from_hours(24 * 180))
    }

    /// The shortest period of the rules, at its interval.
    fn period(&self) -> i64 {
        self.rules
            .iter()
            .map(|rule| period_seconds(rule.freq()) * i64::from(rule.interval))
            .min()
            .expect("a set has at least one rule")
    }

    fn offset(at: Timestamp, seconds: i64) -> Timestamp {
        at.checked_add(SignedDuration::from_secs(seconds)).unwrap()
    }

    /// The set and the starts to check: before `DTSTART`, at, just before and just after
    /// sampled occurrences, past the sample (past the end of a finite series), around the
    /// pivot, and just after a daylight saving transition. `None` when a rule doesn't validate or is too sparse to check cheaply.
    fn build(&self) -> Option<(RRuleSet, Vec<ZonedDateTime>)> {
        let tz = zone(ZONES[self.zone]);
        let pivot = self.pivot(&tz);
        let period = self.period();

        let dt_start = Self::offset(
            pivot,
            -(self.lead_periods * period + self.lead_jitter % period),
        )
        .to_zoned_datetime(tz.clone());
        let mut set = RRuleSet::new(dt_start.clone());
        for spec in &self.rules {
            let rule = spec.build(&dt_start, pivot)?;
            let mut iter = rule.iter_with_ctx(&dt_start, None, true);
            iter.max_loops = DENSITY_LOOPS;
            let _ = iter.by_ref().take(5).count();
            if iter.was_limited {
                return None;
            }
            set = set.rrule(rule);
        }
        for &rdate in &self.rdates {
            set = set.rdate(Self::offset(pivot, rdate * period).to_zoned_datetime(tz.clone()));
        }
        let first: Vec<_> = set.clone().limit().into_iter().take(20).collect();
        for &index in &self.exdates {
            if let Some(exdate) = first.get(index) {
                set = set.exdate(exdate.clone());
            }
        }

        let sample: Vec<_> = set.clone().limit().into_iter().take(SAMPLE).collect();
        let shift = |at: &ZonedDateTime, seconds: i64| {
            Self::offset(at.timestamp(), seconds).to_zoned_datetime(tz.clone())
        };
        let starts = self
            .starts
            .iter()
            .map(|start| {
                let Some(last) = sample.last() else {
                    return shift(&dt_start, -(1 + start.jitter % period));
                };
                // Moves of a few occurrences' spacing keep every walk within about the sample.
                let len = i64::try_from(sample.len()).expect("the sample is small");
                let spacing =
                    (last.timestamp().as_second() - sample[0].timestamp().as_second()) / len;
                let jitter = 1 + start.jitter % (3 * spacing).max(1);
                let occurrence = start.occurrence.get(&sample);
                match start.kind {
                    0 => shift(&dt_start, -(1 + start.jitter % period)),
                    1 => occurrence.clone(),
                    2 => shift(occurrence, -jitter),
                    3 => shift(occurrence, jitter),
                    4 => shift(last, jitter),
                    // Just after the transition, by up to an hour or a minute: where an
                    // occurrence in a gap lands, with a wall clock earlier than the start's.
                    6 | 7 => {
                        let within = if start.kind == 6 { 3_600 } else { 60 };
                        let after = Self::offset(pivot, 1 + start.jitter % within)
                            .to_zoned_datetime(tz.clone());
                        after.min(last.clone())
                    }
                    _ => {
                        let near_pivot = Self::offset(pivot, start.pivot_periods * period + jitter)
                            .to_zoned_datetime(tz.clone());
                        near_pivot.min(last.clone())
                    }
                }
            })
            .collect();
        Some((set, starts))
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 256,
        max_shrink_iters: 1_000,
        ..ProptestConfig::default()
    })]

    /// Any set, any start: `iter_from` matches the full iteration filtered to the start.
    #[test]
    fn iter_from_matches_the_full_iteration(spec in set_spec()) {
        let Some((set, starts)) = spec.build() else {
            // A rule doesn't validate, or is too sparse to check cheaply.
            return Ok(());
        };
        let limited = set.limit();
        for start in &starts {
            assert_iter_from_matches_at(&limited, start);
        }
    }
}

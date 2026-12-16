//! A performant rust implementation of recurrence rules as defined in the [iCalendar RFC](https://datatracker.ietf.org/doc/html/rfc5545),
//! built on [`jiff`].
//!
//! This crate provides [`RRuleSet`] for working with recurrence rules. It has a collection of `DTSTART`, `RRULE`s, `EXRULE`s, `RDATE`s and `EXDATE`s. Both the `RRULE` and `EXRULE`
//! properties are represented by the [`RRule`] type and the `DTSTART`, `RDATE` and `EXDATE` properties are represented by [`jiff::ZonedDateTime`].
//!
//! # Time zones
//! - A value with a trailing `Z` is in [`jiff::tz::TimeZone::UTC`].
//! - A value with a `TZID` is in the zone of that name, looked up with [`jiff::tz::TimeZone::get`].
//!   Which database that reads from is chosen by this crate's `tzdb-*` features.
//! - A *floating* value, with neither, is in the [`floating`] zone. It is expanded on the wall clock
//!   alone and never in the time zone of the machine running the code. Take the civil value of a
//!   result with [`jiff::ZonedDateTime::datetime`] and place it in the reader's zone.
//!
//! # Building `RRule` and `RRuleSet`
//! [`RRuleSet`] and [`RRule`] both implements the [`std::str::FromStr`] trait so that it can be parsed and built from a string representation.
//! [`RRuleSet`] can also be built by composing multiple [`RRule`]s for its `rrule` and `exrule` properties and [`jiff::ZonedDateTime`] for its
//! `dt_start`, `exdate` and `rdate` properties. See the examples below.
//!
//! ```rust
//! use jiff::{civil::date, tz::TimeZone};
//! use rrule::{RRuleSet, RRule, Unvalidated, Frequency};
//!
//! // Parse a single RRule string. Useful when you don't have a start date yet or
//! // just want to check if the input string is grammatically correct.
//! let rrule: RRule<Unvalidated> = "FREQ=DAILY;COUNT=40;INTERVAL=3".parse().unwrap();
//! assert_eq!(rrule.get_freq(), Frequency::Daily);
//! assert_eq!(rrule.get_count(), Some(40));
//! assert_eq!(rrule.get_interval(), 3);
//!
//! // Parse a RRuleSet string
//! let rrule_set: RRuleSet = "DTSTART:20120201T023000Z\n\
//!     RRULE:FREQ=MONTHLY;COUNT=5\n\
//!     RDATE:20120701T023000Z,20120702T023000Z\n\
//!     EXDATE:20120601T023000Z".parse().unwrap();
//!
//! assert_eq!(
//!     *rrule_set.get_dt_start(),
//!     date(2012, 2, 1).at(2, 30, 0, 0).to_zoned_datetime(TimeZone::UTC).unwrap(),
//! );
//! assert_eq!(rrule_set.get_rrule().len(), 1);
//! assert_eq!(rrule_set.get_rdate().len(), 2);
//! assert_eq!(rrule_set.get_exdate().len(), 1);
//!
//! // Add an rrule manually
//! let rrule = rrule.validate(rrule_set.get_dt_start()).unwrap();
//! let rrule_set = rrule_set.rrule(rrule);
//! assert_eq!(rrule_set.get_rrule().len(), 2);
//! ```
//!
//! # Generating occurrences
//! You can loop over the occurrences of a [`RRuleSet`] by calling any of the following methods:
//! - [`RRuleSet::all`]: Generate all recurrences that match the rules (with a limit to prevent infinite loops).
//! - [`RRuleSet::all_unchecked`]: Generate all recurrences that match the rules (without a limit).
//! - ...
//!
//! If you have some additional filters or want to work with infinite recurrence rules
//! [`RRuleSet`] implements the `IntoIterator` trait which allows for very flexible queries.
//! All the methods above use the iterator trait in its implementation as shown below.
//! ```rust
//! use jiff::Timestamp;
//! use rrule::RRuleSet;
//!
//! let rrule: RRuleSet = "DTSTART:20120201T093000Z\nRRULE:FREQ=DAILY;COUNT=3".parse().unwrap();
//! let result = rrule.all(100);
//!
//! // All dates
//! assert_eq!(
//!     vec![
//!         "2012-02-01T09:30:00Z".parse::<Timestamp>().unwrap(),
//!         "2012-02-02T09:30:00Z".parse::<Timestamp>().unwrap(),
//!         "2012-02-03T09:30:00Z".parse::<Timestamp>().unwrap(),
//!     ],
//!     result.dates.iter().map(|dt| dt.timestamp()).collect::<Vec<_>>(),
//! );
//! ```
//! Find all events that are within a given range.
//! ```rust
//! use jiff::{Timestamp, ZonedDateTime};
//! use rrule::RRuleSet;
//!
//! let rrule: RRuleSet = "DTSTART:20120201T093000Z\nRRULE:FREQ=DAILY;COUNT=3".parse().unwrap();
//!
//! // Between two dates
//! let after: ZonedDateTime = "2012-02-01T10:00:00[UTC]".parse().unwrap();
//! let before: ZonedDateTime = "2012-04-01T09:00:00[UTC]".parse().unwrap();
//!
//! let rrule = rrule.after(after).before(before);
//! let result = rrule.all(100);
//!
//! assert_eq!(
//!     vec![
//!         "2012-02-02T09:30:00Z".parse::<Timestamp>().unwrap(),
//!         "2012-02-03T09:30:00Z".parse::<Timestamp>().unwrap(),
//!     ],
//!     result.dates.iter().map(|dt| dt.timestamp()).collect::<Vec<_>>(),
//! );
//! ```
//!
//! Note: All the generated recurrence will be in the same time zone as the `dt_start` property.
//!

#![warn(missing_docs)]
#![deny(rustdoc::broken_intra_doc_links)]

mod core;
mod error;
mod iter;
mod parser;
#[cfg(test)]
mod tests;
mod validator;

pub use crate::core::{Frequency, NWeekday, RRule, RRuleResult, RRuleSet};
pub use crate::core::{Unvalidated, Validated};
pub use crate::core::{floating, is_floating};
pub use error::{ParseError, RRuleError, ValidationError};
pub use iter::RRuleSetIter;
pub use jiff::civil::Weekday;

# Changelog
All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## Unreleased (`trymetis/rrule` fork)

### Breaking

- `chrono` and `chrono-tz` are replaced by [`jiff`](https://github.com/BurntSushi/jiff) 1.x.
  - Date-times are `jiff::ZonedDateTime` instead of `chrono::DateTime<rrule::Tz>`.
  - `rrule::Tz` and its ~600 zone constants are removed; use `jiff::tz::TimeZone`
    (`TimeZone::UTC`, `TimeZone::get("Europe/Berlin")`).
  - `rrule::Weekday` is now `jiff::civil::Weekday` (`Weekday::Monday`, not `Weekday::Mon`).
  - `RRule::by_month` takes `Vec<u8>` month numbers (1-12), like the other `by_*` builders,
    instead of `&[chrono::Month]`.
  - `RRule::validate` takes `&ZonedDateTime`.
- Floating date-times (no `TZID`, no `Z`) are no longer placed in the machine's local zone. They are
  in `rrule::floating()` (jiff's unknown zone) and expanded on the wall clock; see `rrule::is_floating`.
  Floating values therefore never fail to parse because of a daylight saving gap or fold.
- The year range is `-9_999..=9_999`, jiff's range (was `-10_000..=10_000`).
- The `tzdb-bundle-always` feature (on by default) bundles the IANA database. `tzdb-zoneinfo` and
  `tzdb-bundle-platform` forward to jiff's features of the same name.
- Warnings are emitted through `tracing` instead of `log`, at the same level and with the same text.
- `HOURLY`, `MINUTELY` and `SECONDLY` rules step exactly `INTERVAL` units from `DTSTART`, as RFC 5545
  and dateutil count them. When `BYHOUR` or `BYMINUTE` rejected a value, the step used to grow by the
  overflow, shifting every later occurrence: `FREQ=MINUTELY;INTERVAL=7;BYHOUR=9` from 09:00 now
  resumes at 09:02 the next day (1,442 minutes on), not 09:03.

### Added

- `RRuleSet::iter_from(start)` iterates from an instant. A rule without `COUNT` starts at the last
  `INTERVAL` period that can hold an occurrence at or after `start` instead of walking from
  `DTSTART`, and the skipped periods don't count against the iteration limit; a rule with `COUNT`
  still walks. It yields exactly what the full iteration yields at or after `start`, in order.
  `RRuleSet::all` and `all_unchecked` use it for `after`.
- `EXDATE;VALUE=DATE` and `RDATE;VALUE=DATE` are read as whole days, floating like
  `DTSTART;VALUE=DATE`, without a warning. A date-time value with `VALUE=DATE` is refused.

### Fixed

- `UNTIL`, `RDATE` and `EXDATE` values in a non-UTC zone are written in UTC with a `Z`. Before, the
  wall-clock time was written with a `Z` appended, which named a different instant.
- `DTSTART` in a zone without an IANA name (a fixed offset) is written in UTC instead of with an
  invalid `TZID`.
- A set with several `RRULE`s lost occurrences when merging them (a regression from the jiff port).
- Times in a daylight saving gap or fold while expanding use RFC 5545's rule (gap: move forward by
  the gap; fold: the earlier instant) in every case, including zones whose transition is at midnight,
  where an occurrence used to be dropped.

### Changed

- Edition 2024, resolver 3, MSRV 1.100.
- Lints moved from `.cargo/config.toml` rustflags to `[workspace.lints]`; shared dependencies moved to
  `[workspace.dependencies]`.
- Dependency updates; `num-traits` dropped from the fuzzer.

## 0.14.0 (2025-04-20)

- MSRV is bumped to `1.81.0` from `v1.74.0`
- Dependency updates

## 0.13.0 (2024-08-03)

- Fix to respect timezone when serializing `EXDATE` and `RDATE`
- Generic dependency updates
- Remove lifetime from iterator types
- Fix to render weekdays as valid rrule strings

## 0.12.0 (2024-04-04)

- Fix to ensure freq is capitalized in the string representation
- MSRV is bumped to `v1.74.0` from `v1.64.0`
- Make `ParseError` and `ValidationError` public
- `EXRULE`s are now correctly added as exrules on the `RRuleSet` when parsed from a string, instead of being incorrectly added as an rrule.
- Add a `RRuleSet::set_from_string` method to support loading rules without DTSTART. This is useful particularly when working with the Google Calendar API.
- Fix to include `RDATE`, `EXRULE` and `EXDATE` values if used in the `Display` implementation of `RRuleSet`.
- Fix #104 which had invalid occurrences for "every 2 months on the last Monday"

## 0.11.0 (2023-07-18)

### Changed

- `RRuleSet::all` returns an `RRuleResult` struct instead of a tuple.
- Update `chrono-tz` version to 0.8
- MSRV is bumped to `v1.64.0` from `v1.56.1`

## 0.10.0 (2022-08-08)

### Changed

- EXRULE functionality is put behind the feature flag `exrule` which is not enabled by default. 
- `RRuleSet::all` takes a `limit` argument to protect against long-running iteration.
- The iterator API does not have any validation limits by default. So `rrule_set.into_iter().map(|dt| format!("{dt}")).collect<Vec<_>>()` could lead to an infinite loop.
- `RRuleSet::all` returns a tuple `(Vec<DateTime>, bool)` instead of the previous `Result` type. The boolean in the tuple indicates if the iteration was limited or not.
- Datetime type returned from iteration is `chrono::DateTime<rrule::Tz>` rather than `chrono::DateTime<chrono_tz::Tz>`. Please use `.with_timezone` if you still want to use `chrono_tz::Tz`.

### Removed
- `no-validation-limits` feature is removed and is replaced by arguments to `RRuleSet`.
- `RRuleSet::just_before` was removed to keep the public API leaner. Please use the iterator API directly if you need this use-case.
- `RRuleSet::just_after` was removed to keep the public API leaner. Please use the iterator API directly if you need this use-case.
- `RRuleSet::all_between` was replaced by `rrule_set.before(dt).after(dt).all(limit)`.

### Added
- `RRuleSet::after` and `RRuleSet::before` was added to configure the boundaries of the recurrences before calling `RRuleSet::all`. 
- `RRuleSet::all_unchecked` was added to allow for iterating without any validation limits.
- `RRule<Unvalidated>` implements `FromStr` and `Deserialize`
- `rrule::Tz` "replaced" `chrono_tz::Tz` by wrapping it and adding support for the `chrono::Local` timezone. 

## 0.9.2 (2022-07-22)

### Fixes

- Removed a `println` that accidentally was part of the previous release.

## 0.9.1 (2022-07-22)

### Fixes

- Fixed typos in security docs 
- Fixed an infinite loop issue in the iteration phase where the counter date increment method didn't increment the counter date, and it was unable to make progress. This was solved by using a custom date time implementation for the counter date.
- Fixes issue where iterations that passed a daylight saving time had incorrect hour.

## 0.9.0 (2022-07-18)

### Changed

- MSRV is bumped to `v1.57.0` from `v1.56.1`
- Internal `Time` type has been replaced by `chrono::NaiveTime`
- Iterator module has been refactored
- The `parser` module has been rewritten from scratch to be more Rust idiomatic and use terminology more consistent with the RFC. The end result of the `parser` phase is now a `Grammar`.
- Added `cargo clippy -- -D warnings` back to the CI

### Removed

- `RRule` no longer implements `FromStr` or `Deserialize`. Use `RRuleSet` for these use-cases.

### Fixes

- The `DTSTART` and `UNTIL` values weren't synced before this release. They're now synced according to the RFC.
- Fix #61 where `collect_with_error` would not return an error in the case where `RRuleSet` iteration had an error.

## 0.8.0 (2022-06-21)

### Changed

- `RRule` represents only RRULE in the iCalendar specification. And `RRuleSet` is for the whole iCalendar string.
- `RRule` has two stages, `Unvalidated` and `Validated`. When you initialize it, it is `Unvalidated` and by calling the `validate` method, it will change to `Validated`.
- All fields of `RRule` and `RRuleSet` are private, instead there are a set of new methods to get and set values of fields on both structs. It's been done to have a safer API.
- `tz` is removed from all structs. It was a duplicated copy of the timezone inside the `dt_start`. Instead, you can control it by having a proper timezone for [`RRuleSet::dt_start`].

### Removed

- Removed `dt_start` and `dt_end` from `RRule`.
- There is no `Default` for `RRuleSet`, instead use `new(UTC.ymd(1970, 1, 1).and_hms(0, 0, 0))` method to have the same behavior.
- Removed `RRuleProperties`, instead you can use `RRule<Unvalidated>`.
- `DateFilter` trait has been removed, since now we can only iterate over `RRuleSet` and the methods are inside `RRuleSet` itself.
- The iterator over `RRule` is not public anymore.

## 0.7.3 (2022-05-05)

### Added

- There is a new `serde` feature to enable serialization and deserialization on `RRuleProperties` and `RRule`.
- `RRuleProperties` and `RRule` structs now implement `Display` and `FromStr` to convert from and to strings.

### Changed

- `dt_start` and `tz` moved from `RRuleProperties` to `RRule`
 
## 0.7.2 (2022-04-16)

### Fixed

- Fix [#33](https://github.com/fmeringdal/rust-rrule/issues/33)
- Fix [#34](https://github.com/fmeringdal/rust-rrule/issues/34)
- Many tests were ignored because they were either invalid or the test didn't pass. Most ignored tests are now deleted, or the code is fixed so that they pass.
- Better error handling

### Changed

Internal refactorings:

- Added `ParseError` and `ValidationError` which contains more specific errors during the parsing and validation phase respectively.

## 0.7.1 (2022-03-07)

### Fixed

- Fix [#48](https://github.com/fmeringdal/rust-rrule/issues/48)

## 0.7.0 (2021-02-04)

### Added

- Added `forbid(unsafe_code)` into repo. We don't ever need unsafe code.
- Added additional testing crates: `rrule-debugger` and `rrule-afl-fuzz`.
  (only used internally and for debugging)
- Added `examples` folder and moved some code from documentation into examples.
- New and improved error handling consolidated into one object, `RRuleError`.
- Added new trait `DateFilter` for implementing methods like:
  `all_with_error`, `all_before_with_error`, `all_after_with_error` and `all_between_with_error` and moved/added methods like `all`, `just_before`, etc.
- Added arbitrary limits for safety reasons.
  See [ReadMe](README.md#validation_limits) for more info.
- Improved `rrule` command line tool.
- New `WithError` trait, implemented for `RRuleIter` and `RRuleSetIter`.

### Changed

- License change, from MIT to (MIT or Apache 2.0). (#27)
- Massive code restructuring. Split into `core`, `iter`, `parser` and `validator`.
- Renamed `Frequenzy` to `Frequency`.
- Add limit to `all()`, prevent infinite loops.
- `ParsedOptions` and `Options` are merged together into `RRuleProperties`. (#22)
- `Options` functions changed, for example `byminute` -> `by_minute`.
- `by_easter` is now opt-in with feature flag `by-easter`. (#26)
- `RRule` can only be crated using `new` function with a valid `RRuleProperties`.
- `RRule.option` is no longer public, but can be read by using `get_properties()`.
- `RRuleIter` and `RRuleSetIter` are now part of the public API.
- `NWeekday` has totally changed but serves the same purpose.
- Updated `chrono-tz` from `0.5.3` to `0.6.0`.
- Function `all` was moved to `DateFilter` and returns a `Result` now.

### Deprecated

### Removed

- `RRuleSet::new()` replaced with `RRuleSet::default()`.
- `ParsedOptions` and `Options` are now combined as `RRuleProperties`. (#22)
- `NWeekdayIdentifier` replaced with new of `NWeekday`.
- `by_n_weekday` field removed from `ParsedOptions`, combined into `by_weekday`.
- `concat` and `build` in `Options` are removed, no longer needed.
- Removed `serde` dependency. (#21)
- Removed function `between`, use `DateFilter::all_between` instead.
- Removed function `after`, use `DateFilter::just_after` instead.
- Removed function `before`, use `DateFilter::just_before` instead.

### Fixed

- Replaced panic on incorrect datetime with error.
- Fix timezone conversions when `TZID` and `Z` is present.
- Stabilized `RRule` parsing from string. Fixed a lot of possible panics.

### Security

- Added security notice to [README.md](README.md).
- The validation of `RRule` improved the stability of the crate a lot.

## Pre 0.6.0 (2021-07-02)

All changes before 2021-07-02 where not documented.
This is everything before and including fa8308944a4d2ead0a6ccfa6ee53b76b399e045f

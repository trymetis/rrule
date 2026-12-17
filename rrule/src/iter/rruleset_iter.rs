use super::rrule_iter::WasLimited;
use super::{MAX_ITER_LOOP, rrule_iter::RRuleIter};
use crate::RRuleError;
use crate::RRuleSet;
use jiff::{Timestamp, ZonedDateTime};
use std::collections::BTreeSet;
use std::str::FromStr;
use std::{collections::HashMap, iter::Iterator};

#[derive(Debug, Clone)]
/// Iterator over all the dates in an [`RRuleSet`].
pub struct RRuleSetIter {
    queue: HashMap<usize, ZonedDateTime>,
    limited: bool,
    rrule_iters: Vec<RRuleIter>,
    exrules: Vec<RRuleIter>,
    exdates: BTreeSet<Timestamp>,
    /// Sorted additional dates in descending order
    rdates: Vec<ZonedDateTime>,
    was_limited: bool,
}

impl RRuleSetIter {
    fn generate_date(
        dates: &mut Vec<ZonedDateTime>,
        exrules: &mut [RRuleIter],
        exdates: &mut BTreeSet<Timestamp>,
        limited: bool,
    ) -> (Option<ZonedDateTime>, bool) {
        if dates.is_empty() {
            return (None, false);
        }

        let mut date = dates.remove(dates.len() - 1);
        let mut loop_counter: u32 = 0;
        while Self::is_date_excluded(&date, exrules, exdates) {
            if dates.is_empty() {
                return (None, false);
            }
            // Prevent infinite loops
            if limited {
                loop_counter += 1;
                if loop_counter >= MAX_ITER_LOOP {
                    tracing::warn!(
                        "Reached max loop counter (`{}`). \
                See 'validator limits' in docs for more info.",
                        MAX_ITER_LOOP
                    );
                    return (None, true);
                }
            }
            date = dates.remove(dates.len() - 1);
        }

        (Some(date), false)
    }

    fn generate(
        rrule_iter: &mut RRuleIter,
        exrules: &mut [RRuleIter],
        exdates: &mut BTreeSet<Timestamp>,
        limited: bool,
    ) -> (Option<ZonedDateTime>, bool) {
        let mut date = match rrule_iter.next() {
            Some(d) => d,
            None => return (None, false),
        };
        let mut loop_counter: u32 = 0;
        while Self::is_date_excluded(&date, exrules, exdates) {
            // Prevent infinite loops
            if limited {
                loop_counter += 1;
                if loop_counter >= MAX_ITER_LOOP {
                    tracing::warn!(
                        "Reached max loop counter (`{}`). \
                    See 'validator limits' in docs for more info.",
                        MAX_ITER_LOOP
                    );
                    return (None, true);
                }
            }

            date = match rrule_iter.next() {
                Some(d) => d,
                None => return (None, false),
            };
        }

        (Some(date), false)
    }

    fn is_date_excluded(
        date: &ZonedDateTime,
        exrules: &mut [RRuleIter],
        exdates: &mut BTreeSet<Timestamp>,
    ) -> bool {
        for exrule in exrules {
            for exdate in exrule {
                let past_date = exdate > *date;
                exdates.insert(exdate.timestamp());
                if past_date {
                    break;
                }
            }
        }

        exdates.contains(&date.timestamp())
    }
}

impl Iterator for RRuleSetIter {
    type Item = ZonedDateTime;

    fn next(&mut self) -> Option<Self::Item> {
        let mut next_date: Option<(usize, ZonedDateTime)> = None;

        // If there already was an error, return the error again.
        if self.was_limited {
            return None;
        }

        for (i, rrule_iter) in self.rrule_iters.iter_mut().enumerate() {
            let rrule_queue = self.queue.remove(&i);
            let next_rrule_date = if let Some(d) = rrule_queue {
                Some(d)
            } else {
                // should be method on self
                let (date, was_limited) = Self::generate(
                    rrule_iter,
                    &mut self.exrules,
                    &mut self.exdates,
                    self.limited,
                );

                if was_limited {
                    self.was_limited = true;
                    return None;
                }

                date
            };

            if let Some(next_rrule_date) = next_rrule_date {
                match next_date.take() {
                    None => next_date = Some((i, next_rrule_date)),
                    Some((idx, date)) => {
                        if date >= next_rrule_date {
                            // Add previous date to its rrule queue
                            self.queue.insert(idx, date);

                            // Update next_date
                            next_date = Some((i, next_rrule_date));
                        } else {
                            // Store for next iterations
                            self.queue.insert(i, next_rrule_date);
                            next_date = Some((idx, date));
                        }
                    }
                }
            }
        }

        let (generated_date, was_limited) = Self::generate_date(
            &mut self.rdates,
            &mut self.exrules,
            &mut self.exdates,
            self.limited,
        );
        if was_limited {
            self.was_limited = true;
            return None;
        }

        match generated_date {
            Some(first_rdate) => {
                let next_date = match next_date {
                    Some(next_date) => {
                        if next_date.1 >= first_rdate {
                            // Add previous date to its rrule queue
                            self.queue.insert(next_date.0, next_date.1);

                            first_rdate
                        } else {
                            // add rdate back
                            self.rdates.push(first_rdate);

                            next_date.1
                        }
                    }
                    None => first_rdate,
                };
                Some(next_date)
            }
            None => next_date.map(|d| d.1),
        }
    }
}

impl IntoIterator for &RRuleSet {
    type Item = ZonedDateTime;

    type IntoIter = RRuleSetIter;

    fn into_iter(self) -> Self::IntoIter {
        RRuleSetIter::new(self, None)
    }
}

impl RRuleSetIter {
    /// An iterator over `set`, yielding only occurrences at or after `start` when given.
    ///
    /// Dropping the occurrences before `start` from each rule and from the `RDATE`s leaves the
    /// rest merged in the same order: each one dropped is earlier than every one kept, so it
    /// never decides which of two kept ones comes first. `EXRULE`s start at `start` too, as
    /// only occurrences at or after it are checked against them.
    pub(crate) fn new(set: &RRuleSet, start: Option<&ZonedDateTime>) -> Self {
        // Sort in decreasing order
        let mut rdates_sorted: Vec<_> = set
            .rdate
            .iter()
            .filter(|rdate| start.is_none_or(|start| *rdate >= start))
            .cloned()
            .collect();
        rdates_sorted.sort_by(|d1, d2| d2.cmp(d1));

        let limited = set.limited;
        let iter = |rrule: &crate::RRule| rrule.iter_with_ctx(&set.dt_start, start, limited);

        Self {
            queue: HashMap::new(),
            limited,
            rrule_iters: set.rrule.iter().map(iter).collect(),
            rdates: rdates_sorted,
            exrules: set.exrule.iter().map(iter).collect(),
            exdates: set.exdate.iter().map(ZonedDateTime::timestamp).collect(),
            was_limited: false,
        }
    }
}

impl WasLimited for RRuleSetIter {
    fn was_limited(&self) -> bool {
        self.was_limited
    }
}

impl FromStr for RRuleSetIter {
    type Err = RRuleError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(RRuleSet::from_str(s)?.into_iter())
    }
}

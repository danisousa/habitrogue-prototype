//! Habit ledger: derives due periods, Streaks, misses, the 7-day window and which marks count from Schedule history and marks.

use chrono::{Datelike, NaiveDate, TimeDelta, Weekday};

use crate::Schedule;

const WINDOW_DAYS: i64 = 7;

/// One due period of a Habit, in its Schedule's unit.
pub struct Period {
    pub start: NaiveDate,
    /// The last Game date of the period, which keys a Freeze spent on it.
    pub end: NaiveDate,
    pub fulfilled: bool,
    /// Whether the period can no longer be fulfilled by marks made on time.
    pub closed: bool,
}

/// The Game dates a Habit created on `created` can be marked for today.
pub fn window(created: NaiveDate, today: NaiveDate) -> std::ops::RangeInclusive<NaiveDate> {
    created.max(today - TimeDelta::days(WINDOW_DAYS))..=today
}

/// A Habit's due periods from today back to its creation, newest first, each judged by the Schedule in force then.
pub fn periods(
    history: &[(NaiveDate, Schedule)],
    marks: &[NaiveDate],
    today: NaiveDate,
) -> Vec<Period> {
    let created = history[0].0;
    let mut periods = vec![];
    let mut day = today;
    while day >= created {
        let (from, schedule) = entry_on(history, day);
        // A week still open today, or cut short by a Schedule change, never closes as a miss.
        let (start, fulfilled, closed) = match schedule {
            Schedule::TimesPerWeek(times) => {
                let start = from.max(day.week(Weekday::Mon).first_day());
                let done = marks.iter().filter(|m| (start..=day).contains(m)).count();
                (
                    start,
                    done >= times as usize,
                    day != today && day.weekday() == Weekday::Sun,
                )
            }
            Schedule::Weekdays(days) if !days.contains(day.weekday()) => {
                day -= TimeDelta::days(1);
                continue;
            }
            _ => (day, marks.contains(&day), day != today),
        };
        periods.push(Period {
            start,
            end: day,
            fulfilled,
            closed,
        });
        day = start - TimeDelta::days(1);
    }
    periods
}

/// The Streak over `periods`, newest first: fulfilled periods until a closed miss no Freeze covers.
pub fn streak(periods: &[Period], frozen: &[NaiveDate]) -> u32 {
    let mut count = 0;
    for period in periods {
        if period.fulfilled {
            count += 1;
        } else if is_miss(period, frozen) {
            break;
        }
    }
    count
}

/// The position in `periods` of the newest closed miss no Freeze covers, which breaks the Streak.
pub fn break_at(periods: &[Period], frozen: &[NaiveDate]) -> Option<usize> {
    periods.iter().position(|p| is_miss(p, frozen))
}

/// Whether the broken Streak can still be restored by repairing misses within 7 days of today.
pub fn repairable(periods: &[Period], frozen: &[NaiveDate], today: NaiveDate) -> bool {
    let oldest = today - TimeDelta::days(WINDOW_DAYS);
    let Some(at) = break_at(periods, frozen) else {
        return false;
    };
    for period in &periods[at..] {
        if period.fulfilled {
            return true;
        }
        if is_miss(period, frozen) && period.end < oldest {
            return false;
        }
    }
    false
}

fn is_miss(period: &Period, frozen: &[NaiveDate]) -> bool {
    period.closed && !period.fulfilled && !frozen.contains(&period.end)
}

/// Whether a mark on `day` counts towards the Streak.
pub fn is_due(history: &[(NaiveDate, Schedule)], day: NaiveDate) -> bool {
    day >= history[0].0
        && match entry_on(history, day).1 {
            Schedule::Weekdays(days) => days.contains(day.weekday()),
            _ => true,
        }
}

/// Whether the mark on `day` counts towards the Streak: due, and for times-per-week Habits within the week's target.
pub fn counts(history: &[(NaiveDate, Schedule)], marks: &[NaiveDate], day: NaiveDate) -> bool {
    let entry = entry_on(history, day);
    match entry.1 {
        Schedule::TimesPerWeek(times) => {
            let week = day.week(Weekday::Mon);
            let in_period = marks
                .iter()
                .filter(|m| week.days().contains(m) && entry_on(history, **m) == entry)
                .count();
            in_period <= times as usize
        }
        _ => is_due(history, day),
    }
}

fn entry_on(history: &[(NaiveDate, Schedule)], day: NaiveDate) -> (NaiveDate, Schedule) {
    *history.iter().rev().find(|(from, _)| *from <= day).unwrap()
}

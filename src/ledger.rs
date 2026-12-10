//! Habit ledger: derives Streaks, the 7-day window and which marks count from Schedule history and marks.

use chrono::{Datelike, NaiveDate, TimeDelta, Weekday};

use crate::Schedule;

const WINDOW_DAYS: i64 = 7;

/// The Game dates a Habit created on `created` can be marked for today.
pub fn window(created: NaiveDate, today: NaiveDate) -> std::ops::RangeInclusive<NaiveDate> {
    created.max(today - TimeDelta::days(WINDOW_DAYS))..=today
}

/// The Streak today, judging each period by the Schedule in force then.
pub fn streak(history: &[(NaiveDate, Schedule)], marks: &[NaiveDate], today: NaiveDate) -> u32 {
    let created = history[0].0;
    let mut count = 0;
    let mut day = today;
    while day >= created {
        let (from, schedule) = entry_on(history, day);
        // An unfulfilled period only breaks the Streak once closed: a week still open today, or
        // cut short by a Schedule change, can only add to it.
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
        if fulfilled {
            count += 1;
        } else if closed {
            break;
        }
        day = start - TimeDelta::days(1);
    }
    count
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

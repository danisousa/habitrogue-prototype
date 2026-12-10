//! Calendar: turns instants into Game dates and finds week boundaries.

use chrono::{DateTime, FixedOffset, NaiveDate, TimeDelta, Weekday};

const DAY_STARTS_AT_HOUR: i64 = 4;

/// The Game date `at` counts for: local time minus 4 hours.
pub fn game_date(at: DateTime<FixedOffset>) -> NaiveDate {
    (at.naive_local() - TimeDelta::hours(DAY_STARTS_AT_HOUR)).date()
}

/// The Monday that starts the week after the one holding `date`.
pub fn next_monday(date: NaiveDate) -> NaiveDate {
    date.week(Weekday::Mon).first_day() + TimeDelta::days(7)
}

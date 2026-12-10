//! Game core: the single facade the TUI talks to, with its commands and queries.

pub mod balance;
mod calendar;
mod ledger;
mod store;

use chrono::{DateTime, FixedOffset, NaiveDate, TimeDelta, Weekday, WeekdaySet};
use rusqlite::Connection;
use store::Store;

/// Why a Game command failed.
#[derive(Debug)]
pub enum Error {
    /// A mark for a Game date that is not today, one of the 7 previous Game dates, or on or after the Habit's creation.
    OutsideWindow,
    /// The SQLite store failed.
    Store(rusqlite::Error),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Error::OutsideWindow => write!(f, "the Game date is outside the 7-day window"),
            Error::Store(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for Error {}

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Error {
        Error::Store(e)
    }
}

/// Result of every Game command and query.
pub type Result<T> = std::result::Result<T, Error>;

/// Source of the current instant, injected so tests control time.
pub trait Clock {
    /// The current local instant.
    fn now(&self) -> DateTime<FixedOffset>;
}

/// Source of random seeds, injected so tests control generation.
pub trait SeedSource {
    /// A new seed.
    fn next_seed(&mut self) -> u64;
}

/// When a Habit is due.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Schedule {
    /// Due every Game date; its Streak counts days.
    EveryDay,
    /// Due on the given weekdays only; its Streak counts due days.
    Weekdays(WeekdaySet),
    /// Due this many times in any week; its Streak counts weeks.
    TimesPerWeek(u8),
}

impl Schedule {
    fn key(self) -> String {
        match self {
            Schedule::EveryDay => "every_day".to_string(),
            Schedule::Weekdays(days) => {
                let days: Vec<String> = days.iter(Weekday::Mon).map(|d| d.to_string()).collect();
                format!("weekdays:{}", days.join(","))
            }
            Schedule::TimesPerWeek(times) => format!("times_per_week:{times}"),
        }
    }

    fn from_key(key: &str) -> Schedule {
        match key.split_once(':') {
            None if key == "every_day" => Schedule::EveryDay,
            Some(("weekdays", days)) => Schedule::Weekdays(
                days.split(',')
                    .map(|d| WeekdaySet::single(d.parse().unwrap()))
                    .fold(WeekdaySet::EMPTY, WeekdaySet::union),
            ),
            Some(("times_per_week", times)) => Schedule::TimesPerWeek(times.parse().unwrap()),
            _ => unreachable!("unknown schedule {key}"),
        }
    }
}

/// Identifies a Habit across commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HabitId(i64);

/// A Habit as the Habits view shows it.
pub struct HabitRow {
    pub id: HabitId,
    pub name: String,
    /// The latest Schedule, which may only apply from the next Game date.
    pub schedule: Schedule,
    pub done_today: bool,
    pub streak: u32,
    /// Today and the 7 previous Game dates, oldest first.
    pub days: Vec<HabitDay>,
}

/// One Game date in a Habit's 7-day window.
pub struct HabitDay {
    pub date: NaiveDate,
    /// Whether a mark on this Game date counts towards the Streak.
    pub due: bool,
    pub done: bool,
}

/// The open Run as the header shows it.
pub struct RunView {
    pub opened_on: NaiveDate,
    /// The Game date whose 04:00 closes the Run, always a Monday.
    pub closes_on: NaiveDate,
    /// The Gold earned into this Run.
    pub gold: u32,
}

/// The Game core over one SQLite store.
pub struct Game {
    store: Store,
    clock: Box<dyn Clock>,
    #[expect(dead_code, reason = "first read by the Run engine in #36")]
    seeds: Box<dyn SeedSource>,
}

impl Game {
    /// Opens the Game on `conn`, migrating its schema; fails if the store does.
    pub fn open(
        conn: Connection,
        clock: Box<dyn Clock>,
        seeds: Box<dyn SeedSource>,
    ) -> Result<Game> {
        let mut game = Game {
            store: Store::open(conn)?,
            clock,
            seeds,
        };
        // The first Run starts at install, not at the first command.
        game.open_run()?;
        Ok(game)
    }

    /// Adds a Habit whose Schedule applies from today.
    pub fn add_habit(&mut self, name: &str, schedule: Schedule) -> Result<HabitId> {
        let today = self.today()?;
        Ok(HabitId(self.store.insert_habit(
            name,
            &schedule.key(),
            today,
        )?))
    }

    /// Renames a Habit and changes its Schedule from the next Game date, or from today if it was created today.
    pub fn edit_habit(&mut self, habit: HabitId, name: &str, schedule: Schedule) -> Result<()> {
        let today = self.today()?;
        self.store.rename_habit(habit.0, name)?;
        let history = self.schedule_history(habit.0)?;
        if history.last().unwrap().1 != schedule {
            // Today's period stays judged by the old Schedule, so the Streak number survives the change.
            let from = if history[0].0 == today {
                today
            } else {
                today + TimeDelta::days(1)
            };
            self.store.set_schedule(habit.0, from, &schedule.key())?;
        }
        Ok(())
    }

    /// Deletes a Habit with its Schedule history and marks.
    pub fn delete_habit(&mut self, habit: HabitId) -> Result<()> {
        Ok(self.store.delete_habit(habit.0)?)
    }

    /// Marks a Habit done for `counts_for`, paying Gold into the open Run; fails with [`Error::OutsideWindow`] outside its 7-day window.
    pub fn mark_habit_done(&mut self, habit: HabitId, counts_for: NaiveDate) -> Result<()> {
        let today = self.today()?;
        let created = self.store.schedules(habit.0)?[0].0;
        if !ledger::window(created, today).contains(&counts_for) {
            return Err(Error::OutsideWindow);
        }
        let recorded_at = self.clock.now().to_utc();
        if !self
            .store
            .insert_mark(habit.0, counts_for, today, recorded_at)?
        {
            return Ok(());
        }
        let history = self.schedule_history(habit.0)?;
        let marks = self.store.marks(habit.0)?;
        if !ledger::counts(&history, &marks, counts_for) {
            return Ok(());
        }
        let gold = balance::habit_gold(ledger::streak(&history, &marks, today));
        let run = self.open_run()?;
        Ok(self.store.insert_gold(run.id, gold, recorded_at)?)
    }

    /// The Habits view, in creation order.
    pub fn habits(&mut self) -> Result<Vec<HabitRow>> {
        let today = self.today()?;
        self.store
            .habits()?
            .into_iter()
            .map(|h| {
                let history = self.schedule_history(h.id)?;
                let marks = self.store.marks(h.id)?;
                Ok(HabitRow {
                    id: HabitId(h.id),
                    done_today: marks.contains(&today),
                    streak: ledger::streak(&history, &marks, today),
                    days: (0..=7)
                        .rev()
                        .map(|back| {
                            let date = today - TimeDelta::days(back);
                            HabitDay {
                                date,
                                due: ledger::is_due(&history, date),
                                done: marks.contains(&date),
                            }
                        })
                        .collect(),
                    name: h.name,
                    schedule: Schedule::from_key(&h.schedule),
                })
            })
            .collect()
    }

    /// The open Run, opening the current week's Run if the last one has closed.
    pub fn run(&mut self) -> Result<RunView> {
        let run = self.open_run()?;
        Ok(RunView {
            opened_on: run.opened_on,
            closes_on: run.closes_on,
            gold: self.store.gold(run.id)?,
        })
    }

    fn open_run(&mut self) -> Result<store::StoredRun> {
        let today = self.today()?;
        let opened_on = match self.store.latest_run()? {
            Some(run) if run.closes_on > today => return Ok(run),
            Some(_) => today.week(Weekday::Mon).first_day(),
            None => today,
        };
        let closes_on = calendar::next_monday(today);
        let id = self.store.insert_run(opened_on, closes_on)?;
        Ok(store::StoredRun {
            id,
            opened_on,
            closes_on,
        })
    }

    fn schedule_history(&self, habit: i64) -> Result<Vec<(NaiveDate, Schedule)>> {
        Ok(self
            .store
            .schedules(habit)?
            .into_iter()
            .map(|(from, key)| (from, Schedule::from_key(&key)))
            .collect())
    }

    /// Today's Game date, which never goes backwards when the clock does.
    pub fn today(&mut self) -> Result<NaiveDate> {
        let now = calendar::game_date(self.clock.now());
        match self.store.last_seen_game_date()? {
            Some(seen) if seen >= now => Ok(seen),
            _ => {
                self.store.set_last_seen_game_date(now)?;
                Ok(now)
            }
        }
    }
}

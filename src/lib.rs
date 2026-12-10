//! Game core: the single facade the TUI talks to, with its commands and queries.

pub mod balance;
mod calendar;
pub mod fight;
mod ledger;
mod run;
mod store;

use chrono::{DateTime, FixedOffset, NaiveDate, TimeDelta, Weekday, WeekdaySet};
use rusqlite::Connection;
use store::Store;

/// Why a Game command failed.
#[derive(Debug)]
pub enum Error {
    /// A mark for a Game date that is not today, one of the 7 previous Game dates, or on or after the Habit's creation.
    OutsideWindow,
    /// A Freeze purchase with less Gold in the open Run than its price.
    NotEnoughGold,
    /// A Freeze purchase while already holding the cap.
    FreezeCap,
    /// A repair for a Habit whose Streak is not broken or whose misses are more than 7 days old.
    NotRepairable,
    /// A repair while holding no Freeze.
    NoFreeze,
    /// A Node chosen with no Step left.
    NoStep,
    /// A Node of a type that cannot be played yet.
    NotPlayable,
    /// A Node chosen after the Hero fell, which closes the Run until the next Monday.
    RunClosed,
    /// The SQLite store failed.
    Store(rusqlite::Error),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Error::OutsideWindow => write!(f, "the Game date is outside the 7-day window"),
            Error::NotEnoughGold => write!(f, "not enough Gold in the open Run"),
            Error::FreezeCap => write!(f, "already holding the most Freezes"),
            Error::NotRepairable => write!(f, "the Streak cannot be repaired"),
            Error::NoFreeze => write!(f, "no Freeze left"),
            Error::NoStep => write!(f, "no Step left"),
            Error::NotPlayable => write!(f, "this Node cannot be played yet"),
            Error::RunClosed => write!(f, "the Run is closed"),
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
    /// Whether the broken Streak can still be restored by spending Freezes.
    pub repairable: bool,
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

/// The type of a Node, visible on the map from the Run's first day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeKind {
    Fight,
    Event,
    Shop,
    Rest,
    Boss,
}

/// The Hero's current stats in the open Run.
pub struct Hero {
    pub hp: u32,
    pub max_hp: u32,
    pub atk: u32,
    pub def: u32,
}

/// The Preview of a fight Node: its enemy and the exact outcome of fighting it now.
pub struct Preview {
    pub enemy: fight::Enemy,
    pub fight: fight::Fight,
}

/// The open Run as the header, Play and the Run tab show it.
pub struct RunView {
    pub opened_on: NaiveDate,
    /// The Game date whose 04:00 closes the Run, always a Monday.
    pub closes_on: NaiveDate,
    /// The Gold earned into this Run.
    pub gold: u32,
    /// The map's layers in order: six layers of choices, then the Boss alone.
    pub map: Vec<Vec<NodeKind>>,
    /// Steps banked and not yet spent.
    pub steps: u32,
    /// Layers passed, which is the index of the next layer to choose from.
    pub layer: usize,
    pub hero: Hero,
    /// Whether the Hero fell, closing the Run early; the next Run still opens on `closes_on`.
    pub closed: bool,
}

/// The Game core over one SQLite store.
pub struct Game {
    store: Store,
    clock: Box<dyn Clock>,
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
        self.today()?;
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
        let periods = ledger::periods(&history, &marks, today);
        let frozen = self.store.frozen_periods(habit.0)?;
        let period = periods
            .iter()
            .find(|p| (p.start..=p.end).contains(&counts_for))
            .unwrap();
        if period.fulfilled && frozen.contains(&period.end) {
            self.store.refund_freeze(habit.0, period.end, today)?;
        }
        let frozen = self.store.frozen_periods(habit.0)?;
        let gold = balance::habit_gold(ledger::streak(&periods, &frozen));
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
                let periods = ledger::periods(&history, &marks, today);
                let frozen = self.store.frozen_periods(h.id)?;
                Ok(HabitRow {
                    id: HabitId(h.id),
                    done_today: marks.contains(&today),
                    streak: ledger::streak(&periods, &frozen),
                    repairable: ledger::repairable(&periods, &frozen, today),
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
        let today = self.today()?;
        let plays = self.store.plays(run.id)?;
        let map = run::map(run.seed);
        let played: Vec<usize> = plays.iter().map(|(node, _)| *node).collect();
        let hp = run::hero_hp(run.seed, &played);
        Ok(RunView {
            steps: steps_left(&run, &plays, today),
            layer: plays.len(),
            closed: hp == 0,
            hero: Hero {
                hp,
                max_hp: balance::HERO_HP,
                atk: balance::HERO_ATK,
                def: balance::HERO_DEF,
            },
            opened_on: run.opened_on,
            closes_on: run.closes_on,
            gold: self.store.gold(run.id)?,
            map,
        })
    }

    /// Plays the `node`th Node of the next layer, spending a Step; fails with [`Error::RunClosed`], [`Error::NoStep`] or [`Error::NotPlayable`].
    pub fn choose_node(&mut self, node: usize) -> Result<()> {
        let run = self.open_run()?;
        let today = self.today()?;
        let plays = self.store.plays(run.id)?;
        let played: Vec<usize> = plays.iter().map(|(node, _)| *node).collect();
        if run::hero_hp(run.seed, &played) == 0 {
            return Err(Error::RunClosed);
        }
        if steps_left(&run, &plays, today) == 0 {
            return Err(Error::NoStep);
        }
        if ![NodeKind::Rest, NodeKind::Fight].contains(&run::map(run.seed)[plays.len()][node]) {
            return Err(Error::NotPlayable);
        }
        let recorded_at = self.clock.now().to_utc();
        Ok(self.store.insert_play(run.id, node, today, recorded_at)?)
    }

    /// The Preview of the `node`th Node of the next layer; fails with [`Error::NotPlayable`] if it is not a fight.
    pub fn preview(&mut self, node: usize) -> Result<Preview> {
        let run = self.open_run()?;
        let plays = self.store.plays(run.id)?;
        let layer = plays.len();
        if run::map(run.seed)[layer][node] != NodeKind::Fight {
            return Err(Error::NotPlayable);
        }
        let played: Vec<usize> = plays.iter().map(|(node, _)| *node).collect();
        let enemy = run::enemy(run.seed, layer, node);
        let fight = fight::resolve(&run::hero(run::hero_hp(run.seed, &played)), &enemy);
        Ok(Preview { enemy, fight })
    }

    /// Buys a Freeze with the open Run's Gold; fails with [`Error::FreezeCap`] at the cap or [`Error::NotEnoughGold`].
    pub fn buy_freeze(&mut self) -> Result<()> {
        let run = self.open_run()?;
        if self.store.freezes()? >= balance::FREEZE_CAP {
            return Err(Error::FreezeCap);
        }
        if self.store.gold(run.id)? < balance::FREEZE_PRICE {
            return Err(Error::NotEnoughGold);
        }
        let recorded_at = self.clock.now().to_utc();
        Ok(self
            .store
            .buy_freeze(run.id, balance::FREEZE_PRICE, recorded_at)?)
    }

    /// Spends a Freeze on the newest miss breaking a Habit's Streak; fails with [`Error::NotRepairable`] or [`Error::NoFreeze`].
    pub fn repair_streak(&mut self, habit: HabitId) -> Result<()> {
        let today = self.today()?;
        let history = self.schedule_history(habit.0)?;
        let marks = self.store.marks(habit.0)?;
        let periods = ledger::periods(&history, &marks, today);
        let frozen = self.store.frozen_periods(habit.0)?;
        if !ledger::repairable(&periods, &frozen, today) {
            return Err(Error::NotRepairable);
        }
        if self.store.freezes()? == 0 {
            return Err(Error::NoFreeze);
        }
        let miss = &periods[ledger::break_at(&periods, &frozen).unwrap()];
        Ok(self.store.spend_freeze(habit.0, miss.end, today)?)
    }

    /// The Freezes the player holds, which persist across Runs.
    pub fn freezes(&mut self) -> Result<u32> {
        self.today()?;
        Ok(self.store.freezes()?)
    }

    fn open_run(&mut self) -> Result<store::StoredRun> {
        let today = self.today()?;
        let opened_on = match self.store.latest_run()? {
            Some(run) if run.closes_on > today => return Ok(run),
            Some(_) => today.week(Weekday::Mon).first_day(),
            None => today,
        };
        let closes_on = calendar::next_monday(today);
        let seed = self.seeds.next_seed();
        let id = self.store.insert_run(opened_on, closes_on, seed)?;
        Ok(store::StoredRun {
            id,
            opened_on,
            closes_on,
            seed,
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

    /// Today's Game date, which never goes backwards when the clock does; closing periods spend Freezes as it moves on.
    pub fn today(&mut self) -> Result<NaiveDate> {
        let now = calendar::game_date(self.clock.now());
        match self.store.last_seen_game_date()? {
            Some(seen) if seen >= now => Ok(seen),
            seen => {
                self.store.set_last_seen_game_date(now)?;
                if let Some(seen) = seen {
                    self.spend_freezes_on_misses(seen, now)?;
                }
                Ok(now)
            }
        }
    }

    /// Spends Freezes, oldest miss first, on the periods that closed after `seen` with a Streak to protect.
    fn spend_freezes_on_misses(&mut self, seen: NaiveDate, today: NaiveDate) -> Result<()> {
        let mut misses = vec![];
        for habit in self.store.habits()? {
            let history = self.schedule_history(habit.id)?;
            let marks = self.store.marks(habit.id)?;
            for period in ledger::periods(&history, &marks, today) {
                if period.closed && !period.fulfilled && period.end >= seen {
                    misses.push((period.end, habit.id));
                }
            }
        }
        misses.sort();
        for (end, habit) in misses {
            if self.store.freezes()? == 0 {
                break;
            }
            let history = self.schedule_history(habit)?;
            let marks = self.store.marks(habit)?;
            let periods = ledger::periods(&history, &marks, today);
            let frozen = self.store.frozen_periods(habit)?;
            let behind = periods.iter().position(|p| p.end == end).unwrap() + 1;
            if ledger::streak(&periods[behind..], &frozen) > 0 {
                self.store.spend_freeze(habit, end, today)?;
            }
        }
        Ok(())
    }
}

fn steps_left(run: &store::StoredRun, plays: &[(usize, NaiveDate)], today: NaiveDate) -> u32 {
    let played_on: Vec<NaiveDate> = plays.iter().map(|(_, on)| *on).collect();
    run::steps(run.opened_on, today, &played_on)
}

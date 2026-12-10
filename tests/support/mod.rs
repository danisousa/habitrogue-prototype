#![allow(dead_code)]

use std::cell::Cell;
use std::rc::Rc;

use chrono::{DateTime, FixedOffset, NaiveDate};
use habitrogue::{Clock, Game, SeedSource};
use rusqlite::Connection;

#[derive(Clone)]
pub struct FakeClock(Rc<Cell<DateTime<FixedOffset>>>);

impl FakeClock {
    pub fn set(&self, at: &str) {
        self.0.set(instant(at));
    }
}

impl Clock for FakeClock {
    fn now(&self) -> DateTime<FixedOffset> {
        self.0.get()
    }
}

pub fn instant(at: &str) -> DateTime<FixedOffset> {
    DateTime::parse_from_rfc3339(at).unwrap()
}

pub fn date(d: &str) -> NaiveDate {
    d.parse().unwrap()
}

pub fn clock_at(at: &str) -> FakeClock {
    FakeClock(Rc::new(Cell::new(instant(at))))
}

pub struct FixedSeed(pub u64);

impl SeedSource for FixedSeed {
    fn next_seed(&mut self) -> u64 {
        self.0
    }
}

pub fn open(conn: Connection, clock: &FakeClock) -> Game {
    Game::open(conn, Box::new(clock.clone()), Box::new(FixedSeed(42))).unwrap()
}

pub fn open_at(at: &str) -> (Game, FakeClock) {
    open_with_seed(at, 42)
}

pub fn open_with_seed(at: &str, seed: u64) -> (Game, FakeClock) {
    let clock = clock_at(at);
    let game = Game::open(
        Connection::open_in_memory().unwrap(),
        Box::new(clock.clone()),
        Box::new(FixedSeed(seed)),
    )
    .unwrap();
    (game, clock)
}

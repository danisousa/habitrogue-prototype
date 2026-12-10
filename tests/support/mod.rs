#![allow(dead_code)]

use std::cell::Cell;
use std::rc::Rc;

use chrono::{DateTime, FixedOffset, NaiveDate};
use habitrogue::{Clock, Game, NodeKind, RestChoice, SeedSource};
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

/// A Game installed Monday 2025-03-03 with `seed`, after playing one safe Node per day through the six layers before the Boss, or `None` if a layer had no safe Node. The clock is left on Sunday 2025-03-09.
pub fn walk_to_boss(seed: u64) -> Option<(Game, FakeClock)> {
    let (game, clock) = walk(seed, 6)?;
    clock.set("2025-03-09T10:00:00+01:00");
    Some((game, clock))
}

/// A Game installed Monday 2025-03-03 with `seed`, after playing one safe Node per day through the first `layers` layers, taking a Freeze as its first reward and Items after, or `None` if one had no safe Node.
pub fn walk(seed: u64, layers: usize) -> Option<(Game, FakeClock)> {
    let (mut game, clock) = open_with_seed("2025-03-03T10:00:00+01:00", seed);
    let map = game.run().unwrap().map;
    for (layer, nodes) in map[..layers].iter().enumerate() {
        clock.set(&format!("2025-03-0{}T10:00:00+01:00", 3 + layer));
        let won = (0..nodes.len()).find(|n| game.preview(*n, &[]).is_ok_and(|p| p.fight.won));
        let safe = |kind| nodes.iter().position(|n| *n == kind);
        if let Some(fight) = won {
            game.choose_fight(fight, &[]).unwrap();
            let freeze = game.freezes().unwrap() == 0;
            let _ = game.pick_reward(if freeze { 2 } else { 0 });
        } else if let Some(rest) = safe(NodeKind::Rest) {
            game.choose_rest(rest, RestChoice::Heal).unwrap();
        } else if let Some(shop) = safe(NodeKind::Shop) {
            game.choose_node(shop).unwrap();
        } else {
            let event = safe(NodeKind::Event)?;
            let options = game.event(event).unwrap().options;
            let option = options
                .iter()
                .position(|o| o.available && o.outcome.hp >= 0)?;
            game.choose_event(event, option).unwrap();
        }
    }
    Some((game, clock))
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

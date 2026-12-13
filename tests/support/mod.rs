#![allow(dead_code)]

use std::cell::Cell;
use std::io::Write;
use std::path::PathBuf;
use std::rc::Rc;

use chrono::{DateTime, FixedOffset, NaiveDate};
use habitrogue::fight::Consumable;
use habitrogue::{Clock, Game, NodeKind, RestChoice, Result, SeedSource, balance};
use rusqlite::{Connection, OpenFlags};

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

/// Node commands aimed at the next layer of the open Run, as a fresh Play screen would send them.
pub trait PlayNow {
    /// [`Game::choose_node`] at the `node`th Node of the current layer; fails like it.
    fn choose_node_now(&mut self, node: usize) -> Result<()>;
    /// [`Game::choose_event`] at the `node`th Node of the current layer; fails like it.
    fn choose_event_now(&mut self, node: usize, option: usize) -> Result<()>;
    /// [`Game::choose_rest`] at the `node`th Node of the current layer; fails like it.
    fn choose_rest_now(&mut self, node: usize, choice: RestChoice) -> Result<()>;
    /// [`Game::choose_fight`] at the `node`th Node of the current layer; fails like it.
    fn choose_fight_now(&mut self, node: usize, consumables: &[Consumable]) -> Result<()>;
}

impl PlayNow for Game {
    fn choose_node_now(&mut self, node: usize) -> Result<()> {
        let at = self.run()?.node(node);
        self.choose_node(at)
    }

    fn choose_event_now(&mut self, node: usize, option: usize) -> Result<()> {
        let at = self.run()?.node(node);
        self.choose_event(at, option)
    }

    fn choose_rest_now(&mut self, node: usize, choice: RestChoice) -> Result<()> {
        let at = self.run()?.node(node);
        self.choose_rest(at, choice)
    }

    fn choose_fight_now(&mut self, node: usize, consumables: &[Consumable]) -> Result<()> {
        let at = self.run()?.node(node);
        self.choose_fight(at, consumables)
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
    walk_on(Connection::open_in_memory().unwrap(), seed, layers)
}

/// [`walk`] over a Game opened on `conn`.
pub fn walk_on(conn: Connection, seed: u64, layers: usize) -> Option<(Game, FakeClock)> {
    let clock = clock_at("2025-03-03T10:00:00+01:00");
    let mut game = Game::open(conn, Box::new(clock.clone()), Box::new(FixedSeed(seed))).unwrap();
    let map = game.run().unwrap().map;
    for (layer, nodes) in map[..layers].iter().enumerate() {
        clock.set(&format!("2025-03-0{}T10:00:00+01:00", 3 + layer));
        let won = (0..nodes.len()).find(|n| game.preview(*n, &[]).is_ok_and(|p| p.fight.won));
        let safe = |kind| nodes.iter().position(|n| *n == kind);
        if let Some(fight) = won {
            game.choose_fight_now(fight, &[]).unwrap();
            let freeze = game.freezes().unwrap() == 0;
            let _ = game.pick_reward(if freeze { 2 } else { 0 });
        } else if let Some(rest) = safe(NodeKind::Rest) {
            game.choose_rest_now(rest, RestChoice::Heal).unwrap();
        } else if let Some(shop) = safe(NodeKind::Shop) {
            game.choose_node_now(shop).unwrap();
        } else {
            let event = safe(NodeKind::Event)?;
            let options = game.event(event).unwrap().options;
            let option = options
                .iter()
                .position(|o| o.available && o.outcome.hp >= 0)?;
            game.choose_event_now(event, option).unwrap();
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

/// Feeds the Pet enough Pi tasks through a throwaway inbox to reach `stage`.
pub fn grow_pet(game: &mut Game, stage: usize) {
    let path: PathBuf = std::env::temp_dir().join(format!(
        "habitrogue-grow-pet-{}-{:?}.jsonl",
        std::process::id(),
        std::thread::current().id()
    ));
    let mut file = std::fs::File::create(&path).unwrap();
    for n in 0..balance::STAGE_XP[stage - 1] / balance::XP_PER_PI_TASK {
        writeln!(
            file,
            r#"{{"id":"t{n}","ts":"2025-03-03T09:00:00.000Z","type":"agent_settled","sessionId":"s1","cwd":"/tmp","aborted":false,"isChild":false,"succeededEdits":1,"failedEdits":0}}"#
        )
        .unwrap();
    }
    game.ingest(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
}

/// A connection to the shared in-memory database `name`, which lives while any connection to it is open.
pub fn shared_memory(name: &str) -> Connection {
    Connection::open_with_flags(
        format!("file:{name}?mode=memory&cache=shared"),
        OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_CREATE
            | OpenFlags::SQLITE_OPEN_URI,
    )
    .unwrap()
}

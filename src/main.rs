//! Binary entry point: opens the Game on the user's database, or on the dev database in dev mode, and runs the TUI fed by the pi inbox.

#[cfg(debug_assertions)]
mod dev;
mod tui;

use std::error::Error;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{DateTime, FixedOffset, Local};
use habitrogue::{Clock, Game, SeedSource};
use rusqlite::Connection;

struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> DateTime<FixedOffset> {
        Local::now().fixed_offset()
    }
}

struct TimeSeeds;

impl SeedSource for TimeSeeds {
    fn next_seed(&mut self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos() as u64
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let dir = PathBuf::from(std::env::var("HOME")?).join(".local/share/habitrogue");
    std::fs::create_dir_all(&dir)?;
    let inbox = dir.join("inbox.jsonl");
    #[cfg(debug_assertions)]
    {
        let args: Vec<String> = std::env::args().skip(1).collect();
        if args.iter().any(|a| a == "--dev") {
            let (db, offset) = (dir.join("dev.db"), dir.join("dev.clock"));
            if args.iter().any(|a| a == "--reset") {
                for path in [&db, &offset] {
                    if path.exists() {
                        std::fs::remove_file(path)?;
                    }
                }
            }
            let clock = dev::DevClock::load(offset)?;
            let game = Game::open(
                Connection::open(db)?,
                Box::new(clock.clone()),
                Box::new(TimeSeeds),
            )?;
            return tui::run_dev(game, inbox, clock);
        }
    }
    let game = Game::open(
        Connection::open(dir.join("habitrogue.db"))?,
        Box::new(SystemClock),
        Box::new(TimeSeeds),
    )?;
    tui::run(game, inbox)
}

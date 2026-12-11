//! Dev mode: a clock shifted forward by an offset persisted next to the dev database, for playtesting without waiting.

use std::cell::Cell;
use std::io;
use std::path::PathBuf;
use std::rc::Rc;

use chrono::{DateTime, FixedOffset, Local, NaiveDate, NaiveTime, TimeDelta};
use habitrogue::Clock;

/// The real clock plus an offset that only grows; clones share the offset, so the TUI moves the Game's clock.
#[derive(Clone)]
pub struct DevClock {
    offset: Rc<Cell<TimeDelta>>,
    path: PathBuf,
}

impl DevClock {
    /// The clock with the offset saved at `path`, or none if the file is missing; fails if it cannot be read.
    pub fn load(path: PathBuf) -> io::Result<Self> {
        let seconds = match std::fs::read_to_string(&path) {
            Ok(text) => text.trim().parse().map_err(io::Error::other)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => 0,
            Err(e) => return Err(e),
        };
        Ok(Self {
            offset: Rc::new(Cell::new(TimeDelta::seconds(seconds))),
            path,
        })
    }

    /// Moves the clock to 04:00 on `date`, where that Game date starts, unless it is already past it; fails if the offset cannot be saved.
    pub fn jump_to(&self, date: NaiveDate) -> io::Result<()> {
        let start = date
            .and_time(NaiveTime::from_hms_opt(4, 0, 0).unwrap())
            .and_local_timezone(Local)
            .earliest()
            .unwrap();
        // Rounded up to whole seconds so the saved offset never lands just before 04:00, on the previous Game date.
        let offset =
            TimeDelta::seconds(start.signed_duration_since(Local::now()).num_seconds() + 1);
        if offset <= self.offset.get() {
            return Ok(());
        }
        self.offset.set(offset);
        std::fs::write(&self.path, offset.num_seconds().to_string())
    }
}

impl Clock for DevClock {
    fn now(&self) -> DateTime<FixedOffset> {
        (Local::now() + self.offset.get()).fixed_offset()
    }
}

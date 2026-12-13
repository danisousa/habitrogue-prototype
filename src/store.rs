//! Store: the SQLite schema, its migrations and the raw facts.

use chrono::{DateTime, NaiveDate, Utc};
use rusqlite::{Connection, OptionalExtension, Result};

const MIGRATIONS: &[&str] = &[
    "
    CREATE TABLE last_seen (
        id INTEGER PRIMARY KEY CHECK (id = 1),
        game_date TEXT NOT NULL
    );
    CREATE TABLE habits (
        id INTEGER PRIMARY KEY,
        name TEXT NOT NULL
    );
    CREATE TABLE habit_schedules (
        habit_id INTEGER NOT NULL REFERENCES habits (id),
        from_game_date TEXT NOT NULL,
        schedule TEXT NOT NULL,
        PRIMARY KEY (habit_id, from_game_date)
    );
    CREATE TABLE habit_marks (
        habit_id INTEGER NOT NULL REFERENCES habits (id),
        counts_for TEXT NOT NULL,
        recorded_on TEXT NOT NULL,
        recorded_at TEXT NOT NULL,
        PRIMARY KEY (habit_id, counts_for)
    );
",
    "
    CREATE TABLE runs (
        id INTEGER PRIMARY KEY,
        opened_on TEXT NOT NULL,
        closes_on TEXT NOT NULL
    );
    CREATE TABLE gold_ledger (
        run_id INTEGER NOT NULL REFERENCES runs (id),
        amount INTEGER NOT NULL,
        recorded_at TEXT NOT NULL
    );
",
    "
    CREATE TABLE freeze_purchases (
        run_id INTEGER NOT NULL REFERENCES runs (id),
        recorded_at TEXT NOT NULL
    );
    CREATE TABLE freeze_spends (
        habit_id INTEGER,
        period_end TEXT NOT NULL,
        spent_on TEXT NOT NULL,
        refunded_on TEXT
    );
",
    "
    ALTER TABLE runs ADD COLUMN seed INTEGER NOT NULL DEFAULT 0;
    CREATE TABLE node_plays (
        run_id INTEGER NOT NULL REFERENCES runs (id),
        node INTEGER NOT NULL,
        played_on TEXT NOT NULL,
        recorded_at TEXT NOT NULL
    );
",
    "
    CREATE TABLE purchases (
        run_id INTEGER NOT NULL REFERENCES runs (id),
        layer INTEGER NOT NULL,
        offer INTEGER NOT NULL,
        goods TEXT NOT NULL,
        recorded_at TEXT NOT NULL
    );
    CREATE TABLE fight_consumables (
        run_id INTEGER NOT NULL REFERENCES runs (id),
        layer INTEGER NOT NULL,
        consumable TEXT NOT NULL
    );
",
    "
    CREATE TABLE rewards (
        run_id INTEGER NOT NULL REFERENCES runs (id),
        layer INTEGER NOT NULL,
        reward TEXT NOT NULL,
        recorded_at TEXT NOT NULL
    );
    CREATE TABLE rest_upgrades (
        run_id INTEGER NOT NULL REFERENCES runs (id),
        layer INTEGER NOT NULL,
        item INTEGER NOT NULL
    );
",
    "
    CREATE TABLE quests (
        id INTEGER PRIMARY KEY,
        name TEXT NOT NULL,
        size TEXT NOT NULL,
        due_on TEXT,
        created_on TEXT NOT NULL,
        completed_on TEXT,
        completed_at TEXT
    );
",
    "
    CREATE TABLE event_choices (
        run_id INTEGER NOT NULL REFERENCES runs (id),
        layer INTEGER NOT NULL,
        option INTEGER NOT NULL,
        freezes INTEGER NOT NULL
    );
",
    "
    CREATE TABLE essence_ledger (
        run_id INTEGER UNIQUE REFERENCES runs (id),
        amount INTEGER NOT NULL,
        recorded_at TEXT NOT NULL
    );
",
    "
    CREATE TABLE unlocks (
        unlock TEXT PRIMARY KEY,
        price INTEGER NOT NULL,
        from_run_id INTEGER NOT NULL,
        recorded_at TEXT NOT NULL
    );
",
    "
    CREATE TABLE pi_facts (
        id TEXT PRIMARY KEY,
        ts TEXT NOT NULL,
        type TEXT NOT NULL,
        session_id TEXT NOT NULL,
        cwd TEXT NOT NULL,
        aborted INTEGER NOT NULL,
        is_child INTEGER NOT NULL,
        succeeded_edits INTEGER NOT NULL,
        failed_edits INTEGER NOT NULL,
        ingested_at TEXT NOT NULL
    );
    CREATE TABLE pet_seen (
        id INTEGER PRIMARY KEY CHECK (id = 1),
        xp INTEGER NOT NULL
    );
",
    "
    ALTER TABLE runs ADD COLUMN ability TEXT;
    ALTER TABLE purchases ADD COLUMN stock INTEGER NOT NULL DEFAULT 0;
    CREATE TABLE ability_uses (
        run_id INTEGER NOT NULL REFERENCES runs (id),
        layer INTEGER NOT NULL,
        node INTEGER NOT NULL,
        ability TEXT NOT NULL,
        recorded_at TEXT NOT NULL
    );
",
    "
    CREATE TABLE pet_tint (
        id INTEGER PRIMARY KEY CHECK (id = 1),
        tint TEXT NOT NULL
    );
",
];

/// A settled pi run as the inbox reports it, before the Pi task rule is applied.
pub struct PiFact {
    pub id: String,
    pub ts: String,
    pub kind: String,
    pub session_id: String,
    pub cwd: String,
    pub aborted: bool,
    pub is_child: bool,
    pub succeeded_edits: u32,
    pub failed_edits: u32,
}

/// A Habit row with its latest Schedule key.
pub struct StoredHabit {
    pub id: i64,
    pub name: String,
    pub schedule: String,
}

/// A Quest row.
pub struct StoredQuest {
    pub id: i64,
    pub name: String,
    pub size: String,
    pub due_on: Option<NaiveDate>,
    pub created_on: NaiveDate,
    pub completed_on: Option<NaiveDate>,
}

fn stored_quest(r: &rusqlite::Row) -> Result<StoredQuest> {
    Ok(StoredQuest {
        id: r.get(0)?,
        name: r.get(1)?,
        size: r.get(2)?,
        due_on: r.get(3)?,
        created_on: r.get(4)?,
        completed_on: r.get(5)?,
    })
}

/// A Run row.
pub struct StoredRun {
    pub id: i64,
    pub opened_on: NaiveDate,
    pub closes_on: NaiveDate,
    pub seed: u64,
}

/// The raw facts in one SQLite connection.
pub struct Store {
    conn: Connection,
}

impl Store {
    /// Runs pending migrations on `conn`, each with its `user_version` bump in one transaction.
    pub fn open(mut conn: Connection) -> Result<Store> {
        let version: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
        for (i, sql) in MIGRATIONS.iter().enumerate().skip(version as usize) {
            let tx = conn.transaction()?;
            tx.execute_batch(sql)?;
            tx.pragma_update(None, "user_version", i as i64 + 1)?;
            tx.commit()?;
        }
        Ok(Store { conn })
    }

    /// The latest Game date the Game has seen, if any.
    pub fn last_seen_game_date(&self) -> Result<Option<NaiveDate>> {
        self.conn
            .query_row("SELECT game_date FROM last_seen", [], |r| r.get(0))
            .optional()
    }

    /// Inserts a Habit with its first Schedule from `from`; returns its id.
    pub fn insert_habit(&self, name: &str, schedule: &str, from: NaiveDate) -> Result<i64> {
        self.conn
            .execute("INSERT INTO habits (name) VALUES (?1)", [name])?;
        let id = self.conn.last_insert_rowid();
        self.conn.execute(
            "INSERT INTO habit_schedules (habit_id, from_game_date, schedule) VALUES (?1, ?2, ?3)",
            (id, from, schedule),
        )?;
        Ok(id)
    }

    /// Renames a Habit.
    pub fn rename_habit(&self, habit_id: i64, name: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE habits SET name = ?2 WHERE id = ?1",
            (habit_id, name),
        )?;
        Ok(())
    }

    /// Sets a Habit's Schedule from `from`, replacing one already set for that Game date.
    pub fn set_schedule(&self, habit_id: i64, from: NaiveDate, schedule: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO habit_schedules (habit_id, from_game_date, schedule) VALUES (?1, ?2, ?3)
             ON CONFLICT (habit_id, from_game_date) DO UPDATE SET schedule = excluded.schedule",
            (habit_id, from, schedule),
        )?;
        Ok(())
    }

    /// Deletes a Habit with its Schedule history and marks.
    pub fn delete_habit(&mut self, habit_id: i64) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM habit_marks WHERE habit_id = ?1", [habit_id])?;
        tx.execute(
            "DELETE FROM habit_schedules WHERE habit_id = ?1",
            [habit_id],
        )?;
        // Freezes spent on a deleted Habit stay spent, detached so a reused id does not inherit them.
        tx.execute(
            "UPDATE freeze_spends SET habit_id = NULL WHERE habit_id = ?1",
            [habit_id],
        )?;
        tx.execute("DELETE FROM habits WHERE id = ?1", [habit_id])?;
        tx.commit()
    }

    /// All Habits in creation order.
    pub fn habits(&self) -> Result<Vec<StoredHabit>> {
        let mut stmt = self.conn.prepare(
            "SELECT h.id, h.name, s.schedule FROM habits h
             JOIN habit_schedules s ON s.habit_id = h.id
             AND s.from_game_date = (SELECT MAX(from_game_date) FROM habit_schedules WHERE habit_id = h.id)
             ORDER BY h.id",
        )?;
        stmt.query_map([], |r| {
            Ok(StoredHabit {
                id: r.get(0)?,
                name: r.get(1)?,
                schedule: r.get(2)?,
            })
        })?
        .collect()
    }

    /// Records a mark, ignoring one already recorded for the same Game date; returns whether it was new.
    pub fn insert_mark(
        &self,
        habit_id: i64,
        counts_for: NaiveDate,
        recorded_on: NaiveDate,
        recorded_at: DateTime<Utc>,
    ) -> Result<bool> {
        let inserted = self.conn.execute(
            "INSERT OR IGNORE INTO habit_marks (habit_id, counts_for, recorded_on, recorded_at) VALUES (?1, ?2, ?3, ?4)",
            (habit_id, counts_for, recorded_on, recorded_at),
        )?;
        Ok(inserted == 1)
    }

    /// Inserts a Quest created on `created_on`; returns its id.
    pub fn insert_quest(
        &self,
        name: &str,
        size: &str,
        due_on: Option<NaiveDate>,
        created_on: NaiveDate,
    ) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO quests (name, size, due_on, created_on) VALUES (?1, ?2, ?3, ?4)",
            (name, size, due_on, created_on),
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// The Quest with `quest_id`.
    pub fn quest(&self, quest_id: i64) -> Result<StoredQuest> {
        self.conn.query_row(
            "SELECT id, name, size, due_on, created_on, completed_on FROM quests WHERE id = ?1",
            [quest_id],
            stored_quest,
        )
    }

    /// Sets a Quest's name, size and due date.
    pub fn update_quest(
        &self,
        quest_id: i64,
        name: &str,
        size: &str,
        due_on: Option<NaiveDate>,
    ) -> Result<()> {
        self.conn.execute(
            "UPDATE quests SET name = ?2, size = ?3, due_on = ?4 WHERE id = ?1",
            (quest_id, name, size, due_on),
        )?;
        Ok(())
    }

    /// Deletes a Quest.
    pub fn delete_quest(&self, quest_id: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM quests WHERE id = ?1", [quest_id])?;
        Ok(())
    }

    /// The Quests not yet completed, in creation order.
    pub fn open_quests(&self) -> Result<Vec<StoredQuest>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, size, due_on, created_on, completed_on FROM quests
             WHERE completed_on IS NULL ORDER BY id",
        )?;
        stmt.query_map([], stored_quest)?.collect()
    }

    /// Completes a Quest on `on`, paying `gold` into a Run only if it was still open.
    pub fn complete_quest(
        &mut self,
        quest_id: i64,
        on: NaiveDate,
        run_id: i64,
        gold: u32,
        recorded_at: DateTime<Utc>,
    ) -> Result<()> {
        let tx = self.conn.transaction()?;
        let completed = tx.execute(
            "UPDATE quests SET completed_on = ?2, completed_at = ?3
             WHERE id = ?1 AND completed_on IS NULL",
            (quest_id, on, recorded_at),
        )?;
        if completed == 0 {
            return Ok(());
        }
        tx.execute(
            "INSERT INTO gold_ledger (run_id, amount, recorded_at) VALUES (?1, ?2, ?3)",
            (run_id, gold, recorded_at),
        )?;
        tx.commit()
    }

    /// Records Gold earned into a Run.
    pub fn insert_gold(&self, run_id: i64, amount: u32, recorded_at: DateTime<Utc>) -> Result<()> {
        self.conn.execute(
            "INSERT INTO gold_ledger (run_id, amount, recorded_at) VALUES (?1, ?2, ?3)",
            (run_id, amount, recorded_at),
        )?;
        Ok(())
    }

    /// Buys a Freeze with Gold from a Run.
    pub fn buy_freeze(
        &mut self,
        run_id: i64,
        price: u32,
        recorded_at: DateTime<Utc>,
    ) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO freeze_purchases (run_id, recorded_at) VALUES (?1, ?2)",
            (run_id, recorded_at),
        )?;
        tx.execute(
            "INSERT INTO gold_ledger (run_id, amount, recorded_at) VALUES (?1, ?2, ?3)",
            (run_id, -i64::from(price), recorded_at),
        )?;
        tx.commit()
    }

    /// Freezes held: bought, picked as a reward or found at an event, minus spent and not refunded.
    pub fn freezes(&self) -> Result<u32> {
        self.conn.query_row(
            "SELECT (SELECT COUNT(*) FROM freeze_purchases)
                  + (SELECT COUNT(*) FROM rewards WHERE reward = 'freeze')
                  + (SELECT COALESCE(SUM(freezes), 0) FROM event_choices)
                  - (SELECT COUNT(*) FROM freeze_spends WHERE refunded_on IS NULL)",
            [],
            |r| r.get(0),
        )
    }

    /// Spends a Freeze on the Habit period ending `period_end`.
    pub fn spend_freeze(&self, habit_id: i64, period_end: NaiveDate, on: NaiveDate) -> Result<()> {
        self.conn.execute(
            "INSERT INTO freeze_spends (habit_id, period_end, spent_on) VALUES (?1, ?2, ?3)",
            (habit_id, period_end, on),
        )?;
        Ok(())
    }

    /// Refunds the Freeze spent on the Habit period ending `period_end`.
    pub fn refund_freeze(&self, habit_id: i64, period_end: NaiveDate, on: NaiveDate) -> Result<()> {
        self.conn.execute(
            "UPDATE freeze_spends SET refunded_on = ?3
             WHERE habit_id = ?1 AND period_end = ?2 AND refunded_on IS NULL",
            (habit_id, period_end, on),
        )?;
        Ok(())
    }

    /// The ends of a Habit's periods a Freeze covers.
    pub fn frozen_periods(&self, habit_id: i64) -> Result<Vec<NaiveDate>> {
        let mut stmt = self.conn.prepare(
            "SELECT period_end FROM freeze_spends WHERE habit_id = ?1 AND refunded_on IS NULL",
        )?;
        stmt.query_map([habit_id], |r| r.get(0))?.collect()
    }

    /// Pays a closed Run's Essence, once per Run.
    pub fn pay_essence(&self, run_id: i64, amount: u32, recorded_at: DateTime<Utc>) -> Result<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO essence_ledger (run_id, amount, recorded_at) VALUES (?1, ?2, ?3)",
            (run_id, amount, recorded_at),
        )?;
        Ok(())
    }

    /// Dev mode only: records Essence tied to no Run.
    #[cfg(debug_assertions)]
    pub fn grant_essence(&self, amount: u32, recorded_at: DateTime<Utc>) -> Result<()> {
        self.conn.execute(
            "INSERT INTO essence_ledger (run_id, amount, recorded_at) VALUES (NULL, ?1, ?2)",
            (amount, recorded_at),
        )?;
        Ok(())
    }

    /// The Essence balance: paid by closed Runs and granted, minus spent on Unlocks.
    pub fn essence(&self) -> Result<u32> {
        self.conn.query_row(
            "SELECT (SELECT COALESCE(SUM(amount), 0) FROM essence_ledger)
                  - (SELECT COALESCE(SUM(price), 0) FROM unlocks)",
            [],
            |r| r.get(0),
        )
    }

    /// Buys an Unlock with Essence, joining the pools of the latest Run if none of its Nodes was played and not `next_run`, else from the next Run on; returns false without buying if the Essence balance is short.
    pub fn buy_unlock(
        &self,
        unlock: &str,
        price: u32,
        next_run: bool,
        recorded_at: DateTime<Utc>,
    ) -> Result<bool> {
        // One statement, so the balance check, the Run it joins and the insert see the same snapshot across connections.
        // Run ids only grow by one, so the next Run's id is known before it opens.
        let bought = self.conn.execute(
            "INSERT INTO unlocks (unlock, price, from_run_id, recorded_at)
             SELECT ?1, ?2,
                    CASE WHEN ?3 OR EXISTS (SELECT 1 FROM node_plays WHERE run_id = latest.id)
                         THEN latest.id + 1 ELSE latest.id END,
                    ?4
             FROM (SELECT MAX(id) AS id FROM runs) AS latest
             WHERE (SELECT COALESCE(SUM(amount), 0) FROM essence_ledger)
                 - (SELECT COALESCE(SUM(price), 0) FROM unlocks) >= ?2",
            (unlock, price, next_run, recorded_at),
        )?;
        Ok(bought == 1)
    }

    /// The Unlocks owned as `(unlock, from_run_id)`.
    pub fn unlocks(&self) -> Result<Vec<(String, i64)>> {
        let mut stmt = self
            .conn
            .prepare("SELECT unlock, from_run_id FROM unlocks")?;
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect()
    }

    /// Records a pi fact, ignoring one whose id was already ingested.
    pub fn insert_pi_fact(&self, fact: &PiFact, ingested_at: DateTime<Utc>) -> Result<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO pi_facts (id, ts, type, session_id, cwd, aborted, is_child, succeeded_edits, failed_edits, ingested_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            (
                &fact.id,
                &fact.ts,
                &fact.kind,
                &fact.session_id,
                &fact.cwd,
                fact.aborted,
                fact.is_child,
                fact.succeeded_edits,
                fact.failed_edits,
                ingested_at,
            ),
        )?;
        Ok(())
    }

    /// The XP the player last saw the Pet with, 0 if never.
    pub fn seen_xp(&self) -> Result<u32> {
        Ok(self
            .conn
            .query_row("SELECT xp FROM pet_seen", [], |r| r.get(0))
            .optional()?
            .unwrap_or(0))
    }

    /// Records `xp` as the XP the player last saw the Pet with.
    pub fn set_seen_xp(&self, xp: u32) -> Result<()> {
        self.conn.execute(
            "INSERT INTO pet_seen (id, xp) VALUES (1, ?1)
             ON CONFLICT (id) DO UPDATE SET xp = excluded.xp",
            [xp],
        )?;
        Ok(())
    }

    /// The Tint picked for the Pet, if one was ever picked.
    pub fn tint(&self) -> Result<Option<String>> {
        self.conn
            .query_row("SELECT tint FROM pet_tint", [], |r| r.get(0))
            .optional()
    }

    /// Records `tint` as the Tint picked for the Pet.
    pub fn set_tint(&self, tint: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO pet_tint (id, tint) VALUES (1, ?1)
             ON CONFLICT (id) DO UPDATE SET tint = excluded.tint",
            [tint],
        )?;
        Ok(())
    }

    /// Every ingested pi fact.
    pub fn pi_facts(&self) -> Result<Vec<PiFact>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, ts, type, session_id, cwd, aborted, is_child, succeeded_edits, failed_edits FROM pi_facts",
        )?;
        stmt.query_map([], |r| {
            Ok(PiFact {
                id: r.get(0)?,
                ts: r.get(1)?,
                kind: r.get(2)?,
                session_id: r.get(3)?,
                cwd: r.get(4)?,
                aborted: r.get(5)?,
                is_child: r.get(6)?,
                succeeded_edits: r.get(7)?,
                failed_edits: r.get(8)?,
            })
        })?
        .collect()
    }

    /// The Gold balance of a Run.
    pub fn gold(&self, run_id: i64) -> Result<u32> {
        self.conn.query_row(
            "SELECT COALESCE(SUM(amount), 0) FROM gold_ledger WHERE run_id = ?1",
            [run_id],
            |r| r.get(0),
        )
    }

    /// The Game dates a Habit is marked for.
    pub fn marks(&self, habit_id: i64) -> Result<Vec<NaiveDate>> {
        let mut stmt = self
            .conn
            .prepare("SELECT counts_for FROM habit_marks WHERE habit_id = ?1")?;
        stmt.query_map([habit_id], |r| r.get(0))?.collect()
    }

    /// A Habit's Schedule history as `(from, key)`, oldest first.
    pub fn schedules(&self, habit_id: i64) -> Result<Vec<(NaiveDate, String)>> {
        let mut stmt = self.conn.prepare(
            "SELECT from_game_date, schedule FROM habit_schedules WHERE habit_id = ?1 ORDER BY from_game_date",
        )?;
        stmt.query_map([habit_id], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect()
    }

    /// The most recently opened Run, if any.
    pub fn latest_run(&self) -> Result<Option<StoredRun>> {
        self.conn
            .query_row(
                "SELECT id, opened_on, closes_on, seed FROM runs ORDER BY id DESC LIMIT 1",
                [],
                |r| {
                    Ok(StoredRun {
                        id: r.get(0)?,
                        opened_on: r.get(1)?,
                        closes_on: r.get(2)?,
                        // SQLite integers are signed; the seed round-trips through its bits.
                        seed: r.get::<_, i64>(3)? as u64,
                    })
                },
            )
            .optional()
    }

    /// The Ability picked for a Run, if any.
    pub fn ability(&self, run_id: i64) -> Result<Option<String>> {
        self.conn
            .query_row("SELECT ability FROM runs WHERE id = ?1", [run_id], |r| {
                r.get(0)
            })
    }

    /// Sets the Ability picked for a Run.
    pub fn set_ability(&self, run_id: i64, ability: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE runs SET ability = ?2 WHERE id = ?1",
            (run_id, ability),
        )?;
        Ok(())
    }

    /// Opens a Run; returns its id.
    pub fn insert_run(&self, opened_on: NaiveDate, closes_on: NaiveDate, seed: u64) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO runs (opened_on, closes_on, seed) VALUES (?1, ?2, ?3)",
            (opened_on, closes_on, seed as i64),
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Records a use of a Run's Ability at the Node `node` of `layer`.
    pub fn insert_ability_use(
        &self,
        run_id: i64,
        layer: usize,
        node: usize,
        ability: &str,
        recorded_at: DateTime<Utc>,
    ) -> Result<()> {
        self.conn.execute(
            "INSERT INTO ability_uses (run_id, layer, node, ability, recorded_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            (run_id, layer as i64, node as i64, ability, recorded_at),
        )?;
        Ok(())
    }

    /// A Run's Ability uses as `(layer, node, ability)`, oldest first.
    pub fn ability_uses(&self, run_id: i64) -> Result<Vec<(usize, usize, String)>> {
        let mut stmt = self.conn.prepare(
            "SELECT layer, node, ability FROM ability_uses WHERE run_id = ?1 ORDER BY rowid",
        )?;
        stmt.query_map([run_id], |r| {
            Ok((
                r.get::<_, i64>(0)? as usize,
                r.get::<_, i64>(1)? as usize,
                r.get(2)?,
            ))
        })?
        .collect()
    }

    /// Records the Node chosen in `layer` of a Run, by its position in that layer, with the Consumables spent on it, the Item upgraded there by its position, the event option taken with the Freezes it gave, or the Ability used to pass it.
    #[allow(clippy::too_many_arguments)]
    pub fn insert_play(
        &mut self,
        run_id: i64,
        layer: usize,
        node: usize,
        consumables: &[&str],
        upgrade: Option<usize>,
        event: Option<(usize, u32)>,
        ability: Option<&str>,
        played_on: NaiveDate,
        recorded_at: DateTime<Utc>,
    ) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO node_plays (run_id, node, played_on, recorded_at) VALUES (?1, ?2, ?3, ?4)",
            (run_id, node as i64, played_on, recorded_at),
        )?;
        for consumable in consumables {
            tx.execute(
                "INSERT INTO fight_consumables (run_id, layer, consumable) VALUES (?1, ?2, ?3)",
                (run_id, layer as i64, consumable),
            )?;
        }
        if let Some(item) = upgrade {
            tx.execute(
                "INSERT INTO rest_upgrades (run_id, layer, item) VALUES (?1, ?2, ?3)",
                (run_id, layer as i64, item as i64),
            )?;
        }
        if let Some((option, freezes)) = event {
            tx.execute(
                "INSERT INTO event_choices (run_id, layer, option, freezes) VALUES (?1, ?2, ?3, ?4)",
                (run_id, layer as i64, option as i64, freezes),
            )?;
        }
        if let Some(ability) = ability {
            tx.execute(
                "INSERT INTO ability_uses (run_id, layer, node, ability, recorded_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                (run_id, layer as i64, node as i64, ability, recorded_at),
            )?;
        }
        tx.commit()
    }

    /// A Run's plays as `(node, played_on)`, in layer order.
    pub fn plays(&self, run_id: i64) -> Result<Vec<(usize, NaiveDate)>> {
        let mut stmt = self
            .conn
            .prepare("SELECT node, played_on FROM node_plays WHERE run_id = ?1 ORDER BY rowid")?;
        stmt.query_map([run_id], |r| Ok((r.get::<_, i64>(0)? as usize, r.get(1)?)))?
            .collect()
    }

    /// Buys the `offer`th offer of the `stock`th stock of the shop in `layer` of a Run with its Gold.
    #[allow(clippy::too_many_arguments)]
    pub fn buy(
        &mut self,
        run_id: i64,
        layer: usize,
        stock: usize,
        offer: usize,
        goods: &str,
        price: u32,
        recorded_at: DateTime<Utc>,
    ) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO purchases (run_id, layer, stock, offer, goods, recorded_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            (run_id, layer as i64, stock as i64, offer as i64, goods, recorded_at),
        )?;
        tx.execute(
            "INSERT INTO gold_ledger (run_id, amount, recorded_at) VALUES (?1, ?2, ?3)",
            (run_id, -i64::from(price), recorded_at),
        )?;
        tx.commit()
    }

    /// A Run's purchases as `(layer, stock, offer, goods)`, oldest first.
    pub fn purchases(&self, run_id: i64) -> Result<Vec<(usize, usize, usize, String)>> {
        let mut stmt = self.conn.prepare(
            "SELECT layer, stock, offer, goods FROM purchases WHERE run_id = ?1 ORDER BY rowid",
        )?;
        stmt.query_map([run_id], |r| {
            Ok((
                r.get::<_, i64>(0)? as usize,
                r.get::<_, i64>(1)? as usize,
                r.get::<_, i64>(2)? as usize,
                r.get(3)?,
            ))
        })?
        .collect()
    }

    /// Records the reward picked after the fight in `layer` of a Run.
    pub fn insert_reward(
        &self,
        run_id: i64,
        layer: usize,
        reward: &str,
        recorded_at: DateTime<Utc>,
    ) -> Result<()> {
        self.conn.execute(
            "INSERT INTO rewards (run_id, layer, reward, recorded_at) VALUES (?1, ?2, ?3, ?4)",
            (run_id, layer as i64, reward, recorded_at),
        )?;
        Ok(())
    }

    /// A Run's picked rewards as `(layer, reward)`, oldest first.
    pub fn rewards(&self, run_id: i64) -> Result<Vec<(usize, String)>> {
        let mut stmt = self
            .conn
            .prepare("SELECT layer, reward FROM rewards WHERE run_id = ?1 ORDER BY rowid")?;
        stmt.query_map([run_id], |r| Ok((r.get::<_, i64>(0)? as usize, r.get(1)?)))?
            .collect()
    }

    /// The event options taken in a Run as `(layer, option)`.
    pub fn event_choices(&self, run_id: i64) -> Result<Vec<(usize, usize)>> {
        let mut stmt = self
            .conn
            .prepare("SELECT layer, option FROM event_choices WHERE run_id = ?1")?;
        stmt.query_map([run_id], |r| {
            Ok((r.get::<_, i64>(0)? as usize, r.get::<_, i64>(1)? as usize))
        })?
        .collect()
    }

    /// The Consumables spent in a Run's fights as `(layer, consumable)`.
    pub fn spent_consumables(&self, run_id: i64) -> Result<Vec<(usize, String)>> {
        let mut stmt = self
            .conn
            .prepare("SELECT layer, consumable FROM fight_consumables WHERE run_id = ?1")?;
        stmt.query_map([run_id], |r| Ok((r.get::<_, i64>(0)? as usize, r.get(1)?)))?
            .collect()
    }

    /// The Items upgraded at a Run's rests as `(layer, item)`, by the Item's position in the Hero's Items.
    pub fn upgrades(&self, run_id: i64) -> Result<Vec<(usize, usize)>> {
        let mut stmt = self
            .conn
            .prepare("SELECT layer, item FROM rest_upgrades WHERE run_id = ?1")?;
        stmt.query_map([run_id], |r| {
            Ok((r.get::<_, i64>(0)? as usize, r.get::<_, i64>(1)? as usize))
        })?
        .collect()
    }

    /// Stores the latest Game date seen.
    pub fn set_last_seen_game_date(&self, date: NaiveDate) -> Result<()> {
        self.conn.execute(
            "INSERT INTO last_seen (id, game_date) VALUES (1, ?1)
             ON CONFLICT (id) DO UPDATE SET game_date = excluded.game_date",
            [date],
        )?;
        Ok(())
    }
}

mod support;

use habitrogue::Game;
use rusqlite::{Connection, OpenFlags};
use support::{FixedSeed, clock_at};

fn shared_memory(name: &str) -> Connection {
    Connection::open_with_flags(
        format!("file:{name}?mode=memory&cache=shared"),
        OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_CREATE
            | OpenFlags::SQLITE_OPEN_URI,
    )
    .unwrap()
}

fn table_exists(conn: &Connection, name: &str) -> bool {
    conn.query_row(
        "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
        [name],
        |r| r.get::<_, i64>(0),
    )
    .unwrap()
        == 1
}

#[test]
fn a_failed_migration_leaves_nothing_behind() {
    let inspector = shared_memory("failed_migration");
    // Pretend the first migration ran and block the last statement of the second.
    inspector
        .execute_batch("CREATE TABLE gold_ledger (blocker INTEGER); PRAGMA user_version = 1;")
        .unwrap();

    let opened = Game::open(
        shared_memory("failed_migration"),
        Box::new(clock_at("2026-01-05T09:00:00+01:00")),
        Box::new(FixedSeed(42)),
    );

    assert!(opened.is_err());
    assert!(!table_exists(&inspector, "runs"));
    let version: i64 = inspector
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!(version, 1);
}

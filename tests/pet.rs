mod support;

use std::fs::OpenOptions;
use std::io::Write;
use std::ops::Deref;
use std::path::{Path, PathBuf};

use habitrogue::balance;

/// An inbox file in the temp dir, removed when dropped.
struct Inbox(PathBuf);

impl Deref for Inbox {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Inbox {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// A fresh inbox file in the temp dir, unique to `test`.
fn inbox(test: &str) -> Inbox {
    let path = std::env::temp_dir().join(format!("habitrogue-{}-{test}.jsonl", std::process::id()));
    let _ = std::fs::remove_file(&path);
    Inbox(path)
}

fn append(path: &Path, line: &str) {
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .unwrap();
    writeln!(file, "{line}").unwrap();
}

/// An `agent_settled` line as the pi extension writes it.
fn settled(id: &str, aborted: bool, is_child: bool, succeeded_edits: u32) -> String {
    format!(
        r#"{{"id":"{id}","ts":"2025-03-05T09:00:00.000Z","type":"agent_settled","sessionId":"s1","cwd":"/tmp","aborted":{aborted},"isChild":{is_child},"succeededEdits":{succeeded_edits},"failedEdits":0}}"#
    )
}

fn pi_task(id: &str) -> String {
    settled(id, false, false, 1)
}

#[test]
fn a_pi_task_in_the_inbox_grants_xp() {
    let (mut game, _clock) = support::open_at("2025-03-05T10:00:00+01:00");
    let path = inbox("a_pi_task_in_the_inbox_grants_xp");
    append(&path, &pi_task("a"));

    game.ingest(&path).unwrap();

    assert_eq!(game.pet().unwrap().xp, balance::XP_PER_PI_TASK);
}

#[test]
fn aborted_child_and_editless_runs_grant_no_xp() {
    let (mut game, _clock) = support::open_at("2025-03-05T10:00:00+01:00");
    let path = inbox("aborted_child_and_editless_runs_grant_no_xp");
    append(&path, &settled("aborted", true, false, 1));
    append(&path, &settled("child", false, true, 1));
    append(&path, &settled("editless", false, false, 0));
    append(&path, &pi_task("task"));

    game.ingest(&path).unwrap();

    assert_eq!(game.pet().unwrap().xp, balance::XP_PER_PI_TASK);
}

#[test]
fn ingesting_again_counts_only_lines_appended_since() {
    let (mut game, _clock) = support::open_at("2025-03-05T10:00:00+01:00");
    let path = inbox("ingesting_again_counts_only_lines_appended_since");
    append(&path, &pi_task("a"));
    game.ingest(&path).unwrap();
    append(&path, &pi_task("b"));

    game.ingest(&path).unwrap();

    assert_eq!(game.pet().unwrap().xp, 2 * balance::XP_PER_PI_TASK);
}

#[test]
fn a_duplicate_id_grants_xp_once() {
    let (mut game, _clock) = support::open_at("2025-03-05T10:00:00+01:00");
    let path = inbox("a_duplicate_id_grants_xp_once");
    append(&path, &pi_task("a"));
    append(&path, &pi_task("a"));

    game.ingest(&path).unwrap();

    assert_eq!(game.pet().unwrap().xp, balance::XP_PER_PI_TASK);
}

#[test]
fn malformed_lines_are_skipped() {
    let (mut game, _clock) = support::open_at("2025-03-05T10:00:00+01:00");
    let path = inbox("malformed_lines_are_skipped");
    append(&path, "{\"id\":\"half");
    append(&path, r#"{"id":"no-fields","type":"agent_settled"}"#);
    append(&path, "");
    append(&path, &pi_task("a"));

    game.ingest(&path).unwrap();

    assert_eq!(game.pet().unwrap().xp, balance::XP_PER_PI_TASK);
}

#[test]
fn a_missing_inbox_ingests_nothing() {
    let (mut game, _clock) = support::open_at("2025-03-05T10:00:00+01:00");

    game.ingest(&inbox("a_missing_inbox_ingests_nothing"))
        .unwrap();

    assert_eq!(game.pet().unwrap().xp, 0);
}

/// Appends enough Pi tasks to reach `xp`, with ids starting at `from`.
fn append_tasks_worth(path: &Path, from: u32, xp: u32) {
    for n in 0..xp / balance::XP_PER_PI_TASK {
        append(path, &pi_task(&format!("t{}", from + n)));
    }
}

#[test]
fn the_stage_rises_when_xp_reaches_the_next_threshold() {
    let (mut game, _clock) = support::open_at("2025-03-05T10:00:00+01:00");
    let path = inbox("the_stage_rises_when_xp_reaches_the_next_threshold");
    let second = balance::STAGE_XP[1];
    append_tasks_worth(&path, 0, second - balance::XP_PER_PI_TASK);
    game.ingest(&path).unwrap();
    let before = game.pet().unwrap();
    append_tasks_worth(&path, 1000, balance::XP_PER_PI_TASK);

    game.ingest(&path).unwrap();

    let after = game.pet().unwrap();
    assert_eq!(before.stage, 1);
    assert_eq!(after.stage, 2);
    assert_eq!(after.stage_xp, second);
    assert_eq!(after.next_stage_xp, Some(balance::STAGE_XP[2]));
}

#[test]
fn the_last_stage_has_no_next_threshold() {
    let (mut game, _clock) = support::open_at("2025-03-05T10:00:00+01:00");
    let path = inbox("the_last_stage_has_no_next_threshold");
    append_tasks_worth(&path, 0, *balance::STAGE_XP.last().unwrap());

    game.ingest(&path).unwrap();

    let pet = game.pet().unwrap();
    assert_eq!(pet.stage as usize, balance::STAGE_XP.len());
    assert_eq!(pet.next_stage_xp, None);
}

#[test]
fn xp_and_stage_survive_the_inbox_being_emptied() {
    let (mut game, _clock) = support::open_at("2025-03-05T10:00:00+01:00");
    let path = inbox("xp_and_stage_survive_the_inbox_being_emptied");
    append_tasks_worth(&path, 0, balance::STAGE_XP[1]);
    game.ingest(&path).unwrap();
    std::fs::write(&*path, "").unwrap();

    game.ingest(&path).unwrap();

    let pet = game.pet().unwrap();
    assert_eq!(pet.xp, balance::STAGE_XP[1]);
    assert_eq!(pet.stage, 2);
}

#[test]
fn xp_earned_since_the_last_visit_stays_unseen_until_the_pet_is_seen() {
    let (mut game, _clock) = support::open_at("2025-03-05T10:00:00+01:00");
    let path = inbox("xp_earned_since_the_last_visit_stays_unseen_until_the_pet_is_seen");
    append(&path, &pi_task("a"));
    game.ingest(&path).unwrap();
    game.see_pet().unwrap();
    append(&path, &pi_task("b"));
    game.ingest(&path).unwrap();

    let unseen = game.pet().unwrap();
    game.see_pet().unwrap();
    let seen = game.pet().unwrap();

    assert_eq!(unseen.seen_xp, balance::XP_PER_PI_TASK);
    assert_eq!(unseen.xp, 2 * balance::XP_PER_PI_TASK);
    assert_eq!(seen.seen_xp, seen.xp);
}

#[test]
fn each_stage_reached_opens_its_ability() {
    let (mut game, _clock) = support::open_at("2025-03-05T10:00:00+01:00");
    let path = inbox("each_stage_reached_opens_its_ability");
    append_tasks_worth(&path, 0, balance::STAGE_XP[1]);

    game.ingest(&path).unwrap();

    let abilities = game.pet().unwrap().abilities;
    assert_eq!(abilities.len(), balance::ABILITIES.len());
    let opened: Vec<bool> = abilities.iter().map(|a| a.opened).collect();
    assert_eq!(opened[..3], [true, true, false]);
    assert_eq!(abilities[2].stage, 3);
}

#[test]
fn a_stage_reached_since_the_last_visit_shows_as_unseen() {
    let (mut game, _clock) = support::open_at("2025-03-05T10:00:00+01:00");
    let path = inbox("a_stage_reached_since_the_last_visit_shows_as_unseen");
    game.see_pet().unwrap();
    append_tasks_worth(&path, 0, balance::STAGE_XP[1]);

    game.ingest(&path).unwrap();

    let pet = game.pet().unwrap();
    assert_eq!(pet.seen_stage, 1);
    assert_eq!(pet.stage, 2);
}

#[test]
fn a_line_with_invalid_utf8_is_skipped_without_losing_the_rest() {
    let (mut game, _clock) = support::open_at("2025-03-05T10:00:00+01:00");
    let path = inbox("a_line_with_invalid_utf8_is_skipped_without_losing_the_rest");
    append(&path, &pi_task("a"));
    let mut file = OpenOptions::new().append(true).open(&*path).unwrap();
    file.write_all(b"{\"id\":\"cut\",\"cwd\":\"/Escritorio/\xc3\n")
        .unwrap();
    append(&path, &pi_task("b"));

    game.ingest(&path).unwrap();

    assert_eq!(game.pet().unwrap().xp, 2 * balance::XP_PER_PI_TASK);
}

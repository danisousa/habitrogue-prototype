mod support;

use habitrogue::balance::{QUEST_DUE_BONUS, quest_gold};
use habitrogue::{Error, QuestSize};
use support::{date, open_at};

#[test]
fn a_quest_created_and_completed_on_the_same_game_date_pays_as_s() {
    let (mut game, _clock) = open_at("2025-03-05T10:00:00+01:00");
    let taxes = game.add_quest("File taxes", QuestSize::L, None).unwrap();

    game.complete_quest(taxes).unwrap();
    assert_eq!(game.run().unwrap().gold, quest_gold(QuestSize::S));
}

#[test]
fn a_quest_created_on_an_earlier_game_date_pays_by_its_size() {
    let (mut game, clock) = open_at("2025-03-05T10:00:00+01:00");
    let taxes = game.add_quest("File taxes", QuestSize::L, None).unwrap();

    clock.set("2025-03-06T10:00:00+01:00");
    game.complete_quest(taxes).unwrap();
    assert_eq!(game.run().unwrap().gold, quest_gold(QuestSize::L));
}

#[test]
fn a_matured_quest_completed_by_its_due_date_adds_the_bonus() {
    let (mut game, clock) = open_at("2025-03-05T10:00:00+01:00");
    let taxes = game
        .add_quest("File taxes", QuestSize::M, Some(date("2025-03-07")))
        .unwrap();

    clock.set("2025-03-08T03:00:00+01:00");
    game.complete_quest(taxes).unwrap();
    assert_eq!(
        game.run().unwrap().gold,
        quest_gold(QuestSize::M) + QUEST_DUE_BONUS
    );
}

#[test]
fn missing_the_due_date_only_loses_the_bonus() {
    let (mut game, clock) = open_at("2025-03-05T10:00:00+01:00");
    let taxes = game
        .add_quest("File taxes", QuestSize::M, Some(date("2025-03-07")))
        .unwrap();

    clock.set("2025-03-08T10:00:00+01:00");
    game.complete_quest(taxes).unwrap();
    assert_eq!(game.run().unwrap().gold, quest_gold(QuestSize::M));
}

#[test]
fn a_quest_due_and_completed_on_its_creation_date_gets_no_bonus() {
    let (mut game, _clock) = open_at("2025-03-05T10:00:00+01:00");
    let taxes = game
        .add_quest("File taxes", QuestSize::M, Some(date("2025-03-05")))
        .unwrap();

    game.complete_quest(taxes).unwrap();
    assert_eq!(game.run().unwrap().gold, quest_gold(QuestSize::S));
}

#[test]
fn open_quests_are_listed_in_creation_order_with_size_and_due_date() {
    let (mut game, _clock) = open_at("2025-03-05T10:00:00+01:00");
    game.add_quest("File taxes", QuestSize::L, Some(date("2025-03-07")))
        .unwrap();
    game.add_quest("Book dentist", QuestSize::S, None).unwrap();

    let quests = game.quests().unwrap();
    let listed: Vec<_> = quests
        .iter()
        .map(|q| (q.name.as_str(), q.size, q.due))
        .collect();
    assert_eq!(
        listed,
        [
            ("File taxes", QuestSize::L, Some(date("2025-03-07"))),
            ("Book dentist", QuestSize::S, None),
        ]
    );
}

#[test]
fn a_completed_quest_leaves_the_list_and_pays_only_once() {
    let (mut game, _clock) = open_at("2025-03-05T10:00:00+01:00");
    let taxes = game.add_quest("File taxes", QuestSize::L, None).unwrap();

    game.complete_quest(taxes).unwrap();
    game.complete_quest(taxes).unwrap();
    assert!(game.quests().unwrap().is_empty());
    assert_eq!(game.run().unwrap().gold, quest_gold(QuestSize::S));
}

#[test]
fn lowering_the_size_and_moving_the_due_date_earlier_change_the_payout() {
    let (mut game, clock) = open_at("2025-03-05T10:00:00+01:00");
    let taxes = game
        .add_quest("File taxes", QuestSize::L, Some(date("2025-03-09")))
        .unwrap();

    game.edit_quest(
        taxes,
        "File the taxes",
        QuestSize::M,
        Some(date("2025-03-06")),
    )
    .unwrap();
    let quest = &game.quests().unwrap()[0];
    assert_eq!(quest.name, "File the taxes");
    clock.set("2025-03-07T10:00:00+01:00");
    game.complete_quest(taxes).unwrap();
    assert_eq!(game.run().unwrap().gold, quest_gold(QuestSize::M));
}

#[test]
fn a_quest_size_cannot_go_up() {
    let (mut game, _clock) = open_at("2025-03-05T10:00:00+01:00");
    let taxes = game.add_quest("File taxes", QuestSize::M, None).unwrap();

    let raised = game.edit_quest(taxes, "File taxes", QuestSize::L, None);
    assert!(matches!(raised, Err(Error::QuestLocked)));
    assert_eq!(game.quests().unwrap()[0].size, QuestSize::M);
}

#[test]
fn a_due_date_cannot_move_later_or_be_removed() {
    let (mut game, _clock) = open_at("2025-03-05T10:00:00+01:00");
    let due = Some(date("2025-03-07"));
    let taxes = game.add_quest("File taxes", QuestSize::M, due).unwrap();

    let later = game.edit_quest(taxes, "File taxes", QuestSize::M, Some(date("2025-03-08")));
    let removed = game.edit_quest(taxes, "File taxes", QuestSize::M, None);
    assert!(matches!(later, Err(Error::QuestLocked)));
    assert!(matches!(removed, Err(Error::QuestLocked)));
    assert_eq!(game.quests().unwrap()[0].due, due);
}

#[test]
fn a_due_date_can_be_added_after_creation() {
    let (mut game, _clock) = open_at("2025-03-05T10:00:00+01:00");
    let taxes = game.add_quest("File taxes", QuestSize::M, None).unwrap();

    let due = Some(date("2025-03-07"));
    game.edit_quest(taxes, "File taxes", QuestSize::M, due)
        .unwrap();
    assert_eq!(game.quests().unwrap()[0].due, due);
}

#[test]
fn a_deleted_quest_disappears_and_leaves_the_others() {
    let (mut game, _clock) = open_at("2025-03-05T10:00:00+01:00");
    let taxes = game.add_quest("File taxes", QuestSize::L, None).unwrap();
    game.add_quest("Book dentist", QuestSize::S, None).unwrap();

    game.delete_quest(taxes).unwrap();
    let quests = game.quests().unwrap();
    assert_eq!(quests.len(), 1);
    assert_eq!(quests[0].name, "Book dentist");
}

#[test]
fn quest_gold_goes_to_the_run_open_when_it_is_completed() {
    let (mut game, clock) = open_at("2025-03-07T10:00:00+01:00");
    let taxes = game.add_quest("File taxes", QuestSize::M, None).unwrap();

    clock.set("2025-03-10T10:00:00+01:00");
    game.complete_quest(taxes).unwrap();
    let run = game.run().unwrap();
    assert_eq!(run.opened_on, date("2025-03-10"));
    assert_eq!(run.gold, quest_gold(QuestSize::M));
}

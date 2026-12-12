mod support;

use chrono::{Weekday, WeekdaySet};
use habitrogue::balance::{QUEST_DUE_BONUS, habit_gold, quest_gold};
use habitrogue::{QuestSize, Schedule};
use support::{date, open_at};

#[test]
fn today_lists_a_due_habit_with_the_gold_it_pays_now() {
    let (mut game, _clock) = open_at("2025-03-05T10:00:00+01:00");
    game.add_habit("Run", Schedule::EveryDay).unwrap();

    let today = game.today_view().unwrap();
    let listed: Vec<_> = today
        .habits
        .iter()
        .map(|h| (h.name.as_str(), h.gold))
        .collect();
    assert_eq!(listed, [("Run", habit_gold(1))]);
}

#[test]
fn today_pays_the_gold_of_the_streak_completing_now_would_reach() {
    let (mut game, clock) = open_at("2025-03-03T10:00:00+01:00");
    let run = game.add_habit("Run", Schedule::EveryDay).unwrap();
    game.mark_habit_done(run, date("2025-03-03")).unwrap();
    clock.set("2025-03-04T10:00:00+01:00");
    game.mark_habit_done(run, date("2025-03-04")).unwrap();

    clock.set("2025-03-05T10:00:00+01:00");
    let listed = game.today_view().unwrap().habits[0].gold;
    assert_eq!(listed, habit_gold(3));

    let before = game.run().unwrap().gold;
    game.mark_habit_done(run, date("2025-03-05")).unwrap();
    assert_eq!(game.run().unwrap().gold - before, listed);
}

#[test]
fn habits_done_or_not_due_today_are_not_listed() {
    let (mut game, _clock) = open_at("2025-03-05T10:00:00+01:00");
    let done = game.add_habit("Run", Schedule::EveryDay).unwrap();
    game.mark_habit_done(done, date("2025-03-05")).unwrap();
    game.add_habit("Gym", Schedule::Weekdays(WeekdaySet::single(Weekday::Mon)))
        .unwrap();
    let met = game.add_habit("Read", Schedule::TimesPerWeek(1)).unwrap();
    game.mark_habit_done(met, date("2025-03-05")).unwrap();
    game.add_habit("Stretch", Schedule::TimesPerWeek(2))
        .unwrap();

    let today = game.today_view().unwrap();
    let listed: Vec<_> = today.habits.iter().map(|h| h.name.as_str()).collect();
    assert_eq!(listed, ["Stretch"]);
}

#[test]
fn today_lists_open_quests_with_the_gold_each_pays_now() {
    let (mut game, clock) = open_at("2025-03-04T10:00:00+01:00");
    game.add_quest("File taxes", QuestSize::L, Some(date("2025-03-07")))
        .unwrap();
    let done = game.add_quest("Call bank", QuestSize::M, None).unwrap();

    clock.set("2025-03-05T10:00:00+01:00");
    game.complete_quest(done).unwrap();
    game.add_quest("Book dentist", QuestSize::M, None).unwrap();

    let today = game.today_view().unwrap();
    let listed: Vec<_> = today
        .quests
        .iter()
        .map(|q| (q.name.as_str(), q.gold))
        .collect();
    assert_eq!(
        listed,
        [
            ("File taxes", quest_gold(QuestSize::L) + QUEST_DUE_BONUS),
            ("Book dentist", quest_gold(QuestSize::S)),
        ]
    );
}

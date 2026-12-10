mod support;

use habitrogue::balance::{FREEZE_CAP, FREEZE_PRICE, habit_gold};
use habitrogue::{Error, Game, HabitId, Schedule};
use support::{FakeClock, date, open_at};

fn mark_days(game: &mut Game, clock: &FakeClock, habit: HabitId, days: &[&str]) {
    for day in days {
        clock.set(&format!("{day}T10:00:00+01:00"));
        game.mark_habit_done(habit, date(day)).unwrap();
    }
}

fn earn_gold(game: &mut Game, at_least: u32) {
    let mut n = 0;
    while game.run().unwrap().gold < at_least {
        let habit = game
            .add_habit(&format!("Chore {n}"), Schedule::EveryDay)
            .unwrap();
        let today = game.today().unwrap();
        game.mark_habit_done(habit, today).unwrap();
        game.delete_habit(habit).unwrap();
        n += 1;
    }
}

#[test]
fn buying_a_freeze_costs_gold_from_the_open_run() {
    let (mut game, _clock) = open_at("2025-03-03T10:00:00+01:00");
    earn_gold(&mut game, FREEZE_PRICE);
    let gold = game.run().unwrap().gold;

    game.buy_freeze().unwrap();

    assert_eq!(game.freezes().unwrap(), 1);
    assert_eq!(game.run().unwrap().gold, gold - FREEZE_PRICE);
}

#[test]
fn a_freeze_cannot_be_bought_without_enough_gold() {
    let (mut game, _clock) = open_at("2025-03-03T10:00:00+01:00");

    assert!(matches!(game.buy_freeze(), Err(Error::NotEnoughGold)));
    assert_eq!(game.freezes().unwrap(), 0);
}

#[test]
fn no_freeze_can_be_bought_past_the_cap() {
    let (mut game, _clock) = open_at("2025-03-03T10:00:00+01:00");
    earn_gold(&mut game, FREEZE_PRICE * (FREEZE_CAP + 1));
    for _ in 0..FREEZE_CAP {
        game.buy_freeze().unwrap();
    }
    let gold = game.run().unwrap().gold;

    assert!(matches!(game.buy_freeze(), Err(Error::FreezeCap)));
    assert_eq!(game.freezes().unwrap(), FREEZE_CAP);
    assert_eq!(game.run().unwrap().gold, gold);
}

#[test]
fn freezes_carry_over_into_the_next_run() {
    let (mut game, clock) = open_at("2025-03-05T10:00:00+01:00");
    earn_gold(&mut game, FREEZE_PRICE);
    game.buy_freeze().unwrap();

    clock.set("2025-03-10T10:00:00+01:00");
    assert_eq!(game.run().unwrap().opened_on, date("2025-03-10"));
    assert_eq!(game.freezes().unwrap(), 1);
}

#[test]
fn a_miss_spends_a_freeze_automatically_and_the_streak_survives() {
    let (mut game, clock) = open_at("2025-03-03T10:00:00+01:00");
    let read = game.add_habit("Read", Schedule::EveryDay).unwrap();
    mark_days(
        &mut game,
        &clock,
        read,
        &["2025-03-03", "2025-03-04", "2025-03-05"],
    );
    earn_gold(&mut game, FREEZE_PRICE);
    game.buy_freeze().unwrap();

    clock.set("2025-03-07T10:00:00+01:00");
    assert_eq!(game.freezes().unwrap(), 0);
    assert_eq!(game.habits().unwrap()[0].streak, 3);

    game.mark_habit_done(read, date("2025-03-07")).unwrap();
    assert_eq!(game.habits().unwrap()[0].streak, 4);
}

#[test]
fn a_miss_with_no_streak_to_protect_spends_no_freeze() {
    let (mut game, clock) = open_at("2025-03-03T10:00:00+01:00");
    game.add_habit("Read", Schedule::EveryDay).unwrap();
    earn_gold(&mut game, FREEZE_PRICE);
    game.buy_freeze().unwrap();

    clock.set("2025-03-05T10:00:00+01:00");
    assert_eq!(game.freezes().unwrap(), 1);
}

#[test]
fn a_miss_with_no_freeze_breaks_the_streak_and_a_freeze_repairs_it() {
    let (mut game, clock) = open_at("2025-03-03T10:00:00+01:00");
    let read = game.add_habit("Read", Schedule::EveryDay).unwrap();
    mark_days(
        &mut game,
        &clock,
        read,
        &["2025-03-03", "2025-03-04", "2025-03-05"],
    );

    clock.set("2025-03-07T10:00:00+01:00");
    let habit = &game.habits().unwrap()[0];
    assert_eq!(habit.streak, 0);
    assert!(habit.repairable);

    earn_gold(&mut game, FREEZE_PRICE);
    game.buy_freeze().unwrap();
    game.repair_streak(read).unwrap();

    let habit = &game.habits().unwrap()[0];
    assert_eq!(habit.streak, 3);
    assert!(!habit.repairable);
    assert_eq!(game.freezes().unwrap(), 0);
}

#[test]
fn repair_is_offered_seven_days_after_the_miss_but_not_eight() {
    let (mut game, clock) = open_at("2025-03-03T10:00:00+01:00");
    let read = game.add_habit("Read", Schedule::EveryDay).unwrap();
    mark_days(
        &mut game,
        &clock,
        read,
        &[
            "2025-03-03",
            "2025-03-04",
            "2025-03-06",
            "2025-03-07",
            "2025-03-08",
            "2025-03-09",
            "2025-03-10",
            "2025-03-11",
            "2025-03-12",
        ],
    );
    earn_gold(&mut game, FREEZE_PRICE);
    game.buy_freeze().unwrap();
    assert!(game.habits().unwrap()[0].repairable);

    clock.set("2025-03-13T10:00:00+01:00");
    assert!(!game.habits().unwrap()[0].repairable);
    assert!(matches!(
        game.repair_streak(read),
        Err(Error::NotRepairable)
    ));
    assert_eq!(game.freezes().unwrap(), 1);
}

#[test]
fn repairing_without_a_freeze_fails() {
    let (mut game, clock) = open_at("2025-03-03T10:00:00+01:00");
    let read = game.add_habit("Read", Schedule::EveryDay).unwrap();
    mark_days(&mut game, &clock, read, &["2025-03-03"]);

    clock.set("2025-03-05T10:00:00+01:00");
    assert!(matches!(game.repair_streak(read), Err(Error::NoFreeze)));
    assert_eq!(game.habits().unwrap()[0].streak, 0);
}

#[test]
fn two_missed_days_take_two_repairs() {
    let (mut game, clock) = open_at("2025-03-03T10:00:00+01:00");
    let read = game.add_habit("Read", Schedule::EveryDay).unwrap();
    mark_days(&mut game, &clock, read, &["2025-03-03", "2025-03-04"]);
    earn_gold(&mut game, FREEZE_PRICE * 2);

    clock.set("2025-03-07T10:00:00+01:00");
    game.buy_freeze().unwrap();
    game.buy_freeze().unwrap();
    game.repair_streak(read).unwrap();
    assert_eq!(game.habits().unwrap()[0].streak, 0);
    assert!(game.habits().unwrap()[0].repairable);

    game.repair_streak(read).unwrap();
    assert_eq!(game.habits().unwrap()[0].streak, 2);
}

#[test]
fn a_habit_that_was_never_done_is_not_repairable() {
    let (mut game, clock) = open_at("2025-03-03T10:00:00+01:00");
    game.add_habit("Read", Schedule::EveryDay).unwrap();

    clock.set("2025-03-05T10:00:00+01:00");
    assert!(!game.habits().unwrap()[0].repairable);
}

#[test]
fn a_late_mark_for_a_frozen_day_refunds_the_freeze_and_restores_the_streak() {
    let (mut game, clock) = open_at("2025-03-03T10:00:00+01:00");
    let read = game.add_habit("Read", Schedule::EveryDay).unwrap();
    mark_days(&mut game, &clock, read, &["2025-03-03", "2025-03-04"]);
    earn_gold(&mut game, FREEZE_PRICE);
    game.buy_freeze().unwrap();

    clock.set("2025-03-06T10:00:00+01:00");
    assert_eq!(game.freezes().unwrap(), 0);
    let gold = game.run().unwrap().gold;

    game.mark_habit_done(read, date("2025-03-05")).unwrap();
    assert_eq!(game.freezes().unwrap(), 1);
    assert_eq!(game.habits().unwrap()[0].streak, 3);
    assert_eq!(game.run().unwrap().gold, gold + habit_gold(3));
}

#[test]
fn a_late_mark_for_a_repaired_day_refunds_the_freeze() {
    let (mut game, clock) = open_at("2025-03-03T10:00:00+01:00");
    let read = game.add_habit("Read", Schedule::EveryDay).unwrap();
    mark_days(&mut game, &clock, read, &["2025-03-03", "2025-03-04"]);

    clock.set("2025-03-06T10:00:00+01:00");
    earn_gold(&mut game, FREEZE_PRICE);
    game.buy_freeze().unwrap();
    game.repair_streak(read).unwrap();
    assert_eq!(game.freezes().unwrap(), 0);

    game.mark_habit_done(read, date("2025-03-05")).unwrap();
    assert_eq!(game.freezes().unwrap(), 1);
    assert_eq!(game.habits().unwrap()[0].streak, 3);
}

#[test]
fn a_late_mark_for_a_broken_day_restores_the_streak_without_a_freeze() {
    let (mut game, clock) = open_at("2025-03-03T10:00:00+01:00");
    let read = game.add_habit("Read", Schedule::EveryDay).unwrap();
    mark_days(&mut game, &clock, read, &["2025-03-03", "2025-03-04"]);

    clock.set("2025-03-06T10:00:00+01:00");
    game.mark_habit_done(read, date("2025-03-05")).unwrap();

    assert_eq!(game.freezes().unwrap(), 0);
    assert_eq!(game.habits().unwrap()[0].streak, 3);
}

#[test]
fn a_short_week_spends_a_freeze_when_it_closes_on_monday() {
    let (mut game, clock) = open_at("2025-03-03T10:00:00+01:00");
    let run = game.add_habit("Run", Schedule::TimesPerWeek(2)).unwrap();
    mark_days(
        &mut game,
        &clock,
        run,
        &["2025-03-04", "2025-03-06", "2025-03-11"],
    );
    earn_gold(&mut game, FREEZE_PRICE);
    game.buy_freeze().unwrap();

    clock.set("2025-03-17T03:59:00+01:00");
    assert_eq!(game.freezes().unwrap(), 1);

    clock.set("2025-03-17T04:00:00+01:00");
    assert_eq!(game.freezes().unwrap(), 0);
    assert_eq!(game.habits().unwrap()[0].streak, 1);
}

#[test]
fn freezes_spent_on_a_deleted_habit_stay_spent() {
    let (mut game, clock) = open_at("2025-03-03T10:00:00+01:00");
    let read = game.add_habit("Read", Schedule::EveryDay).unwrap();
    mark_days(&mut game, &clock, read, &["2025-03-03"]);
    earn_gold(&mut game, FREEZE_PRICE);
    game.buy_freeze().unwrap();

    clock.set("2025-03-05T10:00:00+01:00");
    game.delete_habit(read).unwrap();

    assert_eq!(game.freezes().unwrap(), 0);
}

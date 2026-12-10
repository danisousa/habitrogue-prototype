mod support;

use chrono::Weekday::{Fri, Mon, Wed};
use chrono::WeekdaySet;
use habitrogue::Schedule;
use habitrogue::balance::habit_gold;
use support::{date, open_at};

#[test]
fn the_first_run_opens_at_install_and_closes_the_next_monday() {
    let (mut game, _clock) = open_at("2025-03-05T10:00:00+01:00");

    let run = game.run().unwrap();
    assert_eq!(run.opened_on, date("2025-03-05"));
    assert_eq!(run.closes_on, date("2025-03-10"));
    assert_eq!(run.gold, 0);
}

#[test]
fn completing_a_habit_pays_gold_into_the_open_run() {
    let (mut game, _clock) = open_at("2025-03-05T10:00:00+01:00");
    let read = game.add_habit("Read", Schedule::EveryDay).unwrap();

    game.mark_habit_done(read, date("2025-03-05")).unwrap();
    assert_eq!(game.run().unwrap().gold, habit_gold(1));
}

#[test]
fn habit_gold_grows_with_the_streak() {
    let (mut game, clock) = open_at("2025-03-03T10:00:00+01:00");
    let read = game.add_habit("Read", Schedule::EveryDay).unwrap();
    let mut paid = vec![];
    for day in ["2025-03-03", "2025-03-04", "2025-03-05"] {
        clock.set(&format!("{day}T10:00:00+01:00"));
        let before = game.run().unwrap().gold;
        game.mark_habit_done(read, date(day)).unwrap();
        paid.push(game.run().unwrap().gold - before);
    }

    assert_eq!(paid, [habit_gold(1), habit_gold(2), habit_gold(3)]);
    assert!(paid[0] < paid[2]);
}

#[test]
fn a_broken_streak_lowers_the_next_payment_but_keeps_earned_gold() {
    let (mut game, clock) = open_at("2025-03-03T10:00:00+01:00");
    let read = game.add_habit("Read", Schedule::EveryDay).unwrap();
    for day in ["2025-03-03", "2025-03-04", "2025-03-05", "2025-03-07"] {
        clock.set(&format!("{day}T10:00:00+01:00"));
        game.mark_habit_done(read, date(day)).unwrap();
    }

    assert_eq!(
        game.run().unwrap().gold,
        habit_gold(1) + habit_gold(2) + habit_gold(3) + habit_gold(1)
    );
}

#[test]
fn a_late_mark_pays_into_the_run_open_when_it_is_recorded() {
    let (mut game, clock) = open_at("2025-03-08T10:00:00+01:00");
    let read = game.add_habit("Read", Schedule::EveryDay).unwrap();
    game.mark_habit_done(read, date("2025-03-08")).unwrap();

    clock.set("2025-03-10T10:00:00+01:00");
    assert_eq!(game.run().unwrap().gold, 0);
    game.mark_habit_done(read, date("2025-03-09")).unwrap();

    let run = game.run().unwrap();
    assert_eq!(run.opened_on, date("2025-03-10"));
    assert_eq!(run.gold, habit_gold(2));
}

#[test]
fn marking_the_same_game_date_twice_pays_once() {
    let (mut game, _clock) = open_at("2025-03-05T10:00:00+01:00");
    let read = game.add_habit("Read", Schedule::EveryDay).unwrap();
    game.mark_habit_done(read, date("2025-03-05")).unwrap();
    game.mark_habit_done(read, date("2025-03-05")).unwrap();

    assert_eq!(game.run().unwrap().gold, habit_gold(1));
}

#[test]
fn a_mark_on_a_day_that_is_not_due_pays_nothing() {
    let (mut game, clock) = open_at("2025-03-04T10:00:00+01:00");
    let gym = game
        .add_habit(
            "Gym",
            Schedule::Weekdays(WeekdaySet::from_array([Mon, Wed, Fri])),
        )
        .unwrap();
    game.mark_habit_done(gym, date("2025-03-04")).unwrap();
    assert_eq!(game.run().unwrap().gold, 0);

    clock.set("2025-03-05T10:00:00+01:00");
    game.mark_habit_done(gym, date("2025-03-05")).unwrap();
    assert_eq!(game.run().unwrap().gold, habit_gold(1));
}

#[test]
fn a_times_per_week_habit_pays_only_up_to_its_target_each_week() {
    let (mut game, clock) = open_at("2025-03-03T10:00:00+01:00");
    let run = game.add_habit("Run", Schedule::TimesPerWeek(2)).unwrap();
    for day in ["2025-03-03", "2025-03-04", "2025-03-05"] {
        clock.set(&format!("{day}T10:00:00+01:00"));
        game.mark_habit_done(run, date(day)).unwrap();
    }

    assert_eq!(game.run().unwrap().gold, habit_gold(0) + habit_gold(1));
}

#[test]
fn the_run_stays_open_until_four_on_monday_and_the_next_one_opens_then() {
    let (mut game, clock) = open_at("2025-03-05T10:00:00+01:00");

    clock.set("2025-03-10T03:59:00+01:00");
    assert_eq!(game.run().unwrap().opened_on, date("2025-03-05"));

    clock.set("2025-03-10T04:00:00+01:00");
    let run = game.run().unwrap();
    assert_eq!(run.opened_on, date("2025-03-10"));
    assert_eq!(run.closes_on, date("2025-03-17"));
}

#[test]
fn installing_on_monday_opens_a_full_week_run() {
    let (mut game, _clock) = open_at("2025-03-10T04:00:00+01:00");

    assert_eq!(game.run().unwrap().closes_on, date("2025-03-17"));
}

#[test]
fn returning_after_weeks_away_opens_only_the_current_weeks_run() {
    let (mut game, clock) = open_at("2025-03-05T10:00:00+01:00");

    clock.set("2025-03-27T10:00:00+01:00");
    let run = game.run().unwrap();
    assert_eq!(run.opened_on, date("2025-03-24"));
    assert_eq!(run.closes_on, date("2025-03-31"));
}

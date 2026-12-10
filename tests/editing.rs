mod support;

use chrono::Weekday::{Fri, Mon, Wed};
use chrono::WeekdaySet;
use habitrogue::Schedule;
use support::{date, open_at};

#[test]
fn renaming_a_habit_shows_the_new_name() {
    let (mut game, _clock) = open_at("2025-03-03T10:00:00+01:00");
    let read = game.add_habit("Read", Schedule::EveryDay).unwrap();
    game.edit_habit(read, "Read fiction", Schedule::EveryDay)
        .unwrap();

    assert_eq!(game.habits().unwrap()[0].name, "Read fiction");
}

#[test]
fn changing_the_schedule_keeps_the_streak_number() {
    let (mut game, clock) = open_at("2025-03-03T10:00:00+01:00");
    let read = game.add_habit("Read", Schedule::EveryDay).unwrap();
    for day in ["2025-03-03", "2025-03-04", "2025-03-05"] {
        clock.set(&format!("{day}T10:00:00+01:00"));
        game.mark_habit_done(read, date(day)).unwrap();
    }

    game.edit_habit(read, "Read", Schedule::TimesPerWeek(3))
        .unwrap();
    let habit = &game.habits().unwrap()[0];
    assert_eq!(habit.schedule, Schedule::TimesPerWeek(3));
    assert_eq!(habit.streak, 3);
}

#[test]
fn past_periods_are_judged_by_the_schedule_in_force_then() {
    let (mut game, clock) = open_at("2025-03-03T10:00:00+01:00");
    let gym = game
        .add_habit(
            "Gym",
            Schedule::Weekdays(WeekdaySet::from_array([Mon, Wed, Fri])),
        )
        .unwrap();
    for day in ["2025-03-03", "2025-03-05", "2025-03-07"] {
        clock.set(&format!("{day}T10:00:00+01:00"));
        game.mark_habit_done(gym, date(day)).unwrap();
    }
    clock.set("2025-03-10T10:00:00+01:00");
    game.edit_habit(gym, "Gym", Schedule::EveryDay).unwrap();
    for day in ["2025-03-10", "2025-03-11"] {
        clock.set(&format!("{day}T10:00:00+01:00"));
        game.mark_habit_done(gym, date(day)).unwrap();
    }

    clock.set("2025-03-12T10:00:00+01:00");
    assert_eq!(game.habits().unwrap()[0].streak, 5);
}

#[test]
fn a_week_cut_short_by_a_schedule_change_does_not_break_the_streak() {
    let (mut game, clock) = open_at("2025-03-03T10:00:00+01:00");
    let run = game.add_habit("Run", Schedule::TimesPerWeek(2)).unwrap();
    for day in ["2025-03-04", "2025-03-06"] {
        clock.set(&format!("{day}T10:00:00+01:00"));
        game.mark_habit_done(run, date(day)).unwrap();
    }
    clock.set("2025-03-10T10:00:00+01:00");
    game.edit_habit(run, "Run", Schedule::EveryDay).unwrap();
    for day in ["2025-03-11", "2025-03-12"] {
        clock.set(&format!("{day}T10:00:00+01:00"));
        game.mark_habit_done(run, date(day)).unwrap();
    }

    assert_eq!(game.habits().unwrap()[0].streak, 3);
}

#[test]
fn a_schedule_changed_on_the_day_the_habit_was_created_applies_at_once() {
    let (mut game, _clock) = open_at("2025-03-04T10:00:00+01:00");
    let gym = game.add_habit("Gym", Schedule::EveryDay).unwrap();
    game.edit_habit(
        gym,
        "Gym",
        Schedule::Weekdays(WeekdaySet::from_array([Mon, Wed, Fri])),
    )
    .unwrap();

    let habit = &game.habits().unwrap()[0];
    assert!(!habit.days.last().unwrap().due);
}

#[test]
fn a_deleted_habit_disappears_and_leaves_the_others() {
    let (mut game, _clock) = open_at("2025-03-03T10:00:00+01:00");
    let read = game.add_habit("Read", Schedule::EveryDay).unwrap();
    game.add_habit("Gym", Schedule::TimesPerWeek(3)).unwrap();
    game.mark_habit_done(read, date("2025-03-03")).unwrap();

    game.delete_habit(read).unwrap();
    let habits = game.habits().unwrap();
    assert_eq!(habits.len(), 1);
    assert_eq!(habits[0].name, "Gym");
}

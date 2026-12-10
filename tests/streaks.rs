mod support;

use chrono::Weekday::{Fri, Mon, Wed};
use chrono::WeekdaySet;
use habitrogue::Schedule;
use support::{date, open_at};

#[test]
fn an_every_day_habit_done_three_days_in_a_row_has_a_streak_of_three() {
    let (mut game, clock) = open_at("2025-03-03T10:00:00+01:00");
    let read = game.add_habit("Read", Schedule::EveryDay).unwrap();
    for day in ["2025-03-03", "2025-03-04", "2025-03-05"] {
        clock.set(&format!("{day}T10:00:00+01:00"));
        game.mark_habit_done(read, date(day)).unwrap();
    }

    assert_eq!(game.habits().unwrap()[0].streak, 3);
}

#[test]
fn a_missed_day_breaks_the_streak_but_an_unmarked_today_does_not() {
    let (mut game, clock) = open_at("2025-03-03T10:00:00+01:00");
    let read = game.add_habit("Read", Schedule::EveryDay).unwrap();
    for day in ["2025-03-03", "2025-03-04", "2025-03-06"] {
        clock.set(&format!("{day}T10:00:00+01:00"));
        game.mark_habit_done(read, date(day)).unwrap();
    }

    clock.set("2025-03-07T10:00:00+01:00");
    assert_eq!(game.habits().unwrap()[0].streak, 1);
}

#[test]
fn a_fixed_weekday_habit_counts_only_its_due_days() {
    let (mut game, clock) = open_at("2025-03-03T10:00:00+01:00");
    let gym = game
        .add_habit(
            "Gym",
            Schedule::Weekdays(WeekdaySet::from_array([Mon, Wed, Fri])),
        )
        .unwrap();
    for day in ["2025-03-03", "2025-03-05", "2025-03-07", "2025-03-10"] {
        clock.set(&format!("{day}T10:00:00+01:00"));
        game.mark_habit_done(gym, date(day)).unwrap();
    }

    clock.set("2025-03-11T10:00:00+01:00");
    assert_eq!(game.habits().unwrap()[0].streak, 4);
}

#[test]
fn a_missed_due_weekday_breaks_the_streak() {
    let (mut game, clock) = open_at("2025-03-03T10:00:00+01:00");
    let gym = game
        .add_habit(
            "Gym",
            Schedule::Weekdays(WeekdaySet::from_array([Mon, Wed, Fri])),
        )
        .unwrap();
    for day in ["2025-03-03", "2025-03-07", "2025-03-10"] {
        clock.set(&format!("{day}T10:00:00+01:00"));
        game.mark_habit_done(gym, date(day)).unwrap();
    }

    assert_eq!(game.habits().unwrap()[0].streak, 2);
}

#[test]
fn a_times_per_week_habit_counts_fulfilled_weeks_and_the_open_week_does_not_break_it() {
    let (mut game, clock) = open_at("2025-03-03T10:00:00+01:00");
    let run = game.add_habit("Run", Schedule::TimesPerWeek(2)).unwrap();
    for day in [
        "2025-03-04",
        "2025-03-06",
        "2025-03-10",
        "2025-03-15",
        "2025-03-17",
    ] {
        clock.set(&format!("{day}T10:00:00+01:00"));
        game.mark_habit_done(run, date(day)).unwrap();
    }

    clock.set("2025-03-19T10:00:00+01:00");
    assert_eq!(game.habits().unwrap()[0].streak, 2);
}

#[test]
fn a_week_short_of_its_target_breaks_a_times_per_week_streak() {
    let (mut game, clock) = open_at("2025-03-03T10:00:00+01:00");
    let run = game.add_habit("Run", Schedule::TimesPerWeek(2)).unwrap();
    for day in [
        "2025-03-04",
        "2025-03-06",
        "2025-03-12",
        "2025-03-17",
        "2025-03-18",
    ] {
        clock.set(&format!("{day}T10:00:00+01:00"));
        game.mark_habit_done(run, date(day)).unwrap();
    }

    assert_eq!(game.habits().unwrap()[0].streak, 1);
}

#[test]
fn a_week_starts_at_four_on_monday() {
    let (mut game, clock) = open_at("2025-03-03T10:00:00+01:00");
    let run = game.add_habit("Run", Schedule::TimesPerWeek(2)).unwrap();
    clock.set("2025-03-08T10:00:00+01:00");
    game.mark_habit_done(run, date("2025-03-08")).unwrap();
    clock.set("2025-03-10T03:30:00+01:00");
    let today = game.today().unwrap();
    game.mark_habit_done(run, today).unwrap();

    clock.set("2025-03-10T10:00:00+01:00");
    assert_eq!(game.habits().unwrap()[0].streak, 1);
}

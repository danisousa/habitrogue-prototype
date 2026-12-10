mod support;

use chrono::Weekday::{Fri, Mon, Wed};
use chrono::WeekdaySet;
use habitrogue::{Error, Schedule};
use support::{date, open_at};

#[test]
fn a_late_mark_seven_game_dates_back_repairs_the_streak() {
    let (mut game, clock) = open_at("2025-03-03T10:00:00+01:00");
    let read = game.add_habit("Read", Schedule::EveryDay).unwrap();
    for day in [
        "2025-03-03",
        "2025-03-05",
        "2025-03-06",
        "2025-03-07",
        "2025-03-08",
        "2025-03-09",
        "2025-03-10",
    ] {
        clock.set(&format!("{day}T10:00:00+01:00"));
        game.mark_habit_done(read, date(day)).unwrap();
    }
    clock.set("2025-03-11T10:00:00+01:00");
    assert_eq!(game.habits().unwrap()[0].streak, 6);

    game.mark_habit_done(read, date("2025-03-04")).unwrap();
    assert_eq!(game.habits().unwrap()[0].streak, 8);
}

#[test]
fn a_mark_eight_game_dates_back_is_rejected() {
    let (mut game, clock) = open_at("2025-03-03T10:00:00+01:00");
    let read = game.add_habit("Read", Schedule::EveryDay).unwrap();
    clock.set("2025-03-11T10:00:00+01:00");

    let result = game.mark_habit_done(read, date("2025-03-03"));
    assert!(matches!(result, Err(Error::OutsideWindow)));
    assert_eq!(game.habits().unwrap()[0].streak, 0);
}

#[test]
fn a_mark_for_a_future_game_date_is_rejected() {
    let (mut game, _clock) = open_at("2025-03-03T10:00:00+01:00");
    let read = game.add_habit("Read", Schedule::EveryDay).unwrap();

    let result = game.mark_habit_done(read, date("2025-03-04"));
    assert!(matches!(result, Err(Error::OutsideWindow)));
}

#[test]
fn a_mark_before_the_habit_was_created_is_rejected() {
    let (mut game, _clock) = open_at("2025-03-05T10:00:00+01:00");
    let read = game.add_habit("Read", Schedule::EveryDay).unwrap();

    let result = game.mark_habit_done(read, date("2025-03-04"));
    assert!(matches!(result, Err(Error::OutsideWindow)));
}

#[test]
fn a_habit_row_shows_today_and_the_seven_previous_game_dates() {
    let (mut game, clock) = open_at("2025-03-05T10:00:00+01:00");
    let gym = game
        .add_habit(
            "Gym",
            Schedule::Weekdays(WeekdaySet::from_array([Mon, Wed, Fri])),
        )
        .unwrap();
    game.mark_habit_done(gym, date("2025-03-05")).unwrap();
    clock.set("2025-03-10T10:00:00+01:00");
    game.mark_habit_done(gym, date("2025-03-07")).unwrap();

    let days: Vec<_> = game.habits().unwrap()[0]
        .days
        .iter()
        .map(|d| (d.date, d.due, d.done))
        .collect();
    assert_eq!(
        days,
        [
            (date("2025-03-03"), false, false),
            (date("2025-03-04"), false, false),
            (date("2025-03-05"), true, true),
            (date("2025-03-06"), false, false),
            (date("2025-03-07"), true, true),
            (date("2025-03-08"), false, false),
            (date("2025-03-09"), false, false),
            (date("2025-03-10"), true, false),
        ]
    );
}

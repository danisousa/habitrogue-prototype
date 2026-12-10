mod support;

use habitrogue::balance::STEP_CAP;
use support::open_at;

#[test]
fn one_step_accrues_per_game_date_starting_on_the_runs_first_day() {
    let (mut game, clock) = open_at("2025-03-03T10:00:00+01:00");
    assert_eq!(game.run().unwrap().steps, 1);

    clock.set("2025-03-04T10:00:00+01:00");
    assert_eq!(game.run().unwrap().steps, 2.min(STEP_CAP));
}

#[test]
fn banked_steps_stop_at_the_cap() {
    let (mut game, clock) = open_at("2025-03-03T10:00:00+01:00");

    clock.set("2025-03-09T10:00:00+01:00");
    assert_eq!(game.run().unwrap().steps, STEP_CAP);
}

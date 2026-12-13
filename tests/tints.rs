mod support;

use habitrogue::{Error, Game, Tint, Unlock, balance};
use support::FakeClock;

/// A Game with `walked`, a Game whose first Run walked six layers, after that Run closed paying Essence; the clock is on the next Monday.
fn closed(walked: (Game, FakeClock)) -> (Game, FakeClock) {
    let (game, clock) = walked;
    clock.set("2025-03-10T10:00:00+01:00");
    (game, clock)
}

fn after_a_closed_run() -> (Game, FakeClock) {
    closed((0..).find_map(|seed| support::walk(seed, 6)).unwrap())
}

/// Buys the first Tint Unlock and returns its Tint.
fn buy_a_tint(game: &mut Game) -> Tint {
    let (at, tint) = game
        .unlocks()
        .unwrap()
        .iter()
        .enumerate()
        .find_map(|(at, row)| match row.unlock {
            Unlock::Tint(tint) => Some((at, tint)),
            _ => None,
        })
        .unwrap();
    game.buy_unlock(at).unwrap();
    tint
}

#[test]
fn a_fresh_pet_wears_the_default_tint() {
    let (mut game, _clock) = support::open_at("2025-03-05T10:00:00+01:00");

    let pet = game.pet().unwrap();

    assert_eq!(pet.tint, balance::DEFAULT_TINT);
}

#[test]
fn a_tint_not_owned_cannot_be_picked() {
    let (mut game, _clock) = support::open_at("2025-03-05T10:00:00+01:00");
    let locked = game.pet().unwrap().tints[1].tint;

    assert!(matches!(game.pick_tint(locked), Err(Error::TintLocked)));
    assert_eq!(game.pet().unwrap().tint, balance::DEFAULT_TINT);
}

#[test]
fn a_bought_tint_can_be_picked_and_the_pet_wears_it() {
    let (mut game, _clock) = after_a_closed_run();
    let tint = buy_a_tint(&mut game);

    game.pick_tint(tint).unwrap();

    let pet = game.pet().unwrap();
    assert_eq!(pet.tint, tint);
    assert!(pet.tints.iter().any(|row| row.tint == tint && row.owned));
}

#[test]
fn the_default_tint_can_always_be_picked() {
    let (mut fresh, _clock) = support::open_at("2025-03-05T10:00:00+01:00");
    let (mut game, _clock) = after_a_closed_run();
    let tint = buy_a_tint(&mut game);
    game.pick_tint(tint).unwrap();

    fresh.pick_tint(balance::DEFAULT_TINT).unwrap();
    game.pick_tint(balance::DEFAULT_TINT).unwrap();

    assert_eq!(fresh.pet().unwrap().tint, balance::DEFAULT_TINT);
    assert_eq!(game.pet().unwrap().tint, balance::DEFAULT_TINT);
}

#[test]
fn the_picked_tint_survives_run_close() {
    let (mut game, clock) = after_a_closed_run();
    let tint = buy_a_tint(&mut game);
    game.pick_tint(tint).unwrap();

    clock.set("2025-03-31T10:00:00+01:00");
    let run = game.run().unwrap();

    assert_eq!(run.opened_on, support::date("2025-03-31"));
    assert_eq!(game.pet().unwrap().tint, tint);
}

#[test]
fn the_picked_tint_survives_restarting_the_app() {
    let db = |seed: u64| support::shared_memory(&format!("tint_restart_{seed}"));
    let (seed, walked) = (0..)
        .find_map(|seed| Some((seed, support::walk_on(db(seed), seed, 6)?)))
        .unwrap();
    let (mut game, clock) = closed(walked);
    let tint = buy_a_tint(&mut game);
    game.pick_tint(tint).unwrap();

    // The shared in-memory database lives while one connection to it stays open.
    let still_open = db(seed);
    drop(game);
    let mut restarted = support::open(still_open, &clock);

    assert_eq!(restarted.pet().unwrap().tint, tint);
}

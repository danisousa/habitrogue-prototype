#![cfg(debug_assertions)]

mod support;

use support::open_at;

#[test]
fn granted_gold_lands_in_the_open_run() {
    let (mut game, _) = open_at("2025-03-05T10:00:00+01:00");

    game.grant_gold(100).unwrap();

    assert_eq!(game.run().unwrap().gold, 100);
}

#[test]
fn granted_essence_adds_up_across_grants() {
    let (mut game, _) = open_at("2025-03-05T10:00:00+01:00");

    game.grant_essence(25).unwrap();
    game.grant_essence(25).unwrap();

    assert_eq!(game.essence().unwrap(), 50);
}

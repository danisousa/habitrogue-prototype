mod support;

use habitrogue::{Error, Game, NodeKind, NodeRef, RestChoice};
use support::{FakeClock, PlayNow, open_with_seed};

/// A Game installed on a Monday whose first `layers` layers each offer a rest.
fn open_with_rests(layers: usize) -> (Game, FakeClock) {
    for seed in 0.. {
        let (mut game, clock) = open_with_seed("2025-03-03T10:00:00+01:00", seed);
        let map = game.run().unwrap().map;
        if map[..layers].iter().all(|l| l.contains(&NodeKind::Rest)) {
            return (game, clock);
        }
    }
    unreachable!()
}

fn rest_in(layer: &[NodeKind]) -> usize {
    layer.iter().position(|n| *n == NodeKind::Rest).unwrap()
}

#[test]
fn choosing_a_node_spends_a_step_and_advances_a_layer() {
    let (mut game, _clock) = open_with_rests(1);
    let map = game.run().unwrap().map;

    game.choose_rest_now(rest_in(&map[0]), RestChoice::Heal)
        .unwrap();

    let run = game.run().unwrap();
    assert_eq!(run.layer, 1);
    assert_eq!(run.steps, 0);
}

#[test]
fn without_steps_play_cannot_advance() {
    let (mut game, _clock) = open_with_rests(2);
    let map = game.run().unwrap().map;
    game.choose_rest_now(rest_in(&map[0]), RestChoice::Heal)
        .unwrap();

    let refused = game.choose_rest_now(rest_in(&map[1]), RestChoice::Heal);

    assert!(matches!(refused, Err(Error::NoStep)));
    assert_eq!(game.run().unwrap().layer, 1);
}

#[test]
fn a_skipped_day_can_be_caught_up_with_banked_steps() {
    let (mut game, clock) = open_with_rests(3);
    let map = game.run().unwrap().map;

    clock.set("2025-03-05T10:00:00+01:00");
    for layer in &map[..3] {
        game.choose_rest_now(rest_in(layer), RestChoice::Heal)
            .unwrap();
    }

    let run = game.run().unwrap();
    assert_eq!(run.layer, 3);
    assert_eq!(run.steps, 0);
}

#[test]
fn moving_the_clock_back_never_grants_extra_steps() {
    let (mut game, clock) = open_with_rests(2);
    let map = game.run().unwrap().map;
    game.choose_rest_now(rest_in(&map[0]), RestChoice::Heal)
        .unwrap();
    clock.set("2025-03-04T10:00:00+01:00");
    game.choose_rest_now(rest_in(&map[1]), RestChoice::Heal)
        .unwrap();

    clock.set("2025-03-03T10:00:00+01:00");
    assert_eq!(game.run().unwrap().steps, 0);
    clock.set("2025-03-04T23:00:00+01:00");
    assert_eq!(game.run().unwrap().steps, 0);
}

#[test]
fn event_nodes_are_not_playable_yet_and_cost_no_step() {
    for seed in 0..50 {
        let (mut game, _clock) = open_with_seed("2025-03-03T10:00:00+01:00", seed);
        let map = game.run().unwrap().map;
        let Some(other) = map[0].iter().position(|n| *n == NodeKind::Event) else {
            continue;
        };

        let refused = game.choose_node_now(other);

        assert!(matches!(refused, Err(Error::NotPlayable)), "seed {seed}");
        let run = game.run().unwrap();
        assert_eq!((run.layer, run.steps), (0, 1), "seed {seed}");
    }
}

#[test]
fn resting_never_heals_above_max_hp() {
    let (mut game, _clock) = open_with_rests(1);
    let map = game.run().unwrap().map;

    game.choose_rest_now(rest_in(&map[0]), RestChoice::Heal)
        .unwrap();

    let hero = game.run().unwrap().hero;
    assert_eq!(hero.hp, hero.max_hp);
}

#[test]
fn the_next_run_starts_back_at_the_first_layer() {
    let (mut game, clock) = open_with_rests(1);
    let map = game.run().unwrap().map;
    game.choose_rest_now(rest_in(&map[0]), RestChoice::Heal)
        .unwrap();

    clock.set("2025-03-10T10:00:00+01:00");
    let run = game.run().unwrap();
    assert_eq!((run.layer, run.steps), (0, 1));
}

/// Every Node command aimed at `at`, each of which must refuse it as stale.
fn assert_stale(game: &mut Game, at: NodeRef) {
    assert!(matches!(game.choose_node(at), Err(Error::Stale)));
    assert!(matches!(game.choose_event(at, 0), Err(Error::Stale)));
    assert!(matches!(
        game.choose_rest(at, RestChoice::Heal),
        Err(Error::Stale)
    ));
    assert!(matches!(game.choose_fight(at, &[]), Err(Error::Stale)));
}

#[test]
fn node_commands_chosen_in_a_run_that_has_since_closed_are_refused() {
    let (mut game, clock) = open_with_seed("2025-03-09T10:00:00+01:00", 7);
    let shown = game.run().unwrap();

    clock.set("2025-03-10T05:00:00+01:00");
    for node in 0..shown.map[0].len() {
        assert_stale(&mut game, shown.node(node));
    }

    let run = game.run().unwrap();
    assert_eq!(run.opened_on, support::date("2025-03-10"));
    assert_eq!((run.layer, run.steps), (0, 1));
}

#[test]
fn node_commands_chosen_in_a_layer_already_played_are_refused() {
    let (mut game, clock) = open_with_rests(2);
    let shown = game.run().unwrap();
    game.choose_rest(shown.node(rest_in(&shown.map[0])), RestChoice::Heal)
        .unwrap();

    clock.set("2025-03-04T10:00:00+01:00");
    for node in 0..shown.map[0].len() {
        assert_stale(&mut game, shown.node(node));
    }

    let run = game.run().unwrap();
    assert_eq!((run.layer, run.steps), (1, 1));
}

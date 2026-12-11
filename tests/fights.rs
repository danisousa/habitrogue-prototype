mod support;

use habitrogue::balance::REST_HEAL;
use habitrogue::{Error, Game, NodeKind, RestChoice, Schedule};
use support::{FakeClock, PlayNow, date, open_with_seed};

/// A Game installed on a Monday whose first layer offers a fight.
fn open_with_fight() -> (Game, FakeClock, usize) {
    for seed in 0.. {
        let (mut game, clock) = open_with_seed("2025-03-03T10:00:00+01:00", seed);
        let map = game.run().unwrap().map;
        if let Some(fight) = map[0].iter().position(|n| *n == NodeKind::Fight) {
            return (game, clock, fight);
        }
    }
    unreachable!()
}

#[test]
fn committing_a_fight_ends_exactly_as_its_preview_said() {
    let (mut game, _clock, fight) = open_with_fight();
    let preview = game.preview(fight, &[]).unwrap();
    assert!(preview.fight.won);

    game.choose_node_now(fight).unwrap();

    let run = game.run().unwrap();
    assert_eq!(run.hero.hp, preview.fight.hero_hp);
    assert_eq!(run.layer, 1);
}

#[test]
fn winning_a_fight_pays_no_gold() {
    let (mut game, _clock, fight) = open_with_fight();
    let read = game.add_habit("Read", Schedule::EveryDay).unwrap();
    game.mark_habit_done(read, date("2025-03-03")).unwrap();
    let before = game.run().unwrap().gold;
    assert!(game.preview(fight, &[]).unwrap().fight.won);

    game.choose_node_now(fight).unwrap();

    assert_eq!(game.run().unwrap().gold, before);
}

#[test]
fn every_ordinary_enemy_shows_one_trait() {
    for seed in 0..50 {
        let (mut game, _clock) = open_with_seed("2025-03-03T10:00:00+01:00", seed);
        let map = game.run().unwrap().map;
        for (node, kind) in map[0].iter().enumerate() {
            if *kind == NodeKind::Fight {
                assert_eq!(
                    game.preview(node, &[]).unwrap().enemy.traits.len(),
                    1,
                    "seed {seed}"
                );
            }
        }
    }
}

#[test]
fn only_fight_nodes_have_a_preview() {
    for seed in 0..50 {
        let (mut game, _clock) = open_with_seed("2025-03-03T10:00:00+01:00", seed);
        let map = game.run().unwrap().map;
        if let Some(other) = map[0].iter().position(|n| *n != NodeKind::Fight) {
            assert!(
                matches!(game.preview(other, &[]), Err(Error::NotPlayable)),
                "seed {seed}"
            );
        }
    }
}

/// Plays one Node per day from Monday, resting or winning, until a fight's Preview says the Hero loses; returns that fight.
fn walk_to_a_losing_fight() -> (Game, FakeClock, usize) {
    for seed in 0.. {
        let (mut game, clock) = open_with_seed("2025-03-03T10:00:00+01:00", seed);
        let map = game.run().unwrap().map;
        for (layer, nodes) in map[..6].iter().enumerate() {
            clock.set(&format!("2025-03-0{}T10:00:00+01:00", 3 + layer));
            let previews: Vec<_> = (0..nodes.len())
                .map(|n| game.preview(n, &[]).ok())
                .collect();
            if let Some(losing) = previews
                .iter()
                .position(|p| p.as_ref().is_some_and(|p| !p.fight.won))
            {
                return (game, clock, losing);
            }
            if let Some(rest) = nodes.iter().position(|n| *n == NodeKind::Rest) {
                game.choose_rest_now(rest, RestChoice::Heal).unwrap();
            } else if let Some(fight) = previews.iter().position(|p| p.is_some()) {
                game.choose_node_now(fight).unwrap();
            } else {
                break;
            }
        }
    }
    unreachable!()
}

#[test]
fn losing_a_fight_closes_the_run_until_next_monday() {
    let (mut game, clock, losing) = walk_to_a_losing_fight();
    let layer = game.run().unwrap().layer;

    game.choose_node_now(losing).unwrap();

    let run = game.run().unwrap();
    assert!(run.closed);
    assert_eq!(run.hero.hp, 0);
    assert_eq!(run.layer, layer + 1);
    clock.set("2025-03-09T10:00:00+01:00");
    assert!(matches!(game.choose_node_now(0), Err(Error::RunClosed)));
    assert!(game.run().unwrap().closed);

    clock.set("2025-03-10T10:00:00+01:00");
    let next = game.run().unwrap();
    assert!(!next.closed);
    assert_eq!(next.opened_on, date("2025-03-10"));
    assert_eq!((next.layer, next.hero.hp), (0, next.hero.max_hp));
}

#[test]
fn resting_after_a_fight_heals_the_lost_hp_up_to_the_rest_heal() {
    for seed in 0.. {
        let (mut game, clock) = open_with_seed("2025-03-03T10:00:00+01:00", seed);
        let map = game.run().unwrap().map;
        let (Some(fight), Some(rest)) = (
            map[0].iter().position(|n| *n == NodeKind::Fight),
            map[1].iter().position(|n| *n == NodeKind::Rest),
        ) else {
            continue;
        };
        game.choose_node_now(fight).unwrap();
        let hurt = game.run().unwrap().hero;
        clock.set("2025-03-04T10:00:00+01:00");

        game.choose_rest_now(rest, RestChoice::Heal).unwrap();

        let healed = game.run().unwrap().hero.hp;
        assert!(hurt.hp < hurt.max_hp);
        assert_eq!(healed, (hurt.hp + REST_HEAL).min(hurt.max_hp));
        return;
    }
}

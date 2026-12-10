mod support;

use habitrogue::{Game, NodeKind};
use rusqlite::Connection;
use support::{FixedSeed, clock_at, open_with_seed};

#[test]
fn the_same_seed_always_draws_the_same_map() {
    let (mut first, _clock) = open_with_seed("2025-03-03T10:00:00+01:00", 7);
    let (mut second, _clock) = open_with_seed("2025-03-05T22:00:00+01:00", 7);

    assert_eq!(first.run().unwrap().map, second.run().unwrap().map);
}

#[test]
fn different_seeds_draw_different_maps() {
    let maps: Vec<_> = (0..20)
        .map(|seed| {
            let (mut game, _clock) = open_with_seed("2025-03-03T10:00:00+01:00", seed);
            game.run().unwrap().map
        })
        .collect();

    assert!(maps.iter().any(|m| *m != maps[0]));
}

#[test]
fn reopening_the_game_keeps_the_runs_map() {
    let path = std::env::temp_dir().join(format!("habitrogue-map-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let clock = clock_at("2025-03-03T10:00:00+01:00");
    let open = |seed| {
        Game::open(
            Connection::open(&path).unwrap(),
            Box::new(clock.clone()),
            Box::new(FixedSeed(seed)),
        )
        .unwrap()
    };
    let before = open(1).run().unwrap().map;

    clock.set("2025-03-05T10:00:00+01:00");
    let after = open(2).run().unwrap().map;
    std::fs::remove_file(&path).unwrap();

    assert_eq!(before, after);
}

#[test]
fn every_map_has_six_layers_of_two_or_three_choices_with_a_non_fight_then_the_boss() {
    for seed in 0..500 {
        let (mut game, _clock) = open_with_seed("2025-03-03T10:00:00+01:00", seed);
        let map = game.run().unwrap().map;

        assert_eq!(map.len(), 7, "seed {seed}");
        assert_eq!(map[6], [NodeKind::Boss], "seed {seed}");
        for layer in &map[..6] {
            assert!((2..=3).contains(&layer.len()), "seed {seed}: {layer:?}");
            assert!(!layer.contains(&NodeKind::Boss), "seed {seed}: {layer:?}");
            assert!(
                layer.iter().any(|n| *n != NodeKind::Fight),
                "seed {seed}: {layer:?}"
            );
        }
    }
}

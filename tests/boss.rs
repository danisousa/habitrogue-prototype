mod support;

use support::{open_with_seed, walk_to_boss};

#[test]
fn the_boss_is_fought_as_the_last_node_exactly_as_its_preview_said() {
    let (mut game, _clock) = (0..).find_map(walk_to_boss).unwrap();
    let run = game.run().unwrap();
    assert_eq!(run.layer, 6);

    let preview = game.preview(0, &[]).unwrap();
    assert_eq!(preview.enemy, run.boss);
    game.choose_fight(0, &[]).unwrap();

    let run = game.run().unwrap();
    assert_eq!(run.layer, 7);
    assert_eq!(run.hero.hp, preview.fight.hero_hp);
}

#[test]
fn the_boss_shows_two_or_three_traits_from_the_runs_first_day() {
    for seed in 0..50 {
        let (mut game, _clock) = open_with_seed("2025-03-03T10:00:00+01:00", seed);

        let traits = game.run().unwrap().boss.traits;

        assert!((2..=3).contains(&traits.len()), "seed {seed}: {traits:?}");
        assert!(
            traits
                .iter()
                .all(|t| traits.iter().filter(|x| *x == t).count() == 1),
            "seed {seed}: {traits:?}"
        );
    }
}

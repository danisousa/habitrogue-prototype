mod support;

use habitrogue::{Error, RestChoice};
use support::{PlayNow, open_with_seed, walk_to_boss};

#[test]
fn no_node_can_be_chosen_once_the_boss_was_fought() {
    for won in [true, false] {
        let (mut game, _clock) = (0..)
            .filter_map(walk_to_boss)
            .find_map(|(mut game, clock)| {
                let fight = game.preview(0, &[]).unwrap().fight;
                (fight.won == won).then_some((game, clock))
            })
            .unwrap();
        game.choose_fight_now(0, &[]).unwrap();

        assert!(matches!(
            game.choose_fight_now(0, &[]),
            Err(Error::RunClosed)
        ));
        assert!(matches!(game.choose_node_now(0), Err(Error::RunClosed)));
        assert!(matches!(
            game.choose_rest_now(0, RestChoice::Heal),
            Err(Error::RunClosed)
        ));
        assert!(matches!(game.choose_event_now(0, 0), Err(Error::RunClosed)));
        assert!(matches!(game.preview(0, &[]), Err(Error::RunClosed)));
        assert!(matches!(game.event(0), Err(Error::RunClosed)));
    }
}

#[test]
fn the_boss_is_fought_as_the_last_node_exactly_as_its_preview_said() {
    let (mut game, _clock) = (0..).find_map(walk_to_boss).unwrap();
    let run = game.run().unwrap();
    assert_eq!(run.layer, 6);

    let preview = game.preview(0, &[]).unwrap();
    assert_eq!(preview.enemy, run.boss);
    game.choose_fight_now(0, &[]).unwrap();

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

mod support;

use habitrogue::fight::Item;
use habitrogue::{Ability, Error, Game, NodeKind, RestChoice, Reward, Unlock, balance};
use support::{FakeClock, PlayNow, grow_pet, open_with_seed, walk};

/// A Game with `seed` whose first Run walked six layers and closed, paying Essence; the clock is on the next Monday.
fn after_a_closed_run(seed: u64) -> Option<(Game, FakeClock)> {
    let (game, clock) = walk(seed, 6)?;
    clock.set("2025-03-10T10:00:00+01:00");
    Some((game, clock))
}

fn elite_unlock(game: &mut Game) -> usize {
    game.unlocks()
        .unwrap()
        .iter()
        .position(|u| u.unlock == Unlock::Node(NodeKind::Elite))
        .unwrap()
}

#[test]
fn the_elite_unlock_is_bought_for_30_essence() {
    let (mut game, _clock) = (0..).find_map(after_a_closed_run).unwrap();
    let essence = game.essence().unwrap();
    let at = elite_unlock(&mut game);
    assert_eq!(game.unlocks().unwrap()[at].unlock.name(), "Elite");
    assert_eq!(game.unlocks().unwrap()[at].price, 30);

    game.buy_unlock(at).unwrap();

    assert_eq!(game.essence().unwrap(), essence - 30);
    assert!(game.unlocks().unwrap()[at].owned);
}

/// A Game with `seed` whose first Run closed and whose second bought the Elite Unlock before its first Node; the clock is on the Monday the third Run opens.
fn elite_run(seed: u64) -> Option<(Game, FakeClock)> {
    let (mut game, clock) = after_a_closed_run(seed)?;
    let at = elite_unlock(&mut game);
    game.buy_unlock(at).unwrap();
    clock.set("2025-03-17T10:00:00+01:00");
    Some((game, clock))
}

fn has_elite(map: &[Vec<NodeKind>]) -> bool {
    map.iter().flatten().any(|n| *n == NodeKind::Elite)
}

/// The first seed whose third Run, with the Elite Unlock owned, draws an Elite in its first layer, with that Game and the Elite's position.
fn first_layer_elite() -> (u64, Game, usize) {
    (0..200)
        .find_map(|seed| {
            let (mut game, _clock) = elite_run(seed)?;
            let elite = game.run().unwrap().map[0]
                .iter()
                .position(|n| *n == NodeKind::Elite)?;
            Some((seed, game, elite))
        })
        .unwrap()
}

#[test]
fn a_later_runs_seeded_map_draws_elites_once_the_unlock_is_owned() {
    let (seed, mut game, _elite) = first_layer_elite();
    assert!(has_elite(&game.run().unwrap().map));

    let (mut first_run, _clock) = open_with_seed("2025-03-03T10:00:00+01:00", seed);

    assert!(!has_elite(&first_run.run().unwrap().map));
}

#[test]
fn maps_never_draw_elites_without_the_unlock() {
    for seed in 0..200 {
        let (mut game, _clock) = open_with_seed("2025-03-03T10:00:00+01:00", seed);

        assert!(!has_elite(&game.run().unwrap().map), "seed {seed}");
    }
}

#[test]
fn the_elite_unlock_waits_for_the_next_run_even_before_its_first_node() {
    let (seed, _game, _elite) = first_layer_elite();
    let (mut game, _clock) = after_a_closed_run(seed).unwrap();
    let before = game.run().unwrap().map;

    let at = elite_unlock(&mut game);
    game.buy_unlock(at).unwrap();

    assert_eq!(game.run().unwrap().map, before);
}

#[test]
fn with_elites_every_layer_still_offers_a_node_that_is_not_a_fight() {
    let mut seen_elite = false;
    for seed in 0..60 {
        let Some((mut game, _clock)) = elite_run(seed) else {
            continue;
        };
        let map = game.run().unwrap().map;
        seen_elite |= has_elite(&map);

        assert_eq!(map.len(), 7, "seed {seed}");
        assert_eq!(map[6], [NodeKind::Boss], "seed {seed}");
        for layer in &map[..6] {
            assert!((2..=3).contains(&layer.len()), "seed {seed}: {layer:?}");
            assert!(
                layer
                    .iter()
                    .any(|n| !matches!(n, NodeKind::Fight | NodeKind::Elite | NodeKind::Boss)),
                "seed {seed}: {layer:?}"
            );
        }
    }
    assert!(seen_elite);
}

#[test]
fn an_elites_enemy_is_an_ordinary_enemy_with_the_elite_bonuses() {
    let (_seed, mut game, elite) = first_layer_elite();

    let enemy = game.preview(elite, &[]).unwrap().enemy;

    let (at, (_, hp, atk, def, trait_)) = balance::ENEMIES
        .iter()
        .enumerate()
        .find(|(_, e)| e.0 == enemy.name)
        .unwrap();
    assert!(
        at <= 1,
        "a first-layer Elite draws from the first two enemies"
    );
    assert_eq!(
        (enemy.stats.hp, enemy.stats.atk, enemy.stats.def),
        (hp + 6, atk + 1, *def)
    );
    assert_eq!(enemy.traits, [*trait_]);
}

#[test]
fn committing_an_elite_ends_exactly_as_its_preview_said() {
    let (_seed, mut game, elite) = first_layer_elite();
    let preview = game.preview(elite, &[]).unwrap();

    game.choose_fight_now(elite, &[]).unwrap();

    let run = game.run().unwrap();
    assert_eq!(run.hero.hp, preview.fight.hero_hp);
    assert_eq!(run.layer, 1);
}

#[test]
fn a_won_elite_offers_three_distinct_items_from_the_runs_pool() {
    let (_seed, mut game, elite) = first_layer_elite();
    assert!(game.preview(elite, &[]).unwrap().fight.won);
    game.choose_fight_now(elite, &[]).unwrap();

    let rewards = game.rewards().unwrap();

    let items: Vec<Item> = rewards
        .iter()
        .map(|r| match r {
            Reward::Item(item) => *item,
            other => panic!("an Elite offered {other:?}"),
        })
        .collect();
    assert_eq!(items.len(), 3);
    assert!(
        items
            .iter()
            .all(|i| items.iter().filter(|j| *j == i).count() == 1)
    );
    let base = [
        Item::IronSword,
        Item::Buckler,
        Item::SwiftBoots,
        Item::ThickGloves,
    ];
    assert!(items.iter().all(|i| base.contains(i)), "{items:?}");
    game.pick_reward(2).unwrap();
    assert_eq!(game.run().unwrap().items, [items[2]]);
}

#[test]
fn scout_skips_an_elite_without_a_reward() {
    let (_seed, mut game, elite) = first_layer_elite();
    game.pick_ability(Ability::Scout).unwrap();
    let before = game.run().unwrap();

    game.scout(before.node(elite)).unwrap();

    let after = game.run().unwrap();
    assert_eq!((after.layer, after.charges), (1, 1));
    assert_eq!(after.hero.hp, before.hero.hp);
    assert!(matches!(game.rewards(), Err(Error::NoReward)));
}

#[test]
fn burrow_turns_an_elite_into_a_rest() {
    let (_seed, mut game, elite) = first_layer_elite();
    grow_pet(&mut game, 2);
    game.pick_ability(Ability::Burrow).unwrap();
    let at = game.run().unwrap().node(elite);

    game.burrow(at).unwrap();

    assert_eq!(game.run().unwrap().map[0][elite], NodeKind::Rest);
    game.choose_rest_now(elite, RestChoice::Heal).unwrap();
    assert_eq!(game.run().unwrap().layer, 1);
}

mod support;

use habitrogue::balance::{FREEZE_CAP, ITEM_SLOTS};
use habitrogue::{Error, Game, Goods, NodeKind, Reward, Schedule};
use support::{FakeClock, PlayNow, date, open_with_seed};

/// A Game installed on a Monday whose first layer offers a fight, with `seed` skipped past `from`.
fn open_with_fight(from: u64) -> (Game, FakeClock, usize, u64) {
    for seed in from.. {
        let (mut game, clock) = open_with_seed("2025-03-03T10:00:00+01:00", seed);
        let map = game.run().unwrap().map;
        if let Some(fight) = map[0].iter().position(|n| *n == NodeKind::Fight) {
            return (game, clock, fight, seed);
        }
    }
    unreachable!()
}

/// A Game whose Hero just won the fight in the first layer.
fn after_a_won_fight() -> Game {
    let (mut game, _clock, fight, _seed) = open_with_fight(0);
    game.choose_node_now(fight).unwrap();
    game
}

#[test]
fn a_won_fight_offers_an_item_a_consumable_and_a_freeze() {
    let mut game = after_a_won_fight();

    let rewards = game.rewards().unwrap();

    assert_eq!(rewards.len(), 3);
    assert!(matches!(rewards[0], Reward::Item(_)));
    assert!(matches!(rewards[1], Reward::Consumable(_)));
    assert_eq!(rewards[2], Reward::Freeze);
}

#[test]
fn rewards_come_from_the_runs_seed() {
    let (mut game, _clock, fight, seed) = open_with_fight(0);
    let (mut again, _clock, _, _) = open_with_fight(seed);
    game.choose_node_now(fight).unwrap();
    again.choose_node_now(fight).unwrap();

    assert_eq!(game.rewards().unwrap(), again.rewards().unwrap());
}

#[test]
fn picking_an_item_reward_gives_the_hero_that_item() {
    let mut game = after_a_won_fight();
    let Reward::Item(item) = game.rewards().unwrap()[0] else {
        unreachable!()
    };

    game.pick_reward(0).unwrap();

    assert_eq!(game.run().unwrap().items, [item]);
}

#[test]
fn only_one_reward_is_granted() {
    let mut game = after_a_won_fight();
    game.pick_reward(1).unwrap();

    assert!(matches!(game.pick_reward(0), Err(Error::NoReward)));
    assert!(matches!(game.rewards(), Err(Error::NoReward)));
    let run = game.run().unwrap();
    assert!(run.items.is_empty());
    assert_eq!(run.consumables.len(), 1);
}

#[test]
fn a_freeze_reward_persists_into_the_next_run() {
    let (mut game, clock, fight, _seed) = open_with_fight(0);
    game.choose_node_now(fight).unwrap();

    game.pick_reward(2).unwrap();

    assert_eq!(game.freezes().unwrap(), 1);
    clock.set("2025-03-10T10:00:00+01:00");
    assert_eq!(game.freezes().unwrap(), 1);
}

#[test]
fn a_freeze_reward_is_refused_at_the_freeze_cap() {
    let (mut game, _clock, fight, _seed) = open_with_fight(0);
    earn(&mut game, 20);
    for _ in 0..FREEZE_CAP {
        game.buy_freeze().unwrap();
    }
    game.choose_node_now(fight).unwrap();

    assert!(matches!(game.pick_reward(2), Err(Error::FreezeCap)));
    assert_eq!(game.freezes().unwrap(), FREEZE_CAP);
    game.pick_reward(1).unwrap();
}

#[test]
fn an_item_reward_is_refused_while_every_slot_is_taken() {
    for seed in 0.. {
        let (mut game, clock) = open_with_seed("2025-03-03T10:00:00+01:00", seed);
        let map = game.run().unwrap().map;
        let (Some(shop), Some(again), Some(fight)) = (
            map[0].iter().position(|n| *n == NodeKind::Shop),
            map[1].iter().position(|n| *n == NodeKind::Shop),
            map[2].iter().position(|n| *n == NodeKind::Fight),
        ) else {
            continue;
        };
        earn(&mut game, 40);
        for (layer, node) in [(0, shop), (1, again)] {
            clock.set(&format!("2025-03-0{}T10:00:00+01:00", 3 + layer));
            game.choose_node_now(node).unwrap();
            for (at, offer) in game.shop().unwrap().iter().enumerate() {
                if matches!(offer.goods, Goods::Item(_)) {
                    let _ = game.buy(at);
                }
            }
        }
        clock.set("2025-03-05T10:00:00+01:00");
        if !game.preview(fight, &[]).unwrap().fight.won {
            continue;
        }
        game.choose_node_now(fight).unwrap();

        assert!(matches!(game.pick_reward(0), Err(Error::SlotsFull)));
        assert_eq!(game.run().unwrap().items.len(), ITEM_SLOTS);
        return;
    }
}

#[test]
fn a_reward_closes_once_the_next_node_is_chosen() {
    for seed in 0.. {
        let (mut game, clock) = open_with_seed("2025-03-03T10:00:00+01:00", seed);
        let map = game.run().unwrap().map;
        let (Some(fight), Some(shop)) = (
            map[0].iter().position(|n| *n == NodeKind::Fight),
            map[1].iter().position(|n| *n == NodeKind::Shop),
        ) else {
            continue;
        };
        game.choose_node_now(fight).unwrap();
        clock.set("2025-03-04T10:00:00+01:00");

        game.choose_node_now(shop).unwrap();

        assert!(matches!(game.rewards(), Err(Error::NoReward)));
        assert!(matches!(game.pick_reward(0), Err(Error::NoReward)));
        return;
    }
}

#[test]
fn only_a_won_fight_offers_rewards() {
    let (mut game, _clock) = open_with_seed("2025-03-03T10:00:00+01:00", 0);
    assert!(matches!(game.rewards(), Err(Error::NoReward)));
    for seed in 0..50 {
        let (mut game, _clock) = open_with_seed("2025-03-03T10:00:00+01:00", seed);
        let map = game.run().unwrap().map;
        let Some(shop) = map[0].iter().position(|n| *n == NodeKind::Shop) else {
            continue;
        };

        game.choose_node_now(shop).unwrap();

        assert!(
            matches!(game.rewards(), Err(Error::NoReward)),
            "seed {seed}"
        );
    }
}

/// Earns Gold by completing `habits` new Habits on the install date.
fn earn(game: &mut Game, habits: usize) {
    for i in 0..habits {
        let habit = game
            .add_habit(&format!("Habit {i}"), Schedule::EveryDay)
            .unwrap();
        game.mark_habit_done(habit, date("2025-03-03")).unwrap();
    }
}

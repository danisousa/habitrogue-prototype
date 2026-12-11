mod support;

use habitrogue::balance::{HERO_ATK, IRON_SWORD_ATK, ITEM_SLOTS};
use habitrogue::fight::Item;
use habitrogue::{Error, Game, Goods, NodeKind, RestChoice, Schedule};
use support::{FakeClock, PlayNow, date, open_with_seed};

/// A Game installed on a Monday whose first `layers` layers each offer a shop, with `seed` skipped past `from`.
fn open_with_shops(layers: usize, from: u64) -> (Game, FakeClock, u64) {
    for seed in from.. {
        let (mut game, clock) = open_with_seed("2025-03-03T10:00:00+01:00", seed);
        let map = game.run().unwrap().map;
        if map[..layers].iter().all(|l| l.contains(&NodeKind::Shop)) {
            return (game, clock, seed);
        }
    }
    unreachable!()
}

fn shop_in(game: &mut Game, layer: usize) -> usize {
    let map = game.run().unwrap().map;
    map[layer]
        .iter()
        .position(|n| *n == NodeKind::Shop)
        .unwrap()
}

/// Earns Gold by completing `habits` new Habits today.
fn earn(game: &mut Game, habits: usize) {
    for i in 0..habits {
        let habit = game
            .add_habit(&format!("Habit {i}"), Schedule::EveryDay)
            .unwrap();
        game.mark_habit_done(habit, date("2025-03-03")).unwrap();
    }
}

/// A Game standing at a shop in the first layer, with `habits` Habits' worth of Gold.
fn at_a_shop(habits: usize) -> Game {
    let (mut game, _clock, _seed) = open_with_shops(1, 0);
    earn(&mut game, habits);
    let shop = shop_in(&mut game, 0);
    game.choose_node_now(shop).unwrap();
    game
}

fn offer_of(game: &mut Game, wanted: impl Fn(&Goods) -> bool) -> usize {
    game.shop()
        .unwrap()
        .iter()
        .position(|o| wanted(&o.goods))
        .unwrap()
}

#[test]
fn choosing_a_shop_spends_a_step() {
    let (mut game, _clock, _seed) = open_with_shops(1, 0);
    let shop = shop_in(&mut game, 0);

    game.choose_node_now(shop).unwrap();

    let run = game.run().unwrap();
    assert_eq!((run.layer, run.steps), (1, 0));
}

#[test]
fn buying_an_item_spends_gold_and_the_hero_carries_it() {
    let mut game = at_a_shop(20);
    let before = game.run().unwrap().gold;
    let at = offer_of(&mut game, |g| matches!(g, Goods::Item(_)));
    let offer = &game.shop().unwrap()[at];
    let (Goods::Item(item), price) = (offer.goods, offer.price) else {
        unreachable!()
    };

    game.buy(at).unwrap();

    let run = game.run().unwrap();
    assert_eq!(run.gold, before - price);
    assert_eq!(run.items, [item]);
    assert!(game.shop().unwrap()[at].sold);
}

#[test]
fn buying_a_consumable_adds_it_to_the_heros_pack() {
    let mut game = at_a_shop(20);
    let at = offer_of(&mut game, |g| matches!(g, Goods::Consumable(_)));
    let Goods::Consumable(consumable) = game.shop().unwrap()[at].goods else {
        unreachable!()
    };

    game.buy(at).unwrap();

    assert_eq!(game.run().unwrap().consumables, [(consumable, 1)]);
}

#[test]
fn an_offer_sells_only_once() {
    let mut game = at_a_shop(20);
    game.buy(0).unwrap();
    let gold = game.run().unwrap().gold;

    assert!(matches!(game.buy(0), Err(Error::SoldOut)));
    assert_eq!(game.run().unwrap().gold, gold);
}

#[test]
fn an_offer_costing_more_than_the_runs_gold_is_refused() {
    let mut game = at_a_shop(1);

    assert!(matches!(game.buy(0), Err(Error::NotEnoughGold)));
    let run = game.run().unwrap();
    assert!(run.items.is_empty() && run.consumables.is_empty());
}

#[test]
fn the_shop_is_only_open_while_the_hero_stands_at_it() {
    for seed in 0.. {
        let (mut game, clock) = open_with_seed("2025-03-03T10:00:00+01:00", seed);
        let map = game.run().unwrap().map;
        let (Some(shop), Some(rest)) = (
            map[0].iter().position(|n| *n == NodeKind::Shop),
            map[1].iter().position(|n| *n == NodeKind::Rest),
        ) else {
            continue;
        };
        earn(&mut game, 20);
        assert!(matches!(game.shop(), Err(Error::NotAtShop)));
        assert!(matches!(game.buy(0), Err(Error::NotAtShop)));
        game.choose_node_now(shop).unwrap();
        assert!(game.shop().is_ok());
        clock.set("2025-03-04T10:00:00+01:00");

        game.choose_rest_now(rest, RestChoice::Heal).unwrap();

        assert!(matches!(game.buy(0), Err(Error::NotAtShop)));
        return;
    }
}

#[test]
fn the_hero_carries_only_as_many_items_as_it_has_slots() {
    let shops = ITEM_SLOTS.div_ceil(2) + 1;
    let (mut game, clock, _seed) = open_with_shops(shops, 0);
    earn(&mut game, 40);
    let mut refused = None;
    for layer in 0..shops {
        clock.set(&format!("2025-03-0{}T10:00:00+01:00", 3 + layer));
        let shop = shop_in(&mut game, layer);
        game.choose_node_now(shop).unwrap();
        for (at, offer) in game.shop().unwrap().iter().enumerate() {
            if let Goods::Item(_) = offer.goods
                && let Err(e) = game.buy(at)
            {
                refused.get_or_insert(e);
            }
        }
    }

    assert!(matches!(refused, Some(Error::SlotsFull)));
    assert_eq!(game.run().unwrap().items.len(), ITEM_SLOTS);
}

#[test]
fn shop_stock_comes_from_the_runs_seed() {
    let (mut game, _clock, seed) = open_with_shops(1, 0);
    let (mut again, _clock, _) = open_with_shops(1, seed);
    let shop = shop_in(&mut game, 0);
    game.choose_node_now(shop).unwrap();
    again.choose_node_now(shop).unwrap();

    let goods =
        |g: &mut Game| -> Vec<Goods> { g.shop().unwrap().iter().map(|o| o.goods).collect() };
    assert_eq!(goods(&mut game), goods(&mut again));
}

#[test]
fn an_iron_sword_raises_the_heros_atk() {
    let mut from = 0;
    loop {
        let (mut game, _clock, seed) = open_with_shops(1, from);
        from = seed + 1;
        earn(&mut game, 20);
        let shop = shop_in(&mut game, 0);
        game.choose_node_now(shop).unwrap();
        let Some(at) = game
            .shop()
            .unwrap()
            .iter()
            .position(|o| o.goods == Goods::Item(Item::IronSword))
        else {
            continue;
        };

        game.buy(at).unwrap();

        assert_eq!(game.run().unwrap().hero.atk, HERO_ATK + IRON_SWORD_ATK);
        return;
    }
}

#[test]
fn a_shop_offers_items_and_consumables() {
    let mut game = at_a_shop(0);

    let offers = game.shop().unwrap();

    assert!(offers.iter().any(|o| matches!(o.goods, Goods::Item(_))));
    assert!(
        offers
            .iter()
            .any(|o| matches!(o.goods, Goods::Consumable(_)))
    );
}

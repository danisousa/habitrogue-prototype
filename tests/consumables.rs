mod support;

use habitrogue::balance::IRON_SWORD_ATK;
use habitrogue::fight::{Consumable, Item};
use habitrogue::{Error, Game, Goods, NodeKind, Schedule};
use support::{FakeClock, PlayNow, date, open_with_seed};

/// A Game standing at a first-layer shop that stocks `wanted`, with a fight in the second layer and Gold to spend.
fn at_a_shop_selling(wanted: Goods) -> (Game, FakeClock, usize, usize) {
    for seed in 0.. {
        let (mut game, clock) = open_with_seed("2025-03-03T10:00:00+01:00", seed);
        let map = game.run().unwrap().map;
        let (Some(shop), Some(fight)) = (
            map[0].iter().position(|n| *n == NodeKind::Shop),
            map[1].iter().position(|n| *n == NodeKind::Fight),
        ) else {
            continue;
        };
        game.choose_node_now(shop).unwrap();
        let Some(offer) = game.shop().unwrap().iter().position(|o| o.goods == wanted) else {
            continue;
        };
        for i in 0..20 {
            let habit = game
                .add_habit(&format!("Habit {i}"), Schedule::EveryDay)
                .unwrap();
            game.mark_habit_done(habit, date("2025-03-03")).unwrap();
        }
        return (game, clock, offer, fight);
    }
    unreachable!()
}

fn first_hero_hit(game: &mut Game, fight: usize, consumables: &[Consumable]) -> u32 {
    let preview = game.preview(fight, consumables).unwrap();
    preview
        .fight
        .hits
        .iter()
        .find(|h| h.by_hero)
        .unwrap()
        .damage
}

#[test]
fn toggling_a_consumable_updates_the_preview_and_committing_spends_only_it() {
    let (mut game, clock, whetstone, fight) =
        at_a_shop_selling(Goods::Consumable(Consumable::Whetstone));
    game.buy(whetstone).unwrap();
    let other = game
        .shop()
        .unwrap()
        .iter()
        .position(|o| matches!(o.goods, Goods::Consumable(c) if c != Consumable::Whetstone))
        .unwrap();
    game.buy(other).unwrap();
    let held = game.run().unwrap().consumables;
    clock.set("2025-03-04T10:00:00+01:00");

    let plain = game.preview(fight, &[]).unwrap();
    let sharpened = game.preview(fight, &[Consumable::Whetstone]).unwrap();
    assert_ne!(plain.fight, sharpened.fight);

    game.choose_fight_now(fight, &[Consumable::Whetstone])
        .unwrap();

    let run = game.run().unwrap();
    assert_eq!(run.hero.hp, sharpened.fight.hero_hp);
    assert_eq!(held.len(), 2);
    assert_eq!(
        run.consumables,
        held.into_iter()
            .filter(|(c, _)| *c != Consumable::Whetstone)
            .collect::<Vec<_>>()
    );
}

#[test]
fn committing_a_consumable_the_hero_does_not_hold_is_refused() {
    let (mut game, clock, _offer, fight) =
        at_a_shop_selling(Goods::Consumable(Consumable::Whetstone));
    clock.set("2025-03-04T10:00:00+01:00");

    let refused = game.choose_fight_now(fight, &[Consumable::Whetstone]);

    assert!(matches!(refused, Err(Error::NoConsumable)));
    assert_eq!(game.run().unwrap().layer, 1);
}

#[test]
fn only_fight_nodes_take_consumables() {
    let (mut game, clock, whetstone, _fight) =
        at_a_shop_selling(Goods::Consumable(Consumable::Whetstone));
    game.buy(whetstone).unwrap();
    clock.set("2025-03-04T10:00:00+01:00");
    let map = game.run().unwrap().map;
    let Some(other) = map[1].iter().position(|n| *n != NodeKind::Fight) else {
        return;
    };

    let refused = game.choose_fight_now(other, &[Consumable::Whetstone]);

    assert!(matches!(refused, Err(Error::NotPlayable)));
}

#[test]
fn an_item_bought_at_a_shop_helps_in_later_fights() {
    let (mut game, clock, sword, fight) = at_a_shop_selling(Goods::Item(Item::IronSword));
    clock.set("2025-03-04T10:00:00+01:00");
    let unarmed = first_hero_hit(&mut game, fight, &[]);
    clock.set("2025-03-03T10:00:00+01:00");

    game.buy(sword).unwrap();

    assert_eq!(
        first_hero_hit(&mut game, fight, &[]),
        unarmed + IRON_SWORD_ATK
    );
}

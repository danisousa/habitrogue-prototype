mod support;

use habitrogue::fight::{Consumable, Item};
use habitrogue::{Error, Game, Goods, NodeKind, Outcome, RunView, Schedule, balance};
use support::{FakeClock, PlayNow, date, open_with_seed};

/// A Game installed on a Monday whose layers follow `route`, with the Node of each kind to take.
fn open_with_route(route: &[NodeKind]) -> (Game, FakeClock, Vec<usize>) {
    for seed in 0.. {
        let (mut game, clock) = open_with_seed("2025-03-03T10:00:00+01:00", seed);
        let map = game.run().unwrap().map;
        let nodes: Option<Vec<usize>> = route
            .iter()
            .zip(&map)
            .map(|(kind, layer)| layer.iter().position(|n| n == kind))
            .collect();
        if let Some(nodes) = nodes {
            return (game, clock, nodes);
        }
    }
    unreachable!()
}

#[test]
fn an_event_is_played_by_choosing_one_of_its_options() {
    let (mut game, _clock, nodes) = open_with_route(&[NodeKind::Event]);

    let event = game.event(nodes[0]).unwrap();
    assert!((2..=3).contains(&event.options.len()));
    assert!(matches!(
        game.choose_node_now(nodes[0]),
        Err(Error::NotPlayable)
    ));
    let option = event.options.iter().position(|o| o.available).unwrap();
    game.choose_event_now(nodes[0], option).unwrap();

    let run = game.run().unwrap();
    assert_eq!((run.layer, run.steps), (1, 0));
}

/// A Game that met the events named in `path` in its first layers, took the given option at each but the last, and now stands before the last on a later day.
fn open_at_events(path: &[(&str, usize)]) -> (Game, FakeClock, usize) {
    'seeds: for seed in 0.. {
        let (mut game, clock) = open_with_seed("2025-03-03T10:00:00+01:00", seed);
        let map = game.run().unwrap().map;
        for (layer, (name, option)) in path.iter().enumerate() {
            clock.set(&format!("2025-03-0{}T10:00:00+01:00", 3 + layer));
            let Some(node) = map[layer].iter().position(|n| *n == NodeKind::Event) else {
                continue 'seeds;
            };
            if game.event(node).unwrap().name != *name {
                continue 'seeds;
            }
            if layer == path.len() - 1 {
                return (game, clock, node);
            }
            game.choose_event_now(node, *option).unwrap();
        }
    }
    unreachable!()
}

/// Takes the `option`th option of the event at `node` and checks the Hero changed exactly as it showed.
fn choose_and_check(game: &mut Game, node: usize, option: usize) -> Outcome {
    let shown = game.event(node).unwrap().options[option].outcome;
    let before = game.run().unwrap();
    let freezes = game.freezes().unwrap();

    game.choose_event_now(node, option).unwrap();

    let after = game.run().unwrap();
    assert_eq!(after.hero.hp as i32 - before.hero.hp as i32, shown.hp);
    let mut items = before.items.clone();
    items.extend(shown.item);
    assert_eq!(after.items, items);
    for c in [
        Consumable::Whetstone,
        Consumable::HealingDraught,
        Consumable::AcidFlask,
    ] {
        let held = |run: &RunView| {
            run.consumables
                .iter()
                .find(|(h, _)| *h == c)
                .map_or(0, |(_, n)| *n as i32)
        };
        let gained = shown.gain.iter().filter(|g| **g == c).count() as i32;
        let spent = i32::from(shown.spend == Some(c));
        assert_eq!(held(&after) - held(&before), gained - spent, "{}", c.name());
    }
    assert_eq!(game.freezes().unwrap(), freezes + shown.freezes);
    shown
}

#[test]
fn smashing_the_shrine_costs_hp_for_a_whetstone() {
    let (mut game, _clock, node) = open_at_events(&[("The humming shrine", 1)]);

    let shown = choose_and_check(&mut game, node, 1);

    assert_eq!(shown.hp, -6);
    assert_eq!(shown.gain, [Consumable::Whetstone]);
}

#[test]
fn an_option_needing_a_consumable_is_unavailable_without_it() {
    let (mut game, _clock, node) = open_at_events(&[("The wandering smith", 0)]);

    let trade = &game.event(node).unwrap().options[0];
    assert_eq!(trade.outcome.spend, Some(Consumable::Whetstone));
    assert!(!trade.available);
    let refused = game.choose_event_now(node, 0);

    assert!(matches!(refused, Err(Error::NoConsumable)));
    assert_eq!(game.run().unwrap().layer, 0);
}

#[test]
fn the_smith_trades_a_whetstone_for_an_iron_sword() {
    let (mut game, _clock, node) =
        open_at_events(&[("The humming shrine", 1), ("The wandering smith", 0)]);

    assert!(game.event(node).unwrap().options[0].available);
    let shown = choose_and_check(&mut game, node, 0);

    assert_eq!(shown.spend, Some(Consumable::Whetstone));
    assert_eq!(shown.item, Some(Item::IronSword));
}

#[test]
fn drinking_from_the_font_shows_only_the_hp_it_can_heal() {
    let (mut game, _clock, node) =
        open_at_events(&[("The frozen pond", 0), ("The humming shrine", 0)]);

    let shown = choose_and_check(&mut game, node, 0);

    assert_eq!(shown.hp, 5);
    assert_eq!(game.run().unwrap().hero.hp, game.run().unwrap().hero.max_hp);
}

/// A Game whose Hero fought its way to an event with an option costing at least the HP it has left.
fn too_hurt_for_an_event() -> (Game, usize) {
    'seeds: for seed in 0.. {
        let (mut game, clock) = open_with_seed("2025-03-03T10:00:00+01:00", seed);
        let map = game.run().unwrap().map;
        for (layer, nodes) in map.iter().enumerate().take(6) {
            clock.set(&format!("2025-03-0{}T10:00:00+01:00", 3 + layer));
            let hp = game.run().unwrap().hero.hp as i32;
            if let Some(node) = nodes.iter().position(|n| *n == NodeKind::Event) {
                let options = game.event(node).unwrap().options;
                if options
                    .iter()
                    .any(|o| o.outcome.hp < 0 && hp <= -o.outcome.hp)
                {
                    return (game, node);
                }
            }
            let Some(fight) = nodes.iter().position(|n| *n == NodeKind::Fight) else {
                continue 'seeds;
            };
            game.choose_fight_now(fight, &[]).unwrap();
            if game.run().unwrap().closed {
                continue 'seeds;
            }
        }
    }
    unreachable!()
}

#[test]
fn an_option_costing_all_the_hp_left_is_unavailable() {
    let (mut game, node) = too_hurt_for_an_event();
    let hp = game.run().unwrap().hero.hp as i32;
    let options = game.event(node).unwrap().options;
    let costly = options
        .iter()
        .position(|o| o.outcome.hp < 0 && hp <= -o.outcome.hp)
        .unwrap();

    assert!(!options[costly].available);
    let refused = game.choose_event_now(node, costly);

    assert!(matches!(refused, Err(Error::NotEnoughHp)));
    assert!(!game.run().unwrap().closed);
}

#[test]
fn chipping_the_ice_costs_hp_for_a_freeze() {
    let (mut game, _clock, node) = open_at_events(&[("The frozen pond", 0)]);

    let shown = choose_and_check(&mut game, node, 0);

    assert_eq!((shown.hp, shown.freezes), (-5, 1));
}

#[test]
fn an_option_giving_a_freeze_is_unavailable_at_the_cap() {
    let (mut game, _clock, node) = open_at_events(&[("The frozen pond", 0)]);
    while game.freezes().unwrap() < balance::FREEZE_CAP {
        while game.run().unwrap().gold < balance::FREEZE_PRICE {
            let habit = game.add_habit("Stretch", Schedule::EveryDay).unwrap();
            game.mark_habit_done(habit, date("2025-03-03")).unwrap();
        }
        game.buy_freeze().unwrap();
    }

    assert!(!game.event(node).unwrap().options[0].available);
    let refused = game.choose_event_now(node, 0);

    assert!(matches!(refused, Err(Error::FreezeCap)));
    assert_eq!(game.freezes().unwrap(), balance::FREEZE_CAP);
}

#[test]
fn the_camp_gives_a_buckler_or_a_satchel_of_consumables() {
    let (mut game, _clock, node) = open_at_events(&[("The abandoned camp", 0)]);
    let shield = choose_and_check(&mut game, node, 0);
    assert_eq!(shield.item, Some(Item::Buckler));

    let (mut game, _clock, node) = open_at_events(&[("The abandoned camp", 0)]);
    let satchel = choose_and_check(&mut game, node, 1);
    assert_eq!(
        satchel.gain,
        [Consumable::HealingDraught, Consumable::AcidFlask]
    );
}

/// A Game whose Hero filled every Item slot on its way to the abandoned camp.
fn full_slots_at_the_camp() -> (Game, usize) {
    'seeds: for seed in 0.. {
        let (mut game, clock) = open_with_seed("2025-03-03T10:00:00+01:00", seed);
        for i in 0..20 {
            let habit = game
                .add_habit(&format!("Habit {i}"), Schedule::EveryDay)
                .unwrap();
            game.mark_habit_done(habit, date("2025-03-03")).unwrap();
        }
        let map = game.run().unwrap().map;
        for (layer, nodes) in map.iter().enumerate().take(6) {
            clock.set(&format!("2025-03-0{}T10:00:00+01:00", 3 + layer));
            let full = game.run().unwrap().items.len() == balance::ITEM_SLOTS;
            let camp = (0..nodes.len()).find(|at| {
                nodes[*at] == NodeKind::Event
                    && game.event(*at).unwrap().name == "The abandoned camp"
            });
            match camp {
                Some(node) if full => return (game, node),
                Some(node) => game.choose_event_now(node, 0).unwrap(),
                None if full => continue 'seeds,
                None => {
                    if let Some(shop) = nodes.iter().position(|n| *n == NodeKind::Shop) {
                        game.choose_node_now(shop).unwrap();
                        let item = game
                            .shop()
                            .unwrap()
                            .iter()
                            .position(|o| matches!(o.goods, Goods::Item(_)))
                            .unwrap();
                        game.buy(item).unwrap();
                    } else if let Some(fight) = nodes.iter().position(|n| *n == NodeKind::Fight) {
                        game.choose_fight_now(fight, &[]).unwrap();
                        if game.pick_reward(0).is_err() {
                            continue 'seeds;
                        }
                    } else {
                        continue 'seeds;
                    }
                }
            }
        }
    }
    unreachable!()
}

#[test]
fn an_option_giving_an_item_is_unavailable_with_every_slot_taken() {
    let (mut game, node) = full_slots_at_the_camp();

    assert!(!game.event(node).unwrap().options[0].available);
    let refused = game.choose_event_now(node, 0);

    assert!(matches!(refused, Err(Error::SlotsFull)));
    assert_eq!(game.run().unwrap().items.len(), balance::ITEM_SLOTS);
}

#[test]
fn walking_on_changes_nothing() {
    for (name, option) in [
        ("The humming shrine", 2),
        ("The wandering smith", 1),
        ("The frozen pond", 1),
    ] {
        let (mut game, _clock, node) = open_at_events(&[(name, 0)]);
        assert_eq!(game.event(node).unwrap().options[option].label, "Walk on");

        let shown = choose_and_check(&mut game, node, option);

        assert_eq!(shown, Outcome::NOTHING);
    }
}

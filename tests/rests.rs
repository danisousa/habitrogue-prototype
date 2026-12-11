mod support;

use habitrogue::{Error, Game, Goods, NodeKind, RestChoice, Schedule};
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

/// A Game standing at a shop in the first layer, with an Item bought, and a rest in each of the next `rests` layers.
fn with_an_item_and_rests(rests: usize) -> (Game, FakeClock, Vec<usize>) {
    let mut route = vec![NodeKind::Shop];
    route.extend(std::iter::repeat_n(NodeKind::Rest, rests));
    let (mut game, clock, nodes) = open_with_route(&route);
    earn(&mut game, 20);
    game.choose_node_now(nodes[0]).unwrap();
    let at = game
        .shop()
        .unwrap()
        .iter()
        .position(|o| matches!(o.goods, Goods::Item(_)))
        .unwrap();
    game.buy(at).unwrap();
    (game, clock, nodes)
}

#[test]
fn a_rest_is_played_by_choosing_to_heal_or_upgrade() {
    let (mut game, _clock, nodes) = open_with_route(&[NodeKind::Rest]);

    assert!(matches!(
        game.choose_node_now(nodes[0]),
        Err(Error::NotPlayable)
    ));
    game.choose_rest_now(nodes[0], RestChoice::Heal).unwrap();

    assert_eq!(game.run().unwrap().layer, 1);
}

#[test]
fn upgrading_turns_an_item_into_its_plus_version() {
    let (mut game, clock, nodes) = with_an_item_and_rests(1);
    let item = game.run().unwrap().items[0];
    clock.set("2025-03-04T10:00:00+01:00");

    game.choose_rest_now(nodes[1], RestChoice::Upgrade(0))
        .unwrap();

    let run = game.run().unwrap();
    assert_eq!(run.items, [item.upgraded().unwrap()]);
    assert_eq!(run.items[0].name(), format!("{}+", item.name()));
}

#[test]
fn an_item_already_plus_cannot_be_upgraded_again() {
    let (mut game, clock, nodes) = with_an_item_and_rests(2);
    clock.set("2025-03-04T10:00:00+01:00");
    game.choose_rest_now(nodes[1], RestChoice::Upgrade(0))
        .unwrap();
    let upgraded = game.run().unwrap().items;
    clock.set("2025-03-05T10:00:00+01:00");

    let refused = game.choose_rest_now(nodes[2], RestChoice::Upgrade(0));

    assert!(matches!(refused, Err(Error::AlreadyUpgraded)));
    let run = game.run().unwrap();
    assert_eq!((run.layer, run.steps), (2, 1));
    assert_eq!(run.items, upgraded);
}

#[test]
fn only_rest_nodes_offer_a_rest() {
    let (mut game, _clock, nodes) = open_with_route(&[NodeKind::Shop]);

    let refused = game.choose_rest_now(nodes[0], RestChoice::Heal);

    assert!(matches!(refused, Err(Error::NotPlayable)));
    assert_eq!(game.run().unwrap().layer, 0);
}

#[test]
fn an_upgrade_stays_on_its_item_as_more_items_arrive() {
    let (mut game, clock, nodes) =
        open_with_route(&[NodeKind::Fight, NodeKind::Rest, NodeKind::Shop]);
    earn(&mut game, 20);
    game.choose_node_now(nodes[0]).unwrap();
    game.pick_reward(0).unwrap();
    clock.set("2025-03-04T10:00:00+01:00");
    game.choose_rest_now(nodes[1], RestChoice::Upgrade(0))
        .unwrap();
    let upgraded = game.run().unwrap().items[0];
    clock.set("2025-03-05T10:00:00+01:00");
    game.choose_node_now(nodes[2]).unwrap();
    let at = game
        .shop()
        .unwrap()
        .iter()
        .position(|o| matches!(o.goods, Goods::Item(_)))
        .unwrap();

    game.buy(at).unwrap();

    let items = game.run().unwrap().items;
    assert_eq!(items.len(), 2);
    assert_eq!(items[0], upgraded);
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

#[test]
fn upgrading_an_item_the_hero_does_not_hold_is_refused() {
    let (mut game, _clock, nodes) = open_with_route(&[NodeKind::Rest]);

    let refused = game.choose_rest_now(nodes[0], RestChoice::Upgrade(0));

    assert!(matches!(refused, Err(Error::AlreadyUpgraded)));
    assert_eq!(game.run().unwrap().layer, 0);
}

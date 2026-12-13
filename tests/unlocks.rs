mod support;

use habitrogue::fight::Item;
use habitrogue::{Error, Game, Goods, NodeKind, Unlock, balance};
use support::{FakeClock, PlayNow, walk};

/// A Game with `seed` whose first Run walked six layers and closed, paying Essence; the clock is on the next Monday.
fn after_a_closed_run(seed: u64) -> Option<(Game, FakeClock)> {
    let (game, clock) = walk(seed, 6)?;
    clock.set("2025-03-10T10:00:00+01:00");
    Some((game, clock))
}

fn any_closed_run() -> (Game, FakeClock) {
    (0..).find_map(after_a_closed_run).unwrap()
}

fn unlock_at(game: &mut Game, unlock: Unlock) -> usize {
    game.unlocks()
        .unwrap()
        .iter()
        .position(|u| u.unlock == unlock)
        .unwrap()
}

fn kind_at(game: &mut Game, kind: NodeKind) -> Option<usize> {
    game.run().unwrap().map[0].iter().position(|n| *n == kind)
}

fn stock(game: &mut Game) -> Vec<Goods> {
    game.shop().unwrap().iter().map(|o| o.goods).collect()
}

#[test]
fn buying_an_unlock_spends_essence_and_owns_it() {
    let (mut game, _clock) = any_closed_run();
    let essence = game.essence().unwrap();
    let unlocks = game.unlocks().unwrap();
    assert!(unlocks.iter().all(|u| !u.owned));
    let cheapest = (0..unlocks.len())
        .min_by_key(|u| unlocks[*u].price)
        .unwrap();

    game.buy_unlock(cheapest).unwrap();

    assert_eq!(game.essence().unwrap(), essence - unlocks[cheapest].price);
    assert!(game.unlocks().unwrap()[cheapest].owned);
}

#[test]
fn an_unlock_costing_more_than_the_essence_held_cannot_be_bought() {
    let (mut game, _clock) = support::open_at("2025-03-05T10:00:00+01:00");

    assert!(matches!(game.buy_unlock(0), Err(Error::NotEnoughEssence)));
    assert!(!game.unlocks().unwrap()[0].owned);
}

#[test]
fn an_owned_unlock_cannot_be_bought_again() {
    let (mut game, _clock) = any_closed_run();
    game.buy_unlock(0).unwrap();
    let essence = game.essence().unwrap();

    assert!(matches!(game.buy_unlock(0), Err(Error::SoldOut)));
    assert_eq!(game.essence().unwrap(), essence);
}

#[cfg(debug_assertions)]
#[test]
fn two_games_on_one_save_cannot_overspend_essence() {
    let clock = support::clock_at("2025-03-05T10:00:00+01:00");
    let mut first = support::open(support::shared_memory("unlock_overspend"), &clock);
    let mut second = support::open(support::shared_memory("unlock_overspend"), &clock);
    first.grant_essence(25).unwrap();
    let pilgrim = unlock_at(&mut first, Unlock::Event("The lost pilgrim"));
    let cache = unlock_at(&mut second, Unlock::Event("The trapper's cache"));

    first.buy_unlock(pilgrim).unwrap();

    assert!(matches!(
        second.buy_unlock(cache),
        Err(Error::NotEnoughEssence)
    ));
    assert_eq!(second.essence().unwrap(), 10);
    assert!(!second.unlocks().unwrap()[cache].owned);
}

/// A seed whose second Run, with `unlock` bought before its first Node, meets a Node of `kind` in its first layer that `shows` the unlocked content.
fn seed_showing(unlock: Unlock, kind: NodeKind, shows: impl Fn(&mut Game, usize) -> bool) -> u64 {
    (0..200)
        .find(|seed| {
            let Some((mut game, _clock)) = after_a_closed_run(*seed) else {
                return false;
            };
            let at = unlock_at(&mut game, unlock);
            game.buy_unlock(at).unwrap();
            kind_at(&mut game, kind).is_some_and(|node| shows(&mut game, node))
        })
        .unwrap()
}

fn sells_spiked_mail(game: &mut Game, shop: usize) -> bool {
    game.choose_node_now(shop).unwrap();
    stock(game).contains(&Goods::Item(Item::SpikedMail))
}

#[test]
fn an_unlocked_item_joins_a_later_runs_shops() {
    let unlock = Unlock::Item(Item::SpikedMail);
    let seed = seed_showing(unlock, NodeKind::Shop, sells_spiked_mail);

    let (mut without, _clock) = after_a_closed_run(seed).unwrap();
    let shop = kind_at(&mut without, NodeKind::Shop).unwrap();

    assert!(!sells_spiked_mail(&mut without, shop));
}

#[test]
fn locked_items_never_reach_a_shop() {
    let locked: Vec<Goods> = balance::UNLOCKS
        .iter()
        .filter_map(|(u, _)| match u {
            Unlock::Item(item) => Some(Goods::Item(*item)),
            _ => None,
        })
        .collect();

    for seed in 0..40 {
        let (mut game, _clock) = support::open_with_seed("2025-03-03T10:00:00+01:00", seed);
        let Some(shop) = kind_at(&mut game, NodeKind::Shop) else {
            continue;
        };
        game.choose_node_now(shop).unwrap();
        assert!(stock(&mut game).iter().all(|g| !locked.contains(g)));
    }
}

#[test]
fn an_unlocked_event_joins_a_later_runs_events() {
    let unlock = Unlock::Event("The lost pilgrim");
    let meets_it = |game: &mut Game, node: usize| game.event(node).unwrap().name == unlock.name();
    let seed = seed_showing(unlock, NodeKind::Event, meets_it);

    let (mut without, _clock) = after_a_closed_run(seed).unwrap();
    let event = kind_at(&mut without, NodeKind::Event).unwrap();

    assert!(!meets_it(&mut without, event));
}

#[test]
fn an_unlock_bought_after_the_runs_first_node_waits_for_the_next_run() {
    let unlock = Unlock::Item(Item::SpikedMail);
    let seed = seed_showing(unlock, NodeKind::Shop, sells_spiked_mail);
    let (mut game, clock) = after_a_closed_run(seed).unwrap();
    let shop = kind_at(&mut game, NodeKind::Shop).unwrap();
    game.choose_node_now(shop).unwrap();
    let seen = stock(&mut game);

    let at = unlock_at(&mut game, unlock);
    game.buy_unlock(at).unwrap();

    assert_eq!(stock(&mut game), seen);
    clock.set("2025-03-17T10:00:00+01:00");
    assert!(sells_spiked_mail(&mut game, shop));
}

#[test]
fn unlocks_persist_across_runs() {
    let (mut game, clock) = any_closed_run();
    game.buy_unlock(0).unwrap();

    clock.set("2025-03-31T10:00:00+01:00");

    assert!(game.unlocks().unwrap()[0].owned);
}

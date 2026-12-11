mod support;

use habitrogue::Schedule;
use habitrogue::balance::{BOSS_ESSENCE, ESSENCE_PER_LAYER, GOLD_PER_ESSENCE};
use support::{PlayNow, date, open_at, walk, walk_to_boss};

#[test]
fn weeks_never_opened_pay_nothing() {
    let (mut game, clock) = open_at("2025-03-05T10:00:00+01:00");
    let read = game.add_habit("Read", Schedule::EveryDay).unwrap();
    game.mark_habit_done(read, date("2025-03-05")).unwrap();
    let gold = game.run().unwrap().gold;

    clock.set("2025-03-27T10:00:00+01:00");
    assert_eq!(game.essence().unwrap(), gold / GOLD_PER_ESSENCE);

    clock.set("2025-03-31T10:00:00+01:00");
    assert_eq!(game.essence().unwrap(), gold / GOLD_PER_ESSENCE);
}

#[test]
fn the_next_run_starts_fresh_but_keeps_freezes_and_essence() {
    let (mut game, clock) = (0..)
        .filter_map(|seed| walk(seed, 6))
        .find_map(|(mut game, clock)| {
            let run = game.run().unwrap();
            let fresh = run.items.is_empty() && run.hero.hp == run.hero.max_hp;
            (!fresh && game.freezes().unwrap() > 0).then_some((game, clock))
        })
        .unwrap();
    let freezes = game.freezes().unwrap();

    clock.set("2025-03-10T04:00:00+01:00");

    let run = game.run().unwrap();
    assert_eq!(run.layer, 0);
    assert_eq!(run.gold, 0);
    assert_eq!(run.hero.hp, run.hero.max_hp);
    assert!(run.items.is_empty());
    assert!(run.consumables.is_empty());
    assert_eq!(game.freezes().unwrap(), freezes);
    assert_eq!(game.essence().unwrap(), 6 * ESSENCE_PER_LAYER);
}

#[test]
fn beating_the_boss_adds_its_bonus_when_the_run_closes() {
    let (mut game, clock) = (0..)
        .filter_map(walk_to_boss)
        .find_map(|(mut game, clock)| {
            let won = game.preview(0, &[]).unwrap().fight.won;
            won.then_some((game, clock))
        })
        .unwrap();
    let gold = game.run().unwrap().gold;
    game.choose_fight_now(0, &[]).unwrap();
    assert_eq!(game.essence().unwrap(), 0);

    clock.set("2025-03-10T04:00:00+01:00");

    assert_eq!(
        game.essence().unwrap(),
        7 * ESSENCE_PER_LAYER + BOSS_ESSENCE + gold / GOLD_PER_ESSENCE
    );
}

#[test]
fn falling_pays_distance_only_at_once_and_nothing_more_on_monday() {
    let (mut game, clock) = (0..)
        .filter_map(walk_to_boss)
        .find_map(|(mut game, clock)| {
            let won = game.preview(0, &[]).unwrap().fight.won;
            (!won).then_some((game, clock))
        })
        .unwrap();
    let read = game.add_habit("Read", Schedule::EveryDay).unwrap();
    game.mark_habit_done(read, date("2025-03-09")).unwrap();
    assert!(game.run().unwrap().gold >= GOLD_PER_ESSENCE);

    game.choose_fight_now(0, &[]).unwrap();

    assert!(game.run().unwrap().closed);
    assert_eq!(game.essence().unwrap(), 7 * ESSENCE_PER_LAYER);
    clock.set("2025-03-10T04:00:00+01:00");
    assert_eq!(game.essence().unwrap(), 7 * ESSENCE_PER_LAYER);
}

#[test]
fn a_run_closed_on_monday_before_the_boss_pays_distance_and_converts_leftover_gold() {
    let (mut game, clock) = (0..).find_map(|seed| walk(seed, 2)).unwrap();
    let read = game.add_habit("Read", Schedule::EveryDay).unwrap();
    for day in ["2025-03-04", "2025-03-05", "2025-03-06"] {
        clock.set(&format!("{day}T10:00:00+01:00"));
        game.mark_habit_done(read, date(day)).unwrap();
    }
    let gold = game.run().unwrap().gold;
    assert_eq!(game.essence().unwrap(), 0);

    clock.set("2025-03-10T04:00:00+01:00");

    assert_eq!(
        game.essence().unwrap(),
        2 * ESSENCE_PER_LAYER + gold / GOLD_PER_ESSENCE
    );
}

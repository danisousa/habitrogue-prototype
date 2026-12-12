mod support;

use std::io::Write;
use std::path::PathBuf;

use habitrogue::{Ability, Error, Game, Goods, NodeKind, RestChoice, Schedule, balance};
use support::{FakeClock, PlayNow, date, open_at, open_with_seed, walk};

/// A Game installed on a Monday whose first layer holds a Node of `kind`, with its position.
fn open_with_first(kind: NodeKind) -> (Game, FakeClock, usize) {
    let (game, clock, at) = open_with_layers(kind, 1);
    (game, clock, at[0])
}

/// A Game installed on a Monday whose first `layers` layers each hold a Node of `kind`, with their positions.
fn open_with_layers(kind: NodeKind, layers: usize) -> (Game, FakeClock, Vec<usize>) {
    for seed in 0.. {
        let (mut game, clock) = open_with_seed("2025-03-03T10:00:00+01:00", seed);
        let at: Vec<usize> = game.run().unwrap().map[..layers]
            .iter()
            .filter_map(|l| l.iter().position(|n| *n == kind))
            .collect();
        if at.len() == layers {
            return (game, clock, at);
        }
    }
    unreachable!()
}

/// Feeds the Pet enough Pi tasks through a throwaway inbox to reach `stage`.
fn grow_pet(game: &mut Game, stage: usize) {
    let path: PathBuf = std::env::temp_dir().join(format!(
        "habitrogue-abilities-{}-{:?}.jsonl",
        std::process::id(),
        std::thread::current().id()
    ));
    let mut file = std::fs::File::create(&path).unwrap();
    for n in 0..balance::STAGE_XP[stage - 1] / balance::XP_PER_PI_TASK {
        writeln!(
            file,
            r#"{{"id":"t{n}","ts":"2025-03-03T09:00:00.000Z","type":"agent_settled","sessionId":"s1","cwd":"/tmp","aborted":false,"isChild":false,"succeededEdits":1,"failedEdits":0}}"#
        )
        .unwrap();
    }
    game.ingest(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
}

#[test]
fn the_ability_picked_at_run_start_comes_with_its_charges() {
    let (mut game, _clock) = open_at("2025-03-03T10:00:00+01:00");

    game.pick_ability(Ability::Scout).unwrap();

    let run = game.run().unwrap();
    assert_eq!(run.ability, Some(Ability::Scout));
    assert_eq!(run.charges, balance::ABILITY_CHARGES);
    assert_eq!(balance::ABILITY_CHARGES, 2);
}

#[test]
fn only_abilities_opened_by_the_pets_stage_can_be_picked() {
    let (mut game, _clock) = open_at("2025-03-03T10:00:00+01:00");

    let locked = game.pick_ability(Ability::Burrow);
    grow_pet(&mut game, 2);
    let opened = game.pick_ability(Ability::Burrow);

    assert!(matches!(locked, Err(Error::AbilityLocked)));
    assert!(opened.is_ok());
    assert_eq!(game.run().unwrap().ability, Some(Ability::Burrow));
}

#[test]
fn the_ability_is_settled_once_the_runs_first_node_is_played() {
    let (mut game, clock) = walk(42, 1).unwrap();

    let late = game.pick_ability(Ability::Scout);
    clock.set("2025-03-10T10:00:00+01:00");
    let next_run = game.pick_ability(Ability::Scout);

    assert!(matches!(late, Err(Error::RunStarted)));
    assert!(next_run.is_ok());
}

#[test]
fn scout_skips_a_fight_without_touching_the_hero() {
    let (mut game, _clock, fight) = open_with_first(NodeKind::Fight);
    game.pick_ability(Ability::Scout).unwrap();
    let before = game.run().unwrap();

    game.scout(before.node(fight)).unwrap();

    let after = game.run().unwrap();
    assert_eq!((after.layer, after.steps, after.charges), (1, 0, 1));
    assert_eq!(
        (after.hero.hp, after.hero.atk, after.hero.def),
        (before.hero.hp, before.hero.atk, before.hero.def)
    );
    assert!(matches!(game.rewards(), Err(Error::NoReward)));
}

#[test]
fn scout_needs_to_be_the_picked_ability() {
    let (mut game, _clock, fight) = open_with_first(NodeKind::Fight);
    let at = game.run().unwrap().node(fight);

    let unpicked = game.scout(at);

    assert!(matches!(unpicked, Err(Error::NotPicked)));
    assert_eq!(game.run().unwrap().layer, 0);
}

#[test]
fn scout_only_skips_fights() {
    let (mut game, _clock, rest) = open_with_first(NodeKind::Rest);
    game.pick_ability(Ability::Scout).unwrap();
    let at = game.run().unwrap().node(rest);

    assert!(matches!(game.scout(at), Err(Error::NotPlayable)));
    assert_eq!(game.run().unwrap().charges, 2);
}

#[test]
fn burrow_turns_a_node_of_the_next_layer_into_a_rest_without_a_step() {
    let (mut game, _clock, fight) = open_with_first(NodeKind::Fight);
    grow_pet(&mut game, 2);
    game.pick_ability(Ability::Burrow).unwrap();
    let at = game.run().unwrap().node(fight);

    game.burrow(at).unwrap();

    let run = game.run().unwrap();
    assert_eq!(run.map[0][fight], NodeKind::Rest);
    assert_eq!((run.layer, run.steps, run.charges), (0, 1, 1));
    game.choose_rest_now(fight, RestChoice::Heal).unwrap();
    assert_eq!(game.run().unwrap().layer, 1);
}

#[test]
fn the_ability_is_settled_once_a_charge_is_spent() {
    let (mut game, _clock, fight) = open_with_first(NodeKind::Fight);
    grow_pet(&mut game, 2);
    game.pick_ability(Ability::Burrow).unwrap();
    let at = game.run().unwrap().node(fight);
    game.burrow(at).unwrap();

    let swap = game.pick_ability(Ability::Scout);

    assert!(matches!(swap, Err(Error::RunStarted)));
    assert_eq!(game.run().unwrap().ability, Some(Ability::Burrow));
}

#[test]
fn burrow_cannot_turn_a_rest() {
    let (mut game, _clock, rest) = open_with_first(NodeKind::Rest);
    grow_pet(&mut game, 2);
    game.pick_ability(Ability::Burrow).unwrap();
    let at = game.run().unwrap().node(rest);

    assert!(matches!(game.burrow(at), Err(Error::NotPlayable)));
    assert_eq!(game.run().unwrap().charges, 2);
}

/// A Game standing at a shop in the first layer with Haggle picked and enough Gold for any offer.
fn at_a_shop_with_haggle() -> Game {
    let (mut game, _clock, shop) = open_with_first(NodeKind::Shop);
    grow_pet(&mut game, 3);
    game.pick_ability(Ability::Haggle).unwrap();
    for i in 0..10 {
        let habit = game
            .add_habit(&format!("Habit {i}"), Schedule::EveryDay)
            .unwrap();
        game.mark_habit_done(habit, date("2025-03-03")).unwrap();
    }
    game.choose_node_now(shop).unwrap();
    game
}

#[test]
fn haggle_rerolls_the_shop_with_nothing_sold() {
    let mut game = at_a_shop_with_haggle();
    let before: Vec<Goods> = game.shop().unwrap().iter().map(|o| o.goods).collect();
    game.buy(0).unwrap();
    let held = game.run().unwrap();

    game.haggle().unwrap();

    let after = game.shop().unwrap();
    let goods: Vec<Goods> = after.iter().map(|o| o.goods).collect();
    assert_ne!(goods, before);
    assert!(after.iter().all(|o| !o.sold));
    let run = game.run().unwrap();
    assert_eq!((run.items, run.consumables), (held.items, held.consumables));
    assert_eq!((run.steps, run.charges), (0, 1));
}

#[test]
fn haggle_needs_a_shop() {
    let (mut game, _clock) = open_at("2025-03-03T10:00:00+01:00");
    grow_pet(&mut game, 3);
    game.pick_ability(Ability::Haggle).unwrap();

    assert!(matches!(game.haggle(), Err(Error::NotAtShop)));
}

#[test]
fn charges_run_out_after_two_uses_and_come_back_with_the_next_run() {
    let (mut game, clock, fights) = open_with_layers(NodeKind::Fight, 3);
    game.pick_ability(Ability::Scout).unwrap();
    for (day, fight) in fights[..2].iter().enumerate() {
        clock.set(&format!("2025-03-0{}T10:00:00+01:00", 3 + day));
        let at = game.run().unwrap().node(*fight);
        game.scout(at).unwrap();
    }
    clock.set("2025-03-05T10:00:00+01:00");

    let third = game.run().unwrap().node(fights[2]);
    let exhausted = game.scout(third);
    clock.set("2025-03-10T10:00:00+01:00");
    game.pick_ability(Ability::Scout).unwrap();

    assert!(matches!(exhausted, Err(Error::NoCharge)));
    assert_eq!(game.run().unwrap().charges, 2);
}

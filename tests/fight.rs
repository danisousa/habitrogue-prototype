use habitrogue::balance::THORNS_DAMAGE;
use habitrogue::fight::{Enemy, Fighter, Trait, resolve};

fn hero(hp: u32, atk: u32, def: u32) -> Fighter {
    Fighter { hp, atk, def }
}

fn enemy(hp: u32, atk: u32, def: u32, traits: &[Trait]) -> Enemy {
    Enemy {
        name: "Test dummy",
        stats: Fighter { hp, atk, def },
        traits: traits.to_vec(),
    }
}

fn strikers(fight: &habitrogue::fight::Fight) -> Vec<bool> {
    fight.hits.iter().map(|h| h.by_hero).collect()
}

#[test]
fn the_hero_strikes_first_and_hits_alternate() {
    let fight = resolve(&hero(30, 5, 0), &enemy(12, 3, 1, &[]));

    assert_eq!(strikers(&fight), [true, false, true, false, true]);
    assert!(fight.won);
    assert_eq!(fight.turns, 3);
    assert_eq!(fight.hero_hp, 24);
}

#[test]
fn a_hit_against_higher_def_still_deals_one() {
    let fight = resolve(&hero(30, 2, 0), &enemy(2, 1, 9, &[]));

    assert_eq!(fight.hits[0].damage, 1);
    assert_eq!(fight.hits[1].damage, 1);
    assert!(fight.won);
}

#[test]
fn the_hero_loses_when_its_hp_reaches_zero() {
    let fight = resolve(&hero(5, 1, 0), &enemy(50, 5, 0, &[]));

    assert!(!fight.won);
    assert_eq!(fight.hero_hp, 0);
    assert_eq!(strikers(&fight), [true, false]);
}

#[test]
fn a_fast_enemy_strikes_first() {
    let fight = resolve(&hero(30, 5, 0), &enemy(12, 3, 1, &[Trait::Fast]));

    assert_eq!(strikers(&fight), [false, true, false, true, false, true]);
    assert_eq!(fight.hero_hp, 21);
}

#[test]
fn an_armoured_enemy_ignores_the_heros_first_hit() {
    let fight = resolve(&hero(30, 5, 0), &enemy(12, 3, 1, &[Trait::Armoured]));

    assert_eq!(fight.hits[0].damage, 0);
    assert_eq!(fight.hits[0].enemy_hp, 12);
    assert_eq!(fight.hits[2].damage, 4);
    assert_eq!(fight.turns, 4);
    assert_eq!(fight.hero_hp, 21);
}

#[test]
fn thorns_hurt_the_hero_for_every_hit_it_lands() {
    let fight = resolve(&hero(30, 5, 0), &enemy(12, 3, 1, &[Trait::Thorns]));

    assert_eq!(fight.hits[0].thorns, THORNS_DAMAGE);
    assert_eq!(fight.hits[0].hero_hp, 30 - THORNS_DAMAGE);
    assert_eq!(fight.hero_hp, 30 - 6 - 3 * THORNS_DAMAGE);
}

#[test]
fn a_hit_blocked_by_armour_draws_no_thorns() {
    let fight = resolve(
        &hero(30, 5, 0),
        &enemy(12, 3, 1, &[Trait::Armoured, Trait::Thorns]),
    );

    assert_eq!(fight.hits[0].thorns, 0);
    assert_eq!(fight.hits[0].hero_hp, 30);
}

#[test]
fn falling_to_thorns_on_the_killing_hit_is_a_defeat() {
    let fight = resolve(
        &hero(THORNS_DAMAGE, 5, 0),
        &enemy(5, 1, 0, &[Trait::Thorns]),
    );

    assert_eq!(fight.hits.len(), 1);
    assert_eq!(fight.hits[0].enemy_hp, 0);
    assert!(!fight.won);
    assert_eq!(fight.hero_hp, 0);
}

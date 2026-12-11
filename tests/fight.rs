use habitrogue::balance::{
    BUCKLER_DEF, BUCKLER_PLUS_DEF, HEALING_DRAUGHT_HP, HERO_HP, HUNTERS_CHARM_PLUS_ATK,
    IRON_SWORD_ATK, IRON_SWORD_PLUS_ATK, SPIKED_MAIL_DAMAGE, SPIKED_MAIL_PLUS_DAMAGE,
    SWIFT_BOOTS_PLUS_ATK, THICK_GLOVES_PLUS_DEF, THORNS_DAMAGE, WHETSTONE_ATK,
};
use habitrogue::fight::{Consumable, Enemy, Fighter, Item, Trait, resolve};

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
    let fight = resolve(&hero(30, 5, 0), &enemy(12, 3, 1, &[]), &[], &[]);

    assert_eq!(strikers(&fight), [true, false, true, false, true]);
    assert!(fight.won);
    assert_eq!(fight.turns, 3);
    assert_eq!(fight.hero_hp, 24);
}

#[test]
fn a_hit_against_higher_def_still_deals_one() {
    let fight = resolve(&hero(30, 2, 0), &enemy(2, 1, 9, &[]), &[], &[]);

    assert_eq!(fight.hits[0].damage, 1);
    assert_eq!(fight.hits[1].damage, 1);
    assert!(fight.won);
}

#[test]
fn the_hero_loses_when_its_hp_reaches_zero() {
    let fight = resolve(&hero(5, 1, 0), &enemy(50, 5, 0, &[]), &[], &[]);

    assert!(!fight.won);
    assert_eq!(fight.hero_hp, 0);
    assert_eq!(strikers(&fight), [true, false]);
}

#[test]
fn a_fast_enemy_strikes_first() {
    let fight = resolve(&hero(30, 5, 0), &enemy(12, 3, 1, &[Trait::Fast]), &[], &[]);

    assert_eq!(strikers(&fight), [false, true, false, true, false, true]);
    assert_eq!(fight.hero_hp, 21);
}

#[test]
fn an_armoured_enemy_ignores_the_heros_first_hit() {
    let fight = resolve(
        &hero(30, 5, 0),
        &enemy(12, 3, 1, &[Trait::Armoured]),
        &[],
        &[],
    );

    assert_eq!(fight.hits[0].damage, 0);
    assert_eq!(fight.hits[0].enemy_hp, 12);
    assert_eq!(fight.hits[2].damage, 4);
    assert_eq!(fight.turns, 4);
    assert_eq!(fight.hero_hp, 21);
}

#[test]
fn thorns_hurt_the_hero_for_every_hit_it_lands() {
    let fight = resolve(
        &hero(30, 5, 0),
        &enemy(12, 3, 1, &[Trait::Thorns]),
        &[],
        &[],
    );

    assert_eq!(fight.hits[0].thorns, THORNS_DAMAGE);
    assert_eq!(fight.hits[0].hero_hp, 30 - THORNS_DAMAGE);
    assert_eq!(fight.hero_hp, 30 - 6 - 3 * THORNS_DAMAGE);
}

#[test]
fn a_hit_blocked_by_armour_draws_no_thorns() {
    let fight = resolve(
        &hero(30, 5, 0),
        &enemy(12, 3, 1, &[Trait::Armoured, Trait::Thorns]),
        &[],
        &[],
    );

    assert_eq!(fight.hits[0].thorns, 0);
    assert_eq!(fight.hits[0].hero_hp, 30);
}

#[test]
fn falling_to_thorns_on_the_killing_hit_is_a_defeat() {
    let fight = resolve(
        &hero(THORNS_DAMAGE, 5, 0),
        &enemy(5, 1, 0, &[Trait::Thorns]),
        &[],
        &[],
    );

    assert_eq!(fight.hits.len(), 1);
    assert_eq!(fight.hits[0].enemy_hp, 0);
    assert!(!fight.won);
    assert_eq!(fight.hero_hp, 0);
}

#[test]
fn swift_boots_let_the_hero_strike_a_fast_enemy_first() {
    let fight = resolve(
        &hero(30, 5, 0),
        &enemy(12, 3, 1, &[Trait::Fast]),
        &[Item::SwiftBoots],
        &[],
    );

    assert_eq!(strikers(&fight), [true, false, true, false, true]);
    assert_eq!(fight.hero_hp, 24);
}

#[test]
fn thick_gloves_turn_thorns_away() {
    let fight = resolve(
        &hero(30, 5, 0),
        &enemy(12, 3, 1, &[Trait::Thorns]),
        &[Item::ThickGloves],
        &[],
    );

    assert!(fight.hits.iter().all(|h| h.thorns == 0));
    assert_eq!(fight.hero_hp, 24);
}

#[test]
fn an_acid_flask_strips_an_armoured_enemys_armour() {
    let fight = resolve(
        &hero(30, 5, 0),
        &enemy(12, 3, 1, &[Trait::Armoured]),
        &[],
        &[Consumable::AcidFlask],
    );

    assert_eq!(fight.hits[0].damage, 4);
    assert_eq!(fight.turns, 3);
    assert_eq!(fight.hero_hp, 24);
}

#[test]
fn an_iron_sword_adds_to_the_heros_atk() {
    let fight = resolve(
        &hero(30, 5, 0),
        &enemy(50, 3, 1, &[]),
        &[Item::IronSword],
        &[],
    );

    assert_eq!(fight.hits[0].damage, 5 + IRON_SWORD_ATK - 1);
}

#[test]
fn a_buckler_adds_to_the_heros_def() {
    let fight = resolve(
        &hero(30, 5, 0),
        &enemy(50, 9, 1, &[]),
        &[Item::Buckler],
        &[],
    );

    assert_eq!(fight.hits[1].damage, 9 - BUCKLER_DEF);
}

#[test]
fn a_whetstone_sharpens_the_heros_hits_for_one_fight() {
    let fight = resolve(
        &hero(30, 5, 0),
        &enemy(50, 3, 1, &[]),
        &[],
        &[Consumable::Whetstone],
    );

    assert_eq!(fight.hits[0].damage, 5 + WHETSTONE_ATK - 1);
}

#[test]
fn a_healing_draught_heals_before_the_fight_up_to_max_hp() {
    let one_hit = enemy(1, 1, 0, &[]);

    let hurt = resolve(
        &hero(10, 5, 0),
        &one_hit,
        &[],
        &[Consumable::HealingDraught],
    );
    let full = resolve(
        &hero(HERO_HP, 5, 0),
        &one_hit,
        &[],
        &[Consumable::HealingDraught],
    );

    assert_eq!(hurt.hero_hp, (10 + HEALING_DRAUGHT_HP).min(HERO_HP));
    assert_eq!(full.hero_hp, HERO_HP);
}

#[test]
fn an_iron_sword_plus_adds_more_atk() {
    let fight = resolve(
        &hero(30, 5, 0),
        &enemy(50, 3, 1, &[]),
        &[Item::IronSwordPlus],
        &[],
    );

    assert_eq!(fight.hits[0].damage, 5 + IRON_SWORD_PLUS_ATK - 1);
}

#[test]
fn a_buckler_plus_adds_more_def() {
    let fight = resolve(
        &hero(30, 5, 0),
        &enemy(50, 6, 0, &[]),
        &[Item::BucklerPlus],
        &[],
    );

    assert_eq!(fight.hits[1].damage, 6 - BUCKLER_PLUS_DEF);
}

#[test]
fn swift_boots_plus_strike_a_fast_enemy_first_with_more_atk() {
    let fight = resolve(
        &hero(30, 5, 0),
        &enemy(50, 3, 1, &[Trait::Fast]),
        &[Item::SwiftBootsPlus],
        &[],
    );

    assert!(fight.hits[0].by_hero);
    assert_eq!(fight.hits[0].damage, 5 + SWIFT_BOOTS_PLUS_ATK - 1);
}

#[test]
fn thick_gloves_plus_turn_thorns_away_with_more_def() {
    let fight = resolve(
        &hero(30, 5, 0),
        &enemy(50, 6, 1, &[Trait::Thorns]),
        &[Item::ThickGlovesPlus],
        &[],
    );

    assert!(fight.hits.iter().all(|h| h.thorns == 0));
    assert_eq!(fight.hits[1].damage, 6 - THICK_GLOVES_PLUS_DEF);
}

#[test]
fn spiked_mail_deals_damage_back_for_every_hit_taken() {
    let fight = resolve(
        &hero(30, 5, 0),
        &enemy(50, 3, 1, &[]),
        &[Item::SpikedMail],
        &[],
    );

    assert_eq!(fight.hits[1].spikes, SPIKED_MAIL_DAMAGE);
    assert_eq!(fight.hits[1].enemy_hp, 50 - 4 - SPIKED_MAIL_DAMAGE);
    assert_eq!(fight.hits[1].hero_hp, 27);
}

#[test]
fn an_enemy_felled_by_spikes_loses_the_fight() {
    let fight = resolve(
        &hero(30, 5, 0),
        &enemy(1, 3, 0, &[Trait::Fast]),
        &[Item::SpikedMail],
        &[],
    );

    assert_eq!(fight.hits.len(), 1);
    assert!(fight.won);
    assert_eq!(fight.hero_hp, 27);
}

#[test]
fn spiked_mail_plus_deals_more_damage_back() {
    let fight = resolve(
        &hero(30, 5, 0),
        &enemy(50, 3, 1, &[]),
        &[Item::SpikedMailPlus],
        &[],
    );

    assert_eq!(fight.hits[1].spikes, SPIKED_MAIL_PLUS_DAMAGE);
}

#[test]
fn a_hunters_charm_pierces_an_armoured_enemys_first_hit() {
    let fight = resolve(
        &hero(30, 5, 0),
        &enemy(12, 3, 1, &[Trait::Armoured]),
        &[Item::HuntersCharm],
        &[],
    );

    assert_eq!(fight.hits[0].damage, 4);
    assert_eq!(fight.turns, 3);
}

#[test]
fn a_hunters_charm_plus_pierces_armour_with_more_atk() {
    let fight = resolve(
        &hero(30, 5, 0),
        &enemy(50, 3, 1, &[Trait::Armoured]),
        &[Item::HuntersCharmPlus],
        &[],
    );

    assert_eq!(fight.hits[0].damage, 5 + HUNTERS_CHARM_PLUS_ATK - 1);
}

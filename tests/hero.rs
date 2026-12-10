mod support;

use habitrogue::balance::{HERO_ATK, HERO_DEF, HERO_HP};
use support::open_at;

#[test]
fn the_hero_starts_each_run_at_full_base_stats() {
    let (mut game, _clock) = open_at("2025-03-05T10:00:00+01:00");

    let hero = game.run().unwrap().hero;
    assert_eq!(hero.hp, HERO_HP);
    assert_eq!(hero.max_hp, HERO_HP);
    assert_eq!(hero.atk, HERO_ATK);
    assert_eq!(hero.def, HERO_DEF);
}

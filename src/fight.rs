//! Fight resolver: the pure, deterministic hit-by-hit outcome of a fight, which the Preview and the commit both read.

use crate::balance;

/// A rule an enemy fights by, visible before the fight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trait {
    /// The enemy strikes first.
    Fast,
    /// The Hero's first hit does nothing.
    Armoured,
    /// The Hero takes [`balance::THORNS_DAMAGE`] for every hit it lands.
    Thorns,
}

/// The stats one side of a fight starts with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fighter {
    pub hp: u32,
    pub atk: u32,
    pub def: u32,
}

/// The opponent in a fight Node: its stats and Traits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Enemy {
    pub name: &'static str,
    pub stats: Fighter,
    pub traits: Vec<Trait>,
}

/// One hit of a fight and both sides' HP after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hit {
    /// Whether the Hero struck, rather than the enemy.
    pub by_hero: bool,
    pub damage: u32,
    /// HP the Hero lost to [`Trait::Thorns`] on this hit.
    pub thorns: u32,
    pub hero_hp: u32,
    pub enemy_hp: u32,
}

/// The full outcome of a fight.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fight {
    /// Every hit in order, the last one ending the fight.
    pub hits: Vec<Hit>,
    /// Whether the enemy fell while the Hero still stands.
    pub won: bool,
    /// The Hero's hits, counting blocked ones.
    pub turns: u32,
    /// The Hero's HP when the fight ends.
    pub hero_hp: u32,
}

/// Resolves a fight: alternating hits, the Hero first unless the enemy is [`Trait::Fast`], each dealing ATK − DEF with a minimum of 1.
pub fn resolve(hero: &Fighter, enemy: &Enemy) -> Fight {
    let (mut hero_hp, mut enemy_hp) = (hero.hp, enemy.stats.hp);
    let mut by_hero = !enemy.traits.contains(&Trait::Fast);
    let mut armour = enemy.traits.contains(&Trait::Armoured);
    let mut hits = vec![];
    while hero_hp > 0 && enemy_hp > 0 {
        let mut thorns = 0;
        let damage = if by_hero {
            let damage = if armour {
                armour = false;
                0
            } else {
                damage(hero.atk, enemy.stats.def)
            };
            enemy_hp = enemy_hp.saturating_sub(damage);
            if damage > 0 && enemy.traits.contains(&Trait::Thorns) {
                thorns = balance::THORNS_DAMAGE.min(hero_hp);
                hero_hp -= thorns;
            }
            damage
        } else {
            let damage = damage(enemy.stats.atk, hero.def);
            hero_hp = hero_hp.saturating_sub(damage);
            damage
        };
        hits.push(Hit {
            by_hero,
            damage,
            thorns,
            hero_hp,
            enemy_hp,
        });
        by_hero = !by_hero;
    }
    Fight {
        turns: hits.iter().filter(|h| h.by_hero).count() as u32,
        won: hero_hp > 0,
        hero_hp,
        hits,
    }
}

fn damage(atk: u32, def: u32) -> u32 {
    atk.saturating_sub(def).max(1)
}

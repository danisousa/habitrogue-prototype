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

/// A passive effect the Hero carries in a slot for the rest of the Run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    /// Adds [`balance::IRON_SWORD_ATK`] to the Hero's ATK.
    IronSword,
    /// Adds [`balance::BUCKLER_DEF`] to the Hero's DEF.
    Buckler,
    /// The Hero strikes first even against [`Trait::Fast`].
    SwiftBoots,
    /// The Hero takes no [`Trait::Thorns`] damage.
    ThickGloves,
    /// Adds [`balance::IRON_SWORD_PLUS_ATK`] to the Hero's ATK.
    IronSwordPlus,
    /// Adds [`balance::BUCKLER_PLUS_DEF`] to the Hero's DEF.
    BucklerPlus,
    /// Like [`Item::SwiftBoots`], and adds [`balance::SWIFT_BOOTS_PLUS_ATK`] to the Hero's ATK.
    SwiftBootsPlus,
    /// Like [`Item::ThickGloves`], and adds [`balance::THICK_GLOVES_PLUS_DEF`] to the Hero's DEF.
    ThickGlovesPlus,
    /// Every enemy hit that lands deals [`balance::SPIKED_MAIL_DAMAGE`] back to the enemy.
    SpikedMail,
    /// The Hero's first hit is not cancelled by [`Trait::Armoured`].
    HuntersCharm,
    /// Like [`Item::SpikedMail`], dealing [`balance::SPIKED_MAIL_PLUS_DAMAGE`] back instead.
    SpikedMailPlus,
    /// Like [`Item::HuntersCharm`], and adds [`balance::HUNTERS_CHARM_PLUS_ATK`] to the Hero's ATK.
    HuntersCharmPlus,
}

impl Item {
    /// The Item's name as the player reads it.
    pub fn name(self) -> &'static str {
        match self {
            Item::IronSword => "Iron sword",
            Item::Buckler => "Buckler",
            Item::SwiftBoots => "Swift boots",
            Item::ThickGloves => "Thick gloves",
            Item::IronSwordPlus => "Iron sword+",
            Item::BucklerPlus => "Buckler+",
            Item::SwiftBootsPlus => "Swift boots+",
            Item::ThickGlovesPlus => "Thick gloves+",
            Item::SpikedMail => "Spiked mail",
            Item::HuntersCharm => "Hunter's charm",
            Item::SpikedMailPlus => "Spiked mail+",
            Item::HuntersCharmPlus => "Hunter's charm+",
        }
    }

    /// The Item's "+" version, or `None` if it is already one.
    pub fn upgraded(self) -> Option<Item> {
        match self {
            Item::IronSword => Some(Item::IronSwordPlus),
            Item::Buckler => Some(Item::BucklerPlus),
            Item::SwiftBoots => Some(Item::SwiftBootsPlus),
            Item::ThickGloves => Some(Item::ThickGlovesPlus),
            Item::SpikedMail => Some(Item::SpikedMailPlus),
            Item::HuntersCharm => Some(Item::HuntersCharmPlus),
            _ => None,
        }
    }
}

/// A single-use effect the Hero spends on one fight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Consumable {
    /// Adds [`balance::WHETSTONE_ATK`] to the Hero's ATK for the fight.
    Whetstone,
    /// Heals [`balance::HEALING_DRAUGHT_HP`] before the fight, up to the Hero's maximum.
    HealingDraught,
    /// Cancels [`Trait::Armoured`].
    AcidFlask,
}

impl Consumable {
    /// The Consumable's name as the player reads it.
    pub fn name(self) -> &'static str {
        match self {
            Consumable::Whetstone => "Whetstone",
            Consumable::HealingDraught => "Healing draught",
            Consumable::AcidFlask => "Acid flask",
        }
    }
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
    /// HP the enemy lost to [`Item::SpikedMail`] on this hit.
    pub spikes: u32,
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

/// The Hero's stats with the passive effects of its `items`.
pub fn equip(hero: &Fighter, items: &[Item]) -> Fighter {
    let count = |item| items.iter().filter(|i| **i == item).count() as u32;
    Fighter {
        hp: hero.hp,
        atk: hero.atk
            + balance::IRON_SWORD_ATK * count(Item::IronSword)
            + balance::IRON_SWORD_PLUS_ATK * count(Item::IronSwordPlus)
            + balance::SWIFT_BOOTS_PLUS_ATK * count(Item::SwiftBootsPlus)
            + balance::HUNTERS_CHARM_PLUS_ATK * count(Item::HuntersCharmPlus),
        def: hero.def
            + balance::BUCKLER_DEF * count(Item::Buckler)
            + balance::BUCKLER_PLUS_DEF * count(Item::BucklerPlus)
            + balance::THICK_GLOVES_PLUS_DEF * count(Item::ThickGlovesPlus),
    }
}

fn carries(items: &[Item], item: Item) -> bool {
    items
        .iter()
        .any(|i| *i == item || Some(*i) == item.upgraded())
}

/// Resolves a fight with the Hero's `items` and the `consumables` spent on it: alternating hits, the Hero first unless the enemy is [`Trait::Fast`], each dealing ATK − DEF with a minimum of 1.
pub fn resolve(hero: &Fighter, enemy: &Enemy, items: &[Item], consumables: &[Consumable]) -> Fight {
    let mut hero = equip(hero, items);
    if consumables.contains(&Consumable::Whetstone) {
        hero.atk += balance::WHETSTONE_ATK;
    }
    if consumables.contains(&Consumable::HealingDraught) {
        hero.hp = (hero.hp + balance::HEALING_DRAUGHT_HP).min(balance::HERO_HP);
    }
    let thorny = enemy.traits.contains(&Trait::Thorns) && !carries(items, Item::ThickGloves);
    let (mut hero_hp, mut enemy_hp) = (hero.hp, enemy.stats.hp);
    let mut by_hero = !enemy.traits.contains(&Trait::Fast) || carries(items, Item::SwiftBoots);
    let mut armour = enemy.traits.contains(&Trait::Armoured)
        && !consumables.contains(&Consumable::AcidFlask)
        && !carries(items, Item::HuntersCharm);
    let spiked = if items.contains(&Item::SpikedMailPlus) {
        balance::SPIKED_MAIL_PLUS_DAMAGE
    } else if items.contains(&Item::SpikedMail) {
        balance::SPIKED_MAIL_DAMAGE
    } else {
        0
    };
    let mut hits = vec![];
    while hero_hp > 0 && enemy_hp > 0 {
        let (mut thorns, mut spikes) = (0, 0);
        let damage = if by_hero {
            let damage = if armour {
                armour = false;
                0
            } else {
                damage(hero.atk, enemy.stats.def)
            };
            enemy_hp = enemy_hp.saturating_sub(damage);
            if damage > 0 && thorny {
                thorns = balance::THORNS_DAMAGE.min(hero_hp);
                hero_hp -= thorns;
            }
            damage
        } else {
            let damage = damage(enemy.stats.atk, hero.def);
            hero_hp = hero_hp.saturating_sub(damage);
            spikes = spiked.min(enemy_hp);
            enemy_hp -= spikes;
            damage
        };
        hits.push(Hit {
            by_hero,
            damage,
            thorns,
            spikes,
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

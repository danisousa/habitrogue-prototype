//! Balance: every tunable number of the game, in one place.

use crate::fight::{Consumable, Item, Trait};
use crate::{Ability, NodeKind, Outcome, QuestSize, Tint, Unlock};

/// Gold a Habit completion pays at Streak 0.
pub const HABIT_BASE_GOLD: u32 = 10;
/// Percent of [`HABIT_BASE_GOLD`] added per Streak period.
pub const STREAK_BONUS_PERCENT: u32 = 10;
/// The Streak from which the multiplier stops growing.
pub const STREAK_BONUS_CAP: u32 = 10;
/// Gold a matured Quest pays by size, kept below a Habit at full Streak so Habits stay the main Gold source.
pub const QUEST_GOLD: [(QuestSize, u32); 3] =
    [(QuestSize::S, 5), (QuestSize::M, 10), (QuestSize::L, 16)];
/// Gold added to a matured Quest completed by its due date.
pub const QUEST_DUE_BONUS: u32 = 4;
/// Gold a Freeze costs.
pub const FREEZE_PRICE: u32 = 60;
/// The most Freezes the player can hold through buying or rewards.
pub const FREEZE_CAP: u32 = 3;
/// Essence a closing Run pays per layer passed.
pub const ESSENCE_PER_LAYER: u32 = 5;
/// Essence added when the Boss was beaten.
pub const BOSS_ESSENCE: u32 = 20;
/// Gold left at Run close that converts to one Essence.
pub const GOLD_PER_ESSENCE: u32 = 10;
/// XP the Pet earns per Pi task.
pub const XP_PER_PI_TASK: u32 = 10;
/// The XP at which each Stage starts, Stage 1 first.
pub const STAGE_XP: [u32; 5] = [0, 100, 300, 600, 1000];
/// The Pet's name.
pub const PET_NAME: &str = "Moss";
/// The Ability each Stage opens, Stage 1 first; later Stages open none yet.
pub const ABILITIES: [Ability; 3] = [Ability::Scout, Ability::Burrow, Ability::Haggle];
/// The Tint the Pet wears until another is picked, always owned and never an Unlock.
pub const DEFAULT_TINT: Tint = Tint::Fern;
/// Uses of the picked Ability each Run.
pub const ABILITY_CHARGES: u32 = 2;
/// The most Steps the player can bank.
pub const STEP_CAP: u32 = 3;
/// The Hero's base and maximum HP.
pub const HERO_HP: u32 = 30;
/// The Hero's base ATK.
pub const HERO_ATK: u32 = 6;
/// The Hero's base DEF.
pub const HERO_DEF: u32 = 2;
/// HP a rest Node heals, up to the Hero's maximum.
pub const REST_HEAL: u32 = 15;
/// HP the Hero loses for each hit it lands on an enemy with Thorns.
pub const THORNS_DAMAGE: u32 = 1;
/// The most Items the Hero can carry.
pub const ITEM_SLOTS: usize = 3;
/// ATK an Iron sword adds.
pub const IRON_SWORD_ATK: u32 = 2;
/// DEF a Buckler adds.
pub const BUCKLER_DEF: u32 = 1;
/// ATK an Iron sword+ adds.
pub const IRON_SWORD_PLUS_ATK: u32 = 4;
/// DEF a Buckler+ adds.
pub const BUCKLER_PLUS_DEF: u32 = 2;
/// ATK Swift boots+ add on top of striking first.
pub const SWIFT_BOOTS_PLUS_ATK: u32 = 1;
/// DEF Thick gloves+ add on top of blocking Thorns.
pub const THICK_GLOVES_PLUS_DEF: u32 = 1;
/// Damage Spiked mail deals back for each enemy hit that lands.
pub const SPIKED_MAIL_DAMAGE: u32 = 1;
/// Damage Spiked mail+ deals back for each enemy hit that lands.
pub const SPIKED_MAIL_PLUS_DAMAGE: u32 = 2;
/// ATK a Hunter's charm+ adds on top of piercing Armoured.
pub const HUNTERS_CHARM_PLUS_ATK: u32 = 1;
/// ATK a Whetstone adds for one fight.
pub const WHETSTONE_ATK: u32 = 3;
/// HP a Healing draught heals before a fight.
pub const HEALING_DRAUGHT_HP: u32 = 10;
/// Every Item a shop can stock, with its price in Gold; those in [`UNLOCKS`] only once owned.
pub const ITEMS: [(Item, u32); 6] = [
    (Item::IronSword, 50),
    (Item::Buckler, 40),
    (Item::SwiftBoots, 35),
    (Item::ThickGloves, 35),
    (Item::SpikedMail, 40),
    (Item::HuntersCharm, 35),
];
/// Every Unlock with its price in Essence.
pub const UNLOCKS: [(Unlock, u32); 8] = [
    (Unlock::Item(Item::SpikedMail), 25),
    (Unlock::Item(Item::HuntersCharm), 25),
    (Unlock::Event("The lost pilgrim"), 15),
    (Unlock::Event("The trapper's cache"), 15),
    (Unlock::Node(NodeKind::Elite), 30),
    (Unlock::Tint(Tint::Frost), 10),
    (Unlock::Tint(Tint::Ember), 10),
    (Unlock::Tint(Tint::Dusk), 10),
];
/// Every Consumable a shop can stock, with its price in Gold.
pub const CONSUMABLES: [(Consumable, u32); 3] = [
    (Consumable::Whetstone, 20),
    (Consumable::HealingDraught, 25),
    (Consumable::AcidFlask, 20),
];
/// Items a shop offers.
pub const SHOP_ITEMS: usize = 2;
/// Consumables a shop offers.
pub const SHOP_CONSUMABLES: usize = 2;
/// Ordinary enemies, weakest first, as `(name, HP, ATK, DEF, Trait)`; a fight in layer `n` draws entry `n` or `n + 1`.
pub const ENEMIES: [(&str, u32, u32, u32, Trait); 6] = [
    ("Rat swarm", 12, 4, 0, Trait::Fast),
    ("Mud imp", 14, 5, 1, Trait::Thorns),
    ("Bog goblin", 16, 6, 1, Trait::Fast),
    ("Shell beetle", 20, 5, 3, Trait::Armoured),
    ("Briar wolf", 22, 7, 2, Trait::Thorns),
    ("Grave knight", 26, 8, 3, Trait::Armoured),
];
/// HP an Elite's enemy has on top of the ordinary enemy drawn at its Node.
pub const ELITE_HP: u32 = 6;
/// ATK an Elite's enemy has on top of the ordinary enemy drawn at its Node.
pub const ELITE_ATK: u32 = 1;
/// Distinct Items a won Elite offers to pick one from.
pub const ELITE_ITEMS: usize = 3;
/// Bosses as `(name, HP, ATK, DEF)`; a Run draws one with 2 or 3 of the Traits.
pub const BOSSES: [(&str, u32, u32, u32); 3] = [
    ("Bog king", 34, 8, 2),
    ("Hollow warden", 30, 7, 3),
    ("Thorn matriarch", 32, 9, 1),
];
/// How often each Node type is drawn for a map layer; those in [`UNLOCKS`] only in Runs opened after they were bought.
pub const NODE_WEIGHTS: [(NodeKind, u64); 5] = [
    (NodeKind::Fight, 50),
    (NodeKind::Event, 20),
    (NodeKind::Shop, 15),
    (NodeKind::Rest, 15),
    (NodeKind::Elite, 10),
];

/// An event as `(name, text, options)`, with each option's label and full outcome.
pub type EventDef = (
    &'static str,
    &'static str,
    &'static [(&'static str, Outcome)],
);

/// Every event an event Node can draw; those in [`UNLOCKS`] only once owned.
pub const EVENTS: [EventDef; 6] = [
    (
        "The humming shrine",
        "A cracked shrine hums in the reeds.",
        &[
            ("Drink from the font", Outcome::hp(10)),
            (
                "Smash the shrine",
                Outcome::hp(-6).gain(&[Consumable::Whetstone]),
            ),
            ("Walk on", Outcome::NOTHING),
        ],
    ),
    (
        "The wandering smith",
        "A smith on the road eyes your Whetstone.",
        &[
            (
                "Trade the Whetstone",
                Outcome::spend(Consumable::Whetstone).item(Item::IronSword),
            ),
            ("Walk on", Outcome::NOTHING),
        ],
    ),
    (
        "The frozen pond",
        "Something glints under the ice.",
        &[
            ("Chip the ice", Outcome::hp(-5).freezes(1)),
            ("Walk on", Outcome::NOTHING),
        ],
    ),
    (
        "The abandoned camp",
        "A camp left in a hurry. There is time to grab one thing.",
        &[
            ("Take the shield", Outcome::NOTHING.item(Item::Buckler)),
            (
                "Take the satchel",
                Outcome::NOTHING.gain(&[Consumable::HealingDraught, Consumable::AcidFlask]),
            ),
        ],
    ),
    (
        "The lost pilgrim",
        "A limping pilgrim asks for something to ease the pain.",
        &[
            (
                "Give a Healing draught",
                Outcome::spend(Consumable::HealingDraught).freezes(1),
            ),
            ("Walk on", Outcome::NOTHING),
        ],
    ),
    (
        "The trapper's cache",
        "A trapper's box hangs from a branch, wired with a snare.",
        &[
            (
                "Pry it open",
                Outcome::hp(-4).gain(&[Consumable::Whetstone, Consumable::AcidFlask]),
            ),
            ("Walk on", Outcome::NOTHING),
        ],
    ),
];

/// Gold a matured Quest of `size` pays, without the due-date bonus.
pub fn quest_gold(size: QuestSize) -> u32 {
    QUEST_GOLD.iter().find(|(s, _)| *s == size).unwrap().1
}

/// Gold a Habit completion pays with `streak`, counting the completion itself.
pub fn habit_gold(streak: u32) -> u32 {
    HABIT_BASE_GOLD * (100 + STREAK_BONUS_PERCENT * streak.min(STREAK_BONUS_CAP)) / 100
}

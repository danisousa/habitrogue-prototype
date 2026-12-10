//! Balance: every tunable number of the game, in one place.

use crate::NodeKind;

/// Gold a Habit completion pays at Streak 0.
pub const HABIT_BASE_GOLD: u32 = 10;
/// Percent of [`HABIT_BASE_GOLD`] added per Streak period.
pub const STREAK_BONUS_PERCENT: u32 = 10;
/// The Streak from which the multiplier stops growing.
pub const STREAK_BONUS_CAP: u32 = 10;
/// Gold a Freeze costs.
pub const FREEZE_PRICE: u32 = 60;
/// The most Freezes the player can hold through buying.
pub const FREEZE_CAP: u32 = 3;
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
/// How often each Node type is drawn for a map layer, fight first.
pub const NODE_WEIGHTS: [(NodeKind, u64); 4] = [
    (NodeKind::Fight, 50),
    (NodeKind::Event, 20),
    (NodeKind::Shop, 15),
    (NodeKind::Rest, 15),
];

/// Gold a Habit completion pays with `streak`, counting the completion itself.
pub fn habit_gold(streak: u32) -> u32 {
    HABIT_BASE_GOLD * (100 + STREAK_BONUS_PERCENT * streak.min(STREAK_BONUS_CAP)) / 100
}

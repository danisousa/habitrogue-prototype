//! Balance: every tunable number of the game, in one place.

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

/// Gold a Habit completion pays with `streak`, counting the completion itself.
pub fn habit_gold(streak: u32) -> u32 {
    HABIT_BASE_GOLD * (100 + STREAK_BONUS_PERCENT * streak.min(STREAK_BONUS_CAP)) / 100
}

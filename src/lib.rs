//! Game core: the single facade the TUI talks to, with its commands and queries.

pub mod balance;
mod calendar;
pub mod fight;
mod inbox;
mod ledger;
mod pet;
mod run;
mod store;

use std::path::Path;

use chrono::{DateTime, FixedOffset, NaiveDate, TimeDelta, Weekday, WeekdaySet};
use rusqlite::Connection;
use store::Store;

/// Why a Game command failed.
#[derive(Debug)]
pub enum Error {
    /// A mark for a Game date that is not today, one of the 7 previous Game dates, or on or after the Habit's creation.
    OutsideWindow,
    /// A Freeze purchase with less Gold in the open Run than its price.
    NotEnoughGold,
    /// An Unlock purchase with less Essence than its price.
    NotEnoughEssence,
    /// A Freeze purchase or reward while already holding the cap.
    FreezeCap,
    /// A repair for a Habit whose Streak is not broken or whose misses are more than 7 days old.
    NotRepairable,
    /// A repair while holding no Freeze.
    NoFreeze,
    /// A Node chosen with no Step left.
    NoStep,
    /// A Node of a type that cannot be played yet.
    NotPlayable,
    /// A Node chosen after the Hero fell, which closes the Run until the next Monday, or after the Boss, which ends the map.
    RunClosed,
    /// A shop command while the Hero is not standing at a shop.
    NotAtShop,
    /// A purchase of an offer already bought, or of an Unlock already owned.
    SoldOut,
    /// An Item purchase or reward while every Item slot is taken.
    SlotsFull,
    /// A fight committed with a Consumable the Hero does not hold.
    NoConsumable,
    /// A reward command while the Hero is not standing at a fight or Elite it won, or after its reward was picked.
    NoReward,
    /// A rest upgrade of an Item that is already "+", or that the Hero does not hold.
    AlreadyUpgraded,
    /// An event option costing at least the HP the Hero has left.
    NotEnoughHp,
    /// A Quest edit that raises its size, moves its due date later or removes it.
    QuestLocked,
    /// A Node command chosen in a Run or layer that is no longer the current one.
    Stale,
    /// An Ability picked before the Pet's Stage opens it.
    AbilityLocked,
    /// An Ability picked after the open Run's first Node was played.
    RunStarted,
    /// An Ability used that is not the one picked for the open Run.
    NotPicked,
    /// An Ability used with no charge left in the open Run.
    NoCharge,
    /// A Tint picked before its Unlock is owned.
    TintLocked,
    /// The SQLite store failed.
    Store(rusqlite::Error),
    /// The inbox exists but could not be read.
    Inbox(std::io::Error),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Error::OutsideWindow => write!(f, "the Game date is outside the 7-day window"),
            Error::NotEnoughGold => write!(f, "not enough Gold in the open Run"),
            Error::NotEnoughEssence => write!(f, "not enough Essence"),
            Error::FreezeCap => write!(f, "already holding the most Freezes"),
            Error::NotRepairable => write!(f, "the Streak cannot be repaired"),
            Error::NoFreeze => write!(f, "no Freeze left"),
            Error::NoStep => write!(f, "no Step left"),
            Error::NotPlayable => write!(f, "this Node cannot be played yet"),
            Error::RunClosed => write!(f, "the Run is closed"),
            Error::NotAtShop => write!(f, "the Hero is not at a shop"),
            Error::SoldOut => write!(f, "this offer is sold out"),
            Error::SlotsFull => write!(f, "every Item slot is taken"),
            Error::NoConsumable => write!(f, "the Hero does not hold that Consumable"),
            Error::NoReward => write!(f, "there is no reward to pick"),
            Error::AlreadyUpgraded => write!(f, "this Item is already upgraded"),
            Error::NotEnoughHp => write!(f, "the Hero has not enough HP for this"),
            Error::QuestLocked => {
                write!(
                    f,
                    "a Quest's size can only go down and its due date only earlier"
                )
            }
            Error::Stale => write!(f, "the Run has moved on since this Node was chosen"),
            Error::AbilityLocked => write!(f, "the Pet has not opened this Ability yet"),
            Error::RunStarted => write!(f, "the Ability is picked before the Run's first Node"),
            Error::NotPicked => write!(f, "the Pet did not bring this Ability into the Run"),
            Error::NoCharge => write!(f, "the Ability has no charge left"),
            Error::TintLocked => write!(f, "this Tint is not owned yet"),
            Error::Store(e) => e.fmt(f),
            Error::Inbox(e) => write!(f, "the inbox could not be read: {e}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Error {
        Error::Store(e)
    }
}

/// Result of every Game command and query.
pub type Result<T> = std::result::Result<T, Error>;

/// Source of the current instant, injected so tests control time.
pub trait Clock {
    /// The current local instant.
    fn now(&self) -> DateTime<FixedOffset>;
}

/// Source of random seeds, injected so tests control generation.
pub trait SeedSource {
    /// A new seed.
    fn next_seed(&mut self) -> u64;
}

/// When a Habit is due.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Schedule {
    /// Due every Game date; its Streak counts days.
    EveryDay,
    /// Due on the given weekdays only; its Streak counts due days.
    Weekdays(WeekdaySet),
    /// Due this many times in any week; its Streak counts weeks.
    TimesPerWeek(u8),
}

impl Schedule {
    fn key(self) -> String {
        match self {
            Schedule::EveryDay => "every_day".to_string(),
            Schedule::Weekdays(days) => {
                let days: Vec<String> = days.iter(Weekday::Mon).map(|d| d.to_string()).collect();
                format!("weekdays:{}", days.join(","))
            }
            Schedule::TimesPerWeek(times) => format!("times_per_week:{times}"),
        }
    }

    fn from_key(key: &str) -> Schedule {
        match key.split_once(':') {
            None if key == "every_day" => Schedule::EveryDay,
            Some(("weekdays", days)) => Schedule::Weekdays(
                days.split(',')
                    .map(|d| WeekdaySet::single(d.parse().unwrap()))
                    .fold(WeekdaySet::EMPTY, WeekdaySet::union),
            ),
            Some(("times_per_week", times)) => Schedule::TimesPerWeek(times.parse().unwrap()),
            _ => unreachable!("unknown schedule {key}"),
        }
    }
}

/// Identifies a Habit across commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HabitId(i64);

/// A Habit as the Habits view shows it.
pub struct HabitRow {
    pub id: HabitId,
    pub name: String,
    /// The latest Schedule, which may only apply from the next Game date.
    pub schedule: Schedule,
    pub done_today: bool,
    pub streak: u32,
    /// Whether the broken Streak can still be restored by spending Freezes.
    pub repairable: bool,
    /// Today and the 7 previous Game dates, oldest first.
    pub days: Vec<HabitDay>,
}

/// One Game date in a Habit's 7-day window.
pub struct HabitDay {
    pub date: NaiveDate,
    /// Whether a mark on this Game date counts towards the Streak.
    pub due: bool,
    pub done: bool,
}

/// How much the player resists a Quest, which sets the Gold it pays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum QuestSize {
    S,
    M,
    L,
}

impl QuestSize {
    fn key(self) -> &'static str {
        match self {
            QuestSize::S => "S",
            QuestSize::M => "M",
            QuestSize::L => "L",
        }
    }

    fn from_key(key: &str) -> QuestSize {
        match key {
            "S" => QuestSize::S,
            "M" => QuestSize::M,
            "L" => QuestSize::L,
            _ => unreachable!("unknown quest size {key}"),
        }
    }
}

/// Identifies a Quest across commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuestId(i64);

/// An open Quest as the Habits view shows it.
pub struct QuestRow {
    pub id: QuestId,
    pub name: String,
    pub size: QuestSize,
    pub due: Option<NaiveDate>,
}

/// What the Today view shows: what is still due today with the Gold each pays if completed now.
pub struct TodayView {
    /// Habits a mark today would still count for, in creation order.
    pub habits: Vec<DueHabit>,
    /// The open Quests, in creation order.
    pub quests: Vec<DueQuest>,
}

/// A Habit still due today.
pub struct DueHabit {
    pub id: HabitId,
    pub name: String,
    /// The Gold marking it done today pays.
    pub gold: u32,
}

/// An open Quest as Today shows it.
pub struct DueQuest {
    pub id: QuestId,
    pub name: String,
    pub size: QuestSize,
    /// The Gold completing it today pays.
    pub gold: u32,
}

/// The type of a Node, visible on the map from the Run's first day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeKind {
    Fight,
    /// A harder fight whose win offers a choice of Items, drawn only once its Unlock joined the Run.
    Elite,
    Event,
    Shop,
    Rest,
    Boss,
}

impl NodeKind {
    /// The Node type's name as the player reads it.
    pub fn name(self) -> &'static str {
        match self {
            NodeKind::Fight => "Fight",
            NodeKind::Elite => "Elite",
            NodeKind::Event => "Event",
            NodeKind::Shop => "Shop",
            NodeKind::Rest => "Rest",
            NodeKind::Boss => "Boss",
        }
    }
}

/// The Hero's current stats in the open Run.
pub struct Hero {
    pub hp: u32,
    pub max_hp: u32,
    pub atk: u32,
    pub def: u32,
}

/// What a shop sells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Goods {
    Item(fight::Item),
    Consumable(fight::Consumable),
}

impl Goods {
    /// The Gold it costs, from [`balance::ITEMS`] or [`balance::CONSUMABLES`].
    pub fn price(self) -> u32 {
        match self {
            Goods::Item(item) => balance::ITEMS.iter().find(|(i, _)| *i == item).unwrap().1,
            Goods::Consumable(c) => {
                balance::CONSUMABLES
                    .iter()
                    .find(|(i, _)| *i == c)
                    .unwrap()
                    .1
            }
        }
    }

    fn key(self) -> &'static str {
        match self {
            Goods::Item(fight::Item::IronSword) => "item:iron_sword",
            Goods::Item(fight::Item::Buckler) => "item:buckler",
            Goods::Item(fight::Item::SwiftBoots) => "item:swift_boots",
            Goods::Item(fight::Item::ThickGloves) => "item:thick_gloves",
            Goods::Item(fight::Item::SpikedMail) => "item:spiked_mail",
            Goods::Item(fight::Item::HuntersCharm) => "item:hunters_charm",
            Goods::Item(_) => unreachable!("only base Items are gained"),
            Goods::Consumable(fight::Consumable::Whetstone) => "consumable:whetstone",
            Goods::Consumable(fight::Consumable::HealingDraught) => "consumable:healing_draught",
            Goods::Consumable(fight::Consumable::AcidFlask) => "consumable:acid_flask",
        }
    }

    fn from_key(key: &str) -> Goods {
        balance::ITEMS
            .iter()
            .map(|(i, _)| Goods::Item(*i))
            .chain(
                balance::CONSUMABLES
                    .iter()
                    .map(|(c, _)| Goods::Consumable(*c)),
            )
            .find(|g| g.key() == key)
            .unwrap_or_else(|| unreachable!("unknown goods {key}"))
    }
}

/// A permanent addition to the pools later Runs draw from, or a Pet Tint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unlock {
    Item(fight::Item),
    /// An event, by its name in [`balance::EVENTS`].
    Event(&'static str),
    /// A Node type, which joins the map draws of Runs opened after it was bought.
    Node(NodeKind),
    /// A Tint for the Pet, pickable as soon as it is owned; it never joins a Run's pools.
    Tint(Tint),
}

impl Unlock {
    /// The Unlock's name as the player reads it.
    pub fn name(self) -> &'static str {
        match self {
            Unlock::Item(item) => item.name(),
            Unlock::Event(name) => name,
            Unlock::Node(kind) => kind.name(),
            Unlock::Tint(tint) => tint.name(),
        }
    }

    fn key(self) -> String {
        match self {
            Unlock::Item(item) => Goods::Item(item).key().to_string(),
            Unlock::Event(name) => format!("event:{name}"),
            Unlock::Node(kind) => format!("node:{}", kind.name().to_lowercase()),
            Unlock::Tint(tint) => format!("tint:{}", tint.key()),
        }
    }
}

/// An Unlock as the Unlocks view shows it.
pub struct UnlockRow {
    pub unlock: Unlock,
    /// Its price in Essence.
    pub price: u32,
    pub owned: bool,
}

/// One of the 3 cards a won fight or Elite offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reward {
    Item(fight::Item),
    Consumable(fight::Consumable),
    Freeze,
}

impl Reward {
    fn key(self) -> &'static str {
        match self {
            Reward::Item(item) => Goods::Item(item).key(),
            Reward::Consumable(c) => Goods::Consumable(c).key(),
            Reward::Freeze => "freeze",
        }
    }
}

/// What the Hero does at a rest Node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestChoice {
    /// Heals [`balance::REST_HEAL`], up to the Hero's maximum.
    Heal,
    /// Upgrades the Hero's Item at this position in [`RunView::items`] to its "+" version.
    Upgrade(usize),
}

/// What an event option does to the Hero, exactly as applied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Outcome {
    /// HP gained, or lost when negative.
    pub hp: i32,
    /// An Item gained into a free slot.
    pub item: Option<fight::Item>,
    /// Consumables gained.
    pub gain: &'static [fight::Consumable],
    /// A Consumable the option spends, which the Hero must hold.
    pub spend: Option<fight::Consumable>,
    /// Freezes gained.
    pub freezes: u32,
}

impl Outcome {
    /// An outcome that changes nothing.
    pub const NOTHING: Outcome = Outcome {
        hp: 0,
        item: None,
        gain: &[],
        spend: None,
        freezes: 0,
    };

    pub(crate) const fn hp(hp: i32) -> Outcome {
        Outcome {
            hp,
            ..Outcome::NOTHING
        }
    }

    pub(crate) const fn spend(consumable: fight::Consumable) -> Outcome {
        Outcome {
            spend: Some(consumable),
            ..Outcome::NOTHING
        }
    }

    pub(crate) const fn item(self, item: fight::Item) -> Outcome {
        Outcome {
            item: Some(item),
            ..self
        }
    }

    pub(crate) const fn gain(self, gain: &'static [fight::Consumable]) -> Outcome {
        Outcome { gain, ..self }
    }

    pub(crate) const fn freezes(self, freezes: u32) -> Outcome {
        Outcome { freezes, ..self }
    }
}

/// An event Node: short text and the options the Hero picks one of.
pub struct Event {
    pub name: &'static str,
    pub text: &'static str,
    pub options: Vec<EventOption>,
}

/// One option of an event, with the exact outcome of choosing it now.
pub struct EventOption {
    pub label: &'static str,
    pub outcome: Outcome,
    /// Whether the Hero can choose it now.
    pub available: bool,
}

/// One line of a shop's stock.
pub struct Offer {
    pub goods: Goods,
    pub price: u32,
    /// Whether it was already bought.
    pub sold: bool,
}

/// The Preview of a fight Node: its enemy and the exact outcome of fighting it now.
pub struct Preview {
    pub enemy: fight::Enemy,
    pub fight: fight::Fight,
}

/// A Node as chosen on screen: its position in the next layer of the Run shown, so a command fails with [`Error::Stale`] once that Run or layer has moved on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NodeRef {
    run: NaiveDate,
    layer: usize,
    node: usize,
}

impl NodeRef {
    /// Its position in its layer.
    pub fn node(self) -> usize {
        self.node
    }
}

/// The open Run as the header, Play and the Run tab show it.
pub struct RunView {
    pub opened_on: NaiveDate,
    /// The Game date whose 04:00 closes the Run, always a Monday.
    pub closes_on: NaiveDate,
    /// The Gold earned into this Run.
    pub gold: u32,
    /// The map's layers in order: six layers of choices, then the Boss alone.
    pub map: Vec<Vec<NodeKind>>,
    /// The Boss waiting at the map's last layer, with its Traits.
    pub boss: fight::Enemy,
    /// Steps banked and not yet spent.
    pub steps: u32,
    /// Layers passed, which is the index of the next layer to choose from.
    pub layer: usize,
    pub hero: Hero,
    /// The Items the Hero carries, in the order gained.
    pub items: Vec<fight::Item>,
    /// The Consumables the Hero holds with how many of each.
    pub consumables: Vec<(fight::Consumable, u32)>,
    /// Whether the Hero fell, closing the Run early; the next Run still opens on `closes_on`.
    pub closed: bool,
    /// The Ability picked for this Run, if any.
    pub ability: Option<Ability>,
    /// Uses of the picked Ability left in this Run.
    pub charges: u32,
}

impl RunView {
    /// The `node`th Node of the next layer, to hand to a Node command.
    pub fn node(&self, node: usize) -> NodeRef {
        NodeRef {
            run: self.opened_on,
            layer: self.layer,
            node,
        }
    }
}

/// A Pet power opened by a Stage, which adds choices in a Run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ability {
    Scout,
    Burrow,
    Haggle,
}

impl Ability {
    /// The Ability's name as the player reads it.
    pub fn name(self) -> &'static str {
        match self {
            Ability::Scout => "Scout",
            Ability::Burrow => "Burrow",
            Ability::Haggle => "Haggle",
        }
    }

    /// What the Ability does, in one plain phrase.
    pub fn text(self) -> &'static str {
        match self {
            Ability::Scout => "walk ahead and skip a fight",
            Ability::Burrow => "turn the next Node into a rest",
            Ability::Haggle => "reroll a shop",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Ability::Scout => "scout",
            Ability::Burrow => "burrow",
            Ability::Haggle => "haggle",
        }
    }

    fn from_key(key: &str) -> Ability {
        balance::ABILITIES
            .into_iter()
            .find(|a| a.key() == key)
            .unwrap_or_else(|| unreachable!("unknown ability {key}"))
    }
}

/// A colour the Pet's sprite is drawn in, at every Stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tint {
    Fern,
    Frost,
    Ember,
    Dusk,
}

impl Tint {
    /// The Tint's name as the player reads it.
    pub fn name(self) -> &'static str {
        match self {
            Tint::Fern => "Fern",
            Tint::Frost => "Frost",
            Tint::Ember => "Ember",
            Tint::Dusk => "Dusk",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Tint::Fern => "fern",
            Tint::Frost => "frost",
            Tint::Ember => "ember",
            Tint::Dusk => "dusk",
        }
    }

    fn from_key(key: &str) -> Tint {
        [Tint::Fern, Tint::Frost, Tint::Ember, Tint::Dusk]
            .into_iter()
            .find(|t| t.key() == key)
            .unwrap_or_else(|| unreachable!("unknown tint {key}"))
    }
}

/// A Tint as the Pet view lists it.
pub struct TintRow {
    pub tint: Tint,
    /// Whether it can be picked: the default always, the others once their Unlock is owned.
    pub owned: bool,
}

/// An Ability as the Pet view lists it.
pub struct AbilityRow {
    pub ability: Ability,
    /// The Stage that opens it.
    pub stage: u32,
    pub opened: bool,
}

/// The Pet as the Today and Pet views show it.
pub struct PetView {
    pub name: &'static str,
    /// All XP earned from Pi tasks.
    pub xp: u32,
    /// The Stage reached, from 1.
    pub stage: u32,
    /// The XP at which the current Stage starts.
    pub stage_xp: u32,
    /// The XP at which the next Stage starts, or `None` at the last Stage.
    pub next_stage_xp: Option<u32>,
    /// The XP the player last saw the Pet with; less than `xp` when XP arrived since.
    pub seen_xp: u32,
    /// The Stage the player last saw the Pet at; less than `stage` after a Stage-up since.
    pub seen_stage: u32,
    /// Every Ability in the order Stages open them.
    pub abilities: Vec<AbilityRow>,
    /// The Tint the Pet is drawn with.
    pub tint: Tint,
    /// The default Tint, then every Tint in [`balance::UNLOCKS`] order.
    pub tints: Vec<TintRow>,
}

/// The Game core over one SQLite store.
pub struct Game {
    store: Store,
    clock: Box<dyn Clock>,
    seeds: Box<dyn SeedSource>,
}

impl Game {
    /// Opens the Game on `conn`, migrating its schema; fails if the store does.
    pub fn open(
        conn: Connection,
        clock: Box<dyn Clock>,
        seeds: Box<dyn SeedSource>,
    ) -> Result<Game> {
        let mut game = Game {
            store: Store::open(conn)?,
            clock,
            seeds,
        };
        // The first Run starts at install, not at the first command.
        game.open_run()?;
        Ok(game)
    }

    /// Adds a Habit whose Schedule applies from today.
    pub fn add_habit(&mut self, name: &str, schedule: Schedule) -> Result<HabitId> {
        let today = self.today()?;
        Ok(HabitId(self.store.insert_habit(
            name,
            &schedule.key(),
            today,
        )?))
    }

    /// Renames a Habit and changes its Schedule from the next Game date, or from today if it was created today.
    pub fn edit_habit(&mut self, habit: HabitId, name: &str, schedule: Schedule) -> Result<()> {
        let today = self.today()?;
        self.store.rename_habit(habit.0, name)?;
        let history = self.schedule_history(habit.0)?;
        if history.last().unwrap().1 != schedule {
            // Today's period stays judged by the old Schedule, so the Streak number survives the change.
            let from = if history[0].0 == today {
                today
            } else {
                today + TimeDelta::days(1)
            };
            self.store.set_schedule(habit.0, from, &schedule.key())?;
        }
        Ok(())
    }

    /// Deletes a Habit with its Schedule history and marks.
    pub fn delete_habit(&mut self, habit: HabitId) -> Result<()> {
        self.today()?;
        Ok(self.store.delete_habit(habit.0)?)
    }

    /// Marks a Habit done for `counts_for`, paying Gold into the open Run; fails with [`Error::OutsideWindow`] outside its 7-day window.
    pub fn mark_habit_done(&mut self, habit: HabitId, counts_for: NaiveDate) -> Result<()> {
        let today = self.today()?;
        let created = self.store.schedules(habit.0)?[0].0;
        if !ledger::window(created, today).contains(&counts_for) {
            return Err(Error::OutsideWindow);
        }
        let recorded_at = self.clock.now().to_utc();
        if !self
            .store
            .insert_mark(habit.0, counts_for, today, recorded_at)?
        {
            return Ok(());
        }
        let history = self.schedule_history(habit.0)?;
        let marks = self.store.marks(habit.0)?;
        let Some(gold) = self.mark_gold(habit.0, &marks, counts_for, today)? else {
            return Ok(());
        };
        let periods = ledger::periods(&history, &marks, today);
        let frozen = self.store.frozen_periods(habit.0)?;
        let period = periods
            .iter()
            .find(|p| (p.start..=p.end).contains(&counts_for))
            .unwrap();
        if period.fulfilled && frozen.contains(&period.end) {
            self.store.refund_freeze(habit.0, period.end, today)?;
        }
        let run = self.open_run()?;
        Ok(self.store.insert_gold(run.id, gold, recorded_at)?)
    }

    /// Adds a Quest created today, with an optional due date.
    pub fn add_quest(
        &mut self,
        name: &str,
        size: QuestSize,
        due: Option<NaiveDate>,
    ) -> Result<QuestId> {
        let today = self.today()?;
        Ok(QuestId(self.store.insert_quest(
            name,
            size.key(),
            due,
            today,
        )?))
    }

    /// Renames a Quest and lowers its size or moves its due date earlier; fails with [`Error::QuestLocked`] otherwise.
    pub fn edit_quest(
        &mut self,
        quest: QuestId,
        name: &str,
        size: QuestSize,
        due: Option<NaiveDate>,
    ) -> Result<()> {
        self.today()?;
        let stored = self.store.quest(quest.0)?;
        // No due date counts as the latest one, so adding a due date moves it earlier.
        let due_earlier = match (stored.due_on, due) {
            (_, None) => stored.due_on.is_none(),
            (None, Some(_)) => true,
            (Some(old), Some(new)) => new <= old,
        };
        if size > QuestSize::from_key(&stored.size) || !due_earlier {
            return Err(Error::QuestLocked);
        }
        Ok(self.store.update_quest(quest.0, name, size.key(), due)?)
    }

    /// Deletes a Quest; Gold it already paid stays in its Run.
    pub fn delete_quest(&mut self, quest: QuestId) -> Result<()> {
        self.today()?;
        Ok(self.store.delete_quest(quest.0)?)
    }

    /// Completes a Quest, paying Gold into the open Run: by size once matured, as S when created today.
    pub fn complete_quest(&mut self, quest: QuestId) -> Result<()> {
        let today = self.today()?;
        let stored = self.store.quest(quest.0)?;
        if stored.completed_on.is_some() {
            return Ok(());
        }
        let gold = quest_gold(&stored, today);
        let run = self.open_run()?;
        let recorded_at = self.clock.now().to_utc();
        Ok(self
            .store
            .complete_quest(quest.0, today, run.id, gold, recorded_at)?)
    }

    /// The open Quests, in creation order.
    pub fn quests(&mut self) -> Result<Vec<QuestRow>> {
        self.today()?;
        Ok(self
            .store
            .open_quests()?
            .into_iter()
            .map(|q| QuestRow {
                id: QuestId(q.id),
                name: q.name,
                size: QuestSize::from_key(&q.size),
                due: q.due_on,
            })
            .collect())
    }

    /// The Habits view, in creation order.
    pub fn habits(&mut self) -> Result<Vec<HabitRow>> {
        let today = self.today()?;
        self.store
            .habits()?
            .into_iter()
            .map(|h| {
                let history = self.schedule_history(h.id)?;
                let marks = self.store.marks(h.id)?;
                let periods = ledger::periods(&history, &marks, today);
                let frozen = self.store.frozen_periods(h.id)?;
                Ok(HabitRow {
                    id: HabitId(h.id),
                    done_today: marks.contains(&today),
                    streak: ledger::streak(&periods, &frozen),
                    repairable: ledger::repairable(&periods, &frozen, today),
                    days: (0..=7)
                        .rev()
                        .map(|back| {
                            let date = today - TimeDelta::days(back);
                            HabitDay {
                                date,
                                due: ledger::is_due(&history, date),
                                done: marks.contains(&date),
                            }
                        })
                        .collect(),
                    name: h.name,
                    schedule: Schedule::from_key(&h.schedule),
                })
            })
            .collect()
    }

    /// The Today view.
    pub fn today_view(&mut self) -> Result<TodayView> {
        let today = self.today()?;
        let mut habits = vec![];
        for h in self.store.habits()? {
            let mut marks = self.store.marks(h.id)?;
            if marks.contains(&today) {
                continue;
            }
            marks.push(today);
            if let Some(gold) = self.mark_gold(h.id, &marks, today, today)? {
                habits.push(DueHabit {
                    id: HabitId(h.id),
                    name: h.name,
                    gold,
                });
            }
        }
        let quests = self
            .store
            .open_quests()?
            .into_iter()
            .map(|q| DueQuest {
                id: QuestId(q.id),
                gold: quest_gold(&q, today),
                size: QuestSize::from_key(&q.size),
                name: q.name,
            })
            .collect();
        Ok(TodayView { habits, quests })
    }

    /// The Gold a mark for `counts_for` pays once `marks` hold it, or `None` if it does not count towards the Streak.
    fn mark_gold(
        &self,
        habit: i64,
        marks: &[NaiveDate],
        counts_for: NaiveDate,
        today: NaiveDate,
    ) -> Result<Option<u32>> {
        let history = self.schedule_history(habit)?;
        if !ledger::counts(&history, marks, counts_for) {
            return Ok(None);
        }
        let periods = ledger::periods(&history, marks, today);
        // A Freeze on the period the mark fulfils is refunded, which leaves the Streak unchanged.
        let frozen = self.store.frozen_periods(habit)?;
        Ok(Some(balance::habit_gold(ledger::streak(&periods, &frozen))))
    }

    /// The open Run, opening the current week's Run if the last one has closed.
    pub fn run(&mut self) -> Result<RunView> {
        let run = self.open_run()?;
        let today = self.today()?;
        let plays = self.store.plays(run.id)?;
        let state = self.state(&run)?;
        let hero = fight::equip(&run::hero(state.hp), &state.items);
        let ability = self.store.ability(run.id)?.map(|a| Ability::from_key(&a));
        Ok(RunView {
            ability,
            charges: if ability.is_some() { state.charges } else { 0 },
            steps: steps_left(&run, &plays, today),
            layer: plays.len(),
            closed: state.hp == 0,
            hero: Hero {
                hp: state.hp,
                max_hp: balance::HERO_HP,
                atk: hero.atk,
                def: hero.def,
            },
            items: state.items,
            consumables: state.consumables,
            opened_on: run.opened_on,
            closes_on: run.closes_on,
            gold: self.store.gold(run.id)?,
            map: state.map.clone(),
            boss: run::boss(run.seed),
        })
    }

    /// Picks the Ability the Pet brings into the open Run; fails with [`Error::AbilityLocked`] before its Stage, or [`Error::RunStarted`] once a Node was played or a Charge spent.
    pub fn pick_ability(&mut self, ability: Ability) -> Result<()> {
        let run = self.open_run()?;
        if !self.store.plays(run.id)?.is_empty() || !self.store.ability_uses(run.id)?.is_empty() {
            return Err(Error::RunStarted);
        }
        if !self
            .pet()?
            .abilities
            .iter()
            .any(|a| a.ability == ability && a.opened)
        {
            return Err(Error::AbilityLocked);
        }
        Ok(self.store.set_ability(run.id, ability.key())?)
    }

    /// Plays the Node at `at`, spending a Step; fails with [`Error::RunClosed`], [`Error::Stale`], [`Error::NoStep`] or [`Error::NotPlayable`], which a rest or an event also gets.
    pub fn choose_node(&mut self, at: NodeRef) -> Result<()> {
        let run = self.open_run()?;
        let state = self.playable(&run)?;
        let node = aimed(&run, &state, at)?;
        let layer = state.played.len();
        if matches!(state.map[layer][node], NodeKind::Rest | NodeKind::Event) {
            return Err(Error::NotPlayable);
        }
        self.play(&run, node, &[], None, None, None)
    }

    /// The event at the `node`th Node of the next layer with the exact outcome of each option now; fails with [`Error::RunClosed`], or [`Error::NotPlayable`] if it is not an event.
    pub fn event(&mut self, node: usize) -> Result<Event> {
        let run = self.open_run()?;
        self.event_in(&run, node)
    }

    /// The event at the `node`th Node of the next layer of `run`, the Run the caller validates against.
    fn event_in(&self, run: &store::StoredRun, node: usize) -> Result<Event> {
        let state = self.playable(run)?;
        let layer = state.played.len();
        if state.map[layer][node] != NodeKind::Event {
            return Err(Error::NotPlayable);
        }
        let pool = self.pool(run)?;
        let (name, text, options) = balance::EVENTS[run::event(run.seed, &pool, layer, node)];
        let freezes = self.store.freezes()?;
        Ok(Event {
            name,
            text,
            options: options
                .iter()
                .map(|(label, outcome)| EventOption {
                    label,
                    outcome: Outcome {
                        hp: outcome.hp.min((balance::HERO_HP - state.hp) as i32),
                        ..*outcome
                    },
                    available: refusal(&state, freezes, outcome).is_none(),
                })
                .collect(),
        })
    }

    /// Takes the `option`th option of the event at `at`, spending a Step; fails like [`Game::choose_node`], with [`Error::NotPlayable`] if it is not an event, or with [`Error::NoConsumable`], [`Error::NotEnoughHp`], [`Error::SlotsFull`] or [`Error::FreezeCap`] when the option is unavailable.
    pub fn choose_event(&mut self, at: NodeRef, option: usize) -> Result<()> {
        let run = self.open_run()?;
        let node = aimed(&run, &self.playable(&run)?, at)?;
        let event = self.event_in(&run, node)?;
        let freezes = self.store.freezes()?;
        if let Some(e) = refusal(&self.state(&run)?, freezes, &event.options[option].outcome) {
            return Err(e);
        }
        self.play(
            &run,
            node,
            &[],
            None,
            Some((option, event.options[option].outcome.freezes)),
            None,
        )
    }

    /// Rests at the Node at `at`, spending a Step; fails like [`Game::choose_node`], with [`Error::NotPlayable`] if it is not a rest, or with [`Error::AlreadyUpgraded`].
    pub fn choose_rest(&mut self, at: NodeRef, choice: RestChoice) -> Result<()> {
        let run = self.open_run()?;
        let state = self.playable(&run)?;
        let node = aimed(&run, &state, at)?;
        if state.map[state.played.len()][node] != NodeKind::Rest {
            return Err(Error::NotPlayable);
        }
        let upgrade = match choice {
            RestChoice::Heal => None,
            RestChoice::Upgrade(at) => {
                if state.items.get(at).is_none_or(|i| i.upgraded().is_none()) {
                    return Err(Error::AlreadyUpgraded);
                }
                Some(at)
            }
        };
        self.play(&run, node, &[], upgrade, None, None)
    }

    /// Commits the fight, Elite or Boss at `at`, spending a Step and the `consumables`; fails like [`Game::choose_node`], with [`Error::NotPlayable`] if it is none of them, or with [`Error::NoConsumable`].
    pub fn choose_fight(&mut self, at: NodeRef, consumables: &[fight::Consumable]) -> Result<()> {
        let run = self.open_run()?;
        let state = self.playable(&run)?;
        let node = aimed(&run, &state, at)?;
        if !matches!(
            state.map[state.played.len()][node],
            NodeKind::Fight | NodeKind::Elite | NodeKind::Boss
        ) {
            return Err(Error::NotPlayable);
        }
        let held = |c| {
            state
                .consumables
                .iter()
                .find(|(held, _)| *held == c)
                .map_or(0, |(_, count)| *count)
        };
        if consumables
            .iter()
            .any(|c| consumables.iter().filter(|x| *x == c).count() as u32 > held(*c))
        {
            return Err(Error::NoConsumable);
        }
        self.play(&run, node, consumables, None, None, None)
    }

    /// Skips the fight or Elite at `at` with Scout, spending a Step and a charge; fails like [`Game::choose_node`], with [`Error::NotPicked`], [`Error::NoCharge`], or [`Error::NotPlayable`] if it is neither.
    pub fn scout(&mut self, at: NodeRef) -> Result<()> {
        let run = self.open_run()?;
        let state = self.playable(&run)?;
        let node = aimed(&run, &state, at)?;
        self.charged(&run, &state, Ability::Scout)?;
        if !matches!(
            state.map[state.played.len()][node],
            NodeKind::Fight | NodeKind::Elite
        ) {
            return Err(Error::NotPlayable);
        }
        self.play(&run, node, &[], None, None, Some(Ability::Scout))
    }

    /// Turns the Node at `at` into a rest with Burrow, spending a charge but no Step; fails like [`Game::choose_node`] without needing a Step, with [`Error::NotPicked`], [`Error::NoCharge`], or [`Error::NotPlayable`] if it is a rest or the Boss.
    pub fn burrow(&mut self, at: NodeRef) -> Result<()> {
        let run = self.open_run()?;
        let state = self.playable(&run)?;
        let node = aimed(&run, &state, at)?;
        self.charged(&run, &state, Ability::Burrow)?;
        let layer = state.played.len();
        if matches!(state.map[layer][node], NodeKind::Rest | NodeKind::Boss) {
            return Err(Error::NotPlayable);
        }
        self.spend_charge(&run, layer, node, Ability::Burrow)
    }

    /// Records a use of `ability` at `node` of `layer` in `run`, the Run the caller validated against; fails with [`Error::Stale`] once it closed.
    fn spend_charge(
        &mut self,
        run: &store::StoredRun,
        layer: usize,
        node: usize,
        ability: Ability,
    ) -> Result<()> {
        // The Run may have closed on Monday 04:00 since the caller opened it.
        if self.today()? >= run.closes_on {
            return Err(Error::Stale);
        }
        let recorded_at = self.clock.now().to_utc();
        Ok(self
            .store
            .insert_ability_use(run.id, layer, node, ability.key(), recorded_at)?)
    }

    /// Fails with [`Error::NotPicked`] unless `ability` is `run`'s, or [`Error::NoCharge`] once its charges are spent.
    fn charged(&self, run: &store::StoredRun, state: &RunState, ability: Ability) -> Result<()> {
        if self.store.ability(run.id)? != Some(ability.key().to_string()) {
            return Err(Error::NotPicked);
        }
        if state.charges == 0 {
            return Err(Error::NoCharge);
        }
        Ok(())
    }

    /// Records a play in `run`, the Run the caller validated against.
    fn play(
        &mut self,
        run: &store::StoredRun,
        node: usize,
        consumables: &[fight::Consumable],
        upgrade: Option<usize>,
        event: Option<(usize, u32)>,
        ability: Option<Ability>,
    ) -> Result<()> {
        let today = self.today()?;
        let plays = self.store.plays(run.id)?;
        // The Run may have closed on Monday 04:00 since the caller opened it.
        if today >= run.closes_on {
            return Err(Error::Stale);
        }
        if self.state(run)?.hp == 0 {
            return Err(Error::RunClosed);
        }
        if steps_left(run, &plays, today) == 0 {
            return Err(Error::NoStep);
        }
        let recorded_at = self.clock.now().to_utc();
        let keys: Vec<&str> = consumables
            .iter()
            .map(|c| Goods::Consumable(*c).key())
            .collect();
        Ok(self.store.insert_play(
            run.id,
            plays.len(),
            node,
            &keys,
            upgrade,
            event,
            ability.map(Ability::key),
            today,
            recorded_at,
        )?)
    }

    /// The Preview of the `node`th Node of the next layer with the `consumables` toggled on; fails with [`Error::RunClosed`], or [`Error::NotPlayable`] if it is not a fight, an Elite or the Boss.
    pub fn preview(&mut self, node: usize, consumables: &[fight::Consumable]) -> Result<Preview> {
        let run = self.open_run()?;
        let state = self.playable(&run)?;
        let layer = state.played.len();
        let map = &state.map;
        if !matches!(
            map[layer][node],
            NodeKind::Fight | NodeKind::Elite | NodeKind::Boss
        ) {
            return Err(Error::NotPlayable);
        }
        let enemy = run::foe(run.seed, map, layer, node);
        let fight = fight::resolve(&run::hero(state.hp), &enemy, &state.items, consumables);
        Ok(Preview { enemy, fight })
    }

    /// The stock of the shop the Hero stands at, which stays open until the next Node is chosen; fails with [`Error::NotAtShop`].
    pub fn shop(&mut self) -> Result<Vec<Offer>> {
        let run = self.open_run()?;
        let state = self.state(&run)?;
        let Some(layer) = state.played.len().checked_sub(1) else {
            return Err(Error::NotAtShop);
        };
        let node = state.played[layer].node;
        if state.map[layer][node] != NodeKind::Shop {
            return Err(Error::NotAtShop);
        }
        let stock = state.stock(layer);
        Ok(run::shop(run.seed, &self.pool(&run)?, layer, node, stock)
            .into_iter()
            .enumerate()
            .map(|(at, goods)| Offer {
                goods,
                price: goods.price(),
                sold: state.bought.contains(&(layer, stock, at)),
            })
            .collect())
    }

    /// Rerolls the stock of the shop the Hero stands at with Haggle, spending a charge; fails with [`Error::NotAtShop`], [`Error::NotPicked`], [`Error::NoCharge`], or [`Error::Stale`] once the Run closed.
    pub fn haggle(&mut self) -> Result<()> {
        let run = self.open_run()?;
        let state = self.state(&run)?;
        let Some(layer) = state.played.len().checked_sub(1) else {
            return Err(Error::NotAtShop);
        };
        let node = state.played[layer].node;
        if state.map[layer][node] != NodeKind::Shop {
            return Err(Error::NotAtShop);
        }
        self.charged(&run, &state, Ability::Haggle)?;
        self.spend_charge(&run, layer, node, Ability::Haggle)
    }

    /// The 3 rewards of the fight or Elite the Hero just won, open until one is picked or the next Node is chosen; fails with [`Error::NoReward`].
    pub fn rewards(&mut self) -> Result<Vec<Reward>> {
        let run = self.open_run()?;
        let state = self.state(&run)?;
        Ok(offered(&run, &self.pool(&run)?, &state)?.1)
    }

    /// Takes the `reward`th reward of the fight or Elite the Hero just won; fails with [`Error::NoReward`], [`Error::SlotsFull`] or [`Error::FreezeCap`].
    pub fn pick_reward(&mut self, reward: usize) -> Result<()> {
        let run = self.open_run()?;
        let state = self.state(&run)?;
        let (layer, rewards) = offered(&run, &self.pool(&run)?, &state)?;
        let reward = rewards[reward];
        if matches!(reward, Reward::Item(_)) && state.items.len() >= balance::ITEM_SLOTS {
            return Err(Error::SlotsFull);
        }
        if reward == Reward::Freeze && self.store.freezes()? >= balance::FREEZE_CAP {
            return Err(Error::FreezeCap);
        }
        let recorded_at = self.clock.now().to_utc();
        Ok(self
            .store
            .insert_reward(run.id, layer, reward.key(), recorded_at)?)
    }

    /// Buys the `offer`th offer of the shop the Hero stands at with the open Run's Gold; fails with [`Error::NotAtShop`], [`Error::SoldOut`], [`Error::SlotsFull`] or [`Error::NotEnoughGold`].
    pub fn buy(&mut self, offer: usize) -> Result<()> {
        let offers = self.shop()?;
        let run = self.open_run()?;
        let state = self.state(&run)?;
        let Offer { goods, price, sold } = offers[offer];
        if sold {
            return Err(Error::SoldOut);
        }
        if matches!(goods, Goods::Item(_)) && state.items.len() >= balance::ITEM_SLOTS {
            return Err(Error::SlotsFull);
        }
        if self.store.gold(run.id)? < price {
            return Err(Error::NotEnoughGold);
        }
        let recorded_at = self.clock.now().to_utc();
        let layer = state.played.len() - 1;
        Ok(self.store.buy(
            run.id,
            layer,
            state.stock(layer),
            offer,
            goods.key(),
            price,
            recorded_at,
        )?)
    }

    /// Buys a Freeze with the open Run's Gold; fails with [`Error::FreezeCap`] at the cap or [`Error::NotEnoughGold`].
    pub fn buy_freeze(&mut self) -> Result<()> {
        let run = self.open_run()?;
        if self.store.freezes()? >= balance::FREEZE_CAP {
            return Err(Error::FreezeCap);
        }
        if self.store.gold(run.id)? < balance::FREEZE_PRICE {
            return Err(Error::NotEnoughGold);
        }
        let recorded_at = self.clock.now().to_utc();
        Ok(self
            .store
            .buy_freeze(run.id, balance::FREEZE_PRICE, recorded_at)?)
    }

    /// Spends a Freeze on the newest miss breaking a Habit's Streak; fails with [`Error::NotRepairable`] or [`Error::NoFreeze`].
    pub fn repair_streak(&mut self, habit: HabitId) -> Result<()> {
        let today = self.today()?;
        let history = self.schedule_history(habit.0)?;
        let marks = self.store.marks(habit.0)?;
        let periods = ledger::periods(&history, &marks, today);
        let frozen = self.store.frozen_periods(habit.0)?;
        if !ledger::repairable(&periods, &frozen, today) {
            return Err(Error::NotRepairable);
        }
        if self.store.freezes()? == 0 {
            return Err(Error::NoFreeze);
        }
        let miss = &periods[ledger::break_at(&periods, &frozen).unwrap()];
        Ok(self.store.spend_freeze(habit.0, miss.end, today)?)
    }

    /// The Essence the player holds, paid by closed Runs and persisting across them.
    pub fn essence(&mut self) -> Result<u32> {
        self.open_run()?;
        Ok(self.store.essence()?)
    }

    /// Every Unlock in [`balance::UNLOCKS`] order, with whether it is owned.
    pub fn unlocks(&mut self) -> Result<Vec<UnlockRow>> {
        self.today()?;
        let owned = self.store.unlocks()?;
        Ok(balance::UNLOCKS
            .iter()
            .map(|(unlock, price)| UnlockRow {
                unlock: *unlock,
                price: *price,
                owned: owned.iter().any(|(key, _)| *key == unlock.key()),
            })
            .collect())
    }

    /// Buys the `unlock`th Unlock with Essence; an Item or event joins the open Run's pools if no Node was played in it yet, else from the next Run, a Node type always from the next Run since the open Run's map is already drawn, and a Tint can be picked at once. Fails with [`Error::SoldOut`] or [`Error::NotEnoughEssence`].
    pub fn buy_unlock(&mut self, unlock: usize) -> Result<()> {
        let run = self.open_run()?;
        let UnlockRow {
            unlock,
            price,
            owned,
        } = self.unlocks()?.swap_remove(unlock);
        if owned {
            return Err(Error::SoldOut);
        }
        if self.store.essence()? < price {
            return Err(Error::NotEnoughEssence);
        }
        // Run ids only grow by one, so the next Run's id is known before it opens.
        let from = if self.store.plays(run.id)?.is_empty() && !matches!(unlock, Unlock::Node(_)) {
            run.id
        } else {
            run.id + 1
        };
        let recorded_at = self.clock.now().to_utc();
        Ok(self
            .store
            .buy_unlock(&unlock.key(), price, from, recorded_at)?)
    }

    /// Ingests the inbox at `path`, keeping pi facts whose id is new; fails with [`Error::Inbox`] if it exists but cannot be read.
    pub fn ingest(&mut self, path: &Path) -> Result<()> {
        let facts = inbox::read(path).map_err(Error::Inbox)?;
        let ingested_at = self.clock.now().to_utc();
        for fact in facts {
            self.store.insert_pi_fact(&fact, ingested_at)?;
        }
        Ok(())
    }

    /// The Pet view.
    pub fn pet(&mut self) -> Result<PetView> {
        let xp = pet::xp(&self.store.pi_facts()?);
        let stage = pet::stage(xp);
        let seen_xp = self.store.seen_xp()?;
        Ok(PetView {
            name: balance::PET_NAME,
            abilities: balance::ABILITIES
                .iter()
                .zip(1..)
                .map(|(ability, opens_at)| AbilityRow {
                    ability: *ability,
                    stage: opens_at,
                    opened: stage >= opens_at,
                })
                .collect(),
            xp,
            stage,
            stage_xp: balance::STAGE_XP[stage as usize - 1],
            next_stage_xp: balance::STAGE_XP.get(stage as usize).copied(),
            seen_xp,
            seen_stage: pet::stage(seen_xp),
            tint: self
                .store
                .tint()?
                .map_or(balance::DEFAULT_TINT, |key| Tint::from_key(&key)),
            tints: self.tints()?,
        })
    }

    /// Picks the Tint the Pet is drawn with from now on; fails with [`Error::TintLocked`] unless it is owned.
    pub fn pick_tint(&mut self, tint: Tint) -> Result<()> {
        if !self.tints()?.iter().any(|t| t.tint == tint && t.owned) {
            return Err(Error::TintLocked);
        }
        Ok(self.store.set_tint(tint.key())?)
    }

    /// The default Tint, always owned, then each Tint Unlock with whether it is owned.
    fn tints(&self) -> Result<Vec<TintRow>> {
        let owned = self.store.unlocks()?;
        let default = TintRow {
            tint: balance::DEFAULT_TINT,
            owned: true,
        };
        Ok(std::iter::once(default)
            .chain(
                balance::UNLOCKS
                    .iter()
                    .filter_map(|(unlock, _)| match unlock {
                        Unlock::Tint(tint) => Some(TintRow {
                            tint: *tint,
                            owned: owned.iter().any(|(key, _)| *key == unlock.key()),
                        }),
                        _ => None,
                    }),
            )
            .collect())
    }

    /// Records the Pet's current XP as seen, so XP that arrives later counts as new.
    pub fn see_pet(&mut self) -> Result<()> {
        let xp = pet::xp(&self.store.pi_facts()?);
        Ok(self.store.set_seen_xp(xp)?)
    }

    /// The Freezes the player holds, which persist across Runs.
    pub fn freezes(&mut self) -> Result<u32> {
        self.today()?;
        Ok(self.store.freezes()?)
    }

    /// Dev mode only: adds `amount` Gold to the open Run, as if earned.
    #[cfg(debug_assertions)]
    pub fn grant_gold(&mut self, amount: u32) -> Result<()> {
        let run = self.open_run()?;
        let recorded_at = self.clock.now().to_utc();
        Ok(self.store.insert_gold(run.id, amount, recorded_at)?)
    }

    /// Dev mode only: adds `amount` Essence, tied to no Run.
    #[cfg(debug_assertions)]
    pub fn grant_essence(&mut self, amount: u32) -> Result<()> {
        self.open_run()?;
        let recorded_at = self.clock.now().to_utc();
        Ok(self.store.grant_essence(amount, recorded_at)?)
    }

    fn open_run(&mut self) -> Result<store::StoredRun> {
        let today = self.today()?;
        let opened_on = match self.store.latest_run()? {
            Some(run) if run.closes_on > today => {
                // Falling closes the Run at once, so it pays on the next look rather than on Monday.
                if self.state(&run)?.hp == 0 {
                    self.pay_essence(&run)?;
                }
                return Ok(run);
            }
            Some(run) => {
                self.pay_essence(&run)?;
                today.week(Weekday::Mon).first_day()
            }
            None => today,
        };
        let closes_on = calendar::next_monday(today);
        let seed = self.seeds.next_seed();
        let id = self.store.insert_run(opened_on, closes_on, seed)?;
        Ok(store::StoredRun {
            id,
            opened_on,
            closes_on,
            seed,
        })
    }

    /// `run`'s state while it has a next layer to play; fails with [`Error::RunClosed`] once the Hero fell or the Boss was fought.
    fn playable(&self, run: &store::StoredRun) -> Result<RunState> {
        let state = self.state(run)?;
        if state.hp == 0 || state.played.len() >= state.map.len() {
            return Err(Error::RunClosed);
        }
        Ok(state)
    }

    /// Pays `run`'s Essence at its close: distance, plus leftover Gold and the Boss bonus if beaten unless the Hero fell.
    fn pay_essence(&self, run: &store::StoredRun) -> Result<()> {
        let layers = self.store.plays(run.id)?.len();
        let mut essence = layers as u32 * balance::ESSENCE_PER_LAYER;
        if self.state(run)?.hp > 0 {
            essence += self.store.gold(run.id)? / balance::GOLD_PER_ESSENCE;
            if layers == run::map(run.seed, &self.pool(run)?).len() {
                essence += balance::BOSS_ESSENCE;
            }
        }
        let recorded_at = self.clock.now().to_utc();
        Ok(self.store.pay_essence(run.id, essence, recorded_at)?)
    }

    /// The Run's Hero rebuilt from its plays, purchases and spent Consumables.
    fn state(&self, run: &store::StoredRun) -> Result<RunState> {
        let purchases: Vec<(usize, usize, usize, Goods)> = self
            .store
            .purchases(run.id)?
            .into_iter()
            .map(|(layer, stock, offer, key)| (layer, stock, offer, Goods::from_key(&key)))
            .collect();
        let rewards = self.store.rewards(run.id)?;
        let plays = self.store.plays(run.id)?;
        let pool = self.pool(run)?;
        let events: Vec<(usize, Outcome)> = self
            .store
            .event_choices(run.id)?
            .into_iter()
            .map(|(layer, option)| {
                let event = run::event(run.seed, &pool, layer, plays[layer].0);
                (layer, balance::EVENTS[event].2[option].1)
            })
            .collect();
        // Goods gained in layer order, bought, picked as a reward or found at an event, so Item positions never shift.
        let mut gained: Vec<(usize, Goods)> = purchases
            .iter()
            .map(|(layer, _, _, goods)| (*layer, *goods))
            .chain(
                rewards
                    .iter()
                    .filter(|(_, key)| key != Reward::Freeze.key())
                    .map(|(layer, key)| (*layer, Goods::from_key(key))),
            )
            .chain(events.iter().flat_map(|(layer, outcome)| {
                outcome
                    .item
                    .map(Goods::Item)
                    .into_iter()
                    .chain(outcome.gain.iter().map(|c| Goods::Consumable(*c)))
                    .map(move |goods| (*layer, goods))
            }))
            .collect();
        gained.sort_by_key(|(layer, _)| *layer);
        let spent: Vec<(usize, fight::Consumable)> = self
            .store
            .spent_consumables(run.id)?
            .into_iter()
            .map(|(layer, key)| match Goods::from_key(&key) {
                Goods::Consumable(c) => (layer, c),
                Goods::Item(_) => unreachable!("an Item spent in a fight"),
            })
            .collect();
        let upgrades = self.store.upgrades(run.id)?;
        // Items gained or upgraded at a Node help from the next layer on.
        let items_before = |layer: usize| -> Vec<fight::Item> {
            let mut items: Vec<fight::Item> = gained
                .iter()
                .filter_map(|(at, goods)| match goods {
                    Goods::Item(item) if *at < layer => Some(*item),
                    _ => None,
                })
                .collect();
            for (_, item) in upgrades.iter().filter(|(at, _)| *at < layer) {
                items[*item] = items[*item].upgraded().unwrap();
            }
            items
        };
        let uses: Vec<(usize, usize, Ability)> = self
            .store
            .ability_uses(run.id)?
            .into_iter()
            .map(|(layer, node, key)| (layer, node, Ability::from_key(&key)))
            .collect();
        let mut map = run::map(run.seed, &pool);
        for (layer, node, _) in uses.iter().filter(|(_, _, a)| *a == Ability::Burrow) {
            map[*layer][*node] = NodeKind::Rest;
        }
        let played: Vec<run::Played> = plays
            .into_iter()
            .enumerate()
            .map(|(layer, (node, _))| run::Played {
                node,
                items: items_before(layer),
                consumables: spent
                    .iter()
                    .filter(|(at, _)| *at == layer)
                    .map(|(_, c)| *c)
                    .collect(),
                upgraded: upgrades.iter().any(|(at, _)| *at == layer),
                event: events
                    .iter()
                    .find(|(at, _)| *at == layer)
                    .map(|(_, outcome)| *outcome),
                scouted: uses.contains(&(layer, node, Ability::Scout)),
            })
            .collect();
        let consumables = balance::CONSUMABLES
            .iter()
            .map(|(c, _)| {
                let bought = gained
                    .iter()
                    .filter(|(_, g)| *g == Goods::Consumable(*c))
                    .count();
                let used = spent.iter().filter(|(_, s)| s == c).count()
                    + events
                        .iter()
                        .filter(|(_, outcome)| outcome.spend == Some(*c))
                        .count();
                (*c, (bought - used) as u32)
            })
            .filter(|(_, held)| *held > 0)
            .collect();
        Ok(RunState {
            hp: run::hero_hp(run.seed, &map, &played),
            items: items_before(usize::MAX),
            consumables,
            bought: purchases.iter().map(|(l, s, o, _)| (*l, *s, *o)).collect(),
            haggled: uses
                .iter()
                .filter(|(_, _, a)| *a == Ability::Haggle)
                .map(|(layer, _, _)| *layer)
                .collect(),
            rewarded: rewards.iter().map(|(l, _)| *l).collect(),
            charges: balance::ABILITY_CHARGES - uses.len() as u32,
            played,
            map,
        })
    }

    /// What `run` draws from: base content plus the Unlocks that joined its pools.
    fn pool(&self, run: &store::StoredRun) -> Result<run::Pool> {
        let joined: Vec<String> = self
            .store
            .unlocks()?
            .into_iter()
            .filter(|(_, from)| *from <= run.id)
            .map(|(key, _)| key)
            .collect();
        let open = |unlock: Unlock| {
            balance::UNLOCKS.iter().all(|(u, _)| *u != unlock) || joined.contains(&unlock.key())
        };
        Ok(run::Pool {
            items: balance::ITEMS
                .iter()
                .map(|(item, _)| *item)
                .filter(|item| open(Unlock::Item(*item)))
                .collect(),
            events: (0..balance::EVENTS.len())
                .filter(|e| open(Unlock::Event(balance::EVENTS[*e].0)))
                .collect(),
            nodes: balance::NODE_WEIGHTS
                .iter()
                .copied()
                .filter(|(kind, _)| open(Unlock::Node(*kind)))
                .collect(),
        })
    }

    fn schedule_history(&self, habit: i64) -> Result<Vec<(NaiveDate, Schedule)>> {
        Ok(self
            .store
            .schedules(habit)?
            .into_iter()
            .map(|(from, key)| (from, Schedule::from_key(&key)))
            .collect())
    }

    /// Today's Game date, which never goes backwards when the clock does; closing periods spend Freezes as it moves on.
    pub fn today(&mut self) -> Result<NaiveDate> {
        let now = calendar::game_date(self.clock.now());
        match self.store.last_seen_game_date()? {
            Some(seen) if seen >= now => Ok(seen),
            seen => {
                self.store.set_last_seen_game_date(now)?;
                if let Some(seen) = seen {
                    self.spend_freezes_on_misses(seen, now)?;
                }
                Ok(now)
            }
        }
    }

    /// Spends Freezes, oldest miss first, on the periods that closed after `seen` with a Streak to protect.
    fn spend_freezes_on_misses(&mut self, seen: NaiveDate, today: NaiveDate) -> Result<()> {
        let mut misses = vec![];
        for habit in self.store.habits()? {
            let history = self.schedule_history(habit.id)?;
            let marks = self.store.marks(habit.id)?;
            for period in ledger::periods(&history, &marks, today) {
                if period.closed && !period.fulfilled && period.end >= seen {
                    misses.push((period.end, habit.id));
                }
            }
        }
        misses.sort();
        for (end, habit) in misses {
            if self.store.freezes()? == 0 {
                break;
            }
            let history = self.schedule_history(habit)?;
            let marks = self.store.marks(habit)?;
            let periods = ledger::periods(&history, &marks, today);
            let frozen = self.store.frozen_periods(habit)?;
            let behind = periods.iter().position(|p| p.end == end).unwrap() + 1;
            if ledger::streak(&periods[behind..], &frozen) > 0 {
                self.store.spend_freeze(habit, end, today)?;
            }
        }
        Ok(())
    }
}

/// The open Run's Hero as rebuilt from raw facts.
struct RunState {
    played: Vec<run::Played>,
    hp: u32,
    items: Vec<fight::Item>,
    consumables: Vec<(fight::Consumable, u32)>,
    /// Shop offers bought, as `(layer, stock, offer)`.
    bought: Vec<(usize, usize, usize)>,
    /// The layer of each Haggle use, one per shop reroll.
    haggled: Vec<usize>,
    /// Layers whose fight reward was picked.
    rewarded: Vec<usize>,
    /// Uses of the picked Ability left.
    charges: u32,
    /// The Run's map with the Nodes Burrow turned into rests.
    map: Vec<Vec<NodeKind>>,
}

impl RunState {
    /// How many times the shop in `layer` was rerolled, which picks its current stock.
    fn stock(&self, layer: usize) -> usize {
        self.haggled.iter().filter(|at| **at == layer).count()
    }
}

/// The position of `at` in the next layer of `run`; fails with [`Error::Stale`] if `at` was chosen in another Run or layer.
fn aimed(run: &store::StoredRun, state: &RunState, at: NodeRef) -> Result<usize> {
    if at.run != run.opened_on || at.layer != state.played.len() {
        return Err(Error::Stale);
    }
    Ok(at.node)
}

/// The layer of the fight or Elite the Hero just won in `run` with its rewards, while none is picked; fails with [`Error::NoReward`].
fn offered(
    run: &store::StoredRun,
    pool: &run::Pool,
    state: &RunState,
) -> Result<(usize, Vec<Reward>)> {
    let Some(layer) = state.played.len().checked_sub(1) else {
        return Err(Error::NoReward);
    };
    let node = state.played[layer].node;
    if state.hp == 0 || state.rewarded.contains(&layer) || state.played[layer].scouted {
        return Err(Error::NoReward);
    }
    match state.map[layer][node] {
        NodeKind::Fight => Ok((layer, run::rewards(run.seed, pool, layer, node))),
        NodeKind::Elite => Ok((layer, run::elite_rewards(run.seed, pool, layer, node))),
        _ => Err(Error::NoReward),
    }
}

/// Why the Hero in `state`, with `freezes` held, cannot take an event option with `outcome`, if it cannot.
fn refusal(state: &RunState, freezes: u32, outcome: &Outcome) -> Option<Error> {
    let held = |c| state.consumables.iter().any(|(h, _)| *h == c);
    if outcome.spend.is_some_and(|c| !held(c)) {
        return Some(Error::NoConsumable);
    }
    if outcome.hp < 0 && state.hp <= outcome.hp.unsigned_abs() {
        return Some(Error::NotEnoughHp);
    }
    if outcome.item.is_some() && state.items.len() >= balance::ITEM_SLOTS {
        return Some(Error::SlotsFull);
    }
    if outcome.freezes > 0 && freezes + outcome.freezes > balance::FREEZE_CAP {
        return Some(Error::FreezeCap);
    }
    None
}

/// The Gold `quest` pays completed `today`: by size plus the due-date bonus once matured, as S when created today.
fn quest_gold(quest: &store::StoredQuest, today: NaiveDate) -> u32 {
    if quest.created_on < today {
        let on_time = quest.due_on.is_some_and(|due| today <= due);
        balance::quest_gold(QuestSize::from_key(&quest.size))
            + if on_time { balance::QUEST_DUE_BONUS } else { 0 }
    } else {
        balance::quest_gold(QuestSize::S)
    }
}

fn steps_left(run: &store::StoredRun, plays: &[(usize, NaiveDate)], today: NaiveDate) -> u32 {
    let played_on: Vec<NaiveDate> = plays.iter().map(|(_, on)| *on).collect();
    run::steps(run.opened_on, today, &played_on)
}

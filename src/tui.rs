//! TUI: tabs, Today as home, the Habits screen with Quests, the add/edit wizard, the Play flow with fights, rewards, rests and events, and the Pet in its picked Tint, fed live from the pi inbox, over the Game core.

use std::error::Error;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use chrono::{Datelike, NaiveDate, TimeDelta, Weekday, WeekdaySet};
use habitrogue::fight::{Consumable, Fight, Item, Trait};
use habitrogue::{
    Ability, Game, Goods, HabitId, HabitRow, NodeKind, NodeRef, Offer, Outcome, PetView, Preview,
    QuestId, QuestRow, QuestSize, RestChoice, Reward, RunView, Schedule, Tint, TodayView, Unlock,
    UnlockRow, balance,
};
use ratatui::{
    DefaultTerminal, Frame,
    crossterm::event::{self, Event, KeyCode, KeyEventKind},
    layout::{Alignment, Constraint, Flex, Layout, Rect},
    style::{Color, Style, Stylize},
    symbols::border,
    text::{Line, Span},
    widgets::{Block, Clear, Paragraph, Wrap},
};

const TABS: [&str; 5] = ["Today", "Habits", "Run", "Pet", "Unlocks"];
const TODAY_TAB: usize = 0;
const HABITS_TAB: usize = 1;
const RUN_TAB: usize = 2;
const PET_TAB: usize = 3;
const UNLOCKS_TAB: usize = 4;
const WINDOW: usize = 8;
#[cfg(debug_assertions)]
const DEV_GOLD: u32 = 100;
#[cfg(debug_assertions)]
const DEV_ESSENCE: u32 = 25;
const ACCENT: Color = Color::Cyan;
const ASCII_BORDER: border::Set = border::Set {
    top_left: "+",
    top_right: "+",
    bottom_left: "+",
    bottom_right: "+",
    vertical_left: "|",
    vertical_right: "|",
    horizontal_top: "-",
    horizontal_bottom: "-",
};

const HIT_MS: u128 = 400;
const BAR_WIDTH: usize = 14;
const HERO_SPRITE: [&str; 5] = [
    "   ___     ",
    "  (o_o)    ",
    " /|___|\\=> ",
    "  |   |    ",
    " _/   \\_   ",
];
/// The Pet's look and name at each Stage, Stage 1 first; `o` marks the eyes.
const PET_STAGES: [([&str; 3], &str); 5] = [
    (["  .-.  ", " (o o) ", "  '-'  "], "Hatchling"),
    (["  ,_,  ", " (o.o) ", " /)_)~ "], "Sprout"),
    ([" \\,_,/ ", " (o.o) ", " /)_)~~"], "Scamp"),
    ([" \\,^,/ ", " {o.o} ", " /)_)~~"], "Warden"),
    (["/\\,^,/\\", " {o.o} ", "//)_)~~"], "Elder"),
];
/// How long the XP bar takes to fill after XP arrives.
const REACTION_MS: u128 = 2400;
/// How long a Stage-up plays.
const STAGE_UP_MS: u128 = 4000;
const PET_FRAME_MS: u128 = 400;

fn enemy_sprite(name: &str) -> [&'static str; 5] {
    match name {
        "Rat swarm" => [
            "            ",
            " ,~~.  ,~~. ",
            "(o  )>(o  )>",
            " `--'  `--' ",
            "  ~~    ~~  ",
        ],
        "Mud imp" => [
            "  \\_/   ",
            " (o o)~ ",
            " /|^|\\  ",
            "  / \\   ",
            " ^   ^  ",
        ],
        "Bog goblin" => [
            "  ^   ^  ",
            " (>.<)/  ",
            "/|=-=|\\  ",
            " |   |   ",
            "_d   b_  ",
        ],
        "Shell beetle" => [
            "   \\  /   ",
            "  .-==-.  ",
            " ( o  o ) ",
            " /'-..-'\\ ",
            "  /    \\  ",
        ],
        "Briar wolf" => [
            "  /\\_/\\     ",
            " ( o o )__  ",
            "  > ^ <   )~",
            "   || ||    ",
            "   '' ''    ",
        ],
        _ => [
            "   _[]_   ",
            "  [ ++ ]  ",
            " /|====|\\ ",
            "  | || |  ",
            "  _|  |_  ",
        ],
    }
}

fn trait_name(t: Trait) -> &'static str {
    match t {
        Trait::Fast => "fast",
        Trait::Armoured => "armoured",
        Trait::Thorns => "thorny",
    }
}

fn traits_label(traits: &[Trait]) -> String {
    traits
        .iter()
        .map(|t| trait_name(*t))
        .collect::<Vec<_>>()
        .join(", ")
}

fn trait_sentence(t: Trait) -> String {
    match t {
        Trait::Fast => "Fast: it strikes first.".to_string(),
        Trait::Armoured => "Armoured: your first hit does nothing.".to_string(),
        Trait::Thorns => format!(
            "Thorns: you take {} for every hit you land.",
            balance::THORNS_DAMAGE
        ),
    }
}

const KINDS: [&str; 3] = ["every day", "on fixed weekdays", "N times per week"];
const REPEATS: [&str; 2] = ["it repeats  (a Habit)", "just once  (a Quest)"];
/// Quest sizes with their felt-resistance anchors, smallest first.
const SIZES: [(QuestSize, &str); 3] = [
    (QuestSize::S, "S  I resist it a little"),
    (QuestSize::M, "M  I resist it quite a bit"),
    (QuestSize::L, "L  I really don't want to"),
];

enum Step {
    Name,
    Repeats,
    Kind,
    Days,
    Times,
    Size,
    Due,
}

enum Editing {
    Habit(HabitId),
    Quest(QuestId),
}

struct Wizard {
    editing: Option<Editing>,
    step: Step,
    name: String,
    quest: bool,
    kind: usize,
    days: WeekdaySet,
    day_cursor: Weekday,
    times: u8,
    size: usize,
    due: Option<NaiveDate>,
    today: NaiveDate,
    /// Why the last save was refused.
    notice: Option<String>,
}

impl Wizard {
    fn new(today: NaiveDate) -> Wizard {
        Wizard {
            editing: None,
            step: Step::Name,
            name: String::new(),
            quest: false,
            kind: 0,
            days: WeekdaySet::EMPTY,
            day_cursor: Weekday::Mon,
            times: 3,
            size: 0,
            due: None,
            today,
            notice: None,
        }
    }

    fn edit_habit(habit: &HabitRow, today: NaiveDate) -> Wizard {
        let mut wizard = Wizard {
            editing: Some(Editing::Habit(habit.id)),
            name: habit.name.clone(),
            ..Wizard::new(today)
        };
        match habit.schedule {
            Schedule::Weekdays(days) => (wizard.kind, wizard.days) = (1, days),
            Schedule::TimesPerWeek(times) => (wizard.kind, wizard.times) = (2, times),
            Schedule::EveryDay => {}
        }
        wizard
    }

    fn edit_quest(quest: &QuestRow, today: NaiveDate) -> Wizard {
        Wizard {
            editing: Some(Editing::Quest(quest.id)),
            name: quest.name.clone(),
            quest: true,
            size: SIZES.iter().position(|(s, _)| *s == quest.size).unwrap(),
            due: quest.due,
            ..Wizard::new(today)
        }
    }

    fn schedule(&self) -> Schedule {
        match self.kind {
            0 => Schedule::EveryDay,
            1 => Schedule::Weekdays(self.days),
            _ => Schedule::TimesPerWeek(self.times),
        }
    }

    /// Editing skips the question whether it repeats.
    fn skipped(&self) -> usize {
        usize::from(self.editing.is_some())
    }

    fn step_number(&self) -> usize {
        match self.step {
            Step::Name => 1,
            Step::Repeats => 2,
            Step::Kind | Step::Size => 3 - self.skipped(),
            Step::Days | Step::Times | Step::Due => 4 - self.skipped(),
        }
    }

    fn total_steps(&self) -> usize {
        let own = if self.quest || self.kind != 0 { 4 } else { 3 };
        own - self.skipped()
    }
}

enum Play {
    /// Picking the Ability the Pet brings into the Run, by its position among the opened ones.
    PickAbility(usize),
    Choose(usize),
    Rest {
        at: NodeRef,
        cursor: usize,
    },
    /// What a rest did, shown until the player heads home.
    Rested(String),
    /// The enemy Scout led the Hero around, shown until the player heads home.
    Scouted(&'static str),
    Event {
        at: NodeRef,
        event: habitrogue::Event,
        cursor: usize,
        /// Why the last choice was refused.
        notice: Option<String>,
    },
    /// The event played and the option taken, shown until the player heads home.
    Evented {
        name: &'static str,
        label: &'static str,
        outcome: Outcome,
    },
    Reward {
        cursor: usize,
        /// Why the last pick was refused.
        notice: Option<String>,
    },
    Fight {
        at: NodeRef,
        preview: Preview,
        /// The Consumables toggled on for this fight.
        toggled: Vec<Consumable>,
        /// Whether Scout is toggled on to skip this fight.
        scout: bool,
    },
    Shop {
        cursor: usize,
        /// Why the last purchase was refused.
        notice: Option<String>,
    },
    Animate {
        preview: Preview,
        started: Instant,
        hp_before: u32,
    },
}

struct App {
    game: Game,
    tab: usize,
    cursor: usize,
    /// What is still due today, Habits first, then Quests.
    today: TodayView,
    today_cursor: usize,
    day: usize,
    wizard: Option<Wizard>,
    confirm_delete: bool,
    habits: Vec<HabitRow>,
    /// The open Quests, listed below the Habits.
    quests: Vec<QuestRow>,
    run: RunView,
    freezes: u32,
    essence: u32,
    play: Option<Play>,
    /// The Preview of each Node in the next layer, for fight Nodes only.
    previews: Vec<Option<Preview>>,
    /// The stock of the shop the Hero stands at, if any.
    shop: Option<Vec<Offer>>,
    /// The rewards of the fight the Hero just won, while none is picked.
    rewards: Option<Vec<Reward>>,
    unlocks: Vec<UnlockRow>,
    unlock_cursor: usize,
    /// Why the last Unlock purchase was refused.
    unlock_notice: Option<String>,
    pet: PetView,
    /// The row picked in the Pet tab's Tints, by its position in [`PetView::tints`].
    tint_cursor: usize,
    inbox: PathBuf,
    /// The inbox size at the last ingest, so it is only read again once pi appends to it.
    inbox_len: Option<u64>,
    /// When the TUI started, the clock of the Pet's idle animation.
    opened: Instant,
    reaction: Option<Reaction>,
    #[cfg(debug_assertions)]
    dev: Option<Dev>,
}

/// The Pet reacting to XP that arrived since the player last saw it.
struct Reaction {
    /// The Pet when the reaction started; XP arriving later waits for the next reaction.
    pet: PetView,
    started: Instant,
}

impl Reaction {
    fn stage_up(&self) -> bool {
        self.pet.stage > self.pet.seen_stage
    }

    fn done(&self) -> bool {
        let length = if self.stage_up() {
            STAGE_UP_MS
        } else {
            REACTION_MS
        };
        self.started.elapsed().as_millis() >= length
    }

    /// The XP the bar shows now, filling from the XP last seen to the Pet's XP.
    fn shown_xp(&self) -> u32 {
        let t = self.started.elapsed().as_millis().min(REACTION_MS) as u32;
        let from = self.pet.seen_xp;
        from + (self.pet.xp - from) * t / REACTION_MS as u32
    }
}

/// Dev mode's clock and whether its panel is open.
#[cfg(debug_assertions)]
struct Dev {
    clock: crate::dev::DevClock,
    open: bool,
}

/// Runs the TUI until the player quits; fails on a terminal or Game error.
pub fn run(game: Game, inbox: PathBuf) -> Result<(), Box<dyn Error>> {
    start(app(game, inbox)?)
}

/// Runs the TUI in dev mode, with the dev panel driving `clock`; fails on a terminal or Game error.
#[cfg(debug_assertions)]
pub fn run_dev(
    game: Game,
    inbox: PathBuf,
    clock: crate::dev::DevClock,
) -> Result<(), Box<dyn Error>> {
    let mut app = app(game, inbox)?;
    app.dev = Some(Dev { clock, open: false });
    start(app)
}

fn app(mut game: Game, inbox: PathBuf) -> Result<App, Box<dyn Error>> {
    let run = game.run()?;
    let today = game.today_view()?;
    let pet = game.pet()?;
    Ok(App {
        game,
        tab: TODAY_TAB,
        cursor: 0,
        today,
        today_cursor: 0,
        day: WINDOW - 1,
        wizard: None,
        confirm_delete: false,
        habits: vec![],
        quests: vec![],
        run,
        freezes: 0,
        essence: 0,
        play: None,
        previews: vec![],
        shop: None,
        rewards: None,
        unlocks: vec![],
        unlock_cursor: 0,
        unlock_notice: None,
        pet,
        tint_cursor: 0,
        inbox,
        inbox_len: None,
        opened: Instant::now(),
        reaction: None,
        #[cfg(debug_assertions)]
        dev: None,
    })
}

fn start(mut app: App) -> Result<(), Box<dyn Error>> {
    let mut terminal = ratatui::init();
    let result = event_loop(&mut terminal, &mut app);
    ratatui::restore();
    result
}

fn event_loop(terminal: &mut DefaultTerminal, app: &mut App) -> Result<(), Box<dyn Error>> {
    loop {
        app.habits = app.game.habits()?;
        app.quests = app.game.quests()?;
        app.today = app.game.today_view()?;
        app.today_cursor = app
            .today_cursor
            .min((app.today.habits.len() + app.today.quests.len()).saturating_sub(1));
        let run = app.game.run()?;
        // A screen opened on a Run that has since closed points at Nodes and Items it no longer has.
        if run.opened_on != app.run.opened_on {
            app.play = None;
        }
        app.run = run;
        app.freezes = app.game.freezes()?;
        app.essence = app.game.essence()?;
        app.unlocks = app.game.unlocks()?;
        // Freezes spent at 04:00 change which options an open event allows.
        if let Some(Play::Event { at, event, .. }) = &mut app.play {
            *event = app.game.event(at.node())?;
        }
        app.previews = match app.run.map.get(app.run.layer) {
            Some(layer) => (0..layer.len())
                .map(|n| app.game.preview(n, &[]).ok())
                .collect(),
            None => vec![],
        };
        app.shop = app.game.shop().ok();
        app.rewards = app.game.rewards().ok();
        app.cursor = app
            .cursor
            .min((app.habits.len() + app.quests.len()).saturating_sub(1));
        let inbox_len = std::fs::metadata(&app.inbox).ok().map(|m| m.len());
        if inbox_len != app.inbox_len {
            // An unreadable inbox only holds back the Pet, and is tried again once it changes.
            match app.game.ingest(&app.inbox) {
                Err(habitrogue::Error::Inbox(_)) => {}
                result => result?,
            }
            app.inbox_len = inbox_len;
        }
        app.pet = app.game.pet()?;
        if app.reaction.as_ref().is_some_and(Reaction::done) {
            app.reaction = None;
        }
        // Only where the Pet is on screen, so XP arriving elsewhere waits for the player to look.
        let pet_shown = [TODAY_TAB, PET_TAB].contains(&app.tab) && app.play.is_none();
        if pet_shown && app.reaction.is_none() && app.pet.xp > app.pet.seen_xp {
            app.reaction = Some(Reaction {
                pet: app.game.pet()?,
                started: Instant::now(),
            });
            app.game.see_pet()?;
        }
        terminal.draw(|f| draw(f, app))?;
        let tick = if matches!(app.play, Some(Play::Animate { .. })) || app.reaction.is_some() {
            50
        } else {
            // Fast enough for the Pet's idle animation.
            PET_FRAME_MS as u64 / 2
        };
        if !event::poll(Duration::from_millis(tick))? {
            continue;
        }
        let Event::Key(key) = event::read()? else {
            continue;
        };
        if key.kind != KeyEventKind::Press {
            continue;
        }
        if !handle_key(app, key.code)? {
            return Ok(());
        }
    }
}

fn handle_key(app: &mut App, code: KeyCode) -> Result<bool, Box<dyn Error>> {
    if let Some(wizard) = app.wizard.take() {
        app.wizard = wizard_key(app, wizard, code)?;
        return Ok(true);
    }
    if let Some(play) = app.play.take() {
        app.play = play_key(app, play, code)?;
        return Ok(true);
    }
    if app.confirm_delete {
        app.confirm_delete = false;
        if code == KeyCode::Char('y') {
            match selected(&app.habits, &app.quests, app.cursor) {
                Some(Selected::Habit(habit)) => app.game.delete_habit(habit.id)?,
                Some(Selected::Quest(quest)) => app.game.delete_quest(quest.id)?,
                None => {}
            }
        }
        return Ok(true);
    }
    #[cfg(debug_assertions)]
    if let Some(open) = app.dev.as_ref().map(|dev| dev.open) {
        match code {
            // `º` sits where US keyboards have the backtick, which Spanish layouts make a dead key.
            KeyCode::Char('`' | 'º') => app.dev.as_mut().unwrap().open = !open,
            KeyCode::Esc if open => app.dev.as_mut().unwrap().open = false,
            _ if open => dev_key(app, code)?,
            _ => return main_key(app, code),
        }
        return Ok(true);
    }
    main_key(app, code)
}

/// Applies a dev panel action: `n` next day, `c` Run close, `g` Gold, `e` Essence.
#[cfg(debug_assertions)]
fn dev_key(app: &mut App, code: KeyCode) -> Result<(), Box<dyn Error>> {
    let clock = &app.dev.as_ref().unwrap().clock;
    match code {
        KeyCode::Char('n') => clock.jump_to(app.game.today()? + TimeDelta::days(1))?,
        KeyCode::Char('c') => clock.jump_to(app.run.closes_on)?,
        KeyCode::Char('g') => app.game.grant_gold(DEV_GOLD)?,
        KeyCode::Char('e') => app.game.grant_essence(DEV_ESSENCE)?,
        _ => {}
    }
    Ok(())
}

fn main_key(app: &mut App, code: KeyCode) -> Result<bool, Box<dyn Error>> {
    match code {
        KeyCode::Char('q') => return Ok(false),
        KeyCode::Tab => app.tab = (app.tab + 1) % TABS.len(),
        KeyCode::BackTab => app.tab = (app.tab + TABS.len() - 1) % TABS.len(),
        KeyCode::Char(c @ '1'..='5') => app.tab = c as usize - '1' as usize,
        KeyCode::Char('p') if [TODAY_TAB, RUN_TAB].contains(&app.tab) && can_play(&app.run) => {
            app.play = Some(if app.run.layer == 0 && app.run.ability.is_none() {
                Play::PickAbility(0)
            } else {
                Play::Choose(0)
            })
        }
        KeyCode::Char('r') if [TODAY_TAB, RUN_TAB].contains(&app.tab) && app.rewards.is_some() => {
            app.play = Some(Play::Reward {
                cursor: 0,
                notice: None,
            })
        }
        KeyCode::Char('s') if [TODAY_TAB, RUN_TAB].contains(&app.tab) && app.shop.is_some() => {
            app.play = Some(Play::Shop {
                cursor: 0,
                notice: None,
            })
        }
        _ if app.tab == TODAY_TAB => today_key(app, code)?,
        _ if app.tab == HABITS_TAB => habits_key(app, code)?,
        _ if app.tab == UNLOCKS_TAB => unlocks_key(app, code)?,
        _ if app.tab == PET_TAB => pet_key(app, code)?,
        _ => {}
    }
    Ok(true)
}

/// The Habit or Quest under the cursor of the Habits tab.
enum Selected<'a> {
    Habit(&'a HabitRow),
    Quest(&'a QuestRow),
}

fn selected<'a>(
    habits: &'a [HabitRow],
    quests: &'a [QuestRow],
    cursor: usize,
) -> Option<Selected<'a>> {
    match habits.get(cursor) {
        Some(habit) => Some(Selected::Habit(habit)),
        None => quests.get(cursor - habits.len()).map(Selected::Quest),
    }
}

fn habits_key(app: &mut App, code: KeyCode) -> Result<(), Box<dyn Error>> {
    let today = app.game.today()?;
    let selected = selected(&app.habits, &app.quests, app.cursor);
    let habit = match selected {
        Some(Selected::Habit(habit)) => Some(habit),
        _ => None,
    };
    match code {
        KeyCode::Up | KeyCode::Char('k') => app.cursor = app.cursor.saturating_sub(1),
        KeyCode::Down | KeyCode::Char('j') => app.cursor += 1,
        KeyCode::Left | KeyCode::Char('h') => app.day = app.day.saturating_sub(1),
        KeyCode::Right | KeyCode::Char('l') => app.day = (app.day + 1).min(WINDOW - 1),
        KeyCode::Char('a') => app.wizard = Some(Wizard::new(today)),
        KeyCode::Char('e') => {
            app.wizard = match selected {
                Some(Selected::Habit(habit)) => Some(Wizard::edit_habit(habit, today)),
                Some(Selected::Quest(quest)) => Some(Wizard::edit_quest(quest, today)),
                None => None,
            }
        }
        KeyCode::Char('d') if selected.is_some() => app.confirm_delete = true,
        KeyCode::Char(' ') => match selected {
            Some(Selected::Habit(habit)) => {
                let date = habit.days[app.day].date;
                match app.game.mark_habit_done(habit.id, date) {
                    Err(habitrogue::Error::OutsideWindow) => {}
                    result => result?,
                }
            }
            Some(Selected::Quest(quest)) => app.game.complete_quest(quest.id)?,
            None => {}
        },
        KeyCode::Char('f') => match app.game.buy_freeze() {
            Err(habitrogue::Error::NotEnoughGold | habitrogue::Error::FreezeCap) => {}
            result => result?,
        },
        KeyCode::Char('r') => {
            if let Some(habit) = habit {
                match app.game.repair_streak(habit.id) {
                    Err(habitrogue::Error::NotRepairable | habitrogue::Error::NoFreeze) => {}
                    result => result?,
                }
            }
        }
        _ => {}
    }
    Ok(())
}

fn today_key(app: &mut App, code: KeyCode) -> Result<(), Box<dyn Error>> {
    match code {
        KeyCode::Up | KeyCode::Char('k') => app.today_cursor = app.today_cursor.saturating_sub(1),
        KeyCode::Down | KeyCode::Char('j') => app.today_cursor += 1,
        KeyCode::Char(' ') => {
            let habits = &app.today.habits;
            match habits.get(app.today_cursor) {
                Some(habit) => {
                    let today = app.game.today()?;
                    app.game.mark_habit_done(habit.id, today)?
                }
                None => {
                    if let Some(quest) = app.today.quests.get(app.today_cursor - habits.len()) {
                        app.game.complete_quest(quest.id)?
                    }
                }
            }
        }
        _ => {}
    }
    Ok(())
}

fn unlocks_key(app: &mut App, code: KeyCode) -> Result<(), Box<dyn Error>> {
    match code {
        KeyCode::Up | KeyCode::Char('k') => app.unlock_cursor = app.unlock_cursor.saturating_sub(1),
        KeyCode::Down | KeyCode::Char('j') => {
            app.unlock_cursor = (app.unlock_cursor + 1).min(app.unlocks.len() - 1)
        }
        KeyCode::Enter | KeyCode::Char(' ') => {
            app.unlock_notice = match app.game.buy_unlock(app.unlock_cursor) {
                Err(e @ (habitrogue::Error::NotEnoughEssence | habitrogue::Error::SoldOut)) => {
                    Some(e.to_string())
                }
                result => result.map(|_| None)?,
            }
        }
        _ => {}
    }
    Ok(())
}

fn pet_key(app: &mut App, code: KeyCode) -> Result<(), Box<dyn Error>> {
    match code {
        KeyCode::Up | KeyCode::Char('k') => app.tint_cursor = app.tint_cursor.saturating_sub(1),
        KeyCode::Down | KeyCode::Char('j') => {
            app.tint_cursor = (app.tint_cursor + 1).min(app.pet.tints.len() - 1)
        }
        KeyCode::Enter | KeyCode::Char(' ') => {
            // A locked Tint shows as locked, so picking it does nothing.
            match app.game.pick_tint(app.pet.tints[app.tint_cursor].tint) {
                Err(habitrogue::Error::TintLocked) => {}
                result => result?,
            }
        }
        _ => {}
    }
    Ok(())
}

fn can_play(run: &RunView) -> bool {
    !run.closed && run.steps > 0 && run.layer < run.map.len()
}

/// Whether `ability` is the Run's and has a charge left.
fn usable(run: &RunView, ability: Ability) -> bool {
    run.ability == Some(ability) && run.charges > 0
}

/// Whether Scout can skip the `node`th Node of the next layer.
fn can_scout(run: &RunView, node: usize) -> bool {
    usable(run, Ability::Scout)
        && matches!(run.map[run.layer][node], NodeKind::Fight | NodeKind::Elite)
}

fn opened_abilities(pet: &PetView) -> Vec<Ability> {
    pet.abilities
        .iter()
        .filter(|a| a.opened)
        .map(|a| a.ability)
        .collect()
}

/// Hits shown so far by an animation started at `started`, all of them once it has run out.
fn shown_hits(fight: &Fight, started: Instant) -> usize {
    ((started.elapsed().as_millis() / HIT_MS) as usize).min(fight.hits.len())
}

fn play_key(app: &mut App, play: Play, code: KeyCode) -> Result<Option<Play>, Box<dyn Error>> {
    let cursor = match play {
        Play::Choose(cursor) => cursor,
        Play::PickAbility(cursor) => {
            let opened = opened_abilities(&app.pet);
            return Ok(match code {
                KeyCode::Esc => None,
                KeyCode::Left | KeyCode::Char('h') => {
                    Some(Play::PickAbility(cursor.saturating_sub(1)))
                }
                KeyCode::Right | KeyCode::Char('l') => {
                    Some(Play::PickAbility((cursor + 1).min(opened.len() - 1)))
                }
                KeyCode::Enter => match app.game.pick_ability(opened[cursor]) {
                    Err(habitrogue::Error::RunStarted) => Some(Play::Choose(0)),
                    result => result.map(|_| Some(Play::Choose(0)))?,
                },
                _ => Some(play),
            });
        }
        Play::Rest { at, cursor } => {
            let choices = rest_choices(&app.run);
            return Ok(match code {
                KeyCode::Esc => Some(Play::Choose(at.node())),
                KeyCode::Left | KeyCode::Char('h') => Some(Play::Rest {
                    at,
                    cursor: cursor.saturating_sub(1),
                }),
                KeyCode::Right | KeyCode::Char('l') => Some(Play::Rest {
                    at,
                    cursor: (cursor + 1).min(choices.len() - 1),
                }),
                KeyCode::Enter => {
                    let Some(&choice) = choices.get(cursor) else {
                        return Ok(Some(Play::Rest { at, cursor: 0 }));
                    };
                    match app.game.choose_rest(at, choice) {
                        Err(
                            habitrogue::Error::NoStep
                            | habitrogue::Error::NotPlayable
                            | habitrogue::Error::AlreadyUpgraded,
                        ) => return Ok(Some(Play::Rest { at, cursor: 0 })),
                        Err(habitrogue::Error::Stale) => return Ok(None),
                        result => result?,
                    }
                    Some(Play::Rested(match choice {
                        RestChoice::Heal => format!(
                            "You rest. +{} HP",
                            app.game.run()?.hero.hp - app.run.hero.hp
                        ),
                        RestChoice::Upgrade(at) => {
                            let item = app.run.items[at];
                            format!(
                                "Your {} is now {}",
                                item.name(),
                                item.upgraded().unwrap().name()
                            )
                        }
                    }))
                }
                _ => Some(play),
            });
        }
        Play::Event {
            at,
            event,
            cursor,
            notice,
        } => {
            let options = event.options.len();
            return Ok(match code {
                KeyCode::Esc => Some(Play::Choose(at.node())),
                KeyCode::Up | KeyCode::Char('k') => Some(Play::Event {
                    at,
                    event,
                    cursor: cursor.saturating_sub(1),
                    notice: None,
                }),
                KeyCode::Down | KeyCode::Char('j') => Some(Play::Event {
                    at,
                    event,
                    cursor: (cursor + 1).min(options - 1),
                    notice: None,
                }),
                KeyCode::Enter => match app.game.choose_event(at, cursor) {
                    Ok(()) => Some(Play::Evented {
                        name: event.name,
                        label: event.options[cursor].label,
                        outcome: event.options[cursor].outcome,
                    }),
                    Err(
                        e @ (habitrogue::Error::NoStep
                        | habitrogue::Error::NoConsumable
                        | habitrogue::Error::NotEnoughHp
                        | habitrogue::Error::SlotsFull
                        | habitrogue::Error::FreezeCap),
                    ) => Some(Play::Event {
                        at,
                        event,
                        cursor,
                        notice: Some(e.to_string()),
                    }),
                    Err(habitrogue::Error::Stale) => None,
                    Err(e) => return Err(e.into()),
                },
                _ => Some(Play::Event {
                    at,
                    event,
                    cursor,
                    notice,
                }),
            });
        }
        Play::Rested(_) | Play::Scouted(_) | Play::Evented { .. } => {
            if code == KeyCode::Enter {
                app.tab = TODAY_TAB;
                return Ok(None);
            }
            return Ok(Some(play));
        }
        Play::Reward { cursor, notice } => {
            let rewards = app.rewards.as_ref().map_or(0, |r| r.len());
            return Ok(match code {
                KeyCode::Esc => {
                    app.tab = TODAY_TAB;
                    None
                }
                KeyCode::Left | KeyCode::Char('h') => Some(Play::Reward {
                    cursor: cursor.saturating_sub(1),
                    notice: None,
                }),
                KeyCode::Right | KeyCode::Char('l') => Some(Play::Reward {
                    cursor: (cursor + 1).min(rewards.saturating_sub(1)),
                    notice: None,
                }),
                KeyCode::Enter => match app.game.pick_reward(cursor) {
                    Ok(()) => {
                        app.tab = TODAY_TAB;
                        None
                    }
                    Err(e @ (habitrogue::Error::SlotsFull | habitrogue::Error::FreezeCap)) => {
                        Some(Play::Reward {
                            cursor,
                            notice: Some(e.to_string()),
                        })
                    }
                    Err(habitrogue::Error::NoReward) => {
                        app.tab = TODAY_TAB;
                        None
                    }
                    Err(e) => return Err(e.into()),
                },
                _ => Some(Play::Reward { cursor, notice }),
            });
        }
        Play::Fight {
            at,
            preview,
            mut toggled,
            scout,
        } => {
            let scout_key = char::from_digit(app.run.consumables.len() as u32 + 1, 10);
            return Ok(match code {
                KeyCode::Esc => Some(Play::Choose(at.node())),
                KeyCode::Char(c) if Some(c) == scout_key && can_scout(&app.run, at.node()) => {
                    Some(Play::Fight {
                        at,
                        preview,
                        toggled,
                        scout: !scout,
                    })
                }
                KeyCode::Enter if scout => match app.game.scout(at) {
                    Err(habitrogue::Error::Stale) => None,
                    result => {
                        result?;
                        Some(Play::Scouted(preview.enemy.name))
                    }
                },
                KeyCode::Enter => match app.game.choose_fight(at, &toggled) {
                    Err(habitrogue::Error::Stale) => None,
                    result => {
                        result?;
                        Some(Play::Animate {
                            preview,
                            started: Instant::now(),
                            hp_before: app.run.hero.hp,
                        })
                    }
                },
                KeyCode::Char(c @ '1'..='9') => {
                    if let Some((consumable, _)) =
                        app.run.consumables.get(c as usize - '1' as usize)
                    {
                        match toggled.iter().position(|t| t == consumable) {
                            Some(at) => {
                                toggled.remove(at);
                            }
                            None => toggled.push(*consumable),
                        }
                    }
                    Some(Play::Fight {
                        at,
                        preview: app.game.preview(at.node(), &toggled)?,
                        toggled,
                        scout,
                    })
                }
                _ => Some(Play::Fight {
                    at,
                    preview,
                    toggled,
                    scout,
                }),
            });
        }
        Play::Shop { cursor, notice } => {
            let offers = app.shop.as_ref().map_or(0, |s| s.len());
            return Ok(match code {
                KeyCode::Esc => {
                    app.tab = TODAY_TAB;
                    None
                }
                KeyCode::Up | KeyCode::Char('k') => Some(Play::Shop {
                    cursor: cursor.saturating_sub(1),
                    notice: None,
                }),
                KeyCode::Down | KeyCode::Char('j') => Some(Play::Shop {
                    cursor: (cursor + 1).min(offers.saturating_sub(1)),
                    notice: None,
                }),
                KeyCode::Char('r') if usable(&app.run, Ability::Haggle) => {
                    match app.game.haggle() {
                        Err(habitrogue::Error::Stale) => None,
                        result => result.map(|_| {
                            Some(Play::Shop {
                                cursor,
                                notice: None,
                            })
                        })?,
                    }
                }
                KeyCode::Enter => match app.game.buy(cursor) {
                    Ok(()) => Some(Play::Shop {
                        cursor,
                        notice: None,
                    }),
                    Err(
                        e @ (habitrogue::Error::SoldOut
                        | habitrogue::Error::SlotsFull
                        | habitrogue::Error::NotEnoughGold),
                    ) => Some(Play::Shop {
                        cursor,
                        notice: Some(e.to_string()),
                    }),
                    Err(e) => return Err(e.into()),
                },
                _ => Some(Play::Shop { cursor, notice }),
            });
        }
        Play::Animate {
            preview,
            started,
            hp_before,
        } => {
            if shown_hits(&preview.fight, started) < preview.fight.hits.len() {
                // Moving the start back far enough shows every hit at once.
                let skipped = Instant::now() - Duration::from_secs(3600);
                return Ok(Some(Play::Animate {
                    preview,
                    started: if code == KeyCode::Char(' ') {
                        skipped
                    } else {
                        started
                    },
                    hp_before,
                }));
            }
            if code == KeyCode::Enter {
                if app.game.rewards().is_ok() {
                    return Ok(Some(Play::Reward {
                        cursor: 0,
                        notice: None,
                    }));
                }
                app.tab = TODAY_TAB;
                return Ok(None);
            }
            return Ok(Some(Play::Animate {
                preview,
                started,
                hp_before,
            }));
        }
    };
    let choices = app.run.map[app.run.layer].len();
    Ok(match code {
        KeyCode::Esc => None,
        KeyCode::Left | KeyCode::Char('h') => Some(Play::Choose(cursor.saturating_sub(1))),
        KeyCode::Right | KeyCode::Char('l') => Some(Play::Choose((cursor + 1).min(choices - 1))),
        KeyCode::Char('b') if usable(&app.run, Ability::Burrow) => {
            match app.game.burrow(app.run.node(cursor)) {
                Err(habitrogue::Error::NotPlayable) => Some(play),
                Err(habitrogue::Error::Stale) => None,
                result => result.map(|_| Some(play))?,
            }
        }
        KeyCode::Enter
            if matches!(
                app.run.map[app.run.layer][cursor],
                NodeKind::Fight | NodeKind::Elite | NodeKind::Boss
            ) =>
        {
            Some(Play::Fight {
                at: app.run.node(cursor),
                preview: app.game.preview(cursor, &[])?,
                toggled: vec![],
                scout: false,
            })
        }
        KeyCode::Enter if app.run.map[app.run.layer][cursor] == NodeKind::Shop => {
            match app.game.choose_node(app.run.node(cursor)) {
                Ok(()) => Some(Play::Shop {
                    cursor: 0,
                    notice: None,
                }),
                Err(habitrogue::Error::NoStep) => Some(play),
                Err(habitrogue::Error::Stale) => None,
                Err(e) => return Err(e.into()),
            }
        }
        KeyCode::Enter if app.run.map[app.run.layer][cursor] == NodeKind::Rest => {
            Some(Play::Rest {
                at: app.run.node(cursor),
                cursor: 0,
            })
        }
        KeyCode::Enter if app.run.map[app.run.layer][cursor] == NodeKind::Event => {
            Some(Play::Event {
                at: app.run.node(cursor),
                event: app.game.event(cursor)?,
                cursor: 0,
                notice: None,
            })
        }
        _ => Some(play),
    })
}

/// What the Hero can do at a rest: heal, or upgrade each Item not yet "+".
fn rest_choices(run: &RunView) -> Vec<RestChoice> {
    let mut choices = vec![RestChoice::Heal];
    for (at, item) in run.items.iter().enumerate() {
        if item.upgraded().is_some() {
            choices.push(RestChoice::Upgrade(at));
        }
    }
    choices
}

fn wizard_key(
    app: &mut App,
    mut wizard: Wizard,
    code: KeyCode,
) -> Result<Option<Wizard>, Box<dyn Error>> {
    if code == KeyCode::Esc {
        return Ok(None);
    }
    match (&wizard.step, code) {
        (Step::Name, KeyCode::Char(c)) => wizard.name.push(c),
        (Step::Name, KeyCode::Backspace) => {
            wizard.name.pop();
        }
        (Step::Name, KeyCode::Enter) if !wizard.name.trim().is_empty() => {
            wizard.step = match wizard.editing {
                None => Step::Repeats,
                Some(Editing::Habit(_)) => Step::Kind,
                Some(Editing::Quest(_)) => Step::Size,
            }
        }
        (Step::Repeats, KeyCode::Up | KeyCode::Char('k')) => wizard.quest = false,
        (Step::Repeats, KeyCode::Down | KeyCode::Char('j')) => wizard.quest = true,
        (Step::Repeats, KeyCode::Enter) => {
            wizard.step = if wizard.quest { Step::Size } else { Step::Kind }
        }
        (Step::Size, KeyCode::Up | KeyCode::Char('k')) => {
            wizard.size = wizard.size.saturating_sub(1)
        }
        (Step::Size, KeyCode::Down | KeyCode::Char('j')) => {
            wizard.size = (wizard.size + 1).min(SIZES.len() - 1)
        }
        (Step::Size, KeyCode::Enter) => wizard.step = Step::Due,
        (Step::Due, KeyCode::Left | KeyCode::Char('h')) => {
            wizard.due = match wizard.due {
                Some(due) if due != wizard.today => Some(due - TimeDelta::days(1)),
                _ => None,
            }
        }
        (Step::Due, KeyCode::Right | KeyCode::Char('l')) => {
            wizard.due = Some(
                wizard
                    .due
                    .map_or(wizard.today, |due| due + TimeDelta::days(1)),
            )
        }
        (Step::Due, KeyCode::Enter) => return submit(app, wizard),
        (Step::Kind, KeyCode::Up | KeyCode::Char('k')) => {
            wizard.kind = wizard.kind.saturating_sub(1)
        }
        (Step::Kind, KeyCode::Down | KeyCode::Char('j')) => {
            wizard.kind = (wizard.kind + 1).min(KINDS.len() - 1)
        }
        (Step::Kind, KeyCode::Enter) => match wizard.kind {
            0 => return submit(app, wizard),
            1 => wizard.step = Step::Days,
            _ => wizard.step = Step::Times,
        },
        (Step::Days, KeyCode::Left | KeyCode::Char('h')) => {
            if wizard.day_cursor != Weekday::Mon {
                wizard.day_cursor = wizard.day_cursor.pred()
            }
        }
        (Step::Days, KeyCode::Right | KeyCode::Char('l')) => {
            if wizard.day_cursor != Weekday::Sun {
                wizard.day_cursor = wizard.day_cursor.succ()
            }
        }
        (Step::Days, KeyCode::Char(' ')) => {
            if !wizard.days.remove(wizard.day_cursor) {
                wizard.days.insert(wizard.day_cursor);
            }
        }
        (Step::Days, KeyCode::Enter) if !wizard.days.is_empty() => return submit(app, wizard),
        (Step::Times, KeyCode::Left | KeyCode::Char('h')) => {
            wizard.times = (wizard.times - 1).max(1)
        }
        (Step::Times, KeyCode::Right | KeyCode::Char('l')) => {
            wizard.times = (wizard.times + 1).min(7)
        }
        (Step::Times, KeyCode::Enter) => return submit(app, wizard),
        _ => {}
    }
    Ok(Some(wizard))
}

fn submit(app: &mut App, mut wizard: Wizard) -> Result<Option<Wizard>, Box<dyn Error>> {
    let name = wizard.name.trim();
    let size = SIZES[wizard.size].0;
    match wizard.editing {
        Some(Editing::Habit(habit)) => app.game.edit_habit(habit, name, wizard.schedule())?,
        Some(Editing::Quest(quest)) => match app.game.edit_quest(quest, name, size, wizard.due) {
            Err(e @ habitrogue::Error::QuestLocked) => {
                // Back to the size, so both locked fields can be corrected without losing the draft.
                wizard.notice = Some(e.to_string());
                wizard.step = Step::Size;
                return Ok(Some(wizard));
            }
            result => result?,
        },
        None if wizard.quest => {
            app.game.add_quest(name, size, wizard.due)?;
            app.cursor = app.habits.len() + app.quests.len();
        }
        None => {
            app.game.add_habit(name, wizard.schedule())?;
            app.cursor = app.habits.len();
        }
    }
    Ok(None)
}

fn draw(f: &mut Frame, app: &App) {
    let [tabs, _, body, keys] = Layout::vertical([
        Constraint::Length(2),
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(f.area());
    let body = Layout::horizontal([Constraint::Max(80)])
        .flex(Flex::Center)
        .areas::<1>(body)[0];
    if let Some(play) = &app.play {
        draw_progress(f, &app.run, tabs);
        match play {
            Play::PickAbility(cursor) => draw_ability(f, app, *cursor, body),
            Play::Choose(cursor) => draw_choose(f, app, *cursor, body),
            Play::Rest { cursor, .. } => draw_rest(f, &app.run, *cursor, body),
            Play::Rested(text) => draw_rested(f, &app.run, text, body),
            Play::Scouted(enemy) => draw_scouted(f, app, enemy, body),
            Play::Event {
                event,
                cursor,
                notice,
                ..
            } => draw_event(f, event, *cursor, notice.as_deref(), body),
            Play::Evented {
                name,
                label,
                outcome,
            } => draw_evented(f, &app.run, name, label, outcome, body),
            Play::Reward { cursor, notice } => {
                draw_reward(f, app, *cursor, notice.as_deref(), body)
            }
            Play::Fight {
                at,
                preview,
                toggled,
                scout,
            } => draw_fight(
                f,
                &app.run,
                &app.pet,
                preview,
                app.run.hero.hp,
                None,
                toggled,
                can_scout(&app.run, at.node()).then_some(*scout),
                body,
            ),
            Play::Shop { cursor, notice } => draw_shop(f, app, *cursor, notice.as_deref(), body),
            Play::Animate {
                preview,
                started,
                hp_before,
            } => draw_fight(
                f,
                &app.run,
                &app.pet,
                preview,
                *hp_before,
                Some(shown_hits(&preview.fight, *started)),
                &[],
                None,
                body,
            ),
        }
        let hint: &[(&str, &str)] = match play {
            Play::PickAbility(_) => &[
                ("left/right", "choose"),
                ("enter", "bring"),
                ("esc", "back"),
            ],
            Play::Choose(_) if usable(&app.run, Ability::Burrow) => &[
                ("left/right", "choose"),
                ("enter", "go"),
                ("b", "burrow"),
                ("esc", "back"),
            ],
            Play::Choose(_) => &[("left/right", "choose"), ("enter", "go"), ("esc", "back")],
            Play::Rest { .. } => &[("left/right", "choose"), ("enter", "take"), ("esc", "back")],
            Play::Rested(_) | Play::Scouted(_) | Play::Evented { .. } => &[("enter", "home")],
            Play::Event { .. } => &[("up/down", "choose"), ("enter", "take"), ("esc", "back")],
            Play::Reward { .. } => &[
                ("left/right", "choose"),
                ("enter", "take"),
                ("esc", "leave"),
            ],
            Play::Fight { at, .. }
                if !app.run.consumables.is_empty() || can_scout(&app.run, at.node()) =>
            {
                &[("1-9", "toggle"), ("enter", "fight"), ("esc", "back")]
            }
            Play::Fight { .. } => &[("enter", "fight"), ("esc", "back")],
            Play::Shop { .. } if usable(&app.run, Ability::Haggle) => &[
                ("up/down", "choose"),
                ("enter", "buy"),
                ("r", "haggle"),
                ("esc", "leave"),
            ],
            Play::Shop { .. } => &[("up/down", "choose"), ("enter", "buy"), ("esc", "leave")],
            Play::Animate {
                preview, started, ..
            } if shown_hits(&preview.fight, *started) < preview.fight.hits.len() => {
                &[("space", "skip")]
            }
            Play::Animate { preview, .. } if preview.fight.won => &[("enter", "reward")],
            Play::Animate { .. } => &[("enter", "home")],
        };
        draw_hint(f, hint, keys);
        return;
    }
    draw_tabs(f, app, tabs);
    match app.tab {
        TODAY_TAB => draw_today(f, app, body),
        HABITS_TAB => draw_habits(f, app, body),
        RUN_TAB => draw_run(f, &app.run, body),
        PET_TAB => draw_pet(f, app, body),
        UNLOCKS_TAB => draw_unlocks(f, app, body),
        _ => {}
    }
    if let Some(wizard) = &app.wizard {
        draw_wizard(f, wizard, body);
    }
    #[cfg(debug_assertions)]
    if let Some(dev) = app.dev.as_ref().filter(|dev| dev.open) {
        draw_dev(f, dev, body);
        draw_hint(f, &[("esc", "close")], keys);
        return;
    }
    let due = !app.today.habits.is_empty() || !app.today.quests.is_empty();
    if app.wizard.is_none() && app.tab == TODAY_TAB && due {
        let mut hint = vec![("up/down", "move"), ("space", "complete")];
        if app.rewards.is_some() {
            hint.push(("r", "reward"));
        } else if app.shop.is_some() {
            hint.push(("s", "shop"));
        }
        if can_play(&app.run) {
            hint.push(("p", "play"));
        }
        draw_hint(f, &hint, keys);
        return;
    }
    let hint: &[(&str, &str)] = match (&app.wizard, app.tab) {
        (Some(w), _) => match w.step {
            Step::Name => &[("enter", "next"), ("esc", "cancel")],
            Step::Repeats | Step::Kind | Step::Size => {
                &[("up/down", "choose"), ("enter", "next"), ("esc", "cancel")]
            }
            Step::Due => &[
                ("left/right", "change"),
                ("enter", "save"),
                ("esc", "cancel"),
            ],
            Step::Days => &[
                ("left/right", "move"),
                ("space", "toggle"),
                ("enter", "save"),
                ("esc", "cancel"),
            ],
            Step::Times => &[
                ("left/right", "change"),
                ("enter", "save"),
                ("esc", "cancel"),
            ],
        },
        (None, HABITS_TAB) if app.confirm_delete => &[("y", "delete"), ("any key", "keep")],
        (None, HABITS_TAB) if app.cursor >= app.habits.len() => &[
            ("up/down", "move"),
            ("space", "complete"),
            ("a", "add"),
            ("e/d", "edit/delete"),
            ("f", "buy freeze"),
        ],
        (None, HABITS_TAB) => &[
            ("arrows", "move"),
            ("space", "done"),
            ("a", "add"),
            ("e/d", "edit/delete"),
            ("f", "buy freeze"),
            ("r", "repair"),
        ],
        (None, TODAY_TAB | RUN_TAB) if app.rewards.is_some() && can_play(&app.run) => &[
            ("tab", "sections"),
            ("r", "reward"),
            ("p", "play"),
            ("q", "quit"),
        ],
        (None, TODAY_TAB | RUN_TAB) if app.rewards.is_some() => {
            &[("tab", "sections"), ("r", "reward"), ("q", "quit")]
        }
        (None, TODAY_TAB | RUN_TAB) if app.shop.is_some() && can_play(&app.run) => &[
            ("tab", "sections"),
            ("s", "shop"),
            ("p", "play"),
            ("q", "quit"),
        ],
        (None, TODAY_TAB | RUN_TAB) if app.shop.is_some() => {
            &[("tab", "sections"), ("s", "shop"), ("q", "quit")]
        }
        (None, TODAY_TAB | RUN_TAB) if can_play(&app.run) => {
            &[("tab", "sections"), ("p", "play"), ("q", "quit")]
        }
        (None, UNLOCKS_TAB) => &[("up/down", "move"), ("enter", "buy"), ("tab", "sections")],
        (None, PET_TAB) => &[("up/down", "move"), ("enter", "wear"), ("tab", "sections")],
        (None, _) => &[("tab", "sections"), ("q", "quit")],
    };
    draw_hint(f, hint, keys);
}

fn draw_tabs(f: &mut Frame, app: &App, area: Rect) {
    let mut names = vec![Span::raw(" ")];
    let mut under = vec![Span::raw(" ")];
    for (i, name) in TABS.iter().enumerate() {
        let label = format!(" {} {name} ", i + 1);
        let width = label.len();
        if i == app.tab {
            names.push(label.fg(ACCENT).bold());
            under.push("-".repeat(width).fg(ACCENT));
        } else {
            names.push(label.dark_gray());
            under.push(" ".repeat(width).into());
        }
    }
    f.render_widget(
        Paragraph::new(vec![Line::from(names), Line::from(under)]),
        area,
    );
    #[cfg(debug_assertions)]
    if let Some(dev) = &app.dev {
        f.render_widget(
            // Second row, right of the tab underline: the first row is full at 80 columns.
            Paragraph::new(vec![
                Line::default(),
                Line::from(vec![
                    " DEV ".black().on_red().bold(),
                    format!(" {}", dev_time(dev)).red(),
                    "  º panel ".dark_gray(),
                ]),
            ])
            .alignment(Alignment::Right),
            area,
        );
    }
    f.render_widget(
        Paragraph::new(Line::from(vec![
            "Gold ".dark_gray(),
            app.run.gold.to_string().yellow().bold(),
            "   HP ".dark_gray(),
            hp(&app.run).red().bold(),
            "   Essence ".dark_gray(),
            app.essence.to_string().magenta().bold(),
            " ".into(),
        ]))
        .alignment(Alignment::Right),
        area,
    );
}

fn draw_habits(f: &mut Frame, app: &App, area: Rect) {
    let mut lines = vec![
        Line::from(vec![
            "Habits".bold(),
            format!("   Freezes {}/{}", app.freezes, balance::FREEZE_CAP).dark_gray(),
            format!("   ({} Gold each)", balance::FREEZE_PRICE).dark_gray(),
        ]),
        Line::from(""),
    ];
    if app.habits.is_empty() && app.quests.is_empty() {
        lines.push(Line::from(
            "   No Habits or Quests yet. Press a to add one.".dark_gray(),
        ));
        f.render_widget(Paragraph::new(lines), area);
        return;
    }
    if let Some(first) = app.habits.first() {
        habit_lines(app, first, &mut lines);
    }
    if !app.quests.is_empty() {
        lines.push(Line::from(""));
        lines.push(Line::from("Quests".bold()));
        lines.push(Line::from(""));
    }
    for (i, quest) in app.quests.iter().enumerate() {
        let selected = app.habits.len() + i == app.cursor;
        lines.push(Line::from(vec![
            if selected {
                " > ".fg(ACCENT)
            } else {
                "   ".into()
            },
            Span::styled(
                format!("{:<22}", truncate(&quest.name, 20)),
                if selected {
                    Style::new().bold()
                } else {
                    Style::new()
                },
            ),
            format!("size {:?}", quest.size).magenta(),
            quest
                .due
                .map(|due| format!("   due {}", due.format("%a %d %b")))
                .unwrap_or_default()
                .dark_gray(),
        ]));
    }
    if app.confirm_delete {
        let warning = match selected(&app.habits, &app.quests, app.cursor) {
            Some(Selected::Habit(habit)) => {
                format!("   Delete {}? Its Streak and history go too.", habit.name)
            }
            Some(Selected::Quest(quest)) => format!("   Delete {}?", quest.name),
            None => String::new(),
        };
        lines.push(Line::from(""));
        lines.push(Line::from(warning.red()));
    }
    f.render_widget(Paragraph::new(lines), area);
}

/// The Habits table with its 7-day window, headed by the dates of `first`.
fn habit_lines(app: &App, first: &HabitRow, lines: &mut Vec<Line<'static>>) {
    let mut header = vec![format!("   {:<22}{:<18}{:>6}  ", "", "", "streak").dark_gray()];
    for (i, day) in first.days.iter().enumerate() {
        let label = if i == WINDOW - 1 {
            "now".to_string()
        } else {
            day.date.weekday().to_string()[..2].to_string()
        };
        header.push(format!("{label:^4}").dark_gray());
    }
    lines.push(Line::from(header));
    for (i, habit) in app.habits.iter().enumerate() {
        let selected = i == app.cursor;
        let mut spans = vec![
            if selected {
                " > ".fg(ACCENT)
            } else {
                "   ".into()
            },
            Span::styled(
                format!("{:<22}", truncate(&habit.name, 20)),
                if selected {
                    Style::new().bold()
                } else {
                    Style::new()
                },
            ),
            format!("{:<18}", schedule_label(habit.schedule)).dark_gray(),
            if habit.repairable {
                format!("{:>4} r  ", habit.streak).red()
            } else {
                format!("{:>6}  ", habit.streak).fg(ACCENT)
            },
        ];
        for (d, day) in habit.days.iter().enumerate() {
            let cell = match (day.done, day.due) {
                (true, _) => "[x]".green(),
                (false, true) => "[ ]".into(),
                (false, false) => " - ".dark_gray(),
            };
            spans.push(if selected && d == app.day {
                cell.reversed()
            } else {
                cell
            });
            spans.push(" ".into());
        }
        lines.push(Line::from(spans));
    }
}

fn truncate(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

fn schedule_label(schedule: Schedule) -> String {
    match schedule {
        Schedule::EveryDay => "every day".to_string(),
        Schedule::Weekdays(days) => {
            let days: Vec<String> = days.iter(Weekday::Mon).map(|d| d.to_string()).collect();
            days.join(" ")
        }
        Schedule::TimesPerWeek(times) => format!("{times}x per week"),
    }
}

fn draw_wizard(f: &mut Frame, wizard: &Wizard, area: Rect) {
    let [popup] = Layout::vertical([Constraint::Length(12)])
        .flex(Flex::Center)
        .areas(area);
    let [popup] = Layout::horizontal([Constraint::Length(56)])
        .flex(Flex::Center)
        .areas(popup);
    f.render_widget(Clear, popup);
    let options = |labels: &[&'static str], cursor: usize| -> Vec<Line<'static>> {
        labels
            .iter()
            .enumerate()
            .map(|(i, label)| {
                if i == cursor {
                    Line::from(vec![" > ".fg(ACCENT), label.bold()])
                } else {
                    Line::from(format!("   {label}").dark_gray())
                }
            })
            .collect()
    };
    let (question, body) = match wizard.step {
        Step::Name => (
            "What do you want to do?",
            vec![Line::from(vec![
                "  ".into(),
                wizard.name.clone().fg(ACCENT).bold(),
                "_".fg(ACCENT),
            ])],
        ),
        Step::Repeats => (
            "Does it repeat?",
            options(&REPEATS, usize::from(wizard.quest)),
        ),
        Step::Kind => ("How often?", options(&KINDS, wizard.kind)),
        Step::Size => (
            "How much do you resist doing it?",
            options(&SIZES.map(|(_, label)| label), wizard.size),
        ),
        Step::Due => (
            "Is it due by a date?",
            vec![Line::from(vec![
                "  < ".dark_gray(),
                wizard
                    .due
                    .map_or("no due date".to_string(), |due| {
                        due.format("%a %d %b").to_string()
                    })
                    .fg(ACCENT)
                    .bold(),
                " >".dark_gray(),
            ])],
        ),
        Step::Days => {
            let mut spans = vec![" ".into()];
            for day in WeekdaySet::ALL.iter(Weekday::Mon) {
                let label = format!(" {day} ");
                let cell = if wizard.days.contains(day) {
                    label.fg(ACCENT).bold()
                } else {
                    label.dark_gray()
                };
                spans.push(if day == wizard.day_cursor {
                    cell.reversed()
                } else {
                    cell
                });
            }
            ("Which days?", vec![Line::from(spans)])
        }
        Step::Times => (
            "How many times per week?",
            vec![Line::from(vec![
                "  < ".dark_gray(),
                wizard.times.to_string().fg(ACCENT).bold(),
                " >".dark_gray(),
            ])],
        ),
    };
    let mut lines = vec![
        Line::from(
            format!("Step {} of {}", wizard.step_number(), wizard.total_steps()).dark_gray(),
        ),
        Line::from(""),
        Line::from(question.bold()),
        Line::from(""),
    ];
    lines.extend(body);
    if let Some(notice) = &wizard.notice {
        lines.push(Line::from(""));
        lines.push(Line::from(format!("{notice}.").red()));
    }
    let title = if wizard.editing.is_some() {
        " Edit "
    } else {
        " Add "
    };
    let block = Block::bordered()
        .border_set(ASCII_BORDER)
        .border_style(Style::new().fg(ACCENT))
        .title(title);
    f.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .block(block),
        popup,
    );
}

#[cfg(debug_assertions)]
fn dev_time(dev: &Dev) -> String {
    use habitrogue::Clock;
    dev.clock.now().format("%a %d %b %H:%M").to_string()
}

#[cfg(debug_assertions)]
fn draw_dev(f: &mut Frame, dev: &Dev, area: Rect) {
    let [popup] = Layout::vertical([Constraint::Length(10)])
        .flex(Flex::Center)
        .areas(area);
    let [popup] = Layout::horizontal([Constraint::Length(40)])
        .flex(Flex::Center)
        .areas(popup);
    f.render_widget(Clear, popup);
    let action = |key: &'static str, label: String| {
        Line::from(vec![
            format!(" {key} ").black().on_dark_gray(),
            format!(" {label}").into(),
        ])
    };
    let lines = vec![
        Line::from(vec!["Now ".dark_gray(), dev_time(dev).red().bold()]),
        Line::from(""),
        action("n", "Next day, 04:00".into()),
        action("c", "Run close, Monday 04:00".into()),
        action("g", format!("+{DEV_GOLD} Gold")),
        action("e", format!("+{DEV_ESSENCE} Essence")),
    ];
    let block = Block::bordered()
        .border_set(ASCII_BORDER)
        .border_style(Style::new().fg(Color::Red))
        .title(" Dev ");
    f.render_widget(Paragraph::new(lines).block(block), popup);
}

fn draw_hint(f: &mut Frame, pairs: &[(&str, &str)], area: Rect) {
    let mut spans = vec![];
    for (key, action) in pairs {
        spans.push(format!(" {key} ").black().on_dark_gray());
        spans.push(format!(" {action}   ").dark_gray());
    }
    f.render_widget(
        Paragraph::new(Line::from(spans)).alignment(Alignment::Center),
        area,
    );
}

fn hp(run: &RunView) -> String {
    format!("{}/{}", run.hero.hp, run.hero.max_hp)
}

fn node_info(kind: NodeKind) -> (&'static str, Color) {
    let color = match kind {
        NodeKind::Fight => Color::Red,
        NodeKind::Event => Color::Yellow,
        NodeKind::Shop => Color::Green,
        NodeKind::Rest => Color::Blue,
        NodeKind::Elite | NodeKind::Boss => Color::Magenta,
    };
    (kind.name(), color)
}

fn draw_progress(f: &mut Frame, run: &RunView, area: Rect) {
    let mut spans = vec![];
    for layer in 0..run.map.len() - 1 {
        spans.push(if layer < run.layer {
            "[x]".green()
        } else {
            "[ ]".dark_gray()
        });
        spans.push("-".dark_gray());
    }
    spans.push("Boss".magenta().bold());
    spans.push(format!("   Steps {}", run.steps).dark_gray());
    spans.push("   HP ".dark_gray());
    spans.push(hp(run).red().bold());
    if let Some(ability) = run.ability {
        spans.push(format!("   {} x{}", ability.name(), run.charges).green());
    }
    let boss = Line::from(
        format!(
            "Boss: {} ({})",
            run.boss.name,
            traits_label(&run.boss.traits)
        )
        .magenta(),
    );
    f.render_widget(
        Paragraph::new(vec![Line::from(spans), boss]).alignment(Alignment::Center),
        area,
    );
}

fn draw_today(f: &mut Frame, app: &App, area: Rect) {
    let run = &app.run;
    let [pet, due, play_area] = Layout::vertical([
        Constraint::Length(5),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(area);
    let [art, info] = Layout::horizontal([Constraint::Length(10), Constraint::Min(0)]).areas(pet);
    f.render_widget(Paragraph::new(pet_art(app)), art);
    let mut lines = vec![Line::from("")];
    lines.extend(pet_info(app));
    f.render_widget(Paragraph::new(lines), info);
    let mut lines = vec![Line::from("Today".bold()), Line::from("")];
    if app.today.habits.is_empty() && app.today.quests.is_empty() {
        lines.push(Line::from("   Nothing due today.".dark_gray()));
    }
    let rows = app
        .today
        .habits
        .iter()
        .map(|h| (h.name.as_str(), String::new(), h.gold))
        .chain(
            app.today
                .quests
                .iter()
                .map(|q| (q.name.as_str(), format!("size {:?}", q.size), q.gold)),
        );
    for (i, (name, size, gold)) in rows.enumerate() {
        let selected = i == app.today_cursor;
        lines.push(Line::from(vec![
            if selected {
                " > ".fg(ACCENT)
            } else {
                "   ".into()
            },
            Span::styled(
                format!("{:<32}", truncate(name, 30)),
                if selected {
                    Style::new().bold()
                } else {
                    Style::new()
                },
            ),
            format!("{size:<10}").magenta(),
            format!("+{gold} Gold").yellow(),
        ]));
    }
    f.render_widget(Paragraph::new(lines), due);
    let play = if run.closed {
        Line::from(
            format!(
                "   The Hero fell. A new Run opens on {}.",
                run.closes_on.format("%a %d %b")
            )
            .red(),
        )
    } else if run.layer >= run.map.len() {
        Line::from("   The map is done for this week.".dark_gray())
    } else if run.steps == 0 {
        Line::from("   No Steps left. Come back tomorrow.".dark_gray())
    } else {
        Line::from(vec![
            "   ".into(),
            " Play ".black().bg(ACCENT).bold(),
            format!("   {} Steps", run.steps).dark_gray(),
        ])
    };
    f.render_widget(Paragraph::new(play), play_area);
}

fn draw_pet(f: &mut Frame, app: &App, area: Rect) {
    let pet = shown_pet(app);
    let mut lines = pet_art(app);
    lines.push(Line::from(""));
    lines.extend(pet_info(app));
    lines.push(Line::from(""));
    lines.push(Line::from("Abilities".bold()));
    for row in &pet.abilities {
        let (name, text) = (row.ability.name(), row.ability.text());
        lines.push(if row.opened {
            Line::from(vec![
                format!("{name:<9}").cyan().bold(),
                format!("{text:<32}{:<10}", "").into(),
            ])
        } else {
            Line::from(format!("{name:<9}{text:<32}at Stage {}", row.stage).dark_gray())
        });
    }
    // Stages past the last Ability open nothing yet.
    for stage in pet.abilities.len() + 1..=balance::STAGE_XP.len() {
        lines.push(Line::from(
            format!("{:<9}{:<32}at Stage {stage}", "???", "").dark_gray(),
        ));
    }
    lines.push(Line::from(""));
    lines.push(Line::from("Tints".bold()));
    let cursor_row = lines.len() + app.tint_cursor;
    // Live rather than frozen with a reaction, so a pick shows at once.
    for (i, row) in app.pet.tints.iter().enumerate() {
        let marker = if i == app.tint_cursor {
            " > ".fg(ACCENT)
        } else {
            "   ".into()
        };
        let name = format!("{:<9}", row.tint.name());
        let (name, status) = if !row.owned {
            (name.dark_gray(), "locked, in Unlocks")
        } else if row.tint == app.pet.tint {
            (name.fg(tint_color(row.tint)).bold(), "worn")
        } else {
            (name.fg(tint_color(row.tint)), "")
        };
        lines.push(Line::from(vec![
            marker,
            name,
            // Ability rows are 51 wide; 3 spaces past them balance the marker, so centring lines up the names.
            format!("{status:<45}").dark_gray(),
        ]));
    }
    lines.push(Line::from(""));
    lines.push(Line::from(
        format!(
            "{} grows when pi finishes work for you. It never gets hungry.",
            pet.name
        )
        .dark_gray(),
    ));
    // On a short terminal reaction lines push the last Tints off the bottom, so scroll to keep the cursor's row shown.
    let scroll = (cursor_row + 1).saturating_sub(area.height as usize) as u16;
    f.render_widget(
        Paragraph::new(lines)
            .alignment(Alignment::Center)
            .scroll((scroll, 0)),
        area,
    );
}

/// The Pet as drawn: frozen at the start of a reaction, else as it is now.
fn shown_pet(app: &App) -> &PetView {
    app.reaction.as_ref().map_or(&app.pet, |r| &r.pet)
}

/// The colour a Tint draws the Pet in; never yellow, which reactions and Stage-ups use.
fn tint_color(tint: Tint) -> Color {
    match tint {
        Tint::Fern => Color::Green,
        Tint::Frost => Color::LightCyan,
        Tint::Ember => Color::LightRed,
        Tint::Dusk => Color::LightMagenta,
    }
}

fn pet_look(stage: u32) -> ([&'static str; 3], &'static str) {
    PET_STAGES[(stage as usize - 1).min(PET_STAGES.len() - 1)]
}

/// The Pet's sprite with a blank row above, or below while it hops: idle with a blink, happy while reacting, flickering to its new look on a Stage-up.
fn pet_art(app: &App) -> Vec<Line<'static>> {
    let pet = shown_pet(app);
    let reaction = app.reaction.as_ref();
    let t = reaction
        .map_or(app.opened.elapsed(), |r| r.started.elapsed())
        .as_millis();
    let frame = t / PET_FRAME_MS;
    let (mut stage, mut eyes, mut hop) = (pet.stage, "o", false);
    match reaction {
        Some(r) if r.stage_up() && t < STAGE_UP_MS / 2 => {
            if frame.is_multiple_of(2) {
                stage = pet.seen_stage;
            }
        }
        Some(_) => (eyes, hop) = ("^", frame.is_multiple_of(2)),
        None if frame.is_multiple_of(9) => eyes = "-",
        None => {}
    }
    let color = if reaction.is_some_and(Reaction::stage_up) {
        Color::Yellow
    } else {
        tint_color(app.pet.tint)
    };
    let mut lines: Vec<Line<'static>> = pet_look(stage)
        .0
        .iter()
        .enumerate()
        .map(|(row, text)| {
            let text = if row == 1 {
                text.replace('o', eyes)
            } else {
                text.to_string()
            };
            Line::from(text.fg(color))
        })
        .collect();
    if hop {
        lines.push(Line::from(""));
    } else {
        lines.insert(0, Line::from(""));
    }
    lines
}

/// The Pet's name, Stage and XP bar, filling while it reacts, with what arrived.
fn pet_info(app: &App) -> Vec<Line<'static>> {
    let pet = shown_pet(app);
    let shown = app.reaction.as_ref().map_or(pet.xp, Reaction::shown_xp);
    let mut lines = vec![
        Line::from(vec![
            pet.name.fg(tint_color(app.pet.tint)).bold(),
            format!(
                "  Stage {} of {}, {}",
                pet.stage,
                balance::STAGE_XP.len(),
                pet_look(pet.stage).1
            )
            .dark_gray(),
        ]),
        Line::from(match pet.next_stage_xp {
            Some(next) => vec![
                bar(
                    shown.saturating_sub(pet.stage_xp),
                    next - pet.stage_xp,
                    Color::Green,
                ),
                format!("  {shown}/{next} XP").dark_gray(),
            ],
            None => vec![bar(1, 1, Color::Green), format!("  {shown} XP").dark_gray()],
        }),
    ];
    if let Some(r) = &app.reaction {
        let gained = pet.xp - pet.seen_xp;
        let tasks = gained / balance::XP_PER_PI_TASK;
        let plural = if tasks == 1 { "" } else { "s" };
        lines.push(Line::from(
            format!("+{gained} XP from {tasks} Pi task{plural}")
                .green()
                .bold(),
        ));
        if r.stage_up() {
            lines.push(Line::from(
                format!("{} reached Stage {}!", pet.name, pet.stage)
                    .yellow()
                    .bold(),
            ));
        }
    }
    lines
}

fn draw_run(f: &mut Frame, run: &RunView, area: Rect) {
    let mut lines = vec![
        Line::from(vec![
            "Run".bold(),
            format!("   until {}", run.closes_on.format("%a %d %b")).dark_gray(),
        ]),
        Line::from(""),
    ];
    for (layer, nodes) in run.map.iter().enumerate().rev() {
        let mut spans = vec![if layer == run.map.len() - 1 {
            "  B  ".magenta()
        } else {
            format!("  {}  ", layer + 1).dark_gray()
        }];
        for kind in nodes {
            let (name, color) = node_info(*kind);
            let label = format!("{name:<9}");
            spans.push(if layer < run.layer {
                label.dark_gray()
            } else {
                label.fg(color)
            });
        }
        if layer == run.layer {
            spans.push("<- Hero".fg(ACCENT).bold());
        }
        lines.push(Line::from(spans));
    }
    lines.push(Line::from(""));
    let boss = &run.boss;
    lines.push(Line::from(
        format!(
            "  Boss   {}   HP {}   ATK {}   DEF {}",
            boss.name, boss.stats.hp, boss.stats.atk, boss.stats.def
        )
        .magenta()
        .bold(),
    ));
    for t in &boss.traits {
        lines.push(Line::from(
            format!("         {}", trait_sentence(*t)).yellow(),
        ));
    }
    lines.push(Line::from(""));
    lines.push(Line::from(
        format!(
            "  Hero   HP {}   ATK {}   DEF {}",
            hp(run),
            run.hero.atk,
            run.hero.def
        )
        .bold(),
    ));
    let items: Vec<&str> = run.items.iter().map(|i| i.name()).collect();
    lines.push(Line::from(vec![
        format!("  Items {}/{}   ", run.items.len(), balance::ITEM_SLOTS).dark_gray(),
        if items.is_empty() {
            "none".dark_gray()
        } else {
            items.join(", ").into()
        },
    ]));
    if let Some(ability) = run.ability {
        lines.push(Line::from(vec![
            "  Ability   ".dark_gray(),
            format!(
                "{}, {} of {} charges left",
                ability.name(),
                run.charges,
                balance::ABILITY_CHARGES
            )
            .green(),
        ]));
    }
    lines.push(Line::from(vec![
        "  Consumables   ".dark_gray(),
        if run.consumables.is_empty() {
            "none".dark_gray()
        } else {
            consumables_label(&run.consumables).into()
        },
    ]));
    f.render_widget(Paragraph::new(lines), area);
}

fn card(f: &mut Frame, area: Rect, kind: NodeKind, body: Vec<Line<'static>>, selected: bool) {
    titled_card(f, area, node_info(kind), body, selected);
}

fn titled_card(
    f: &mut Frame,
    area: Rect,
    (name, color): (&'static str, Color),
    body: Vec<Line<'static>>,
    selected: bool,
) {
    let border = if selected {
        Style::new().fg(ACCENT).bold()
    } else {
        Style::new().dark_gray()
    };
    let mut lines = vec![Line::from(name.fg(color).bold()), Line::from("")];
    lines.extend(body);
    f.render_widget(
        Paragraph::new(lines)
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true })
            .block(
                Block::bordered()
                    .border_set(ASCII_BORDER)
                    .border_style(border),
            ),
        area,
    );
}

fn draw_choose(f: &mut Frame, app: &App, cursor: usize, area: Rect) {
    let run = &app.run;
    let [title, _, row] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(9),
    ])
    .areas(area);
    f.render_widget(
        Paragraph::new("Which way?".bold()).alignment(Alignment::Center),
        title,
    );
    let nodes = &run.map[run.layer];
    let cards = Layout::horizontal(vec![Constraint::Length(22); nodes.len()])
        .flex(Flex::Center)
        .spacing(2)
        .split(row);
    for (i, kind) in nodes.iter().enumerate() {
        let body = match kind {
            NodeKind::Rest => vec![
                Line::from("catch your breath"),
                Line::from(""),
                Line::from(format!("heal up to {} HP", balance::REST_HEAL).green()),
                Line::from("or upgrade an Item".dark_gray()),
            ],
            NodeKind::Fight | NodeKind::Elite | NodeKind::Boss => match &app.previews[i] {
                Some(p) => vec![
                    Line::from(p.enemy.name.bold()),
                    Line::from(traits_label(&p.enemy.traits).yellow()),
                    Line::from(""),
                    if p.fight.won {
                        Line::from(
                            format!("you win, HP {} -> {}", run.hero.hp, p.fight.hero_hp).green(),
                        )
                    } else {
                        Line::from("you would fall".red().bold())
                    },
                ],
                None => vec![],
            },
            NodeKind::Shop => vec![
                Line::from("spend your Gold"),
                Line::from(""),
                Line::from("Items and Consumables".green()),
            ],
            NodeKind::Event => vec![
                Line::from("something unexpected"),
                Line::from(""),
                Line::from("a choice with".dark_gray()),
                Line::from("a known outcome".dark_gray()),
            ],
        };
        card(f, cards[i], *kind, body, i == cursor);
    }
}

/// A row of cards under `title`, each with its heading and body, the `cursor`th one selected.
fn draw_cards(
    f: &mut Frame,
    title: &'static str,
    cards: Vec<((&'static str, Color), Vec<Line<'static>>)>,
    cursor: usize,
    notice: Option<&str>,
    area: Rect,
) {
    let [title_a, _, row, _, notice_a] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(11),
        Constraint::Length(1),
        Constraint::Min(0),
    ])
    .areas(area);
    f.render_widget(
        Paragraph::new(title.bold()).alignment(Alignment::Center),
        title_a,
    );
    let areas = Layout::horizontal(vec![Constraint::Length(18); cards.len()])
        .flex(Flex::Center)
        .spacing(1)
        .split(row);
    for (i, (heading, body)) in cards.into_iter().enumerate() {
        titled_card(f, areas[i], heading, body, i == cursor);
    }
    if let Some(notice) = notice {
        f.render_widget(
            Paragraph::new(format!("{notice}.").red()).alignment(Alignment::Center),
            notice_a,
        );
    }
}

fn draw_rest(f: &mut Frame, run: &RunView, cursor: usize, area: Rect) {
    let cards = rest_choices(run)
        .into_iter()
        .map(|choice| match choice {
            RestChoice::Heal => (
                ("Heal", Color::Blue),
                vec![
                    Line::from(
                        format!(
                            "+{} HP",
                            balance::REST_HEAL.min(run.hero.max_hp - run.hero.hp)
                        )
                        .green(),
                    ),
                    Line::from(format!("HP {}", hp(run)).dark_gray()),
                ],
            ),
            RestChoice::Upgrade(at) => {
                let plus = run.items[at].upgraded().unwrap();
                let body = vec![
                    Line::from(plus.name().bold()),
                    Line::from(
                        item_effect(plus)
                            .trim_start_matches("Item: ")
                            .to_string()
                            .dark_gray(),
                    ),
                ];
                (("Upgrade", ACCENT), body)
            }
        })
        .collect();
    draw_cards(
        f,
        "A quiet camp. Rest or upgrade?",
        cards,
        cursor,
        None,
        area,
    );
}

fn draw_ability(f: &mut Frame, app: &App, cursor: usize, area: Rect) {
    let cards = opened_abilities(&app.pet)
        .into_iter()
        .map(|ability| {
            (
                (ability.name(), Color::Green),
                vec![
                    Line::from(ability.text()),
                    Line::from(""),
                    Line::from(format!("{} charges", balance::ABILITY_CHARGES).dark_gray()),
                ],
            )
        })
        .collect();
    draw_cards(
        f,
        "Which Ability does your Pet bring?",
        cards,
        cursor,
        None,
        area,
    );
}

fn draw_scouted(f: &mut Frame, app: &App, enemy: &str, area: Rect) {
    let [_, body] = Layout::vertical([Constraint::Length(2), Constraint::Min(0)]).areas(area);
    f.render_widget(
        Paragraph::new(vec![
            Line::from(format!("{} scouts ahead.", app.pet.name).bold()),
            Line::from(""),
            Line::from(format!("You slip past the {enemy}.").green()),
            Line::from(format!("HP {}", hp(&app.run)).dark_gray()),
        ])
        .alignment(Alignment::Center),
        body,
    );
}

fn draw_rested(f: &mut Frame, run: &RunView, text: &str, area: Rect) {
    let [_, body] = Layout::vertical([Constraint::Length(2), Constraint::Min(0)]).areas(area);
    f.render_widget(
        Paragraph::new(vec![
            Line::from("A quiet camp.".bold()),
            Line::from(""),
            Line::from(text.to_string().green()),
            Line::from(format!("HP {}", hp(run)).dark_gray()),
        ])
        .alignment(Alignment::Center),
        body,
    );
}

fn draw_event(
    f: &mut Frame,
    event: &habitrogue::Event,
    cursor: usize,
    notice: Option<&str>,
    area: Rect,
) {
    let mut lines = vec![
        Line::from(event.name.bold()),
        Line::from(event.text.italic()),
        Line::from(""),
    ];
    for (i, option) in event.options.iter().enumerate() {
        let selected = i == cursor;
        let label = format!("{:<22}", option.label);
        lines.push(Line::from(vec![
            if selected {
                " > ".fg(ACCENT)
            } else {
                "   ".into()
            },
            if !option.available {
                label.dark_gray()
            } else if selected {
                label.bold()
            } else {
                label.into()
            },
            outcome_text(&option.outcome).dark_gray(),
        ]));
    }
    if let Some(notice) = notice {
        lines.push(Line::from(""));
        lines.push(Line::from(format!("   {notice}.").red()));
    }
    f.render_widget(Paragraph::new(lines), area);
}

fn draw_evented(
    f: &mut Frame,
    run: &RunView,
    name: &str,
    label: &str,
    outcome: &Outcome,
    area: Rect,
) {
    let [_, body] = Layout::vertical([Constraint::Length(2), Constraint::Min(0)]).areas(area);
    f.render_widget(
        Paragraph::new(vec![
            Line::from(name.to_string().bold()),
            Line::from(""),
            Line::from(format!("{label}: {}", outcome_text(outcome)).green()),
            Line::from(format!("HP {}", hp(run)).dark_gray()),
        ])
        .alignment(Alignment::Center),
        body,
    );
}

/// An event option's outcome in a few words, such as "-6 HP, +Whetstone".
fn outcome_text(outcome: &Outcome) -> String {
    let mut parts = vec![];
    if outcome.hp != 0 {
        parts.push(format!("{:+} HP", outcome.hp));
    }
    if let Some(c) = outcome.spend {
        parts.push(format!("-{}", c.name()));
    }
    if let Some(item) = outcome.item {
        parts.push(format!("+{}", item.name()));
    }
    for c in outcome.gain {
        parts.push(format!("+{}", c.name()));
    }
    if outcome.freezes > 0 {
        parts.push(format!("+{} Freeze", outcome.freezes));
    }
    if parts.is_empty() {
        return "nothing happens".to_string();
    }
    parts.join(", ")
}

fn draw_reward(f: &mut Frame, app: &App, cursor: usize, notice: Option<&str>, area: Rect) {
    let cards = app
        .rewards
        .iter()
        .flatten()
        .map(|reward| match reward {
            Reward::Item(item) => {
                let body = vec![
                    Line::from(item.name().bold()),
                    Line::from(
                        item_effect(*item)
                            .trim_start_matches("Item: ")
                            .to_string()
                            .dark_gray(),
                    ),
                    Line::from(
                        format!("Items {}/{}", app.run.items.len(), balance::ITEM_SLOTS)
                            .dark_gray(),
                    ),
                ];
                (("Item", ACCENT), body)
            }
            Reward::Consumable(c) => (
                ("Consumable", Color::Green),
                vec![
                    Line::from(c.name().bold()),
                    Line::from(consumable_effect(*c).dark_gray()),
                ],
            ),
            Reward::Freeze => (
                ("Freeze", Color::Blue),
                vec![
                    Line::from("covers a missed day".dark_gray()),
                    Line::from(""),
                    Line::from(
                        format!("Freezes {}/{}", app.freezes, balance::FREEZE_CAP).dark_gray(),
                    ),
                ],
            ),
        })
        .collect();
    draw_cards(f, "You won. Pick one reward.", cards, cursor, notice, area);
}

fn bar(hp: u32, max: u32, color: Color) -> Span<'static> {
    let full = (hp as usize * BAR_WIDTH)
        .div_ceil(max as usize)
        .min(BAR_WIDTH);
    format!(
        "{}{}",
        "\u{2588}".repeat(full),
        "\u{2591}".repeat(BAR_WIDTH - full)
    )
    .fg(color)
}

fn sprite(rows: &[&'static str], color: Color) -> Vec<Line<'static>> {
    rows.iter().map(|r| Line::from(r.fg(color))).collect()
}

fn preview_line(fight: &Fight) -> Line<'static> {
    if fight.won {
        Line::from(
            format!(
                " You win in {} turns and end at HP {}. ",
                fight.turns, fight.hero_hp
            )
            .black()
            .on_green()
            .bold(),
        )
    } else {
        Line::from(
            format!(" You fall on turn {}. The Run would close. ", fight.turns)
                .white()
                .on_red()
                .bold(),
        )
    }
}

/// The fight screen: the Preview before committing, or the animation from `hp_before` once `shown` hits have played. `scout` is whether Scout is toggled on, `None` when it cannot skip this fight.
#[allow(clippy::too_many_arguments)]
fn draw_fight(
    f: &mut Frame,
    run: &RunView,
    pet_view: &PetView,
    preview: &Preview,
    hp_before: u32,
    shown: Option<usize>,
    toggled: &[Consumable],
    scout: Option<bool>,
    area: Rect,
) {
    let [stage, _, stats, _, bottom] = Layout::vertical([
        Constraint::Length(6),
        Constraint::Length(1),
        // Name, HP and ATK/DEF, then one line per Trait, up to the Boss's three.
        Constraint::Length(6),
        Constraint::Length(1),
        Constraint::Min(0),
    ])
    .areas(area);
    let [hero_a, pet_a, vs_a, enemy_a] = Layout::horizontal([
        Constraint::Length(18),
        Constraint::Length(10),
        Constraint::Min(0),
        Constraint::Length(22),
    ])
    .areas(stage);
    let (enemy, fight) = (&preview.enemy, &preview.fight);
    let last = shown.and_then(|n| n.checked_sub(1)).map(|i| fight.hits[i]);
    let hero_hp = last.map_or(hp_before, |h| h.hero_hp);
    let enemy_hp = last.map_or(enemy.stats.hp, |h| h.enemy_hp);

    let mut hero = vec![Line::from("")];
    hero.extend(sprite(
        &HERO_SPRITE,
        if hero_hp == 0 {
            Color::DarkGray
        } else {
            Color::White
        },
    ));
    f.render_widget(Paragraph::new(hero), hero_a);
    let mut pet = vec![Line::from(""), Line::from("")];
    pet.extend(sprite(
        &pet_look(pet_view.stage).0,
        tint_color(pet_view.tint),
    ));
    f.render_widget(Paragraph::new(pet), pet_a);
    f.render_widget(
        Paragraph::new(vec![
            Line::from(""),
            Line::from(""),
            Line::from("vs".dark_gray()),
        ])
        .alignment(Alignment::Center),
        vs_a,
    );
    let mut foe = vec![Line::from("")];
    foe.extend(sprite(
        &enemy_sprite(enemy.name),
        if enemy_hp == 0 {
            Color::DarkGray
        } else {
            Color::Yellow
        },
    ));
    f.render_widget(Paragraph::new(foe), enemy_a);

    let [hero_s, _, enemy_s] = Layout::horizontal([
        Constraint::Length(30),
        Constraint::Min(0),
        Constraint::Length(44),
    ])
    .areas(stats);
    f.render_widget(
        Paragraph::new(vec![
            Line::from("Hero".bold()),
            Line::from(vec![
                bar(hero_hp, run.hero.max_hp, Color::Red),
                format!(" HP {hero_hp}/{}", run.hero.max_hp).into(),
            ]),
            Line::from(format!("ATK {}   DEF {}", run.hero.atk, run.hero.def).dark_gray()),
        ]),
        hero_s,
    );
    let mut foe_stats = vec![
        Line::from(enemy.name.bold()),
        Line::from(vec![
            bar(enemy_hp, enemy.stats.hp, Color::Yellow),
            format!(" HP {enemy_hp}/{}", enemy.stats.hp).into(),
        ]),
        Line::from(format!("ATK {}   DEF {}", enemy.stats.atk, enemy.stats.def).dark_gray()),
    ];
    foe_stats.extend(
        enemy
            .traits
            .iter()
            .map(|t| Line::from(trait_sentence(*t).yellow())),
    );
    f.render_widget(Paragraph::new(foe_stats), enemy_s);

    let lines = match shown {
        None => {
            let mut lines = vec![if scout == Some(true) {
                Line::from(
                    format!(
                        " {} leads you around. HP stays {}, no reward. ",
                        pet_view.name, hp_before
                    )
                    .black()
                    .on_green()
                    .bold(),
                )
            } else {
                preview_line(fight)
            }];
            if !run.consumables.is_empty() || scout.is_some() {
                lines.push(Line::from(""));
                let mut spans = vec![];
                for (i, (consumable, held)) in run.consumables.iter().enumerate() {
                    let label = format!(" {} {} x{} ", i + 1, consumable.name(), held);
                    spans.push(if toggled.contains(consumable) {
                        label.black().bg(ACCENT).bold()
                    } else {
                        label.dark_gray()
                    });
                    spans.push("  ".into());
                }
                if let Some(on) = scout {
                    let label = format!(" {} Scout x{} ", run.consumables.len() + 1, run.charges);
                    spans.push(if on {
                        label.black().bg(ACCENT).bold()
                    } else {
                        label.dark_gray()
                    });
                }
                lines.push(Line::from(spans));
            }
            lines
        }
        Some(n) if n < fight.hits.len() => fight.hits[n.saturating_sub(3)..n]
            .iter()
            .map(|h| {
                if !h.by_hero {
                    let mut text = format!("{} hits you for {}", enemy.name, h.damage);
                    if h.spikes > 0 {
                        text.push_str(&format!("  (your spikes deal {} back)", h.spikes));
                    }
                    return Line::from(text.red());
                }
                let mut text = if h.damage == 0 {
                    format!("Your hit glances off {}", enemy.name)
                } else {
                    format!("You hit {} for {}", enemy.name, h.damage)
                };
                if h.thorns > 0 {
                    text.push_str(&format!("  (thorns prick you for {})", h.thorns));
                }
                Line::from(text)
            })
            .collect(),
        Some(_) if fight.won => vec![Line::from(
            format!(" Victory! You end at HP {}. ", fight.hero_hp)
                .black()
                .on_green()
                .bold(),
        )],
        Some(_) => vec![Line::from(
            format!(
                " The Hero falls. The Run is closed until {}. ",
                run.closes_on.format("%a %d %b")
            )
            .white()
            .on_red()
            .bold(),
        )],
    };
    f.render_widget(Paragraph::new(lines).alignment(Alignment::Center), bottom);
}

fn draw_unlocks(f: &mut Frame, app: &App, area: Rect) {
    let mut lines = vec![
        Line::from(vec![
            "Unlocks".bold(),
            "   Items and events join the next Run, or this one before its first Node".dark_gray(),
        ]),
        Line::from(""),
    ];
    for (i, row) in app.unlocks.iter().enumerate() {
        let selected = i == app.unlock_cursor;
        let name = format!("{:<22}", row.unlock.name());
        let effect = match row.unlock {
            Unlock::Item(item) => item_effect(item).dark_gray(),
            Unlock::Event(name) => {
                let (_, text, _) = balance::EVENTS.iter().find(|e| e.0 == name).unwrap();
                format!("Event: {text}").dark_gray()
            }
            Unlock::Node(_) => {
                "Node: a harder fight that offers a pick of Items, from the next Run".dark_gray()
            }
            Unlock::Tint(tint) => "Pet Tint, picked in the Pet tab".fg(tint_color(tint)),
        };
        lines.push(Line::from(vec![
            if selected {
                " > ".fg(ACCENT)
            } else {
                "   ".into()
            },
            if selected { name.bold() } else { name.into() },
            if row.owned {
                format!("{:>12}   ", "owned").dark_gray()
            } else {
                format!("{:>4} Essence   ", row.price).magenta()
            },
            effect,
        ]));
    }
    if let Some(notice) = &app.unlock_notice {
        lines.push(Line::from(""));
        lines.push(Line::from(format!("   {notice}.").red()));
    }
    f.render_widget(Paragraph::new(lines), area);
}

fn consumables_label(consumables: &[(Consumable, u32)]) -> String {
    consumables
        .iter()
        .map(|(c, held)| format!("{} x{held}", c.name()))
        .collect::<Vec<_>>()
        .join(", ")
}

fn goods_line(goods: Goods) -> (String, String) {
    match goods {
        Goods::Item(item) => (item.name().to_string(), item_effect(item)),
        Goods::Consumable(c) => (c.name().to_string(), consumable_effect(c)),
    }
}

fn item_effect(item: Item) -> String {
    match item {
        Item::IronSword => format!("Item: +{} ATK", balance::IRON_SWORD_ATK),
        Item::Buckler => format!("Item: +{} DEF", balance::BUCKLER_DEF),
        Item::SwiftBoots => "Item: you strike first, even against fast enemies".to_string(),
        Item::ThickGloves => "Item: thorns never prick you".to_string(),
        Item::IronSwordPlus => format!("Item: +{} ATK", balance::IRON_SWORD_PLUS_ATK),
        Item::BucklerPlus => format!("Item: +{} DEF", balance::BUCKLER_PLUS_DEF),
        Item::SwiftBootsPlus => format!(
            "Item: you strike first, even against fast enemies, +{} ATK",
            balance::SWIFT_BOOTS_PLUS_ATK
        ),
        Item::ThickGlovesPlus => format!(
            "Item: thorns never prick you, +{} DEF",
            balance::THICK_GLOVES_PLUS_DEF
        ),
        Item::SpikedMail => format!(
            "Item: each hit you take deals {} back",
            balance::SPIKED_MAIL_DAMAGE
        ),
        Item::SpikedMailPlus => format!(
            "Item: each hit you take deals {} back",
            balance::SPIKED_MAIL_PLUS_DAMAGE
        ),
        Item::HuntersCharm => "Item: armour never stops your first hit".to_string(),
        Item::HuntersCharmPlus => format!(
            "Item: armour never stops your first hit, +{} ATK",
            balance::HUNTERS_CHARM_PLUS_ATK
        ),
    }
}

fn consumable_effect(c: Consumable) -> String {
    match c {
        Consumable::Whetstone => format!("one fight: +{} ATK", balance::WHETSTONE_ATK),
        Consumable::HealingDraught => {
            format!("one fight: heal {} HP first", balance::HEALING_DRAUGHT_HP)
        }
        Consumable::AcidFlask => "one fight: armour is gone".to_string(),
    }
}

fn draw_shop(f: &mut Frame, app: &App, cursor: usize, notice: Option<&str>, area: Rect) {
    let mut lines = vec![
        Line::from(vec![
            "A travelling merchant.".bold(),
            format!("   Items {}/{}", app.run.items.len(), balance::ITEM_SLOTS).dark_gray(),
        ]),
        Line::from(""),
    ];
    for (i, offer) in app.shop.iter().flatten().enumerate() {
        let (name, effect) = goods_line(offer.goods);
        let selected = i == cursor;
        let name = format!("{name:<18}");
        lines.push(Line::from(vec![
            if selected {
                " > ".fg(ACCENT)
            } else {
                "   ".into()
            },
            if offer.sold {
                name.dark_gray().crossed_out()
            } else if selected {
                name.bold()
            } else {
                name.into()
            },
            if offer.sold {
                format!("{:>9}   ", "sold").dark_gray()
            } else {
                format!("{:>4} Gold   ", offer.price).yellow()
            },
            effect.dark_gray(),
        ]));
    }
    if let Some(notice) = notice {
        lines.push(Line::from(""));
        lines.push(Line::from(format!("   {notice}.").red()));
    }
    f.render_widget(Paragraph::new(lines), area);
}

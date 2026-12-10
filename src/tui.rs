//! TUI: tabs, the Habits screen and the add/edit wizard over the Game core.

use std::error::Error;
use std::time::Duration;

use chrono::{Datelike, Weekday, WeekdaySet};
use habitrogue::{Game, HabitId, HabitRow, Schedule, balance};
use ratatui::{
    DefaultTerminal, Frame,
    crossterm::event::{self, Event, KeyCode, KeyEventKind},
    layout::{Alignment, Constraint, Flex, Layout, Rect},
    style::{Color, Style, Stylize},
    symbols::border,
    text::{Line, Span},
    widgets::{Block, Clear, Paragraph},
};

const TABS: [&str; 5] = ["Today", "Habits", "Run", "Pet", "Unlocks"];
const HABITS_TAB: usize = 1;
const WINDOW: usize = 8;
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

const KINDS: [&str; 3] = ["every day", "on fixed weekdays", "N times per week"];

enum Step {
    Name,
    Kind,
    Days,
    Times,
}

struct Wizard {
    editing: Option<HabitId>,
    step: Step,
    name: String,
    kind: usize,
    days: WeekdaySet,
    day_cursor: Weekday,
    times: u8,
}

impl Wizard {
    fn new(editing: Option<&HabitRow>) -> Wizard {
        let mut wizard = Wizard {
            editing: editing.map(|h| h.id),
            step: Step::Name,
            name: editing.map(|h| h.name.clone()).unwrap_or_default(),
            kind: 0,
            days: WeekdaySet::EMPTY,
            day_cursor: Weekday::Mon,
            times: 3,
        };
        match editing.map(|h| h.schedule) {
            Some(Schedule::Weekdays(days)) => (wizard.kind, wizard.days) = (1, days),
            Some(Schedule::TimesPerWeek(times)) => (wizard.kind, wizard.times) = (2, times),
            _ => {}
        }
        wizard
    }

    fn schedule(&self) -> Schedule {
        match self.kind {
            0 => Schedule::EveryDay,
            1 => Schedule::Weekdays(self.days),
            _ => Schedule::TimesPerWeek(self.times),
        }
    }

    fn total_steps(&self) -> usize {
        if self.kind == 0 { 2 } else { 3 }
    }
}

struct App {
    game: Game,
    tab: usize,
    cursor: usize,
    day: usize,
    wizard: Option<Wizard>,
    confirm_delete: bool,
    habits: Vec<HabitRow>,
    gold: u32,
    freezes: u32,
}

/// Runs the TUI until the player quits; fails on a terminal or Game error.
pub fn run(game: Game) -> Result<(), Box<dyn Error>> {
    let mut app = App {
        game,
        tab: 0,
        cursor: 0,
        day: WINDOW - 1,
        wizard: None,
        confirm_delete: false,
        habits: vec![],
        gold: 0,
        freezes: 0,
    };
    let mut terminal = ratatui::init();
    let result = event_loop(&mut terminal, &mut app);
    ratatui::restore();
    result
}

fn event_loop(terminal: &mut DefaultTerminal, app: &mut App) -> Result<(), Box<dyn Error>> {
    loop {
        app.habits = app.game.habits()?;
        app.gold = app.game.run()?.gold;
        app.freezes = app.game.freezes()?;
        app.cursor = app.cursor.min(app.habits.len().saturating_sub(1));
        terminal.draw(|f| draw(f, app))?;
        if !event::poll(Duration::from_millis(500))? {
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
    if app.confirm_delete {
        app.confirm_delete = false;
        if code == KeyCode::Char('y')
            && let Some(habit) = app.habits.get(app.cursor)
        {
            app.game.delete_habit(habit.id)?;
        }
        return Ok(true);
    }
    match code {
        KeyCode::Char('q') => return Ok(false),
        KeyCode::Tab => app.tab = (app.tab + 1) % TABS.len(),
        KeyCode::BackTab => app.tab = (app.tab + TABS.len() - 1) % TABS.len(),
        KeyCode::Char(c @ '1'..='5') => app.tab = c as usize - '1' as usize,
        _ if app.tab == HABITS_TAB => habits_key(app, code)?,
        _ => {}
    }
    Ok(true)
}

fn habits_key(app: &mut App, code: KeyCode) -> Result<(), Box<dyn Error>> {
    let selected = app.habits.get(app.cursor);
    match code {
        KeyCode::Up | KeyCode::Char('k') => app.cursor = app.cursor.saturating_sub(1),
        KeyCode::Down | KeyCode::Char('j') => app.cursor += 1,
        KeyCode::Left | KeyCode::Char('h') => app.day = app.day.saturating_sub(1),
        KeyCode::Right | KeyCode::Char('l') => app.day = (app.day + 1).min(WINDOW - 1),
        KeyCode::Char('a') => app.wizard = Some(Wizard::new(None)),
        KeyCode::Char('e') if selected.is_some() => app.wizard = Some(Wizard::new(selected)),
        KeyCode::Char('d') if selected.is_some() => app.confirm_delete = true,
        KeyCode::Char(' ') => {
            if let Some(habit) = selected {
                let date = habit.days[app.day].date;
                match app.game.mark_habit_done(habit.id, date) {
                    Err(habitrogue::Error::OutsideWindow) => {}
                    result => result?,
                }
            }
        }
        KeyCode::Char('f') => match app.game.buy_freeze() {
            Err(habitrogue::Error::NotEnoughGold | habitrogue::Error::FreezeCap) => {}
            result => result?,
        },
        KeyCode::Char('r') => {
            if let Some(habit) = selected {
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
        (Step::Name, KeyCode::Enter) if !wizard.name.trim().is_empty() => wizard.step = Step::Kind,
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

fn submit(app: &mut App, wizard: Wizard) -> Result<Option<Wizard>, Box<dyn Error>> {
    let name = wizard.name.trim();
    match wizard.editing {
        Some(habit) => app.game.edit_habit(habit, name, wizard.schedule())?,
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
    draw_tabs(f, app, tabs);
    let body = Layout::horizontal([Constraint::Max(80)])
        .flex(Flex::Center)
        .areas::<1>(body)[0];
    if app.tab == HABITS_TAB {
        draw_habits(f, app, body);
    }
    if let Some(wizard) = &app.wizard {
        draw_wizard(f, wizard, body);
    }
    let hint: &[(&str, &str)] = match (&app.wizard, app.tab) {
        (Some(w), _) => match w.step {
            Step::Name => &[("enter", "next"), ("esc", "cancel")],
            Step::Kind => &[("up/down", "choose"), ("enter", "next"), ("esc", "cancel")],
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
        (None, HABITS_TAB) => &[
            ("arrows", "move"),
            ("space", "done"),
            ("a", "add"),
            ("e/d", "edit/delete"),
            ("f", "buy freeze"),
            ("r", "repair"),
        ],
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
    f.render_widget(
        Paragraph::new(Line::from(vec![
            "Gold ".dark_gray(),
            app.gold.to_string().yellow().bold(),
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
    let Some(first) = app.habits.first() else {
        lines.push(Line::from(
            "   No Habits yet. Press a to add one.".dark_gray(),
        ));
        f.render_widget(Paragraph::new(lines), area);
        return;
    };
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
    if app.confirm_delete {
        lines.push(Line::from(""));
        lines.push(Line::from(
            format!(
                "   Delete {}? Its Streak and history go too.",
                app.habits[app.cursor].name
            )
            .red(),
        ));
    }
    f.render_widget(Paragraph::new(lines), area);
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
    let [popup] = Layout::vertical([Constraint::Length(10)])
        .flex(Flex::Center)
        .areas(area);
    let [popup] = Layout::horizontal([Constraint::Length(50)])
        .flex(Flex::Center)
        .areas(popup);
    f.render_widget(Clear, popup);
    let (step, question, body) = match wizard.step {
        Step::Name => (
            1,
            "What do you want to do?",
            vec![Line::from(vec![
                "  ".into(),
                wizard.name.clone().fg(ACCENT).bold(),
                "_".fg(ACCENT),
            ])],
        ),
        Step::Kind => (
            2,
            "How often?",
            KINDS
                .iter()
                .enumerate()
                .map(|(i, kind)| {
                    if i == wizard.kind {
                        Line::from(vec![" > ".fg(ACCENT), kind.bold()])
                    } else {
                        Line::from(format!("   {kind}").dark_gray())
                    }
                })
                .collect(),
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
            (3, "Which days?", vec![Line::from(spans)])
        }
        Step::Times => (
            3,
            "How many times per week?",
            vec![Line::from(vec![
                "  < ".dark_gray(),
                wizard.times.to_string().fg(ACCENT).bold(),
                " >".dark_gray(),
            ])],
        ),
    };
    let mut lines = vec![
        Line::from(format!("Step {step} of {}", wizard.total_steps()).dark_gray()),
        Line::from(""),
        Line::from(question.bold()),
        Line::from(""),
    ];
    lines.extend(body);
    let title = if wizard.editing.is_some() {
        " Edit "
    } else {
        " Add "
    };
    let block = Block::bordered()
        .border_set(ASCII_BORDER)
        .border_style(Style::new().fg(ACCENT))
        .title(title);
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

# habitrogue

A terminal habit game for people in software: real-life habits and one-off chores feed a game with depth and a growing pet.

## Language

**Habit**:
A recurring real-life activity the player commits to repeat on a schedule.
_Avoid_: Routine, daily

**Schedule**:
The rule that says when a Habit is due: every day, on fixed weekdays, or a number of times per week on any days.
_Avoid_: Frequency, recurrence

**Game date**:
The day an action counts for: local time minus 4 hours, so a day runs from 04:00 to 04:00. Fixed when the action is recorded and never moves backwards. Weeks run from Monday 04:00 to Monday 04:00.
_Avoid_: Day, calendar date

**Streak**:
The count of consecutive due periods a Habit was fulfilled, in its Schedule's unit: due days for daily and fixed-weekday Habits, weeks for times-per-week Habits.
_Avoid_: Chain, combo

**Freeze**:
A consumable earned in the game that covers one missed period of a Streak. It is spent automatically on a miss; a miss with none left breaks the Streak, which can still be repaired by spending a Freeze within 7 days of the miss.
_Avoid_: Shield, joker, streak saver

**Quest**:
A one-off real-life activity the player completes once and never repeats. Its size (S, M or L) measures how much the player resists doing it, not how long it takes, and can only go down after creation. It pays Gold by size only once matured: created at least a day before it is completed. It may carry an optional due date, which can only move earlier; finishing by it earns a small flat bonus, missing it costs nothing.
_Avoid_: Task, to-do, errand, one-off habit

**Run**:
A week-long expedition through a map of Nodes, ending in a boss. It opens and closes on Monday at 04:00, whether or not the boss was reached, and pays out Essence.
_Avoid_: Season, game, round

**Node**:
One stop on a Run's map: a fight, Elite, event, shop, rest or the Boss. Playing one costs a Step.
_Avoid_: Room, level, encounter

**Step**:
The right to play one Node. One accrues per day, and only a few can be banked, so skipping a day can be caught up but a long absence cannot.
_Avoid_: Energy, turn, action

**Gold**:
The Run's currency, earned by completing Habits (scaled by Streak) and Quests (scaled by size). Spent inside the Run, including on Freezes; what is left converts to Essence when the Run closes.
_Avoid_: Coins, points, XP

**Essence**:
The persistent currency earned when a Run closes. It only buys Unlocks.
_Avoid_: Meta-currency, prestige points

**Unlock**:
A permanent purchase with Essence: an addition to the pool a Run draws from (Node types, items, events) or a Tint for the Pet. Never raw power.
_Avoid_: Upgrade, perk

**Hero**:
The player's character inside a Run: it explores the map, fights and holds the only health bar. It grows within a Run through Gold.
_Avoid_: Avatar, player character

**Item**:
A passive effect the Hero carries in one of a few slots for the rest of the Run. It can be upgraded once at a rest.
_Avoid_: Relic, equipment, gear

**Consumable**:
A single-use effect the Hero spends before a fight or event to change its outcome.
_Avoid_: Potion, charm, one-shot item

**Trait**:
A visible rule an enemy fights by, such as striking first or ignoring the first hit. Ordinary enemies have one; the Boss has two or three.
_Avoid_: Modifier, affix, ability

**Boss**:
The final Node of a Run, shown with its Traits from the Run's first day.
_Avoid_: Final enemy

**Elite**:
A harder fight Node, drawn only in Runs opened after its Unlock was bought: an ordinary enemy with extra HP and ATK, whose win offers a pick of one of three Items instead of the usual rewards. It counts as a fight for the map and for Abilities.
_Avoid_: Miniboss, champion

**Preview**:
The exact outcome of a fight, shown before the player commits to it.
_Avoid_: Forecast, simulation, prediction

**Pet**:
The untouchable companion that follows the Hero through every Run. It never takes damage and has no needs; it grows only from XP.
_Avoid_: Creature, familiar, mascot

**XP**:
What the Pet earns, a fixed amount per Pi task. It only ever goes up and only advances the Pet's Stage.
_Avoid_: Experience points, Gold

**Pi task**:
A finished, non-aborted request in a top-level pi session during which pi itself successfully edited or wrote at least one file. Subagent runs are not Pi tasks.
_Avoid_: Job, agent run, prompt

**Stage**:
One of a few discrete steps of the Pet's growth. Each Stage persists across Runs, changes the Pet's look and opens one Ability.
_Avoid_: Level, evolution, form

**Ability**:
A Pet power opened by a Stage. The player brings one Ability into each Run, chosen before its first Node. It acts on the map, shops or events, such as skipping a fight, turning a Node into a rest or rerolling a shop, and never on damage or the Hero's stats.
_Avoid_: Skill, perk, move

**Charge**:
One use of the Ability brought into a Run. A Run starts with a fixed number of Charges, and they do not carry over to the next Run.
_Avoid_: Use, cooldown, mana

**Tint**:
A colour the Pet's sprite is drawn in at every Stage, purely visual. The default is always owned; the others are Unlocks. The picked Tint persists across Runs.
_Avoid_: Skin, cosmetic, colour

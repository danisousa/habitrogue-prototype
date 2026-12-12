//! Run engine: map, enemy and shop stock generation from a Run's seed, Step accrual and the Hero's HP.

use chrono::NaiveDate;

use crate::balance;
use crate::fight::{self, Consumable, Enemy, Fighter, Item, Trait};
use crate::{Goods, NodeKind, Outcome, Reward};

/// Steps left today: one accrues per Game date from `opened_on`, banked up to [`balance::STEP_CAP`], minus those spent on `played_on` dates.
pub fn steps(opened_on: NaiveDate, today: NaiveDate, played_on: &[NaiveDate]) -> u32 {
    let mut steps = 0;
    for date in opened_on.iter_days().take_while(|d| *d <= today) {
        steps = (steps + 1).min(balance::STEP_CAP);
        steps -= played_on.iter().filter(|p| **p == date).count() as u32;
    }
    steps
}

/// The Hero at `hp` with its base ATK and DEF.
pub fn hero(hp: u32) -> Fighter {
    Fighter {
        hp,
        atk: balance::HERO_ATK,
        def: balance::HERO_DEF,
    }
}

/// One Node played, with the Items the Hero held and the Consumables it spent there.
pub struct Played {
    pub node: usize,
    pub items: Vec<Item>,
    pub consumables: Vec<Consumable>,
    /// Whether the Hero upgraded an Item here instead of healing, at a rest.
    pub upgraded: bool,
    /// The outcome of the option taken, at an event.
    pub event: Option<Outcome>,
    /// Whether Scout skipped it, at a fight.
    pub scouted: bool,
}

/// The Hero's HP after the Nodes `played`, one per layer of `map`, drawn with `seed`.
pub fn hero_hp(seed: u64, map: &[Vec<NodeKind>], played: &[Played]) -> u32 {
    let mut hp = balance::HERO_HP;
    for (layer, play) in played.iter().enumerate() {
        match map[layer][play.node] {
            NodeKind::Rest if !play.upgraded => {
                hp = (hp + balance::REST_HEAL).min(balance::HERO_HP)
            }
            NodeKind::Event => {
                let outcome = play.event.unwrap();
                hp = hp.saturating_add_signed(outcome.hp).min(balance::HERO_HP)
            }
            NodeKind::Fight | NodeKind::Boss if !play.scouted => {
                hp = fight::resolve(
                    &hero(hp),
                    &foe(seed, map, layer, play.node),
                    &play.items,
                    &play.consumables,
                )
                .hero_hp
            }
            _ => {}
        }
    }
    hp
}

/// What a Run's generation draws from: the base content plus the Unlocks owned when it opened.
pub struct Pool {
    pub items: Vec<Item>,
    /// Events by their position in [`balance::EVENTS`].
    pub events: Vec<usize>,
}

/// The `stock`th stock of the shop Node at `node` in `layer` of the map for `seed`, 0 before any reroll: distinct Items from `pool`, then distinct Consumables.
pub fn shop(seed: u64, pool: &Pool, layer: usize, node: usize, stock: usize) -> Vec<Goods> {
    let mut rng = Rng(seed
        ^ ((layer * 8 + node + 1) as u64).wrapping_mul(0xA24B_AED4_963E_E407)
        ^ (stock as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F));
    let items = rng.sample(pool.items.len(), balance::SHOP_ITEMS);
    let consumables = rng.sample(balance::CONSUMABLES.len(), balance::SHOP_CONSUMABLES);
    items
        .into_iter()
        .map(|i| Goods::Item(pool.items[i]))
        .chain(
            consumables
                .into_iter()
                .map(|c| Goods::Consumable(balance::CONSUMABLES[c].0)),
        )
        .collect()
}

/// The rewards of the fight Node at `node` in `layer` of the map for `seed`: an Item from `pool`, a Consumable and a Freeze.
pub fn rewards(seed: u64, pool: &Pool, layer: usize, node: usize) -> Vec<Reward> {
    let mut rng = Rng(seed ^ ((layer * 8 + node + 1) as u64).wrapping_mul(0x9FB2_1C65_1E98_DF25));
    let item = pool.items[rng.below(pool.items.len() as u64) as usize];
    let consumable = balance::CONSUMABLES[rng.below(balance::CONSUMABLES.len() as u64) as usize].0;
    vec![
        Reward::Item(item),
        Reward::Consumable(consumable),
        Reward::Freeze,
    ]
}

/// The event of the event Node at `node` in `layer` of the map for `seed`, drawn from `pool`, as its position in [`balance::EVENTS`].
pub fn event(seed: u64, pool: &Pool, layer: usize, node: usize) -> usize {
    let mut rng = Rng(seed ^ ((layer * 8 + node + 1) as u64).wrapping_mul(0xE703_7ED1_A0B4_28DB));
    pool.events[rng.below(pool.events.len() as u64) as usize]
}

/// The enemy of the fight Node at `node` in `layer` of the map for `seed`, from [`balance::ENEMIES`].
pub fn enemy(seed: u64, layer: usize, node: usize) -> Enemy {
    // Mixing the position in keeps each Node's enemy independent of how the map was drawn.
    let mut rng = Rng(seed ^ ((layer * 8 + node + 1) as u64).wrapping_mul(0xD6E8_FEB8_6659_FD93));
    let at = (layer + rng.below(2) as usize).min(balance::ENEMIES.len() - 1);
    let (name, hp, atk, def, trait_) = balance::ENEMIES[at];
    Enemy {
        name,
        stats: Fighter { hp, atk, def },
        traits: vec![trait_],
    }
}

/// The enemy at the fight or Boss Node at `node` in `layer` of `map`, drawn from `seed`.
pub fn foe(seed: u64, map: &[Vec<NodeKind>], layer: usize, node: usize) -> Enemy {
    if map[layer][node] == NodeKind::Boss {
        boss(seed)
    } else {
        enemy(seed, layer, node)
    }
}

/// The Boss of the map for `seed`: one of [`balance::BOSSES`] with 2 or 3 distinct Traits.
pub fn boss(seed: u64) -> Enemy {
    let mut rng = Rng(seed ^ 0x2545_F491_4F6C_DD1D);
    let (name, hp, atk, def) = balance::BOSSES[rng.below(balance::BOSSES.len() as u64) as usize];
    let all = [Trait::Fast, Trait::Armoured, Trait::Thorns];
    let count = 2 + rng.below(2) as usize;
    Enemy {
        name,
        stats: Fighter { hp, atk, def },
        traits: rng
            .sample(all.len(), count)
            .into_iter()
            .map(|t| all[t])
            .collect(),
    }
}

/// Layers of choices before the Boss.
pub const LAYERS: usize = 6;

/// Deterministic generator (splitmix64), so a Run's seed always yields the same map.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    /// `k` distinct indices below `n`, in drawn order.
    fn sample(&mut self, n: usize, k: usize) -> Vec<usize> {
        let mut pool: Vec<usize> = (0..n).collect();
        (0..k)
            .map(|_| pool.swap_remove(self.below(pool.len() as u64) as usize))
            .collect()
    }

    fn pick(&mut self, weights: &[(NodeKind, u64)]) -> NodeKind {
        let mut roll = self.below(weights.iter().map(|(_, w)| w).sum());
        for (kind, weight) in weights {
            if roll < *weight {
                return *kind;
            }
            roll -= weight;
        }
        unreachable!()
    }
}

/// The map for `seed`: [`LAYERS`] layers of 2–3 Nodes, each with a non-fight Node, then the Boss alone.
pub fn map(seed: u64) -> Vec<Vec<NodeKind>> {
    let mut rng = Rng(seed);
    let mut map: Vec<Vec<NodeKind>> = (0..LAYERS)
        .map(|_| {
            let size = 2 + rng.below(2) as usize;
            let mut layer: Vec<NodeKind> = (0..size)
                .map(|_| rng.pick(&balance::NODE_WEIGHTS))
                .collect();
            if layer.iter().all(|n| *n == NodeKind::Fight) {
                let at = rng.below(size as u64) as usize;
                layer[at] = rng.pick(&balance::NODE_WEIGHTS[1..]);
            }
            layer
        })
        .collect();
    map.push(vec![NodeKind::Boss]);
    map
}

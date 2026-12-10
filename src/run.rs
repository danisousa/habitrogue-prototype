//! Run engine: map and enemy generation from a Run's seed, Step accrual and the Hero's HP.

use chrono::NaiveDate;

use crate::NodeKind;
use crate::balance;
use crate::fight::{self, Enemy, Fighter};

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

/// The Hero's HP after the Nodes played, each `node` an index into its layer of the map for `seed`.
pub fn hero_hp(seed: u64, played: &[usize]) -> u32 {
    let map = map(seed);
    let mut hp = balance::HERO_HP;
    for (layer, node) in played.iter().enumerate() {
        match map[layer][*node] {
            NodeKind::Rest => hp = (hp + balance::REST_HEAL).min(balance::HERO_HP),
            NodeKind::Fight => hp = fight::resolve(&hero(hp), &enemy(seed, layer, *node)).hero_hp,
            _ => {}
        }
    }
    hp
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

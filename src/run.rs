//! Run engine: map generation from a Run's seed, Step accrual and the Hero's HP.

use chrono::NaiveDate;

use crate::NodeKind;
use crate::balance;

/// Steps left today: one accrues per Game date from `opened_on`, banked up to [`balance::STEP_CAP`], minus those spent on `played_on` dates.
pub fn steps(opened_on: NaiveDate, today: NaiveDate, played_on: &[NaiveDate]) -> u32 {
    let mut steps = 0;
    for date in opened_on.iter_days().take_while(|d| *d <= today) {
        steps = (steps + 1).min(balance::STEP_CAP);
        steps -= played_on.iter().filter(|p| **p == date).count() as u32;
    }
    steps
}

/// The Hero's HP after the Nodes played, each `node` an index into its layer of `map`.
pub fn hero_hp(map: &[Vec<NodeKind>], played: &[usize]) -> u32 {
    let mut hp = balance::HERO_HP;
    for (layer, node) in played.iter().enumerate() {
        if map[layer][*node] == NodeKind::Rest {
            hp = (hp + balance::REST_HEAL).min(balance::HERO_HP);
        }
    }
    hp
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

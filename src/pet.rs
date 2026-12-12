//! Pet progression: the Pi task rule over raw pi facts, the XP they add up to and the Stage it reaches.

use crate::balance;
use crate::store::PiFact;

/// Whether `fact` is a Pi task: not aborted, not a subagent run, and at least one successful `edit` or `write`.
fn is_pi_task(fact: &PiFact) -> bool {
    !fact.aborted && !fact.is_child && fact.succeeded_edits > 0
}

/// The Stage `xp` reaches, from 1.
pub fn stage(xp: u32) -> u32 {
    balance::STAGE_XP.iter().filter(|from| xp >= **from).count() as u32
}

/// The XP `facts` earn.
pub fn xp(facts: &[PiFact]) -> u32 {
    facts.iter().filter(|f| is_pi_task(f)).count() as u32 * balance::XP_PER_PI_TASK
}

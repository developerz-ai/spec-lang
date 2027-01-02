//! What comes after the last step of a trace when nobody calls any more and nothing goes wrong: what waits runs, what
//! falls due happens, until nothing can change or it was watched for long enough. A law sees it only through
//! `t.eventually(..)` and `t.within(..)`.

use crate::scenario::{Ctx, halt_diag};
use spec_lang_diag::Diag;
use spec_lang_engine::Interp;
use spec_lang_engine::machine::clock::Waits;
use spec_lang_engine::machine::policy::Outside;
use spec_lang_engine::value::{Snapshot, Tail};
use spec_lang_world::choice::Picks;
use std::collections::BTreeSet;

/// How many things may fall due, and how much may run after each of them, before nobody looks any longer.
const WATCHED: u32 = 1000;
/// The same where the law says for how long it asks: that may be an hour of a timer that rings every second.
const WATCHED_FOR_A_TIME: u32 = 10_000;

/// The tail behind the world of `it`, the `index`-th of the trace. `horizon`: a time that no question goes beyond. Each
/// thing that falls due is a choice of its own in what its steps may hold.
pub(crate) fn tail(ctx: &Ctx<'_>, it: &mut Interp<'_>, index: usize, horizon: Option<i128>) -> Result<Tail, Diag> {
    let stopped = |h| halt_diag(ctx.prog, h, None);
    it.only_watches();
    it.machine.picks = Picks::First;
    let policy = &mut it.machine.policy;
    (policy.again, policy.outside, policy.crash, policy.ties) = (false, Outside::AsAsked, false, false);
    let mut tail = Tail::default();
    // The timers that rang since something changed, and changed nothing.
    let mut idle = BTreeSet::new();
    for _ in 0..horizon.map_or(WATCHED, |_| WATCHED_FOR_A_TIME) {
        for _ in 0..WATCHED {
            if !it.run_ready(0).map_err(stopped)? {
                break;
            }
            it.steps_fit().map_err(stopped)?;
        }
        if keep(it, &mut tail, index) {
            idle.clear();
        }
        if it.waiting() > 0 {
            break;
        }
        let due = it.due().map_err(stopped)?;
        let idle_ones = |rule, n| idle.contains(&(rule, n)) && ctx.prog.is_the_same_at_any_time(rule);
        let Some(next) = due.first().filter(|_| !it.only_rings(idle_ones)) else {
            tail.rest = true;
            break;
        };
        tail.end = next.at;
        if horizon.is_some_and(|horizon| next.at > horizon) {
            break;
        }
        if it.is_watched_enough() {
            tail.full = true;
            break;
        }
        it.chooses();
        it.run_due(0).map_err(stopped)?;
        it.steps_fit().map_err(stopped)?;
        let changed = keep(it, &mut tail, index);
        match next.what {
            Waits::Timer(rule, n) if !changed && it.waiting() == 0 => drop(idle.insert((rule, n))),
            _ => idle.clear(),
        }
    }
    Ok(tail)
}

/// The worlds of what happened now, and whether one of them is another than before.
fn keep(it: &mut Interp<'_>, tail: &mut Tail, index: usize) -> bool {
    let mut changed = false;
    for r in it.machine.log.iter_mut().flat_map(std::mem::take) {
        changed |= r.before != r.after;
        let index = u32::try_from(index + tail.worlds.len() + 1).unwrap_or(u32::MAX);
        tail.worlds.push(Snapshot { world: r.after, index });
    }
    changed
}

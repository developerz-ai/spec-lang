//! Module `hop.laws`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, R, Range};
use crate::machine::Machine;

/// the hero plays the levels there are: nothing else is ever the stage, so every other law starts in one
///
/// Law `hop.laws.the_stage_is_a_level`, `hop/laws.slg:7`.
pub fn the_stage_is_a_level(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.states,
        |w: crate::machine::World| -> R<bool> {
            rt::list::any(
                &(Range {
                    lo: 1,
                    hi: 2,
                    inclusive: true,
                })
                    .list()?,
                |n: Int| -> R<bool> { Ok(w.stage == crate::hop::levels::level(n)?) },
            )
        },
    )
}

/// a gem once taken stays taken until the level starts again
///
/// Law `hop.laws.taken_only_grows`, `hop/laws.slg:11`.
pub fn taken_only_grows(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.steps,
        |s: crate::machine::Step| -> R<bool> {
            rt::list::all(
                &s.before.taken.iter().cloned().collect::<Vec<_>>(),
                |g: Int| -> R<bool> { Ok(s.after.taken.contains(&g)) },
            )
        },
    )
}

/// lives only go down during play
///
/// Law `hop.laws.lives_never_rise`, `hop/laws.slg:15`.
pub fn lives_never_rise(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.steps,
        |it: crate::machine::Step| -> R<bool> { Ok(it.after.lives <= it.before.lives) },
    )
}

/// a finished game is final: a step is refused and nothing moves
///
/// Law `hop.laws.over_is_final`, `hop/laws.slg:19`.
pub fn over_is_final(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.steps,
        |s: crate::machine::Step| -> R<bool> {
            Ok(
                !(s.before.mode != crate::hop::model::Mode::Playing)
                    || ((matches!(&s.reply, crate::machine::Reply::Err(_)))
                        && (s.after == s.before)),
            )
        },
    )
}

/// time moves one tick per accepted step
///
/// Law `hop.laws.one_tick_per_step`, `hop/laws.slg:23`.
pub fn one_tick_per_step(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.steps,
        |s: crate::machine::Step| -> R<bool> {
            Ok(
                !(matches!(&s.reply, crate::machine::Reply::Ok(_)))
                    || (s.after.ticks == rt::int::add(s.before.ticks, 1)?),
            )
        },
    )
}

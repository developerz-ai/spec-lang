//! Module `hop.laws`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, R, Range};
use crate::machine::Machine;

/// the hero plays the levels there are: nothing else is ever the stage, so every other law starts in one
///
/// Law `hop.laws.the_stage_is_a_level`, `hop/laws.slg:8`.
pub fn the_stage_is_a_level(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.states,
        |w: &crate::machine::Moment| -> R<bool> {
            rt::list::any(
                &(Range {
                    lo: 1,
                    hi: 2,
                    inclusive: true,
                })
                    .list()?,
                |&n: &Int| -> R<bool> { Ok(w.stage == crate::hop::levels::level(n)?) },
            )
        },
    )
}

/// whatever was played before, a level begins with three lives, nothing taken and every crawler at home
///
/// Law `hop.laws.every_start_is_alike`, `hop/laws.slg:12`.
pub fn every_start_is_alike(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &rt::list::map(
            &t.steps,
            |it: &crate::machine::Step| -> R<crate::machine::Moment> {
                Ok(it.after.clone())
            },
        )?,
        |w: &crate::machine::Moment| -> R<bool> {
            Ok(
                w.mode == crate::hop::model::Mode::Playing && w.lives == 3
                    && w.ticks == 0 && rt::int::count(w.taken.len()) == 0
                    && w.player
                        == crate::hop::model::Player::new(
                            w.stage.start.clone(),
                            None,
                            None,
                            None,
                            None,
                            None,
                            None,
                        )?
                    && w.crawlers.values().cloned().collect::<Vec<_>>()
                        == w.stage.crawlers,
            )
        },
    )
}

/// a gem once taken stays taken until the level starts again
///
/// Law `hop.laws.taken_only_grows`, `hop/laws.slg:23`.
pub fn taken_only_grows(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.steps,
        |s: &crate::machine::Step| -> R<bool> {
            rt::list::all(
                &s.before.taken.iter().cloned().collect::<Vec<_>>(),
                |&g: &Int| -> R<bool> { Ok(s.after.taken.contains(&g)) },
            )
        },
    )
}

/// lives only go down during play
///
/// Law `hop.laws.lives_never_rise`, `hop/laws.slg:27`.
pub fn lives_never_rise(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.steps,
        |it: &crate::machine::Step| -> R<bool> { Ok(it.after.lives <= it.before.lives) },
    )
}

/// a finished game is final: a step is refused and nothing moves
///
/// Law `hop.laws.over_is_final`, `hop/laws.slg:31`.
pub fn over_is_final(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.steps,
        |s: &crate::machine::Step| -> R<bool> {
            Ok(
                s.before.mode == crate::hop::model::Mode::Playing
                    || ((s.reply.is_err()) && s.after == s.before),
            )
        },
    )
}

/// time moves one tick per accepted step
///
/// Law `hop.laws.one_tick_per_step`, `hop/laws.slg:35`.
pub fn one_tick_per_step(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.steps,
        |s: &crate::machine::Step| -> R<bool> {
            Ok(!(s.reply.is_ok()) || s.after.ticks == rt::int::add(s.before.ticks, 1)?)
        },
    )
}

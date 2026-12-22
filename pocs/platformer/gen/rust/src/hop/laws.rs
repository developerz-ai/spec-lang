//! Module `hop.laws`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, R, Range};
use crate::machine::Machine;

/// Rule set `hop.laws.Play`, `hop/laws.slg:9`.
/// The calls of `hop.world.start`, `hop.world.step`: a value of it is a `crate::machine::Event` of one of them.
pub type Play = crate::machine::Event;

/// the hero plays the levels there are: nothing else is ever the stage, so every other law starts in one
///
/// Law `hop.laws.the_stage_is_a_level`, `hop/laws.slg:11`.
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

/// the hero is never inside a solid
///
/// Law `hop.laws.never_inside_a_solid`, `hop/laws.slg:15`.
pub fn never_inside_a_solid(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.states,
        |w: crate::machine::World| -> R<bool> {
            rt::list::all(
                &w.stage.solids,
                |s: crate::hop::model::Solid| -> R<bool> {
                    Ok(
                        !crate::hop::geom::overlaps(
                            crate::hop::physics::body(w.player.at.clone())?,
                            s.r#box.clone(),
                        )?,
                    )
                },
            )
        },
    )
}

/// speeds stay in bounds, so a body never passes through a solid in one tick
///
/// Law `hop.laws.speed_is_bounded`, `hop/laws.slg:20`.
pub fn speed_is_bounded(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.states,
        |w: crate::machine::World| -> R<bool> {
            Ok(
                ((rt::int::abs(w.player.vel.x)? <= crate::hop::physics::RUN_SPEED)
                    && (rt::int::abs(w.player.vel.z)? <= crate::hop::physics::RUN_SPEED))
                    && {
                        let tmp1 = rt::int::sub(0, crate::hop::physics::MAX_FALL)?;
                        {
                            let tmp2 = w.player.vel.y;
                            tmp1 <= tmp2
                                && {
                                    let tmp3 = crate::hop::physics::JUMP_SPEED;
                                    tmp2 <= tmp3
                                }
                        }
                    },
            )
        },
    )
}

/// a gem once taken stays taken until the level starts again
///
/// Law `hop.laws.taken_only_grows`, `hop/laws.slg:26`.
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
/// Law `hop.laws.lives_never_rise`, `hop/laws.slg:30`.
pub fn lives_never_rise(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.steps,
        |it: crate::machine::Step| -> R<bool> { Ok(it.after.lives <= it.before.lives) },
    )
}

/// no lives left is exactly a lost game
///
/// Law `hop.laws.lost_means_no_lives`, `hop/laws.slg:34`.
pub fn lost_means_no_lives(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.states,
        |w: crate::machine::World| -> R<bool> {
            Ok((w.lives == 0) == (w.mode == crate::hop::model::Mode::Lost))
        },
    )
}

/// a finished game is final: a step is refused and nothing moves
///
/// Law `hop.laws.over_is_final`, `hop/laws.slg:38`.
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
/// Law `hop.laws.one_tick_per_step`, `hop/laws.slg:42`.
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

/// a taken gem is one the level has
///
/// Law `hop.laws.taken_are_real_gems`, `hop/laws.slg:46`.
pub fn taken_are_real_gems(_m: &mut Machine, t: crate::machine::Trace) -> R<bool> {
    rt::list::all(
        &t.states,
        |w: crate::machine::World| -> R<bool> {
            rt::list::all(
                &w.taken.iter().cloned().collect::<Vec<_>>(),
                |n: Int| -> R<bool> {
                    rt::list::any(
                        &w.stage.gems,
                        |it: crate::hop::model::Gem| -> R<bool> { Ok(it.no == n) },
                    )
                },
            )
        },
    )
}

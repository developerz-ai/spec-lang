//! Module `hop.tests.moves`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Range};
use crate::machine::Machine;

/// Constant `hop.tests.moves.right`, `hop/tests/moves.slg:7`.
pub fn right() -> R<&'static crate::hop::model::Pad> {
    static KEPT: std::sync::OnceLock<crate::hop::model::Pad> = std::sync::OnceLock::new();
    rt::memo::once(
        &KEPT,
        || { crate::hop::model::Pad::new(None, Some(true), None, None, None) },
    )
}

/// Constant `hop.tests.moves.jump`, `hop/tests/moves.slg:8`.
pub fn jump() -> R<&'static crate::hop::model::Pad> {
    static KEPT: std::sync::OnceLock<crate::hop::model::Pad> = std::sync::OnceLock::new();
    rt::memo::once(
        &KEPT,
        || { crate::hop::model::Pad::new(None, None, None, None, Some(true)) },
    )
}

/// Constant `hop.tests.moves.rest`, `hop/tests/moves.slg:9`.
pub fn rest() -> R<&'static crate::hop::model::Pad> {
    static KEPT: std::sync::OnceLock<crate::hop::model::Pad> = std::sync::OnceLock::new();
    rt::memo::once(
        &KEPT,
        || { crate::hop::model::Pad::new(None, None, None, None, None) },
    )
}

/// Test `hop.tests.moves.standing_still_stays_put`, `hop/tests/moves.slg:11`.
pub fn standing_still_stays_put(m: &mut Machine) -> R<()> {
    crate::hop::world::start(m, 1)?;
    for _i in (Range {
        lo: 1,
        hi: 30,
        inclusive: true,
    })
        .list()?
    {
        crate::hop::world::step(m, rest()?)?;
    }
    rt::assert(m.world.player.at == crate::hop::geom::Vec3::new(0, 0, 0)?)?;
    rt::assert(m.world.player.grounded)?;
    rt::assert(
        crate::hop::world::summary(m)? == "end 30 playing gems 0/3 lives 3 at 0,0,0",
    )?;
    Ok(())
}

/// the first tick starts in the air, so it gains 1; then 2 a tick up to 16
///
/// Test `hop.tests.moves.running_reaches_full_speed`, `hop/tests/moves.slg:19`.
pub fn running_reaches_full_speed(m: &mut Machine) -> R<()> {
    crate::hop::world::start(m, 1)?;
    for _i in (Range {
        lo: 1,
        hi: 10,
        inclusive: true,
    })
        .list()?
    {
        crate::hop::world::step(m, right()?)?;
    }
    rt::assert(m.world.player.vel.x == 16)?;
    rt::assert(m.world.player.at.x == 96)?;
    rt::assert(m.world.player.yaw == 0)?;
    Ok(())
}

/// the way into the picture is as fast as the way along it
///
/// Test `hop.tests.moves.running_away_from_the_camera`, `hop/tests/moves.slg:28`.
pub fn running_away_from_the_camera(m: &mut Machine) -> R<()> {
    crate::hop::world::start(m, 1)?;
    for _i in (Range {
        lo: 1,
        hi: 10,
        inclusive: true,
    })
        .list()?
    {
        crate::hop::world::step(
            m,
            &crate::hop::model::Pad::new(None, None, Some(true), None, None)?,
        )?;
    }
    rt::assert(m.world.player.at == crate::hop::geom::Vec3::new(0, 0, -96)?)?;
    rt::assert(m.world.player.yaw == 90)?;
    Ok(())
}

/// a held jump rises 38 + 36 + ... + 2 = 380 sub-metres
///
/// Test `hop.tests.moves.a_held_jump_peaks_at_380`, `hop/tests/moves.slg:36`.
pub fn a_held_jump_peaks_at_380(m: &mut Machine) -> R<()> {
    crate::hop::world::start(m, 1)?;
    crate::hop::world::step(m, rest()?)?;
    let mut top: Int = 0;
    for _i in (Range {
        lo: 1,
        hi: 50,
        inclusive: true,
    })
        .list()?
    {
        crate::hop::world::step(m, jump()?)?;
        top = top.max(Int::from(m.world.player.at.y));
    }
    rt::assert(top == 380)?;
    rt::assert(m.world.player.grounded)?;
    Ok(())
}

/// let go after one tick: 38, then cut to 16 and fall away: 14 + 12 + ... + 2 more
///
/// Test `hop.tests.moves.a_short_hop_peaks_at_94`, `hop/tests/moves.slg:49`.
pub fn a_short_hop_peaks_at_94(m: &mut Machine) -> R<()> {
    crate::hop::world::start(m, 1)?;
    crate::hop::world::step(m, rest()?)?;
    crate::hop::world::step(m, jump()?)?;
    let mut top: Int = 0;
    for _i in (Range {
        lo: 1,
        hi: 30,
        inclusive: true,
    })
        .list()?
    {
        crate::hop::world::step(m, rest()?)?;
        top = top.max(Int::from(m.world.player.at.y));
    }
    rt::assert(top == 94)?;
    rt::assert(
        crate::machine::out_text(m)? == "0 level meadow\n1 land\n2 jump\n20 land\n",
    )?;
    Ok(())
}

/// holding jump through a landing does not jump again
///
/// Test `hop.tests.moves.a_jump_needs_a_fresh_press`, `hop/tests/moves.slg:63`.
pub fn a_jump_needs_a_fresh_press(m: &mut Machine) -> R<()> {
    crate::hop::world::start(m, 1)?;
    crate::hop::world::step(m, rest()?)?;
    for _i in (Range {
        lo: 1,
        hi: 60,
        inclusive: true,
    })
        .list()?
    {
        crate::hop::world::step(m, jump()?)?;
    }
    rt::assert(m.world.player.grounded)?;
    rt::assert(m.world.player.at.y == 0)?;
    Ok(())
}

/// Test `hop.tests.moves.a_jump_just_after_the_edge_still_counts`, `hop/tests/moves.slg:72`.
pub fn a_jump_just_after_the_edge_still_counts(m: &mut Machine) -> R<()> {
    crate::hop::world::step(m, rest()?)?;
    rt::assert(!m.world.player.grounded)?;
    crate::hop::world::step(m, jump()?)?;
    rt::assert(m.world.player.vel.y == 38)?;
    Ok(())
}

/// five ticks without a floor are forgiven, six are not
///
/// Test `hop.tests.moves.a_jump_counts_for_so_long`, `hop/tests/moves.slg:80`.
pub fn a_jump_counts_for_so_long(m: &mut Machine, late: Int) -> R<Int> {
    rt::digest::value("late", &late);
    for _i in (Range {
        lo: 1,
        hi: late,
        inclusive: true,
    })
        .list()?
    {
        crate::hop::world::step(m, rest()?)?;
    }
    crate::hop::world::step(m, jump()?)?;
    Ok(Int::from(m.world.player.vel.y))
}

/// the ticks after an edge are for one jump, not for a second one in the air
///
/// Test `hop.tests.moves.one_edge_one_jump`, `hop/tests/moves.slg:89`.
pub fn one_edge_one_jump(m: &mut Machine) -> R<()> {
    crate::hop::world::step(m, jump()?)?;
    crate::hop::world::step(m, rest()?)?;
    crate::hop::world::step(m, jump()?)?;
    rt::assert(m.world.player.vel.y < 16)?;
    Ok(())
}

/// Test `hop.tests.moves.a_wall_stops_the_body_flush`, `hop/tests/moves.slg:98`.
pub fn a_wall_stops_the_body_flush(m: &mut Machine) -> R<()> {
    for _i in (Range {
        lo: 1,
        hi: 10,
        inclusive: true,
    })
        .list()?
    {
        crate::hop::world::step(m, right()?)?;
    }
    rt::assert(m.world.player.at.x == 2496)?;
    rt::assert(m.world.player.vel.x == 0)?;
    Ok(())
}

/// Test `hop.tests.moves.a_ceiling_stops_a_jump`, `hop/tests/moves.slg:105`.
pub fn a_ceiling_stops_a_jump(m: &mut Machine) -> R<()> {
    let mut top: Int = 0;
    for _i in (Range {
        lo: 1,
        hi: 40,
        inclusive: true,
    })
        .list()?
    {
        crate::hop::world::step(m, jump()?)?;
        top = top.max(Int::from(m.world.player.at.y));
    }
    rt::assert(top == 208)?;
    Ok(())
}

/// Test `hop.tests.moves.a_rider_moves_with_the_mover`, `hop/tests/moves.slg:115`.
pub fn a_rider_moves_with_the_mover(m: &mut Machine) -> R<()> {
    for _i in (Range {
        lo: 1,
        hi: 10,
        inclusive: true,
    })
        .list()?
    {
        crate::hop::world::step(m, rest()?)?;
    }
    rt::assert(m.world.player.at == crate::hop::geom::Vec3::new(1680, 0, 0)?)?;
    rt::assert(m.world.player.riding == Opt::Some(1))?;
    Ok(())
}

/// Test `hop.tests.moves.a_mover_catches_a_falling_body`, `hop/tests/moves.slg:122`.
pub fn a_mover_catches_a_falling_body(m: &mut Machine) -> R<()> {
    for _i in (Range {
        lo: 1,
        hi: 40,
        inclusive: true,
    })
        .list()?
    {
        crate::hop::world::step(m, rest()?)?;
    }
    rt::assert(m.world.player.riding == Opt::Some(1))?;
    rt::assert(m.world.player.at.y == 0)?;
    Ok(())
}

/// a mover is one-way: a body below it keeps falling
///
/// Test `hop.tests.moves.a_mover_never_catches_from_below`, `hop/tests/moves.slg:129`.
pub fn a_mover_never_catches_from_below(m: &mut Machine) -> R<()> {
    crate::hop::world::step(m, rest()?)?;
    rt::assert(m.world.player.at.y < -200)?;
    rt::assert(m.world.player.riding == Opt::None)?;
    Ok(())
}

/// the fastest fall still stops on a floor
///
/// Test `hop.tests.moves.a_fast_fall_lands`, `hop/tests/moves.slg:137`.
pub fn a_fast_fall_lands(m: &mut Machine) -> R<()> {
    crate::hop::world::step(m, rest()?)?;
    rt::assert(m.world.player.vel.y == -48)?;
    for _i in (Range {
        lo: 1,
        hi: 11,
        inclusive: true,
    })
        .list()?
    {
        crate::hop::world::step(m, rest()?)?;
    }
    rt::assert(m.world.player.at.y == 0)?;
    rt::assert(m.world.player.grounded)?;
    Ok(())
}

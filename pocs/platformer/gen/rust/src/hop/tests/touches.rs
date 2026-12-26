//! Module `hop.tests.touches`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, R, Range};
use crate::machine::Machine;
use std::collections::BTreeSet;

/// Constant `hop.tests.touches.rest`, `hop/tests/touches.slg:8`.
pub fn rest() -> R<&'static crate::hop::model::Pad> {
    static KEPT: std::sync::OnceLock<crate::hop::model::Pad> = std::sync::OnceLock::new();
    rt::memo::once(
        &KEPT,
        || { crate::hop::model::Pad::new(None, None, None, None, None) },
    )
}

/// Test `hop.tests.touches.a_gem_is_taken_once`, `hop/tests/touches.slg:10`.
pub fn a_gem_is_taken_once(m: &mut Machine) -> R<()> {
    crate::hop::world::step(m, rest()?)?;
    rt::assert(m.world.taken == BTreeSet::from([3]))?;
    crate::hop::world::step(m, rest()?)?;
    rt::assert(m.world.taken == BTreeSet::from([3]))?;
    rt::assert(crate::machine::out_text(m)? == "1 gem 3\n")?;
    Ok(())
}

/// Test `hop.tests.touches.a_gem_gives_no_life`, `hop/tests/touches.slg:19`.
pub fn a_gem_gives_no_life(m: &mut Machine) -> R<()> {
    crate::hop::world::step(m, rest()?)?;
    rt::assert(m.world.taken == BTreeSet::from([3]))?;
    rt::assert(m.world.lives == 1)?;
    Ok(())
}

/// a gem hangs above the floor: whoever runs under it leaves it there
///
/// Test `hop.tests.touches.a_gem_is_not_taken_from_below`, `hop/tests/touches.slg:26`.
pub fn a_gem_is_not_taken_from_below(m: &mut Machine) -> R<()> {
    crate::hop::world::step(m, rest()?)?;
    rt::assert(m.world.taken == BTreeSet::<Int>::new())?;
    Ok(())
}

/// a life lost keeps the gems taken
///
/// Test `hop.tests.touches.a_fall_keeps_the_gems`, `hop/tests/touches.slg:33`.
pub fn a_fall_keeps_the_gems(m: &mut Machine) -> R<()> {
    crate::hop::world::step(m, rest()?)?;
    rt::assert(m.world.lives == 2)?;
    rt::assert(m.world.taken == BTreeSet::from([1]))?;
    rt::assert(crate::machine::out_text(m)? == "1 fall\n")?;
    Ok(())
}

/// only a falling body stomps; rising into a crawler hurts
///
/// Test `hop.tests.touches.rising_into_a_crawler_hurts`, `hop/tests/touches.slg:42`.
pub fn rising_into_a_crawler_hurts(m: &mut Machine) -> R<()> {
    crate::hop::world::step(m, rest()?)?;
    rt::assert(m.world.lives == 2)?;
    rt::assert(m.world.crawlers.contains_key(&1))?;
    Ok(())
}

/// falling onto the upper half of a crawler removes it and bounces
///
/// Test `hop.tests.touches.a_stomp_removes_the_crawler`, `hop/tests/touches.slg:50`.
pub fn a_stomp_removes_the_crawler(m: &mut Machine) -> R<()> {
    crate::hop::world::step(m, rest()?)?;
    rt::assert(!m.world.crawlers.contains_key(&1))?;
    rt::assert(m.world.player.vel.y == 24 && !m.world.player.grounded)?;
    rt::assert(m.world.lives == 3)?;
    rt::assert(crate::machine::out_text(m)? == "1 stomp 1\n")?;
    Ok(())
}

/// walking into a crawler costs a life and restarts the hero
///
/// Test `hop.tests.touches.a_crawler_hurts_from_the_side`, `hop/tests/touches.slg:60`.
pub fn a_crawler_hurts_from_the_side(m: &mut Machine) -> R<()> {
    crate::hop::world::step(
        m,
        &crate::hop::model::Pad::new(None, Some(true), None, None, None)?,
    )?;
    rt::assert(m.world.lives == 2)?;
    rt::assert(m.world.player.at == crate::hop::levels::meadow()?.start)?;
    rt::assert(m.world.crawlers.contains_key(&1))?;
    Ok(())
}

/// two at once cost one life, and beside the flag the hit counts and not the flag
///
/// Test `hop.tests.touches.one_tick_costs_one_life`, `hop/tests/touches.slg:69`.
pub fn one_tick_costs_one_life(m: &mut Machine) -> R<()> {
    crate::hop::world::step(m, rest()?)?;
    rt::assert(m.world.lives == 2 && m.world.mode == crate::hop::model::Mode::Playing)?;
    rt::assert(crate::machine::out_text(m)? == "1 hit\n")?;
    Ok(())
}

/// the hero is lost below the line, not on it
///
/// Test `hop.tests.touches.the_line_itself_is_no_fall`, `hop/tests/touches.slg:77`.
pub fn the_line_itself_is_no_fall(m: &mut Machine) -> R<()> {
    crate::hop::world::step(m, rest()?)?;
    rt::assert(m.world.player.at.y == -2048 && m.world.lives == 3)?;
    crate::hop::world::step(m, rest()?)?;
    rt::assert(m.world.lives == 2)?;
    Ok(())
}

/// Test `hop.tests.touches.falling_out_costs_a_life`, `hop/tests/touches.slg:86`.
pub fn falling_out_costs_a_life(m: &mut Machine) -> R<()> {
    crate::hop::world::step(m, rest()?)?;
    rt::assert(m.world.lives == 2)?;
    rt::assert(m.world.mode == crate::hop::model::Mode::Playing)?;
    Ok(())
}

/// Test `hop.tests.touches.the_last_life_ends_the_game`, `hop/tests/touches.slg:93`.
pub fn the_last_life_ends_the_game(m: &mut Machine) -> R<()> {
    crate::hop::world::step(m, rest()?)?;
    rt::assert(m.world.mode == crate::hop::model::Mode::Lost)?;
    rt::assert(
        crate::hop::world::summary(m)? == "end 1 lost gems 0/3 lives 0 at 0,0,0",
    )?;
    rt::assert(crate::machine::out_text(m)? == "1 fall\n1 lost\n")?;
    let tmp1 = rt::settle(rt::catch(|| crate::hop::world::step(m, rest()?)))?;
    rt::expect_fail(tmp1, "Over", vec![])?;
    Ok(())
}

/// Test `hop.tests.touches.reaching_the_flag_wins`, `hop/tests/touches.slg:102`.
pub fn reaching_the_flag_wins(m: &mut Machine) -> R<()> {
    crate::hop::world::step(m, rest()?)?;
    rt::assert(m.world.mode == crate::hop::model::Mode::Won)?;
    rt::assert(crate::machine::out_text(m)? == "1 won\n")?;
    let tmp1 = rt::settle(rt::catch(|| crate::hop::world::step(m, rest()?)))?;
    rt::expect_fail(tmp1, "Over", vec![])?;
    Ok(())
}

/// Test `hop.tests.touches.starting_again_resets_everything`, `hop/tests/touches.slg:110`.
pub fn starting_again_resets_everything(m: &mut Machine) -> R<()> {
    crate::hop::world::start(m, 1)?;
    for _i in (Range {
        lo: 1,
        hi: 5,
        inclusive: true,
    })
        .list()?
    {
        crate::hop::world::step(
            m,
            &crate::hop::model::Pad::new(None, Some(true), None, None, None)?,
        )?;
    }
    crate::hop::world::start(m, 2)?;
    rt::assert(m.world.taken == BTreeSet::<Int>::new())?;
    rt::assert(m.world.ticks == 0)?;
    rt::assert(rt::int::count(m.world.crawlers.len()) == 2)?;
    rt::assert(m.world.player.at == crate::hop::levels::ridge()?.start)?;
    Ok(())
}

//! Module `chess.tests.walk`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R};
use crate::machine::Machine;

/// Type `chess.tests.walk.Pick`, `chess/tests/walk.slg:10`.
/// Checked against `0..=255` wherever a value of it is given.
pub type Pick = Int;

/// Type `chess.tests.walk.Near`, `chess/tests/walk.slg:29`.
/// Checked against `0..=12` wherever a value of it is given.
pub type Near = Int;

/// one exception each, and few men, so that every move of a position can be looked at: a check does it a hundred times
///
/// Constant `chess.tests.walk.near`, `chess/tests/walk.slg:12`.
pub fn near() -> R<&'static Vec<crate::chess::position::Position>> {
    static KEPT: std::sync::OnceLock<Vec<crate::chess::position::Position>> = std::sync::OnceLock::new();
    rt::memo::once(
        &KEPT,
        || {
            Ok(
                vec![
                    crate::chess::fen::read(
                        "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
                    )?,
                    crate::chess::fen::read("4k3/8/8/8/4r3/8/4K3/8 w - - 0 1")?,
                    crate::chess::fen::read("8/8/8/8/k2Pp2Q/8/8/3K4 b - d3 0 1")?,
                    crate::chess::fen::read("8/8/8/8/2kPp3/8/8/4K3 b - d3 0 1")?,
                    crate::chess::fen::read("r3k2r/8/8/8/8/8/5r2/4K2R w Kq - 0 1")?,
                    crate::chess::fen::read("4k3/8/8/8/8/4r3/8/R3K2R w KQ - 0 1")?,
                    crate::chess::fen::read("r3kr2/8/8/8/8/8/8/RN2K2R w KQq - 0 1")?,
                    crate::chess::fen::read("rn2k3/8/8/8/8/8/8/RN2K3 w Qq - 0 1")?,
                    crate::chess::fen::read("1n2k3/P7/8/8/8/8/p7/1N2K3 w - - 0 1")?,
                    crate::chess::fen::read("4k3/8/8/7N/4n3/n7/P3P3/4K2N w - - 0 1")?,
                    crate::chess::fen::read("4k3/8/8/1N3N2/8/1N6/8/4K3 w - - 0 1")?,
                    crate::chess::fen::read("7k/8/5KQ1/8/8/8/8/8 w - - 150 120")?,
                    crate::chess::fen::read("8/8/4k3/8/3b4/4K3/8/8 w - - 98 90")?,
                ],
            )
        },
    )
}

/// one of these positions, and now and then one move on from it: few have more than twenty moves, so most picks pass them all over
///
/// Fn `chess.tests.walk.wander`, `chess/tests/walk.slg:31`.
pub fn wander(n: Int, pick: Int) -> R<crate::chess::position::Position> {
    rt::claim(crate::conform::near(&n)?, "argument `n` of chess.tests.walk.wander")?;
    rt::claim(
        crate::conform::pick(&pick)?,
        "argument `pick` of chess.tests.walk.wander",
    )?;
    let p: crate::chess::position::Position = rt::list::at(near()?, n)?.to_owned();
    let tmp1 = rt::list::find(
        &rt::list::drop(&crate::chess::moves::tries(&p)?, rt::int::band(pick, 63)?)?,
        |it: &crate::chess::moves::Move| -> R<bool> {
            crate::chess::moves::allowed(&p, it)
        },
    )?;
    Ok(
        match &tmp1 {
            Opt::None => p.clone(),
            Opt::Some(m_) => crate::chess::moves::after(&p, m_)?,
        },
    )
}

/// another game, from one of these positions, as long as this one has not moved: a beginning and a move are a trace's worth, there are two hundred traces
///
/// Rule `chess.tests.walk.begin`, `chess/tests/walk.slg:40`.
///
/// One atomic step: nothing can end it after its first write.
pub fn begin(m: &mut Machine, n: Int) -> R<()> {
    rt::claim(crate::conform::near(&n)?, "argument `n` of chess.tests.walk.begin")?;
    if !(rt::int::count(m.world.past.len()) == 0) {
        return Err(rt::fail("FarEnough", Vec::new()));
    }
    crate::chess::game::set_up(m, rt::list::at(near()?, n)?)?;
    Ok(())
}

/// a move as the men go. `play` is to refuse it when the king would be taken, and when the game is over
///
/// Rule `chess.tests.walk.step`, `chess/tests/walk.slg:47`.
///
/// One atomic step: nothing can end it after its first write.
pub fn step(m: &mut Machine, n: Int) -> R<()> {
    rt::claim(crate::conform::pick(&n)?, "argument `n` of chess.tests.walk.step")?;
    if !(rt::int::count(m.world.past.len()) == 0) {
        return Err(rt::fail("FarEnough", Vec::new()));
    }
    let goes: Vec<crate::chess::moves::Move> = crate::chess::moves::tries(
        &m.world.current,
    )?;
    if rt::int::count(goes.len()) == 0 {
        return Err(rt::fail("Stuck", vec![]));
    }
    crate::chess::game::play(
        m,
        rt::list::at(&goes, rt::int::modulo(n, rt::int::count(goes.len()))?)?,
    )?;
    Ok(())
}

//! Module `chess.tests.opponent`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R};
use crate::machine::Machine;

/// few moves and something to take, so that looking at everything ends; and two where the game ends: a mate that is near is better than one that is not, and a stalemate is worth nothing
///
/// Constant `chess.tests.opponent.thin`, `chess/tests/opponent.slg:45`.
pub fn thin() -> R<&'static Vec<crate::chess::position::Position>> {
    static KEPT: std::sync::OnceLock<Vec<crate::chess::position::Position>> = std::sync::OnceLock::new();
    rt::memo::once(
        &KEPT,
        || {
            Ok(
                vec![
                    crate::chess::fen::read("8/8/8/8/8/2k5/1p1r4/R1K5 w - - 0 1")?,
                    crate::chess::fen::read("k7/2P5/K7/8/8/8/4p3/3R4 b - - 0 1")?,
                    crate::chess::fen::read("7k/5n1p/6P1/8/8/8/8/K6B w - - 0 1")?,
                    crate::chess::fen::read("7k/8/6K1/8/8/8/8/R7 w - - 0 1")?,
                    crate::chess::fen::read("k7/2Q5/8/8/8/8/8/K7 b - - 0 1")?,
                ],
            )
        },
    )
}

/// the same search with nothing left out and in no clever order: slow, and plainly right
///
/// Fn `chess.tests.opponent.full`, `chess/tests/opponent.slg:30`.
pub fn full(p: &crate::chess::position::Position, depth: Int) -> R<Int> {
    let _nested = rt::budget::nested()?;
    let may: Vec<crate::chess::moves::Move> = crate::chess::moves::legal(p)?;
    if depth == 0 {
        return rt::list::fold(
            &rt::list::those(
                &may,
                |it: &crate::chess::moves::Move| -> R<bool> {
                    Ok(p.board.contains_key(&Int::from(it.to)))
                },
            )?,
            crate::chess::search::weigh(p)?,
            |most: Int, m_: &crate::chess::moves::Move| -> R<Int> {
                Ok(
                    most
                        .max(
                            rt::int::neg(full(&crate::chess::moves::after(p, m_)?, 0)?)?,
                        ),
                )
            },
        );
    }
    if rt::int::count(may.len()) == 0 {
        return Ok(
            if crate::chess::position::in_check(&p.board, &p.turn)? {
                rt::int::sub(crate::chess::search::LOST, depth)?
            } else {
                0
            },
        );
    }
    rt::list::fold(
        &may,
        3 * crate::chess::search::LOST,
        |most: Int, m_: &crate::chess::moves::Move| -> R<Int> {
            Ok(
                most
                    .max(
                        rt::int::neg(
                            full(
                                &crate::chess::moves::after(p, m_)?,
                                rt::int::sub(depth, 1)?,
                            )?,
                        )?,
                    ),
            )
        },
    )
}

/// mate in one, a queen for nothing, a man won though it is taken back
///
/// Test `chess.tests.opponent.best_move`, `chess/tests/opponent.slg:15`.
pub fn best_move(_m: &mut Machine, t: String, depth: Int) -> R<String> {
    rt::claim(
        crate::conform::depth(&depth)?,
        "argument `depth` of chess.tests.opponent.best_move",
    )?;
    rt::digest::value("t", &t);
    rt::digest::value("depth", &depth);
    let p: crate::chess::position::Position = crate::chess::fen::read(&t)?;
    let found: Opt<crate::chess::moves::Move> = crate::chess::search::best(&p, depth)?;
    if found == Opt::None {
        return Ok(String::from("none"));
    }
    crate::chess::notation::said(
        &p,
        &crate::chess::moves::legal(&p)?,
        &match found.clone() {
            Opt::Some(x) => x,
            Opt::None => return Err(rt::fail("NoMove", vec![])),
        },
    )
}

/// Test `chess.tests.opponent.leaving_moves_out_changes_nothing`, `chess/tests/opponent.slg:54`.
pub fn leaving_moves_out_changes_nothing(_m: &mut Machine) -> R<()> {
    for p in thin()? {
        rt::assert(crate::chess::search::worth(p, 1)? == full(p, 1)?)?;
        rt::assert(crate::chess::search::worth(p, 2)? == full(p, 2)?)?;
    }
    Ok(())
}

/// the dearest prize is looked at first and is defended here: the free knight is the better one
///
/// Test `chess.tests.opponent.the_first_capture_is_not_the_last_word`, `chess/tests/opponent.slg:61`.
pub fn the_first_capture_is_not_the_last_word(_m: &mut Machine) -> R<()> {
    let p: crate::chess::position::Position = crate::chess::fen::read(
        "7k/8/4p3/3r4/n7/8/8/K2Q4 w - - 0 1",
    )?;
    rt::assert(crate::chess::search::worth(&p, 0)? == full(&p, 0)?)?;
    Ok(())
}

/// the machine's move is a move of the game: it can end it, and there is none after that
///
/// Test `chess.tests.opponent.the_machine_plays`, `chess/tests/opponent.slg:67`.
pub fn the_machine_plays(m: &mut Machine) -> R<()> {
    crate::chess::game::set_up(
        m,
        &crate::chess::fen::read("6k1/5ppp/8/8/8/8/8/K3R3 w - - 0 1")?,
    )?;
    crate::chess::opponent::answer(m, None)?;
    rt::assert(
        (crate::chess::game::verdict(m)?
            == (crate::chess::ending::Verdict::Mate {
                winner: crate::chess::board::Side::White,
            })) && rt::int::count(m.world.past.len()) == 1,
    )?;
    let tmp1 = rt::settle(crate::chess::opponent::answer(m, None))?;
    rt::expect_fail(tmp1, "GameOver", vec![])?;
    Ok(())
}

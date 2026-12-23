//! Module `chess.tests.rules`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Opt, R};
use crate::machine::Machine;

/// Fn `chess.tests.rules.may`, `chess/tests/rules.slg:12`.
pub fn may(t: &str, r#move: &str) -> R<bool> {
    let p: crate::chess::position::Position = crate::chess::fen::read(t)?;
    rt::list::any(
        &crate::chess::moves::legal(&p)?,
        |it: &crate::chess::moves::Move| -> R<bool> {
            Ok(crate::chess::notation::by_squares(it)? == *r#move)
        },
    )
}

/// out of check, through check, into check: never. A rook may pass an attacked square, the king may not
///
/// Test `chess.tests.rules.castling`, `chess/tests/rules.slg:17`.
pub fn castling(_m: &mut Machine, t: String, r#move: String) -> R<bool> {
    rt::digest::value("t", &t);
    rt::digest::value("move", &r#move);
    may(&t, &r#move)
}

/// what is written when a move is made: two men castle, a right goes with the rook that is taken, the round is black's to end
///
/// Test `chess.tests.rules.leads_to`, `chess/tests/rules.slg:33`.
pub fn leads_to(_m: &mut Machine, t: String, r#move: String) -> R<String> {
    rt::digest::value("t", &t);
    rt::digest::value("move", &r#move);
    let p: crate::chess::position::Position = crate::chess::fen::read(&t)?;
    let m_: crate::chess::moves::Move = match rt::handled(
        rt::catch(|| rt::list::find(
            &crate::chess::moves::legal(&p)?,
            |it: &crate::chess::moves::Move| -> R<bool> {
                Ok(crate::chess::notation::by_squares(it)? == r#move)
            },
        )),
    )? {
        Some(Opt::Some(x)) => x,
        _ => return Err(rt::fail("NoMove", vec![])),
    };
    crate::chess::fen::write(&crate::chess::moves::after(&p, &m_)?)
}

/// the only capture that empties two squares of a rank, so the only one that can uncover a rook on it
///
/// Test `chess.tests.rules.in_passing`, `chess/tests/rules.slg:50`.
pub fn in_passing(_m: &mut Machine, t: String, r#move: String) -> R<bool> {
    rt::digest::value("t", &t);
    rt::digest::value("move", &r#move);
    may(&t, &r#move)
}

/// a pinned man moves on its line or not at all; a king does not hide behind itself
///
/// Test `chess.tests.rules.pins_and_checks`, `chess/tests/rules.slg:62`.
pub fn pins_and_checks(_m: &mut Machine, t: String, r#move: String) -> R<bool> {
    rt::digest::value("t", &t);
    rt::digest::value("move", &r#move);
    may(&t, &r#move)
}

/// a king each, no pawn on an outer rank, rights only for men at home, a square passed only just now, and nobody's king left to be taken
///
/// Test `chess.tests.rules.makes_sense`, `chess/tests/rules.slg:75`.
pub fn makes_sense(_m: &mut Machine, t: String) -> R<bool> {
    rt::digest::value("t", &t);
    crate::chess::position::lawful(&crate::chess::fen::read(&t)?)
}

/// 9.2.2: who is to move and what they may do count, how the game came there does not
///
/// Test `chess.tests.rules.same_position`, `chess/tests/rules.slg:94`.
pub fn same_position(_m: &mut Machine, a: String, b: String) -> R<bool> {
    rt::digest::value("a", &a);
    rt::digest::value("b", &b);
    crate::chess::ending::same(
        &crate::chess::fen::read(&a)?,
        &crate::chess::fen::read(&b)?,
    )
}

/// file, rank or both only when they are needed; three queens that see one square need all three ways
///
/// Test `chess.tests.rules.said`, `chess/tests/rules.slg:106`.
pub fn said(_m: &mut Machine, t: String, r#move: String) -> R<String> {
    rt::digest::value("t", &t);
    rt::digest::value("move", &r#move);
    let p: crate::chess::position::Position = crate::chess::fen::read(&t)?;
    let all: Vec<crate::chess::moves::Move> = crate::chess::moves::legal(&p)?;
    crate::chess::notation::said(
        &p,
        &all,
        &match rt::handled(
            rt::catch(|| rt::list::find(
                &all,
                |it: &crate::chess::moves::Move| -> R<bool> {
                    Ok(crate::chess::notation::by_squares(it)? == r#move)
                },
            )),
        )? {
            Some(Opt::Some(x)) => x,
            _ => return Err(rt::fail("NoMove", vec![])),
        },
    )
}

/// a pawn on the last rank becomes one of four, by moving there or by taking there
///
/// Test `chess.tests.rules.promotions`, `chess/tests/rules.slg:125`.
pub fn promotions(_m: &mut Machine, t: String) -> R<Vec<String>> {
    rt::digest::value("t", &t);
    Ok(
        rt::list::sort(
            &rt::list::filter(
                &rt::list::map(
                    &crate::chess::moves::legal(&crate::chess::fen::read(&t)?)?,
                    |it: &crate::chess::moves::Move| -> R<String> {
                        crate::chess::notation::by_squares(it)
                    },
                )?,
                |it: &String| -> R<bool> { Ok(it.starts_with("a7")) },
            )?,
            false,
        ),
    )
}

/// two knights cannot force mate, but mate can happen: that game goes on. Mate counts before the seventy-five moves
///
/// Test `chess.tests.rules.over`, `chess/tests/rules.slg:135`.
pub fn over(_m: &mut Machine, t: String) -> R<crate::chess::ending::Verdict> {
    rt::digest::value("t", &t);
    crate::chess::ending::judge(&[crate::chess::fen::read(&t)?])
}

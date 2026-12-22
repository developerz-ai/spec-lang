//! Module `chess.tests.mirror`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R};
use std::collections::{BTreeMap, BTreeSet};

/// Fn `chess.tests.mirror.square`, `chess/tests/mirror.slg:11`.
pub fn square(s: Int) -> R<Int> {
    rt::claim(crate::conform::square(&s)?, "argument `s` of chess.tests.mirror.square")?;
    let result: Int = rt::int::bxor(s, 56)?;
    rt::claim(
        crate::conform::square(&result)?,
        "the result of chess.tests.mirror.square",
    )?;
    Ok(result)
}

/// Fn `chess.tests.mirror.right`, `chess/tests/mirror.slg:13`.
pub fn right(r: &crate::chess::position::Right) -> R<crate::chess::position::Right> {
    Ok(
        match r {
            crate::chess::position::Right::WhiteShort => {
                crate::chess::position::Right::BlackShort
            }
            crate::chess::position::Right::WhiteLong => {
                crate::chess::position::Right::BlackLong
            }
            crate::chess::position::Right::BlackShort => {
                crate::chess::position::Right::WhiteShort
            }
            crate::chess::position::Right::BlackLong => {
                crate::chess::position::Right::WhiteLong
            }
        },
    )
}

/// Fn `chess.tests.mirror.move`, `chess/tests/mirror.slg:20`.
pub fn r#move(m_: &crate::chess::moves::Move) -> R<crate::chess::moves::Move> {
    crate::chess::moves::Move::new(
        square(m_.from)?,
        square(m_.to)?,
        Some(m_.promotion.clone()),
    )
}

/// Fn `chess.tests.mirror.position`, `chess/tests/mirror.slg:22`.
pub fn position(
    p: &crate::chess::position::Position,
) -> R<crate::chess::position::Position> {
    let mut turned: BTreeMap<Int, crate::chess::board::Piece> = p.board.clone();
    for s in p.board.keys().cloned().collect::<Vec<_>>() {
        turned.remove(&s);
    }
    for s in p.board.keys().cloned().collect::<Vec<_>>() {
        let piece: crate::chess::board::Piece = rt::list::map_at(&p.board, &s)?
            .to_owned();
        let tmp1 = crate::chess::board::Piece {
            side: crate::chess::board::other(&piece.side)?,
            kind: piece.kind.clone(),
        };
        let tmp2 = square(s)?;
        turned.insert(tmp2, tmp1);
    }
    let mut tmp3 = p.to_owned();
    let tmp4 = turned.clone();
    rt::claim(crate::conform::board(&tmp4)?, "field `board`")?;
    tmp3.board = tmp4;
    let tmp5 = crate::chess::board::other(&p.turn)?;
    tmp3.turn = tmp5;
    let tmp6 = rt::list::map(
            &p.rights.iter().cloned().collect::<Vec<_>>(),
            |it: &crate::chess::position::Right| -> R<crate::chess::position::Right> {
                right(it)
            },
        )?
        .iter()
        .cloned()
        .collect::<BTreeSet<_>>();
    tmp3.rights = tmp6;
    let tmp7 = if p.passed == Opt::None {
        Opt::None
    } else {
        Opt::Some(
            square(
                match p.passed.clone() {
                    Opt::Some(x) => x,
                    Opt::None => 0,
                },
            )?,
        )
    };
    rt::claim(crate::conform::option_square(&tmp7)?, "field `passed`")?;
    tmp3.passed = tmp7;
    Ok(tmp3)
}

//! Module `chess.tests.reach`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, R, Range};
use crate::machine::Machine;
use std::collections::BTreeMap;

/// every square strictly between two on one line is empty
///
/// Fn `chess.tests.reach.clear`, `chess/tests/reach.slg:9`.
pub fn clear(
    b: &BTreeMap<Int, crate::chess::board::Piece>,
    from: Int,
    to: Int,
) -> R<bool> {
    rt::claim(crate::conform::square(&to)?, "argument `to` of chess.tests.reach.clear")?;
    let files: Int = rt::int::sub(
        crate::chess::board::file_of(to)?,
        crate::chess::board::file_of(from)?,
    )?;
    let ranks: Int = rt::int::sub(
        crate::chess::board::rank_of(to)?,
        crate::chess::board::rank_of(from)?,
    )?;
    let far: Int = rt::int::abs(files)?.max(rt::int::abs(ranks)?);
    rt::list::all(
        &(Range {
            lo: 1,
            hi: far,
            inclusive: false,
        })
            .list()?,
        |&i: &Int| -> R<bool> {
            Ok(
                !b
                    .contains_key(
                        &rt::int::add(
                            from,
                            rt::int::mul(
                                i,
                                (8 * rt::int::clamp(ranks, -1, 1)?)
                                    + rt::int::clamp(files, -1, 1)?,
                            )?,
                        )?,
                    ),
            )
        },
    )
}

/// Fn `chess.tests.reach.takes_on`, `chess/tests/reach.slg:17`.
pub fn takes_on(
    b: &BTreeMap<Int, crate::chess::board::Piece>,
    from: Int,
    to: Int,
) -> R<bool> {
    rt::claim(crate::conform::board(b)?, "argument `b` of chess.tests.reach.takes_on")?;
    rt::claim(
        crate::conform::square(&from)?,
        "argument `from` of chess.tests.reach.takes_on",
    )?;
    rt::claim(
        crate::conform::square(&to)?,
        "argument `to` of chess.tests.reach.takes_on",
    )?;
    let files: Int = rt::int::abs(
        rt::int::sub(
            crate::chess::board::file_of(to)?,
            crate::chess::board::file_of(from)?,
        )?,
    )?;
    let ranks: Int = rt::int::abs(
        rt::int::sub(
            crate::chess::board::rank_of(to)?,
            crate::chess::board::rank_of(from)?,
        )?,
    )?;
    let ahead: bool = rt::int::sub(
        crate::chess::board::rank_of(to)?,
        crate::chess::board::rank_of(from)?,
    )? == crate::chess::board::ahead(&rt::list::map_at(b, &from)?.side)?;
    let tmp1 = &rt::list::map_at(b, &from)?.kind;
    Ok(
        match tmp1 {
            crate::chess::board::Kind::Pawn => files == 1 && ahead,
            crate::chess::board::Kind::Knight => rt::int::mul(files, ranks)? == 2,
            crate::chess::board::Kind::Bishop => files == ranks && clear(b, from, to)?,
            crate::chess::board::Kind::Rook => {
                rt::int::mul(files, ranks)? == 0 && clear(b, from, to)?
            }
            crate::chess::board::Kind::Queen => {
                (files == ranks || rt::int::mul(files, ranks)? == 0)
                    && clear(b, from, to)?
            }
            crate::chess::board::Kind::King => files.max(ranks) == 1,
        },
    )
}

/// what a square sees from outside in is what the men see from inside out, on a board with any men at all; two files of it at a time
///
/// Test `chess.tests.reach.an_attacked_square_is_one_a_man_takes_on`, `chess/tests/reach.slg:31`.
pub fn an_attacked_square_is_one_a_man_takes_on(
    _m: &mut Machine,
    b: BTreeMap<Int, crate::chess::board::Piece>,
    by: crate::chess::board::Side,
    left: Int,
) -> R<()> {
    rt::claim(
        crate::conform::board(&b)?,
        "argument `b` of chess.tests.reach.an_attacked_square_is_one_a_man_takes_on",
    )?;
    rt::claim(
        crate::conform::range_0_3(&left)?,
        "argument `left` of chess.tests.reach.an_attacked_square_is_one_a_man_takes_on",
    )?;
    rt::digest::value("b", &b);
    rt::digest::value("by", &by);
    rt::digest::value("left", &left);
    let men: Vec<Int> = rt::list::filter(
        &b.keys().cloned().collect::<Vec<_>>(),
        |&it: &Int| -> R<bool> { Ok(rt::list::map_at(&b, &it)?.side == by) },
    )?;
    for s in rt::list::filter(
        &(Range {
            lo: 0,
            hi: 63,
            inclusive: true,
        })
            .list()?,
        |&it: &Int| -> R<bool> {
            Ok([left, 7 - left].contains(&crate::chess::board::file_of(it)?))
        },
    )? {
        let taken: bool = rt::list::any(
            &men,
            |&from: &Int| -> R<bool> { Ok(from != s && takes_on(&b, from, s)?) },
        )?;
        rt::assert(crate::chess::board::attacked(&b, s, &by)? == taken)?;
    }
    Ok(())
}

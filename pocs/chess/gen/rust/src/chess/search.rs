//! Module `chess.search`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R};

/// Type `chess.search.Depth`, `chess/search.slg:13`.
/// Checked against `1..=6` wherever a value of it is given.
pub type Depth = Int;

/// further down than any board can weigh
///
/// Constant `chess.search.lost`, `chess/search.slg:65`.
pub const LOST: Int = -100000;

/// in hundredths of a pawn; the king has no price, it is never taken
///
/// Fn `chess.search.price`, `chess/search.slg:15`.
pub fn price(k: &crate::chess::board::Kind) -> R<Int> {
    Ok(
        match k {
            crate::chess::board::Kind::Pawn => 100,
            crate::chess::board::Kind::Knight => 320,
            crate::chess::board::Kind::Bishop => 330,
            crate::chess::board::Kind::Rook => 500,
            crate::chess::board::Kind::Queen => 900,
            crate::chess::board::Kind::King => 0,
        },
    )
}

/// 0 on the edge, 3 on the four squares in the middle
///
/// Fn `chess.search.middle`, `chess/search.slg:25`.
pub fn middle(s: Int) -> R<Int> {
    rt::claim(crate::conform::square(&s)?, "argument `s` of chess.search.middle")?;
    let file: Int = crate::chess::board::file_of(s)?;
    let rank: Int = crate::chess::board::rank_of(s)?;
    Ok(file.min(rt::int::sub(7, file)?).min(rank.min(rt::int::sub(7, rank)?)))
}

/// pieces want the middle, pawns want the last rank, and the king wants neither while there is a queen to fear
///
/// Fn `chess.search.place`, `chess/search.slg:33`.
pub fn place(
    k: &crate::chess::board::Kind,
    s: Int,
    side: &crate::chess::board::Side,
) -> R<Int> {
    rt::claim(crate::conform::square(&s)?, "argument `s` of chess.search.place")?;
    Ok(
        match k {
            crate::chess::board::Kind::Pawn => {
                rt::int::add(
                    rt::int::mul(
                        6,
                        if *side == crate::chess::board::Side::White {
                            crate::chess::board::rank_of(s)?
                        } else {
                            rt::int::sub(7, crate::chess::board::rank_of(s)?)?
                        },
                    )?,
                    rt::int::mul(4, middle(s)?)?,
                )?
            }
            crate::chess::board::Kind::Knight => rt::int::mul(12, middle(s)?)?,
            crate::chess::board::Kind::Bishop => rt::int::mul(8, middle(s)?)?,
            crate::chess::board::Kind::Rook => rt::int::mul(2, middle(s)?)?,
            crate::chess::board::Kind::Queen => rt::int::mul(3, middle(s)?)?,
            crate::chess::board::Kind::King => rt::int::mul(-10, middle(s)?)?,
        },
    )
}

/// what the men on the board are worth to the side to move, less what the other side's are
///
/// Fn `chess.search.weigh`, `chess/search.slg:43`.
pub fn weigh(p: &crate::chess::position::Position) -> R<Int> {
    rt::list::sum_by(
        &p.board.keys().cloned().collect::<Vec<_>>(),
        |&s: &Int| -> R<Int> {
            let piece: crate::chess::board::Piece = rt::list::map_at(&p.board, &s)?
                .to_owned();
            let points: Int = rt::int::add(
                price(&piece.kind)?,
                place(&piece.kind, s, &piece.side)?,
            )?;
            Ok(if piece.side == p.turn { points } else { rt::int::neg(points)? })
        },
    )
}

/// Fn `chess.search.gain`, `chess/search.slg:50`.
pub fn gain(
    p: &crate::chess::position::Position,
    m_: &crate::chess::moves::Move,
) -> R<Int> {
    let tmp1 = rt::list::map_get(&p.board, &m_.to);
    let taken: Int = match &tmp1 {
        Opt::None => 0,
        Opt::Some(piece) => {
            rt::int::sub(
                rt::int::mul(10, price(&piece.kind)?)?,
                price(&rt::list::map_at(&p.board, &m_.from)?.kind)?,
            )?
        }
    };
    Ok(
        match &m_.promotion {
            Opt::None => taken,
            Opt::Some(kind) => rt::int::add(taken, price(kind)?)?,
        },
    )
}

/// the dearest prize for the cheapest man first: the sooner a good move is seen, the more can be left out
///
/// Fn `chess.search.eager`, `chess/search.slg:61`.
pub fn eager(
    p: &crate::chess::position::Position,
    choices: &[crate::chess::moves::Move],
) -> R<Vec<crate::chess::moves::Move>> {
    rt::list::sort_by(
        choices,
        |m_: &crate::chess::moves::Move| -> R<Int> { gain(p, m_) },
        true,
    )
}

/// weighs only when nobody is about to take something: a queen that is taken next move is not a queen up
///
/// Fn `chess.search.quiet_value`, `chess/search.slg:68`.
pub fn quiet_value(p: &crate::chess::position::Position, low: Int, high: Int) -> R<Int> {
    let _nested = rt::budget::nested()?;
    let mut most: Int = low.max(weigh(p)?);
    let takes: Vec<crate::chess::moves::Move> = eager(
        p,
        &rt::list::filter(
            &crate::chess::moves::legal(p)?,
            |it: &crate::chess::moves::Move| -> R<bool> {
                Ok(p.board.contains_key(&it.to))
            },
        )?,
    )?;
    let mut i: Int = 0;
    while i < rt::int::count(takes.len()) && most < high {
        rt::budget::turn()?;
        most = most
            .max(
                rt::int::neg(
                    quiet_value(
                        &crate::chess::moves::after(p, rt::list::at(&takes, i)?)?,
                        -high,
                        rt::int::neg(most)?,
                    )?,
                )?,
            );
        i += 1;
    }
    Ok(most)
}

/// what the side to move can force, between what it already has elsewhere (`low`) and what the other side would never allow (`high`)
///
/// Fn `chess.search.value`, `chess/search.slg:80`.
pub fn value(
    p: &crate::chess::position::Position,
    depth: Int,
    low: Int,
    high: Int,
) -> R<Int> {
    let _nested = rt::budget::nested()?;
    if depth == 0 {
        return quiet_value(p, low, high);
    }
    let choices: Vec<crate::chess::moves::Move> = crate::chess::moves::legal(p)?;
    if rt::int::count(choices.len()) == 0 {
        return Ok(
            if crate::chess::position::in_check(&p.board, &p.turn)? {
                rt::int::sub(LOST, depth)?
            } else {
                0
            },
        );
    }
    let order: Vec<crate::chess::moves::Move> = eager(p, &choices)?;
    let mut most: Int = low;
    let mut i: Int = 0;
    while i < rt::int::count(order.len()) && most < high {
        rt::budget::turn()?;
        most = most
            .max(
                rt::int::neg(
                    value(
                        &crate::chess::moves::after(p, rt::list::at(&order, i)?)?,
                        rt::int::sub(depth, 1)?,
                        -high,
                        rt::int::neg(most)?,
                    )?,
                )?,
            );
        i += 1;
    }
    Ok(most)
}

/// in hundredths of a pawn, for the side to move, when both play the next moves as well as they can
///
/// Fn `chess.search.worth`, `chess/search.slg:95`.
pub fn worth(p: &crate::chess::position::Position, depth: Int) -> R<Int> {
    value(p, depth, 2 * LOST, (-2) * LOST)
}

/// the first of the best moves, in the order they are looked at; none when there is no move
///
/// Fn `chess.search.best`, `chess/search.slg:99`.
pub fn best(
    p: &crate::chess::position::Position,
    depth: Int,
) -> R<Opt<crate::chess::moves::Move>> {
    rt::claim(crate::conform::depth(&depth)?, "argument `depth` of chess.search.best")?;
    let mut chosen: Opt<crate::chess::moves::Move> = Opt::None;
    let mut most: Int = 2 * LOST;
    for m_ in eager(p, &crate::chess::moves::legal(p)?)? {
        let v: Int = rt::int::neg(
            value(
                &crate::chess::moves::after(p, &m_)?,
                depth - 1,
                2 * LOST,
                rt::int::neg(most)?,
            )?,
        )?;
        if v > most {
            most = v;
            chosen = Opt::Some(m_.clone());
        }
    }
    Ok(chosen.clone())
}

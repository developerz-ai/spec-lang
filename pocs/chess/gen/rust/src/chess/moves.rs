//! Module `chess.moves`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Show};
use std::collections::{BTreeMap, BTreeSet};

/// Type `chess.moves.Officer`, `chess/moves.slg:14`.
/// Checked against `Kind where self != Pawn and self != King` wherever a value of it is given.
pub type Officer = crate::chess::board::Kind;

/// Record `chess.moves.Move`, `chess/moves.slg:16`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Move {
    pub from: Int,
    pub to: Int,
    pub promotion: Opt<crate::chess::board::Kind>,
}

impl Show for Move {
    fn show(&self) -> String {
        rt::show::record(
            "Move",
            &[
                ("from", self.from.show()),
                ("to", self.to.show()),
                ("promotion", self.promotion.show()),
            ],
        )
    }
}

impl Move {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(
        from: Int,
        to: Int,
        promotion: Option<Opt<crate::chess::board::Kind>>,
    ) -> R<Self> {
        rt::claim(crate::conform::square(&from)?, "field `from`")?;
        rt::claim(crate::conform::square(&to)?, "field `to`")?;
        let promotion = promotion.unwrap_or_default();
        rt::claim(crate::conform::option_officer(&promotion)?, "field `promotion`")?;
        Ok(Move { from, to, promotion })
    }
}

/// The claim `self != Pawn and self != King`.
pub fn officer_holds(self_: &crate::chess::board::Kind) -> R<bool> {
    Ok(
        *self_ != crate::chess::board::Kind::Pawn
            && *self_ != crate::chess::board::Kind::King,
    )
}

/// Constant `chess.moves.officers`, `chess/moves.slg:18`.
pub fn officers() -> R<&'static Vec<crate::chess::board::Kind>> {
    static KEPT: std::sync::OnceLock<Vec<crate::chess::board::Kind>> = std::sync::OnceLock::new();
    rt::memo::once(
        &KEPT,
        || {
            Ok(
                vec![
                    crate::chess::board::Kind::Knight,
                    crate::chess::board::Kind::Bishop,
                    crate::chess::board::Kind::Rook,
                    crate::chess::board::Kind::Queen,
                ],
            )
        },
    )
}

/// Fn `chess.moves.free_or_taken`, `chess/moves.slg:20`.
pub fn free_or_taken(p: &crate::chess::position::Position, s: Int) -> R<bool> {
    rt::claim(crate::conform::square(&s)?, "argument `s` of chess.moves.free_or_taken")?;
    let tmp1 = rt::list::map_get(&p.board, &s);
    Ok(
        match &tmp1 {
            Opt::None => true,
            Opt::Some(piece) => piece.side != p.turn,
        },
    )
}

/// Fn `chess.moves.pawn_targets`, `chess/moves.slg:25`.
pub fn pawn_targets(p: &crate::chess::position::Position, from: Int) -> R<Vec<Int>> {
    let result: Vec<Int> = {
        let up: Int = rt::int::mul(8, crate::chess::board::ahead(&p.turn)?)?;
        let first: Int = if p.turn == crate::chess::board::Side::White { 1 } else { 6 };
        let mut to: Vec<Int> = Vec::<Int>::new();
        rt::claim(crate::conform::list_square(&to)?, "`to`")?;
        if !p.board.contains_key(&rt::int::add(from, up)?) {
            let tmp1 = rt::int::add(from, up)?;
            rt::claim(crate::conform::square(&tmp1)?, "a write to to")?;
            to.push(tmp1);
            if crate::chess::board::rank_of(from)? == first
                && !p.board.contains_key(&rt::int::add(from, rt::int::mul(2, up)?)?)
            {
                let tmp2 = rt::int::add(from, rt::int::mul(2, up)?)?;
                rt::claim(crate::conform::square(&tmp2)?, "a write to to")?;
                to.push(tmp2);
            }
        }
        for s in crate::chess::board::pawn_takes(from, &p.turn)? {
            if (p.board.contains_key(&s)
                && rt::list::map_at(&p.board, &s)?.side != p.turn)
                || Opt::Some(s) == p.passed
            {
                rt::claim(crate::conform::square(&s)?, "a write to to")?;
                to.push(s);
            }
        }
        to.clone()
    };
    rt::claim(
        crate::conform::list_square(&result)?,
        "the result of chess.moves.pawn_targets",
    )?;
    Ok(result)
}

/// Fn `chess.moves.promoted`, `chess/moves.slg:39`.
pub fn promoted(from: Int, to: Int) -> R<Vec<Move>> {
    rt::claim(crate::conform::square(&to)?, "argument `to` of chess.moves.promoted")?;
    Ok(
        if [0, 7].contains(&crate::chess::board::rank_of(to)?) {
            rt::list::map(
                officers()?,
                |it: &crate::chess::board::Kind| -> R<Move> {
                    Move::new(from, to, Some(Opt::Some(it.to_owned())))
                },
            )?
        } else {
            vec![Move::new(from, to, None)?]
        },
    )
}

/// Fn `chess.moves.along`, `chess/moves.slg:43`.
pub fn along(p: &crate::chess::position::Position, ways: &[Vec<Int>]) -> R<Vec<Int>> {
    let result: Vec<Int> = rt::list::flat_map(
        ways,
        |it: &Vec<Int>| -> R<Vec<Int>> { crate::chess::board::seen(&p.board, it) },
    )?;
    rt::claim(crate::conform::list_square(&result)?, "the result of chess.moves.along")?;
    Ok(result)
}

/// the king neither stands in check, nor passes an attacked square, nor ends on one
///
/// Fn `chess.moves.castlings`, `chess/moves.slg:46`.
pub fn castlings(p: &crate::chess::position::Position) -> R<Vec<Move>> {
    rt::list::map(
        &rt::list::filter(
            crate::chess::position::castles()?,
            |c: &crate::chess::position::Castle| -> R<bool> {
                Ok(
                    (c.side == p.turn && p.rights.contains(&c.right)
                        && (!rt::list::any(
                            &c.empty,
                            |&it: &Int| -> R<bool> { Ok(p.board.contains_key(&it)) },
                        )?))
                        && (!rt::list::any(
                            &c.safe,
                            |&it: &Int| -> R<bool> {
                                crate::chess::board::attacked(
                                    &p.board,
                                    it,
                                    &crate::chess::board::other(&p.turn)?,
                                )
                            },
                        )?),
                )
            },
        )?,
        |it: &crate::chess::position::Castle| -> R<Move> {
            Move::new(it.king, it.king_to, None)
        },
    )
}

/// Fn `chess.moves.tries_of`, `chess/moves.slg:54`.
pub fn tries_of(p: &crate::chess::position::Position, from: Int) -> R<Vec<Move>> {
    rt::claim(
        crate::conform::square(&from)?,
        "argument `from` of chess.moves.tries_of",
    )?;
    let kind: crate::chess::board::Kind = rt::list::map_at(&p.board, &from)?
        .kind
        .clone();
    if kind == crate::chess::board::Kind::Pawn {
        return rt::list::flat_map(
            &pawn_targets(p, from)?,
            |&it: &Int| -> R<Vec<Move>> { promoted(from, it) },
        );
    }
    let to: Vec<Int> = match &kind {
        crate::chess::board::Kind::Pawn => Vec::<Int>::new(),
        crate::chess::board::Kind::Knight => {
            rt::list::at(crate::chess::board::knights()?, from)?.to_owned()
        }
        crate::chess::board::Kind::Bishop => {
            along(p, rt::list::at(crate::chess::board::diagonals()?, from)?)?
        }
        crate::chess::board::Kind::Rook => {
            along(p, rt::list::at(crate::chess::board::straights()?, from)?)?
        }
        crate::chess::board::Kind::Queen => {
            rt::list::concat(
                &along(p, rt::list::at(crate::chess::board::straights()?, from)?)?,
                &along(p, rt::list::at(crate::chess::board::diagonals()?, from)?)?,
            )
        }
        crate::chess::board::Kind::King => {
            rt::list::at(crate::chess::board::kings()?, from)?.to_owned()
        }
    };
    let goes: Vec<Move> = rt::list::map(
        &rt::list::filter(&to, |&it: &Int| -> R<bool> { free_or_taken(p, it) })?,
        |&it: &Int| -> R<Move> { Move::new(from, it, None) },
    )?;
    Ok(
        if kind == crate::chess::board::Kind::King {
            rt::list::concat(&goes, &castlings(p)?)
        } else {
            goes.clone()
        },
    )
}

/// a pawn takes the pawn that has just passed it
///
/// Fn `chess.moves.in_passing`, `chess/moves.slg:69`.
pub fn in_passing(p: &crate::chess::position::Position, m_: &Move) -> R<bool> {
    Ok(
        Opt::Some(m_.to) == p.passed
            && rt::list::map_at(&p.board, &m_.from)?.kind
                == crate::chess::board::Kind::Pawn,
    )
}

/// the men after a move: the taken one gone, the rook beside a king that castled, an officer where a pawn went through
///
/// Fn `chess.moves.moved`, `chess/moves.slg:73`.
pub fn moved(
    p: &crate::chess::position::Position,
    m_: &Move,
) -> R<BTreeMap<Int, crate::chess::board::Piece>> {
    let result: BTreeMap<Int, crate::chess::board::Piece> = {
        let piece: crate::chess::board::Piece = rt::list::map_at(&p.board, &m_.from)?
            .to_owned();
        let mut b: BTreeMap<Int, crate::chess::board::Piece> = p.board.clone();
        b.remove(&m_.from);
        let tmp2 = match &m_.promotion {
            Opt::None => piece.clone(),
            Opt::Some(kind) => {
                crate::chess::board::Piece {
                    side: p.turn.clone(),
                    kind: kind.to_owned(),
                }
            }
        };
        b.insert(m_.to, tmp2);
        if in_passing(p, m_)? {
            let tmp3 = rt::int::sub(
                m_.to,
                rt::int::mul(8, crate::chess::board::ahead(&p.turn)?)?,
            )?;
            b.remove(&tmp3);
        }
        if piece.kind == crate::chess::board::Kind::King {
            for c in crate::chess::position::castles()? {
                if c.king == m_.from && c.king_to == m_.to {
                    b.remove(&c.rook);
                    let tmp4 = crate::chess::board::Piece {
                        side: p.turn.clone(),
                        kind: crate::chess::board::Kind::Rook,
                    };
                    b.insert(c.rook_to, tmp4);
                }
            }
        }
        b.clone()
    };
    rt::claim(crate::conform::board(&result)?, "the result of chess.moves.moved")?;
    Ok(result)
}

/// what a move leads to; only asked of a move that `legal` lists
///
/// Fn `chess.moves.after`, `chess/moves.slg:94`.
pub fn after(
    p: &crate::chess::position::Position,
    m_: &Move,
) -> R<crate::chess::position::Position> {
    let pawn: bool = rt::list::map_at(&p.board, &m_.from)?.kind
        == crate::chess::board::Kind::Pawn;
    let lost: Vec<crate::chess::position::Right> = rt::list::map(
        &rt::list::filter(
            crate::chess::position::castles()?,
            |it: &crate::chess::position::Castle| -> R<bool> {
                Ok([it.king, it.rook].contains(&m_.from) || m_.to == it.rook)
            },
        )?,
        |it: &crate::chess::position::Castle| -> R<crate::chess::position::Right> {
            Ok(it.right.clone())
        },
    )?;
    crate::chess::position::Position::new(
        moved(p, m_)?,
        crate::chess::board::other(&p.turn)?,
        Some(
            rt::list::filter(
                    &p.rights.iter().cloned().collect::<Vec<_>>(),
                    |r: &crate::chess::position::Right| -> R<bool> {
                        Ok(!lost.contains(r))
                    },
                )?
                .iter()
                .cloned()
                .collect::<BTreeSet<_>>(),
        ),
        Some(
            if pawn && rt::int::abs(m_.to - m_.from)? == 16 {
                Opt::Some(rt::int::shr(m_.from + m_.to, 1)?)
            } else {
                Opt::None
            },
        ),
        Some(
            if pawn || p.board.contains_key(&m_.to) {
                0
            } else {
                rt::int::add(p.quiet, 1)?
            },
        ),
        Some(
            if p.turn == crate::chess::board::Side::Black {
                rt::int::add(p.round, 1)?
            } else {
                p.round
            },
        ),
    )
}

/// moves as the pieces go, before anybody asks about the king
///
/// Fn `chess.moves.tries`, `chess/moves.slg:108`.
pub fn tries(p: &crate::chess::position::Position) -> R<Vec<Move>> {
    rt::list::flat_map(
        &rt::list::filter(
            &p.board.keys().cloned().collect::<Vec<_>>(),
            |&it: &Int| -> R<bool> {
                Ok(rt::list::map_at(&p.board, &it)?.side == p.turn)
            },
        )?,
        |&it: &Int| -> R<Vec<Move>> { tries_of(p, it) },
    )
}

/// the rule itself: no move leaves the mover's own king attacked. Pins, checks and uncovered lines are all this
///
/// Fn `chess.moves.safe`, `chess/moves.slg:112`.
pub fn safe(p: &crate::chess::position::Position, m_: &Move) -> R<bool> {
    Ok(!crate::chess::position::in_check(&moved(p, m_)?, &p.turn)?)
}

/// a king not in check needs a second look only when it moves itself, what stands on a line to it does, or a pawn is taken in passing
///
/// Fn `chess.moves.legal`, `chess/moves.slg:115`.
pub fn legal(p: &crate::chess::position::Position) -> R<Vec<Move>> {
    let tmp1 = crate::chess::position::king_of(&p.board, &p.turn)?;
    Ok(
        match &tmp1 {
            Opt::None => tries(p)?,
            Opt::Some(king) => {
                let checked: bool = crate::chess::board::attacked(
                    &p.board,
                    *king,
                    &crate::chess::board::other(&p.turn)?,
                )?;
                let shields: Vec<Opt<Int>> = rt::list::map(
                    &rt::list::concat(
                        rt::list::at(crate::chess::board::straights()?, *king)?,
                        rt::list::at(crate::chess::board::diagonals()?, *king)?,
                    ),
                    |way: &Vec<Int>| -> R<Opt<Int>> {
                        rt::list::find(
                            way,
                            |&it: &Int| -> R<bool> { Ok(p.board.contains_key(&it)) },
                        )
                    },
                )?;
                rt::list::filter(
                    &tries(p)?,
                    |m_: &Move| -> R<bool> {
                        Ok(
                            !(checked || m_.from == *king
                                || shields.contains(&Opt::Some(m_.from))
                                || Opt::Some(m_.to) == p.passed) || safe(p, m_)?,
                        )
                    },
                )?
            }
        },
    )
}

/// one move asked about by itself: what `legal` would say of it, without working out the others
///
/// Fn `chess.moves.allowed`, `chess/moves.slg:128`.
pub fn allowed(p: &crate::chess::position::Position, m_: &Move) -> R<bool> {
    Ok(
        p.board.contains_key(&m_.from)
            && rt::list::map_at(&p.board, &m_.from)?.side == p.turn
            && tries_of(p, m_.from)?.contains(m_) && safe(p, m_)?,
    )
}

/// whether there is no legal move, without listing them all
///
/// Fn `chess.moves.stuck`, `chess/moves.slg:135`.
pub fn stuck(p: &crate::chess::position::Position) -> R<bool> {
    Ok(
        !rt::list::any(
            &p.board.keys().cloned().collect::<Vec<_>>(),
            |&from: &Int| -> R<bool> {
                Ok(
                    rt::list::map_at(&p.board, &from)?.side == p.turn
                        && rt::list::any(
                            &tries_of(p, from)?,
                            |it: &Move| -> R<bool> { safe(p, it) },
                        )?,
                )
            },
        )?,
    )
}

/// how many ways there are to make so many moves: known for some positions from outside, so it judges all of the above
///
/// Fn `chess.moves.count`, `chess/moves.slg:139`.
pub fn count(p: &crate::chess::position::Position, depth: Int) -> R<Int> {
    let _nested = rt::budget::nested()?;
    if depth == 0 {
        return Ok(1);
    }
    let moves: Vec<Move> = legal(p)?;
    if depth == 1 {
        return Ok(rt::int::count(moves.len()));
    }
    rt::list::sum_by(
        &moves,
        |it: &Move| -> R<Int> { count(&after(p, it)?, rt::int::sub(depth, 1)?) },
    )
}

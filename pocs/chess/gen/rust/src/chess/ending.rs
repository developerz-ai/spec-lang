//! Module `chess.ending`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Show};
use std::collections::BTreeMap;

/// Sum `chess.ending.Reason`, `chess/ending.slg:14`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Reason {
    Stalemate,
    DeadPosition,
    Threefold,
    FiftyMoves,
    Fivefold,
    SeventyFiveMoves,
}

impl Show for Reason {
    fn show(&self) -> String {
        match self {
            Reason::Stalemate => "Stalemate".to_string(),
            Reason::DeadPosition => "DeadPosition".to_string(),
            Reason::Threefold => "Threefold".to_string(),
            Reason::FiftyMoves => "FiftyMoves".to_string(),
            Reason::Fivefold => "Fivefold".to_string(),
            Reason::SeventyFiveMoves => "SeventyFiveMoves".to_string(),
        }
    }
}

/// what ends a game only when the player to move says so
///
/// Type `chess.ending.Claim`, `chess/ending.slg:16`.
/// Checked against `Reason where self in [Threefold, FiftyMoves]` wherever a value of it is given.
pub type Claim = Reason;

/// Sum `chess.ending.Verdict`, `chess/ending.slg:19`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Verdict {
    Open,
    Mate { winner: crate::chess::board::Side },
    Draw { by: Reason },
}

impl Show for Verdict {
    fn show(&self) -> String {
        match self {
            Verdict::Open => "Open".to_string(),
            Verdict::Mate { winner } => {
                rt::show::record("Mate", &[("winner", winner.show())])
            }
            Verdict::Draw { by } => rt::show::record("Draw", &[("by", by.show())]),
        }
    }
}

/// The claim `self in [Threefold, FiftyMoves]`.
pub fn claim_holds(self_: &Reason) -> R<bool> {
    Ok([Reason::Threefold, Reason::FiftyMoves].contains(self_))
}

/// a passed square counts only when a pawn may in fact be taken there: the same men with and without that right are two positions, but a square nobody can use is no right
///
/// Fn `chess.ending.passing`, `chess/ending.slg:21`.
pub fn passing(p: &crate::chess::position::Position) -> R<bool> {
    Ok(
        p.passed != Opt::None
            && rt::list::any(
                &crate::chess::moves::legal(p)?,
                |it: &crate::chess::moves::Move| -> R<bool> {
                    crate::chess::moves::in_passing(p, it)
                },
            )?,
    )
}

/// 9.2.2: the same player to move, the same men on the same squares, and the same moves open to both
///
/// Fn `chess.ending.same`, `chess/ending.slg:25`.
pub fn same(
    a: &crate::chess::position::Position,
    b: &crate::chess::position::Position,
) -> R<bool> {
    Ok(
        a.turn == b.turn && a.board == b.board && a.rights == b.rights
            && passing(a)? == passing(b)?,
    )
}

/// Fn `chess.ending.times`, `chess/ending.slg:29`.
pub fn times(
    line: &[crate::chess::position::Position],
    p: &crate::chess::position::Position,
) -> R<Int> {
    Ok(
        rt::int::count(
            rt::list::filter(
                    line,
                    |it: &crate::chess::position::Position| -> R<bool> { same(it, p) },
                )?
                .len(),
        ),
    )
}

/// 5.2.2 as far as the men alone show it: no pawn, rook or queen, and either one minor piece or bishops all on one colour
///
/// Fn `chess.ending.dead`, `chess/ending.slg:31`.
pub fn dead(b: &BTreeMap<Int, crate::chess::board::Piece>) -> R<bool> {
    let men: Vec<Int> = rt::list::filter(
        &b.keys().cloned().collect::<Vec<_>>(),
        |&it: &Int| -> R<bool> {
            Ok(rt::list::map_at(b, &it)?.kind != crate::chess::board::Kind::King)
        },
    )?;
    Ok(
        rt::list::all(
            &men,
            |&it: &Int| -> R<bool> {
                Ok(
                    [
                        crate::chess::board::Kind::Knight,
                        crate::chess::board::Kind::Bishop,
                    ]
                        .contains(&rt::list::map_at(b, &it)?.kind),
                )
            },
        )?
            && (rt::int::count(men.len()) <= 1
                || (rt::list::all(
                    &men,
                    |&it: &Int| -> R<bool> {
                        Ok(
                            rt::list::map_at(b, &it)?.kind
                                == crate::chess::board::Kind::Bishop,
                        )
                    },
                )?
                    && (rt::int::count(
                        rt::list::distinct(
                                &rt::list::map(
                                    &men,
                                    |&it: &Int| -> R<Int> {
                                        rt::int::modulo(
                                            rt::int::add(
                                                crate::chess::board::file_of(it)?,
                                                crate::chess::board::rank_of(it)?,
                                            )?,
                                            2,
                                        )
                                    },
                                )?,
                            )
                            .len(),
                    ) == 1))),
    )
}

/// of a game by the positions it went through. Mate comes first: 9.6.2 says that a mating move wins though it is the last of the seventy-five
///
/// Fn `chess.ending.judge`, `chess/ending.slg:40`.
pub fn judge(line: &[crate::chess::position::Position]) -> R<Verdict> {
    let p: crate::chess::position::Position = rt::list::last(line)?.to_owned();
    if crate::chess::moves::stuck(&p)? {
        return Ok(
            if crate::chess::position::in_check(&p.board, &p.turn)? {
                Verdict::Mate {
                    winner: crate::chess::board::other(&p.turn)?,
                }
            } else {
                Verdict::Draw {
                    by: Reason::Stalemate,
                }
            },
        );
    }
    if dead(&p.board)? {
        return Ok(Verdict::Draw {
            by: Reason::DeadPosition,
        });
    }
    if p.quiet >= 150 {
        return Ok(Verdict::Draw {
            by: Reason::SeventyFiveMoves,
        });
    }
    if times(line, &p)? >= 5 {
        return Ok(Verdict::Draw {
            by: Reason::Fivefold,
        });
    }
    Ok(Verdict::Open)
}

/// what the player to move may claim now
///
/// Fn `chess.ending.claimable`, `chess/ending.slg:52`.
pub fn claimable(line: &[crate::chess::position::Position]) -> R<Opt<Reason>> {
    let result: Opt<Reason> = 'b1: {
        let p: crate::chess::position::Position = rt::list::last(line)?.to_owned();
        if p.quiet >= 100 {
            break 'b1 Opt::Some(Reason::FiftyMoves);
        }
        if times(line, &p)? >= 3 { Opt::Some(Reason::Threefold) } else { Opt::None }
    };
    rt::claim(
        crate::conform::option_claim(&result)?,
        "the result of chess.ending.claimable",
    )?;
    Ok(result)
}

//! Module `chess.position`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Show};
use std::collections::{BTreeMap, BTreeSet};

/// in the order a FEN writes them: KQkq
///
/// Sum `chess.position.Right`, `chess/position.slg:10`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Right {
    WhiteShort,
    WhiteLong,
    BlackShort,
    BlackLong,
}

impl Show for Right {
    fn show(&self) -> String {
        match self {
            Right::WhiteShort => "WhiteShort".to_string(),
            Right::WhiteLong => "WhiteLong".to_string(),
            Right::BlackShort => "BlackShort".to_string(),
            Right::BlackLong => "BlackLong".to_string(),
        }
    }
}

/// the six facts of a FEN. `passed` is the square a pawn has just jumped over; `quiet` counts the moves since a pawn moved or a piece was taken, `round` is one more after every move of black
///
/// Record `chess.position.Position`, `chess/position.slg:13`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Position {
    pub board: BTreeMap<Int, crate::chess::board::Piece>,
    pub turn: crate::chess::board::Side,
    pub rights: BTreeSet<Right>,
    pub passed: Opt<Int>,
    pub quiet: Int,
    pub round: Int,
}

impl Show for Position {
    fn show(&self) -> String {
        rt::show::record(
            "Position",
            &[
                ("board", self.board.show()),
                ("turn", self.turn.show()),
                ("rights", self.rights.show()),
                ("passed", self.passed.show()),
                ("quiet", self.quiet.show()),
                ("round", self.round.show()),
            ],
        )
    }
}

impl Position {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(
        board: BTreeMap<Int, crate::chess::board::Piece>,
        turn: crate::chess::board::Side,
        rights: Option<BTreeSet<Right>>,
        passed: Option<Opt<Int>>,
        quiet: Option<Int>,
        round: Option<Int>,
    ) -> R<Self> {
        rt::claim(crate::conform::board(&board)?, "field `board`")?;
        let rights = rights.unwrap_or_default();
        let passed = passed.unwrap_or_default();
        rt::claim(crate::conform::option_square(&passed)?, "field `passed`")?;
        let quiet = quiet.unwrap_or_default();
        rt::claim(crate::conform::int_where2(&quiet)?, "field `quiet`")?;
        let round = round.unwrap_or(1);
        rt::claim(crate::conform::int_where3(&round)?, "field `round`")?;
        Ok(Position {
            board,
            turn,
            rights,
            passed,
            quiet,
            round,
        })
    }
}

/// one castling as data: what must stand at home, what must be empty, what must not be attacked
///
/// Record `chess.position.Castle`, `chess/position.slg:23`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Castle {
    pub right: Right,
    pub side: crate::chess::board::Side,
    pub king: i64,
    pub king_to: i64,
    pub rook: i64,
    pub rook_to: i64,
    pub empty: Vec<Int>,
    pub safe: Vec<Int>,
}

impl Show for Castle {
    fn show(&self) -> String {
        rt::show::record(
            "Castle",
            &[
                ("right", self.right.show()),
                ("side", self.side.show()),
                ("king", Int::from(self.king).show()),
                ("king_to", Int::from(self.king_to).show()),
                ("rook", Int::from(self.rook).show()),
                ("rook_to", Int::from(self.rook_to).show()),
                ("empty", self.empty.show()),
                ("safe", self.safe.show()),
            ],
        )
    }
}

impl Castle {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(
        right: Right,
        side: crate::chess::board::Side,
        king: Int,
        king_to: Int,
        rook: Int,
        rook_to: Int,
        empty: Vec<Int>,
        safe: Vec<Int>,
    ) -> R<Self> {
        rt::claim(crate::conform::square(&king)?, "field `king`")?;
        rt::claim(crate::conform::square(&king_to)?, "field `king_to`")?;
        rt::claim(crate::conform::square(&rook)?, "field `rook`")?;
        rt::claim(crate::conform::square(&rook_to)?, "field `rook_to`")?;
        rt::claim(crate::conform::list_square(&empty)?, "field `empty`")?;
        rt::claim(crate::conform::list_square(&safe)?, "field `safe`")?;
        Ok(Castle {
            right,
            side,
            king: rt::word::fit::<i64>(king)?,
            king_to: rt::word::fit::<i64>(king_to)?,
            rook: rt::word::fit::<i64>(rook)?,
            rook_to: rt::word::fit::<i64>(rook_to)?,
            empty,
            safe,
        })
    }
}

/// Type `chess.position.Lawful`, `chess/position.slg:116`.
/// Checked against `Position where lawful(self)` wherever a value of it is given.
pub type Lawful = Position;

/// The claim `self >= 0`.
pub fn claim2(self_: Int) -> R<bool> {
    Ok(self_ >= 0)
}

/// The claim `self >= 1`.
pub fn claim3(self_: Int) -> R<bool> {
    Ok(self_ >= 1)
}

/// The claim `lawful(self)`.
pub fn lawful_holds(self_: &Position) -> R<bool> {
    lawful(self_)
}

/// on the long side the rook may pass an attacked square, so `empty` and `safe` differ there
///
/// Constant `chess.position.castles`, `chess/position.slg:35`.
pub fn castles() -> R<&'static Vec<Castle>> {
    static KEPT: std::sync::OnceLock<Vec<Castle>> = std::sync::OnceLock::new();
    rt::memo::once(
        &KEPT,
        || {
            Ok(
                vec![
                    Castle::new(
                        Right::WhiteShort,
                        crate::chess::board::Side::White,
                        4,
                        6,
                        7,
                        5,
                        vec![5, 6],
                        vec![4, 5, 6],
                    )?,
                    Castle::new(
                        Right::WhiteLong,
                        crate::chess::board::Side::White,
                        4,
                        2,
                        0,
                        3,
                        vec![1, 2, 3],
                        vec![2, 3, 4],
                    )?,
                    Castle::new(
                        Right::BlackShort,
                        crate::chess::board::Side::Black,
                        60,
                        62,
                        63,
                        61,
                        vec![61, 62],
                        vec![60, 61, 62],
                    )?,
                    Castle::new(
                        Right::BlackLong,
                        crate::chess::board::Side::Black,
                        60,
                        58,
                        56,
                        59,
                        vec![57, 58, 59],
                        vec![58, 59, 60],
                    )?,
                ],
            )
        },
    )
}

/// Fn `chess.position.king_of`, `chess/position.slg:79`.
pub fn king_of(
    b: &BTreeMap<Int, crate::chess::board::Piece>,
    side: &crate::chess::board::Side,
) -> R<Opt<Int>> {
    let result: Opt<Int> = rt::list::find(
        &b.keys().cloned().collect::<Vec<_>>(),
        |&it: &Int| -> R<bool> {
            Ok(
                *rt::list::map_at(b, &it)?
                    == (crate::chess::board::Piece {
                        side: side.to_owned(),
                        kind: crate::chess::board::Kind::King,
                    }),
            )
        },
    )?;
    rt::claim(
        crate::conform::option_square(&result)?,
        "the result of chess.position.king_of",
    )?;
    Ok(result)
}

/// a side without a king is never in check, so this has an answer for every board
///
/// Fn `chess.position.in_check`, `chess/position.slg:82`.
pub fn in_check(
    b: &BTreeMap<Int, crate::chess::board::Piece>,
    side: &crate::chess::board::Side,
) -> R<bool> {
    let tmp1 = king_of(b, side)?;
    Ok(
        match &tmp1 {
            Opt::None => false,
            Opt::Some(s) => {
                crate::chess::board::attacked(b, *s, &crate::chess::board::other(side)?)?
            }
        },
    )
}

/// Fn `chess.position.one_king`, `chess/position.slg:88`.
pub fn one_king(
    b: &BTreeMap<Int, crate::chess::board::Piece>,
    side: &crate::chess::board::Side,
) -> R<bool> {
    Ok(
        rt::int::count(
            rt::list::those(
                    &b.values().cloned().collect::<Vec<_>>(),
                    |it: &crate::chess::board::Piece| -> R<bool> {
                        Ok(
                            *it
                                == (crate::chess::board::Piece {
                                    side: side.to_owned(),
                                    kind: crate::chess::board::Kind::King,
                                }),
                        )
                    },
                )?
                .len(),
        ) == 1,
    )
}

/// Fn `chess.position.pawns_on_the_way`, `chess/position.slg:91`.
pub fn pawns_on_the_way(b: &BTreeMap<Int, crate::chess::board::Piece>) -> R<bool> {
    rt::list::all(
        &b.keys().cloned().collect::<Vec<_>>(),
        |&it: &Int| -> R<bool> {
            Ok(
                rt::list::map_at(b, &it)?.kind != crate::chess::board::Kind::Pawn
                    || (1..=6).contains(&crate::chess::board::rank_of(it)?),
            )
        },
    )
}

/// Fn `chess.position.at_home`, `chess/position.slg:94`.
pub fn at_home(b: &BTreeMap<Int, crate::chess::board::Piece>, c: &Castle) -> R<bool> {
    Ok(
        (rt::list::map_get(b, &Int::from(c.king))
            == Opt::Some(crate::chess::board::Piece {
                side: c.side.clone(),
                kind: crate::chess::board::Kind::King,
            }))
            && (rt::list::map_get(b, &Int::from(c.rook))
                == Opt::Some(crate::chess::board::Piece {
                    side: c.side.clone(),
                    kind: crate::chess::board::Kind::Rook,
                })),
    )
}

/// a pawn of the other side has just come from behind the passed square to the one before it
///
/// Fn `chess.position.just_passed`, `chess/position.slg:98`.
pub fn just_passed(p: &Position, s: Int) -> R<bool> {
    let up: Int = rt::int::mul(8, crate::chess::board::ahead(&p.turn)?)?;
    Ok(
        (((crate::chess::board::rank_of(s)?
            == (if p.turn == crate::chess::board::Side::White { 5 } else { 2 }))
            && !p.board.contains_key(&s))
            && !p.board.contains_key(&rt::int::add(s, up)?))
            && (rt::list::map_get(&p.board, &rt::int::sub(s, up)?)
                == Opt::Some(crate::chess::board::Piece {
                    side: crate::chess::board::other(&p.turn)?,
                    kind: crate::chess::board::Kind::Pawn,
                })),
    )
}

/// what every rule here takes for granted. Whether a game can come to a position is another question, and not asked
///
/// Fn `chess.position.lawful`, `chess/position.slg:107`.
pub fn lawful(p: &Position) -> R<bool> {
    Ok(
        ((one_king(&p.board, &crate::chess::board::Side::White)?
            && one_king(&p.board, &crate::chess::board::Side::Black)?
            && pawns_on_the_way(&p.board)?
            && rt::list::all(
                castles()?,
                |it: &Castle| -> R<bool> {
                    Ok(!p.rights.contains(&it.right) || at_home(&p.board, it)?)
                },
            )?)
            && (p.passed == Opt::None
                || just_passed(
                    p,
                    match p.passed.clone() {
                        Opt::Some(x) => x,
                        Opt::None => 0,
                    },
                )?)) && !in_check(&p.board, &crate::chess::board::other(&p.turn)?)?,
    )
}

//! Module `chess.board`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Range, Show};
use std::collections::BTreeMap;

/// a1 is 0, h1 is 7, h8 is 63: ascending is white's view, left to right and up
///
/// Type `chess.board.Square`, `chess/board.slg:3`.
/// Checked against `0..=63` wherever a value of it is given.
pub type Square = Int;

/// Sum `chess.board.Side`, `chess/board.slg:6`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Side {
    White,
    Black,
}

impl Show for Side {
    fn show(&self) -> String {
        match self {
            Side::White => "White".to_string(),
            Side::Black => "Black".to_string(),
        }
    }
}

/// Sum `chess.board.Kind`, `chess/board.slg:8`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Pawn,
    Knight,
    Bishop,
    Rook,
    Queen,
    King,
}

impl Show for Kind {
    fn show(&self) -> String {
        match self {
            Kind::Pawn => "Pawn".to_string(),
            Kind::Knight => "Knight".to_string(),
            Kind::Bishop => "Bishop".to_string(),
            Kind::Rook => "Rook".to_string(),
            Kind::Queen => "Queen".to_string(),
            Kind::King => "King".to_string(),
        }
    }
}

/// Record `chess.board.Piece`, `chess/board.slg:10`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Piece {
    pub side: Side,
    pub kind: Kind,
}

impl Show for Piece {
    fn show(&self) -> String {
        rt::show::record(
            "Piece",
            &[("side", self.side.show()), ("kind", self.kind.show())],
        )
    }
}

/// an empty square is not there
///
/// Type `chess.board.Board`, `chess/board.slg:12`.
/// Checked against `Map[Square, Piece]` wherever a value of it is given.
pub type Board = BTreeMap<Int, Piece>;

/// Record `chess.board.Step`, `chess/board.slg:15`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Step {
    pub files: Int,
    pub ranks: Int,
}

impl Show for Step {
    fn show(&self) -> String {
        rt::show::record(
            "Step",
            &[("files", self.files.show()), ("ranks", self.ranks.show())],
        )
    }
}

impl Step {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(files: Int, ranks: Int) -> R<Self> {
        rt::claim(crate::conform::range_minus2_2(&files)?, "field `files`")?;
        rt::claim(crate::conform::range_minus2_2(&ranks)?, "field `ranks`")?;
        Ok(Step { files, ranks })
    }
}

/// Constant `chess.board.straight_steps`, `chess/board.slg:47`.
pub fn straight_steps() -> R<&'static Vec<Step>> {
    static KEPT: std::sync::OnceLock<Vec<Step>> = std::sync::OnceLock::new();
    rt::memo::once(
        &KEPT,
        || {
            Ok(
                vec![
                    Step::new(1, 0)?,
                    Step::new(-1, 0)?,
                    Step::new(0, 1)?,
                    Step::new(0, -1)?,
                ],
            )
        },
    )
}

/// Constant `chess.board.diagonal_steps`, `chess/board.slg:51`.
pub fn diagonal_steps() -> R<&'static Vec<Step>> {
    static KEPT: std::sync::OnceLock<Vec<Step>> = std::sync::OnceLock::new();
    rt::memo::once(
        &KEPT,
        || {
            Ok(
                vec![
                    Step::new(1, 1)?,
                    Step::new(-1, 1)?,
                    Step::new(1, -1)?,
                    Step::new(-1, -1)?,
                ],
            )
        },
    )
}

/// Constant `chess.board.knight_steps`, `chess/board.slg:55`.
pub fn knight_steps() -> R<&'static Vec<Step>> {
    static KEPT: std::sync::OnceLock<Vec<Step>> = std::sync::OnceLock::new();
    rt::memo::once(
        &KEPT,
        || {
            Ok(
                vec![
                    Step::new(1, 2)?,
                    Step::new(2, 1)?,
                    Step::new(2, -1)?,
                    Step::new(1, -2)?,
                    Step::new(-1, -2)?,
                    Step::new(-2, -1)?,
                    Step::new(-2, 1)?,
                    Step::new(-1, 2)?,
                ],
            )
        },
    )
}

/// by square: the lines a rook looks along
///
/// Constant `chess.board.straights`, `chess/board.slg:60`.
pub fn straights() -> R<&'static Vec<Vec<Vec<Int>>>> {
    static KEPT: std::sync::OnceLock<Vec<Vec<Vec<Int>>>> = std::sync::OnceLock::new();
    rt::memo::once(&KEPT, || { lines(straight_steps()?, 7) })
}

/// by square: the lines a bishop looks along
///
/// Constant `chess.board.diagonals`, `chess/board.slg:63`.
pub fn diagonals() -> R<&'static Vec<Vec<Vec<Int>>>> {
    static KEPT: std::sync::OnceLock<Vec<Vec<Vec<Int>>>> = std::sync::OnceLock::new();
    rt::memo::once(&KEPT, || { lines(diagonal_steps()?, 7) })
}

/// by square: where a knight reaches
///
/// Constant `chess.board.knights`, `chess/board.slg:66`.
pub fn knights() -> R<&'static Vec<Vec<Int>>> {
    static KEPT: std::sync::OnceLock<Vec<Vec<Int>>> = std::sync::OnceLock::new();
    rt::memo::once(
        &KEPT,
        || {
            rt::list::map(
                &lines(knight_steps()?, 1)?,
                |ways: &Vec<Vec<Int>>| -> R<Vec<Int>> {
                    rt::list::flat_map(
                        ways,
                        |it: &Vec<Int>| -> R<Vec<Int>> { Ok(it.to_owned()) },
                    )
                },
            )
        },
    )
}

/// by square: where a king reaches
///
/// Constant `chess.board.kings`, `chess/board.slg:69`.
pub fn kings() -> R<&'static Vec<Vec<Int>>> {
    static KEPT: std::sync::OnceLock<Vec<Vec<Int>>> = std::sync::OnceLock::new();
    rt::memo::once(
        &KEPT,
        || {
            rt::list::map(
                &lines(&rt::list::concat(straight_steps()?, diagonal_steps()?), 1)?,
                |ways: &Vec<Vec<Int>>| -> R<Vec<Int>> {
                    rt::list::flat_map(
                        ways,
                        |it: &Vec<Int>| -> R<Vec<Int>> { Ok(it.to_owned()) },
                    )
                },
            )
        },
    )
}

/// Constant `chess.board.white_pawns`, `chess/board.slg:78`.
pub fn white_pawns() -> R<&'static Vec<Vec<Int>>> {
    static KEPT: std::sync::OnceLock<Vec<Vec<Int>>> = std::sync::OnceLock::new();
    rt::memo::once(
        &KEPT,
        || {
            rt::list::map(
                &lines(&pawn_steps(&Side::White)?, 1)?,
                |ways: &Vec<Vec<Int>>| -> R<Vec<Int>> {
                    rt::list::flat_map(
                        ways,
                        |it: &Vec<Int>| -> R<Vec<Int>> { Ok(it.to_owned()) },
                    )
                },
            )
        },
    )
}

/// Constant `chess.board.black_pawns`, `chess/board.slg:81`.
pub fn black_pawns() -> R<&'static Vec<Vec<Int>>> {
    static KEPT: std::sync::OnceLock<Vec<Vec<Int>>> = std::sync::OnceLock::new();
    rt::memo::once(
        &KEPT,
        || {
            rt::list::map(
                &lines(&pawn_steps(&Side::Black)?, 1)?,
                |ways: &Vec<Vec<Int>>| -> R<Vec<Int>> {
                    rt::list::flat_map(
                        ways,
                        |it: &Vec<Int>| -> R<Vec<Int>> { Ok(it.to_owned()) },
                    )
                },
            )
        },
    )
}

/// Fn `chess.board.other`, `chess/board.slg:17`.
pub fn other(s: &Side) -> R<Side> {
    Ok(if *s == Side::White { Side::Black } else { Side::White })
}

/// Fn `chess.board.file_of`, `chess/board.slg:19`.
pub fn file_of(s: Int) -> R<Int> {
    rt::claim(crate::conform::square(&s)?, "argument `s` of chess.board.file_of")?;
    rt::int::band(s, 7)
}

/// Fn `chess.board.rank_of`, `chess/board.slg:22`.
pub fn rank_of(s: Int) -> R<Int> {
    rt::claim(crate::conform::square(&s)?, "argument `s` of chess.board.rank_of")?;
    rt::int::shr(s, 3)
}

/// Fn `chess.board.at`, `chess/board.slg:25`.
pub fn at(file: Int, rank: Int) -> R<Int> {
    rt::claim(crate::conform::range_0_7(&file)?, "argument `file` of chess.board.at")?;
    rt::claim(crate::conform::range_0_7(&rank)?, "argument `rank` of chess.board.at")?;
    let result: Int = (rank * 8) + file;
    rt::claim(crate::conform::square(&result)?, "the result of chess.board.at")?;
    Ok(result)
}

/// how often one can go on by so much before the edge: a knight's two need two squares each time
///
/// Fn `chess.board.room`, `chess/board.slg:28`.
pub fn room(place: Int, by: Int) -> R<Int> {
    rt::claim(
        crate::conform::range_0_7(&place)?,
        "argument `place` of chess.board.room",
    )?;
    rt::claim(
        crate::conform::range_minus2_2(&by)?,
        "argument `by` of chess.board.room",
    )?;
    Ok(
        if by == 0 {
            7
        } else {
            if by > 0 {
                rt::int::shr(7 - place, by - 1)?
            } else {
                rt::int::shr(place, (-by) - 1)?
            }
        },
    )
}

/// the squares from one square on in one direction, nearest first, up to the edge
///
/// Fn `chess.board.line`, `chess/board.slg:33`.
pub fn line(from: Int, by: &Step, most: Int) -> R<Vec<Int>> {
    rt::claim(crate::conform::square(&from)?, "argument `from` of chess.board.line")?;
    let result: Vec<Int> = {
        let steps: Int = room(file_of(from)?, by.files)?
            .min(room(rank_of(from)?, by.ranks)?)
            .min(most);
        rt::list::map(
            &(Range {
                lo: 1,
                hi: steps,
                inclusive: true,
            })
                .list()?,
            |&it: &Int| -> R<Int> {
                rt::int::add(from, rt::int::mul(it, (by.ranks * 8) + by.files)?)
            },
        )?
    };
    rt::claim(crate::conform::list_square(&result)?, "the result of chess.board.line")?;
    Ok(result)
}

/// Fn `chess.board.lines`, `chess/board.slg:44`.
pub fn lines(steps: &[Step], most: Int) -> R<Vec<Vec<Vec<Int>>>> {
    let result: Vec<Vec<Vec<Int>>> = rt::list::map(
        &(Range {
            lo: 0,
            hi: 63,
            inclusive: true,
        })
            .list()?,
        |&s: &Int| -> R<Vec<Vec<Int>>> {
            rt::list::filter(
                &rt::list::map(steps, |it: &Step| -> R<Vec<Int>> { line(s, it, most) })?,
                |it: &Vec<Int>| -> R<bool> { Ok(rt::int::count(it.len()) > 0) },
            )
        },
    )?;
    rt::claim(
        crate::conform::list_list_list_square(&result)?,
        "the result of chess.board.lines",
    )?;
    Ok(result)
}

/// up the board for white, down for black
///
/// Fn `chess.board.ahead`, `chess/board.slg:73`.
pub fn ahead(s: &Side) -> R<Int> {
    Ok(if *s == Side::White { 1 } else { -1 })
}

/// Fn `chess.board.pawn_steps`, `chess/board.slg:76`.
pub fn pawn_steps(s: &Side) -> R<Vec<Step>> {
    Ok(vec![Step::new(-1, ahead(s)?)?, Step::new(1, ahead(s)?)?])
}

/// where a pawn takes
///
/// Fn `chess.board.pawn_takes`, `chess/board.slg:84`.
pub fn pawn_takes(from: Int, side: &Side) -> R<Vec<Int>> {
    rt::claim(
        crate::conform::square(&from)?,
        "argument `from` of chess.board.pawn_takes",
    )?;
    let result: Vec<Int> = if *side == Side::White {
        rt::list::at(white_pawns()?, from)?.to_owned()
    } else {
        rt::list::at(black_pawns()?, from)?.to_owned()
    };
    rt::claim(
        crate::conform::list_square(&result)?,
        "the result of chess.board.pawn_takes",
    )?;
    Ok(result)
}

/// of a line, what a piece sees: up to the first piece, that one included
///
/// Fn `chess.board.seen`, `chess/board.slg:89`.
pub fn seen(b: &BTreeMap<Int, Piece>, way: &[Int]) -> R<Vec<Int>> {
    rt::claim(crate::conform::list_square(way)?, "argument `way` of chess.board.seen")?;
    let tmp1 = rt::list::position(
        way,
        |&it: &Int| -> R<bool> { Ok(b.contains_key(&it)) },
    )?;
    let result: Vec<Int> = match &tmp1 {
        Opt::None => way.to_owned(),
        Opt::Some(i) => rt::list::take(way, *i + 1)?,
    };
    rt::claim(crate::conform::list_square(&result)?, "the result of chess.board.seen")?;
    Ok(result)
}

/// Fn `chess.board.meets`, `chess/board.slg:95`.
pub fn meets(
    b: &BTreeMap<Int, Piece>,
    way: &[Int],
    side: &Side,
    kind: &Kind,
) -> R<bool> {
    rt::claim(crate::conform::list_square(way)?, "argument `way` of chess.board.meets")?;
    let tmp1 = rt::list::find(way, |&it: &Int| -> R<bool> { Ok(b.contains_key(&it)) })?;
    Ok(
        match &tmp1 {
            Opt::None => false,
            Opt::Some(s) => {
                (*rt::list::map_at(b, s)?
                    == (Piece {
                        side: side.to_owned(),
                        kind: kind.to_owned(),
                    }))
                    || (*rt::list::map_at(b, s)?
                        == (Piece {
                            side: side.to_owned(),
                            kind: Kind::Queen,
                        }))
            }
        },
    )
}

/// looks from the square outwards, as a piece standing there would: what it meets that moves the same way meets it
///
/// Fn `chess.board.attacked`, `chess/board.slg:100`.
pub fn attacked(b: &BTreeMap<Int, Piece>, s: Int, by: &Side) -> R<bool> {
    rt::claim(crate::conform::board(b)?, "argument `b` of chess.board.attacked")?;
    rt::claim(crate::conform::square(&s)?, "argument `s` of chess.board.attacked")?;
    Ok(
        (((rt::list::any(
            rt::list::at(knights()?, s)?,
            |&it: &Int| -> R<bool> {
                Ok(
                    rt::list::map_get(b, &it)
                        == Opt::Some(Piece {
                            side: by.to_owned(),
                            kind: Kind::Knight,
                        }),
                )
            },
        )?
            || rt::list::any(
                rt::list::at(kings()?, s)?,
                |&it: &Int| -> R<bool> {
                    Ok(
                        rt::list::map_get(b, &it)
                            == Opt::Some(Piece {
                                side: by.to_owned(),
                                kind: Kind::King,
                            }),
                    )
                },
            )?)
            || rt::list::any(
                &pawn_takes(s, &other(by)?)?,
                |&it: &Int| -> R<bool> {
                    Ok(
                        rt::list::map_get(b, &it)
                            == Opt::Some(Piece {
                                side: by.to_owned(),
                                kind: Kind::Pawn,
                            }),
                    )
                },
            )?)
            || rt::list::any(
                rt::list::at(straights()?, s)?,
                |it: &Vec<Int>| -> R<bool> { meets(b, it, by, &Kind::Rook) },
            )?)
            || rt::list::any(
                rt::list::at(diagonals()?, s)?,
                |it: &Vec<Int>| -> R<bool> { meets(b, it, by, &Kind::Bishop) },
            )?,
    )
}

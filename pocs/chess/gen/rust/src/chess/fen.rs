//! Module `chess.fen`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Range, Show};
use std::collections::{BTreeMap, BTreeSet};

/// Constant `chess.fen.opening_text`, `chess/fen.slg:12`.
pub const OPENING_TEXT: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

/// Constant `chess.fen.kinds`, `chess/fen.slg:14`.
pub fn kinds() -> R<&'static Vec<crate::chess::board::Kind>> {
    static KEPT: std::sync::OnceLock<Vec<crate::chess::board::Kind>> = std::sync::OnceLock::new();
    rt::memo::once(
        &KEPT,
        || {
            Ok(
                vec![
                    crate::chess::board::Kind::Pawn,
                    crate::chess::board::Kind::Knight,
                    crate::chess::board::Kind::Bishop,
                    crate::chess::board::Kind::Rook,
                    crate::chess::board::Kind::Queen,
                    crate::chess::board::Kind::King,
                ],
            )
        },
    )
}

/// Constant `chess.fen.every_right`, `chess/fen.slg:16`.
pub fn every_right() -> R<&'static Vec<crate::chess::position::Right>> {
    static KEPT: std::sync::OnceLock<Vec<crate::chess::position::Right>> = std::sync::OnceLock::new();
    rt::memo::once(
        &KEPT,
        || {
            Ok(
                vec![
                    crate::chess::position::Right::WhiteShort,
                    crate::chess::position::Right::WhiteLong,
                    crate::chess::position::Right::BlackShort,
                    crate::chess::position::Right::BlackLong,
                ],
            )
        },
    )
}

/// Fn `chess.fen.letters`, `chess/fen.slg:18`.
pub fn letters(t: &str) -> R<Vec<String>> {
    rt::list::map(
        &(Range {
            lo: 0,
            hi: rt::text::size(t),
            inclusive: false,
        })
            .list()?,
        |&it: &Int| -> R<String> { Ok(rt::text::take(&rt::text::drop(t, it), 1)) },
    )
}

/// Fn `chess.fen.kind_letter`, `chess/fen.slg:20`.
pub fn kind_letter(k: &crate::chess::board::Kind) -> R<String> {
    Ok(
        match k {
            crate::chess::board::Kind::Pawn => String::from("P"),
            crate::chess::board::Kind::Knight => String::from("N"),
            crate::chess::board::Kind::Bishop => String::from("B"),
            crate::chess::board::Kind::Rook => String::from("R"),
            crate::chess::board::Kind::Queen => String::from("Q"),
            crate::chess::board::Kind::King => String::from("K"),
        },
    )
}

/// white is written large
///
/// Fn `chess.fen.piece_letter`, `chess/fen.slg:30`.
pub fn piece_letter(p: &crate::chess::board::Piece) -> R<String> {
    Ok(
        if p.side == crate::chess::board::Side::White {
            kind_letter(&p.kind)?
        } else {
            rt::text::lower(&kind_letter(&p.kind)?)
        },
    )
}

/// Fn `chess.fen.right_letter`, `chess/fen.slg:34`.
pub fn right_letter(r: &crate::chess::position::Right) -> R<String> {
    Ok(
        match r {
            crate::chess::position::Right::WhiteShort => String::from("K"),
            crate::chess::position::Right::WhiteLong => String::from("Q"),
            crate::chess::position::Right::BlackShort => String::from("k"),
            crate::chess::position::Right::BlackLong => String::from("q"),
        },
    )
}

/// Fn `chess.fen.square_name`, `chess/fen.slg:41`.
pub fn square_name(s: Int) -> R<String> {
    rt::claim(crate::conform::square(&s)?, "argument `s` of chess.fen.square_name")?;
    let file: String = rt::text::take(
        &rt::text::drop("abcdefgh", crate::chess::board::file_of(s)?),
        1,
    );
    Ok(format!("{}{}", file, rt::int::add(crate::chess::board::rank_of(s)?, 1)?.show()))
}

/// a run of empty squares is one digit
///
/// Fn `chess.fen.row_text`, `chess/fen.slg:47`.
pub fn row_text(b: &BTreeMap<Int, crate::chess::board::Piece>, rank: Int) -> R<String> {
    rt::claim(
        crate::conform::range_0_7(&rank)?,
        "argument `rank` of chess.fen.row_text",
    )?;
    let ones: String = rt::list::map(
            &(Range {
                lo: 0,
                hi: 7,
                inclusive: true,
            })
                .list()?,
            |&file: &Int| -> R<String> {
                let tmp1 = rt::list::map_get(b, &crate::chess::board::at(file, rank)?);
                Ok(
                    match &tmp1 {
                        Opt::None => String::from("1"),
                        Opt::Some(piece) => piece_letter(piece)?,
                    },
                )
            },
        )?
        .join("");
    rt::list::fold(
        &[8, 7, 6, 5, 4, 3, 2],
        ones.clone(),
        |t: String, &n: &Int| -> R<String> {
            rt::text::replace(&t, &rt::text::take("11111111", n), &n.show())
        },
    )
}

/// Fn `chess.fen.or_dash`, `chess/fen.slg:60`.
pub fn or_dash(t: &str) -> R<String> {
    Ok(if t.is_empty() { String::from("-") } else { t.to_owned() })
}

/// Fn `chess.fen.write`, `chess/fen.slg:62`.
pub fn write(p: &crate::chess::position::Position) -> R<String> {
    let rows: String = rt::list::map(
            &[7, 6, 5, 4, 3, 2, 1, 0],
            |&it: &Int| -> R<String> { row_text(&p.board, it) },
        )?
        .join("/");
    let turn: String = if p.turn == crate::chess::board::Side::White {
        String::from("w")
    } else {
        String::from("b")
    };
    let rights: String = or_dash(
        &rt::list::map(
                &p.rights.iter().cloned().collect::<Vec<_>>(),
                |it: &crate::chess::position::Right| -> R<String> { right_letter(it) },
            )?
            .join(""),
    )?;
    let passed: String = match &p.passed {
        Opt::None => String::from("-"),
        Opt::Some(s) => square_name(*s)?,
    };
    Ok(
        format!(
            "{} {} {} {} {} {}",
            rows,
            turn,
            rights,
            passed,
            p.quiet.show(),
            p.round.show(),
        ),
    )
}

/// Fn `chess.fen.squares_of`, `chess/fen.slg:73`.
pub fn squares_of(row: &str) -> R<Vec<Opt<crate::chess::board::Piece>>> {
    rt::list::flat_map(
        &letters(row)?,
        |c: &String| -> R<Vec<Opt<crate::chess::board::Piece>>> {
            let gap: Vec<Int> = rt::list::filter(
                &(Range {
                    lo: 1,
                    hi: 8,
                    inclusive: true,
                })
                    .list()?,
                |&n: &Int| -> R<bool> { Ok(n.show() == *c) },
            )?;
            if rt::int::count(gap.len()) == 1 {
                return rt::list::map(
                    &(Range {
                        lo: 1,
                        hi: *rt::list::first(&gap)?,
                        inclusive: true,
                    })
                        .list()?,
                    |__: &Int| -> R<Opt<crate::chess::board::Piece>> { Ok(Opt::None) },
                );
            }
            let side: crate::chess::board::Side = if *c == rt::text::lower(c) {
                crate::chess::board::Side::Black
            } else {
                crate::chess::board::Side::White
            };
            let kind: crate::chess::board::Kind = match rt::handled(
                rt::catch(|| rt::list::find(
                    kinds()?,
                    |it: &crate::chess::board::Kind| -> R<bool> {
                        Ok(
                            piece_letter(
                                &(crate::chess::board::Piece {
                                    side: side.clone(),
                                    kind: it.to_owned(),
                                }),
                            )? == *c,
                        )
                    },
                )),
            )? {
                Some(Opt::Some(x)) => x,
                _ => return Err(rt::fail("NotAPosition", vec![])),
            };
            Ok(
                vec![
                    Opt::Some(crate::chess::board::Piece {
                        side: side.clone(),
                        kind: kind.clone(),
                    }),
                ],
            )
        },
    )
}

/// Fn `chess.fen.digit`, `chess/fen.slg:81`.
pub fn digit(c: &str) -> R<Int> {
    Ok(
        match rt::handled(
            rt::catch(|| Ok(
                *rt::list::first(
                    &rt::list::filter(
                        &(Range {
                            lo: 0,
                            hi: 9,
                            inclusive: true,
                        })
                            .list()?,
                        |&n: &Int| -> R<bool> { Ok(n.show() == *c) },
                    )?,
                )?,
            )),
        )? {
            Some(x) => x,
            None => return Err(rt::fail("NotAPosition", vec![])),
        },
    )
}

/// Fn `chess.fen.number_of`, `chess/fen.slg:83`.
pub fn number_of(t: &str) -> R<Int> {
    rt::list::fold(
        &letters(t)?,
        0,
        |n: Int, c: &String| -> R<Int> { rt::int::add(rt::int::mul(10, n)?, digit(c)?) },
    )
}

/// reads what it can and then asks `write`: a text it would not write itself is refused, so there is one text for a position
///
/// Fn `chess.fen.read`, `chess/fen.slg:85`.
pub fn read(t: &str) -> R<crate::chess::position::Position> {
    let parts: Vec<String> = rt::text::split(t, " ")?;
    if rt::int::count(parts.len()) != 6 {
        return Err(rt::fail("NotAPosition", vec![]));
    }
    let squares: Vec<Opt<crate::chess::board::Piece>> = rt::list::flat_map(
        &rt::list::reversed(&rt::text::split(rt::list::at(&parts, 0)?, "/")?),
        |it: &String| -> R<Vec<Opt<crate::chess::board::Piece>>> { squares_of(it) },
    )?;
    if rt::int::count(squares.len()) != 64 {
        return Err(rt::fail("NotAPosition", vec![]));
    }
    let mut b: BTreeMap<Int, crate::chess::board::Piece> = BTreeMap::<
        Int,
        crate::chess::board::Piece,
    >::new();
    rt::claim(crate::conform::board(&b)?, "`b`")?;
    for s in (Range {
        lo: 0,
        hi: 63,
        inclusive: true,
    })
        .list()?
    {
        let tmp1 = rt::list::at(&squares, s)?;
        match tmp1 {
            Opt::None => {}
            Opt::Some(piece) => {
                let tmp3 = piece.to_owned();
                rt::claim(crate::conform::square(&s)?, "a write to b")?;
                b.insert(s, tmp3);
            }
        };
    }
    let mut rights: BTreeSet<crate::chess::position::Right> = BTreeSet::<
        crate::chess::position::Right,
    >::new();
    for r in every_right()? {
        let tmp4 = right_letter(r)?;
        let tmp6 = {
            let tmp5 = rt::list::at(&parts, 2)?.to_owned();
            tmp5.contains(tmp4.as_str())
        };
        if tmp6 {
            let tmp7 = r.to_owned();
            rights.insert(tmp7);
        }
    }
    let round: Int = number_of(rt::list::at(&parts, 5)?)?;
    if round == 0 {
        return Err(rt::fail("NotAPosition", vec![]));
    }
    let p: crate::chess::position::Position = crate::chess::position::Position::new(
        b.clone(),
        if rt::list::at(&parts, 1)? == "w" {
            crate::chess::board::Side::White
        } else {
            crate::chess::board::Side::Black
        },
        Some(rights.clone()),
        Some(
            if rt::list::at(&parts, 3)? == "-" {
                Opt::None
            } else {
                rt::list::find(
                    &(Range {
                        lo: 0,
                        hi: 63,
                        inclusive: true,
                    })
                        .list()?,
                    |&it: &Int| -> R<bool> {
                        Ok(square_name(it)? == *rt::list::at(&parts, 3)?)
                    },
                )?
            },
        ),
        Some(number_of(rt::list::at(&parts, 4)?)?),
        Some(round),
    )?;
    if write(&p)? != *t {
        return Err(rt::fail("NotAPosition", vec![]));
    }
    Ok(p.clone())
}

//! Module `chess.notation`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R};

/// e2e4, e7e8q; castling is the king's move
///
/// Fn `chess.notation.by_squares`, `chess/notation.slg:11`.
pub fn by_squares(m_: &crate::chess::moves::Move) -> R<String> {
    let last: String = match &m_.promotion {
        Opt::None => String::from(""),
        Opt::Some(kind) => rt::text::lower(&crate::chess::fen::kind_letter(kind)?),
    };
    Ok(
        format!(
            "{}{}{}",
            crate::chess::fen::square_name(Int::from(m_.from))?,
            crate::chess::fen::square_name(Int::from(m_.to))?,
            last,
        ),
    )
}

/// the file if that is enough to tell it from the others that may go there, else the rank, else both. A pinned man may not, so it does not count
///
/// Fn `chess.notation.which`, `chess/notation.slg:25`.
pub fn which(
    p: &crate::chess::position::Position,
    may: &[crate::chess::moves::Move],
    m_: &crate::chess::moves::Move,
) -> R<String> {
    let from: String = crate::chess::fen::square_name(Int::from(m_.from))?;
    let others: Vec<Int> = rt::list::map(
        &rt::list::those(
            may,
            |it: &crate::chess::moves::Move| -> R<bool> {
                Ok(
                    it.to == m_.to && it.from != m_.from
                        && rt::list::map_at(&p.board, &Int::from(it.from))?.kind
                            == rt::list::map_at(&p.board, &Int::from(m_.from))?.kind,
                )
            },
        )?,
        |it: &crate::chess::moves::Move| -> R<Int> { Ok(Int::from(it.from)) },
    )?;
    if rt::int::count(others.len()) == 0 {
        return Ok(String::from(""));
    }
    if !rt::list::any(
        &others,
        |&it: &Int| -> R<bool> {
            Ok(
                crate::chess::board::file_of(it)?
                    == crate::chess::board::file_of(Int::from(m_.from))?,
            )
        },
    )? {
        return Ok(rt::text::take(&from, 1));
    }
    if !rt::list::any(
        &others,
        |&it: &Int| -> R<bool> {
            Ok(
                crate::chess::board::rank_of(it)?
                    == crate::chess::board::rank_of(Int::from(m_.from))?,
            )
        },
    )? {
        return Ok(rt::text::drop(&from, 1));
    }
    Ok(from)
}

/// one of the moves that may be played, as players write it down: Nf3, exd5, e8=Q+, O-O, Qh7#
///
/// Fn `chess.notation.said`, `chess/notation.slg:37`.
pub fn said(
    p: &crate::chess::position::Position,
    may: &[crate::chess::moves::Move],
    m_: &crate::chess::moves::Move,
) -> R<String> {
    let kind: crate::chess::board::Kind = rt::list::map_at(
            &p.board,
            &Int::from(m_.from),
        )?
        .kind
        .clone();
    let next: crate::chess::position::Position = crate::chess::moves::after(p, m_)?;
    let sign: String = if !crate::chess::position::in_check(&next.board, &next.turn)? {
        String::from("")
    } else {
        if crate::chess::moves::stuck(&next)? {
            String::from("#")
        } else {
            String::from("+")
        }
    };
    if kind == crate::chess::board::Kind::King
        && rt::int::abs(Int::from(m_.to) - Int::from(m_.from))? == 2
    {
        return Ok(
            if m_.to > m_.from {
                format!("O-O{}", sign)
            } else {
                format!("O-O-O{}", sign)
            },
        );
    }
    let takes: bool = p.board.contains_key(&Int::from(m_.to))
        || crate::chess::moves::in_passing(p, m_)?;
    let who: String = if kind != crate::chess::board::Kind::Pawn {
        format!("{}{}", crate::chess::fen::kind_letter(&kind)?, which(p, may, m_)?)
    } else {
        if takes {
            rt::text::take(&crate::chess::fen::square_name(Int::from(m_.from))?, 1)
        } else {
            String::from("")
        }
    };
    let last: String = match &m_.promotion {
        Opt::None => String::from(""),
        Opt::Some(officer) => format!("={}", crate::chess::fen::kind_letter(officer)?),
    };
    let x: String = if takes { String::from("x") } else { String::from("") };
    Ok(
        format!(
            "{}{}{}{}{}",
            who,
            x,
            crate::chess::fen::square_name(Int::from(m_.to))?,
            last,
            sign,
        ),
    )
}

/// either way of writing a move names one of those that may be played, or none. Castling apart, both name the square it goes to
///
/// Fn `chess.notation.meant`, `chess/notation.slg:61`.
pub fn meant(
    p: &crate::chess::position::Position,
    may: &[crate::chess::moves::Move],
    t: &str,
) -> R<Opt<crate::chess::moves::Move>> {
    rt::list::find(
        &rt::list::those(
            may,
            |it: &crate::chess::moves::Move| -> R<bool> {
                Ok(
                    t
                        .contains(
                            crate::chess::fen::square_name(Int::from(it.to))?.as_str(),
                        ) || t.starts_with("O-O"),
                )
            },
        )?,
        |it: &crate::chess::moves::Move| -> R<bool> {
            Ok(by_squares(it)? == *t || said(p, may, it)? == *t)
        },
    )
}

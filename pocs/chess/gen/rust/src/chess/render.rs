//! Module `chess.render`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Range, Show};

/// Fn `chess.render.side_name`, `chess/render.slg:11`.
pub fn side_name(s: &crate::chess::board::Side) -> R<String> {
    Ok(
        if *s == crate::chess::board::Side::White {
            String::from("white")
        } else {
            String::from("black")
        },
    )
}

/// Fn `chess.render.reason_name`, `chess/render.slg:13`.
pub fn reason_name(r: &crate::chess::ending::Reason) -> R<String> {
    Ok(
        match r {
            crate::chess::ending::Reason::Stalemate => String::from("stalemate"),
            crate::chess::ending::Reason::DeadPosition => {
                String::from("neither side can mate")
            }
            crate::chess::ending::Reason::Threefold => {
                String::from("the third time this position is on the board")
            }
            crate::chess::ending::Reason::FiftyMoves => {
                String::from("fifty moves without a pawn move or a capture")
            }
            crate::chess::ending::Reason::Fivefold => {
                String::from("the fifth time this position is on the board")
            }
            crate::chess::ending::Reason::SeventyFiveMoves => {
                String::from("seventy-five moves without a pawn move or a capture")
            }
        },
    )
}

/// one sentence for whoever looks at the board
///
/// Fn `chess.render.sentence`, `chess/render.slg:22`.
pub fn sentence(
    p: &crate::chess::position::Position,
    v: &crate::chess::ending::Verdict,
) -> R<String> {
    Ok(
        match v {
            crate::chess::ending::Verdict::Open => {
                if crate::chess::position::in_check(&p.board, &p.turn)? {
                    format!("{} is in check", side_name(&p.turn)?)
                } else {
                    format!("{} to move", side_name(&p.turn)?)
                }
            }
            crate::chess::ending::Verdict::Mate { winner, .. } => {
                format!("checkmate, {} wins", side_name(winner)?)
            }
            crate::chess::ending::Verdict::Draw { by, .. } => {
                format!("draw: {}", reason_name(by)?)
            }
        },
    )
}

/// Fn `chess.render.row`, `chess/render.slg:31`.
pub fn row(p: &crate::chess::position::Position, rank: Int) -> R<String> {
    rt::claim(crate::conform::range_0_7(&rank)?, "argument `rank` of chess.render.row")?;
    Ok(
        rt::list::map(
                &(Range {
                    lo: 0,
                    hi: 7,
                    inclusive: true,
                })
                    .list()?,
                |&file: &Int| -> R<String> {
                    let tmp1 = rt::list::map_get(
                        &p.board,
                        &crate::chess::board::at(file, rank)?,
                    );
                    Ok(
                        match &tmp1 {
                            Opt::None => String::from(" ."),
                            Opt::Some(piece) => {
                                format!(" {}", crate::chess::fen::piece_letter(piece)?)
                            }
                        },
                    )
                },
            )?
            .join(""),
    )
}

/// white below, capital letters white, as a FEN writes them
///
/// Fn `chess.render.lines`, `chess/render.slg:40`.
pub fn lines(p: &crate::chess::position::Position) -> R<Vec<String>> {
    Ok(
        rt::list::concat(
            &rt::list::map(
                &[7, 6, 5, 4, 3, 2, 1, 0],
                |&rank: &Int| -> R<String> {
                    Ok(format!("{} {}", (rank + 1).show(), row(p, rank)?))
                },
            )?,
            &[String::from("   a b c d e f g h")],
        ),
    )
}

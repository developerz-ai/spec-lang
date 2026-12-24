//! Module `chess.table`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Show};
use crate::machine::Machine;

/// from outside comes any text: what is no position, or none a game can go on from, is refused before a rule sees it
///
/// Fn `chess.table.position_of`, `chess/table.slg:19`.
pub fn position_of(t: &str) -> R<crate::chess::position::Position> {
    let result: crate::chess::position::Position = {
        let p: crate::chess::position::Position = crate::chess::fen::read(t)?;
        if !crate::chess::position::lawful(&p)? {
            return Err(rt::fail("NotLawful", vec![]));
        }
        p
    };
    rt::claim(
        crate::conform::lawful(&result)?,
        "the result of chess.table.position_of",
    )?;
    Ok(result)
}

/// Fn `chess.table.move_of`, `chess/table.slg:61`.
pub fn move_of(m: &mut Machine, t: &str) -> R<crate::chess::moves::Move> {
    Ok(
        match rt::handled(
            rt::catch(|| Ok({
                let tmp1 = m.world.current.clone();
                crate::chess::notation::meant(
                    &tmp1,
                    &crate::chess::moves::legal(&m.world.current)?,
                    t,
                )?
            })),
        )? {
            Some(Opt::Some(x)) => x,
            _ => return Err(rt::fail("Illegal", vec![])),
        },
    )
}

/// Rule `chess.table.show_board`, `chess/table.slg:26`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn show_board(m: &mut Machine) -> R<()> {
    rt::undo::atomic(
        m,
        |m| {
            for l in crate::chess::render::lines(&m.world.current)? {
                crate::machine::out_line(m, l)?;
            }
            let tmp1 = m.world.current.clone();
            let tmp2 = crate::chess::render::sentence(
                &tmp1,
                &crate::chess::game::verdict(m)?,
            )?;
            crate::machine::out_line(m, tmp2)?;
            Ok(())
        },
    )
}

/// a new game, from the opening or from a position in Forsyth-Edwards Notation
///
/// Rule `chess.table.new`, `chess/table.slg:32`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn new(m: &mut Machine, from: Option<String>) -> R<()> {
    rt::undo::atomic(
        m,
        |m| {
            let from = match from {
                Some(x) => x,
                None => crate::chess::fen::OPENING_TEXT.to_string(),
            };
            crate::chess::game::set_up(m, &position_of(&from)?)?;
            show_board(m)?;
            Ok(())
        },
    )
}

/// the board, whose turn it is, and the position as text to take elsewhere
///
/// Rule `chess.table.show`, `chess/table.slg:41`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn show(m: &mut Machine) -> R<()> {
    rt::undo::atomic(
        m,
        |m| {
            show_board(m)?;
            let tmp1 = crate::chess::fen::write(&m.world.current)?;
            crate::machine::out_line(m, tmp1)?;
            Ok(())
        },
    )
}

/// how a game stands and what may be played, each move both ways it can be written; of the game here, or of any position
///
/// Rule `chess.table.moves_of`, `chess/table.slg:49`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn moves_of(m: &mut Machine, from: Option<Opt<String>>) -> R<()> {
    rt::undo::atomic(
        m,
        |m| {
            let from = from.unwrap_or_default();
            let p: crate::chess::position::Position = if from == Opt::None {
                m.world.current.clone()
            } else {
                position_of(
                    &match from.clone() {
                        Opt::Some(x) => x,
                        Opt::None => String::from(""),
                    },
                )?
            };
            let v: crate::chess::ending::Verdict = if from == Opt::None {
                crate::chess::game::verdict(m)?
            } else {
                crate::chess::ending::judge(std::slice::from_ref(&p))?
            };
            crate::machine::out_line(m, crate::chess::render::sentence(&p, &v)?)?;
            let may: Vec<crate::chess::moves::Move> = if v
                == crate::chess::ending::Verdict::Open
            {
                crate::chess::moves::legal(&p)?
            } else {
                Vec::<crate::chess::moves::Move>::new()
            };
            for m_ in &may {
                crate::machine::out_line(
                    m,
                    format!(
                        "{} {}",
                        crate::chess::notation::by_squares(m_)?,
                        crate::chess::notation::said(&p, &may, m_)?,
                    ),
                )?;
            }
            Ok(())
        },
    )
}

/// a move by its squares, e2e4 and e7e8q, or as players write it, Nf3 and e8=Q
///
/// Rule `chess.table.play`, `chess/table.slg:64`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn play(m: &mut Machine, r#move: &str) -> R<()> {
    rt::undo::atomic(
        m,
        |m| {
            rt::guard(
                rt::catch(|| Ok(
                    crate::chess::game::verdict(m)?
                        == crate::chess::ending::Verdict::Open,
                )),
                "GameOver",
            )?;
            let tmp1 = move_of(m, r#move)?;
            crate::chess::game::play(m, &tmp1)?;
            show_board(m)?;
            Ok(())
        },
    )
}

/// the machine moves for the side to move
///
/// Rule `chess.table.answer`, `chess/table.slg:74`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn answer(m: &mut Machine, depth: Option<Int>) -> R<()> {
    rt::undo::atomic(
        m,
        |m| {
            let depth = depth.unwrap_or(2);
            rt::claim(
                crate::conform::depth(&depth)?,
                "argument `depth` of chess.table.answer",
            )?;
            let before: crate::chess::position::Position = m.world.current.clone();
            let r#move: crate::chess::moves::Move = crate::chess::opponent::answer(
                m,
                Some(depth),
            )?;
            crate::machine::out_line(
                m,
                crate::chess::notation::said(
                    &before,
                    &crate::chess::moves::legal(&before)?,
                    &r#move,
                )?,
            )?;
            show_board(m)?;
            Ok(())
        },
    )
}

/// the last move is taken back
///
/// Rule `chess.table.back`, `chess/table.slg:85`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn back(m: &mut Machine) -> R<()> {
    rt::undo::atomic(
        m,
        |m| {
            crate::chess::game::take_back(m)?;
            show_board(m)?;
            Ok(())
        },
    )
}

/// the player to move claims a draw, for the board as it is or as a move would make it
///
/// Rule `chess.table.claim`, `chess/table.slg:94`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn claim(m: &mut Machine, before: Option<Opt<String>>) -> R<()> {
    rt::undo::atomic(
        m,
        |m| {
            let before = before.unwrap_or_default();
            let tmp1 = Some(
                if before == Opt::None {
                    Opt::None
                } else {
                    Opt::Some(
                        move_of(
                            m,
                            &match before {
                                Opt::Some(x) => x,
                                Opt::None => String::from(""),
                            },
                        )?,
                    )
                },
            );
            crate::chess::game::claim_draw(m, tmp1)?;
            show_board(m)?;
            Ok(())
        },
    )
}

/// the game so far as players write it down
///
/// Rule `chess.table.score`, `chess/table.slg:103`.
///
/// One atomic step: on a refusal or any halt the world goes back to what it was before the call.
pub fn score(m: &mut Machine) -> R<()> {
    rt::undo::atomic(
        m,
        |m| {
            let mut tmp1 = 0;
            while let Some(ply) = m.world.past.get(tmp1).cloned() {
                tmp1 += 1;
                let said: String = crate::chess::notation::said(
                    &ply.before,
                    &crate::chess::moves::legal(&ply.before)?,
                    &ply.r#move,
                )?;
                let dots: String = if ply.before.turn == crate::chess::board::Side::White
                {
                    String::from(".")
                } else {
                    String::from("...")
                };
                crate::machine::out_line(
                    m,
                    format!("{}{} {}", ply.before.round.show(), dots, said),
                )?;
            }
            Ok(())
        },
    )
}

/// how many ways there are to make so many moves: a number the world agrees on, so any backend can be asked for it
///
/// Rule `chess.table.count`, `chess/table.slg:114`.
///
/// One atomic step: nothing can end it after its first write.
pub fn count(m: &mut Machine, depth: Int, from: Option<String>) -> R<()> {
    let from = match from {
        Some(x) => x,
        None => crate::chess::fen::OPENING_TEXT.to_string(),
    };
    rt::claim(
        crate::conform::range_0_9(&depth)?,
        "argument `depth` of chess.table.count",
    )?;
    crate::machine::out_line(
        m,
        crate::chess::moves::count(&position_of(&from)?, depth)?.show(),
    )?;
    Ok(())
}

/// what the machine would play, and what it thinks that is worth to the side to move
///
/// Rule `chess.table.best`, `chess/table.slg:122`.
///
/// One atomic step: nothing can end it after its first write.
pub fn best(m: &mut Machine, depth: Int, from: Option<String>) -> R<()> {
    let from = match from {
        Some(x) => x,
        None => crate::chess::fen::OPENING_TEXT.to_string(),
    };
    rt::claim(crate::conform::depth(&depth)?, "argument `depth` of chess.table.best")?;
    let p: crate::chess::position::Position = position_of(&from)?;
    let tmp1 = crate::chess::search::best(&p, depth)?;
    match &tmp1 {
        Opt::None => {
            crate::machine::out_line(m, String::from("no move"))?;
        }
        Opt::Some(m_) => {
            crate::machine::out_line(
                m,
                format!(
                    "{} {}",
                    crate::chess::notation::by_squares(m_)?,
                    crate::chess::search::worth(&p, depth)?.show(),
                ),
            )?;
        }
    };
    Ok(())
}

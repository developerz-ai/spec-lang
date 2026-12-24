//! A generator per declared type a property, law or trace draws from: the engine's draws.

use crate::rt::{self, Int, Opt, R};
use crate::machine::Machine;
use crate::machine::Draw;
use std::collections::{BTreeMap, BTreeSet};

/// A value of `Near`.
pub fn near(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.near)? {
            Some(v) => v,
            None => crate::draw::range_0_12(m, draw)?,
        };
        if crate::conform::near(&v)? {
            draw.keep(|seen| {
                seen.of.near.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Near` found in 400 tries"))
}

/// A value of `Pick`.
pub fn pick(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.pick)? {
            Some(v) => v,
            None => crate::draw::range_0_255(m, draw)?,
        };
        if crate::conform::pick(&v)? {
            draw.keep(|seen| {
                seen.of.pick.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Pick` found in 400 tries"))
}

/// A value of `Move`.
pub fn r#move(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::chess::moves::Move> {
    let v = match draw.again(m, |of| &of.r#move)? {
        Some(mut v) => {
            match draw.other_field(3) {
                Some(0) => v.from = rt::word::fit::<i64>(crate::draw::square(m, draw)?)?,
                Some(1) => v.to = rt::word::fit::<i64>(crate::draw::square(m, draw)?)?,
                Some(2) => v.promotion = crate::draw::option_officer(m, draw)?,
                _ => {}
            }
            v
        }
        None => {
            crate::chess::moves::Move {
                from: rt::word::fit::<i64>(crate::draw::square(m, draw)?)?,
                to: rt::word::fit::<i64>(crate::draw::square(m, draw)?)?,
                promotion: crate::draw::option_officer(m, draw)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.r#move.push(v.clone());
    });
    Ok(v)
}

/// A value of `Board`.
pub fn board(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<BTreeMap<Int, crate::chess::board::Piece>> {
    for _ in 0..rt::draw::TRIES {
        let v = { crate::draw::map_square_piece(m, draw)? };
        if crate::conform::board(&v)? {
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Board` found in 400 tries"))
}

/// A value of `Side`.
pub fn side(_m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::chess::board::Side> {
    Ok(
        match draw.rng.below(2) {
            0 => crate::chess::board::Side::White,
            _ => crate::chess::board::Side::Black,
        },
    )
}

/// A value of `0..=3`.
pub fn range_0_3(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.range_0_3)? {
            Some(v) => v,
            None => draw.range(0, 3),
        };
        if crate::conform::range_0_3(&v)? {
            draw.keep(|seen| {
                seen.of.range_0_3.push(v);
                seen.ints.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `0..=3` found in 400 tries"))
}

/// A value of `Lawful`.
pub fn lawful(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::chess::position::Position> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.lawful)? {
            Some(v) => v,
            None => crate::draw::position_where4(m, draw)?,
        };
        if crate::conform::lawful(&v)? {
            draw.keep(|seen| {
                seen.of.lawful.push(v.clone());
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Lawful` found in 400 tries"))
}

/// A value of `List[Ply]`.
pub fn list_ply(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<Vec<crate::chess::game::Ply>> {
    let v = {
        let n = draw.open();
        let mut xs = Vec::new();
        for _ in 0..n {
            xs.push(crate::draw::ply(m, draw)?);
        }
        draw.close();
        xs
    };
    Ok(v)
}

/// A value of `Option[Claim]`.
pub fn option_claim(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<Opt<crate::chess::ending::Reason>> {
    for _ in 0..rt::draw::TRIES {
        let v = {
            if draw.rng.chance(1, 3) {
                Opt::None
            } else {
                Opt::Some(crate::draw::claim(m, draw)?)
            }
        };
        if crate::conform::option_claim(&v)? {
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Option[Claim]` found in 400 tries"))
}

/// A value of `0..=12`.
pub fn range_0_12(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.range_0_12)? {
            Some(v) => v,
            None => draw.range(0, 12),
        };
        if crate::conform::range_0_12(&v)? {
            draw.keep(|seen| {
                seen.of.range_0_12.push(v);
                seen.ints.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `0..=12` found in 400 tries"))
}

/// A value of `0..=255`.
pub fn range_0_255(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.range_0_255)? {
            Some(v) => v,
            None => draw.range(0, 255),
        };
        if crate::conform::range_0_255(&v)? {
            draw.keep(|seen| {
                seen.of.range_0_255.push(v);
                seen.ints.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `0..=255` found in 400 tries"))
}

/// A value of `Square`.
pub fn square(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.square)? {
            Some(v) => v,
            None => crate::draw::range_0_63(m, draw)?,
        };
        if crate::conform::square(&v)? {
            draw.keep(|seen| {
                seen.of.square.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Square` found in 400 tries"))
}

/// A value of `Option[Officer]`.
pub fn option_officer(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<Opt<crate::chess::board::Kind>> {
    for _ in 0..rt::draw::TRIES {
        let v = {
            if draw.rng.chance(1, 3) {
                Opt::None
            } else {
                Opt::Some(crate::draw::officer(m, draw)?)
            }
        };
        if crate::conform::option_officer(&v)? {
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Option[Officer]` found in 400 tries"))
}

/// A value of `Map[Square, Piece]`.
pub fn map_square_piece(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<BTreeMap<Int, crate::chess::board::Piece>> {
    for _ in 0..rt::draw::TRIES {
        let v = {
            let n = draw.open();
            let mut xs = BTreeMap::new();
            for _ in 0..n {
                let k = crate::draw::square(m, draw)?;
                let v = crate::draw::piece(m, draw)?;
                xs.insert(k, v);
            }
            draw.close();
            xs
        };
        if crate::conform::map_square_piece(&v)? {
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Map[Square, Piece]` found in 400 tries"))
}

/// A value of `Position where lawful(self)`.
pub fn position_where4(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::chess::position::Position> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.position_where4)? {
            Some(v) => v,
            None => crate::draw::position(m, draw)?,
        };
        if crate::conform::position_where4(&v)? {
            draw.keep(|seen| {
                seen.of.position_where4.push(v.clone());
            });
            return Ok(v);
        }
    }
    Err(
        rt::stop("E-GEN", "no value of `Position where lawful(self)` found in 400 tries"),
    )
}

/// A value of `Ply`.
pub fn ply(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::chess::game::Ply> {
    let v = match draw.again(m, |of| &of.ply)? {
        Some(mut v) => {
            match draw.other_field(2) {
                Some(0) => v.before = crate::draw::lawful(m, draw)?,
                Some(1) => v.r#move = crate::draw::r#move(m, draw)?,
                _ => {}
            }
            v
        }
        None => {
            crate::chess::game::Ply {
                before: crate::draw::lawful(m, draw)?,
                r#move: crate::draw::r#move(m, draw)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.ply.push(v.clone());
    });
    Ok(v)
}

/// A value of `Claim`.
pub fn claim(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::chess::ending::Reason> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.claim)? {
            Some(v) => v,
            None => crate::draw::reason_where0(m, draw)?,
        };
        if crate::conform::claim(&v)? {
            draw.keep(|seen| {
                seen.of.claim.push(v.clone());
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Claim` found in 400 tries"))
}

/// A value of `0..=63`.
pub fn range_0_63(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.range_0_63)? {
            Some(v) => v,
            None => draw.range(0, 63),
        };
        if crate::conform::range_0_63(&v)? {
            draw.keep(|seen| {
                seen.of.range_0_63.push(v);
                seen.ints.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `0..=63` found in 400 tries"))
}

/// A value of `Officer`.
pub fn officer(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::chess::board::Kind> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.officer)? {
            Some(v) => v,
            None => crate::draw::kind_where1(m, draw)?,
        };
        if crate::conform::officer(&v)? {
            draw.keep(|seen| {
                seen.of.officer.push(v.clone());
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Officer` found in 400 tries"))
}

/// A value of `Piece`.
pub fn piece(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::chess::board::Piece> {
    let v = match draw.again(m, |of| &of.piece)? {
        Some(mut v) => {
            match draw.other_field(2) {
                Some(0) => v.side = crate::draw::side(m, draw)?,
                Some(1) => v.kind = crate::draw::kind(m, draw)?,
                _ => {}
            }
            v
        }
        None => {
            crate::chess::board::Piece {
                side: crate::draw::side(m, draw)?,
                kind: crate::draw::kind(m, draw)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.piece.push(v.clone());
    });
    Ok(v)
}

/// A value of `Position`.
pub fn position(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::chess::position::Position> {
    let v = match draw.again(m, |of| &of.position)? {
        Some(mut v) => {
            match draw.other_field(6) {
                Some(0) => v.board = crate::draw::board(m, draw)?,
                Some(1) => v.turn = crate::draw::side(m, draw)?,
                Some(2) => v.rights = crate::draw::set_right(m, draw)?,
                Some(3) => v.passed = crate::draw::option_square(m, draw)?,
                Some(4) => v.quiet = crate::draw::int_where2(m, draw)?,
                Some(5) => v.round = crate::draw::int_where3(m, draw)?,
                _ => {}
            }
            v
        }
        None => {
            crate::chess::position::Position {
                board: crate::draw::board(m, draw)?,
                turn: crate::draw::side(m, draw)?,
                rights: crate::draw::set_right(m, draw)?,
                passed: crate::draw::option_square(m, draw)?,
                quiet: crate::draw::int_where2(m, draw)?,
                round: crate::draw::int_where3(m, draw)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.position.push(v.clone());
    });
    Ok(v)
}

/// A value of `Reason where self in [Threefold, FiftyMoves]`.
pub fn reason_where0(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::chess::ending::Reason> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.reason_where0)? {
            Some(v) => v,
            None => crate::draw::reason(m, draw)?,
        };
        if crate::conform::reason_where0(&v)? {
            draw.keep(|seen| {
                seen.of.reason_where0.push(v.clone());
            });
            return Ok(v);
        }
    }
    Err(
        rt::stop(
            "E-GEN",
            "no value of `Reason where self in [Threefold, FiftyMoves]` found in 400 tries",
        ),
    )
}

/// A value of `Kind where self != Pawn and self != King`.
pub fn kind_where1(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::chess::board::Kind> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.kind_where1)? {
            Some(v) => v,
            None => crate::draw::kind(m, draw)?,
        };
        if crate::conform::kind_where1(&v)? {
            draw.keep(|seen| {
                seen.of.kind_where1.push(v.clone());
            });
            return Ok(v);
        }
    }
    Err(
        rt::stop(
            "E-GEN",
            "no value of `Kind where self != Pawn and self != King` found in 400 tries",
        ),
    )
}

/// A value of `Kind`.
pub fn kind(_m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::chess::board::Kind> {
    Ok(
        match draw.rng.below(6) {
            0 => crate::chess::board::Kind::Pawn,
            1 => crate::chess::board::Kind::Knight,
            2 => crate::chess::board::Kind::Bishop,
            3 => crate::chess::board::Kind::Rook,
            4 => crate::chess::board::Kind::Queen,
            _ => crate::chess::board::Kind::King,
        },
    )
}

/// A value of `Set[Right]`.
pub fn set_right(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<BTreeSet<crate::chess::position::Right>> {
    let v = {
        let n = draw.open();
        let mut xs = BTreeSet::new();
        for _ in 0..n {
            xs.insert(crate::draw::right(m, draw)?);
        }
        draw.close();
        xs
    };
    Ok(v)
}

/// A value of `Option[Square]`.
pub fn option_square(m: &mut Machine, draw: &mut Draw<'_>) -> R<Opt<Int>> {
    for _ in 0..rt::draw::TRIES {
        let v = {
            if draw.rng.chance(1, 3) {
                Opt::None
            } else {
                Opt::Some(crate::draw::square(m, draw)?)
            }
        };
        if crate::conform::option_square(&v)? {
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Option[Square]` found in 400 tries"))
}

/// A value of `Int where self >= 0`.
pub fn int_where2(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.int_where2)? {
            Some(v) => v,
            None => crate::draw::int(m, draw)?,
        };
        if crate::conform::int_where2(&v)? {
            draw.keep(|seen| {
                seen.of.int_where2.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Int where self >= 0` found in 400 tries"))
}

/// A value of `Int where self >= 1`.
pub fn int_where3(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.int_where3)? {
            Some(v) => v,
            None => crate::draw::int(m, draw)?,
        };
        if crate::conform::int_where3(&v)? {
            draw.keep(|seen| {
                seen.of.int_where3.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Int where self >= 1` found in 400 tries"))
}

/// A value of `Reason`.
pub fn reason(_m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::chess::ending::Reason> {
    Ok(
        match draw.rng.below(6) {
            0 => crate::chess::ending::Reason::Stalemate,
            1 => crate::chess::ending::Reason::DeadPosition,
            2 => crate::chess::ending::Reason::Threefold,
            3 => crate::chess::ending::Reason::FiftyMoves,
            4 => crate::chess::ending::Reason::Fivefold,
            _ => crate::chess::ending::Reason::SeventyFiveMoves,
        },
    )
}

/// A value of `Right`.
pub fn right(_m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::chess::position::Right> {
    Ok(
        match draw.rng.below(4) {
            0 => crate::chess::position::Right::WhiteShort,
            1 => crate::chess::position::Right::WhiteLong,
            2 => crate::chess::position::Right::BlackShort,
            _ => crate::chess::position::Right::BlackLong,
        },
    )
}

/// A value of `Int`.
pub fn int(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    let v = match draw.again(m, |of| &of.int)? {
        Some(v) => v,
        None => draw.int(),
    };
    draw.keep(|seen| {
        seen.of.int.push(v);
        seen.ints.push(v);
    });
    Ok(v)
}

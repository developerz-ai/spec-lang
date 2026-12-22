//! Whether a value is of a declared type: ranges and `where` claims, field by field.

use crate::rt::{self, Int, Opt, R};
use std::collections::BTreeMap;

/// Whether a value is of `-2..=2`.
pub fn range_minus2_2(v: &Int) -> R<bool> {
    Ok((-2..=2).contains(v))
}

/// Whether a value is of `Square`.
pub fn square(v: &Int) -> R<bool> {
    range_0_63(v)
}

/// Whether a value is of `0..=7`.
pub fn range_0_7(v: &Int) -> R<bool> {
    Ok((0..=7).contains(v))
}

/// Whether a value is of `List[Square]`.
pub fn list_square(v: &[Int]) -> R<bool> {
    for x in v {
        if !square(x)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Whether a value is of `List[List[List[Square]]]`.
pub fn list_list_list_square(v: &[Vec<Vec<Int>>]) -> R<bool> {
    for x in v {
        if !list_list_square(x)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Whether a value is of `Board`.
pub fn board(v: &BTreeMap<Int, crate::chess::board::Piece>) -> R<bool> {
    map_square_piece(v)
}

/// Whether a value is of `Option[Claim]`.
pub fn option_claim(v: &Opt<crate::chess::ending::Reason>) -> R<bool> {
    if let Opt::Some(x) = v && !claim(x)? {
        return Ok(false);
    }
    Ok(true)
}

/// Whether a value is of `Lawful`.
pub fn lawful(v: &crate::chess::position::Position) -> R<bool> {
    position_where4(v)
}

/// Whether a value is of `Claim`.
pub fn claim(v: &crate::chess::ending::Reason) -> R<bool> {
    reason_where0(v)
}

/// Whether a value is of `(Int, List[Square])`.
pub fn tuple_int_list_square(v: &(Int, Vec<Int>)) -> R<bool> {
    list_square(&v.1)
}

/// Whether a value is of `Near`.
pub fn near(v: &Int) -> R<bool> {
    range_0_12(v)
}

/// Whether a value is of `Pick`.
pub fn pick(v: &Int) -> R<bool> {
    range_0_255(v)
}

/// Whether a value is of `Option[Square]`.
pub fn option_square(v: &Opt<Int>) -> R<bool> {
    if let Opt::Some(x) = v && !square(x)? {
        return Ok(false);
    }
    Ok(true)
}

/// Whether a value is of `Option[Officer]`.
pub fn option_officer(v: &Opt<crate::chess::board::Kind>) -> R<bool> {
    if let Opt::Some(x) = v && !officer(x)? {
        return Ok(false);
    }
    Ok(true)
}

/// Whether a value is of `Depth`.
pub fn depth(v: &Int) -> R<bool> {
    range_1_6(v)
}

/// Whether a value is of `Int where self >= 0`.
pub fn int_where2(v: &Int) -> R<bool> {
    rt::holds(crate::chess::position::claim2(*v))
}

/// Whether a value is of `Int where self >= 1`.
pub fn int_where3(v: &Int) -> R<bool> {
    rt::holds(crate::chess::position::claim3(*v))
}

/// Whether a value is of `0..=9`.
pub fn range_0_9(v: &Int) -> R<bool> {
    Ok((0..=9).contains(v))
}

/// Whether a value is of `0..=3`.
pub fn range_0_3(v: &Int) -> R<bool> {
    Ok((0..=3).contains(v))
}

/// Whether a value is of `0..=12`.
pub fn range_0_12(v: &Int) -> R<bool> {
    Ok((0..=12).contains(v))
}

/// Whether a value is of `0..=255`.
pub fn range_0_255(v: &Int) -> R<bool> {
    Ok((0..=255).contains(v))
}

/// Whether a value is of `Map[Square, Piece]`.
pub fn map_square_piece(v: &BTreeMap<Int, crate::chess::board::Piece>) -> R<bool> {
    for x in v.keys() {
        if !square(x)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Whether a value is of `Position where lawful(self)`.
pub fn position_where4(v: &crate::chess::position::Position) -> R<bool> {
    rt::holds(crate::chess::position::lawful_holds(v))
}

/// Whether a value is of `0..=63`.
pub fn range_0_63(v: &Int) -> R<bool> {
    Ok((0..=63).contains(v))
}

/// Whether a value is of `Officer`.
pub fn officer(v: &crate::chess::board::Kind) -> R<bool> {
    kind_where1(v)
}

/// Whether a value is of `Reason where self in [Threefold, FiftyMoves]`.
pub fn reason_where0(v: &crate::chess::ending::Reason) -> R<bool> {
    rt::holds(crate::chess::ending::claim_holds(v))
}

/// Whether a value is of `Kind where self != Pawn and self != King`.
pub fn kind_where1(v: &crate::chess::board::Kind) -> R<bool> {
    rt::holds(crate::chess::moves::officer_holds(v))
}

/// Whether a value is of `List[List[Square]]`.
pub fn list_list_square(v: &[Vec<Int>]) -> R<bool> {
    for x in v {
        if !list_square(x)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Whether a value is of `1..=6`.
pub fn range_1_6(v: &Int) -> R<bool> {
    Ok((1..=6).contains(v))
}

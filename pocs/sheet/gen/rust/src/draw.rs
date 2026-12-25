//! A generator per declared type a property, law or trace draws from: the engine's draws.

use crate::rt::{self, Int, Opt, R};
use crate::machine::Machine;
use crate::machine::Draw;
use std::collections::{BTreeMap, BTreeSet};

/// A value of `Cell`.
pub fn cell(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::sheet::cell::Cell> {
    let v = match draw.again(m, |of| &of.cell)? {
        Some(mut v) => {
            match draw.other_field(2) {
                Some(0) => v.row = rt::word::fit::<i64>(crate::draw::row_no(m, draw)?)?,
                Some(1) => v.col = rt::word::fit::<i64>(crate::draw::col_no(m, draw)?)?,
                _ => {}
            }
            v
        }
        None => {
            crate::sheet::cell::Cell {
                row: rt::word::fit::<i64>(crate::draw::row_no(m, draw)?)?,
                col: rt::word::fit::<i64>(crate::draw::col_no(m, draw)?)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.cell.push(v.clone());
    });
    Ok(v)
}

/// A value of `Map[Spot, Typed]`.
pub fn map_spot_typed(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<BTreeMap<crate::sheet::tests::corner::Spot, crate::sheet::tests::corner::Typed>> {
    let v = {
        let n = draw.open();
        let mut xs = BTreeMap::new();
        for _ in 0..n {
            let k = crate::draw::spot(m, draw)?;
            let v = crate::draw::typed(m, draw)?;
            xs.insert(k, v);
        }
        draw.close();
        xs
    };
    Ok(v)
}

/// A value of `Map[Spot, Set[Spot]]`.
pub fn map_spot_set_spot(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<
    BTreeMap<
        crate::sheet::tests::corner::Spot,
        BTreeSet<crate::sheet::tests::corner::Spot>,
    >,
> {
    let v = {
        let n = draw.open();
        let mut xs = BTreeMap::new();
        for _ in 0..n {
            let k = crate::draw::spot(m, draw)?;
            let v = crate::draw::set_spot(m, draw)?;
            xs.insert(k, v);
        }
        draw.close();
        xs
    };
    Ok(v)
}

/// A value of `List[Typing]`.
pub fn list_typing(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<Vec<crate::sheet::tests::circles::Typing>> {
    let v = {
        let n = draw.open();
        let mut xs = Vec::new();
        for _ in 0..n {
            xs.push(crate::draw::typing(m, draw)?);
        }
        draw.close();
        xs
    };
    Ok(v)
}

/// A value of `Text`.
pub fn text(m: &mut Machine, draw: &mut Draw<'_>) -> R<String> {
    let v = match draw.again(m, |of| &of.text)? {
        Some(v) => v,
        None => draw.text(),
    };
    draw.keep(|seen| {
        seen.of.text.push(v.clone());
        seen.texts.push(v.clone());
    });
    Ok(v)
}

/// A value of `List[0..<24]`.
pub fn list_range_0_24_open(m: &mut Machine, draw: &mut Draw<'_>) -> R<Vec<Int>> {
    for _ in 0..rt::draw::TRIES {
        let v = {
            let n = draw.open();
            let mut xs = Vec::new();
            for _ in 0..n {
                xs.push(crate::draw::range_0_24_open(m, draw)?);
            }
            draw.close();
            xs
        };
        if crate::conform::list_range_0_24_open(&v)? {
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `List[0..<24]` found in 400 tries"))
}

/// A value of `Content`.
pub fn content(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::sheet::content::Content> {
    let v = match if draw.outside() { draw.again(m, |of| &of.content)? } else { None } {
        Some(v) => v,
        None => {
            match draw.rng.below(5) {
                0 => {
                    crate::sheet::content::Content::Figure {
                        is: crate::draw::literal(m, draw)?,
                    }
                }
                1 => {
                    crate::sheet::content::Content::Words {
                        is: crate::draw::text(m, draw)?,
                    }
                }
                2 => {
                    crate::sheet::content::Content::Answer {
                        is: crate::draw::bool(m, draw)?,
                    }
                }
                3 => {
                    crate::sheet::content::Content::Formula {
                        is: crate::draw::expr(m, draw)?,
                    }
                }
                _ => {
                    crate::sheet::content::Content::Unread {
                        typed: crate::draw::text(m, draw)?,
                    }
                }
            }
        }
    };
    draw.keep(|seen| {
        seen.of.content.push(v.clone());
    });
    Ok(v)
}

/// A value of `Expr`.
pub fn expr(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::sheet::formula::Expr> {
    let v = match if draw.outside() { draw.again(m, |of| &of.expr)? } else { None } {
        Some(v) => v,
        None => {
            let tag = if draw.ended() {
                [1, 2, 11][draw.rng.count(3)]
            } else {
                draw.rng.below(12)
            };
            let around = draw.enter();
            let v = match tag {
                0 => {
                    crate::sheet::formula::Expr::Amount {
                        is: crate::draw::unsigned(m, draw)?,
                    }
                }
                1 => {
                    crate::sheet::formula::Expr::Quote {
                        text: crate::draw::text(m, draw)?,
                    }
                }
                2 => {
                    crate::sheet::formula::Expr::Truth {
                        on: crate::draw::bool(m, draw)?,
                    }
                }
                3 => {
                    crate::sheet::formula::Expr::Fault {
                        code: crate::draw::code(m, draw)?,
                    }
                }
                4 => {
                    crate::sheet::formula::Expr::At {
                        cell: crate::draw::r#ref(m, draw)?,
                    }
                }
                5 => {
                    crate::sheet::formula::Expr::Many {
                        area: crate::draw::area(m, draw)?,
                    }
                }
                6 => {
                    crate::sheet::formula::Expr::Negated {
                        of: Box::new(crate::draw::expr(m, draw)?),
                    }
                }
                7 => {
                    crate::sheet::formula::Expr::Percent {
                        of: Box::new(crate::draw::expr(m, draw)?),
                    }
                }
                8 => {
                    crate::sheet::formula::Expr::Two {
                        op: crate::draw::op(m, draw)?,
                        left: Box::new(crate::draw::expr(m, draw)?),
                        right: Box::new(crate::draw::expr(m, draw)?),
                    }
                }
                9 => {
                    crate::sheet::formula::Expr::Call {
                        func: crate::draw::func(m, draw)?,
                        args: crate::draw::list_expr(m, draw)?,
                    }
                }
                10 => {
                    crate::sheet::formula::Expr::Unknown {
                        name: crate::draw::stranger(m, draw)?,
                        args: crate::draw::list_expr(m, draw)?,
                    }
                }
                _ => {
                    crate::sheet::formula::Expr::Named {
                        name: crate::draw::name(m, draw)?,
                    }
                }
            };
            draw.leave(around);
            v
        }
    };
    draw.keep(|seen| {
        seen.of.expr.push(v.clone());
    });
    Ok(v)
}

/// A value of `List[Unsigned]`.
pub fn list_unsigned(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<Vec<crate::sheet::number::Literal>> {
    for _ in 0..rt::draw::TRIES {
        let v = {
            let n = draw.open();
            let mut xs = Vec::new();
            for _ in 0..n {
                xs.push(crate::draw::unsigned(m, draw)?);
            }
            draw.close();
            xs
        };
        if crate::conform::list_unsigned(&v)? {
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `List[Unsigned]` found in 400 tries"))
}

/// A value of `Near`.
pub fn near(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::sheet::tests::corner::Near> {
    let v = match draw.again(m, |of| &of.near)? {
        Some(v) => v,
        None => {
            match draw.rng.below(2) {
                0 => {
                    crate::sheet::tests::corner::Near::Down {
                        row: crate::draw::range_1_5(m, draw)?,
                    }
                }
                _ => {
                    crate::sheet::tests::corner::Near::Across {
                        col: crate::draw::range_1_4(m, draw)?,
                    }
                }
            }
        }
    };
    draw.keep(|seen| {
        seen.of.near.push(v.clone());
    });
    Ok(v)
}

/// A value of `List[Row]`.
pub fn list_row(m: &mut Machine, draw: &mut Draw<'_>) -> R<Vec<Vec<String>>> {
    for _ in 0..rt::draw::TRIES {
        let v = {
            let n = draw.open();
            let mut xs = Vec::new();
            for _ in 0..n {
                xs.push(crate::draw::row(m, draw)?);
            }
            draw.close();
            xs
        };
        if crate::conform::list_row(&v)? {
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `List[Row]` found in 400 tries"))
}

/// A value of `Map[Cell, Content]`.
pub fn map_cell_content(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<BTreeMap<crate::sheet::cell::Cell, crate::sheet::content::Content>> {
    Ok(
        if draw.ended() {
            BTreeMap::new()
        } else {
            let n = draw.open();
            let mut xs = BTreeMap::new();
            for _ in 0..n {
                let k = crate::draw::cell(m, draw)?;
                let v = crate::draw::content(m, draw)?;
                xs.insert(k, v);
            }
            draw.close();
            xs
        },
    )
}

/// A value of `Map[Cell, Value]`.
pub fn map_cell_value(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<BTreeMap<crate::sheet::cell::Cell, crate::sheet::value::Value>> {
    let v = {
        let n = draw.open();
        let mut xs = BTreeMap::new();
        for _ in 0..n {
            let k = crate::draw::cell(m, draw)?;
            let v = crate::draw::value(m, draw)?;
            xs.insert(k, v);
        }
        draw.close();
        xs
    };
    Ok(v)
}

/// A value of `Map[Block, Set[Cell]]`.
pub fn map_block_set_cell(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<BTreeMap<crate::sheet::cell::Block, BTreeSet<crate::sheet::cell::Cell>>> {
    let v = {
        let n = draw.open();
        let mut xs = BTreeMap::new();
        for _ in 0..n {
            let k = crate::draw::block(m, draw)?;
            let v = crate::draw::set_cell(m, draw)?;
            xs.insert(k, v);
        }
        draw.close();
        xs
    };
    Ok(v)
}

/// A value of `List[Edit]`.
pub fn list_edit(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<Vec<BTreeMap<crate::sheet::cell::Cell, crate::sheet::book::Change>>> {
    Ok(
        if draw.ended() {
            Vec::new()
        } else {
            let n = draw.open();
            let mut xs = Vec::new();
            for _ in 0..n {
                xs.push(crate::draw::edit(m, draw)?);
            }
            draw.close();
            xs
        },
    )
}

/// A value of `Set[Cell]`.
pub fn set_cell(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<BTreeSet<crate::sheet::cell::Cell>> {
    let v = {
        let n = draw.open();
        let mut xs = BTreeSet::new();
        for _ in 0..n {
            xs.insert(crate::draw::cell(m, draw)?);
        }
        draw.close();
        xs
    };
    Ok(v)
}

/// A value of `Move`.
pub fn r#move(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::sheet::book::Move> {
    let v = match if draw.outside() { draw.again(m, |of| &of.r#move)? } else { None } {
        Some(v) => v,
        None => {
            match draw.rng.below(3) {
                0 => {
                    crate::sheet::book::Move::Do {
                        step: crate::draw::edit(m, draw)?,
                    }
                }
                1 => crate::sheet::book::Move::Back,
                _ => crate::sheet::book::Move::Again,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.r#move.push(v.clone());
    });
    Ok(v)
}

/// A value of `List[List[Text]]`.
pub fn list_list_text(m: &mut Machine, draw: &mut Draw<'_>) -> R<Vec<Vec<String>>> {
    let v = {
        let n = draw.open();
        let mut xs = Vec::new();
        for _ in 0..n {
            xs.push(crate::draw::list_text(m, draw)?);
        }
        draw.close();
        xs
    };
    Ok(v)
}

/// A value of `Line`.
pub fn line(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::sheet::cell::Line> {
    let v = match draw.again(m, |of| &of.line)? {
        Some(v) => v,
        None => {
            match draw.rng.below(2) {
                0 => {
                    crate::sheet::cell::Line::Row {
                        row: crate::draw::row_no(m, draw)?,
                    }
                }
                _ => {
                    crate::sheet::cell::Line::Col {
                        col: crate::draw::col_no(m, draw)?,
                    }
                }
            }
        }
    };
    draw.keep(|seen| {
        seen.of.line.push(v.clone());
    });
    Ok(v)
}

/// A value of `List[Text]`.
pub fn list_text(m: &mut Machine, draw: &mut Draw<'_>) -> R<Vec<String>> {
    let v = {
        let n = draw.open();
        let mut xs = Vec::new();
        for _ in 0..n {
            xs.push(crate::draw::text(m, draw)?);
        }
        draw.close();
        xs
    };
    Ok(v)
}

/// A value of `Spot`.
pub fn spot(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::sheet::tests::corner::Spot> {
    let v = match draw.again(m, |of| &of.spot)? {
        Some(mut v) => {
            match draw.other_field(2) {
                Some(0) => {
                    v.row = rt::word::fit::<i64>(crate::draw::range_1_4(m, draw)?)?;
                }
                Some(1) => {
                    v.col = rt::word::fit::<i64>(crate::draw::range_1_3(m, draw)?)?;
                }
                _ => {}
            }
            v
        }
        None => {
            crate::sheet::tests::corner::Spot {
                row: rt::word::fit::<i64>(crate::draw::range_1_4(m, draw)?)?,
                col: rt::word::fit::<i64>(crate::draw::range_1_3(m, draw)?)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.spot.push(v.clone());
    });
    Ok(v)
}

/// A value of `Typed`.
pub fn typed(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::sheet::tests::corner::Typed> {
    let v = match draw.again(m, |of| &of.typed)? {
        Some(v) => v,
        None => {
            match draw.rng.below(7) {
                0 => crate::sheet::tests::corner::Typed::Nothing,
                1 => {
                    crate::sheet::tests::corner::Typed::Small {
                        n: crate::draw::range_minus2_2(m, draw)?,
                    }
                }
                2 => {
                    crate::sheet::tests::corner::Typed::Said {
                        what: crate::draw::range_0_3_open(m, draw)?,
                    }
                }
                3 => {
                    crate::sheet::tests::corner::Typed::One {
                        at: crate::draw::spot(m, draw)?,
                    }
                }
                4 => {
                    crate::sheet::tests::corner::Typed::Pair {
                        op: crate::draw::op(m, draw)?,
                        a: crate::draw::spot(m, draw)?,
                        b: crate::draw::spot(m, draw)?,
                    }
                }
                5 => {
                    crate::sheet::tests::corner::Typed::Fold {
                        f: crate::draw::func(m, draw)?,
                        from: crate::draw::spot(m, draw)?,
                        to: crate::draw::spot(m, draw)?,
                    }
                }
                _ => {
                    crate::sheet::tests::corner::Typed::Choice {
                        of: crate::draw::spot(m, draw)?,
                        yes: crate::draw::spot(m, draw)?,
                        no: crate::draw::spot(m, draw)?,
                    }
                }
            }
        }
    };
    draw.keep(|seen| {
        seen.of.typed.push(v.clone());
    });
    Ok(v)
}

/// A value of `RowNo`.
pub fn row_no(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.row_no)? {
            Some(v) => v,
            None => crate::draw::range_1_10000(m, draw)?,
        };
        if crate::conform::row_no(&v)? {
            draw.keep(|seen| {
                seen.of.row_no.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `RowNo` found in 400 tries"))
}

/// A value of `ColNo`.
pub fn col_no(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.col_no)? {
            Some(v) => v,
            None => crate::draw::range_1_702(m, draw)?,
        };
        if crate::conform::col_no(&v)? {
            draw.keep(|seen| {
                seen.of.col_no.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `ColNo` found in 400 tries"))
}

/// A value of `Set[Spot]`.
pub fn set_spot(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<BTreeSet<crate::sheet::tests::corner::Spot>> {
    let v = {
        let n = draw.open();
        let mut xs = BTreeSet::new();
        for _ in 0..n {
            xs.insert(crate::draw::spot(m, draw)?);
        }
        draw.close();
        xs
    };
    Ok(v)
}

/// A value of `Typing`.
pub fn typing(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::sheet::tests::circles::Typing> {
    let v = match draw.again(m, |of| &of.typing)? {
        Some(mut v) => {
            match draw.other_field(2) {
                Some(0) => v.at = crate::draw::spot(m, draw)?,
                Some(1) => v.what = crate::draw::typed(m, draw)?,
                _ => {}
            }
            v
        }
        None => {
            crate::sheet::tests::circles::Typing {
                at: crate::draw::spot(m, draw)?,
                what: crate::draw::typed(m, draw)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.typing.push(v.clone());
    });
    Ok(v)
}

/// A value of `0..<24`.
pub fn range_0_24_open(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.range_0_24_open)? {
            Some(v) => v,
            None => draw.range(0, 23),
        };
        if crate::conform::range_0_24_open(&v)? {
            draw.keep(|seen| {
                seen.of.range_0_24_open.push(v);
                seen.ints.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `0..<24` found in 400 tries"))
}

/// A value of `Literal`.
pub fn literal(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::sheet::number::Literal> {
    let v = match draw.again(m, |of| &of.literal)? {
        Some(mut v) => {
            match draw.other_field(2) {
                Some(0) => {
                    v.digits = rt::word::fit::<
                        i64,
                    >(
                        crate::draw::range_minus999999999999999999_999999999999999999(
                            m,
                            draw,
                        )?,
                    )?;
                }
                Some(1) => {
                    v.places = rt::word::fit::<i64>(crate::draw::range_0_18(m, draw)?)?;
                }
                _ => {}
            }
            v
        }
        None => {
            crate::sheet::number::Literal {
                digits: rt::word::fit::<
                    i64,
                >(
                    crate::draw::range_minus999999999999999999_999999999999999999(
                        m,
                        draw,
                    )?,
                )?,
                places: rt::word::fit::<i64>(crate::draw::range_0_18(m, draw)?)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.literal.push(v.clone());
    });
    Ok(v)
}

/// A value of `Bool`.
pub fn bool(_m: &mut Machine, draw: &mut Draw<'_>) -> R<bool> {
    Ok(draw.rng.chance(1, 2))
}

/// A value of `Unsigned`.
pub fn unsigned(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::sheet::number::Literal> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.unsigned)? {
            Some(v) => v,
            None => crate::draw::literal_where5(m, draw)?,
        };
        if crate::conform::unsigned(&v)? {
            draw.keep(|seen| {
                seen.of.unsigned.push(v.clone());
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Unsigned` found in 400 tries"))
}

/// A value of `Code`.
pub fn code(_m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::sheet::formula::Code> {
    Ok(
        match draw.rng.below(6) {
            0 => crate::sheet::formula::Code::DivZero,
            1 => crate::sheet::formula::Code::NoValue,
            2 => crate::sheet::formula::Code::NoRef,
            3 => crate::sheet::formula::Code::NoName,
            4 => crate::sheet::formula::Code::NoNumber,
            _ => crate::sheet::formula::Code::NotThere,
        },
    )
}

/// A value of `Ref`.
pub fn r#ref(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::sheet::formula::Ref> {
    let v = match draw.again(m, |of| &of.r#ref)? {
        Some(mut v) => {
            match draw.other_field(4) {
                Some(0) => v.row = rt::word::fit::<i64>(crate::draw::row_no(m, draw)?)?,
                Some(1) => v.col = rt::word::fit::<i64>(crate::draw::col_no(m, draw)?)?,
                Some(2) => v.row_fixed = crate::draw::bool(m, draw)?,
                Some(3) => v.col_fixed = crate::draw::bool(m, draw)?,
                _ => {}
            }
            v
        }
        None => {
            crate::sheet::formula::Ref {
                row: rt::word::fit::<i64>(crate::draw::row_no(m, draw)?)?,
                col: rt::word::fit::<i64>(crate::draw::col_no(m, draw)?)?,
                row_fixed: crate::draw::bool(m, draw)?,
                col_fixed: crate::draw::bool(m, draw)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.r#ref.push(v.clone());
    });
    Ok(v)
}

/// A value of `Area`.
pub fn area(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::sheet::formula::Corners> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.area)? {
            Some(v) => v,
            None => crate::draw::corners_where2(m, draw)?,
        };
        if crate::conform::area(&v)? {
            draw.keep(|seen| {
                seen.of.area.push(v.clone());
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Area` found in 400 tries"))
}

/// A value of `Op`.
pub fn op(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::sheet::formula::Op> {
    let v = match draw.again(m, |of| &of.op)? {
        Some(v) => v,
        None => {
            match draw.rng.below(3) {
                0 => {
                    crate::sheet::formula::Op::Reckon {
                        by: crate::draw::reckoning(m, draw)?,
                    }
                }
                1 => crate::sheet::formula::Op::Join,
                _ => {
                    crate::sheet::formula::Op::Compare {
                        by: crate::draw::comparing(m, draw)?,
                    }
                }
            }
        }
    };
    draw.keep(|seen| {
        seen.of.op.push(v.clone());
    });
    Ok(v)
}

/// A value of `Func`.
pub fn func(_m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::sheet::formula::Func> {
    Ok(
        match draw.rng.below(7) {
            0 => crate::sheet::formula::Func::Sum,
            1 => crate::sheet::formula::Func::Min,
            2 => crate::sheet::formula::Func::Max,
            3 => crate::sheet::formula::Func::Count,
            4 => crate::sheet::formula::Func::Average,
            5 => crate::sheet::formula::Func::Round,
            _ => crate::sheet::formula::Func::If,
        },
    )
}

/// A value of `List[Expr]`.
pub fn list_expr(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<Vec<crate::sheet::formula::Expr>> {
    Ok(
        if draw.ended() {
            Vec::new()
        } else {
            let n = draw.open();
            let mut xs = Vec::new();
            for _ in 0..n {
                xs.push(crate::draw::expr(m, draw)?);
            }
            draw.close();
            xs
        },
    )
}

/// A value of `Stranger`.
pub fn stranger(m: &mut Machine, draw: &mut Draw<'_>) -> R<String> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.stranger)? {
            Some(v) => v,
            None => crate::draw::text_where1(m, draw)?,
        };
        if crate::conform::stranger(&v)? {
            draw.keep(|seen| {
                seen.of.stranger.push(v.clone());
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Stranger` found in 400 tries"))
}

/// A value of `Name`.
pub fn name(m: &mut Machine, draw: &mut Draw<'_>) -> R<String> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.name)? {
            Some(v) => v,
            None => crate::draw::text_where0(m, draw)?,
        };
        if crate::conform::name(&v)? {
            draw.keep(|seen| {
                seen.of.name.push(v.clone());
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Name` found in 400 tries"))
}

/// A value of `1..=5`.
pub fn range_1_5(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.range_1_5)? {
            Some(v) => v,
            None => draw.range(1, 5),
        };
        if crate::conform::range_1_5(&v)? {
            draw.keep(|seen| {
                seen.of.range_1_5.push(v);
                seen.ints.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `1..=5` found in 400 tries"))
}

/// A value of `1..=4`.
pub fn range_1_4(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.range_1_4)? {
            Some(v) => v,
            None => draw.range(1, 4),
        };
        if crate::conform::range_1_4(&v)? {
            draw.keep(|seen| {
                seen.of.range_1_4.push(v);
                seen.ints.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `1..=4` found in 400 tries"))
}

/// A value of `Row`.
pub fn row(m: &mut Machine, draw: &mut Draw<'_>) -> R<Vec<String>> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.row)? {
            Some(v) => v,
            None => crate::draw::list_text_where6(m, draw)?,
        };
        if crate::conform::row(&v)? {
            draw.keep(|seen| {
                seen.of.row.push(v.clone());
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Row` found in 400 tries"))
}

/// A value of `Value`.
pub fn value(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::sheet::value::Value> {
    let v = match draw.again(m, |of| &of.value)? {
        Some(v) => v,
        None => {
            match draw.rng.below(5) {
                0 => crate::sheet::value::Value::Empty,
                1 => {
                    crate::sheet::value::Value::Num {
                        is: crate::draw::number(m, draw)?,
                    }
                }
                2 => {
                    crate::sheet::value::Value::Str {
                        is: crate::draw::text(m, draw)?,
                    }
                }
                3 => {
                    crate::sheet::value::Value::Flag {
                        is: crate::draw::bool(m, draw)?,
                    }
                }
                _ => {
                    crate::sheet::value::Value::Bad {
                        is: crate::draw::trouble(m, draw)?,
                    }
                }
            }
        }
    };
    draw.keep(|seen| {
        seen.of.value.push(v.clone());
    });
    Ok(v)
}

/// A value of `Block`.
pub fn block(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::sheet::cell::Block> {
    let v = match draw.again(m, |of| &of.block)? {
        Some(mut v) => {
            match draw.other_field(4) {
                Some(0) => v.top = rt::word::fit::<i64>(crate::draw::row_no(m, draw)?)?,
                Some(1) => v.left = rt::word::fit::<i64>(crate::draw::col_no(m, draw)?)?,
                Some(2) => {
                    v.bottom = rt::word::fit::<i64>(crate::draw::row_no(m, draw)?)?;
                }
                Some(3) => v.right = rt::word::fit::<i64>(crate::draw::col_no(m, draw)?)?,
                _ => {}
            }
            v
        }
        None => {
            crate::sheet::cell::Block {
                top: rt::word::fit::<i64>(crate::draw::row_no(m, draw)?)?,
                left: rt::word::fit::<i64>(crate::draw::col_no(m, draw)?)?,
                bottom: rt::word::fit::<i64>(crate::draw::row_no(m, draw)?)?,
                right: rt::word::fit::<i64>(crate::draw::col_no(m, draw)?)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.block.push(v.clone());
    });
    Ok(v)
}

/// A value of `Edit`.
pub fn edit(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<BTreeMap<crate::sheet::cell::Cell, crate::sheet::book::Change>> {
    crate::draw::map_cell_change(m, draw)
}

/// A value of `1..=3`.
pub fn range_1_3(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.range_1_3)? {
            Some(v) => v,
            None => draw.range(1, 3),
        };
        if crate::conform::range_1_3(&v)? {
            draw.keep(|seen| {
                seen.of.range_1_3.push(v);
                seen.ints.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `1..=3` found in 400 tries"))
}

/// A value of `-2..=2`.
pub fn range_minus2_2(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.range_minus2_2)? {
            Some(v) => v,
            None => draw.range(-2, 2),
        };
        if crate::conform::range_minus2_2(&v)? {
            draw.keep(|seen| {
                seen.of.range_minus2_2.push(v);
                seen.ints.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `-2..=2` found in 400 tries"))
}

/// A value of `0..<3`.
pub fn range_0_3_open(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.range_0_3_open)? {
            Some(v) => v,
            None => draw.range(0, 2),
        };
        if crate::conform::range_0_3_open(&v)? {
            draw.keep(|seen| {
                seen.of.range_0_3_open.push(v);
                seen.ints.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `0..<3` found in 400 tries"))
}

/// A value of `1..=10000`.
pub fn range_1_10000(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.range_1_10000)? {
            Some(v) => v,
            None => draw.range(1, 10000),
        };
        if crate::conform::range_1_10000(&v)? {
            draw.keep(|seen| {
                seen.of.range_1_10000.push(v);
                seen.ints.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `1..=10000` found in 400 tries"))
}

/// A value of `1..=702`.
pub fn range_1_702(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.range_1_702)? {
            Some(v) => v,
            None => draw.range(1, 702),
        };
        if crate::conform::range_1_702(&v)? {
            draw.keep(|seen| {
                seen.of.range_1_702.push(v);
                seen.ints.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `1..=702` found in 400 tries"))
}

/// A value of `-999999999999999999..=999999999999999999`.
pub fn range_minus999999999999999999_999999999999999999(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw
            .again(m, |of| &of.range_minus999999999999999999_999999999999999999)?
        {
            Some(v) => v,
            None => draw.range(-999999999999999999_i128, 999999999999999999_i128),
        };
        if crate::conform::range_minus999999999999999999_999999999999999999(&v)? {
            draw.keep(|seen| {
                seen.of.range_minus999999999999999999_999999999999999999.push(v);
                seen.ints.push(v);
            });
            return Ok(v);
        }
    }
    Err(
        rt::stop(
            "E-GEN",
            "no value of `-999999999999999999..=999999999999999999` found in 400 tries",
        ),
    )
}

/// A value of `0..=18`.
pub fn range_0_18(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.range_0_18)? {
            Some(v) => v,
            None => draw.range(0, 18),
        };
        if crate::conform::range_0_18(&v)? {
            draw.keep(|seen| {
                seen.of.range_0_18.push(v);
                seen.ints.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `0..=18` found in 400 tries"))
}

/// A value of `Literal where self.digits >= 0`.
pub fn literal_where5(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::sheet::number::Literal> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.literal_where5)? {
            Some(v) => v,
            None => crate::draw::literal(m, draw)?,
        };
        if crate::conform::literal_where5(&v)? {
            draw.keep(|seen| {
                seen.of.literal_where5.push(v.clone());
            });
            return Ok(v);
        }
    }
    Err(
        rt::stop(
            "E-GEN",
            "no value of `Literal where self.digits >= 0` found in 400 tries",
        ),
    )
}

/// A value of `Corners where in_order(self)`.
pub fn corners_where2(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::sheet::formula::Corners> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.corners_where2)? {
            Some(v) => v,
            None => crate::draw::corners(m, draw)?,
        };
        if crate::conform::corners_where2(&v)? {
            draw.keep(|seen| {
                seen.of.corners_where2.push(v.clone());
            });
            return Ok(v);
        }
    }
    Err(
        rt::stop(
            "E-GEN",
            "no value of `Corners where in_order(self)` found in 400 tries",
        ),
    )
}

/// A value of `Reckoning`.
pub fn reckoning(
    _m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::sheet::formula::Reckoning> {
    Ok(
        match draw.rng.below(5) {
            0 => crate::sheet::formula::Reckoning::Power,
            1 => crate::sheet::formula::Reckoning::Times,
            2 => crate::sheet::formula::Reckoning::Over,
            3 => crate::sheet::formula::Reckoning::Plus,
            _ => crate::sheet::formula::Reckoning::Minus,
        },
    )
}

/// A value of `Comparing`.
pub fn comparing(
    _m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::sheet::formula::Comparing> {
    Ok(
        match draw.rng.below(6) {
            0 => crate::sheet::formula::Comparing::Same,
            1 => crate::sheet::formula::Comparing::Differs,
            2 => crate::sheet::formula::Comparing::Less,
            3 => crate::sheet::formula::Comparing::AtMost,
            4 => crate::sheet::formula::Comparing::More,
            _ => crate::sheet::formula::Comparing::AtLeast,
        },
    )
}

/// A value of `Text where is_stranger(self)`.
pub fn text_where1(m: &mut Machine, draw: &mut Draw<'_>) -> R<String> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.text_where1)? {
            Some(v) => v,
            None => crate::draw::text(m, draw)?,
        };
        if crate::conform::text_where1(&v)? {
            draw.keep(|seen| {
                seen.of.text_where1.push(v.clone());
            });
            return Ok(v);
        }
    }
    Err(
        rt::stop(
            "E-GEN",
            "no value of `Text where is_stranger(self)` found in 400 tries",
        ),
    )
}

/// A value of `Text where is_name(self)`.
pub fn text_where0(m: &mut Machine, draw: &mut Draw<'_>) -> R<String> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.text_where0)? {
            Some(v) => v,
            None => crate::draw::text(m, draw)?,
        };
        if crate::conform::text_where0(&v)? {
            draw.keep(|seen| {
                seen.of.text_where0.push(v.clone());
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Text where is_name(self)` found in 400 tries"))
}

/// A value of `List[Text] where self.size >= 1`.
pub fn list_text_where6(m: &mut Machine, draw: &mut Draw<'_>) -> R<Vec<String>> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.list_text_where6)? {
            Some(v) => v,
            None => crate::draw::list_text(m, draw)?,
        };
        if crate::conform::list_text_where6(&v)? {
            draw.keep(|seen| {
                seen.of.list_text_where6.push(v.clone());
            });
            return Ok(v);
        }
    }
    Err(
        rt::stop(
            "E-GEN",
            "no value of `List[Text] where self.size >= 1` found in 400 tries",
        ),
    )
}

/// A value of `Number`.
pub fn number(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::sheet::number::Number> {
    let v = match draw.again(m, |of| &of.number)? {
        Some(mut v) => {
            match draw.other_field(2) {
                Some(0) => v.top = rt::word::fit::<i64>(crate::draw::top(m, draw)?)?,
                Some(1) => v.under = rt::word::fit::<i64>(crate::draw::under(m, draw)?)?,
                _ => {}
            }
            v
        }
        None => {
            crate::sheet::number::Number {
                top: rt::word::fit::<i64>(crate::draw::top(m, draw)?)?,
                under: rt::word::fit::<i64>(crate::draw::under(m, draw)?)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.number.push(v.clone());
    });
    Ok(v)
}

/// A value of `Trouble`.
pub fn trouble(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::sheet::value::Trouble> {
    let v = match draw.again(m, |of| &of.trouble)? {
        Some(v) => v,
        None => {
            match draw.rng.below(3) {
                0 => {
                    crate::sheet::value::Trouble::Known {
                        code: crate::draw::code(m, draw)?,
                    }
                }
                1 => crate::sheet::value::Trouble::Unreadable,
                _ => {
                    crate::sheet::value::Trouble::Circle {
                        through: crate::draw::list_cell(m, draw)?,
                    }
                }
            }
        }
    };
    draw.keep(|seen| {
        seen.of.trouble.push(v.clone());
    });
    Ok(v)
}

/// A value of `Map[Cell, Change]`.
pub fn map_cell_change(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<BTreeMap<crate::sheet::cell::Cell, crate::sheet::book::Change>> {
    Ok(
        if draw.ended() {
            BTreeMap::new()
        } else {
            let n = draw.open();
            let mut xs = BTreeMap::new();
            for _ in 0..n {
                let k = crate::draw::cell(m, draw)?;
                let v = crate::draw::change(m, draw)?;
                xs.insert(k, v);
            }
            draw.close();
            xs
        },
    )
}

/// A value of `Corners`.
pub fn corners(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<crate::sheet::formula::Corners> {
    let v = match draw.again(m, |of| &of.corners)? {
        Some(mut v) => {
            match draw.other_field(2) {
                Some(0) => v.from = crate::draw::r#ref(m, draw)?,
                Some(1) => v.to = crate::draw::r#ref(m, draw)?,
                _ => {}
            }
            v
        }
        None => {
            crate::sheet::formula::Corners {
                from: crate::draw::r#ref(m, draw)?,
                to: crate::draw::r#ref(m, draw)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.corners.push(v.clone());
    });
    Ok(v)
}

/// A value of `Top`.
pub fn top(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.top)? {
            Some(v) => v,
            None => {
                crate::draw::range_minus1000000000000000000_1000000000000000000(m, draw)?
            }
        };
        if crate::conform::top(&v)? {
            draw.keep(|seen| {
                seen.of.top.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Top` found in 400 tries"))
}

/// A value of `Under`.
pub fn under(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.under)? {
            Some(v) => v,
            None => crate::draw::range_1_1000000000000000000(m, draw)?,
        };
        if crate::conform::under(&v)? {
            draw.keep(|seen| {
                seen.of.under.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `Under` found in 400 tries"))
}

/// A value of `List[Cell]`.
pub fn list_cell(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<Vec<crate::sheet::cell::Cell>> {
    let v = {
        let n = draw.open();
        let mut xs = Vec::new();
        for _ in 0..n {
            xs.push(crate::draw::cell(m, draw)?);
        }
        draw.close();
        xs
    };
    Ok(v)
}

/// A value of `Change`.
pub fn change(m: &mut Machine, draw: &mut Draw<'_>) -> R<crate::sheet::book::Change> {
    let v = match if draw.outside() { draw.again(m, |of| &of.change)? } else { None } {
        Some(mut v) => {
            match draw.other_field(2) {
                Some(0) => v.was = crate::draw::option_content(m, draw)?,
                Some(1) => v.now = crate::draw::option_content(m, draw)?,
                _ => {}
            }
            v
        }
        None => {
            crate::sheet::book::Change {
                was: crate::draw::option_content(m, draw)?,
                now: crate::draw::option_content(m, draw)?,
            }
        }
    };
    draw.keep(|seen| {
        seen.of.change.push(v.clone());
    });
    Ok(v)
}

/// A value of `-1000000000000000000..=1000000000000000000`.
pub fn range_minus1000000000000000000_1000000000000000000(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw
            .again(m, |of| &of.range_minus1000000000000000000_1000000000000000000)?
        {
            Some(v) => v,
            None => draw.range(-1000000000000000000_i128, 1000000000000000000_i128),
        };
        if crate::conform::range_minus1000000000000000000_1000000000000000000(&v)? {
            draw.keep(|seen| {
                seen.of.range_minus1000000000000000000_1000000000000000000.push(v);
                seen.ints.push(v);
            });
            return Ok(v);
        }
    }
    Err(
        rt::stop(
            "E-GEN",
            "no value of `-1000000000000000000..=1000000000000000000` found in 400 tries",
        ),
    )
}

/// A value of `1..=1000000000000000000`.
pub fn range_1_1000000000000000000(m: &mut Machine, draw: &mut Draw<'_>) -> R<Int> {
    for _ in 0..rt::draw::TRIES {
        let v = match draw.again(m, |of| &of.range_1_1000000000000000000)? {
            Some(v) => v,
            None => draw.range(1, 1000000000000000000_i128),
        };
        if crate::conform::range_1_1000000000000000000(&v)? {
            draw.keep(|seen| {
                seen.of.range_1_1000000000000000000.push(v);
                seen.ints.push(v);
            });
            return Ok(v);
        }
    }
    Err(rt::stop("E-GEN", "no value of `1..=1000000000000000000` found in 400 tries"))
}

/// A value of `Option[Content]`.
pub fn option_content(
    m: &mut Machine,
    draw: &mut Draw<'_>,
) -> R<Opt<crate::sheet::content::Content>> {
    Ok(
        if draw.ended() || draw.rng.chance(1, 3) {
            Opt::None
        } else {
            Opt::Some(crate::draw::content(m, draw)?)
        },
    )
}

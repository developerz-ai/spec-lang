//! Module `sheet.shift`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Show};

/// Sum `sheet.shift.Shift`, `sheet/shift.slg:13`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Shift {
    Open { line: crate::sheet::cell::Line },
    Close { line: crate::sheet::cell::Line },
}

impl Show for Shift {
    fn show(&self) -> String {
        match self {
            Shift::Open { line } => rt::show::record("Open", &[("line", line.show())]),
            Shift::Close { line } => rt::show::record("Close", &[("line", line.show())]),
        }
    }
}

/// where line `n` is after the change; the line that went is nowhere
///
/// Fn `sheet.shift.moved`, `sheet/shift.slg:15`.
pub fn moved(n: Int, at: Int, opens: bool) -> R<Opt<Int>> {
    Ok(
        if n < at {
            Opt::Some(n)
        } else {
            if opens {
                Opt::Some(rt::int::add(n, 1)?)
            } else {
                if n == at { Opt::None } else { Opt::Some(rt::int::sub(n, 1)?) }
            }
        },
    )
}

/// where the lines `from` to `to` are after the change: a block grows and shrinks with what is between its ends, and is gone when nothing of it is left
///
/// Fn `sheet.shift.stretched`, `sheet/shift.slg:26`.
pub fn stretched(from: Int, to: Int, at: Int, opens: bool) -> R<Opt<(Int, Int)>> {
    if opens {
        return Ok(
            Opt::Some((
                if from >= at { rt::int::add(from, 1)? } else { from },
                if to >= at { rt::int::add(to, 1)? } else { to },
            )),
        );
    }
    let first: Int = if from > at { from - 1 } else { from };
    let last: Int = if to >= at { rt::int::sub(to, 1)? } else { to };
    Ok(if first > last { Opt::None } else { Opt::Some((first, last)) })
}

/// Fn `sheet.shift.cell_after`, `sheet/shift.slg:45`.
pub fn cell_after(
    at: &crate::sheet::cell::Cell,
    how: &Shift,
) -> R<Opt<crate::sheet::cell::Cell>> {
    Ok(
        if let Shift::Open { line: tmp1, .. } = how
            && let crate::sheet::cell::Line::Row { row: n, .. } = tmp1
        {
            with_row(at, &moved(Int::from(at.row), *n, true)?)?
        } else if let Shift::Close { line: tmp3, .. } = how
            && let crate::sheet::cell::Line::Row { row: n, .. } = tmp3
        {
            with_row(at, &moved(Int::from(at.row), *n, false)?)?
        } else if let Shift::Open { line: tmp5, .. } = how
            && let crate::sheet::cell::Line::Col { col: n, .. } = tmp5
        {
            with_col(at, &moved(Int::from(at.col), *n, true)?)?
        } else if let Shift::Close { line: tmp7, .. } = how
            && let crate::sheet::cell::Line::Col { col: n, .. } = tmp7
        {
            with_col(at, &moved(Int::from(at.col), *n, false)?)?
        } else {
            return Err(rt::stop("E-RUNTIME", "no arm matches"))
        },
    )
}

/// Fn `sheet.shift.with_row`, `sheet/shift.slg:52`.
pub fn with_row(
    at: &crate::sheet::cell::Cell,
    row: &Opt<Int>,
) -> R<Opt<crate::sheet::cell::Cell>> {
    Ok(
        match row {
            Opt::Some(n) => {
                let mut tmp2 = at.to_owned();
                let tmp3 = *n;
                rt::claim(crate::conform::row_no(&tmp3)?, "field `row`")?;
                tmp2.row = rt::word::fit::<i64>(tmp3)?;
                Opt::Some(tmp2)
            }
            Opt::None => Opt::None,
        },
    )
}

/// Fn `sheet.shift.with_col`, `sheet/shift.slg:57`.
pub fn with_col(
    at: &crate::sheet::cell::Cell,
    col: &Opt<Int>,
) -> R<Opt<crate::sheet::cell::Cell>> {
    Ok(
        match col {
            Opt::Some(n) => {
                let mut tmp2 = at.to_owned();
                let tmp3 = *n;
                rt::claim(crate::conform::col_no(&tmp3)?, "field `col`")?;
                tmp2.col = rt::word::fit::<i64>(tmp3)?;
                Opt::Some(tmp2)
            }
            Opt::None => Opt::None,
        },
    )
}

/// Fn `sheet.shift.ref_after`, `sheet/shift.slg:62`.
pub fn ref_after(
    r: &crate::sheet::formula::Ref,
    how: &Shift,
) -> R<crate::sheet::formula::Expr> {
    let tmp1 = cell_after(&crate::sheet::formula::cell_of(r)?, how)?;
    Ok(
        match &tmp1 {
            Opt::Some(to) => {
                let mut tmp3 = r.to_owned();
                let tmp4 = Int::from(to.row);
                rt::claim(crate::conform::row_no(&tmp4)?, "field `row`")?;
                tmp3.row = rt::word::fit::<i64>(tmp4)?;
                let tmp5 = Int::from(to.col);
                rt::claim(crate::conform::col_no(&tmp5)?, "field `col`")?;
                tmp3.col = rt::word::fit::<i64>(tmp5)?;
                crate::sheet::formula::Expr::At {
                    cell: tmp3,
                }
            }
            Opt::None => {
                crate::sheet::formula::Expr::Fault {
                    code: crate::sheet::formula::Code::NoRef,
                }
            }
        },
    )
}

/// Fn `sheet.shift.area_after`, `sheet/shift.slg:67`.
pub fn area_after(
    a: &crate::sheet::formula::Corners,
    how: &Shift,
) -> R<crate::sheet::formula::Expr> {
    rt::claim(crate::conform::area(a)?, "argument `a` of sheet.shift.area_after")?;
    Ok(
        if let Shift::Open { line: tmp1, .. } = how
            && let crate::sheet::cell::Line::Row { row: n, .. } = tmp1
        {
            with_rows(
                a,
                &stretched(Int::from(a.from.row), Int::from(a.to.row), *n, true)?,
            )?
        } else if let Shift::Close { line: tmp3, .. } = how
            && let crate::sheet::cell::Line::Row { row: n, .. } = tmp3
        {
            with_rows(
                a,
                &stretched(Int::from(a.from.row), Int::from(a.to.row), *n, false)?,
            )?
        } else if let Shift::Open { line: tmp5, .. } = how
            && let crate::sheet::cell::Line::Col { col: n, .. } = tmp5
        {
            with_cols(
                a,
                &stretched(Int::from(a.from.col), Int::from(a.to.col), *n, true)?,
            )?
        } else if let Shift::Close { line: tmp7, .. } = how
            && let crate::sheet::cell::Line::Col { col: n, .. } = tmp7
        {
            with_cols(
                a,
                &stretched(Int::from(a.from.col), Int::from(a.to.col), *n, false)?,
            )?
        } else {
            return Err(rt::stop("E-RUNTIME", "no arm matches"))
        },
    )
}

/// Fn `sheet.shift.with_rows`, `sheet/shift.slg:74`.
pub fn with_rows(
    a: &crate::sheet::formula::Corners,
    rows: &Opt<(Int, Int)>,
) -> R<crate::sheet::formula::Expr> {
    Ok(
        match rows {
            Opt::Some(tmp1) => {
                let from = &tmp1.0;
                let to = &tmp1.1;
                let mut tmp4 = a.from.clone();
                let tmp5 = *from;
                rt::claim(crate::conform::row_no(&tmp5)?, "field `row`")?;
                tmp4.row = rt::word::fit::<i64>(tmp5)?;
                let tmp8 = tmp4;
                let mut tmp6 = a.to.clone();
                let tmp7 = *to;
                rt::claim(crate::conform::row_no(&tmp7)?, "field `row`")?;
                tmp6.row = rt::word::fit::<i64>(tmp7)?;
                crate::sheet::formula::Expr::new_many(crate::sheet::formula::Corners {
                    from: tmp8,
                    to: tmp6,
                })?
            }
            Opt::None => {
                crate::sheet::formula::Expr::Fault {
                    code: crate::sheet::formula::Code::NoRef,
                }
            }
        },
    )
}

/// Fn `sheet.shift.with_cols`, `sheet/shift.slg:79`.
pub fn with_cols(
    a: &crate::sheet::formula::Corners,
    cols: &Opt<(Int, Int)>,
) -> R<crate::sheet::formula::Expr> {
    Ok(
        match cols {
            Opt::Some(tmp1) => {
                let from = &tmp1.0;
                let to = &tmp1.1;
                let mut tmp4 = a.from.clone();
                let tmp5 = *from;
                rt::claim(crate::conform::col_no(&tmp5)?, "field `col`")?;
                tmp4.col = rt::word::fit::<i64>(tmp5)?;
                let tmp8 = tmp4;
                let mut tmp6 = a.to.clone();
                let tmp7 = *to;
                rt::claim(crate::conform::col_no(&tmp7)?, "field `col`")?;
                tmp6.col = rt::word::fit::<i64>(tmp7)?;
                crate::sheet::formula::Expr::new_many(crate::sheet::formula::Corners {
                    from: tmp8,
                    to: tmp6,
                })?
            }
            Opt::None => {
                crate::sheet::formula::Expr::Fault {
                    code: crate::sheet::formula::Code::NoRef,
                }
            }
        },
    )
}

/// a reference to a cell that is gone says `#REF!` from then on, `$` or not, and so does a block of which nothing is left
///
/// Fn `sheet.shift.after`, `sheet/shift.slg:84`.
pub fn after(
    e: &crate::sheet::formula::Expr,
    how: &Shift,
) -> R<crate::sheet::formula::Expr> {
    let _nested = rt::budget::nested()?;
    Ok(
        match e {
            crate::sheet::formula::Expr::At { cell: r, .. } => ref_after(r, how)?,
            crate::sheet::formula::Expr::Many { area: a, .. } => area_after(a, how)?,
            crate::sheet::formula::Expr::Negated { of: tmp3, .. } => {
                let x = &**tmp3;
                crate::sheet::formula::Expr::Negated {
                    of: Box::new(after(x, how)?),
                }
            }
            crate::sheet::formula::Expr::Percent { of: tmp4, .. } => {
                let x = &**tmp4;
                crate::sheet::formula::Expr::Percent {
                    of: Box::new(after(x, how)?),
                }
            }
            crate::sheet::formula::Expr::Two { op, left: tmp6, right: tmp7, .. } => {
                let a = &**tmp6;
                let b = &**tmp7;
                crate::sheet::formula::Expr::Two {
                    op: op.to_owned(),
                    left: Box::new(after(a, how)?),
                    right: Box::new(after(b, how)?),
                }
            }
            crate::sheet::formula::Expr::Call { func: f, args, .. } => {
                crate::sheet::formula::Expr::Call {
                    func: f.to_owned(),
                    args: rt::list::map(
                        args,
                        |
                            it: &crate::sheet::formula::Expr,
                        | -> R<crate::sheet::formula::Expr> { after(it, how) },
                    )?,
                }
            }
            crate::sheet::formula::Expr::Unknown { name, args, .. } => {
                crate::sheet::formula::Expr::new_unknown(
                    name.to_owned(),
                    rt::list::map(
                        args,
                        |
                            it: &crate::sheet::formula::Expr,
                        | -> R<crate::sheet::formula::Expr> { after(it, how) },
                    )?,
                )?
            }
            crate::sheet::formula::Expr::Amount { .. } => e.to_owned(),
            crate::sheet::formula::Expr::Quote { .. } => e.to_owned(),
            crate::sheet::formula::Expr::Truth { .. } => e.to_owned(),
            crate::sheet::formula::Expr::Fault { .. } => e.to_owned(),
            crate::sheet::formula::Expr::Named { .. } => e.to_owned(),
        },
    )
}

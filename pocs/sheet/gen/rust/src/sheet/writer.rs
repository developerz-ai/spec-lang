//! Module `sheet.writer`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, R, Show};

/// Constant `sheet.writer.leaf_strength`, `sheet/writer.slg:13`.
pub const LEAF_STRENGTH: Int = 8;

/// Fn `sheet.writer.strength`, `sheet/writer.slg:15`.
pub fn strength(e: &crate::sheet::formula::Expr) -> R<Int> {
    Ok(
        match e {
            crate::sheet::formula::Expr::Two { op, .. } => {
                crate::sheet::formula::strength(op)?
            }
            crate::sheet::formula::Expr::Percent { .. } => {
                crate::sheet::formula::PERCENT_STRENGTH
            }
            crate::sheet::formula::Expr::Negated { .. } => {
                crate::sheet::formula::NEGATION_STRENGTH
            }
            crate::sheet::formula::Expr::Amount { .. } => LEAF_STRENGTH,
            crate::sheet::formula::Expr::Quote { .. } => LEAF_STRENGTH,
            crate::sheet::formula::Expr::Truth { .. } => LEAF_STRENGTH,
            crate::sheet::formula::Expr::Fault { .. } => LEAF_STRENGTH,
            crate::sheet::formula::Expr::At { .. } => LEAF_STRENGTH,
            crate::sheet::formula::Expr::Many { .. } => LEAF_STRENGTH,
            crate::sheet::formula::Expr::Call { .. } => LEAF_STRENGTH,
            crate::sheet::formula::Expr::Unknown { .. } => LEAF_STRENGTH,
            crate::sheet::formula::Expr::Named { .. } => LEAF_STRENGTH,
        },
    )
}

/// Fn `sheet.writer.ref_text`, `sheet/writer.slg:30`.
pub fn ref_text(r: &crate::sheet::formula::Ref) -> R<String> {
    let col: String = if r.col_fixed { String::from("$") } else { String::from("") };
    let row: String = if r.row_fixed { String::from("$") } else { String::from("") };
    Ok(
        format!(
            "{}{}{}{}",
            col,
            crate::sheet::cell::letters(Int::from(r.col))?,
            row,
            Int::from(r.row).show(),
        ),
    )
}

/// a quote mark inside a text is written twice
///
/// Fn `sheet.writer.quoted`, `sheet/writer.slg:37`.
pub fn quoted(t: &str) -> R<String> {
    let doubled: String = rt::text::replace(t, "\"", "\"\"")?;
    Ok(format!("\"{}\"", doubled))
}

/// Fn `sheet.writer.area_text`, `sheet/writer.slg:43`.
pub fn area_text(a: &crate::sheet::formula::Corners) -> R<String> {
    rt::claim(crate::conform::area(a)?, "argument `a` of sheet.writer.area_text")?;
    Ok(format!("{}:{}", ref_text(&a.from)?, ref_text(&a.to)?))
}

/// Fn `sheet.writer.call_text`, `sheet/writer.slg:45`.
pub fn call_text(name: &str, args: &[crate::sheet::formula::Expr]) -> R<String> {
    let _nested = rt::budget::nested()?;
    let inside: String = rt::list::map(
            args,
            |it: &crate::sheet::formula::Expr| -> R<String> { text(it) },
        )?
        .join(",");
    Ok(format!("{}({})", name, inside))
}

/// parentheses only where the text would be read as another formula without them
///
/// Fn `sheet.writer.within`, `sheet/writer.slg:50`.
pub fn within(e: &crate::sheet::formula::Expr, least: Int) -> R<String> {
    let _nested = rt::budget::nested()?;
    Ok(if strength(e)? < least { format!("({})", text(e)?) } else { text(e)? })
}

/// Fn `sheet.writer.text`, `sheet/writer.slg:53`.
pub fn text(e: &crate::sheet::formula::Expr) -> R<String> {
    let _nested = rt::budget::nested()?;
    Ok(
        match e {
            crate::sheet::formula::Expr::Amount { is: n, .. } => {
                crate::sheet::number::spelled(n)?
            }
            crate::sheet::formula::Expr::Quote { text: t, .. } => quoted(t)?,
            crate::sheet::formula::Expr::Truth { on, .. } => {
                if *on { String::from("TRUE") } else { String::from("FALSE") }
            }
            crate::sheet::formula::Expr::Fault { code, .. } => {
                crate::sheet::formula::code_text(code)?
            }
            crate::sheet::formula::Expr::At { cell: r, .. } => ref_text(r)?,
            crate::sheet::formula::Expr::Many { area: a, .. } => area_text(a)?,
            crate::sheet::formula::Expr::Negated { of: tmp7, .. } => {
                let x = &**tmp7;
                format!("-{}", within(x, crate::sheet::formula::NEGATION_STRENGTH)?)
            }
            crate::sheet::formula::Expr::Percent { of: tmp8, .. } => {
                let x = &**tmp8;
                format!("{}%", within(x, crate::sheet::formula::PERCENT_STRENGTH)?)
            }
            crate::sheet::formula::Expr::Two { op, left: tmp10, right: tmp11, .. } => {
                let a = &**tmp10;
                let b = &**tmp11;
                {
                    let mine: Int = crate::sheet::formula::strength(op)?;
                    format!(
                        "{}{}{}",
                        within(a, mine)?,
                        crate::sheet::formula::sign(op)?,
                        within(b, rt::int::add(mine, 1)?)?,
                    )
                }
            }
            crate::sheet::formula::Expr::Call { func: f, args, .. } => {
                call_text(&crate::sheet::formula::func_text(f)?, args)?
            }
            crate::sheet::formula::Expr::Unknown { name, args, .. } => {
                call_text(name, args)?
            }
            crate::sheet::formula::Expr::Named { name, .. } => name.to_owned(),
        },
    )
}

//! Module `sheet.tests.corner`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, R, Show};
use crate::machine::Machine;

/// Record `sheet.tests.corner.Spot`, `sheet/tests/corner.slg:13`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Spot {
    pub row: i64,
    pub col: i64,
}

impl Show for Spot {
    fn show(&self) -> String {
        rt::show::record(
            "Spot",
            &[("row", Int::from(self.row).show()), ("col", Int::from(self.col).show())],
        )
    }
}

impl Spot {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(row: Int, col: Int) -> R<Self> {
        rt::claim(crate::conform::range_1_4(&row)?, "field `row`")?;
        rt::claim(crate::conform::range_1_3(&col)?, "field `col`")?;
        Ok(Spot {
            row: rt::word::fit::<i64>(row)?,
            col: rt::word::fit::<i64>(col)?,
        })
    }
}

/// Sum `sheet.tests.corner.Typed`, `sheet/tests/corner.slg:15`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Typed {
    Nothing,
    Small { n: Int },
    Said { what: Int },
    One { at: Spot },
    Pair { op: crate::sheet::formula::Op, a: Spot, b: Spot },
    Fold { f: crate::sheet::formula::Func, from: Spot, to: Spot },
    Choice { of: Spot, yes: Spot, no: Spot },
}

impl Show for Typed {
    fn show(&self) -> String {
        match self {
            Typed::Nothing => "Nothing".to_string(),
            Typed::Small { n } => rt::show::record("Small", &[("n", n.show())]),
            Typed::Said { what } => rt::show::record("Said", &[("what", what.show())]),
            Typed::One { at } => rt::show::record("One", &[("at", at.show())]),
            Typed::Pair { op, a, b } => {
                rt::show::record(
                    "Pair",
                    &[("op", op.show()), ("a", a.show()), ("b", b.show())],
                )
            }
            Typed::Fold { f, from, to } => {
                rt::show::record(
                    "Fold",
                    &[("f", f.show()), ("from", from.show()), ("to", to.show())],
                )
            }
            Typed::Choice { of, yes, no } => {
                rt::show::record(
                    "Choice",
                    &[("of", of.show()), ("yes", yes.show()), ("no", no.show())],
                )
            }
        }
    }
}

impl Typed {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new_small(n: Int) -> R<Self> {
        rt::claim(crate::conform::range_minus2_2(&n)?, "field `n`")?;
        Ok(Typed::Small { n })
    }
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new_said(what: Int) -> R<Self> {
        rt::claim(crate::conform::range_0_3_open(&what)?, "field `what`")?;
        Ok(Typed::Said { what })
    }
}

/// Sum `sheet.tests.corner.Near`, `sheet/tests/corner.slg:43`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Near {
    Down { row: Int },
    Across { col: Int },
}

impl Show for Near {
    fn show(&self) -> String {
        match self {
            Near::Down { row } => rt::show::record("Down", &[("row", row.show())]),
            Near::Across { col } => rt::show::record("Across", &[("col", col.show())]),
        }
    }
}

impl Near {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new_down(row: Int) -> R<Self> {
        rt::claim(crate::conform::range_1_5(&row)?, "field `row`")?;
        Ok(Near::Down { row })
    }
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new_across(col: Int) -> R<Self> {
        rt::claim(crate::conform::range_1_4(&col)?, "field `col`")?;
        Ok(Near::Across { col })
    }
}

/// Fn `sheet.tests.corner.at`, `sheet/tests/corner.slg:24`.
pub fn at(s: &Spot) -> R<crate::sheet::cell::Cell> {
    crate::sheet::cell::Cell::new(Int::from(s.row), Int::from(s.col))
}

/// Fn `sheet.tests.corner.name`, `sheet/tests/corner.slg:26`.
pub fn name(s: &Spot) -> R<String> {
    crate::sheet::cell::name(&at(s)?)
}

/// Fn `sheet.tests.corner.typed`, `sheet/tests/corner.slg:28`.
pub fn typed(what: &Typed) -> R<String> {
    Ok(
        match what {
            Typed::Nothing => String::from(""),
            Typed::Small { n, .. } => n.show(),
            Typed::Said { what: i, .. } => {
                rt::list::at(
                        &[String::from("yes"), String::from("TRUE"), String::from("'3")],
                        *i,
                    )?
                    .to_owned()
            }
            Typed::One { at: s, .. } => format!("={}", name(s)?),
            Typed::Pair { op, a, b, .. } => {
                format!("={}{}{}", name(a)?, crate::sheet::formula::sign(op)?, name(b)?)
            }
            Typed::Fold { f, from, to, .. } => {
                format!(
                    "={}({}:{})",
                    crate::sheet::formula::func_text(f)?,
                    name(from)?,
                    name(to)?,
                )
            }
            Typed::Choice { of, yes, no, .. } => {
                format!("=IF({},{},{})", name(of)?, name(yes)?, name(no)?)
            }
        },
    )
}

/// Fn `sheet.tests.corner.line`, `sheet/tests/corner.slg:45`.
pub fn line(n: &Near) -> R<crate::sheet::cell::Line> {
    Ok(
        match n {
            Near::Down { row, .. } => crate::sheet::cell::Line::new_row(*row)?,
            Near::Across { col, .. } => crate::sheet::cell::Line::new_col(*col)?,
        },
    )
}

/// something is typed into a cell of the corner
///
/// Rule `sheet.tests.corner.play`, `sheet/tests/corner.slg:50`.
///
/// One atomic step: nothing can end it after its first write.
pub fn play(m: &mut Machine, spot: &Spot, what: &Typed) -> R<()> {
    crate::sheet::book::put(m, &at(spot)?, &typed(what)?)?;
    Ok(())
}

/// an empty line comes into the corner, or before what follows it
///
/// Rule `sheet.tests.corner.insert`, `sheet/tests/corner.slg:59`.
///
/// One atomic step: nothing can end it after its first write.
pub fn insert(m: &mut Machine, near: &Near) -> R<()> {
    crate::sheet::book::insert(m, &line(near)?)?;
    Ok(())
}

/// a line of the corner goes, or the one after it
///
/// Rule `sheet.tests.corner.delete`, `sheet/tests/corner.slg:68`.
///
/// One atomic step: nothing can end it after its first write.
pub fn delete(m: &mut Machine, near: &Near) -> R<()> {
    crate::sheet::book::delete(m, &line(near)?)?;
    Ok(())
}

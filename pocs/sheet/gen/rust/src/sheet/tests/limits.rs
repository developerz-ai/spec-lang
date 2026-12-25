//! Module `sheet.tests.limits`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Range};
use crate::machine::Machine;

/// a file with one row or one column too many is refused as a whole, and what was there stays
///
/// Test `sheet.tests.limits.a_file_that_is_too_large`, `sheet/tests/limits.slg:12`.
pub fn a_file_that_is_too_large(m: &mut Machine) -> R<()> {
    let row: Vec<String> = Vec::<String>::new();
    crate::sheet::book::open(
        m,
        &rt::list::map(
            &(Range {
                lo: 1,
                hi: crate::sheet::cell::LAST_ROW,
                inclusive: true,
            })
                .list()?,
            |_: &Int| -> R<Vec<String>> { Ok(row.clone()) },
        )?,
    )?;
    crate::sheet::book::open(
        m,
        &[
            rt::list::map(
                &(Range {
                    lo: 1,
                    hi: crate::sheet::cell::LAST_COL,
                    inclusive: true,
                })
                    .list()?,
                |_: &Int| -> R<String> { Ok(String::from("")) },
            )?,
        ],
    )?;
    crate::sheet::book::put(m, &crate::sheet::cell::Cell::new(1, 1)?, "7")?;
    let tmp1 = rt::settle(
        rt::catch(|| crate::sheet::book::open(
            m,
            &rt::list::map(
                &(Range {
                    lo: 1,
                    hi: crate::sheet::cell::LAST_ROW + 1,
                    inclusive: true,
                })
                    .list()?,
                |_: &Int| -> R<Vec<String>> { Ok(row.clone()) },
            )?,
        )),
    )?;
    rt::expect_fail(tmp1, "TooLarge", vec![])?;
    let tmp2 = rt::settle(
        rt::catch(|| crate::sheet::book::open(
            m,
            &[
                rt::list::map(
                    &(Range {
                        lo: 1,
                        hi: crate::sheet::cell::LAST_COL + 1,
                        inclusive: true,
                    })
                        .list()?,
                    |_: &Int| -> R<String> { Ok(String::from("")) },
                )?,
            ],
        )),
    )?;
    rt::expect_fail(tmp2, "TooLarge", vec![])?;
    rt::assert(
        crate::sheet::book::shown(m, &crate::sheet::cell::Cell::new(1, 1)?)? == "7",
    )?;
    Ok(())
}

/// a line comes as long as no formula reads the last one: that one would fall off the sheet, and the formula would read another cell
///
/// Test `sheet.tests.limits.nothing_that_is_read_falls_off`, `sheet/tests/limits.slg:23`.
pub fn nothing_that_is_read_falls_off(m: &mut Machine) -> R<()> {
    crate::sheet::book::put(m, &crate::sheet::cell::Cell::new(1, 1)?, "=ZY9999")?;
    crate::sheet::book::insert(m, &crate::sheet::cell::Line::new_row(2)?)?;
    let tmp1 = rt::settle(
        rt::catch(|| crate::sheet::book::insert(
            m,
            &crate::sheet::cell::Line::new_row(2)?,
        )),
    )?;
    rt::expect_fail(tmp1, "NoRoom", vec![])?;
    crate::sheet::book::insert(m, &crate::sheet::cell::Line::new_col(2)?)?;
    let tmp2 = rt::settle(
        rt::catch(|| crate::sheet::book::insert(
            m,
            &crate::sheet::cell::Line::new_col(2)?,
        )),
    )?;
    rt::expect_fail(tmp2, "NoRoom", vec![])?;
    rt::assert(
        crate::sheet::book::entry(m, &crate::sheet::cell::Cell::new(1, 1)?)?
            == "=ZZ10000",
    )?;
    Ok(())
}

/// a thousand characters are a formula, and one more is kept as it was typed
///
/// Test `sheet.tests.limits.the_longest_formula`, `sheet/tests/limits.slg:33`.
pub fn the_longest_formula(_m: &mut Machine) -> R<()> {
    let long: String = rt::list::map(
            &(Range {
                lo: 1,
                hi: 997,
                inclusive: true,
            })
                .list()?,
            |_: &Int| -> R<String> { Ok(String::from("a")) },
        )?
        .join("");
    rt::assert(
        crate::sheet::content::read(&format!("=\"{}\"", long))?
            == Opt::Some(crate::sheet::content::Content::Formula {
                is: crate::sheet::formula::Expr::Quote {
                    text: long.clone(),
                },
            }),
    )?;
    rt::assert(
        crate::sheet::content::read(&format!("=\"{}b\"", long))?
            == Opt::Some(crate::sheet::content::Content::Unread {
                typed: format!("=\"{}b\"", long),
            }),
    )?;
    Ok(())
}

/// Test `sheet.tests.limits.the_longest_name`, `sheet/tests/limits.slg:40`.
pub fn the_longest_name(_m: &mut Machine) -> R<()> {
    let name: String = rt::list::map(
            &(Range {
                lo: 1,
                hi: 100,
                inclusive: true,
            })
                .list()?,
            |_: &Int| -> R<String> { Ok(String::from("a")) },
        )?
        .join("");
    rt::assert(
        crate::sheet::formula::is_name(&name)?
            && (!crate::sheet::formula::is_name(&format!("{}a", name))?),
    )?;
    Ok(())
}

/// Test `sheet.tests.limits.nothing_asked_is_nothing_answered`, `sheet/tests/limits.slg:45`.
pub fn nothing_asked_is_nothing_answered(m: &mut Machine) -> R<()> {
    rt::assert(crate::sheet::book::asked(m, "")?.is_empty())?;
    Ok(())
}

/// one cell in the far corner is a table of ten thousand rows, and whoever saves it does not wait for the seven million cells between
///
/// Test `sheet.tests.limits.the_far_corner_is_a_table`, `sheet/tests/limits.slg:49`.
pub fn the_far_corner_is_a_table(m: &mut Machine) -> R<()> {
    crate::sheet::book::put(
        m,
        &crate::sheet::cell::Cell::new(
            crate::sheet::cell::LAST_ROW,
            crate::sheet::cell::LAST_COL,
        )?,
        "=1+1",
    )?;
    let shown: Vec<Vec<String>> = crate::sheet::book::table(m, false)?;
    rt::assert(
        rt::int::count(shown.len()) == crate::sheet::cell::LAST_ROW
            && *rt::list::first(&shown)? == Vec::<String>::new(),
    )?;
    rt::assert(
        rt::int::count(rt::list::last(&shown)?.len()) == crate::sheet::cell::LAST_COL
            && rt::list::last(rt::list::last(&shown)?)? == "2",
    )?;
    Ok(())
}

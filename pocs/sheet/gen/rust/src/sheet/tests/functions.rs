//! Module `sheet.tests.functions`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, R};
use crate::machine::Machine;
use std::collections::BTreeMap;

/// Constant `sheet.tests.functions.one_of_each_strength`, `sheet/tests/functions.slg:132`.
pub fn one_of_each_strength() -> R<&'static Vec<crate::sheet::formula::Op>> {
    static KEPT: std::sync::OnceLock<Vec<crate::sheet::formula::Op>> = std::sync::OnceLock::new();
    rt::memo::once(
        &KEPT,
        || {
            Ok(
                vec![
                    crate::sheet::formula::Op::Reckon {
                        by: crate::sheet::formula::Reckoning::Power,
                    },
                    crate::sheet::formula::Op::Reckon {
                        by: crate::sheet::formula::Reckoning::Times,
                    },
                    crate::sheet::formula::Op::Reckon {
                        by: crate::sheet::formula::Reckoning::Minus,
                    },
                    crate::sheet::formula::Op::Join,
                    crate::sheet::formula::Op::Compare {
                        by: crate::sheet::formula::Comparing::Same,
                    },
                ],
            )
        },
    )
}

/// a sign that binds tighter goes first, and of two alike the left one
///
/// Test `sheet.tests.functions.what_goes_first`, `sheet/tests/functions.slg:23`.
pub fn what_goes_first(m: &mut Machine, typed: String) -> R<String> {
    rt::digest::value("typed", &typed);
    crate::sheet::book::asked(m, &typed)
}

/// without a cell, or with one that is empty
///
/// Test `sheet.tests.functions.what_a_formula_is_worth`, `sheet/tests/functions.slg:43`.
pub fn what_a_formula_is_worth(m: &mut Machine, typed: String) -> R<String> {
    rt::digest::value("typed", &typed);
    crate::sheet::book::asked(m, &typed)
}

/// beside a row with 3, a heading, nothing, -4, TRUE and an error in it: of cells a function takes the numbers, and a sign takes what reads as one
///
/// Test `sheet.tests.functions.what_cells_are_worth`, `sheet/tests/functions.slg:114`.
pub fn what_cells_are_worth(m: &mut Machine, typed: String) -> R<String> {
    rt::digest::value("typed", &typed);
    crate::sheet::book::open(
        m,
        &[
            vec![
                String::from("3"),
                String::from("tea"),
                String::from(""),
                String::from("-4"),
                String::from("TRUE"),
                String::from("=1/0"),
            ],
        ],
    )?;
    crate::sheet::book::asked(m, &typed)
}

/// where brackets stand hangs on the strength of a sign alone: one of each beside one of each, on its left and on its right, and under a minus and a percent sign, is read as the formula it was
///
/// Test `sheet.tests.functions.two_signs_are_read_back`, `sheet/tests/functions.slg:136`.
pub fn two_signs_are_read_back(_m: &mut Machine) -> R<()> {
    for one in one_of_each_strength()? {
        for other in one_of_each_strength()? {
            let inner: crate::sheet::formula::Expr = crate::sheet::formula::Expr::Two {
                op: other.to_owned(),
                left: Box::new(
                    crate::sheet::formula::Expr::new_amount(
                        crate::sheet::number::Literal::new(1, None)?,
                    )?,
                ),
                right: Box::new(
                    crate::sheet::formula::Expr::new_amount(
                        crate::sheet::number::Literal::new(2, None)?,
                    )?,
                ),
            };
            let last: crate::sheet::formula::Expr = crate::sheet::formula::Expr::new_amount(
                crate::sheet::number::Literal::new(3, None)?,
            )?;
            for e in [
                crate::sheet::formula::Expr::Two {
                    op: one.to_owned(),
                    left: Box::new(inner.clone()),
                    right: Box::new(last.clone()),
                },
                crate::sheet::formula::Expr::Two {
                    op: one.to_owned(),
                    left: Box::new(last.clone()),
                    right: Box::new(inner.clone()),
                },
            ] {
                rt::assert(
                    crate::sheet::reader::read(&crate::sheet::writer::text(&e)?)? == e,
                )?;
            }
        }
        let both: crate::sheet::formula::Expr = crate::sheet::formula::Expr::Two {
            op: one.to_owned(),
            left: Box::new(
                crate::sheet::formula::Expr::new_amount(
                    crate::sheet::number::Literal::new(1, None)?,
                )?,
            ),
            right: Box::new(
                crate::sheet::formula::Expr::new_amount(
                    crate::sheet::number::Literal::new(2, None)?,
                )?,
            ),
        };
        for e in [
            crate::sheet::formula::Expr::Percent {
                of: Box::new(both.clone()),
            },
            crate::sheet::formula::Expr::Negated {
                of: Box::new(both.clone()),
            },
            crate::sheet::formula::Expr::Percent {
                of: Box::new(crate::sheet::formula::Expr::Negated {
                    of: Box::new(both.clone()),
                }),
            },
            crate::sheet::formula::Expr::Negated {
                of: Box::new(crate::sheet::formula::Expr::Percent {
                    of: Box::new(both.clone()),
                }),
            },
        ] {
            rt::assert(
                crate::sheet::reader::read(&crate::sheet::writer::text(&e)?)? == e,
            )?;
        }
    }
    Ok(())
}

/// a sum is the plus signs that nobody wants to write down a column
///
/// Law `sheet.tests.functions.a_sum_is_its_plus_signs`, `sheet/tests/functions.slg:15`.
pub fn a_sum_is_its_plus_signs(
    _m: &mut Machine,
    ns: Vec<crate::sheet::number::Literal>,
) -> R<bool> {
    Ok({
        let first: crate::sheet::formula::Expr = crate::sheet::formula::Expr::new_amount(
            crate::sheet::number::Literal::new(0, None)?,
        )?;
        let signs: crate::sheet::formula::Expr = rt::list::fold(
            &ns,
            first.clone(),
            |
                sum: crate::sheet::formula::Expr,
                n: &crate::sheet::number::Literal,
            | -> R<crate::sheet::formula::Expr> {
                Ok(crate::sheet::formula::Expr::Two {
                    op: crate::sheet::formula::Op::Reckon {
                        by: crate::sheet::formula::Reckoning::Plus,
                    },
                    left: Box::new(sum.clone()),
                    right: Box::new(
                        crate::sheet::formula::Expr::new_amount(n.to_owned())?,
                    ),
                })
            },
        )?;
        crate::sheet::calc::worth(
            &(crate::sheet::formula::Expr::Call {
                func: crate::sheet::formula::Func::Sum,
                args: rt::list::map(
                    &ns,
                    |
                        it: &crate::sheet::number::Literal,
                    | -> R<crate::sheet::formula::Expr> {
                        crate::sheet::formula::Expr::new_amount(it.to_owned())
                    },
                )?,
            }),
            &BTreeMap::<crate::sheet::cell::Cell, crate::sheet::value::Value>::new(),
        )?
            == crate::sheet::calc::worth(
                &signs,
                &BTreeMap::<crate::sheet::cell::Cell, crate::sheet::value::Value>::new(),
            )?
    })
}

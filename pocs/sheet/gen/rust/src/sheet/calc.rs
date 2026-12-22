//! Module `sheet.calc`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Show};
use std::collections::BTreeMap;

/// the cells a formula reads and what they are worth; a cell that is not there is empty
///
/// Type `sheet.calc.Sight`, `sheet/calc.slg:19`.
/// Checked against `Map[Cell, Value]` wherever a value of it is given.
pub type Sight = BTreeMap<crate::sheet::cell::Cell, crate::sheet::value::Value>;

/// Sum `sheet.calc.Given`, `sheet/calc.slg:166`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Given {
    Numbers { are: Vec<crate::sheet::number::Number> },
    Wrong { is: crate::sheet::value::Value },
}

impl Show for Given {
    fn show(&self) -> String {
        match self {
            Given::Numbers { are } => rt::show::record("Numbers", &[("are", are.show())]),
            Given::Wrong { is } => rt::show::record("Wrong", &[("is", is.show())]),
        }
    }
}

/// Fn `sheet.calc.bad`, `sheet/calc.slg:22`.
pub fn bad(c: &crate::sheet::formula::Code) -> R<crate::sheet::value::Value> {
    Ok(crate::sheet::value::Value::Bad {
        is: crate::sheet::value::Trouble::Known {
            code: c.to_owned(),
        },
    })
}

/// Fn `sheet.calc.exact`, `sheet/calc.slg:24`.
pub fn exact(n: &Opt<crate::sheet::number::Number>) -> R<crate::sheet::value::Value> {
    Ok(
        match n {
            Opt::Some(x) => {
                crate::sheet::value::Value::Num {
                    is: x.to_owned(),
                }
            }
            Opt::None => bad(&crate::sheet::formula::Code::NoNumber)?,
        },
    )
}

/// a value where a number is wanted: a text counts when it reads as one, nothing counts as 0
///
/// Fn `sheet.calc.as_number`, `sheet/calc.slg:29`.
pub fn as_number(v: &crate::sheet::value::Value) -> R<crate::sheet::value::Value> {
    Ok(
        match v {
            crate::sheet::value::Value::Empty => {
                crate::sheet::value::Value::Num {
                    is: crate::sheet::number::zero()?.to_owned(),
                }
            }
            crate::sheet::value::Value::Num { .. } => v.to_owned(),
            crate::sheet::value::Value::Str { is: typed, .. } => {
                let tmp2 = crate::sheet::number::read(typed)?;
                match &tmp2 {
                    Opt::Some(n) => {
                        crate::sheet::value::Value::Num {
                            is: crate::sheet::number::worth(n)?,
                        }
                    }
                    Opt::None => bad(&crate::sheet::formula::Code::NoValue)?,
                }
            }
            crate::sheet::value::Value::Flag { is: on, .. } => {
                crate::sheet::value::Value::Num {
                    is: if *on {
                        crate::sheet::number::one()?.to_owned()
                    } else {
                        crate::sheet::number::zero()?.to_owned()
                    },
                }
            }
            crate::sheet::value::Value::Bad { .. } => v.to_owned(),
        },
    )
}

/// a value where a choice is wanted: any number but 0 says yes
///
/// Fn `sheet.calc.as_flag`, `sheet/calc.slg:48`.
pub fn as_flag(v: &crate::sheet::value::Value) -> R<crate::sheet::value::Value> {
    Ok(
        match v {
            crate::sheet::value::Value::Empty => {
                crate::sheet::value::Value::Flag {
                    is: false,
                }
            }
            crate::sheet::value::Value::Num { is: n, .. } => {
                crate::sheet::value::Value::Flag {
                    is: *n != *crate::sheet::number::zero()?,
                }
            }
            crate::sheet::value::Value::Str { is: typed, .. } => {
                let tmp3 = crate::sheet::formula::truth_named(typed)?;
                match &tmp3 {
                    Opt::Some(on) => {
                        crate::sheet::value::Value::Flag {
                            is: *on,
                        }
                    }
                    Opt::None => bad(&crate::sheet::formula::Code::NoValue)?,
                }
            }
            crate::sheet::value::Value::Flag { .. } => v.to_owned(),
            crate::sheet::value::Value::Bad { .. } => v.to_owned(),
        },
    )
}

/// Fn `sheet.calc.arithmetic`, `sheet/calc.slg:66`.
pub fn arithmetic(
    op: &crate::sheet::formula::Reckoning,
    a: &crate::sheet::number::Number,
    b: &crate::sheet::number::Number,
) -> R<crate::sheet::value::Value> {
    Ok(
        match op {
            crate::sheet::formula::Reckoning::Plus => {
                exact(&crate::sheet::number::add(a, b)?)?
            }
            crate::sheet::formula::Reckoning::Minus => {
                exact(&crate::sheet::number::subtract(a, b)?)?
            }
            crate::sheet::formula::Reckoning::Times => {
                exact(&crate::sheet::number::multiply(a, b)?)?
            }
            crate::sheet::formula::Reckoning::Over => {
                if *b == *crate::sheet::number::zero()? {
                    bad(&crate::sheet::formula::Code::DivZero)?
                } else {
                    exact(&crate::sheet::number::divide(a, b)?)?
                }
            }
            crate::sheet::formula::Reckoning::Power => power(a, b)?,
        },
    )
}

/// whole powers only: any other has no exact answer. `0^0` has none that all agree on, so it is an error
///
/// Fn `sheet.calc.power`, `sheet/calc.slg:74`.
pub fn power(
    a: &crate::sheet::number::Number,
    b: &crate::sheet::number::Number,
) -> R<crate::sheet::value::Value> {
    if b.under != 1 {
        return bad(&crate::sheet::formula::Code::NoNumber);
    }
    if *a == *crate::sheet::number::zero()? && b.top <= 0 {
        return bad(
            &(if b.top == 0 {
                crate::sheet::formula::Code::NoNumber
            } else {
                crate::sheet::formula::Code::DivZero
            }),
        );
    }
    if b.top >= 0 {
        return exact(&crate::sheet::number::raise(a, b.top)?);
    }
    let tmp1 = crate::sheet::number::divide(crate::sheet::number::one()?, a)?;
    Ok(
        match &tmp1 {
            Opt::Some(turned) => exact(&crate::sheet::number::raise(turned, -b.top)?)?,
            Opt::None => bad(&crate::sheet::formula::Code::NoNumber)?,
        },
    )
}

/// numbers before texts before FALSE before TRUE
///
/// Fn `sheet.calc.place`, `sheet/calc.slg:85`.
pub fn place(v: &crate::sheet::value::Value) -> R<Int> {
    Ok(
        match v {
            crate::sheet::value::Value::Empty => 0,
            crate::sheet::value::Value::Num { .. } => 0,
            crate::sheet::value::Value::Str { .. } => 1,
            crate::sheet::value::Value::Flag { .. } => 2,
            crate::sheet::value::Value::Bad { .. } => 3,
        },
    )
}

/// an empty cell beside another value is the nothing of its kind
///
/// Fn `sheet.calc.beside`, `sheet/calc.slg:94`.
pub fn beside(
    v: &crate::sheet::value::Value,
    other: &crate::sheet::value::Value,
) -> R<crate::sheet::value::Value> {
    let tmp1 = (v.to_owned(), other.to_owned());
    Ok(
        if let crate::sheet::value::Value::Empty = &tmp1.0
            && let crate::sheet::value::Value::Str { .. } = &tmp1.1
        {
            crate::sheet::value::Value::Str {
                is: String::from(""),
            }
        } else if let crate::sheet::value::Value::Empty = &tmp1.0
            && let crate::sheet::value::Value::Flag { .. } = &tmp1.1
        {
            crate::sheet::value::Value::Flag {
                is: false,
            }
        } else if let crate::sheet::value::Value::Empty = &tmp1.0 {
            crate::sheet::value::Value::Num {
                is: crate::sheet::number::zero()?.to_owned(),
            }
        } else {
            v.to_owned()
        },
    )
}

/// -1, 0 or 1; capitals and small letters are the same
///
/// Fn `sheet.calc.order`, `sheet/calc.slg:102`.
pub fn order(a: &crate::sheet::value::Value, b: &crate::sheet::value::Value) -> R<Int> {
    let tmp1 = (beside(a, b)?, beside(b, a)?);
    Ok(
        if let crate::sheet::value::Value::Num { is: x, .. } = &tmp1.0
            && let crate::sheet::value::Value::Num { is: y, .. } = &tmp1.1
        {
            sides(crate::sheet::number::less(x, y)?, *x == *y)?
        } else if let crate::sheet::value::Value::Str { is: x, .. } = &tmp1.0
            && let crate::sheet::value::Value::Str { is: y, .. } = &tmp1.1
        {
            sides(
                rt::text::lower(x) < rt::text::lower(y),
                rt::text::lower(x) == rt::text::lower(y),
            )?
        } else if let crate::sheet::value::Value::Flag { is: x, .. } = &tmp1.0
            && let crate::sheet::value::Value::Flag { is: y, .. } = &tmp1.1
        {
            sides(*y && !*x, *x == *y)?
        } else {
            if place(a)? < place(b)? { -1 } else { 1 }
        },
    )
}

/// Fn `sheet.calc.sides`, `sheet/calc.slg:122`.
pub fn sides(less: bool, same: bool) -> R<Int> {
    Ok(if less { -1 } else { if same { 0 } else { 1 } })
}

/// Fn `sheet.calc.compared`, `sheet/calc.slg:124`.
pub fn compared(
    op: &crate::sheet::formula::Comparing,
    a: &crate::sheet::value::Value,
    b: &crate::sheet::value::Value,
) -> R<bool> {
    Ok(
        match op {
            crate::sheet::formula::Comparing::Same => order(a, b)? == 0,
            crate::sheet::formula::Comparing::Differs => order(a, b)? != 0,
            crate::sheet::formula::Comparing::Less => order(a, b)? < 0,
            crate::sheet::formula::Comparing::AtMost => order(a, b)? <= 0,
            crate::sheet::formula::Comparing::More => order(a, b)? > 0,
            crate::sheet::formula::Comparing::AtLeast => order(a, b)? >= 0,
        },
    )
}

/// the left number is asked for first, so its error is the answer when both are wrong
///
/// Fn `sheet.calc.reckoned`, `sheet/calc.slg:133`.
pub fn reckoned(
    op: &crate::sheet::formula::Reckoning,
    a: &crate::sheet::value::Value,
    b: &crate::sheet::value::Value,
) -> R<crate::sheet::value::Value> {
    let tmp1 = (as_number(a)?, as_number(b)?);
    Ok(
        if let crate::sheet::value::Value::Num { is: x, .. } = &tmp1.0
            && let crate::sheet::value::Value::Num { is: y, .. } = &tmp1.1
        {
            arithmetic(op, x, y)?
        } else if let crate::sheet::value::Value::Num { .. } = &tmp1.0 {
            tmp1.1.clone()
        } else {
            tmp1.0.clone()
        },
    )
}

/// an error on either side is the answer, the left one first
///
/// Fn `sheet.calc.combined`, `sheet/calc.slg:140`.
pub fn combined(
    op: &crate::sheet::formula::Op,
    a: &crate::sheet::value::Value,
    b: &crate::sheet::value::Value,
) -> R<crate::sheet::value::Value> {
    let tmp1 = (a.to_owned(), b.to_owned(), op.to_owned());
    Ok(
        if let crate::sheet::value::Value::Bad { .. } = &tmp1.0 {
            a.to_owned()
        } else if let crate::sheet::value::Value::Bad { .. } = &tmp1.1 {
            b.to_owned()
        } else if let crate::sheet::formula::Op::Reckon { by, .. } = &tmp1.2 {
            reckoned(by, a, b)?
        } else if let crate::sheet::formula::Op::Join = &tmp1.2 {
            crate::sheet::value::Value::Str {
                is: format!(
                    "{}{}",
                    crate::sheet::value::text(a)?,
                    crate::sheet::value::text(b)?,
                ),
            }
        } else if let crate::sheet::formula::Op::Compare { by, .. } = &tmp1.2 {
            crate::sheet::value::Value::Flag {
                is: compared(by, a, b)?,
            }
        } else {
            return Err(rt::stop("E-RUNTIME", "no arm matches"))
        },
    )
}

/// what a function is given: a written value counts as a number when it reads as one, but of cells only those that hold a number count, so a heading over a column does no harm
///
/// Fn `sheet.calc.given`, `sheet/calc.slg:149`.
pub fn given(
    args: &[crate::sheet::formula::Expr],
    sight: &BTreeMap<crate::sheet::cell::Cell, crate::sheet::value::Value>,
) -> R<Vec<crate::sheet::value::Value>> {
    let _nested = rt::budget::nested()?;
    rt::list::flat_map(
        args,
        |arg: &crate::sheet::formula::Expr| -> R<Vec<crate::sheet::value::Value>> {
            Ok(
                match arg {
                    crate::sheet::formula::Expr::Many { area, .. } => {
                        seen(&crate::sheet::formula::block_of(area)?, sight)?
                    }
                    crate::sheet::formula::Expr::At { cell: r, .. } => {
                        seen(&crate::sheet::formula::just(r)?, sight)?
                    }
                    _ => vec![as_number(&answer(arg, sight)?)?],
                },
            )
        },
    )
}

/// Fn `sheet.calc.seen`, `sheet/calc.slg:158`.
pub fn seen(
    b: &crate::sheet::cell::Block,
    sight: &BTreeMap<crate::sheet::cell::Cell, crate::sheet::value::Value>,
) -> R<Vec<crate::sheet::value::Value>> {
    rt::list::filter(
        &rt::list::map(
            &rt::list::filter(
                &sight.keys().cloned().collect::<Vec<_>>(),
                |it: &crate::sheet::cell::Cell| -> R<bool> {
                    crate::sheet::cell::holds(b, it)
                },
            )?,
            |it: &crate::sheet::cell::Cell| -> R<crate::sheet::value::Value> {
                Ok(rt::list::map_at(sight, it)?.to_owned())
            },
        )?,
        |it: &crate::sheet::value::Value| -> R<bool> {
            Ok(
                (matches!(it, crate::sheet::value::Value::Num { .. }))
                    || (matches!(it, crate::sheet::value::Value::Bad { .. })),
            )
        },
    )
}

/// Fn `sheet.calc.number_in`, `sheet/calc.slg:161`.
pub fn number_in(
    v: &crate::sheet::value::Value,
) -> R<Vec<crate::sheet::number::Number>> {
    Ok(
        match v {
            crate::sheet::value::Value::Num { is: n, .. } => vec![n.to_owned()],
            _ => Vec::<crate::sheet::number::Number>::new(),
        },
    )
}

/// the first error of what is given is the answer
///
/// Fn `sheet.calc.numbers`, `sheet/calc.slg:168`.
pub fn numbers(
    args: &[crate::sheet::formula::Expr],
    sight: &BTreeMap<crate::sheet::cell::Cell, crate::sheet::value::Value>,
) -> R<Given> {
    let _nested = rt::budget::nested()?;
    let found: Vec<crate::sheet::value::Value> = given(args, sight)?;
    let tmp1 = rt::list::find(
        &found,
        |it: &crate::sheet::value::Value| -> R<bool> {
            Ok(matches!(it, crate::sheet::value::Value::Bad { .. }))
        },
    )?;
    Ok(
        match &tmp1 {
            Opt::Some(error) => {
                Given::Wrong {
                    is: error.to_owned(),
                }
            }
            Opt::None => {
                Given::Numbers {
                    are: rt::list::flat_map(
                        &found,
                        |
                            it: &crate::sheet::value::Value,
                        | -> R<Vec<crate::sheet::number::Number>> { number_in(it) },
                    )?,
                }
            }
        },
    )
}

/// Fn `sheet.calc.total`, `sheet/calc.slg:177`.
pub fn total(
    ns: &[crate::sheet::number::Number],
) -> R<Opt<crate::sheet::number::Number>> {
    let mut sum: crate::sheet::number::Number = crate::sheet::number::zero()?.to_owned();
    for n in ns {
        let next: Opt<crate::sheet::number::Number> = crate::sheet::number::add(
            &sum,
            n,
        )?;
        if next == Opt::None {
            return Ok(Opt::None);
        }
        sum = match next.clone() {
            Opt::Some(x) => x,
            Opt::None => crate::sheet::number::zero()?.to_owned(),
        };
    }
    Ok(Opt::Some(sum.clone()))
}

/// Fn `sheet.calc.mean`, `sheet/calc.slg:187`.
pub fn mean(ns: &[crate::sheet::number::Number]) -> R<crate::sheet::value::Value> {
    let tmp1 = total(ns)?;
    Ok(
        match &tmp1 {
            Opt::Some(sum) => {
                exact(
                    &crate::sheet::number::divide(
                        sum,
                        &crate::sheet::number::Number::new(
                            rt::int::count(ns.len()),
                            None,
                        )?,
                    )?,
                )?
            }
            Opt::None => bad(&crate::sheet::formula::Code::NoNumber)?,
        },
    )
}

/// Fn `sheet.calc.least`, `sheet/calc.slg:192`.
pub fn least(ns: &[crate::sheet::number::Number]) -> R<crate::sheet::number::Number> {
    rt::list::fold(
        ns,
        match rt::handled(rt::catch(|| Ok(rt::list::first(ns)?.to_owned())))? {
            Some(x) => x,
            None => crate::sheet::number::zero()?.to_owned(),
        },
        |
            found: crate::sheet::number::Number,
            n: &crate::sheet::number::Number,
        | -> R<crate::sheet::number::Number> {
            Ok(
                if crate::sheet::number::less(n, &found)? {
                    n.to_owned()
                } else {
                    found.clone()
                },
            )
        },
    )
}

/// Fn `sheet.calc.most`, `sheet/calc.slg:195`.
pub fn most(ns: &[crate::sheet::number::Number]) -> R<crate::sheet::number::Number> {
    rt::list::fold(
        ns,
        match rt::handled(rt::catch(|| Ok(rt::list::first(ns)?.to_owned())))? {
            Some(x) => x,
            None => crate::sheet::number::zero()?.to_owned(),
        },
        |
            found: crate::sheet::number::Number,
            n: &crate::sheet::number::Number,
        | -> R<crate::sheet::number::Number> {
            Ok(
                if crate::sheet::number::less(&found, n)? {
                    n.to_owned()
                } else {
                    found.clone()
                },
            )
        },
    )
}

/// the whole part of the second number says to how many decimals; more than eighteen either way do not fit
///
/// Fn `sheet.calc.rounded`, `sheet/calc.slg:198`.
pub fn rounded(
    a: &crate::sheet::value::Value,
    b: &crate::sheet::value::Value,
) -> R<crate::sheet::value::Value> {
    let tmp1 = (as_number(a)?, as_number(b)?);
    Ok(
        if let crate::sheet::value::Value::Num { is: x, .. } = &tmp1.0
            && let crate::sheet::value::Value::Num { is: y, .. } = &tmp1.1
        {
            'b1: {
                let size: Int = crate::sheet::number::quotient(
                    rt::int::abs(y.top)?,
                    y.under,
                )?;
                if size > 18 {
                    break 'b1 bad(&crate::sheet::formula::Code::NoNumber)?;
                }
                exact(
                    &crate::sheet::number::round(
                        x,
                        if y.top < 0 { rt::int::neg(size)? } else { size },
                    )?,
                )?
            }
        } else if let crate::sheet::value::Value::Num { .. } = &tmp1.0 {
            tmp1.1.clone()
        } else {
            tmp1.0.clone()
        },
    )
}

/// only the branch taken is worked out, so `IF(B1=0,0,A1/B1)` never divides by zero
///
/// Fn `sheet.calc.chosen`, `sheet/calc.slg:209`.
pub fn chosen(
    args: &[crate::sheet::formula::Expr],
    sight: &BTreeMap<crate::sheet::cell::Cell, crate::sheet::value::Value>,
) -> R<crate::sheet::value::Value> {
    let _nested = rt::budget::nested()?;
    let tmp1 = as_flag(&answer(rt::list::at(args, 0)?, sight)?)?;
    Ok(
        match &tmp1 {
            crate::sheet::value::Value::Flag { is: tmp2, .. } if *tmp2 => {
                answer(rt::list::at(args, 1)?, sight)?
            }
            crate::sheet::value::Value::Flag { is: tmp3, .. } if !*tmp3 => {
                if rt::int::count(args.len()) == 3 {
                    answer(rt::list::at(args, 2)?, sight)?
                } else {
                    crate::sheet::value::Value::Flag {
                        is: false,
                    }
                }
            }
            _ => tmp1.clone(),
        },
    )
}

/// COUNT asks how many numbers there are, and an error is none of them; the others pass the first error on
///
/// Fn `sheet.calc.called`, `sheet/calc.slg:216`.
pub fn called(
    f: &crate::sheet::formula::Func,
    args: &[crate::sheet::formula::Expr],
    sight: &BTreeMap<crate::sheet::cell::Cell, crate::sheet::value::Value>,
) -> R<crate::sheet::value::Value> {
    let _nested = rt::budget::nested()?;
    Ok(
        match f {
            crate::sheet::formula::Func::Sum => {
                let tmp1 = numbers(args, sight)?;
                match &tmp1 {
                    Given::Numbers { are: ns, .. } => exact(&total(ns)?)?,
                    Given::Wrong { is: v, .. } => v.to_owned(),
                }
            }
            crate::sheet::formula::Func::Min => {
                let tmp4 = numbers(args, sight)?;
                match &tmp4 {
                    Given::Numbers { are: ns, .. } => {
                        crate::sheet::value::Value::Num {
                            is: least(ns)?,
                        }
                    }
                    Given::Wrong { is: v, .. } => v.to_owned(),
                }
            }
            crate::sheet::formula::Func::Max => {
                let tmp7 = numbers(args, sight)?;
                match &tmp7 {
                    Given::Numbers { are: ns, .. } => {
                        crate::sheet::value::Value::Num {
                            is: most(ns)?,
                        }
                    }
                    Given::Wrong { is: v, .. } => v.to_owned(),
                }
            }
            crate::sheet::formula::Func::Average => {
                let tmp10 = numbers(args, sight)?;
                match &tmp10 {
                    Given::Numbers { are: ns, .. } => {
                        if rt::int::count(ns.len()) == 0 {
                            bad(&crate::sheet::formula::Code::DivZero)?
                        } else {
                            mean(ns)?
                        }
                    }
                    Given::Wrong { is: v, .. } => v.to_owned(),
                }
            }
            crate::sheet::formula::Func::Count => {
                crate::sheet::value::Value::Num {
                    is: crate::sheet::number::Number::new(
                        rt::int::count(
                            rt::list::flat_map(
                                    &given(args, sight)?,
                                    |
                                        it: &crate::sheet::value::Value,
                                    | -> R<Vec<crate::sheet::number::Number>> { number_in(it) },
                                )?
                                .len(),
                        ),
                        None,
                    )?,
                }
            }
            crate::sheet::formula::Func::Round => {
                if rt::int::count(args.len()) == 2 {
                    rounded(
                        &answer(rt::list::at(args, 0)?, sight)?,
                        &answer(rt::list::at(args, 1)?, sight)?,
                    )?
                } else {
                    bad(&crate::sheet::formula::Code::NotThere)?
                }
            }
            crate::sheet::formula::Func::If => {
                if 2 <= rt::int::count(args.len()) && rt::int::count(args.len()) <= 3 {
                    chosen(args, sight)?
                } else {
                    bad(&crate::sheet::formula::Code::NotThere)?
                }
            }
        },
    )
}

/// a block of cells where one value is wanted has no answer: which of them would it be?
///
/// Fn `sheet.calc.answer`, `sheet/calc.slg:241`.
pub fn answer(
    e: &crate::sheet::formula::Expr,
    sight: &BTreeMap<crate::sheet::cell::Cell, crate::sheet::value::Value>,
) -> R<crate::sheet::value::Value> {
    let _nested = rt::budget::nested()?;
    Ok(
        match e {
            crate::sheet::formula::Expr::Amount { is: n, .. } => {
                crate::sheet::value::Value::Num {
                    is: crate::sheet::number::worth(n)?,
                }
            }
            crate::sheet::formula::Expr::Quote { text: t, .. } => {
                crate::sheet::value::Value::Str {
                    is: t.to_owned(),
                }
            }
            crate::sheet::formula::Expr::Truth { on, .. } => {
                crate::sheet::value::Value::Flag {
                    is: *on,
                }
            }
            crate::sheet::formula::Expr::Fault { code, .. } => bad(code)?,
            crate::sheet::formula::Expr::At { cell: r, .. } => {
                match rt::handled(
                    rt::catch(|| Ok(
                        rt::list::map_get(sight, &crate::sheet::formula::cell_of(r)?),
                    )),
                )? {
                    Some(Opt::Some(x)) => x,
                    _ => crate::sheet::value::Value::Empty,
                }
            }
            crate::sheet::formula::Expr::Many { .. } => {
                bad(&crate::sheet::formula::Code::NoValue)?
            }
            crate::sheet::formula::Expr::Negated { of: tmp6, .. } => {
                let x = &**tmp6;
                let tmp7 = as_number(&answer(x, sight)?)?;
                match &tmp7 {
                    crate::sheet::value::Value::Num { is: n, .. } => {
                        crate::sheet::value::Value::Num {
                            is: crate::sheet::number::opposite(n)?,
                        }
                    }
                    _ => tmp7.clone(),
                }
            }
            crate::sheet::formula::Expr::Percent { of: tmp9, .. } => {
                let x = &**tmp9;
                let tmp10 = as_number(&answer(x, sight)?)?;
                match &tmp10 {
                    crate::sheet::value::Value::Num { is: n, .. } => {
                        exact(&crate::sheet::number::percent(n)?)?
                    }
                    _ => tmp10.clone(),
                }
            }
            crate::sheet::formula::Expr::Two { op, left: tmp13, right: tmp14, .. } => {
                let a = &**tmp13;
                let b = &**tmp14;
                combined(op, &answer(a, sight)?, &answer(b, sight)?)?
            }
            crate::sheet::formula::Expr::Call { func: f, args, .. } => {
                called(f, args, sight)?
            }
            crate::sheet::formula::Expr::Unknown { .. } => {
                bad(&crate::sheet::formula::Code::NoName)?
            }
            crate::sheet::formula::Expr::Named { .. } => {
                bad(&crate::sheet::formula::Code::NoName)?
            }
        },
    )
}

/// a formula always shows something: of an empty cell, 0
///
/// Fn `sheet.calc.worth`, `sheet/calc.slg:263`.
pub fn worth(
    e: &crate::sheet::formula::Expr,
    sight: &BTreeMap<crate::sheet::cell::Cell, crate::sheet::value::Value>,
) -> R<crate::sheet::value::Value> {
    let found: crate::sheet::value::Value = answer(e, sight)?;
    Ok(
        if found == crate::sheet::value::Value::Empty {
            crate::sheet::value::Value::Num {
                is: crate::sheet::number::zero()?.to_owned(),
            }
        } else {
            found.clone()
        },
    )
}

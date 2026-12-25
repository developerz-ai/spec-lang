//! Every check of the program, as `spec-lang test` names and runs it.

use crate::rt::{self, Int, Opt, R, Show};
use crate::machine::Machine;
use crate::rt::draw::Mentions;
use crate::rt::program::{Body, Check, Claim, LawBody, LawDecl, TestDecl, What};
use crate::machine::{Draw, Trace};
use std::collections::{BTreeMap, BTreeSet};

/// The parameters of `sheet.laws.readers_and_history_fit_the_cells` besides its trace, drawn after it.
fn law_0(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::sheet::laws::readers_and_history_fit_the_cells(
            m,
            t,
        )),
    )
}

/// The parameters of `sheet.laws.worth_what_it_should_be` besides its trace, drawn after it.
fn law_1(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::sheet::laws::worth_what_it_should_be(
            m,
            t,
        )),
    )
}

/// The parameters of `sheet.laws.the_history_is_what_was` besides its trace, drawn after it.
fn law_2(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::sheet::laws::the_history_is_what_was(
            m,
            t,
        )),
    )
}

/// The parameters of `sheet.laws.a_line_moves_what_is_there` besides its trace, drawn after it.
fn law_3(_m: &mut Machine, _draw: &mut Draw<'_>) -> R<LawBody<Machine>> {
    Ok(
        Box::new(move |m: &mut Machine, t: Trace, _: Trace| crate::sheet::laws::a_line_moves_what_is_there(
            m,
            t,
        )),
    )
}

/// `sheet.book.within case[0]`.
fn case_0(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::book::within(
            &crate::sheet::cell::Block::new(2, 1, 10000, 1)?,
            &crate::sheet::cell::Block::new(1, 1, 9, 4)?,
        ),
    )?;
    rt::digest::reply(&got);
    let want: crate::sheet::cell::Block = crate::sheet::cell::Block::new(2, 1, 9, 1)?;
    rt::row_value(got, want)
}

/// `sheet.book.within case[1]`.
fn case_1(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::book::within(
            &crate::sheet::cell::Block::new(5, 1, 7, 1)?,
            &crate::sheet::cell::Block::new(1, 1, 3, 1)?,
        ),
    )?;
    rt::digest::reply(&got);
    let want: crate::sheet::cell::Block = crate::sheet::cell::Block::new(5, 1, 5, 1)?;
    rt::row_value(got, want)
}

/// `sheet.calc.as_number case[0]`.
fn case_2(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::calc::as_number(&crate::sheet::value::Value::Empty),
    )?;
    rt::digest::reply(&got);
    let want: crate::sheet::value::Value = crate::sheet::value::Value::Num {
        is: crate::sheet::number::Number::new(0, None)?,
    };
    rt::row_value(got, want)
}

/// `sheet.calc.as_number case[1]`.
fn case_3(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::calc::as_number(
            &(crate::sheet::value::Value::Flag {
                is: true,
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: crate::sheet::value::Value = crate::sheet::value::Value::Num {
        is: crate::sheet::number::Number::new(1, None)?,
    };
    rt::row_value(got, want)
}

/// `sheet.calc.as_number case[2]`.
fn case_4(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::calc::as_number(
            &(crate::sheet::value::Value::Str {
                is: String::from(" 1.5 "),
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: crate::sheet::value::Value = crate::sheet::value::Value::Num {
        is: crate::sheet::number::Number::new(3, Some(2))?,
    };
    rt::row_value(got, want)
}

/// `sheet.calc.as_number case[3]`.
fn case_5(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::calc::as_number(
            &(crate::sheet::value::Value::Str {
                is: String::from(""),
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: crate::sheet::value::Value = crate::sheet::value::Value::Bad {
        is: crate::sheet::value::Trouble::Known {
            code: crate::sheet::formula::Code::NoValue,
        },
    };
    rt::row_value(got, want)
}

/// `sheet.calc.as_number case[4]`.
fn case_6(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::calc::as_number(
            &(crate::sheet::value::Value::Str {
                is: String::from("one"),
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: crate::sheet::value::Value = crate::sheet::value::Value::Bad {
        is: crate::sheet::value::Trouble::Known {
            code: crate::sheet::formula::Code::NoValue,
        },
    };
    rt::row_value(got, want)
}

/// `sheet.calc.as_flag case[0]`.
fn case_7(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::calc::as_flag(&crate::sheet::value::Value::Empty),
    )?;
    rt::digest::reply(&got);
    let want: crate::sheet::value::Value = crate::sheet::value::Value::Flag {
        is: false,
    };
    rt::row_value(got, want)
}

/// `sheet.calc.as_flag case[1]`.
fn case_8(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::calc::as_flag(
            &(crate::sheet::value::Value::Num {
                is: crate::sheet::number::Number::new(-1, None)?,
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: crate::sheet::value::Value = crate::sheet::value::Value::Flag {
        is: true,
    };
    rt::row_value(got, want)
}

/// `sheet.calc.as_flag case[2]`.
fn case_9(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::calc::as_flag(
            &(crate::sheet::value::Value::Str {
                is: String::from("true"),
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: crate::sheet::value::Value = crate::sheet::value::Value::Flag {
        is: true,
    };
    rt::row_value(got, want)
}

/// `sheet.calc.as_flag case[3]`.
fn case_10(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::calc::as_flag(
            &(crate::sheet::value::Value::Str {
                is: String::from("yes"),
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: crate::sheet::value::Value = crate::sheet::value::Value::Bad {
        is: crate::sheet::value::Trouble::Known {
            code: crate::sheet::formula::Code::NoValue,
        },
    };
    rt::row_value(got, want)
}

/// `sheet.calc.order case[0]`.
fn case_11(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::calc::order(
            &(crate::sheet::value::Value::Num {
                is: crate::sheet::number::Number::new(1, Some(3))?,
            }),
            &(crate::sheet::value::Value::Num {
                is: crate::sheet::number::Number::new(1, Some(2))?,
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: Int = -1;
    rt::row_value(got, want)
}

/// `sheet.calc.order case[1]`.
fn case_12(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::calc::order(
            &(crate::sheet::value::Value::Str {
                is: String::from("ABC"),
            }),
            &(crate::sheet::value::Value::Str {
                is: String::from("abc"),
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: Int = 0;
    rt::row_value(got, want)
}

/// `sheet.calc.order case[2]`.
fn case_13(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::calc::order(
            &(crate::sheet::value::Value::Str {
                is: String::from("b"),
            }),
            &(crate::sheet::value::Value::Str {
                is: String::from("ABC"),
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: Int = 1;
    rt::row_value(got, want)
}

/// `sheet.calc.order case[3]`.
fn case_14(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::calc::order(
            &(crate::sheet::value::Value::Num {
                is: crate::sheet::number::Number::new(9, None)?,
            }),
            &(crate::sheet::value::Value::Str {
                is: String::from("1"),
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: Int = -1;
    rt::row_value(got, want)
}

/// `sheet.calc.order case[4]`.
fn case_15(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::calc::order(
            &(crate::sheet::value::Value::Flag {
                is: false,
            }),
            &(crate::sheet::value::Value::Str {
                is: String::from("z"),
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: Int = 1;
    rt::row_value(got, want)
}

/// `sheet.calc.order case[5]`.
fn case_16(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::calc::order(
            &(crate::sheet::value::Value::Flag {
                is: true,
            }),
            &(crate::sheet::value::Value::Flag {
                is: false,
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: Int = 1;
    rt::row_value(got, want)
}

/// `sheet.calc.order case[6]`.
fn case_17(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::calc::order(
            &crate::sheet::value::Value::Empty,
            &(crate::sheet::value::Value::Num {
                is: crate::sheet::number::Number::new(0, None)?,
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: Int = 0;
    rt::row_value(got, want)
}

/// `sheet.calc.order case[7]`.
fn case_18(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::calc::order(
            &(crate::sheet::value::Value::Str {
                is: String::from(""),
            }),
            &crate::sheet::value::Value::Empty,
        ),
    )?;
    rt::digest::reply(&got);
    let want: Int = 0;
    rt::row_value(got, want)
}

/// `sheet.calc.order case[8]`.
fn case_19(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::calc::order(
            &crate::sheet::value::Value::Empty,
            &(crate::sheet::value::Value::Flag {
                is: true,
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: Int = -1;
    rt::row_value(got, want)
}

/// `sheet.calc.order case[9]`.
fn case_20(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::calc::order(
            &crate::sheet::value::Value::Empty,
            &crate::sheet::value::Value::Empty,
        ),
    )?;
    rt::digest::reply(&got);
    let want: Int = 0;
    rt::row_value(got, want)
}

/// `sheet.cell.letters case[0]`.
fn case_21(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::cell::letters(1))?;
    rt::digest::reply(&got);
    let want: String = String::from("A");
    rt::row_value(got, want)
}

/// `sheet.cell.letters case[1]`.
fn case_22(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::cell::letters(26))?;
    rt::digest::reply(&got);
    let want: String = String::from("Z");
    rt::row_value(got, want)
}

/// `sheet.cell.letters case[2]`.
fn case_23(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::cell::letters(27))?;
    rt::digest::reply(&got);
    let want: String = String::from("AA");
    rt::row_value(got, want)
}

/// `sheet.cell.letters case[3]`.
fn case_24(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::cell::letters(52))?;
    rt::digest::reply(&got);
    let want: String = String::from("AZ");
    rt::row_value(got, want)
}

/// `sheet.cell.letters case[4]`.
fn case_25(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::cell::letters(53))?;
    rt::digest::reply(&got);
    let want: String = String::from("BA");
    rt::row_value(got, want)
}

/// `sheet.cell.letters case[5]`.
fn case_26(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::cell::letters(702))?;
    rt::digest::reply(&got);
    let want: String = String::from("ZZ");
    rt::row_value(got, want)
}

/// `sheet.cell.col_named case[0]`.
fn case_27(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::cell::col_named("a"))?;
    rt::digest::reply(&got);
    let want: Opt<Int> = Opt::Some(1);
    rt::row_value(got, want)
}

/// `sheet.cell.col_named case[1]`.
fn case_28(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::cell::col_named("{"))?;
    rt::digest::reply(&got);
    let want: Opt<Int> = Opt::None;
    rt::row_value(got, want)
}

/// `sheet.cell.col_named case[2]`.
fn case_29(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::cell::col_named("Z"))?;
    rt::digest::reply(&got);
    let want: Opt<Int> = Opt::Some(26);
    rt::row_value(got, want)
}

/// `sheet.cell.col_named case[3]`.
fn case_30(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::cell::col_named("aB"))?;
    rt::digest::reply(&got);
    let want: Opt<Int> = Opt::Some(28);
    rt::row_value(got, want)
}

/// `sheet.cell.col_named case[4]`.
fn case_31(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::cell::col_named("zz"))?;
    rt::digest::reply(&got);
    let want: Opt<Int> = Opt::Some(702);
    rt::row_value(got, want)
}

/// `sheet.cell.col_named case[5]`.
fn case_32(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::cell::col_named("AAA"))?;
    rt::digest::reply(&got);
    let want: Opt<Int> = Opt::None;
    rt::row_value(got, want)
}

/// `sheet.cell.col_named case[6]`.
fn case_33(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::cell::col_named(""))?;
    rt::digest::reply(&got);
    let want: Opt<Int> = Opt::None;
    rt::row_value(got, want)
}

/// `sheet.cell.col_named case[7]`.
fn case_34(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::cell::col_named("A1"))?;
    rt::digest::reply(&got);
    let want: Opt<Int> = Opt::None;
    rt::row_value(got, want)
}

/// `sheet.cell.row_named case[0]`.
fn case_35(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::cell::row_named("1"))?;
    rt::digest::reply(&got);
    let want: Opt<Int> = Opt::Some(1);
    rt::row_value(got, want)
}

/// `sheet.cell.row_named case[1]`.
fn case_36(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::cell::row_named("10000"))?;
    rt::digest::reply(&got);
    let want: Opt<Int> = Opt::Some(10000);
    rt::row_value(got, want)
}

/// `sheet.cell.row_named case[2]`.
fn case_37(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::cell::row_named("10001"))?;
    rt::digest::reply(&got);
    let want: Opt<Int> = Opt::None;
    rt::row_value(got, want)
}

/// `sheet.cell.row_named case[3]`.
fn case_38(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::cell::row_named("0"))?;
    rt::digest::reply(&got);
    let want: Opt<Int> = Opt::None;
    rt::row_value(got, want)
}

/// `sheet.cell.row_named case[4]`.
fn case_39(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::cell::row_named("1:"))?;
    rt::digest::reply(&got);
    let want: Opt<Int> = Opt::None;
    rt::row_value(got, want)
}

/// `sheet.cell.row_named case[5]`.
fn case_40(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::cell::row_named("01"))?;
    rt::digest::reply(&got);
    let want: Opt<Int> = Opt::None;
    rt::row_value(got, want)
}

/// `sheet.cell.row_named case[6]`.
fn case_41(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::cell::row_named(""))?;
    rt::digest::reply(&got);
    let want: Opt<Int> = Opt::None;
    rt::row_value(got, want)
}

/// `sheet.cell.name case[0]`.
fn case_42(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::cell::name(&crate::sheet::cell::Cell::new(1, 1)?),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("A1");
    rt::row_value(got, want)
}

/// `sheet.cell.name case[1]`.
fn case_43(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::cell::name(&crate::sheet::cell::Cell::new(10, 28)?),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("AB10");
    rt::row_value(got, want)
}

/// `sheet.cell.named case[0]`.
fn case_44(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::cell::named("A1"))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::cell::Cell> = Opt::Some(
        crate::sheet::cell::Cell::new(1, 1)?,
    );
    rt::row_value(got, want)
}

/// `sheet.cell.named case[1]`.
fn case_45(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::cell::named("ab10"))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::cell::Cell> = Opt::Some(
        crate::sheet::cell::Cell::new(10, 28)?,
    );
    rt::row_value(got, want)
}

/// `sheet.cell.named case[2]`.
fn case_46(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::cell::named("1A"))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::cell::Cell> = Opt::None;
    rt::row_value(got, want)
}

/// `sheet.cell.named case[3]`.
fn case_47(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::cell::named("A"))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::cell::Cell> = Opt::None;
    rt::row_value(got, want)
}

/// `sheet.cell.named case[4]`.
fn case_48(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::cell::named("A1B"))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::cell::Cell> = Opt::None;
    rt::row_value(got, want)
}

/// `sheet.cell.named case[5]`.
fn case_49(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::cell::named("SUM"))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::cell::Cell> = Opt::None;
    rt::row_value(got, want)
}

/// `sheet.cell.named case[6]`.
fn case_50(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::cell::named(""))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::cell::Cell> = Opt::None;
    rt::row_value(got, want)
}

/// `sheet.cell.size_of case[0]`.
fn case_51(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::cell::size_of(&crate::sheet::cell::Block::new(2, 3, 4, 4)?),
    )?;
    rt::digest::reply(&got);
    let want: Int = 6;
    rt::row_value(got, want)
}

/// Arguments of `sheet.cell.a_name_is_read_as_its_cell` drawn from its parameters' types.
fn draw_52(m: &mut Machine, draw: &mut Draw<'_>) -> R<Body<Machine>> {
    let a0 = crate::draw::cell(m, draw)?;
    Ok(
        Box::new(move |m: &mut Machine| crate::sheet::cell::a_name_is_read_as_its_cell(
            m,
            a0,
        )),
    )
}

/// `sheet.circle.through case[0]`.
fn case_53(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::circle::through(
            &crate::sheet::cell::Cell::new(1, 1)?,
            &rt::map_of(
                vec![
                    (
                        crate::sheet::cell::Cell::new(1, 1)?,
                        BTreeSet::from([crate::sheet::cell::Cell::new(1, 1)?]),
                    ),
                ],
            ),
        ),
    )?;
    rt::digest::reply(&got);
    let want: Vec<crate::sheet::cell::Cell> = vec![crate::sheet::cell::Cell::new(1, 1)?];
    rt::row_value(got, want)
}

/// `sheet.circle.through case[1]`.
fn case_54(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::circle::through(
            &crate::sheet::cell::Cell::new(1, 1)?,
            &rt::map_of(
                vec![
                    (
                        crate::sheet::cell::Cell::new(1, 1)?,
                        BTreeSet::from([crate::sheet::cell::Cell::new(2, 1)?]),
                    ),
                    (
                        crate::sheet::cell::Cell::new(2, 1)?,
                        BTreeSet::from([crate::sheet::cell::Cell::new(1, 1)?]),
                    ),
                ],
            ),
        ),
    )?;
    rt::digest::reply(&got);
    let want: Vec<crate::sheet::cell::Cell> = vec![
        crate::sheet::cell::Cell::new(1, 1)?,
        crate::sheet::cell::Cell::new(2, 1)?,
    ];
    rt::row_value(got, want)
}

/// `sheet.circle.through case[2]`.
fn case_55(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::circle::through(
            &crate::sheet::cell::Cell::new(1, 1)?,
            &rt::map_of(
                vec![
                    (
                        crate::sheet::cell::Cell::new(1, 1)?,
                        BTreeSet::from([crate::sheet::cell::Cell::new(2, 1)?]),
                    ),
                    (
                        crate::sheet::cell::Cell::new(2, 1)?,
                        BTreeSet::from([crate::sheet::cell::Cell::new(2, 1)?]),
                    ),
                ],
            ),
        ),
    )?;
    rt::digest::reply(&got);
    let want: Vec<crate::sheet::cell::Cell> = Vec::<crate::sheet::cell::Cell>::new();
    rt::row_value(got, want)
}

/// `sheet.circle.through case[3]`.
fn case_56(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::circle::through(
            &crate::sheet::cell::Cell::new(1, 1)?,
            &BTreeMap::<
                crate::sheet::cell::Cell,
                BTreeSet<crate::sheet::cell::Cell>,
            >::new(),
        ),
    )?;
    rt::digest::reply(&got);
    let want: Vec<crate::sheet::cell::Cell> = Vec::<crate::sheet::cell::Cell>::new();
    rt::row_value(got, want)
}

/// `sheet.command.line_named case[0]`.
fn case_57(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::command::line_named("3"))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::cell::Line> = Opt::Some(
        crate::sheet::cell::Line::new_row(3)?,
    );
    rt::row_value(got, want)
}

/// `sheet.command.line_named case[1]`.
fn case_58(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::command::line_named("b"))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::cell::Line> = Opt::Some(
        crate::sheet::cell::Line::new_col(2)?,
    );
    rt::row_value(got, want)
}

/// `sheet.command.line_named case[2]`.
fn case_59(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::command::line_named("B3"))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::cell::Line> = Opt::None;
    rt::row_value(got, want)
}

/// `sheet.command.line_named case[3]`.
fn case_60(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::command::line_named(""))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::cell::Line> = Opt::None;
    rt::row_value(got, want)
}

/// `sheet.command.command case[0]`.
fn case_61(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::command::command("=A1 + 1"))?;
    rt::digest::reply(&got);
    let want: crate::sheet::command::Command = crate::sheet::command::Command::Ask {
        formula: String::from("=A1 + 1"),
    };
    rt::row_value(got, want)
}

/// `sheet.command.command case[1]`.
fn case_62(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::command::command("put B2 =A1 * 2"))?;
    rt::digest::reply(&got);
    let want: crate::sheet::command::Command = crate::sheet::command::Command::Put {
        at: crate::sheet::cell::Cell::new(2, 2)?,
        typed: String::from("=A1 * 2"),
    };
    rt::row_value(got, want)
}

/// `sheet.command.command case[2]`.
fn case_63(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::command::command("put B2"))?;
    rt::digest::reply(&got);
    let want: crate::sheet::command::Command = crate::sheet::command::Command::Put {
        at: crate::sheet::cell::Cell::new(2, 2)?,
        typed: String::from(""),
    };
    rt::row_value(got, want)
}

/// `sheet.command.command case[3]`.
fn case_64(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::command::command("insert 3"))?;
    rt::digest::reply(&got);
    let want: crate::sheet::command::Command = crate::sheet::command::Command::Insert {
        line: crate::sheet::cell::Line::new_row(3)?,
    };
    rt::row_value(got, want)
}

/// `sheet.command.command case[4]`.
fn case_65(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::command::command("delete b"))?;
    rt::digest::reply(&got);
    let want: crate::sheet::command::Command = crate::sheet::command::Command::Delete {
        line: crate::sheet::cell::Line::new_col(2)?,
    };
    rt::row_value(got, want)
}

/// `sheet.command.command case[5]`.
fn case_66(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::command::command("undo"))?;
    rt::digest::reply(&got);
    let want: crate::sheet::command::Command = crate::sheet::command::Command::Undo;
    rt::row_value(got, want)
}

/// `sheet.command.command case[6]`.
fn case_67(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::command::command("redo"))?;
    rt::digest::reply(&got);
    let want: crate::sheet::command::Command = crate::sheet::command::Command::Redo;
    rt::row_value(got, want)
}

/// `sheet.command.command case[7]`.
fn case_68(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::command::command("put A0 1"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NotAnEdit", vec![String::from("put A0 1").show()])
}

/// `sheet.command.command case[8]`.
fn case_69(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::command::command("insert"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NotAnEdit", vec![String::from("insert").show()])
}

/// `sheet.command.command case[9]`.
fn case_70(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::command::command("insert 3 4"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NotAnEdit", vec![String::from("insert 3 4").show()])
}

/// `sheet.command.command case[10]`.
fn case_71(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::command::command("undo it"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NotAnEdit", vec![String::from("undo it").show()])
}

/// `sheet.command.command case[11]`.
fn case_72(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::command::command(""))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "NotAnEdit", vec![String::from("").show()])
}

/// `sheet.content.read case[0]`.
fn case_78(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::content::read(""))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::content::Content> = Opt::None;
    rt::row_value(got, want)
}

/// `sheet.content.read case[1]`.
fn case_79(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::content::read("1.50"))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::content::Content> = Opt::Some(crate::sheet::content::Content::Figure {
        is: crate::sheet::number::Literal::new(150, Some(2))?,
    });
    rt::row_value(got, want)
}

/// `sheet.content.read case[2]`.
fn case_80(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::content::read("20%"))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::content::Content> = Opt::Some(crate::sheet::content::Content::Figure {
        is: crate::sheet::number::Literal::new(20, Some(2))?,
    });
    rt::row_value(got, want)
}

/// `sheet.content.read case[3]`.
fn case_81(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::content::read("true"))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::content::Content> = Opt::Some(crate::sheet::content::Content::Answer {
        is: true,
    });
    rt::row_value(got, want)
}

/// `sheet.content.read case[4]`.
fn case_82(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::content::read("two"))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::content::Content> = Opt::Some(crate::sheet::content::Content::Words {
        is: String::from("two"),
    });
    rt::row_value(got, want)
}

/// `sheet.content.read case[5]`.
fn case_83(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::content::read(" two "))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::content::Content> = Opt::Some(crate::sheet::content::Content::Words {
        is: String::from(" two "),
    });
    rt::row_value(got, want)
}

/// `sheet.content.read case[6]`.
fn case_84(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::content::read("'12"))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::content::Content> = Opt::Some(crate::sheet::content::Content::Words {
        is: String::from("12"),
    });
    rt::row_value(got, want)
}

/// `sheet.content.read case[7]`.
fn case_85(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::content::read("'"))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::content::Content> = Opt::Some(crate::sheet::content::Content::Words {
        is: String::from(""),
    });
    rt::row_value(got, want)
}

/// `sheet.content.read case[8]`.
fn case_86(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::content::read("="))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::content::Content> = Opt::Some(crate::sheet::content::Content::Unread {
        typed: String::from("="),
    });
    rt::row_value(got, want)
}

/// `sheet.content.read case[9]`.
fn case_87(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::content::read("=1+"))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::content::Content> = Opt::Some(crate::sheet::content::Content::Unread {
        typed: String::from("=1+"),
    });
    rt::row_value(got, want)
}

/// `sheet.content.read case[10]`.
fn case_88(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::content::read("= b2 "))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::content::Content> = Opt::Some(crate::sheet::content::Content::Formula {
        is: crate::sheet::formula::Expr::At {
            cell: crate::sheet::formula::Ref::new(2, 2, None, None)?,
        },
    });
    rt::row_value(got, want)
}

/// `sheet.content.text case[0]`.
fn case_89(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::content::text(
            &(crate::sheet::content::Content::Words {
                is: String::from("12"),
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("'12");
    rt::row_value(got, want)
}

/// `sheet.content.text case[1]`.
fn case_90(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::content::text(
            &(crate::sheet::content::Content::Words {
                is: String::from("'12"),
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("''12");
    rt::row_value(got, want)
}

/// `sheet.content.text case[2]`.
fn case_91(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::content::text(
            &(crate::sheet::content::Content::Words {
                is: String::from(""),
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("'");
    rt::row_value(got, want)
}

/// `sheet.content.text case[3]`.
fn case_92(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::content::text(
            &(crate::sheet::content::Content::Words {
                is: String::from("two"),
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("two");
    rt::row_value(got, want)
}

/// `sheet.content.text case[4]`.
fn case_93(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::content::text(
            &(crate::sheet::content::Content::Figure {
                is: crate::sheet::number::Literal::new(-150, Some(2))?,
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("-1.50");
    rt::row_value(got, want)
}

/// `sheet.csv.field case[0]`.
fn case_94(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::csv::field("a b"))?;
    rt::digest::reply(&got);
    let want: String = String::from("a b");
    rt::row_value(got, want)
}

/// `sheet.csv.field case[1]`.
fn case_95(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::csv::field("a,b"))?;
    rt::digest::reply(&got);
    let want: String = String::from("\"a,b\"");
    rt::row_value(got, want)
}

/// `sheet.csv.field case[2]`.
fn case_96(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::csv::field("\""))?;
    rt::digest::reply(&got);
    let want: String = String::from("\"\"\"\"");
    rt::row_value(got, want)
}

/// `sheet.csv.field case[3]`.
fn case_97(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::csv::field("a\nb"))?;
    rt::digest::reply(&got);
    let want: String = String::from("\"a\nb\"");
    rt::row_value(got, want)
}

/// `sheet.csv.field case[4]`.
fn case_98(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::csv::field("a\r"))?;
    rt::digest::reply(&got);
    let want: String = String::from("\"a\r\"");
    rt::row_value(got, want)
}

/// `sheet.csv.field case[5]`.
fn case_99(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::csv::field(""))?;
    rt::digest::reply(&got);
    let want: String = String::from("");
    rt::row_value(got, want)
}

/// `sheet.csv.write case[0]`.
fn case_100(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::csv::write(
            &[
                vec![String::from("a"), String::from("b")],
                vec![String::from("c")],
                Vec::<String>::new(),
            ],
        ),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("a,b\r\nc,\r\n,\r\n");
    rt::row_value(got, want)
}

/// `sheet.csv.write case[1]`.
fn case_101(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::csv::write(&[vec![String::from("")], Vec::<String>::new()]),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("\r\n\r\n");
    rt::row_value(got, want)
}

/// `sheet.csv.write case[2]`.
fn case_102(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::csv::write(&Vec::<Vec<String>>::new()))?;
    rt::digest::reply(&got);
    let want: String = String::from("");
    rt::row_value(got, want)
}

/// `sheet.csv.read case[0]`.
fn case_103(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::csv::read("a,b\r\nc,d\r\n"))?;
    rt::digest::reply(&got);
    let want: Vec<Vec<String>> = vec![
        vec![String::from("a"), String::from("b")],
        vec![String::from("c"), String::from("d")],
    ];
    rt::row_value(got, want)
}

/// `sheet.csv.read case[1]`.
fn case_104(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::csv::read("a,b\nc,d"))?;
    rt::digest::reply(&got);
    let want: Vec<Vec<String>> = vec![
        vec![String::from("a"), String::from("b")],
        vec![String::from("c"), String::from("d")],
    ];
    rt::row_value(got, want)
}

/// `sheet.csv.read case[2]`.
fn case_105(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::csv::read("\"a,\"\"b\"\"\nc\",d"))?;
    rt::digest::reply(&got);
    let want: Vec<Vec<String>> = vec![
        vec![String::from("a,\"b\"\nc"), String::from("d")],
    ];
    rt::row_value(got, want)
}

/// `sheet.csv.read case[3]`.
fn case_106(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::csv::read("\"\",\"x\""))?;
    rt::digest::reply(&got);
    let want: Vec<Vec<String>> = vec![vec![String::from(""), String::from("x")]];
    rt::row_value(got, want)
}

/// `sheet.csv.read case[4]`.
fn case_107(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::csv::read("\"\""))?;
    rt::digest::reply(&got);
    let want: Vec<Vec<String>> = vec![vec![String::from("")]];
    rt::row_value(got, want)
}

/// `sheet.csv.read case[5]`.
fn case_108(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::csv::read("\"\"\"\""))?;
    rt::digest::reply(&got);
    let want: Vec<Vec<String>> = vec![vec![String::from("\"")]];
    rt::row_value(got, want)
}

/// `sheet.csv.read case[6]`.
fn case_109(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::csv::read(" a , b "))?;
    rt::digest::reply(&got);
    let want: Vec<Vec<String>> = vec![vec![String::from(" a "), String::from(" b ")]];
    rt::row_value(got, want)
}

/// `sheet.csv.read case[7]`.
fn case_110(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::csv::read("a,\n\n,b"))?;
    rt::digest::reply(&got);
    let want: Vec<Vec<String>> = vec![
        vec![String::from("a"), String::from("")],
        vec![String::from("")],
        vec![String::from(""), String::from("b")],
    ];
    rt::row_value(got, want)
}

/// `sheet.csv.read case[8]`.
fn case_111(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::csv::read("\n"))?;
    rt::digest::reply(&got);
    let want: Vec<Vec<String>> = vec![vec![String::from("")]];
    rt::row_value(got, want)
}

/// `sheet.csv.read case[9]`.
fn case_112(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::csv::read(""))?;
    rt::digest::reply(&got);
    let want: Vec<Vec<String>> = Vec::<Vec<String>>::new();
    rt::row_value(got, want)
}

/// `sheet.csv.read case[10]`.
fn case_113(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::csv::read("a"))?;
    rt::digest::reply(&got);
    let want: Vec<Vec<String>> = vec![vec![String::from("a")]];
    rt::row_value(got, want)
}

/// `sheet.csv.read case[11]`.
fn case_114(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::csv::read("a,"))?;
    rt::digest::reply(&got);
    let want: Vec<Vec<String>> = vec![vec![String::from("a"), String::from("")]];
    rt::row_value(got, want)
}

/// `sheet.csv.read case[12]`.
fn case_115(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::csv::read("a\"b\""))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "BadCsv", vec![1_i128.show()])
}

/// `sheet.csv.read case[13]`.
fn case_116(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::csv::read("a\n\"b\"c"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "BadCsv", vec![2_i128.show()])
}

/// `sheet.csv.read case[14]`.
fn case_117(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::csv::read("a\n\"b"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "BadCsv", vec![2_i128.show()])
}

/// `sheet.formula.func_named case[0]`.
fn case_118(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::formula::func_named("sum"))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::formula::Func> = Opt::Some(
        crate::sheet::formula::Func::Sum,
    );
    rt::row_value(got, want)
}

/// `sheet.formula.func_named case[1]`.
fn case_119(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::formula::func_named("Average"))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::formula::Func> = Opt::Some(
        crate::sheet::formula::Func::Average,
    );
    rt::row_value(got, want)
}

/// `sheet.formula.func_named case[2]`.
fn case_120(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::formula::func_named("SUMS"))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::formula::Func> = Opt::None;
    rt::row_value(got, want)
}

/// `sheet.formula.is_name case[0]`.
fn case_121(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::formula::is_name("tax"))?;
    rt::digest::reply(&got);
    let want: bool = true;
    rt::row_value(got, want)
}

/// `sheet.formula.is_name case[1]`.
fn case_122(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::formula::is_name("x"))?;
    rt::digest::reply(&got);
    let want: bool = true;
    rt::row_value(got, want)
}

/// `sheet.formula.is_name case[2]`.
fn case_123(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::formula::is_name("azAZ_.09"))?;
    rt::digest::reply(&got);
    let want: bool = true;
    rt::row_value(got, want)
}

/// `sheet.formula.is_name case[3]`.
fn case_124(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::formula::is_name("A1"))?;
    rt::digest::reply(&got);
    let want: bool = false;
    rt::row_value(got, want)
}

/// `sheet.formula.is_name case[4]`.
fn case_125(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::formula::is_name("TRUE"))?;
    rt::digest::reply(&got);
    let want: bool = false;
    rt::row_value(got, want)
}

/// `sheet.formula.is_name case[5]`.
fn case_126(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::formula::is_name("1st"))?;
    rt::digest::reply(&got);
    let want: bool = false;
    rt::row_value(got, want)
}

/// `sheet.formula.is_name case[6]`.
fn case_127(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::formula::is_name("9th"))?;
    rt::digest::reply(&got);
    let want: bool = false;
    rt::row_value(got, want)
}

/// `sheet.formula.is_name case[7]`.
fn case_128(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::formula::is_name(""))?;
    rt::digest::reply(&got);
    let want: bool = false;
    rt::row_value(got, want)
}

/// `sheet.formula.is_name case[8]`.
fn case_129(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::formula::is_name("é"))?;
    rt::digest::reply(&got);
    let want: bool = false;
    rt::row_value(got, want)
}

/// `sheet.formula.is_name case[9]`.
fn case_130(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::formula::is_name("a`"))?;
    rt::digest::reply(&got);
    let want: bool = false;
    rt::row_value(got, want)
}

/// `sheet.formula.is_name case[10]`.
fn case_131(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::formula::is_name("a{"))?;
    rt::digest::reply(&got);
    let want: bool = false;
    rt::row_value(got, want)
}

/// `sheet.formula.is_name case[11]`.
fn case_132(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::formula::is_name("a["))?;
    rt::digest::reply(&got);
    let want: bool = false;
    rt::row_value(got, want)
}

/// `sheet.formula.is_name case[12]`.
fn case_133(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::formula::is_name("a:"))?;
    rt::digest::reply(&got);
    let want: bool = false;
    rt::row_value(got, want)
}

/// `sheet.formula.between case[0]`.
fn case_134(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::formula::between(
            &crate::sheet::formula::Ref::new(2, 2, Some(true), None)?,
            &crate::sheet::formula::Ref::new(1, 1, None, None)?,
        ),
    )?;
    rt::digest::reply(&got);
    let want: crate::sheet::formula::Corners = crate::sheet::formula::Corners {
        from: crate::sheet::formula::Ref::new(1, 1, None, None)?,
        to: crate::sheet::formula::Ref::new(2, 2, Some(true), None)?,
    };
    rt::row_value(got, want)
}

/// `sheet.formula.between case[1]`.
fn case_135(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::formula::between(
            &crate::sheet::formula::Ref::new(1, 2, None, Some(true))?,
            &crate::sheet::formula::Ref::new(2, 1, None, None)?,
        ),
    )?;
    rt::digest::reply(&got);
    let want: crate::sheet::formula::Corners = crate::sheet::formula::Corners {
        from: crate::sheet::formula::Ref::new(1, 1, None, None)?,
        to: crate::sheet::formula::Ref::new(2, 2, None, Some(true))?,
    };
    rt::row_value(got, want)
}

/// Arguments of `sheet.laws.filled_in_any_order` drawn from its parameters' types.
fn draw_140(m: &mut Machine, draw: &mut Draw<'_>) -> R<Body<Machine>> {
    let a0 = crate::draw::map_spot_typed(m, draw)?;
    Ok(Box::new(move |m: &mut Machine| crate::sheet::laws::filled_in_any_order(m, a0)))
}

/// Arguments of `sheet.laws.saved_and_opened_again` drawn from its parameters' types.
fn draw_141(m: &mut Machine, draw: &mut Draw<'_>) -> R<Body<Machine>> {
    let a0 = crate::draw::map_spot_typed(m, draw)?;
    Ok(
        Box::new(move |m: &mut Machine| crate::sheet::laws::saved_and_opened_again(
            m,
            a0,
        )),
    )
}

/// `sheet.number.quotient case[0]`.
fn case_142(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::number::quotient(0, 7))?;
    rt::digest::reply(&got);
    let want: Int = 0;
    rt::row_value(got, want)
}

/// `sheet.number.quotient case[1]`.
fn case_143(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::number::quotient(6, 7))?;
    rt::digest::reply(&got);
    let want: Int = 0;
    rt::row_value(got, want)
}

/// `sheet.number.quotient case[2]`.
fn case_144(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::number::quotient(7, 7))?;
    rt::digest::reply(&got);
    let want: Int = 1;
    rt::row_value(got, want)
}

/// `sheet.number.quotient case[3]`.
fn case_145(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::number::quotient(100, 7))?;
    rt::digest::reply(&got);
    let want: Int = 14;
    rt::row_value(got, want)
}

/// `sheet.number.quotient case[4]`.
fn case_146(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::number::quotient(1000000000000000000_i128, 3))?;
    rt::digest::reply(&got);
    let want: Int = 333333333333333333_i128;
    rt::row_value(got, want)
}

/// `sheet.number.quotient case[5]`.
fn case_147(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::number::quotient(
            1000000000000000000000000000000000000_i128,
            1000000000000000000_i128,
        ),
    )?;
    rt::digest::reply(&got);
    let want: Int = 1000000000000000000_i128;
    rt::row_value(got, want)
}

/// `sheet.number.common case[0]`.
fn case_148(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::number::common(12, 18))?;
    rt::digest::reply(&got);
    let want: Int = 6;
    rt::row_value(got, want)
}

/// `sheet.number.common case[1]`.
fn case_149(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::number::common(0, 5))?;
    rt::digest::reply(&got);
    let want: Int = 5;
    rt::row_value(got, want)
}

/// `sheet.number.common case[2]`.
fn case_150(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::number::common(7, 1))?;
    rt::digest::reply(&got);
    let want: Int = 1;
    rt::row_value(got, want)
}

/// `sheet.number.ratio case[0]`.
fn case_151(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::number::ratio(6, 4))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::number::Number> = Opt::Some(
        crate::sheet::number::Number::new(3, Some(2))?,
    );
    rt::row_value(got, want)
}

/// `sheet.number.ratio case[1]`.
fn case_152(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::number::ratio(-6, 3))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::number::Number> = Opt::Some(
        crate::sheet::number::Number::new(-2, None)?,
    );
    rt::row_value(got, want)
}

/// `sheet.number.ratio case[2]`.
fn case_153(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::number::ratio(0, 9))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::number::Number> = Opt::Some(
        crate::sheet::number::Number::new(0, None)?,
    );
    rt::row_value(got, want)
}

/// `sheet.number.ratio case[3]`.
fn case_154(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::number::ratio(1000000000000000001_i128, 1))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::number::Number> = Opt::None;
    rt::row_value(got, want)
}

/// `sheet.number.ratio case[4]`.
fn case_155(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::number::ratio(2000000000000000000_i128, 2))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::number::Number> = Opt::Some(
        crate::sheet::number::Number::new(1000000000000000000_i128, None)?,
    );
    rt::row_value(got, want)
}

/// `sheet.number.ratio case[5]`.
fn case_156(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::number::ratio(1, 1000000000000000000_i128))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::number::Number> = Opt::Some(
        crate::sheet::number::Number::new(1, Some(1000000000000000000_i128))?,
    );
    rt::row_value(got, want)
}

/// `sheet.number.ratio case[6]`.
fn case_157(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::number::ratio(1, 1000000000000000001_i128))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::number::Number> = Opt::None;
    rt::row_value(got, want)
}

/// `sheet.number.raise case[0]`.
fn case_158(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::number::raise(&crate::sheet::number::Number::new(2, None)?, 10),
    )?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::number::Number> = Opt::Some(
        crate::sheet::number::Number::new(1024, None)?,
    );
    rt::row_value(got, want)
}

/// `sheet.number.raise case[1]`.
fn case_159(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::number::raise(&crate::sheet::number::Number::new(2, Some(3))?, 3),
    )?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::number::Number> = Opt::Some(
        crate::sheet::number::Number::new(8, Some(27))?,
    );
    rt::row_value(got, want)
}

/// `sheet.number.raise case[2]`.
fn case_160(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::number::raise(
            &crate::sheet::number::Number::new(-1, None)?,
            1000000001,
        ),
    )?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::number::Number> = Opt::Some(
        crate::sheet::number::Number::new(-1, None)?,
    );
    rt::row_value(got, want)
}

/// `sheet.number.raise case[3]`.
fn case_161(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::number::raise(
            &crate::sheet::number::Number::new(1, None)?,
            1000000000,
        ),
    )?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::number::Number> = Opt::Some(
        crate::sheet::number::Number::new(1, None)?,
    );
    rt::row_value(got, want)
}

/// `sheet.number.raise case[4]`.
fn case_162(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::number::raise(&crate::sheet::number::Number::new(10, None)?, 19),
    )?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::number::Number> = Opt::None;
    rt::row_value(got, want)
}

/// `sheet.number.raise case[5]`.
fn case_163(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::number::raise(&crate::sheet::number::Number::new(10, None)?, 40),
    )?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::number::Number> = Opt::None;
    rt::row_value(got, want)
}

/// `sheet.number.raise case[6]`.
fn case_164(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::number::raise(&crate::sheet::number::Number::new(0, None)?, 0),
    )?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::number::Number> = Opt::Some(
        crate::sheet::number::Number::new(1, None)?,
    );
    rt::row_value(got, want)
}

/// `sheet.number.raise case[7]`.
fn case_165(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::number::raise(&crate::sheet::number::Number::new(5, None)?, 0),
    )?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::number::Number> = Opt::Some(
        crate::sheet::number::Number::new(1, None)?,
    );
    rt::row_value(got, want)
}

/// `sheet.number.round case[0]`.
fn case_166(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::number::round(&crate::sheet::number::Number::new(5, Some(2))?, 0),
    )?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::number::Number> = Opt::Some(
        crate::sheet::number::Number::new(3, None)?,
    );
    rt::row_value(got, want)
}

/// `sheet.number.round case[1]`.
fn case_167(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::number::round(&crate::sheet::number::Number::new(-5, Some(2))?, 0),
    )?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::number::Number> = Opt::Some(
        crate::sheet::number::Number::new(-3, None)?,
    );
    rt::row_value(got, want)
}

/// `sheet.number.round case[2]`.
fn case_168(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::number::round(&crate::sheet::number::Number::new(1, Some(3))?, 2),
    )?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::number::Number> = Opt::Some(
        crate::sheet::number::Number::new(33, Some(100))?,
    );
    rt::row_value(got, want)
}

/// `sheet.number.round case[3]`.
fn case_169(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::number::round(
            &crate::sheet::number::Number::new(6263, Some(10))?,
            -3,
        ),
    )?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::number::Number> = Opt::Some(
        crate::sheet::number::Number::new(1000, None)?,
    );
    rt::row_value(got, want)
}

/// `sheet.number.written case[0]`.
fn case_170(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::number::written(150, 2))?;
    rt::digest::reply(&got);
    let want: String = String::from("1.50");
    rt::row_value(got, want)
}

/// `sheet.number.written case[1]`.
fn case_171(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::number::written(-5, 1))?;
    rt::digest::reply(&got);
    let want: String = String::from("-0.5");
    rt::row_value(got, want)
}

/// `sheet.number.written case[2]`.
fn case_172(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::number::written(7, 0))?;
    rt::digest::reply(&got);
    let want: String = String::from("7");
    rt::row_value(got, want)
}

/// `sheet.number.written case[3]`.
fn case_173(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::number::written(0, 3))?;
    rt::digest::reply(&got);
    let want: String = String::from("0.000");
    rt::row_value(got, want)
}

/// `sheet.number.text case[0]`.
fn case_174(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::number::text(&crate::sheet::number::Number::new(3, Some(2))?),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("1.5");
    rt::row_value(got, want)
}

/// `sheet.number.text case[1]`.
fn case_175(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::number::text(&crate::sheet::number::Number::new(1, Some(3))?),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("0.3333333333");
    rt::row_value(got, want)
}

/// `sheet.number.text case[2]`.
fn case_176(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::number::text(&crate::sheet::number::Number::new(-2, Some(3))?),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("-0.6666666667");
    rt::row_value(got, want)
}

/// `sheet.number.text case[3]`.
fn case_177(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::number::text(&crate::sheet::number::Number::new(-7, None)?),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("-7");
    rt::row_value(got, want)
}

/// `sheet.number.text case[4]`.
fn case_178(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::number::text(
            &crate::sheet::number::Number::new(1, Some(1000000000000_i128))?,
        ),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("0");
    rt::row_value(got, want)
}

/// `sheet.number.unsigned case[0]`.
fn case_179(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::number::unsigned("12"))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::number::Literal> = Opt::Some(
        crate::sheet::number::Literal::new(12, None)?,
    );
    rt::row_value(got, want)
}

/// `sheet.number.unsigned case[1]`.
fn case_180(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::number::unsigned("1.50"))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::number::Literal> = Opt::Some(
        crate::sheet::number::Literal::new(150, Some(2))?,
    );
    rt::row_value(got, want)
}

/// `sheet.number.unsigned case[2]`.
fn case_181(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::number::unsigned(".5"))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::number::Literal> = Opt::Some(
        crate::sheet::number::Literal::new(5, Some(1))?,
    );
    rt::row_value(got, want)
}

/// `sheet.number.unsigned case[3]`.
fn case_182(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::number::unsigned("1."))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::number::Literal> = Opt::Some(
        crate::sheet::number::Literal::new(1, None)?,
    );
    rt::row_value(got, want)
}

/// `sheet.number.unsigned case[4]`.
fn case_183(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::number::unsigned("007"))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::number::Literal> = Opt::Some(
        crate::sheet::number::Literal::new(7, None)?,
    );
    rt::row_value(got, want)
}

/// `sheet.number.unsigned case[5]`.
fn case_184(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::number::unsigned("0.000000000000000001"))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::number::Literal> = Opt::Some(
        crate::sheet::number::Literal::new(1, Some(18))?,
    );
    rt::row_value(got, want)
}

/// `sheet.number.unsigned case[6]`.
fn case_185(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::number::unsigned("."))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::number::Literal> = Opt::None;
    rt::row_value(got, want)
}

/// `sheet.number.unsigned case[7]`.
fn case_186(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::number::unsigned(""))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::number::Literal> = Opt::None;
    rt::row_value(got, want)
}

/// `sheet.number.unsigned case[8]`.
fn case_187(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::number::unsigned("1.2.3"))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::number::Literal> = Opt::None;
    rt::row_value(got, want)
}

/// `sheet.number.unsigned case[9]`.
fn case_188(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::number::unsigned("1e3"))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::number::Literal> = Opt::None;
    rt::row_value(got, want)
}

/// `sheet.number.unsigned case[10]`.
fn case_189(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::number::unsigned("1:"))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::number::Literal> = Opt::None;
    rt::row_value(got, want)
}

/// `sheet.number.unsigned case[11]`.
fn case_190(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::number::unsigned("0.0000000000000000001"))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::number::Literal> = Opt::None;
    rt::row_value(got, want)
}

/// `sheet.number.unsigned case[12]`.
fn case_191(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::number::unsigned("1234567890123456789"))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::number::Literal> = Opt::None;
    rt::row_value(got, want)
}

/// `sheet.number.read case[0]`.
fn case_192(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::number::read("-3.5"))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::number::Literal> = Opt::Some(
        crate::sheet::number::Literal::new(-35, Some(1))?,
    );
    rt::row_value(got, want)
}

/// `sheet.number.read case[1]`.
fn case_193(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::number::read("+3"))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::number::Literal> = Opt::Some(
        crate::sheet::number::Literal::new(3, None)?,
    );
    rt::row_value(got, want)
}

/// `sheet.number.read case[2]`.
fn case_194(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::number::read(" 12% "))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::number::Literal> = Opt::Some(
        crate::sheet::number::Literal::new(12, Some(2))?,
    );
    rt::row_value(got, want)
}

/// `sheet.number.read case[3]`.
fn case_195(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::number::read("-"))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::number::Literal> = Opt::None;
    rt::row_value(got, want)
}

/// `sheet.number.read case[4]`.
fn case_196(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::number::read("--3"))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::number::Literal> = Opt::None;
    rt::row_value(got, want)
}

/// `sheet.number.read case[5]`.
fn case_197(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::number::read("%"))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::number::Literal> = Opt::None;
    rt::row_value(got, want)
}

/// `sheet.number.read case[6]`.
fn case_198(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::number::read("0.00000000000000001%"))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::number::Literal> = Opt::None;
    rt::row_value(got, want)
}

/// `sheet.reader.words case[0]`.
fn case_199(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::reader::words("1.5+a1"))?;
    rt::digest::reply(&got);
    let want: Vec<crate::sheet::reader::Word> = vec![
        crate::sheet::reader::Word::new_figure(
            crate::sheet::number::Literal::new(15, Some(1))?,
        )?,
        crate::sheet::reader::Word::Mark {
            is: String::from("+"),
        },
        crate::sheet::reader::Word::Letters {
            is: String::from("a1"),
        },
    ];
    rt::row_value(got, want)
}

/// `sheet.reader.words case[1]`.
fn case_200(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::reader::words("\"a \"\"b\"\"\"&\"\""))?;
    rt::digest::reply(&got);
    let want: Vec<crate::sheet::reader::Word> = vec![
        crate::sheet::reader::Word::Quoted {
            is: String::from("a \"b\""),
        },
        crate::sheet::reader::Word::Mark {
            is: String::from("&"),
        },
        crate::sheet::reader::Word::Quoted {
            is: String::from(""),
        },
    ];
    rt::row_value(got, want)
}

/// `sheet.reader.words case[2]`.
fn case_201(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::reader::words("#REF! <> 2"))?;
    rt::digest::reply(&got);
    let want: Vec<crate::sheet::reader::Word> = vec![
        crate::sheet::reader::Word::Wrong {
            code: crate::sheet::formula::Code::NoRef,
        },
        crate::sheet::reader::Word::Mark {
            is: String::from("<>"),
        },
        crate::sheet::reader::Word::new_figure(
            crate::sheet::number::Literal::new(2, None)?,
        )?,
    ];
    rt::row_value(got, want)
}

/// `sheet.reader.words case[3]`.
fn case_202(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::reader::words(""))?;
    rt::digest::reply(&got);
    let want: Vec<crate::sheet::reader::Word> = Vec::<crate::sheet::reader::Word>::new();
    rt::row_value(got, want)
}

/// `sheet.reader.reference case[0]`.
fn case_203(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::reader::reference("b3"))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::formula::Ref> = Opt::Some(
        crate::sheet::formula::Ref::new(3, 2, None, None)?,
    );
    rt::row_value(got, want)
}

/// `sheet.reader.reference case[1]`.
fn case_204(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::reader::reference("$B$3"))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::formula::Ref> = Opt::Some(
        crate::sheet::formula::Ref::new(3, 2, Some(true), Some(true))?,
    );
    rt::row_value(got, want)
}

/// `sheet.reader.reference case[2]`.
fn case_205(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::reader::reference("B$3"))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::formula::Ref> = Opt::Some(
        crate::sheet::formula::Ref::new(3, 2, Some(true), None)?,
    );
    rt::row_value(got, want)
}

/// `sheet.reader.reference case[3]`.
fn case_206(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::reader::reference("$B3"))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::formula::Ref> = Opt::Some(
        crate::sheet::formula::Ref::new(3, 2, None, Some(true))?,
    );
    rt::row_value(got, want)
}

/// `sheet.reader.reference case[4]`.
fn case_207(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::reader::reference("$$B3"))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::formula::Ref> = Opt::None;
    rt::row_value(got, want)
}

/// `sheet.reader.reference case[5]`.
fn case_208(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::reader::reference("B3$"))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::formula::Ref> = Opt::None;
    rt::row_value(got, want)
}

/// `sheet.reader.reference case[6]`.
fn case_209(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::reader::reference("B"))?;
    rt::digest::reply(&got);
    let want: Opt<crate::sheet::formula::Ref> = Opt::None;
    rt::row_value(got, want)
}

/// `sheet.reader.read case[0]`.
fn case_210(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::reader::read("1 + 2*3"))?;
    rt::digest::reply(&got);
    let want: crate::sheet::formula::Expr = crate::sheet::formula::Expr::Two {
        op: crate::sheet::formula::Op::Reckon {
            by: crate::sheet::formula::Reckoning::Plus,
        },
        left: Box::new(
            crate::sheet::formula::Expr::new_amount(
                crate::sheet::number::Literal::new(1, None)?,
            )?,
        ),
        right: Box::new(crate::sheet::formula::Expr::Two {
            op: crate::sheet::formula::Op::Reckon {
                by: crate::sheet::formula::Reckoning::Times,
            },
            left: Box::new(
                crate::sheet::formula::Expr::new_amount(
                    crate::sheet::number::Literal::new(2, None)?,
                )?,
            ),
            right: Box::new(
                crate::sheet::formula::Expr::new_amount(
                    crate::sheet::number::Literal::new(3, None)?,
                )?,
            ),
        }),
    };
    rt::row_value(got, want)
}

/// `sheet.reader.read case[1]`.
fn case_211(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::reader::read("-2^2"))?;
    rt::digest::reply(&got);
    let want: crate::sheet::formula::Expr = crate::sheet::formula::Expr::Two {
        op: crate::sheet::formula::Op::Reckon {
            by: crate::sheet::formula::Reckoning::Power,
        },
        left: Box::new(crate::sheet::formula::Expr::Negated {
            of: Box::new(
                crate::sheet::formula::Expr::new_amount(
                    crate::sheet::number::Literal::new(2, None)?,
                )?,
            ),
        }),
        right: Box::new(
            crate::sheet::formula::Expr::new_amount(
                crate::sheet::number::Literal::new(2, None)?,
            )?,
        ),
    };
    rt::row_value(got, want)
}

/// `sheet.reader.read case[2]`.
fn case_212(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::reader::read("sum(b2:a1, tax)"))?;
    rt::digest::reply(&got);
    let want: crate::sheet::formula::Expr = crate::sheet::formula::Expr::Call {
        func: crate::sheet::formula::Func::Sum,
        args: vec![
            crate::sheet::formula::Expr::new_many(
                crate::sheet::formula::between(
                    &crate::sheet::formula::Ref::new(2, 2, None, None)?,
                    &crate::sheet::formula::Ref::new(1, 1, None, None)?,
                )?,
            )?,
            crate::sheet::formula::Expr::new_named(String::from("tax"))?,
        ],
    };
    rt::row_value(got, want)
}

/// `sheet.reader.read case[3]`.
fn case_213(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::reader::read("SUM()"))?;
    rt::digest::reply(&got);
    let want: crate::sheet::formula::Expr = crate::sheet::formula::Expr::Call {
        func: crate::sheet::formula::Func::Sum,
        args: Vec::<crate::sheet::formula::Expr>::new(),
    };
    rt::row_value(got, want)
}

/// `sheet.reader.read case[4]`.
fn case_214(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::reader::read("\n.5\t%\r"))?;
    rt::digest::reply(&got);
    let want: crate::sheet::formula::Expr = crate::sheet::formula::Expr::Percent {
        of: Box::new(
            crate::sheet::formula::Expr::new_amount(
                crate::sheet::number::Literal::new(5, Some(1))?,
            )?,
        ),
    };
    rt::row_value(got, want)
}

/// `sheet.reader.read case[5]`.
fn case_215(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::reader::read("+1"))?;
    rt::digest::reply(&got);
    let want: crate::sheet::formula::Expr = crate::sheet::formula::Expr::new_amount(
        crate::sheet::number::Literal::new(1, None)?,
    )?;
    rt::row_value(got, want)
}

/// `sheet.reader.read case[6]`.
fn case_216(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::reader::read("-++1"))?;
    rt::digest::reply(&got);
    let want: crate::sheet::formula::Expr = crate::sheet::formula::Expr::Negated {
        of: Box::new(
            crate::sheet::formula::Expr::new_amount(
                crate::sheet::number::Literal::new(1, None)?,
            )?,
        ),
    };
    rt::row_value(got, want)
}

/// `sheet.reader.read case[7]`.
fn case_217(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::reader::read("sum"))?;
    rt::digest::reply(&got);
    let want: crate::sheet::formula::Expr = crate::sheet::formula::Expr::new_named(
        String::from("sum"),
    )?;
    rt::row_value(got, want)
}

/// `sheet.reader.read case[8]`.
fn case_218(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::reader::read("(1 2"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "Unreadable", vec![])
}

/// `sheet.reader.read case[9]`.
fn case_219(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::reader::read("foo(true)"))?;
    rt::digest::reply(&got);
    let want: crate::sheet::formula::Expr = crate::sheet::formula::Expr::new_unknown(
        String::from("foo"),
        vec![
            crate::sheet::formula::Expr::Truth {
                on: true,
            },
        ],
    )?;
    rt::row_value(got, want)
}

/// `sheet.reader.read case[10]`.
fn case_220(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::reader::read(""))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "Unreadable", vec![])
}

/// `sheet.reader.read case[11]`.
fn case_221(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::reader::read("1 2"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "Unreadable", vec![])
}

/// `sheet.reader.read case[12]`.
fn case_222(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::reader::read("(1"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "Unreadable", vec![])
}

/// `sheet.reader.read case[13]`.
fn case_223(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::reader::read("1)"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "Unreadable", vec![])
}

/// `sheet.reader.read case[14]`.
fn case_224(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::reader::read("SUM(1,)"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "Unreadable", vec![])
}

/// `sheet.reader.read case[15]`.
fn case_225(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::reader::read("SUM(,1)"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "Unreadable", vec![])
}

/// `sheet.reader.read case[16]`.
fn case_226(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::reader::read("A1:"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "Unreadable", vec![])
}

/// `sheet.reader.read case[17]`.
fn case_227(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::reader::read("A1:tax"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "Unreadable", vec![])
}

/// `sheet.reader.read case[18]`.
fn case_228(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::reader::read("\"open"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "Unreadable", vec![])
}

/// `sheet.reader.read case[19]`.
fn case_229(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::reader::read("1 # 2"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "Unreadable", vec![])
}

/// `sheet.reader.read case[20]`.
fn case_230(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::reader::read("1+é"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "Unreadable", vec![])
}

/// `sheet.reader.read case[21]`.
fn case_231(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::reader::read("a1(2)"))?;
    rt::digest::reply(&got);
    rt::row_fail(got, "Unreadable", vec![])
}

/// `sheet.shift.moved case[0]`.
fn case_232(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::shift::moved(4, 5, true))?;
    rt::digest::reply(&got);
    let want: Opt<Int> = Opt::Some(4);
    rt::row_value(got, want)
}

/// `sheet.shift.moved case[1]`.
fn case_233(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::shift::moved(5, 5, true))?;
    rt::digest::reply(&got);
    let want: Opt<Int> = Opt::Some(6);
    rt::row_value(got, want)
}

/// `sheet.shift.moved case[2]`.
fn case_234(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::shift::moved(4, 5, false))?;
    rt::digest::reply(&got);
    let want: Opt<Int> = Opt::Some(4);
    rt::row_value(got, want)
}

/// `sheet.shift.moved case[3]`.
fn case_235(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::shift::moved(5, 5, false))?;
    rt::digest::reply(&got);
    let want: Opt<Int> = Opt::None;
    rt::row_value(got, want)
}

/// `sheet.shift.moved case[4]`.
fn case_236(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::shift::moved(6, 5, false))?;
    rt::digest::reply(&got);
    let want: Opt<Int> = Opt::Some(5);
    rt::row_value(got, want)
}

/// `sheet.shift.stretched case[0]`.
fn case_237(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::shift::stretched(2, 4, 2, true))?;
    rt::digest::reply(&got);
    let want: Opt<(Int, Int)> = Opt::Some((3, 5));
    rt::row_value(got, want)
}

/// `sheet.shift.stretched case[1]`.
fn case_238(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::shift::stretched(2, 4, 3, true))?;
    rt::digest::reply(&got);
    let want: Opt<(Int, Int)> = Opt::Some((2, 5));
    rt::row_value(got, want)
}

/// `sheet.shift.stretched case[2]`.
fn case_239(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::shift::stretched(2, 4, 5, true))?;
    rt::digest::reply(&got);
    let want: Opt<(Int, Int)> = Opt::Some((2, 4));
    rt::row_value(got, want)
}

/// `sheet.shift.stretched case[3]`.
fn case_240(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::shift::stretched(2, 4, 2, false))?;
    rt::digest::reply(&got);
    let want: Opt<(Int, Int)> = Opt::Some((2, 3));
    rt::row_value(got, want)
}

/// `sheet.shift.stretched case[4]`.
fn case_241(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::shift::stretched(2, 4, 4, false))?;
    rt::digest::reply(&got);
    let want: Opt<(Int, Int)> = Opt::Some((2, 3));
    rt::row_value(got, want)
}

/// `sheet.shift.stretched case[5]`.
fn case_242(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::shift::stretched(2, 4, 1, false))?;
    rt::digest::reply(&got);
    let want: Opt<(Int, Int)> = Opt::Some((1, 3));
    rt::row_value(got, want)
}

/// `sheet.shift.stretched case[6]`.
fn case_243(_: &mut Machine) -> R<()> {
    let got = rt::settle(crate::sheet::shift::stretched(2, 2, 2, false))?;
    rt::digest::reply(&got);
    let want: Opt<(Int, Int)> = Opt::None;
    rt::row_value(got, want)
}

/// `sheet.shift.after case[0]`.
fn case_244(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::shift::after(
            &(crate::sheet::formula::Expr::At {
                cell: crate::sheet::formula::Ref::new(3, 1, None, None)?,
            }),
            &(crate::sheet::shift::Shift::Open {
                line: crate::sheet::cell::Line::new_row(2)?,
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: crate::sheet::formula::Expr = crate::sheet::formula::Expr::At {
        cell: crate::sheet::formula::Ref::new(4, 1, None, None)?,
    };
    rt::row_value(got, want)
}

/// `sheet.shift.after case[1]`.
fn case_245(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::shift::after(
            &(crate::sheet::formula::Expr::At {
                cell: crate::sheet::formula::Ref::new(3, 1, Some(true), None)?,
            }),
            &(crate::sheet::shift::Shift::Open {
                line: crate::sheet::cell::Line::new_row(2)?,
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: crate::sheet::formula::Expr = crate::sheet::formula::Expr::At {
        cell: crate::sheet::formula::Ref::new(4, 1, Some(true), None)?,
    };
    rt::row_value(got, want)
}

/// `sheet.shift.after case[2]`.
fn case_246(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::shift::after(
            &(crate::sheet::formula::Expr::At {
                cell: crate::sheet::formula::Ref::new(3, 1, None, None)?,
            }),
            &(crate::sheet::shift::Shift::Close {
                line: crate::sheet::cell::Line::new_row(3)?,
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: crate::sheet::formula::Expr = crate::sheet::formula::Expr::Fault {
        code: crate::sheet::formula::Code::NoRef,
    };
    rt::row_value(got, want)
}

/// `sheet.shift.after case[3]`.
fn case_247(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::shift::after(
            &(crate::sheet::formula::Expr::At {
                cell: crate::sheet::formula::Ref::new(3, 4, None, None)?,
            }),
            &(crate::sheet::shift::Shift::Close {
                line: crate::sheet::cell::Line::new_col(2)?,
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: crate::sheet::formula::Expr = crate::sheet::formula::Expr::At {
        cell: crate::sheet::formula::Ref::new(3, 3, None, None)?,
    };
    rt::row_value(got, want)
}

/// `sheet.shift.after case[4]`.
fn case_248(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::shift::after(
            &crate::sheet::formula::Expr::new_many(crate::sheet::formula::Corners {
                from: crate::sheet::formula::Ref::new(3, 1, None, None)?,
                to: crate::sheet::formula::Ref::new(3, 2, None, None)?,
            })?,
            &(crate::sheet::shift::Shift::Close {
                line: crate::sheet::cell::Line::new_row(3)?,
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: crate::sheet::formula::Expr = crate::sheet::formula::Expr::Fault {
        code: crate::sheet::formula::Code::NoRef,
    };
    rt::row_value(got, want)
}

/// `sheet.shift.after case[5]`.
fn case_249(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::shift::after(
            &crate::sheet::formula::Expr::new_many(crate::sheet::formula::Corners {
                from: crate::sheet::formula::Ref::new(1, 2, None, None)?,
                to: crate::sheet::formula::Ref::new(4, 2, None, None)?,
            })?,
            &(crate::sheet::shift::Shift::Close {
                line: crate::sheet::cell::Line::new_col(2)?,
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: crate::sheet::formula::Expr = crate::sheet::formula::Expr::Fault {
        code: crate::sheet::formula::Code::NoRef,
    };
    rt::row_value(got, want)
}

/// `sheet.shift.after case[6]`.
fn case_250(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::shift::after(
            &(crate::sheet::formula::Expr::Negated {
                of: Box::new(
                    crate::sheet::formula::Expr::new_amount(
                        crate::sheet::number::Literal::new(1, None)?,
                    )?,
                ),
            }),
            &(crate::sheet::shift::Shift::Close {
                line: crate::sheet::cell::Line::new_row(1)?,
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: crate::sheet::formula::Expr = crate::sheet::formula::Expr::Negated {
        of: Box::new(
            crate::sheet::formula::Expr::new_amount(
                crate::sheet::number::Literal::new(1, None)?,
            )?,
        ),
    };
    rt::row_value(got, want)
}

/// Arguments of `sheet.tests.circles.a_named_circle_is_one` drawn from its parameters' types.
fn draw_251(m: &mut Machine, draw: &mut Draw<'_>) -> R<Body<Machine>> {
    let a0 = crate::draw::map_spot_set_spot(m, draw)?;
    Ok(
        Box::new(move |m: &mut Machine| crate::sheet::tests::circles::a_named_circle_is_one(
            m,
            a0,
        )),
    )
}

/// Arguments of `sheet.tests.circles.in_a_circle_when_it_needs_itself` drawn from its parameters' types.
fn draw_252(m: &mut Machine, draw: &mut Draw<'_>) -> R<Body<Machine>> {
    let a0 = crate::draw::list_typing(m, draw)?;
    Ok(
        Box::new(move |m: &mut Machine| crate::sheet::tests::circles::in_a_circle_when_it_needs_itself(
            m,
            a0,
        )),
    )
}

/// Arguments of `sheet.tests.contents.shown_and_typed_again` drawn from its parameters' types.
fn draw_253(m: &mut Machine, draw: &mut Draw<'_>) -> R<Body<Machine>> {
    let a0 = crate::draw::text(m, draw)?;
    Ok(
        Box::new(move |m: &mut Machine| crate::sheet::tests::contents::shown_and_typed_again(
            m,
            a0,
        )),
    )
}

/// Arguments of `sheet.tests.contents.shown_and_typed_again_in_pieces` drawn from its parameters' types.
fn draw_254(m: &mut Machine, draw: &mut Draw<'_>) -> R<Body<Machine>> {
    let a0 = crate::draw::list_range_0_24_open(m, draw)?;
    Ok(
        Box::new(move |m: &mut Machine| crate::sheet::tests::contents::shown_and_typed_again_in_pieces(
            m,
            a0,
        )),
    )
}

/// Arguments of `sheet.tests.contents.a_formula_shown_and_typed_again` drawn from its parameters' types.
fn draw_255(m: &mut Machine, draw: &mut Draw<'_>) -> R<Body<Machine>> {
    let a0 = crate::draw::content(m, draw)?;
    Ok(
        Box::new(move |m: &mut Machine| crate::sheet::tests::contents::a_formula_shown_and_typed_again(
            m,
            a0,
        )),
    )
}

/// `sheet.tests.corner.typed case[0]`.
fn case_256(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::tests::corner::typed(
            &crate::sheet::tests::corner::Typed::new_said(2)?,
        ),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("'3");
    rt::row_value(got, want)
}

/// `sheet.tests.corner.typed case[1]`.
fn case_257(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::tests::corner::typed(
            &(crate::sheet::tests::corner::Typed::Pair {
                op: crate::sheet::formula::Op::Reckon {
                    by: crate::sheet::formula::Reckoning::Over,
                },
                a: crate::sheet::tests::corner::Spot::new(1, 1)?,
                b: crate::sheet::tests::corner::Spot::new(2, 3)?,
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("=A1/C2");
    rt::row_value(got, want)
}

/// `sheet.tests.corner.typed case[2]`.
fn case_258(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::tests::corner::typed(
            &(crate::sheet::tests::corner::Typed::Fold {
                f: crate::sheet::formula::Func::Sum,
                from: crate::sheet::tests::corner::Spot::new(1, 1)?,
                to: crate::sheet::tests::corner::Spot::new(4, 1)?,
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("=SUM(A1:A4)");
    rt::row_value(got, want)
}

/// Arguments of `sheet.tests.formulas.written_and_read_again` drawn from its parameters' types.
fn draw_259(m: &mut Machine, draw: &mut Draw<'_>) -> R<Body<Machine>> {
    let a0 = crate::draw::expr(m, draw)?;
    Ok(
        Box::new(move |m: &mut Machine| crate::sheet::tests::formulas::written_and_read_again(
            m,
            a0,
        )),
    )
}

/// The parameters of `sheet.tests.functions.a_sum_is_its_plus_signs`.
fn law_4(m: &mut Machine, draw: &mut Draw<'_>) -> R<Claim<Machine>> {
    let a0 = crate::draw::list_unsigned(m, draw)?;
    rt::digest::value("ns", &a0);
    Ok(
        Box::new(move |m: &mut Machine| crate::sheet::tests::functions::a_sum_is_its_plus_signs(
            m,
            a0,
        )),
    )
}

/// `sheet.tests.functions.what_goes_first case[0]`: the row's values.
fn case_261(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=10-3-2");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_goes_first(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("5");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_goes_first case[1]`: the row's values.
fn case_262(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=16/4/2");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_goes_first(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("2");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_goes_first case[2]`: the row's values.
fn case_263(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=2^3^2");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_goes_first(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("64");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_goes_first case[3]`: the row's values.
fn case_264(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=2*3^2");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_goes_first(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("18");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_goes_first case[4]`: the row's values.
fn case_265(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=12/2^2");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_goes_first(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("3");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_goes_first case[5]`: the row's values.
fn case_266(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=2+3*4");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_goes_first(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("14");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_goes_first case[6]`: the row's values.
fn case_267(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=2-6/3");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_goes_first(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("0");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_goes_first case[7]`: the row's values.
fn case_268(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=1&2-3");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_goes_first(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("1-1");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_goes_first case[8]`: the row's values.
fn case_269(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=11=1&1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_goes_first(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("FALSE");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_goes_first case[9]`: the row's values.
fn case_270(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=\"1\"&1=\"11\"");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_goes_first(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("TRUE");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_goes_first case[10]`: the row's values.
fn case_271(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=2^50%*2");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_goes_first(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("#NUM!");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_goes_first case[11]`: the row's values.
fn case_272(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=200%^2");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_goes_first(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("4");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_goes_first case[12]`: the row's values.
fn case_273(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=-2^2");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_goes_first(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("4");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[0]`: the row's values.
fn case_274(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=2-5");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("-3");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[1]`: the row's values.
fn case_275(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=2*5");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("10");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[2]`: the row's values.
fn case_276(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=7/2");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("3.5");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[3]`: the row's values.
fn case_277(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=1/2/(3/4)");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("0.6666666667");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[4]`: the row's values.
fn case_278(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=1/2/(-3/4)");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("-0.6666666667");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[5]`: the row's values.
fn case_279(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=1/0");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("#DIV/0!");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[6]`: the row's values.
fn case_280(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=-3+50%");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("-2.5");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[7]`: the row's values.
fn case_281(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=2^10");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("1024");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[8]`: the row's values.
fn case_282(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=5^0");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("1");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[9]`: the row's values.
fn case_283(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=(1/2)^3");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("0.125");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[10]`: the row's values.
fn case_284(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=(1/2)^0");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("1");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[11]`: the row's values.
fn case_285(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=2^-2");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("0.25");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[12]`: the row's values.
fn case_286(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=(-1)^3");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("-1");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[13]`: the row's values.
fn case_287(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=(-1)^4");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("1");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[14]`: the row's values.
fn case_288(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=0^2");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("0");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[15]`: the row's values.
fn case_289(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=0^1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("0");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[16]`: the row's values.
fn case_290(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=0^0");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("#NUM!");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[17]`: the row's values.
fn case_291(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=0^-1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("#DIV/0!");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[18]`: the row's values.
fn case_292(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=4^0.5");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("#NUM!");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[19]`: the row's values.
fn case_293(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=10^40");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("#NUM!");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[20]`: the row's values.
fn case_294(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=1<2");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("TRUE");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[21]`: the row's values.
fn case_295(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=1<1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("FALSE");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[22]`: the row's values.
fn case_296(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=2<1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("FALSE");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[23]`: the row's values.
fn case_297(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=1<=1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("TRUE");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[24]`: the row's values.
fn case_298(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=2<=1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("FALSE");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[25]`: the row's values.
fn case_299(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=2>1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("TRUE");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[26]`: the row's values.
fn case_300(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=1>1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("FALSE");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[27]`: the row's values.
fn case_301(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=1>=1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("TRUE");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[28]`: the row's values.
fn case_302(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=1>=2");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("FALSE");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[29]`: the row's values.
fn case_303(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=1=1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("TRUE");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[30]`: the row's values.
fn case_304(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=1=2");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("FALSE");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[31]`: the row's values.
fn case_305(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=1<>2");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("TRUE");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[32]`: the row's values.
fn case_306(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=1<>1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("FALSE");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[33]`: the row's values.
fn case_307(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=\"z\"<FALSE");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("TRUE");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[34]`: the row's values.
fn case_308(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=FALSE=FALSE");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("TRUE");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[35]`: the row's values.
fn case_309(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=TRUE=TRUE");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("TRUE");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[36]`: the row's values.
fn case_310(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=TRUE<=FALSE");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("FALSE");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[37]`: the row's values.
fn case_311(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=\"a\"&Z9&1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("a1");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[38]`: the row's values.
fn case_312(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=Z9&\"a\"");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("a");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[39]`: the row's values.
fn case_313(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=SUM(\"5\",15,TRUE)");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("21");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[40]`: the row's values.
fn case_314(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=SUM(tax,1/0)");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("#NAME?");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[41]`: the row's values.
fn case_315(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=SUM(999999999999999999,999999999999999999,5)");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("#NUM!");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[42]`: the row's values.
fn case_316(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=MIN(3,1,2)");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("1");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[43]`: the row's values.
fn case_317(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=MAX(1,3,2)");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("3");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[44]`: the row's values.
fn case_318(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=AVERAGE(1,2,6)");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("3");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[45]`: the row's values.
fn case_319(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=AVERAGE(999999999999999999,999999999999999999)");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("#NUM!");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[46]`: the row's values.
fn case_320(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=ROUND(2.567,2)");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("2.57");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[47]`: the row's values.
fn case_321(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=ROUND(\"1250\",-2)");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("1300");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[48]`: the row's values.
fn case_322(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=ROUND(1,18)");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("1");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[49]`: the row's values.
fn case_323(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=ROUND(1,19)");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("#NUM!");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[50]`: the row's values.
fn case_324(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=ROUND(1,-19)");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("#NUM!");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[51]`: the row's values.
fn case_325(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=ROUND(1)");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("#N/A");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[52]`: the row's values.
fn case_326(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=ROUND(1,2,3)");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("#N/A");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[53]`: the row's values.
fn case_327(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=IF(1,2,3)");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("2");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[54]`: the row's values.
fn case_328(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=IF(0,2,3)");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("3");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[55]`: the row's values.
fn case_329(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=IF(\"true\",2)");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("2");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[56]`: the row's values.
fn case_330(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=IF(0,2)");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("FALSE");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[57]`: the row's values.
fn case_331(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=IF(1)");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("#N/A");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[58]`: the row's values.
fn case_332(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=IF(1,2,3,4)");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("#N/A");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[59]`: the row's values.
fn case_333(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=IF(TRUE,Z9)=\"\"");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("TRUE");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[60]`: the row's values.
fn case_334(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=IF(FALSE,1,Z9)=\"\"");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("TRUE");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[61]`: the row's values.
fn case_335(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=tax");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("#NAME?");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[62]`: the row's values.
fn case_336(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=foo(1)");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("#NAME?");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_a_formula_is_worth case[63]`: the row's values.
fn case_337(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=#REF!");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_a_formula_is_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("#REF!");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_cells_are_worth case[0]`: the row's values.
fn case_338(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=SUM(A1:E1)");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_cells_are_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("-1");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_cells_are_worth case[1]`: the row's values.
fn case_339(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=SUM(A1:F1)");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_cells_are_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("#DIV/0!");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_cells_are_worth case[2]`: the row's values.
fn case_340(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=COUNT(A1:F1)");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_cells_are_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("2");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_cells_are_worth case[3]`: the row's values.
fn case_341(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=AVERAGE(B1:C1)");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_cells_are_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("#DIV/0!");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_cells_are_worth case[4]`: the row's values.
fn case_342(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=IF(D1=0,0,A1/D1)");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_cells_are_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("-0.75");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_cells_are_worth case[5]`: the row's values.
fn case_343(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=A1+E1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_cells_are_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("4");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_cells_are_worth case[6]`: the row's values.
fn case_344(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=A1+B1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_cells_are_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("#VALUE!");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_cells_are_worth case[7]`: the row's values.
fn case_345(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=-B1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_cells_are_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("#VALUE!");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_cells_are_worth case[8]`: the row's values.
fn case_346(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=C1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_cells_are_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("0");
            rt::row_value(got, want)
        }),
    )
}

/// `sheet.tests.functions.what_cells_are_worth case[9]`: the row's values.
fn case_347(_: &mut Machine) -> R<Body<Machine>> {
    let a0 = String::from("=A1:B1");
    Ok(
        Box::new(move |m: &mut Machine| {
            let got = rt::settle(
                crate::sheet::tests::functions::what_cells_are_worth(m, a0),
            )?;
            rt::digest::row(m, &got);
            let want: String = String::from("#VALUE!");
            rt::row_value(got, want)
        }),
    )
}

/// Arguments of `sheet.tests.lines.a_line_in_and_out_changes_nothing` drawn from its parameters' types.
fn draw_355(m: &mut Machine, draw: &mut Draw<'_>) -> R<Body<Machine>> {
    let a0 = crate::draw::map_spot_typed(m, draw)?;
    let a1 = crate::draw::near(m, draw)?;
    Ok(
        Box::new(move |m: &mut Machine| crate::sheet::tests::lines::a_line_in_and_out_changes_nothing(
            m,
            a0,
            a1,
        )),
    )
}

/// Arguments of `sheet.tests.tables.written_and_read_again` drawn from its parameters' types.
fn draw_356(m: &mut Machine, draw: &mut Draw<'_>) -> R<Body<Machine>> {
    let a0 = crate::draw::list_row(m, draw)?;
    Ok(
        Box::new(move |m: &mut Machine| crate::sheet::tests::tables::written_and_read_again(
            m,
            a0,
        )),
    )
}

/// `sheet.value.trouble_text case[0]`.
fn case_357(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::value::trouble_text(
            &(crate::sheet::value::Trouble::Known {
                code: crate::sheet::formula::Code::DivZero,
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("#DIV/0!");
    rt::row_value(got, want)
}

/// `sheet.value.trouble_text case[1]`.
fn case_358(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::value::trouble_text(
            &(crate::sheet::value::Trouble::Circle {
                through: vec![
                    crate::sheet::cell::Cell::new(1, 1)?,
                    crate::sheet::cell::Cell::new(1, 2)?,
                ],
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("#CIRC! A1 > B1 > A1");
    rt::row_value(got, want)
}

/// `sheet.writer.ref_text case[0]`.
fn case_359(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::writer::ref_text(
            &crate::sheet::formula::Ref::new(1, 1, None, None)?,
        ),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("A1");
    rt::row_value(got, want)
}

/// `sheet.writer.ref_text case[1]`.
fn case_360(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::writer::ref_text(
            &crate::sheet::formula::Ref::new(12, 28, Some(true), Some(true))?,
        ),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("$AB$12");
    rt::row_value(got, want)
}

/// `sheet.writer.text case[0]`.
fn case_361(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::writer::text(
            &(crate::sheet::formula::Expr::Two {
                op: crate::sheet::formula::Op::Reckon {
                    by: crate::sheet::formula::Reckoning::Minus,
                },
                left: Box::new(
                    crate::sheet::formula::Expr::new_amount(
                        crate::sheet::number::Literal::new(1, None)?,
                    )?,
                ),
                right: Box::new(crate::sheet::formula::Expr::Two {
                    op: crate::sheet::formula::Op::Reckon {
                        by: crate::sheet::formula::Reckoning::Minus,
                    },
                    left: Box::new(
                        crate::sheet::formula::Expr::new_amount(
                            crate::sheet::number::Literal::new(2, None)?,
                        )?,
                    ),
                    right: Box::new(
                        crate::sheet::formula::Expr::new_amount(
                            crate::sheet::number::Literal::new(3, None)?,
                        )?,
                    ),
                }),
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("1-(2-3)");
    rt::row_value(got, want)
}

/// `sheet.writer.text case[1]`.
fn case_362(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::writer::text(
            &(crate::sheet::formula::Expr::Two {
                op: crate::sheet::formula::Op::Reckon {
                    by: crate::sheet::formula::Reckoning::Minus,
                },
                left: Box::new(crate::sheet::formula::Expr::Two {
                    op: crate::sheet::formula::Op::Reckon {
                        by: crate::sheet::formula::Reckoning::Minus,
                    },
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
                }),
                right: Box::new(
                    crate::sheet::formula::Expr::new_amount(
                        crate::sheet::number::Literal::new(3, None)?,
                    )?,
                ),
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("1-2-3");
    rt::row_value(got, want)
}

/// `sheet.writer.text case[2]`.
fn case_363(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::writer::text(
            &(crate::sheet::formula::Expr::Negated {
                of: Box::new(crate::sheet::formula::Expr::Two {
                    op: crate::sheet::formula::Op::Reckon {
                        by: crate::sheet::formula::Reckoning::Power,
                    },
                    left: Box::new(
                        crate::sheet::formula::Expr::new_amount(
                            crate::sheet::number::Literal::new(2, None)?,
                        )?,
                    ),
                    right: Box::new(
                        crate::sheet::formula::Expr::new_amount(
                            crate::sheet::number::Literal::new(2, None)?,
                        )?,
                    ),
                }),
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("-(2^2)");
    rt::row_value(got, want)
}

/// `sheet.writer.text case[3]`.
fn case_364(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::writer::text(
            &(crate::sheet::formula::Expr::Two {
                op: crate::sheet::formula::Op::Reckon {
                    by: crate::sheet::formula::Reckoning::Power,
                },
                left: Box::new(crate::sheet::formula::Expr::Negated {
                    of: Box::new(
                        crate::sheet::formula::Expr::new_amount(
                            crate::sheet::number::Literal::new(2, None)?,
                        )?,
                    ),
                }),
                right: Box::new(
                    crate::sheet::formula::Expr::new_amount(
                        crate::sheet::number::Literal::new(2, None)?,
                    )?,
                ),
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("-2^2");
    rt::row_value(got, want)
}

/// `sheet.writer.text case[4]`.
fn case_365(_: &mut Machine) -> R<()> {
    let got = rt::settle(
        crate::sheet::writer::text(
            &(crate::sheet::formula::Expr::Quote {
                text: String::from("say \"hi\""),
            }),
        ),
    )?;
    rt::digest::reply(&got);
    let want: String = String::from("\"say \"\"hi\"\"\"");
    rt::row_value(got, want)
}

/// Every test, by number.
pub static TESTS: &[TestDecl<Machine>] = &[
    TestDecl {
        name: "sheet.cell.a_name_is_read_as_its_cell",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "sheet.command.edits_come_after_the_file",
        has_params: false,
        given: &[],
        run: crate::sheet::command::edits_come_after_the_file,
    },
    TestDecl {
        name: "sheet.command.a_file_comes_out_as_it_was_typed",
        has_params: false,
        given: &[],
        run: crate::sheet::command::a_file_comes_out_as_it_was_typed,
    },
    TestDecl {
        name: "sheet.command.every_edit_has_its_words",
        has_params: false,
        given: &[],
        run: crate::sheet::command::every_edit_has_its_words,
    },
    TestDecl {
        name: "sheet.command.a_formula_is_answered_where_it_stands",
        has_params: false,
        given: &[],
        run: crate::sheet::command::a_formula_is_answered_where_it_stands,
    },
    TestDecl {
        name: "sheet.command.what_is_no_edit_is_refused",
        has_params: false,
        given: &[],
        run: crate::sheet::command::what_is_no_edit_is_refused,
    },
    TestDecl {
        name: "sheet.laws.filled_in_any_order",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "sheet.laws.saved_and_opened_again",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "sheet.tests.circles.a_named_circle_is_one",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "sheet.tests.circles.in_a_circle_when_it_needs_itself",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "sheet.tests.contents.shown_and_typed_again",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "sheet.tests.contents.shown_and_typed_again_in_pieces",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "sheet.tests.contents.a_formula_shown_and_typed_again",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "sheet.tests.formulas.written_and_read_again",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "sheet.tests.functions.what_goes_first",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "sheet.tests.functions.what_a_formula_is_worth",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "sheet.tests.functions.what_cells_are_worth",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "sheet.tests.functions.two_signs_are_read_back",
        has_params: false,
        given: &[],
        run: crate::sheet::tests::functions::two_signs_are_read_back,
    },
    TestDecl {
        name: "sheet.tests.limits.a_file_that_is_too_large",
        has_params: false,
        given: &[],
        run: crate::sheet::tests::limits::a_file_that_is_too_large,
    },
    TestDecl {
        name: "sheet.tests.limits.nothing_that_is_read_falls_off",
        has_params: false,
        given: &[],
        run: crate::sheet::tests::limits::nothing_that_is_read_falls_off,
    },
    TestDecl {
        name: "sheet.tests.limits.the_longest_formula",
        has_params: false,
        given: &[],
        run: crate::sheet::tests::limits::the_longest_formula,
    },
    TestDecl {
        name: "sheet.tests.limits.the_longest_name",
        has_params: false,
        given: &[],
        run: crate::sheet::tests::limits::the_longest_name,
    },
    TestDecl {
        name: "sheet.tests.limits.nothing_asked_is_nothing_answered",
        has_params: false,
        given: &[],
        run: crate::sheet::tests::limits::nothing_asked_is_nothing_answered,
    },
    TestDecl {
        name: "sheet.tests.limits.the_far_corner_is_a_table",
        has_params: false,
        given: &[],
        run: crate::sheet::tests::limits::the_far_corner_is_a_table,
    },
    TestDecl {
        name: "sheet.tests.lines.a_line_in_and_out_changes_nothing",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
    TestDecl {
        name: "sheet.tests.tables.written_and_read_again",
        has_params: true,
        given: &[],
        run: |_| Err(
            rt::stop("E-TYPE-MISMATCH", "a test with parameters has no one end world"),
        ),
    },
];

/// Every law over traces, by number.
pub static LAWS: &[LawDecl<Machine>] = &[
    LawDecl {
        name: "sheet.laws.readers_and_history_fit_the_cells",
        given: &[],
        traced: &[2, 3, 4, 5, 6, 7, 1, 8, 9, 10, 11],
        start: &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
        whole_decides: true,
        ahead: false,
        starts_under: &[0, 1],
        binds_stored: true,
        has_params: false,
        compares: None,
        planned: None,
        things: &[0],
        mentions: Mentions {
            ints: &[
                -1000000000000000000_i128,
                -999999999999999999_i128,
                -2,
                -1,
                0,
                1,
                2,
                3,
                4,
                5,
                6,
                7,
                8,
                10,
                18,
                26,
                36,
                46,
                48,
                57,
                64,
                65,
                90,
                95,
                96,
                97,
                100,
                122,
                702,
                1000,
                10000,
                999999999999999999_i128,
                1000000000000000000_i128,
            ],
            texts: &[
                "\t",
                "\n",
                "\r",
                "\r\n",
                " ",
                " > ",
                "\"",
                "\"\"",
                "#",
                "#CIRC! ",
                "#DIV/0!",
                "#ERROR!",
                "#N/A",
                "#NAME?",
                "#NUM!",
                "#REF!",
                "#VALUE!",
                "$",
                "%",
                "&",
                "'",
                "'3",
                "(",
                ")",
                "*",
                "+",
                ",",
                "-",
                ".",
                "/",
                "0",
                "9",
                ":",
                "<",
                "<=",
                "<>",
                "=",
                "=IF(",
                ">",
                ">=",
                "AVERAGE",
                "COUNT",
                "FALSE",
                "IF",
                "MAX",
                "MIN",
                "ROUND",
                "SUM",
                "TRUE",
                "^",
                "delete",
                "false",
                "insert",
                "put",
                "redo",
                "true",
                "typed",
                "undo",
                "yes",
            ],
            consts: crate::seen::law_0,
            ..Mentions::NONE
        },
        draw: law_0,
    },
    LawDecl {
        name: "sheet.laws.worth_what_it_should_be",
        given: &[],
        traced: &[2, 3, 4, 5, 6, 7, 1, 8, 9, 10, 11, 0],
        start: &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
        whole_decides: true,
        ahead: false,
        starts_under: &[0, 1],
        binds_stored: true,
        has_params: false,
        compares: None,
        planned: None,
        things: &[0],
        mentions: Mentions {
            ints: &[
                -1000000000000000000_i128,
                -999999999999999999_i128,
                -2,
                -1,
                0,
                1,
                2,
                3,
                4,
                5,
                6,
                7,
                8,
                10,
                18,
                26,
                36,
                46,
                48,
                57,
                64,
                65,
                90,
                95,
                96,
                97,
                100,
                122,
                702,
                1000,
                10000,
                999999999999999999_i128,
                1000000000000000000_i128,
            ],
            texts: &[
                "\t",
                "\n",
                "\r",
                "\r\n",
                " ",
                " > ",
                "\"",
                "\"\"",
                "#",
                "#CIRC! ",
                "#DIV/0!",
                "#ERROR!",
                "#N/A",
                "#NAME?",
                "#NUM!",
                "#REF!",
                "#VALUE!",
                "$",
                "%",
                "&",
                "'",
                "'3",
                "(",
                ")",
                "*",
                "+",
                ",",
                "-",
                ".",
                "/",
                "0",
                "9",
                ":",
                "<",
                "<=",
                "<>",
                "=",
                "=IF(",
                ">",
                ">=",
                "AVERAGE",
                "COUNT",
                "FALSE",
                "IF",
                "MAX",
                "MIN",
                "ROUND",
                "SUM",
                "TRUE",
                "^",
                "delete",
                "false",
                "insert",
                "put",
                "redo",
                "true",
                "typed",
                "undo",
                "yes",
            ],
            consts: crate::seen::law_1,
            ..Mentions::NONE
        },
        draw: law_1,
    },
    LawDecl {
        name: "sheet.laws.the_history_is_what_was",
        given: &[],
        traced: &[9, 10, 11, 6, 7],
        start: &[0, 1, 2, 3, 4, 5, 6, 7, 9, 10, 11],
        whole_decides: false,
        ahead: false,
        starts_under: &[0, 1],
        binds_stored: false,
        has_params: false,
        compares: None,
        planned: None,
        things: &[],
        mentions: Mentions {
            ints: &[
                -1000000000000000000_i128,
                -999999999999999999_i128,
                -2,
                -1,
                0,
                1,
                2,
                3,
                4,
                5,
                10,
                18,
                26,
                36,
                46,
                48,
                57,
                64,
                65,
                90,
                95,
                96,
                97,
                100,
                122,
                702,
                1000,
                10000,
                999999999999999999_i128,
                1000000000000000000_i128,
            ],
            texts: &[
                "\t",
                "\n",
                "\r",
                " ",
                " > ",
                "\"",
                "\"\"",
                "#",
                "#CIRC! ",
                "#DIV/0!",
                "#ERROR!",
                "#N/A",
                "#NAME?",
                "#NUM!",
                "#REF!",
                "#VALUE!",
                "$",
                "%",
                "&",
                "'",
                "'3",
                "(",
                ")",
                "*",
                "+",
                ",",
                "-",
                ".",
                "/",
                "0",
                "9",
                ":",
                "<",
                "<=",
                "<>",
                "=",
                "=IF(",
                ">",
                ">=",
                "AVERAGE",
                "COUNT",
                "FALSE",
                "IF",
                "MAX",
                "MIN",
                "ROUND",
                "SUM",
                "TRUE",
                "^",
                "false",
                "true",
                "yes",
            ],
            consts: crate::seen::law_2,
            ..Mentions::NONE
        },
        draw: law_2,
    },
    LawDecl {
        name: "sheet.laws.a_line_moves_what_is_there",
        given: &[],
        traced: &[9, 10, 11, 6, 7],
        start: &[0, 1, 2, 3, 4, 5, 6, 7, 9, 10, 11],
        whole_decides: true,
        ahead: false,
        starts_under: &[0, 1],
        binds_stored: false,
        has_params: false,
        compares: None,
        planned: None,
        things: &[],
        mentions: Mentions {
            ints: &[
                -1000000000000000000_i128,
                -999999999999999999_i128,
                -2,
                -1,
                0,
                1,
                2,
                3,
                4,
                5,
                10,
                18,
                26,
                36,
                46,
                48,
                57,
                64,
                65,
                90,
                95,
                96,
                97,
                100,
                122,
                702,
                1000,
                10000,
                999999999999999999_i128,
                1000000000000000000_i128,
            ],
            texts: &[
                "\t",
                "\n",
                "\r",
                " ",
                " > ",
                "\"",
                "\"\"",
                "#",
                "#CIRC! ",
                "#DIV/0!",
                "#ERROR!",
                "#N/A",
                "#NAME?",
                "#NUM!",
                "#REF!",
                "#VALUE!",
                "$",
                "%",
                "&",
                "'",
                "'3",
                "(",
                ")",
                "*",
                "+",
                ",",
                "-",
                ".",
                "/",
                "0",
                "9",
                ":",
                "<",
                "<=",
                "<>",
                "=",
                "=IF(",
                ">",
                ">=",
                "AVERAGE",
                "COUNT",
                "FALSE",
                "IF",
                "MAX",
                "MIN",
                "ROUND",
                "SUM",
                "TRUE",
                "^",
                "false",
                "true",
                "yes",
            ],
            consts: crate::seen::law_3,
            ..Mentions::NONE
        },
        draw: law_3,
    },
];

/// Every check, in the order `spec-lang test` runs them.
pub static CHECKS: &[Check<Machine>] = &[
    Check {
        name: "sheet.book.within case[0]",
        what: What::Case(case_0),
    },
    Check {
        name: "sheet.book.within case[1]",
        what: What::Case(case_1),
    },
    Check {
        name: "sheet.calc.as_number case[0]",
        what: What::Case(case_2),
    },
    Check {
        name: "sheet.calc.as_number case[1]",
        what: What::Case(case_3),
    },
    Check {
        name: "sheet.calc.as_number case[2]",
        what: What::Case(case_4),
    },
    Check {
        name: "sheet.calc.as_number case[3]",
        what: What::Case(case_5),
    },
    Check {
        name: "sheet.calc.as_number case[4]",
        what: What::Case(case_6),
    },
    Check {
        name: "sheet.calc.as_flag case[0]",
        what: What::Case(case_7),
    },
    Check {
        name: "sheet.calc.as_flag case[1]",
        what: What::Case(case_8),
    },
    Check {
        name: "sheet.calc.as_flag case[2]",
        what: What::Case(case_9),
    },
    Check {
        name: "sheet.calc.as_flag case[3]",
        what: What::Case(case_10),
    },
    Check {
        name: "sheet.calc.order case[0]",
        what: What::Case(case_11),
    },
    Check {
        name: "sheet.calc.order case[1]",
        what: What::Case(case_12),
    },
    Check {
        name: "sheet.calc.order case[2]",
        what: What::Case(case_13),
    },
    Check {
        name: "sheet.calc.order case[3]",
        what: What::Case(case_14),
    },
    Check {
        name: "sheet.calc.order case[4]",
        what: What::Case(case_15),
    },
    Check {
        name: "sheet.calc.order case[5]",
        what: What::Case(case_16),
    },
    Check {
        name: "sheet.calc.order case[6]",
        what: What::Case(case_17),
    },
    Check {
        name: "sheet.calc.order case[7]",
        what: What::Case(case_18),
    },
    Check {
        name: "sheet.calc.order case[8]",
        what: What::Case(case_19),
    },
    Check {
        name: "sheet.calc.order case[9]",
        what: What::Case(case_20),
    },
    Check {
        name: "sheet.cell.letters case[0]",
        what: What::Case(case_21),
    },
    Check {
        name: "sheet.cell.letters case[1]",
        what: What::Case(case_22),
    },
    Check {
        name: "sheet.cell.letters case[2]",
        what: What::Case(case_23),
    },
    Check {
        name: "sheet.cell.letters case[3]",
        what: What::Case(case_24),
    },
    Check {
        name: "sheet.cell.letters case[4]",
        what: What::Case(case_25),
    },
    Check {
        name: "sheet.cell.letters case[5]",
        what: What::Case(case_26),
    },
    Check {
        name: "sheet.cell.col_named case[0]",
        what: What::Case(case_27),
    },
    Check {
        name: "sheet.cell.col_named case[1]",
        what: What::Case(case_28),
    },
    Check {
        name: "sheet.cell.col_named case[2]",
        what: What::Case(case_29),
    },
    Check {
        name: "sheet.cell.col_named case[3]",
        what: What::Case(case_30),
    },
    Check {
        name: "sheet.cell.col_named case[4]",
        what: What::Case(case_31),
    },
    Check {
        name: "sheet.cell.col_named case[5]",
        what: What::Case(case_32),
    },
    Check {
        name: "sheet.cell.col_named case[6]",
        what: What::Case(case_33),
    },
    Check {
        name: "sheet.cell.col_named case[7]",
        what: What::Case(case_34),
    },
    Check {
        name: "sheet.cell.row_named case[0]",
        what: What::Case(case_35),
    },
    Check {
        name: "sheet.cell.row_named case[1]",
        what: What::Case(case_36),
    },
    Check {
        name: "sheet.cell.row_named case[2]",
        what: What::Case(case_37),
    },
    Check {
        name: "sheet.cell.row_named case[3]",
        what: What::Case(case_38),
    },
    Check {
        name: "sheet.cell.row_named case[4]",
        what: What::Case(case_39),
    },
    Check {
        name: "sheet.cell.row_named case[5]",
        what: What::Case(case_40),
    },
    Check {
        name: "sheet.cell.row_named case[6]",
        what: What::Case(case_41),
    },
    Check {
        name: "sheet.cell.name case[0]",
        what: What::Case(case_42),
    },
    Check {
        name: "sheet.cell.name case[1]",
        what: What::Case(case_43),
    },
    Check {
        name: "sheet.cell.named case[0]",
        what: What::Case(case_44),
    },
    Check {
        name: "sheet.cell.named case[1]",
        what: What::Case(case_45),
    },
    Check {
        name: "sheet.cell.named case[2]",
        what: What::Case(case_46),
    },
    Check {
        name: "sheet.cell.named case[3]",
        what: What::Case(case_47),
    },
    Check {
        name: "sheet.cell.named case[4]",
        what: What::Case(case_48),
    },
    Check {
        name: "sheet.cell.named case[5]",
        what: What::Case(case_49),
    },
    Check {
        name: "sheet.cell.named case[6]",
        what: What::Case(case_50),
    },
    Check {
        name: "sheet.cell.size_of case[0]",
        what: What::Case(case_51),
    },
    Check {
        name: "sheet.cell.a_name_is_read_as_its_cell",
        what: What::Property {
            test: 0,
            mentions: Mentions {
                ints: &[0, 1, 2, 5, 10, 26, 48, 57, 96, 97, 122, 702, 10000],
                texts: &["0"],
                consts: crate::seen::test_0,
                ..Mentions::NONE
            },
            draw: draw_52,
        },
    },
    Check {
        name: "sheet.circle.through case[0]",
        what: What::Case(case_53),
    },
    Check {
        name: "sheet.circle.through case[1]",
        what: What::Case(case_54),
    },
    Check {
        name: "sheet.circle.through case[2]",
        what: What::Case(case_55),
    },
    Check {
        name: "sheet.circle.through case[3]",
        what: What::Case(case_56),
    },
    Check {
        name: "sheet.command.line_named case[0]",
        what: What::Case(case_57),
    },
    Check {
        name: "sheet.command.line_named case[1]",
        what: What::Case(case_58),
    },
    Check {
        name: "sheet.command.line_named case[2]",
        what: What::Case(case_59),
    },
    Check {
        name: "sheet.command.line_named case[3]",
        what: What::Case(case_60),
    },
    Check {
        name: "sheet.command.command case[0]",
        what: What::Case(case_61),
    },
    Check {
        name: "sheet.command.command case[1]",
        what: What::Case(case_62),
    },
    Check {
        name: "sheet.command.command case[2]",
        what: What::Case(case_63),
    },
    Check {
        name: "sheet.command.command case[3]",
        what: What::Case(case_64),
    },
    Check {
        name: "sheet.command.command case[4]",
        what: What::Case(case_65),
    },
    Check {
        name: "sheet.command.command case[5]",
        what: What::Case(case_66),
    },
    Check {
        name: "sheet.command.command case[6]",
        what: What::Case(case_67),
    },
    Check {
        name: "sheet.command.command case[7]",
        what: What::Case(case_68),
    },
    Check {
        name: "sheet.command.command case[8]",
        what: What::Case(case_69),
    },
    Check {
        name: "sheet.command.command case[9]",
        what: What::Case(case_70),
    },
    Check {
        name: "sheet.command.command case[10]",
        what: What::Case(case_71),
    },
    Check {
        name: "sheet.command.command case[11]",
        what: What::Case(case_72),
    },
    Check {
        name: "sheet.command.edits_come_after_the_file",
        what: What::Test(1),
    },
    Check {
        name: "sheet.command.a_file_comes_out_as_it_was_typed",
        what: What::Test(2),
    },
    Check {
        name: "sheet.command.every_edit_has_its_words",
        what: What::Test(3),
    },
    Check {
        name: "sheet.command.a_formula_is_answered_where_it_stands",
        what: What::Test(4),
    },
    Check {
        name: "sheet.command.what_is_no_edit_is_refused",
        what: What::Test(5),
    },
    Check {
        name: "sheet.content.read case[0]",
        what: What::Case(case_78),
    },
    Check {
        name: "sheet.content.read case[1]",
        what: What::Case(case_79),
    },
    Check {
        name: "sheet.content.read case[2]",
        what: What::Case(case_80),
    },
    Check {
        name: "sheet.content.read case[3]",
        what: What::Case(case_81),
    },
    Check {
        name: "sheet.content.read case[4]",
        what: What::Case(case_82),
    },
    Check {
        name: "sheet.content.read case[5]",
        what: What::Case(case_83),
    },
    Check {
        name: "sheet.content.read case[6]",
        what: What::Case(case_84),
    },
    Check {
        name: "sheet.content.read case[7]",
        what: What::Case(case_85),
    },
    Check {
        name: "sheet.content.read case[8]",
        what: What::Case(case_86),
    },
    Check {
        name: "sheet.content.read case[9]",
        what: What::Case(case_87),
    },
    Check {
        name: "sheet.content.read case[10]",
        what: What::Case(case_88),
    },
    Check {
        name: "sheet.content.text case[0]",
        what: What::Case(case_89),
    },
    Check {
        name: "sheet.content.text case[1]",
        what: What::Case(case_90),
    },
    Check {
        name: "sheet.content.text case[2]",
        what: What::Case(case_91),
    },
    Check {
        name: "sheet.content.text case[3]",
        what: What::Case(case_92),
    },
    Check {
        name: "sheet.content.text case[4]",
        what: What::Case(case_93),
    },
    Check {
        name: "sheet.csv.field case[0]",
        what: What::Case(case_94),
    },
    Check {
        name: "sheet.csv.field case[1]",
        what: What::Case(case_95),
    },
    Check {
        name: "sheet.csv.field case[2]",
        what: What::Case(case_96),
    },
    Check {
        name: "sheet.csv.field case[3]",
        what: What::Case(case_97),
    },
    Check {
        name: "sheet.csv.field case[4]",
        what: What::Case(case_98),
    },
    Check {
        name: "sheet.csv.field case[5]",
        what: What::Case(case_99),
    },
    Check {
        name: "sheet.csv.write case[0]",
        what: What::Case(case_100),
    },
    Check {
        name: "sheet.csv.write case[1]",
        what: What::Case(case_101),
    },
    Check {
        name: "sheet.csv.write case[2]",
        what: What::Case(case_102),
    },
    Check {
        name: "sheet.csv.read case[0]",
        what: What::Case(case_103),
    },
    Check {
        name: "sheet.csv.read case[1]",
        what: What::Case(case_104),
    },
    Check {
        name: "sheet.csv.read case[2]",
        what: What::Case(case_105),
    },
    Check {
        name: "sheet.csv.read case[3]",
        what: What::Case(case_106),
    },
    Check {
        name: "sheet.csv.read case[4]",
        what: What::Case(case_107),
    },
    Check {
        name: "sheet.csv.read case[5]",
        what: What::Case(case_108),
    },
    Check {
        name: "sheet.csv.read case[6]",
        what: What::Case(case_109),
    },
    Check {
        name: "sheet.csv.read case[7]",
        what: What::Case(case_110),
    },
    Check {
        name: "sheet.csv.read case[8]",
        what: What::Case(case_111),
    },
    Check {
        name: "sheet.csv.read case[9]",
        what: What::Case(case_112),
    },
    Check {
        name: "sheet.csv.read case[10]",
        what: What::Case(case_113),
    },
    Check {
        name: "sheet.csv.read case[11]",
        what: What::Case(case_114),
    },
    Check {
        name: "sheet.csv.read case[12]",
        what: What::Case(case_115),
    },
    Check {
        name: "sheet.csv.read case[13]",
        what: What::Case(case_116),
    },
    Check {
        name: "sheet.csv.read case[14]",
        what: What::Case(case_117),
    },
    Check {
        name: "sheet.formula.func_named case[0]",
        what: What::Case(case_118),
    },
    Check {
        name: "sheet.formula.func_named case[1]",
        what: What::Case(case_119),
    },
    Check {
        name: "sheet.formula.func_named case[2]",
        what: What::Case(case_120),
    },
    Check {
        name: "sheet.formula.is_name case[0]",
        what: What::Case(case_121),
    },
    Check {
        name: "sheet.formula.is_name case[1]",
        what: What::Case(case_122),
    },
    Check {
        name: "sheet.formula.is_name case[2]",
        what: What::Case(case_123),
    },
    Check {
        name: "sheet.formula.is_name case[3]",
        what: What::Case(case_124),
    },
    Check {
        name: "sheet.formula.is_name case[4]",
        what: What::Case(case_125),
    },
    Check {
        name: "sheet.formula.is_name case[5]",
        what: What::Case(case_126),
    },
    Check {
        name: "sheet.formula.is_name case[6]",
        what: What::Case(case_127),
    },
    Check {
        name: "sheet.formula.is_name case[7]",
        what: What::Case(case_128),
    },
    Check {
        name: "sheet.formula.is_name case[8]",
        what: What::Case(case_129),
    },
    Check {
        name: "sheet.formula.is_name case[9]",
        what: What::Case(case_130),
    },
    Check {
        name: "sheet.formula.is_name case[10]",
        what: What::Case(case_131),
    },
    Check {
        name: "sheet.formula.is_name case[11]",
        what: What::Case(case_132),
    },
    Check {
        name: "sheet.formula.is_name case[12]",
        what: What::Case(case_133),
    },
    Check {
        name: "sheet.formula.between case[0]",
        what: What::Case(case_134),
    },
    Check {
        name: "sheet.formula.between case[1]",
        what: What::Case(case_135),
    },
    Check {
        name: "sheet.laws.readers_and_history_fit_the_cells",
        what: What::Law(0),
    },
    Check {
        name: "sheet.laws.worth_what_it_should_be",
        what: What::Law(1),
    },
    Check {
        name: "sheet.laws.the_history_is_what_was",
        what: What::Law(2),
    },
    Check {
        name: "sheet.laws.a_line_moves_what_is_there",
        what: What::Law(3),
    },
    Check {
        name: "sheet.laws.filled_in_any_order",
        what: What::Property {
            test: 6,
            mentions: Mentions {
                ints: &[
                    -1000000000000000000_i128,
                    -999999999999999999_i128,
                    -2,
                    -1,
                    0,
                    1,
                    2,
                    3,
                    4,
                    5,
                    10,
                    18,
                    26,
                    36,
                    46,
                    48,
                    57,
                    64,
                    65,
                    90,
                    95,
                    96,
                    97,
                    100,
                    122,
                    702,
                    1000,
                    10000,
                    999999999999999999_i128,
                    1000000000000000000_i128,
                ],
                texts: &[
                    "\t",
                    "\n",
                    "\r",
                    " ",
                    " > ",
                    "\"",
                    "\"\"",
                    "#",
                    "#CIRC! ",
                    "#DIV/0!",
                    "#ERROR!",
                    "#N/A",
                    "#NAME?",
                    "#NUM!",
                    "#REF!",
                    "#VALUE!",
                    "$",
                    "%",
                    "&",
                    "'",
                    "'3",
                    "(",
                    ")",
                    "*",
                    "+",
                    ",",
                    "-",
                    ".",
                    "/",
                    "0",
                    "9",
                    ":",
                    "<",
                    "<=",
                    "<>",
                    "=",
                    "=IF(",
                    ">",
                    ">=",
                    "AVERAGE",
                    "COUNT",
                    "FALSE",
                    "IF",
                    "MAX",
                    "MIN",
                    "ROUND",
                    "SUM",
                    "TRUE",
                    "^",
                    "false",
                    "true",
                    "yes",
                ],
                consts: crate::seen::test_6,
                ..Mentions::NONE
            },
            draw: draw_140,
        },
    },
    Check {
        name: "sheet.laws.saved_and_opened_again",
        what: What::Property {
            test: 7,
            mentions: Mentions {
                ints: &[
                    -1000000000000000000_i128,
                    -999999999999999999_i128,
                    -2,
                    -1,
                    0,
                    1,
                    2,
                    3,
                    4,
                    5,
                    6,
                    7,
                    8,
                    10,
                    18,
                    26,
                    36,
                    46,
                    48,
                    57,
                    64,
                    65,
                    90,
                    95,
                    96,
                    97,
                    100,
                    122,
                    702,
                    1000,
                    10000,
                    999999999999999999_i128,
                    1000000000000000000_i128,
                ],
                texts: &[
                    "\t",
                    "\n",
                    "\r",
                    "\r\n",
                    " ",
                    " > ",
                    "\"",
                    "\"\"",
                    "#",
                    "#CIRC! ",
                    "#DIV/0!",
                    "#ERROR!",
                    "#N/A",
                    "#NAME?",
                    "#NUM!",
                    "#REF!",
                    "#VALUE!",
                    "$",
                    "%",
                    "&",
                    "'",
                    "'3",
                    "(",
                    ")",
                    "*",
                    "+",
                    ",",
                    "-",
                    ".",
                    "/",
                    "0",
                    "9",
                    ":",
                    "<",
                    "<=",
                    "<>",
                    "=",
                    "=IF(",
                    ">",
                    ">=",
                    "AVERAGE",
                    "COUNT",
                    "FALSE",
                    "IF",
                    "MAX",
                    "MIN",
                    "ROUND",
                    "SUM",
                    "TRUE",
                    "^",
                    "false",
                    "true",
                    "yes",
                ],
                consts: crate::seen::test_7,
                ..Mentions::NONE
            },
            draw: draw_141,
        },
    },
    Check {
        name: "sheet.number.quotient case[0]",
        what: What::Case(case_142),
    },
    Check {
        name: "sheet.number.quotient case[1]",
        what: What::Case(case_143),
    },
    Check {
        name: "sheet.number.quotient case[2]",
        what: What::Case(case_144),
    },
    Check {
        name: "sheet.number.quotient case[3]",
        what: What::Case(case_145),
    },
    Check {
        name: "sheet.number.quotient case[4]",
        what: What::Case(case_146),
    },
    Check {
        name: "sheet.number.quotient case[5]",
        what: What::Case(case_147),
    },
    Check {
        name: "sheet.number.common case[0]",
        what: What::Case(case_148),
    },
    Check {
        name: "sheet.number.common case[1]",
        what: What::Case(case_149),
    },
    Check {
        name: "sheet.number.common case[2]",
        what: What::Case(case_150),
    },
    Check {
        name: "sheet.number.ratio case[0]",
        what: What::Case(case_151),
    },
    Check {
        name: "sheet.number.ratio case[1]",
        what: What::Case(case_152),
    },
    Check {
        name: "sheet.number.ratio case[2]",
        what: What::Case(case_153),
    },
    Check {
        name: "sheet.number.ratio case[3]",
        what: What::Case(case_154),
    },
    Check {
        name: "sheet.number.ratio case[4]",
        what: What::Case(case_155),
    },
    Check {
        name: "sheet.number.ratio case[5]",
        what: What::Case(case_156),
    },
    Check {
        name: "sheet.number.ratio case[6]",
        what: What::Case(case_157),
    },
    Check {
        name: "sheet.number.raise case[0]",
        what: What::Case(case_158),
    },
    Check {
        name: "sheet.number.raise case[1]",
        what: What::Case(case_159),
    },
    Check {
        name: "sheet.number.raise case[2]",
        what: What::Case(case_160),
    },
    Check {
        name: "sheet.number.raise case[3]",
        what: What::Case(case_161),
    },
    Check {
        name: "sheet.number.raise case[4]",
        what: What::Case(case_162),
    },
    Check {
        name: "sheet.number.raise case[5]",
        what: What::Case(case_163),
    },
    Check {
        name: "sheet.number.raise case[6]",
        what: What::Case(case_164),
    },
    Check {
        name: "sheet.number.raise case[7]",
        what: What::Case(case_165),
    },
    Check {
        name: "sheet.number.round case[0]",
        what: What::Case(case_166),
    },
    Check {
        name: "sheet.number.round case[1]",
        what: What::Case(case_167),
    },
    Check {
        name: "sheet.number.round case[2]",
        what: What::Case(case_168),
    },
    Check {
        name: "sheet.number.round case[3]",
        what: What::Case(case_169),
    },
    Check {
        name: "sheet.number.written case[0]",
        what: What::Case(case_170),
    },
    Check {
        name: "sheet.number.written case[1]",
        what: What::Case(case_171),
    },
    Check {
        name: "sheet.number.written case[2]",
        what: What::Case(case_172),
    },
    Check {
        name: "sheet.number.written case[3]",
        what: What::Case(case_173),
    },
    Check {
        name: "sheet.number.text case[0]",
        what: What::Case(case_174),
    },
    Check {
        name: "sheet.number.text case[1]",
        what: What::Case(case_175),
    },
    Check {
        name: "sheet.number.text case[2]",
        what: What::Case(case_176),
    },
    Check {
        name: "sheet.number.text case[3]",
        what: What::Case(case_177),
    },
    Check {
        name: "sheet.number.text case[4]",
        what: What::Case(case_178),
    },
    Check {
        name: "sheet.number.unsigned case[0]",
        what: What::Case(case_179),
    },
    Check {
        name: "sheet.number.unsigned case[1]",
        what: What::Case(case_180),
    },
    Check {
        name: "sheet.number.unsigned case[2]",
        what: What::Case(case_181),
    },
    Check {
        name: "sheet.number.unsigned case[3]",
        what: What::Case(case_182),
    },
    Check {
        name: "sheet.number.unsigned case[4]",
        what: What::Case(case_183),
    },
    Check {
        name: "sheet.number.unsigned case[5]",
        what: What::Case(case_184),
    },
    Check {
        name: "sheet.number.unsigned case[6]",
        what: What::Case(case_185),
    },
    Check {
        name: "sheet.number.unsigned case[7]",
        what: What::Case(case_186),
    },
    Check {
        name: "sheet.number.unsigned case[8]",
        what: What::Case(case_187),
    },
    Check {
        name: "sheet.number.unsigned case[9]",
        what: What::Case(case_188),
    },
    Check {
        name: "sheet.number.unsigned case[10]",
        what: What::Case(case_189),
    },
    Check {
        name: "sheet.number.unsigned case[11]",
        what: What::Case(case_190),
    },
    Check {
        name: "sheet.number.unsigned case[12]",
        what: What::Case(case_191),
    },
    Check {
        name: "sheet.number.read case[0]",
        what: What::Case(case_192),
    },
    Check {
        name: "sheet.number.read case[1]",
        what: What::Case(case_193),
    },
    Check {
        name: "sheet.number.read case[2]",
        what: What::Case(case_194),
    },
    Check {
        name: "sheet.number.read case[3]",
        what: What::Case(case_195),
    },
    Check {
        name: "sheet.number.read case[4]",
        what: What::Case(case_196),
    },
    Check {
        name: "sheet.number.read case[5]",
        what: What::Case(case_197),
    },
    Check {
        name: "sheet.number.read case[6]",
        what: What::Case(case_198),
    },
    Check {
        name: "sheet.reader.words case[0]",
        what: What::Case(case_199),
    },
    Check {
        name: "sheet.reader.words case[1]",
        what: What::Case(case_200),
    },
    Check {
        name: "sheet.reader.words case[2]",
        what: What::Case(case_201),
    },
    Check {
        name: "sheet.reader.words case[3]",
        what: What::Case(case_202),
    },
    Check {
        name: "sheet.reader.reference case[0]",
        what: What::Case(case_203),
    },
    Check {
        name: "sheet.reader.reference case[1]",
        what: What::Case(case_204),
    },
    Check {
        name: "sheet.reader.reference case[2]",
        what: What::Case(case_205),
    },
    Check {
        name: "sheet.reader.reference case[3]",
        what: What::Case(case_206),
    },
    Check {
        name: "sheet.reader.reference case[4]",
        what: What::Case(case_207),
    },
    Check {
        name: "sheet.reader.reference case[5]",
        what: What::Case(case_208),
    },
    Check {
        name: "sheet.reader.reference case[6]",
        what: What::Case(case_209),
    },
    Check {
        name: "sheet.reader.read case[0]",
        what: What::Case(case_210),
    },
    Check {
        name: "sheet.reader.read case[1]",
        what: What::Case(case_211),
    },
    Check {
        name: "sheet.reader.read case[2]",
        what: What::Case(case_212),
    },
    Check {
        name: "sheet.reader.read case[3]",
        what: What::Case(case_213),
    },
    Check {
        name: "sheet.reader.read case[4]",
        what: What::Case(case_214),
    },
    Check {
        name: "sheet.reader.read case[5]",
        what: What::Case(case_215),
    },
    Check {
        name: "sheet.reader.read case[6]",
        what: What::Case(case_216),
    },
    Check {
        name: "sheet.reader.read case[7]",
        what: What::Case(case_217),
    },
    Check {
        name: "sheet.reader.read case[8]",
        what: What::Case(case_218),
    },
    Check {
        name: "sheet.reader.read case[9]",
        what: What::Case(case_219),
    },
    Check {
        name: "sheet.reader.read case[10]",
        what: What::Case(case_220),
    },
    Check {
        name: "sheet.reader.read case[11]",
        what: What::Case(case_221),
    },
    Check {
        name: "sheet.reader.read case[12]",
        what: What::Case(case_222),
    },
    Check {
        name: "sheet.reader.read case[13]",
        what: What::Case(case_223),
    },
    Check {
        name: "sheet.reader.read case[14]",
        what: What::Case(case_224),
    },
    Check {
        name: "sheet.reader.read case[15]",
        what: What::Case(case_225),
    },
    Check {
        name: "sheet.reader.read case[16]",
        what: What::Case(case_226),
    },
    Check {
        name: "sheet.reader.read case[17]",
        what: What::Case(case_227),
    },
    Check {
        name: "sheet.reader.read case[18]",
        what: What::Case(case_228),
    },
    Check {
        name: "sheet.reader.read case[19]",
        what: What::Case(case_229),
    },
    Check {
        name: "sheet.reader.read case[20]",
        what: What::Case(case_230),
    },
    Check {
        name: "sheet.reader.read case[21]",
        what: What::Case(case_231),
    },
    Check {
        name: "sheet.shift.moved case[0]",
        what: What::Case(case_232),
    },
    Check {
        name: "sheet.shift.moved case[1]",
        what: What::Case(case_233),
    },
    Check {
        name: "sheet.shift.moved case[2]",
        what: What::Case(case_234),
    },
    Check {
        name: "sheet.shift.moved case[3]",
        what: What::Case(case_235),
    },
    Check {
        name: "sheet.shift.moved case[4]",
        what: What::Case(case_236),
    },
    Check {
        name: "sheet.shift.stretched case[0]",
        what: What::Case(case_237),
    },
    Check {
        name: "sheet.shift.stretched case[1]",
        what: What::Case(case_238),
    },
    Check {
        name: "sheet.shift.stretched case[2]",
        what: What::Case(case_239),
    },
    Check {
        name: "sheet.shift.stretched case[3]",
        what: What::Case(case_240),
    },
    Check {
        name: "sheet.shift.stretched case[4]",
        what: What::Case(case_241),
    },
    Check {
        name: "sheet.shift.stretched case[5]",
        what: What::Case(case_242),
    },
    Check {
        name: "sheet.shift.stretched case[6]",
        what: What::Case(case_243),
    },
    Check {
        name: "sheet.shift.after case[0]",
        what: What::Case(case_244),
    },
    Check {
        name: "sheet.shift.after case[1]",
        what: What::Case(case_245),
    },
    Check {
        name: "sheet.shift.after case[2]",
        what: What::Case(case_246),
    },
    Check {
        name: "sheet.shift.after case[3]",
        what: What::Case(case_247),
    },
    Check {
        name: "sheet.shift.after case[4]",
        what: What::Case(case_248),
    },
    Check {
        name: "sheet.shift.after case[5]",
        what: What::Case(case_249),
    },
    Check {
        name: "sheet.shift.after case[6]",
        what: What::Case(case_250),
    },
    Check {
        name: "sheet.tests.circles.a_named_circle_is_one",
        what: What::Property {
            test: 8,
            mentions: Mentions {
                ints: &[0, 1, 3, 4, 702, 10000],
                ..Mentions::NONE
            },
            draw: draw_251,
        },
    },
    Check {
        name: "sheet.tests.circles.in_a_circle_when_it_needs_itself",
        what: What::Property {
            test: 9,
            mentions: Mentions {
                ints: &[
                    -1000000000000000000_i128,
                    -999999999999999999_i128,
                    -2,
                    -1,
                    0,
                    1,
                    2,
                    3,
                    4,
                    5,
                    10,
                    18,
                    26,
                    36,
                    46,
                    48,
                    57,
                    64,
                    65,
                    90,
                    95,
                    96,
                    97,
                    100,
                    122,
                    702,
                    1000,
                    10000,
                    999999999999999999_i128,
                    1000000000000000000_i128,
                ],
                texts: &[
                    "\t",
                    "\n",
                    "\r",
                    " ",
                    " > ",
                    "\"",
                    "\"\"",
                    "#",
                    "#CIRC! ",
                    "#DIV/0!",
                    "#ERROR!",
                    "#N/A",
                    "#NAME?",
                    "#NUM!",
                    "#REF!",
                    "#VALUE!",
                    "$",
                    "%",
                    "&",
                    "'",
                    "'3",
                    "(",
                    ")",
                    "*",
                    "+",
                    ",",
                    "-",
                    ".",
                    "/",
                    "0",
                    "9",
                    ":",
                    "<",
                    "<=",
                    "<>",
                    "=",
                    "=IF(",
                    ">",
                    ">=",
                    "AVERAGE",
                    "COUNT",
                    "FALSE",
                    "IF",
                    "MAX",
                    "MIN",
                    "ROUND",
                    "SUM",
                    "TRUE",
                    "^",
                    "false",
                    "true",
                    "yes",
                ],
                consts: crate::seen::test_9,
                ..Mentions::NONE
            },
            draw: draw_252,
        },
    },
    Check {
        name: "sheet.tests.contents.shown_and_typed_again",
        what: What::Property {
            test: 10,
            mentions: Mentions {
                ints: &[
                    -999999999999999999_i128,
                    0,
                    1,
                    2,
                    3,
                    4,
                    5,
                    6,
                    7,
                    8,
                    10,
                    18,
                    26,
                    36,
                    46,
                    48,
                    57,
                    65,
                    90,
                    95,
                    96,
                    97,
                    100,
                    122,
                    702,
                    1000,
                    10000,
                    999999999999999999_i128,
                ],
                texts: &[
                    "\t",
                    "\n",
                    "\r",
                    " ",
                    "\"",
                    "\"\"",
                    "#",
                    "#DIV/0!",
                    "#N/A",
                    "#NAME?",
                    "#NUM!",
                    "#REF!",
                    "#VALUE!",
                    "$",
                    "%",
                    "&",
                    "'",
                    "(",
                    ")",
                    "*",
                    "+",
                    ",",
                    "-",
                    ".",
                    "/",
                    "0",
                    "9",
                    ":",
                    "<",
                    "<=",
                    "<>",
                    "=",
                    ">",
                    ">=",
                    "AVERAGE",
                    "COUNT",
                    "FALSE",
                    "IF",
                    "MAX",
                    "MIN",
                    "ROUND",
                    "SUM",
                    "TRUE",
                    "^",
                    "false",
                    "true",
                ],
                consts: crate::seen::test_10,
                ..Mentions::NONE
            },
            draw: draw_253,
        },
    },
    Check {
        name: "sheet.tests.contents.shown_and_typed_again_in_pieces",
        what: What::Property {
            test: 11,
            mentions: Mentions {
                ints: &[
                    -999999999999999999_i128,
                    0,
                    1,
                    2,
                    3,
                    4,
                    5,
                    6,
                    7,
                    8,
                    10,
                    18,
                    24,
                    26,
                    36,
                    46,
                    48,
                    57,
                    65,
                    90,
                    95,
                    96,
                    97,
                    100,
                    122,
                    702,
                    1000,
                    10000,
                    999999999999999999_i128,
                ],
                texts: &[
                    "\t",
                    "\n",
                    "\r",
                    " ",
                    "\"",
                    "\"\"",
                    "\"a\"",
                    "#",
                    "#DIV/0!",
                    "#N/A",
                    "#NAME?",
                    "#NUM!",
                    "#REF!",
                    "#VALUE!",
                    "$",
                    "$b$2",
                    "%",
                    "&",
                    "'",
                    "(",
                    ")",
                    "*",
                    "+",
                    ",",
                    "-",
                    ".",
                    "/",
                    "0",
                    "0.50",
                    "1",
                    "9",
                    ":",
                    "<",
                    "<=",
                    "<>",
                    "=",
                    ">",
                    ">=",
                    "A1",
                    "AVERAGE",
                    "COUNT",
                    "FALSE",
                    "IF",
                    "MAX",
                    "MIN",
                    "ROUND",
                    "SUM",
                    "TRUE",
                    "^",
                    "false",
                    "sum(",
                    "tax",
                    "true",
                ],
                consts: crate::seen::test_11,
                ..Mentions::NONE
            },
            draw: draw_254,
        },
    },
    Check {
        name: "sheet.tests.contents.a_formula_shown_and_typed_again",
        what: What::Property {
            test: 12,
            mentions: Mentions {
                ints: &[
                    -999999999999999999_i128,
                    0,
                    1,
                    2,
                    3,
                    4,
                    5,
                    6,
                    7,
                    8,
                    10,
                    18,
                    26,
                    36,
                    46,
                    48,
                    57,
                    65,
                    90,
                    95,
                    96,
                    97,
                    100,
                    122,
                    702,
                    1000,
                    10000,
                    999999999999999999_i128,
                ],
                texts: &[
                    "\t",
                    "\n",
                    "\r",
                    " ",
                    "\"",
                    "\"\"",
                    "#",
                    "#DIV/0!",
                    "#N/A",
                    "#NAME?",
                    "#NUM!",
                    "#REF!",
                    "#VALUE!",
                    "$",
                    "%",
                    "&",
                    "'",
                    "(",
                    ")",
                    "*",
                    "+",
                    ",",
                    "-",
                    ".",
                    "/",
                    "0",
                    "9",
                    ":",
                    "<",
                    "<=",
                    "<>",
                    "=",
                    ">",
                    ">=",
                    "AVERAGE",
                    "COUNT",
                    "FALSE",
                    "IF",
                    "MAX",
                    "MIN",
                    "ROUND",
                    "SUM",
                    "TRUE",
                    "^",
                    "false",
                    "true",
                ],
                consts: crate::seen::test_12,
                ..Mentions::NONE
            },
            draw: draw_255,
        },
    },
    Check {
        name: "sheet.tests.corner.typed case[0]",
        what: What::Case(case_256),
    },
    Check {
        name: "sheet.tests.corner.typed case[1]",
        what: What::Case(case_257),
    },
    Check {
        name: "sheet.tests.corner.typed case[2]",
        what: What::Case(case_258),
    },
    Check {
        name: "sheet.tests.formulas.written_and_read_again",
        what: What::Property {
            test: 13,
            mentions: Mentions {
                ints: &[
                    -999999999999999999_i128,
                    0,
                    1,
                    2,
                    3,
                    4,
                    5,
                    6,
                    7,
                    8,
                    10,
                    18,
                    26,
                    36,
                    46,
                    48,
                    57,
                    65,
                    90,
                    95,
                    96,
                    97,
                    100,
                    122,
                    702,
                    10000,
                    999999999999999999_i128,
                ],
                texts: &[
                    "\t",
                    "\n",
                    "\r",
                    " ",
                    "\"",
                    "\"\"",
                    "#",
                    "#DIV/0!",
                    "#N/A",
                    "#NAME?",
                    "#NUM!",
                    "#REF!",
                    "#VALUE!",
                    "$",
                    "%",
                    "&",
                    "(",
                    ")",
                    "*",
                    "+",
                    ",",
                    "-",
                    ".",
                    "/",
                    "0",
                    "9",
                    ":",
                    "<",
                    "<=",
                    "<>",
                    "=",
                    ">",
                    ">=",
                    "AVERAGE",
                    "COUNT",
                    "FALSE",
                    "IF",
                    "MAX",
                    "MIN",
                    "ROUND",
                    "SUM",
                    "TRUE",
                    "^",
                    "false",
                    "true",
                ],
                consts: crate::seen::test_13,
                ..Mentions::NONE
            },
            draw: draw_259,
        },
    },
    Check {
        name: "sheet.tests.functions.a_sum_is_its_plus_signs",
        what: What::Claim {
            law: "sheet.tests.functions.a_sum_is_its_plus_signs",
            has_params: true,
            mentions: Mentions {
                ints: &[
                    -1000000000000000000_i128,
                    -999999999999999999_i128,
                    -1,
                    0,
                    1,
                    2,
                    3,
                    5,
                    10,
                    18,
                    26,
                    46,
                    48,
                    57,
                    64,
                    65,
                    90,
                    95,
                    96,
                    97,
                    100,
                    122,
                    702,
                    10000,
                    999999999999999999_i128,
                    1000000000000000000_i128,
                ],
                texts: &[
                    " > ",
                    "#CIRC! ",
                    "#DIV/0!",
                    "#ERROR!",
                    "#N/A",
                    "#NAME?",
                    "#NUM!",
                    "#REF!",
                    "#VALUE!",
                    "%",
                    "+",
                    "-",
                    ".",
                    "0",
                    "AVERAGE",
                    "COUNT",
                    "FALSE",
                    "IF",
                    "MAX",
                    "MIN",
                    "ROUND",
                    "SUM",
                    "TRUE",
                    "false",
                    "true",
                ],
                consts: crate::seen::law_4,
                ..Mentions::NONE
            },
            draw: law_4,
        },
    },
    Check {
        name: "sheet.tests.functions.what_goes_first case[0]",
        what: What::TestCase {
            test: 14,
            args: case_261,
        },
    },
    Check {
        name: "sheet.tests.functions.what_goes_first case[1]",
        what: What::TestCase {
            test: 14,
            args: case_262,
        },
    },
    Check {
        name: "sheet.tests.functions.what_goes_first case[2]",
        what: What::TestCase {
            test: 14,
            args: case_263,
        },
    },
    Check {
        name: "sheet.tests.functions.what_goes_first case[3]",
        what: What::TestCase {
            test: 14,
            args: case_264,
        },
    },
    Check {
        name: "sheet.tests.functions.what_goes_first case[4]",
        what: What::TestCase {
            test: 14,
            args: case_265,
        },
    },
    Check {
        name: "sheet.tests.functions.what_goes_first case[5]",
        what: What::TestCase {
            test: 14,
            args: case_266,
        },
    },
    Check {
        name: "sheet.tests.functions.what_goes_first case[6]",
        what: What::TestCase {
            test: 14,
            args: case_267,
        },
    },
    Check {
        name: "sheet.tests.functions.what_goes_first case[7]",
        what: What::TestCase {
            test: 14,
            args: case_268,
        },
    },
    Check {
        name: "sheet.tests.functions.what_goes_first case[8]",
        what: What::TestCase {
            test: 14,
            args: case_269,
        },
    },
    Check {
        name: "sheet.tests.functions.what_goes_first case[9]",
        what: What::TestCase {
            test: 14,
            args: case_270,
        },
    },
    Check {
        name: "sheet.tests.functions.what_goes_first case[10]",
        what: What::TestCase {
            test: 14,
            args: case_271,
        },
    },
    Check {
        name: "sheet.tests.functions.what_goes_first case[11]",
        what: What::TestCase {
            test: 14,
            args: case_272,
        },
    },
    Check {
        name: "sheet.tests.functions.what_goes_first case[12]",
        what: What::TestCase {
            test: 14,
            args: case_273,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[0]",
        what: What::TestCase {
            test: 15,
            args: case_274,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[1]",
        what: What::TestCase {
            test: 15,
            args: case_275,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[2]",
        what: What::TestCase {
            test: 15,
            args: case_276,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[3]",
        what: What::TestCase {
            test: 15,
            args: case_277,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[4]",
        what: What::TestCase {
            test: 15,
            args: case_278,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[5]",
        what: What::TestCase {
            test: 15,
            args: case_279,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[6]",
        what: What::TestCase {
            test: 15,
            args: case_280,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[7]",
        what: What::TestCase {
            test: 15,
            args: case_281,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[8]",
        what: What::TestCase {
            test: 15,
            args: case_282,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[9]",
        what: What::TestCase {
            test: 15,
            args: case_283,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[10]",
        what: What::TestCase {
            test: 15,
            args: case_284,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[11]",
        what: What::TestCase {
            test: 15,
            args: case_285,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[12]",
        what: What::TestCase {
            test: 15,
            args: case_286,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[13]",
        what: What::TestCase {
            test: 15,
            args: case_287,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[14]",
        what: What::TestCase {
            test: 15,
            args: case_288,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[15]",
        what: What::TestCase {
            test: 15,
            args: case_289,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[16]",
        what: What::TestCase {
            test: 15,
            args: case_290,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[17]",
        what: What::TestCase {
            test: 15,
            args: case_291,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[18]",
        what: What::TestCase {
            test: 15,
            args: case_292,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[19]",
        what: What::TestCase {
            test: 15,
            args: case_293,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[20]",
        what: What::TestCase {
            test: 15,
            args: case_294,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[21]",
        what: What::TestCase {
            test: 15,
            args: case_295,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[22]",
        what: What::TestCase {
            test: 15,
            args: case_296,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[23]",
        what: What::TestCase {
            test: 15,
            args: case_297,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[24]",
        what: What::TestCase {
            test: 15,
            args: case_298,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[25]",
        what: What::TestCase {
            test: 15,
            args: case_299,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[26]",
        what: What::TestCase {
            test: 15,
            args: case_300,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[27]",
        what: What::TestCase {
            test: 15,
            args: case_301,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[28]",
        what: What::TestCase {
            test: 15,
            args: case_302,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[29]",
        what: What::TestCase {
            test: 15,
            args: case_303,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[30]",
        what: What::TestCase {
            test: 15,
            args: case_304,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[31]",
        what: What::TestCase {
            test: 15,
            args: case_305,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[32]",
        what: What::TestCase {
            test: 15,
            args: case_306,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[33]",
        what: What::TestCase {
            test: 15,
            args: case_307,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[34]",
        what: What::TestCase {
            test: 15,
            args: case_308,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[35]",
        what: What::TestCase {
            test: 15,
            args: case_309,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[36]",
        what: What::TestCase {
            test: 15,
            args: case_310,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[37]",
        what: What::TestCase {
            test: 15,
            args: case_311,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[38]",
        what: What::TestCase {
            test: 15,
            args: case_312,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[39]",
        what: What::TestCase {
            test: 15,
            args: case_313,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[40]",
        what: What::TestCase {
            test: 15,
            args: case_314,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[41]",
        what: What::TestCase {
            test: 15,
            args: case_315,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[42]",
        what: What::TestCase {
            test: 15,
            args: case_316,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[43]",
        what: What::TestCase {
            test: 15,
            args: case_317,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[44]",
        what: What::TestCase {
            test: 15,
            args: case_318,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[45]",
        what: What::TestCase {
            test: 15,
            args: case_319,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[46]",
        what: What::TestCase {
            test: 15,
            args: case_320,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[47]",
        what: What::TestCase {
            test: 15,
            args: case_321,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[48]",
        what: What::TestCase {
            test: 15,
            args: case_322,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[49]",
        what: What::TestCase {
            test: 15,
            args: case_323,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[50]",
        what: What::TestCase {
            test: 15,
            args: case_324,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[51]",
        what: What::TestCase {
            test: 15,
            args: case_325,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[52]",
        what: What::TestCase {
            test: 15,
            args: case_326,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[53]",
        what: What::TestCase {
            test: 15,
            args: case_327,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[54]",
        what: What::TestCase {
            test: 15,
            args: case_328,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[55]",
        what: What::TestCase {
            test: 15,
            args: case_329,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[56]",
        what: What::TestCase {
            test: 15,
            args: case_330,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[57]",
        what: What::TestCase {
            test: 15,
            args: case_331,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[58]",
        what: What::TestCase {
            test: 15,
            args: case_332,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[59]",
        what: What::TestCase {
            test: 15,
            args: case_333,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[60]",
        what: What::TestCase {
            test: 15,
            args: case_334,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[61]",
        what: What::TestCase {
            test: 15,
            args: case_335,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[62]",
        what: What::TestCase {
            test: 15,
            args: case_336,
        },
    },
    Check {
        name: "sheet.tests.functions.what_a_formula_is_worth case[63]",
        what: What::TestCase {
            test: 15,
            args: case_337,
        },
    },
    Check {
        name: "sheet.tests.functions.what_cells_are_worth case[0]",
        what: What::TestCase {
            test: 16,
            args: case_338,
        },
    },
    Check {
        name: "sheet.tests.functions.what_cells_are_worth case[1]",
        what: What::TestCase {
            test: 16,
            args: case_339,
        },
    },
    Check {
        name: "sheet.tests.functions.what_cells_are_worth case[2]",
        what: What::TestCase {
            test: 16,
            args: case_340,
        },
    },
    Check {
        name: "sheet.tests.functions.what_cells_are_worth case[3]",
        what: What::TestCase {
            test: 16,
            args: case_341,
        },
    },
    Check {
        name: "sheet.tests.functions.what_cells_are_worth case[4]",
        what: What::TestCase {
            test: 16,
            args: case_342,
        },
    },
    Check {
        name: "sheet.tests.functions.what_cells_are_worth case[5]",
        what: What::TestCase {
            test: 16,
            args: case_343,
        },
    },
    Check {
        name: "sheet.tests.functions.what_cells_are_worth case[6]",
        what: What::TestCase {
            test: 16,
            args: case_344,
        },
    },
    Check {
        name: "sheet.tests.functions.what_cells_are_worth case[7]",
        what: What::TestCase {
            test: 16,
            args: case_345,
        },
    },
    Check {
        name: "sheet.tests.functions.what_cells_are_worth case[8]",
        what: What::TestCase {
            test: 16,
            args: case_346,
        },
    },
    Check {
        name: "sheet.tests.functions.what_cells_are_worth case[9]",
        what: What::TestCase {
            test: 16,
            args: case_347,
        },
    },
    Check {
        name: "sheet.tests.functions.two_signs_are_read_back",
        what: What::Test(17),
    },
    Check {
        name: "sheet.tests.limits.a_file_that_is_too_large",
        what: What::Test(18),
    },
    Check {
        name: "sheet.tests.limits.nothing_that_is_read_falls_off",
        what: What::Test(19),
    },
    Check {
        name: "sheet.tests.limits.the_longest_formula",
        what: What::Test(20),
    },
    Check {
        name: "sheet.tests.limits.the_longest_name",
        what: What::Test(21),
    },
    Check {
        name: "sheet.tests.limits.nothing_asked_is_nothing_answered",
        what: What::Test(22),
    },
    Check {
        name: "sheet.tests.limits.the_far_corner_is_a_table",
        what: What::Test(23),
    },
    Check {
        name: "sheet.tests.lines.a_line_in_and_out_changes_nothing",
        what: What::Property {
            test: 24,
            mentions: Mentions {
                ints: &[
                    -1000000000000000000_i128,
                    -999999999999999999_i128,
                    -2,
                    -1,
                    0,
                    1,
                    2,
                    3,
                    4,
                    5,
                    10,
                    18,
                    26,
                    36,
                    46,
                    48,
                    57,
                    64,
                    65,
                    90,
                    95,
                    96,
                    97,
                    100,
                    122,
                    702,
                    1000,
                    10000,
                    999999999999999999_i128,
                    1000000000000000000_i128,
                ],
                texts: &[
                    "\t",
                    "\n",
                    "\r",
                    " ",
                    " > ",
                    "\"",
                    "\"\"",
                    "#",
                    "#CIRC! ",
                    "#DIV/0!",
                    "#ERROR!",
                    "#N/A",
                    "#NAME?",
                    "#NUM!",
                    "#REF!",
                    "#VALUE!",
                    "$",
                    "%",
                    "&",
                    "'",
                    "'3",
                    "(",
                    ")",
                    "*",
                    "+",
                    ",",
                    "-",
                    ".",
                    "/",
                    "0",
                    "9",
                    ":",
                    "<",
                    "<=",
                    "<>",
                    "=",
                    "=IF(",
                    ">",
                    ">=",
                    "AVERAGE",
                    "COUNT",
                    "FALSE",
                    "IF",
                    "MAX",
                    "MIN",
                    "ROUND",
                    "SUM",
                    "TRUE",
                    "^",
                    "false",
                    "true",
                    "yes",
                ],
                consts: crate::seen::test_24,
                ..Mentions::NONE
            },
            draw: draw_355,
        },
    },
    Check {
        name: "sheet.tests.tables.written_and_read_again",
        what: What::Property {
            test: 25,
            mentions: Mentions {
                ints: &[0, 1, 2],
                texts: &["\n", "\r", "\r\n", "\"", "\"\"", ","],
                ..Mentions::NONE
            },
            draw: draw_356,
        },
    },
    Check {
        name: "sheet.value.trouble_text case[0]",
        what: What::Case(case_357),
    },
    Check {
        name: "sheet.value.trouble_text case[1]",
        what: What::Case(case_358),
    },
    Check {
        name: "sheet.writer.ref_text case[0]",
        what: What::Case(case_359),
    },
    Check {
        name: "sheet.writer.ref_text case[1]",
        what: What::Case(case_360),
    },
    Check {
        name: "sheet.writer.text case[0]",
        what: What::Case(case_361),
    },
    Check {
        name: "sheet.writer.text case[1]",
        what: What::Case(case_362),
    },
    Check {
        name: "sheet.writer.text case[2]",
        what: What::Case(case_363),
    },
    Check {
        name: "sheet.writer.text case[3]",
        what: What::Case(case_364),
    },
    Check {
        name: "sheet.writer.text case[4]",
        what: What::Case(case_365),
    },
];

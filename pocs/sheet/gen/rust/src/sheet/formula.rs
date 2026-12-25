//! Module `sheet.formula`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, Int, Opt, R, Show};

/// the errors every spreadsheet has, by the names everybody knows; a formula may hold one
///
/// Sum `sheet.formula.Code`, `sheet/formula.slg:11`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Code {
    DivZero,
    NoValue,
    NoRef,
    NoName,
    NoNumber,
    NotThere,
}

impl Show for Code {
    fn show(&self) -> String {
        match self {
            Code::DivZero => "DivZero".to_string(),
            Code::NoValue => "NoValue".to_string(),
            Code::NoRef => "NoRef".to_string(),
            Code::NoName => "NoName".to_string(),
            Code::NoNumber => "NoNumber".to_string(),
            Code::NotThere => "NotThere".to_string(),
        }
    }
}

/// Sum `sheet.formula.Reckoning`, `sheet/formula.slg:25`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Reckoning {
    Power,
    Times,
    Over,
    Plus,
    Minus,
}

impl Show for Reckoning {
    fn show(&self) -> String {
        match self {
            Reckoning::Power => "Power".to_string(),
            Reckoning::Times => "Times".to_string(),
            Reckoning::Over => "Over".to_string(),
            Reckoning::Plus => "Plus".to_string(),
            Reckoning::Minus => "Minus".to_string(),
        }
    }
}

/// Sum `sheet.formula.Comparing`, `sheet/formula.slg:26`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Comparing {
    Same,
    Differs,
    Less,
    AtMost,
    More,
    AtLeast,
}

impl Show for Comparing {
    fn show(&self) -> String {
        match self {
            Comparing::Same => "Same".to_string(),
            Comparing::Differs => "Differs".to_string(),
            Comparing::Less => "Less".to_string(),
            Comparing::AtMost => "AtMost".to_string(),
            Comparing::More => "More".to_string(),
            Comparing::AtLeast => "AtLeast".to_string(),
        }
    }
}

/// reckoning wants numbers, joining texts, and comparing takes whatever there is
///
/// Sum `sheet.formula.Op`, `sheet/formula.slg:28`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Op {
    Reckon { by: Reckoning },
    Join,
    Compare { by: Comparing },
}

impl Show for Op {
    fn show(&self) -> String {
        match self {
            Op::Reckon { by } => rt::show::record("Reckon", &[("by", by.show())]),
            Op::Join => "Join".to_string(),
            Op::Compare { by } => rt::show::record("Compare", &[("by", by.show())]),
        }
    }
}

/// Sum `sheet.formula.Func`, `sheet/formula.slg:65`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Func {
    Sum,
    Min,
    Max,
    Count,
    Average,
    Round,
    If,
}

impl Show for Func {
    fn show(&self) -> String {
        match self {
            Func::Sum => "Sum".to_string(),
            Func::Min => "Min".to_string(),
            Func::Max => "Max".to_string(),
            Func::Count => "Count".to_string(),
            Func::Average => "Average".to_string(),
            Func::Round => "Round".to_string(),
            Func::If => "If".to_string(),
        }
    }
}

/// Type `sheet.formula.Name`, `sheet/formula.slg:118`.
/// Checked against `Text where is_name(self)` wherever a value of it is given.
pub type Name = String;

/// Type `sheet.formula.Stranger`, `sheet/formula.slg:119`.
/// Checked against `Text where is_stranger(self)` wherever a value of it is given.
pub type Stranger = String;

/// a `$` keeps a line where it is when a formula is copied; nothing here copies, so it is only kept
///
/// Record `sheet.formula.Ref`, `sheet/formula.slg:121`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Ref {
    pub row: i64,
    pub col: i64,
    pub row_fixed: bool,
    pub col_fixed: bool,
}

impl Show for Ref {
    fn show(&self) -> String {
        rt::show::record(
            "Ref",
            &[
                ("row", Int::from(self.row).show()),
                ("col", Int::from(self.col).show()),
                ("row_fixed", self.row_fixed.show()),
                ("col_fixed", self.col_fixed.show()),
            ],
        )
    }
}

impl Ref {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new(
        row: Int,
        col: Int,
        row_fixed: Option<bool>,
        col_fixed: Option<bool>,
    ) -> R<Self> {
        rt::claim(crate::conform::row_no(&row)?, "field `row`")?;
        rt::claim(crate::conform::col_no(&col)?, "field `col`")?;
        let row_fixed = row_fixed.unwrap_or_default();
        let col_fixed = col_fixed.unwrap_or_default();
        Ok(Ref {
            row: rt::word::fit::<i64>(row)?,
            col: rt::word::fit::<i64>(col)?,
            row_fixed,
            col_fixed,
        })
    }
}

/// Record `sheet.formula.Corners`, `sheet/formula.slg:124`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Corners {
    pub from: Ref,
    pub to: Ref,
}

impl Show for Corners {
    fn show(&self) -> String {
        rt::show::record(
            "Corners",
            &[("from", self.from.show()), ("to", self.to.show())],
        )
    }
}

/// Type `sheet.formula.Area`, `sheet/formula.slg:128`.
/// Checked against `Corners where in_order(self)` wherever a value of it is given.
pub type Area = Corners;

/// Sum `sheet.formula.Expr`, `sheet/formula.slg:130`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Expr {
    Amount { is: crate::sheet::number::Literal },
    Quote { text: String },
    Truth { on: bool },
    Fault { code: Code },
    At { cell: Ref },
    Many { area: Corners },
    Negated { of: Box<Expr> },
    Percent { of: Box<Expr> },
    Two { op: Op, left: Box<Expr>, right: Box<Expr> },
    Call { func: Func, args: Vec<Expr> },
    Unknown { name: String, args: Vec<Expr> },
    Named { name: String },
}

impl Show for Expr {
    fn show(&self) -> String {
        match self {
            Expr::Amount { is } => rt::show::record("Amount", &[("is", is.show())]),
            Expr::Quote { text } => rt::show::record("Quote", &[("text", text.show())]),
            Expr::Truth { on } => rt::show::record("Truth", &[("on", on.show())]),
            Expr::Fault { code } => rt::show::record("Fault", &[("code", code.show())]),
            Expr::At { cell } => rt::show::record("At", &[("cell", cell.show())]),
            Expr::Many { area } => rt::show::record("Many", &[("area", area.show())]),
            Expr::Negated { of } => rt::show::record("Negated", &[("of", of.show())]),
            Expr::Percent { of } => rt::show::record("Percent", &[("of", of.show())]),
            Expr::Two { op, left, right } => {
                rt::show::record(
                    "Two",
                    &[("op", op.show()), ("left", left.show()), ("right", right.show())],
                )
            }
            Expr::Call { func, args } => {
                rt::show::record("Call", &[("func", func.show()), ("args", args.show())])
            }
            Expr::Unknown { name, args } => {
                rt::show::record(
                    "Unknown",
                    &[("name", name.show()), ("args", args.show())],
                )
            }
            Expr::Named { name } => rt::show::record("Named", &[("name", name.show())]),
        }
    }
}

impl Expr {
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new_amount(is: crate::sheet::number::Literal) -> R<Self> {
        rt::claim(crate::conform::unsigned(&is)?, "field `is`")?;
        Ok(Expr::Amount { is })
    }
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new_many(area: Corners) -> R<Self> {
        rt::claim(crate::conform::area(&area)?, "field `area`")?;
        Ok(Expr::Many { area })
    }
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new_unknown(name: String, args: Vec<Expr>) -> R<Self> {
        rt::claim(crate::conform::stranger(&name)?, "field `name`")?;
        Ok(Expr::Unknown { name, args })
    }
    /// Builds one, checking every field in order; a field left out (`None`) takes its default.
    pub fn new_named(name: String) -> R<Self> {
        rt::claim(crate::conform::name(&name)?, "field `name`")?;
        Ok(Expr::Named { name })
    }
}

/// The claim `is_name(self)`.
pub fn name_holds(self_: &str) -> R<bool> {
    is_name(self_)
}

/// The claim `is_stranger(self)`.
pub fn stranger_holds(self_: &str) -> R<bool> {
    is_stranger(self_)
}

/// The claim `in_order(self)`.
pub fn area_holds(self_: &Corners) -> R<bool> {
    in_order(self_)
}

/// Constant `sheet.formula.all_codes`, `sheet/formula.slg:14`.
pub fn all_codes() -> R<&'static Vec<Code>> {
    static KEPT: std::sync::OnceLock<Vec<Code>> = std::sync::OnceLock::new();
    rt::memo::once(
        &KEPT,
        || {
            Ok(
                vec![
                    Code::DivZero,
                    Code::NoValue,
                    Code::NoRef,
                    Code::NoName,
                    Code::NoNumber,
                    Code::NotThere,
                ],
            )
        },
    )
}

/// Constant `sheet.formula.all_ops`, `sheet/formula.slg:31`.
pub fn all_ops() -> R<&'static Vec<Op>> {
    static KEPT: std::sync::OnceLock<Vec<Op>> = std::sync::OnceLock::new();
    rt::memo::once(
        &KEPT,
        || {
            Ok(
                vec![
                    Op::Reckon { by: Reckoning::Power },
                    Op::Reckon { by: Reckoning::Times },
                    Op::Reckon { by: Reckoning::Over },
                    Op::Reckon { by: Reckoning::Plus },
                    Op::Reckon { by: Reckoning::Minus },
                    Op::Join,
                    Op::Compare { by: Comparing::Same },
                    Op::Compare {
                        by: Comparing::Differs,
                    },
                    Op::Compare { by: Comparing::Less },
                    Op::Compare {
                        by: Comparing::AtMost,
                    },
                    Op::Compare { by: Comparing::More },
                    Op::Compare {
                        by: Comparing::AtLeast,
                    },
                ],
            )
        },
    )
}

/// Constant `sheet.formula.percent_strength`, `sheet/formula.slg:62`.
pub const PERCENT_STRENGTH: Int = 6;

/// Constant `sheet.formula.negation_strength`, `sheet/formula.slg:63`.
pub const NEGATION_STRENGTH: Int = 7;

/// Constant `sheet.formula.all_funcs`, `sheet/formula.slg:67`.
pub fn all_funcs() -> R<&'static Vec<Func>> {
    static KEPT: std::sync::OnceLock<Vec<Func>> = std::sync::OnceLock::new();
    rt::memo::once(
        &KEPT,
        || {
            Ok(
                vec![
                    Func::Sum,
                    Func::Min,
                    Func::Max,
                    Func::Count,
                    Func::Average,
                    Func::Round,
                    Func::If,
                ],
            )
        },
    )
}

/// Fn `sheet.formula.code_text`, `sheet/formula.slg:16`.
pub fn code_text(c: &Code) -> R<String> {
    Ok(
        match c {
            Code::DivZero => String::from("#DIV/0!"),
            Code::NoValue => String::from("#VALUE!"),
            Code::NoRef => String::from("#REF!"),
            Code::NoName => String::from("#NAME?"),
            Code::NoNumber => String::from("#NUM!"),
            Code::NotThere => String::from("#N/A"),
        },
    )
}

/// Fn `sheet.formula.sign`, `sheet/formula.slg:36`.
pub fn sign(op: &Op) -> R<String> {
    Ok(
        if let Op::Reckon { by: tmp1, .. } = op && let Reckoning::Power = tmp1 {
            String::from("^")
        } else if let Op::Reckon { by: tmp2, .. } = op && let Reckoning::Times = tmp2 {
            String::from("*")
        } else if let Op::Reckon { by: tmp3, .. } = op && let Reckoning::Over = tmp3 {
            String::from("/")
        } else if let Op::Reckon { by: tmp4, .. } = op && let Reckoning::Plus = tmp4 {
            String::from("+")
        } else if let Op::Reckon { by: tmp5, .. } = op && let Reckoning::Minus = tmp5 {
            String::from("-")
        } else if let Op::Join = op {
            String::from("&")
        } else if let Op::Compare { by: tmp6, .. } = op && let Comparing::Same = tmp6 {
            String::from("=")
        } else if let Op::Compare { by: tmp7, .. } = op && let Comparing::Differs = tmp7
        {
            String::from("<>")
        } else if let Op::Compare { by: tmp8, .. } = op && let Comparing::Less = tmp8 {
            String::from("<")
        } else if let Op::Compare { by: tmp9, .. } = op && let Comparing::AtMost = tmp9 {
            String::from("<=")
        } else if let Op::Compare { by: tmp10, .. } = op && let Comparing::More = tmp10 {
            String::from(">")
        } else if let Op::Compare { by: tmp11, .. } = op
            && let Comparing::AtLeast = tmp11
        {
            String::from(">=")
        } else {
            return Err(rt::stop("E-RUNTIME", "no arm matches"))
        },
    )
}

/// which sign takes its operands first; all of them group from the left, `^` too
///
/// Fn `sheet.formula.strength`, `sheet/formula.slg:51`.
pub fn strength(op: &Op) -> R<Int> {
    Ok(
        if let Op::Reckon { by: tmp1, .. } = op && let Reckoning::Power = tmp1 {
            5
        } else if let Op::Reckon { by: tmp2, .. } = op && let Reckoning::Times = tmp2 {
            4
        } else if let Op::Reckon { by: tmp3, .. } = op && let Reckoning::Over = tmp3 {
            4
        } else if let Op::Reckon { by: tmp4, .. } = op && let Reckoning::Plus = tmp4 {
            3
        } else if let Op::Reckon { by: tmp5, .. } = op && let Reckoning::Minus = tmp5 {
            3
        } else if let Op::Join = op {
            2
        } else if let Op::Compare { .. } = op {
            1
        } else {
            return Err(rt::stop("E-RUNTIME", "no arm matches"))
        },
    )
}

/// Fn `sheet.formula.func_text`, `sheet/formula.slg:69`.
pub fn func_text(f: &Func) -> R<String> {
    Ok(
        match f {
            Func::Sum => String::from("SUM"),
            Func::Min => String::from("MIN"),
            Func::Max => String::from("MAX"),
            Func::Count => String::from("COUNT"),
            Func::Average => String::from("AVERAGE"),
            Func::Round => String::from("ROUND"),
            Func::If => String::from("IF"),
        },
    )
}

/// Fn `sheet.formula.func_named`, `sheet/formula.slg:79`.
pub fn func_named(typed: &str) -> R<Opt<Func>> {
    rt::list::find(
        all_funcs()?,
        |it: &Func| -> R<bool> {
            Ok(rt::text::lower(&func_text(it)?) == rt::text::lower(typed))
        },
    )
}

/// Fn `sheet.formula.truth_named`, `sheet/formula.slg:83`.
pub fn truth_named(typed: &str) -> R<Opt<bool>> {
    Ok(
        if rt::text::lower(typed) == "true" {
            Opt::Some(true)
        } else {
            if rt::text::lower(typed) == "false" { Opt::Some(false) } else { Opt::None }
        },
    )
}

/// the characters a name is made of, without the `$` that only a reference has
///
/// Fn `sheet.formula.in_name`, `sheet/formula.slg:88`.
pub fn in_name(code: u8) -> R<bool> {
    Ok(
        (97_u8..=122_u8).contains(&code) || (65_u8..=90_u8).contains(&code)
            || (48_u8..=57_u8).contains(&code) || code == 95_u8 || code == 46_u8,
    )
}

/// a name nobody gave a meaning: neither a cell nor a truth value
///
/// Fn `sheet.formula.is_name`, `sheet/formula.slg:92`.
pub fn is_name(typed: &str) -> R<bool> {
    let tmp1 = 1;
    Ok(
        ((((({
            let tmp2 = rt::text::size(typed);
            tmp1 <= tmp2
                && {
                    let tmp3 = 100;
                    tmp2 <= tmp3
                }
        })
            && rt::list::all(
                &rt::bytes::words(&rt::bytes::of_text(typed)),
                |&it: &u8| -> R<bool> { in_name(it) },
            )?)
            && {
                let tmp4 = 48_u8;
                !{
                    let tmp5 = rt::word::fit::<
                        u8,
                    >(rt::bytes::at(&rt::bytes::of_text(typed), 0)?)?;
                    tmp4 <= tmp5
                        && {
                            let tmp6 = 57_u8;
                            tmp5 <= tmp6
                        }
                }
            }) && !typed.starts_with("."))
            && crate::sheet::cell::named(typed)? == Opt::None)
            && truth_named(typed)? == Opt::None,
    )
}

/// Fn `sheet.formula.is_stranger`, `sheet/formula.slg:116`.
pub fn is_stranger(typed: &str) -> R<bool> {
    Ok(is_name(typed)? && func_named(typed)? == Opt::None)
}

/// Fn `sheet.formula.in_order`, `sheet/formula.slg:126`.
pub fn in_order(c: &Corners) -> R<bool> {
    Ok(c.from.row <= c.to.row && c.from.col <= c.to.col)
}

/// the corners given in any order are the same block; each `$` stays with its line
///
/// Fn `sheet.formula.between`, `sheet/formula.slg:144`.
pub fn between(a: &Ref, b: &Ref) -> R<Corners> {
    let result: Corners = 'b1: {
        let from: Ref = if a.row <= b.row { a.to_owned() } else { b.to_owned() };
        let to: Ref = if a.row <= b.row { b.to_owned() } else { a.to_owned() };
        if from.col <= to.col {
            break 'b1 Corners { from, to };
        }
        let mut tmp1 = from.clone();
        let tmp2 = Int::from(to.col);
        rt::claim(crate::conform::col_no(&tmp2)?, "field `col`")?;
        tmp1.col = rt::word::fit::<i64>(tmp2)?;
        let tmp3 = to.col_fixed;
        tmp1.col_fixed = tmp3;
        let tmp7 = tmp1;
        let mut tmp4 = to;
        let tmp5 = Int::from(from.col);
        rt::claim(crate::conform::col_no(&tmp5)?, "field `col`")?;
        tmp4.col = rt::word::fit::<i64>(tmp5)?;
        let tmp6 = from.col_fixed;
        tmp4.col_fixed = tmp6;
        Corners { from: tmp7, to: tmp4 }
    };
    rt::claim(crate::conform::area(&result)?, "the result of sheet.formula.between")?;
    Ok(result)
}

/// Fn `sheet.formula.cell_of`, `sheet/formula.slg:161`.
pub fn cell_of(r: &Ref) -> R<crate::sheet::cell::Cell> {
    crate::sheet::cell::Cell::new(Int::from(r.row), Int::from(r.col))
}

/// Fn `sheet.formula.just`, `sheet/formula.slg:163`.
pub fn just(r: &Ref) -> R<crate::sheet::cell::Block> {
    crate::sheet::cell::Block::new(
        Int::from(r.row),
        Int::from(r.col),
        Int::from(r.row),
        Int::from(r.col),
    )
}

/// Fn `sheet.formula.block_of`, `sheet/formula.slg:165`.
pub fn block_of(a: &Corners) -> R<crate::sheet::cell::Block> {
    rt::claim(crate::conform::area(a)?, "argument `a` of sheet.formula.block_of")?;
    crate::sheet::cell::Block::new(
        Int::from(a.from.row),
        Int::from(a.from.col),
        Int::from(a.to.row),
        Int::from(a.to.col),
    )
}

/// the blocks a formula reads, the ones in a branch it does not take as well: what a cell depends on is seen from its text alone, never from what the cells hold today
///
/// Fn `sheet.formula.reads`, `sheet/formula.slg:168`.
pub fn reads(e: &Expr) -> R<Vec<crate::sheet::cell::Block>> {
    let _nested = rt::budget::nested()?;
    Ok(
        match e {
            Expr::At { cell: r, .. } => vec![just(r)?],
            Expr::Many { area: a, .. } => vec![block_of(a)?],
            Expr::Negated { of: tmp3, .. } => {
                let x = &**tmp3;
                reads(x)?
            }
            Expr::Percent { of: tmp4, .. } => {
                let x = &**tmp4;
                reads(x)?
            }
            Expr::Two { left: tmp5, right: tmp6, .. } => {
                let a = &**tmp5;
                let b = &**tmp6;
                rt::list::concat(&reads(a)?, &reads(b)?)
            }
            Expr::Call { args: xs, .. } => {
                rt::list::flat_map(
                    xs,
                    |it: &Expr| -> R<Vec<crate::sheet::cell::Block>> { reads(it) },
                )?
            }
            Expr::Unknown { args: xs, .. } => {
                rt::list::flat_map(
                    xs,
                    |it: &Expr| -> R<Vec<crate::sheet::cell::Block>> { reads(it) },
                )?
            }
            Expr::Amount { .. } => Vec::<crate::sheet::cell::Block>::new(),
            Expr::Quote { .. } => Vec::<crate::sheet::cell::Block>::new(),
            Expr::Truth { .. } => Vec::<crate::sheet::cell::Block>::new(),
            Expr::Fault { .. } => Vec::<crate::sheet::cell::Block>::new(),
            Expr::Named { .. } => Vec::<crate::sheet::cell::Block>::new(),
        },
    )
}

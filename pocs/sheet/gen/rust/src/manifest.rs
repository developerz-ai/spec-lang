//! The app's manifest: its notes, parameters and rules as data, with calls from plain data.

use crate::rt::{self, Int, Opt, R};
use crate::machine::Machine;
use crate::machine::World;
use crate::rt::data::{AsData, Data, Shape, Ty};
use crate::rt::app::{
    App, AppParam, Decl, Hidden, Note, NoteArg, NoteValue, Param, Read, Rule, State,
};

use std::collections::{BTreeMap, BTreeSet};

fn call_settle_0(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<BTreeSet<crate::sheet::cell::Cell>>(args, 0, "changed")?;
    Ok(crate::sheet::book::settle(m, &a0)?.to_data())
}

fn call_go_1(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<crate::sheet::book::Move>(args, 0, "move")?;
    Ok(crate::sheet::book::go(m, &a0)?.to_data())
}

fn call_put_2(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<crate::sheet::cell::Cell>(args, 0, "at")?;
    let a1 = rt::app::arg::<String>(args, 1, "typed")?;
    Ok(crate::sheet::book::put(m, &a0, &a1)?.to_data())
}

fn call_open_3(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<Vec<Vec<String>>>(args, 0, "rows")?;
    Ok(crate::sheet::book::open(m, &a0)?.to_data())
}

fn call_insert_4(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<crate::sheet::cell::Line>(args, 0, "line")?;
    Ok(crate::sheet::book::insert(m, &a0)?.to_data())
}

fn call_delete_5(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<crate::sheet::cell::Line>(args, 0, "line")?;
    Ok(crate::sheet::book::delete(m, &a0)?.to_data())
}

fn call_undo_6(m: &mut Machine, _args: &[Option<&Data>]) -> R<Data> {
    Ok(crate::sheet::book::undo(m)?.to_data())
}

fn call_redo_7(m: &mut Machine, _args: &[Option<&Data>]) -> R<Data> {
    Ok(crate::sheet::book::redo(m)?.to_data())
}

fn call_run_8(m: &mut Machine, args: &[Option<&Data>]) -> R<Data> {
    let a0 = rt::app::arg::<String>(args, 0, "input")?;
    let a1 = rt::app::arg::<Vec<String>>(args, 1, "words")?;
    Ok(crate::sheet::command::run(m, &a0, &a1)?.to_data())
}

impl AsData for crate::sheet::book::Change {
    fn to_data(&self) -> Data {
        Data::Record(vec![("was", self.was.to_data()), ("now", self.now.to_data())])
    }
    fn from_data(d: &Data) -> Option<Self> {
        if !matches!(d, Data::Record(_)) {
            return None;
        }
        Some(crate::sheet::book::Change {
            was: AsData::from_data(d.field_at(0, "was")?)?,
            now: AsData::from_data(d.field_at(1, "now")?)?,
        })
    }
}

impl AsData for crate::sheet::book::Move {
    fn to_data(&self) -> Data {
        match self {
            crate::sheet::book::Move::Do { step } => {
                Data::Variant("Do", vec![("step", step.to_data())])
            }
            crate::sheet::book::Move::Back => Data::Variant("Back", Vec::new()),
            crate::sheet::book::Move::Again => Data::Variant("Again", Vec::new()),
        }
    }
    fn from_data(d: &Data) -> Option<Self> {
        let Data::Variant(name, _) = d else { return None };
        match *name {
            "Do" => {
                Some(crate::sheet::book::Move::Do {
                    step: AsData::from_data(d.field_at(0, "step")?)?,
                })
            }
            "Back" => Some(crate::sheet::book::Move::Back),
            "Again" => Some(crate::sheet::book::Move::Again),
            _ => None,
        }
    }
}

impl AsData for crate::sheet::cell::Cell {
    fn to_data(&self) -> Data {
        Data::Record(
            vec![
                ("row", Int::from(self.row).to_data()),
                ("col", Int::from(self.col).to_data()),
            ],
        )
    }
    fn from_data(d: &Data) -> Option<Self> {
        if !matches!(d, Data::Record(_)) {
            return None;
        }
        Some(crate::sheet::cell::Cell {
            row: AsData::from_data(d.field_at(0, "row")?)
                .filter(|v: &Int| crate::conform::row_no(v).unwrap_or(false))
                .and_then(|v| i64::try_from(v).ok())?,
            col: AsData::from_data(d.field_at(1, "col")?)
                .filter(|v: &Int| crate::conform::col_no(v).unwrap_or(false))
                .and_then(|v| i64::try_from(v).ok())?,
        })
    }
}

impl AsData for crate::sheet::cell::Block {
    fn to_data(&self) -> Data {
        Data::Record(
            vec![
                ("top", Int::from(self.top).to_data()),
                ("left", Int::from(self.left).to_data()),
                ("bottom", Int::from(self.bottom).to_data()),
                ("right", Int::from(self.right).to_data()),
            ],
        )
    }
    fn from_data(d: &Data) -> Option<Self> {
        if !matches!(d, Data::Record(_)) {
            return None;
        }
        Some(crate::sheet::cell::Block {
            top: AsData::from_data(d.field_at(0, "top")?)
                .filter(|v: &Int| crate::conform::row_no(v).unwrap_or(false))
                .and_then(|v| i64::try_from(v).ok())?,
            left: AsData::from_data(d.field_at(1, "left")?)
                .filter(|v: &Int| crate::conform::col_no(v).unwrap_or(false))
                .and_then(|v| i64::try_from(v).ok())?,
            bottom: AsData::from_data(d.field_at(2, "bottom")?)
                .filter(|v: &Int| crate::conform::row_no(v).unwrap_or(false))
                .and_then(|v| i64::try_from(v).ok())?,
            right: AsData::from_data(d.field_at(3, "right")?)
                .filter(|v: &Int| crate::conform::col_no(v).unwrap_or(false))
                .and_then(|v| i64::try_from(v).ok())?,
        })
    }
}

impl AsData for crate::sheet::cell::Line {
    fn to_data(&self) -> Data {
        match self {
            crate::sheet::cell::Line::Row { row } => {
                Data::Variant("Row", vec![("row", row.to_data())])
            }
            crate::sheet::cell::Line::Col { col } => {
                Data::Variant("Col", vec![("col", col.to_data())])
            }
        }
    }
    fn from_data(d: &Data) -> Option<Self> {
        let Data::Variant(name, _) = d else { return None };
        match *name {
            "Row" => {
                Some(crate::sheet::cell::Line::Row {
                    row: AsData::from_data(d.field_at(0, "row")?)
                        .filter(|v: &Int| crate::conform::row_no(v).unwrap_or(false))?,
                })
            }
            "Col" => {
                Some(crate::sheet::cell::Line::Col {
                    col: AsData::from_data(d.field_at(0, "col")?)
                        .filter(|v: &Int| crate::conform::col_no(v).unwrap_or(false))?,
                })
            }
            _ => None,
        }
    }
}

impl AsData for crate::sheet::content::Content {
    fn to_data(&self) -> Data {
        match self {
            crate::sheet::content::Content::Figure { is } => {
                Data::Variant("Figure", vec![("is", is.to_data())])
            }
            crate::sheet::content::Content::Words { is } => {
                Data::Variant("Words", vec![("is", is.to_data())])
            }
            crate::sheet::content::Content::Answer { is } => {
                Data::Variant("Answer", vec![("is", is.to_data())])
            }
            crate::sheet::content::Content::Formula { is } => {
                Data::Variant("Formula", vec![("is", is.to_data())])
            }
            crate::sheet::content::Content::Unread { typed } => {
                Data::Variant("Unread", vec![("typed", typed.to_data())])
            }
        }
    }
    fn from_data(d: &Data) -> Option<Self> {
        let Data::Variant(name, _) = d else { return None };
        match *name {
            "Figure" => {
                Some(crate::sheet::content::Content::Figure {
                    is: AsData::from_data(d.field_at(0, "is")?)?,
                })
            }
            "Words" => {
                Some(crate::sheet::content::Content::Words {
                    is: AsData::from_data(d.field_at(0, "is")?)?,
                })
            }
            "Answer" => {
                Some(crate::sheet::content::Content::Answer {
                    is: AsData::from_data(d.field_at(0, "is")?)?,
                })
            }
            "Formula" => {
                Some(crate::sheet::content::Content::Formula {
                    is: AsData::from_data(d.field_at(0, "is")?)?,
                })
            }
            "Unread" => {
                Some(crate::sheet::content::Content::Unread {
                    typed: AsData::from_data(d.field_at(0, "typed")?)?,
                })
            }
            _ => None,
        }
    }
}

impl AsData for crate::sheet::formula::Code {
    fn to_data(&self) -> Data {
        match self {
            crate::sheet::formula::Code::DivZero => Data::Variant("DivZero", Vec::new()),
            crate::sheet::formula::Code::NoValue => Data::Variant("NoValue", Vec::new()),
            crate::sheet::formula::Code::NoRef => Data::Variant("NoRef", Vec::new()),
            crate::sheet::formula::Code::NoName => Data::Variant("NoName", Vec::new()),
            crate::sheet::formula::Code::NoNumber => {
                Data::Variant("NoNumber", Vec::new())
            }
            crate::sheet::formula::Code::NotThere => {
                Data::Variant("NotThere", Vec::new())
            }
        }
    }
    fn from_data(d: &Data) -> Option<Self> {
        let Data::Variant(name, _) = d else { return None };
        match *name {
            "DivZero" => Some(crate::sheet::formula::Code::DivZero),
            "NoValue" => Some(crate::sheet::formula::Code::NoValue),
            "NoRef" => Some(crate::sheet::formula::Code::NoRef),
            "NoName" => Some(crate::sheet::formula::Code::NoName),
            "NoNumber" => Some(crate::sheet::formula::Code::NoNumber),
            "NotThere" => Some(crate::sheet::formula::Code::NotThere),
            _ => None,
        }
    }
}

impl AsData for crate::sheet::formula::Reckoning {
    fn to_data(&self) -> Data {
        match self {
            crate::sheet::formula::Reckoning::Power => Data::Variant("Power", Vec::new()),
            crate::sheet::formula::Reckoning::Times => Data::Variant("Times", Vec::new()),
            crate::sheet::formula::Reckoning::Over => Data::Variant("Over", Vec::new()),
            crate::sheet::formula::Reckoning::Plus => Data::Variant("Plus", Vec::new()),
            crate::sheet::formula::Reckoning::Minus => Data::Variant("Minus", Vec::new()),
        }
    }
    fn from_data(d: &Data) -> Option<Self> {
        let Data::Variant(name, _) = d else { return None };
        match *name {
            "Power" => Some(crate::sheet::formula::Reckoning::Power),
            "Times" => Some(crate::sheet::formula::Reckoning::Times),
            "Over" => Some(crate::sheet::formula::Reckoning::Over),
            "Plus" => Some(crate::sheet::formula::Reckoning::Plus),
            "Minus" => Some(crate::sheet::formula::Reckoning::Minus),
            _ => None,
        }
    }
}

impl AsData for crate::sheet::formula::Comparing {
    fn to_data(&self) -> Data {
        match self {
            crate::sheet::formula::Comparing::Same => Data::Variant("Same", Vec::new()),
            crate::sheet::formula::Comparing::Differs => {
                Data::Variant("Differs", Vec::new())
            }
            crate::sheet::formula::Comparing::Less => Data::Variant("Less", Vec::new()),
            crate::sheet::formula::Comparing::AtMost => {
                Data::Variant("AtMost", Vec::new())
            }
            crate::sheet::formula::Comparing::More => Data::Variant("More", Vec::new()),
            crate::sheet::formula::Comparing::AtLeast => {
                Data::Variant("AtLeast", Vec::new())
            }
        }
    }
    fn from_data(d: &Data) -> Option<Self> {
        let Data::Variant(name, _) = d else { return None };
        match *name {
            "Same" => Some(crate::sheet::formula::Comparing::Same),
            "Differs" => Some(crate::sheet::formula::Comparing::Differs),
            "Less" => Some(crate::sheet::formula::Comparing::Less),
            "AtMost" => Some(crate::sheet::formula::Comparing::AtMost),
            "More" => Some(crate::sheet::formula::Comparing::More),
            "AtLeast" => Some(crate::sheet::formula::Comparing::AtLeast),
            _ => None,
        }
    }
}

impl AsData for crate::sheet::formula::Op {
    fn to_data(&self) -> Data {
        match self {
            crate::sheet::formula::Op::Reckon { by } => {
                Data::Variant("Reckon", vec![("by", by.to_data())])
            }
            crate::sheet::formula::Op::Join => Data::Variant("Join", Vec::new()),
            crate::sheet::formula::Op::Compare { by } => {
                Data::Variant("Compare", vec![("by", by.to_data())])
            }
        }
    }
    fn from_data(d: &Data) -> Option<Self> {
        let Data::Variant(name, _) = d else { return None };
        match *name {
            "Reckon" => {
                Some(crate::sheet::formula::Op::Reckon {
                    by: AsData::from_data(d.field_at(0, "by")?)?,
                })
            }
            "Join" => Some(crate::sheet::formula::Op::Join),
            "Compare" => {
                Some(crate::sheet::formula::Op::Compare {
                    by: AsData::from_data(d.field_at(0, "by")?)?,
                })
            }
            _ => None,
        }
    }
}

impl AsData for crate::sheet::formula::Func {
    fn to_data(&self) -> Data {
        match self {
            crate::sheet::formula::Func::Sum => Data::Variant("Sum", Vec::new()),
            crate::sheet::formula::Func::Min => Data::Variant("Min", Vec::new()),
            crate::sheet::formula::Func::Max => Data::Variant("Max", Vec::new()),
            crate::sheet::formula::Func::Count => Data::Variant("Count", Vec::new()),
            crate::sheet::formula::Func::Average => Data::Variant("Average", Vec::new()),
            crate::sheet::formula::Func::Round => Data::Variant("Round", Vec::new()),
            crate::sheet::formula::Func::If => Data::Variant("If", Vec::new()),
        }
    }
    fn from_data(d: &Data) -> Option<Self> {
        let Data::Variant(name, _) = d else { return None };
        match *name {
            "Sum" => Some(crate::sheet::formula::Func::Sum),
            "Min" => Some(crate::sheet::formula::Func::Min),
            "Max" => Some(crate::sheet::formula::Func::Max),
            "Count" => Some(crate::sheet::formula::Func::Count),
            "Average" => Some(crate::sheet::formula::Func::Average),
            "Round" => Some(crate::sheet::formula::Func::Round),
            "If" => Some(crate::sheet::formula::Func::If),
            _ => None,
        }
    }
}

impl AsData for crate::sheet::formula::Ref {
    fn to_data(&self) -> Data {
        Data::Record(
            vec![
                ("row", Int::from(self.row).to_data()),
                ("col", Int::from(self.col).to_data()),
                ("row_fixed", self.row_fixed.to_data()),
                ("col_fixed", self.col_fixed.to_data()),
            ],
        )
    }
    fn from_data(d: &Data) -> Option<Self> {
        if !matches!(d, Data::Record(_)) {
            return None;
        }
        Some(crate::sheet::formula::Ref {
            row: AsData::from_data(d.field_at(0, "row")?)
                .filter(|v: &Int| crate::conform::row_no(v).unwrap_or(false))
                .and_then(|v| i64::try_from(v).ok())?,
            col: AsData::from_data(d.field_at(1, "col")?)
                .filter(|v: &Int| crate::conform::col_no(v).unwrap_or(false))
                .and_then(|v| i64::try_from(v).ok())?,
            row_fixed: AsData::from_data(d.field_at(2, "row_fixed")?)?,
            col_fixed: AsData::from_data(d.field_at(3, "col_fixed")?)?,
        })
    }
}

impl AsData for crate::sheet::formula::Corners {
    fn to_data(&self) -> Data {
        Data::Record(vec![("from", self.from.to_data()), ("to", self.to.to_data())])
    }
    fn from_data(d: &Data) -> Option<Self> {
        if !matches!(d, Data::Record(_)) {
            return None;
        }
        Some(crate::sheet::formula::Corners {
            from: AsData::from_data(d.field_at(0, "from")?)?,
            to: AsData::from_data(d.field_at(1, "to")?)?,
        })
    }
}

impl AsData for crate::sheet::formula::Expr {
    fn to_data(&self) -> Data {
        match self {
            crate::sheet::formula::Expr::Amount { is } => {
                Data::Variant("Amount", vec![("is", is.to_data())])
            }
            crate::sheet::formula::Expr::Quote { text } => {
                Data::Variant("Quote", vec![("text", text.to_data())])
            }
            crate::sheet::formula::Expr::Truth { on } => {
                Data::Variant("Truth", vec![("on", on.to_data())])
            }
            crate::sheet::formula::Expr::Fault { code } => {
                Data::Variant("Fault", vec![("code", code.to_data())])
            }
            crate::sheet::formula::Expr::At { cell } => {
                Data::Variant("At", vec![("cell", cell.to_data())])
            }
            crate::sheet::formula::Expr::Many { area } => {
                Data::Variant("Many", vec![("area", area.to_data())])
            }
            crate::sheet::formula::Expr::Negated { of } => {
                Data::Variant("Negated", vec![("of", of.to_data())])
            }
            crate::sheet::formula::Expr::Percent { of } => {
                Data::Variant("Percent", vec![("of", of.to_data())])
            }
            crate::sheet::formula::Expr::Two { op, left, right } => {
                Data::Variant(
                    "Two",
                    vec![
                        ("op", op.to_data()),
                        ("left", left.to_data()),
                        ("right", right.to_data()),
                    ],
                )
            }
            crate::sheet::formula::Expr::Call { func, args } => {
                Data::Variant(
                    "Call",
                    vec![("func", func.to_data()), ("args", args.to_data())],
                )
            }
            crate::sheet::formula::Expr::Unknown { name, args } => {
                Data::Variant(
                    "Unknown",
                    vec![("name", name.to_data()), ("args", args.to_data())],
                )
            }
            crate::sheet::formula::Expr::Named { name } => {
                Data::Variant("Named", vec![("name", name.to_data())])
            }
        }
    }
    fn from_data(d: &Data) -> Option<Self> {
        let Data::Variant(name, _) = d else { return None };
        match *name {
            "Amount" => {
                Some(crate::sheet::formula::Expr::Amount {
                    is: AsData::from_data(d.field_at(0, "is")?)
                        .filter(|v: &crate::sheet::number::Literal| {
                            crate::conform::unsigned(v).unwrap_or(false)
                        })?,
                })
            }
            "Quote" => {
                Some(crate::sheet::formula::Expr::Quote {
                    text: AsData::from_data(d.field_at(0, "text")?)?,
                })
            }
            "Truth" => {
                Some(crate::sheet::formula::Expr::Truth {
                    on: AsData::from_data(d.field_at(0, "on")?)?,
                })
            }
            "Fault" => {
                Some(crate::sheet::formula::Expr::Fault {
                    code: AsData::from_data(d.field_at(0, "code")?)?,
                })
            }
            "At" => {
                Some(crate::sheet::formula::Expr::At {
                    cell: AsData::from_data(d.field_at(0, "cell")?)?,
                })
            }
            "Many" => {
                Some(crate::sheet::formula::Expr::Many {
                    area: AsData::from_data(d.field_at(0, "area")?)
                        .filter(|v: &crate::sheet::formula::Corners| {
                            crate::conform::area(v).unwrap_or(false)
                        })?,
                })
            }
            "Negated" => {
                Some(crate::sheet::formula::Expr::Negated {
                    of: AsData::from_data(d.field_at(0, "of")?)?,
                })
            }
            "Percent" => {
                Some(crate::sheet::formula::Expr::Percent {
                    of: AsData::from_data(d.field_at(0, "of")?)?,
                })
            }
            "Two" => {
                Some(crate::sheet::formula::Expr::Two {
                    op: AsData::from_data(d.field_at(0, "op")?)?,
                    left: AsData::from_data(d.field_at(1, "left")?)?,
                    right: AsData::from_data(d.field_at(2, "right")?)?,
                })
            }
            "Call" => {
                Some(crate::sheet::formula::Expr::Call {
                    func: AsData::from_data(d.field_at(0, "func")?)?,
                    args: AsData::from_data(d.field_at(1, "args")?)?,
                })
            }
            "Unknown" => {
                Some(crate::sheet::formula::Expr::Unknown {
                    name: AsData::from_data(d.field_at(0, "name")?)
                        .filter(|v: &String| {
                            crate::conform::stranger(v).unwrap_or(false)
                        })?,
                    args: AsData::from_data(d.field_at(1, "args")?)?,
                })
            }
            "Named" => {
                Some(crate::sheet::formula::Expr::Named {
                    name: AsData::from_data(d.field_at(0, "name")?)
                        .filter(|v: &String| crate::conform::name(v).unwrap_or(false))?,
                })
            }
            _ => None,
        }
    }
}

impl AsData for crate::sheet::number::Number {
    fn to_data(&self) -> Data {
        Data::Record(
            vec![
                ("top", Int::from(self.top).to_data()),
                ("under", Int::from(self.under).to_data()),
            ],
        )
    }
    fn from_data(d: &Data) -> Option<Self> {
        if !matches!(d, Data::Record(_)) {
            return None;
        }
        Some(crate::sheet::number::Number {
            top: AsData::from_data(d.field_at(0, "top")?)
                .filter(|v: &Int| crate::conform::top(v).unwrap_or(false))
                .and_then(|v| i64::try_from(v).ok())?,
            under: AsData::from_data(d.field_at(1, "under")?)
                .filter(|v: &Int| crate::conform::under(v).unwrap_or(false))
                .and_then(|v| i64::try_from(v).ok())?,
        })
    }
}

impl AsData for crate::sheet::number::Literal {
    fn to_data(&self) -> Data {
        Data::Record(
            vec![
                ("digits", Int::from(self.digits).to_data()),
                ("places", Int::from(self.places).to_data()),
            ],
        )
    }
    fn from_data(d: &Data) -> Option<Self> {
        if !matches!(d, Data::Record(_)) {
            return None;
        }
        Some(crate::sheet::number::Literal {
            digits: AsData::from_data(d.field_at(0, "digits")?)
                .filter(|v: &Int| {
                    crate::conform::range_minus999999999999999999_999999999999999999(v)
                        .unwrap_or(false)
                })
                .and_then(|v| i64::try_from(v).ok())?,
            places: AsData::from_data(d.field_at(1, "places")?)
                .filter(|v: &Int| crate::conform::range_0_18(v).unwrap_or(false))
                .and_then(|v| i64::try_from(v).ok())?,
        })
    }
}

impl AsData for crate::sheet::value::Trouble {
    fn to_data(&self) -> Data {
        match self {
            crate::sheet::value::Trouble::Known { code } => {
                Data::Variant("Known", vec![("code", code.to_data())])
            }
            crate::sheet::value::Trouble::Unreadable => {
                Data::Variant("Unreadable", Vec::new())
            }
            crate::sheet::value::Trouble::Circle { through } => {
                Data::Variant("Circle", vec![("through", through.to_data())])
            }
        }
    }
    fn from_data(d: &Data) -> Option<Self> {
        let Data::Variant(name, _) = d else { return None };
        match *name {
            "Known" => {
                Some(crate::sheet::value::Trouble::Known {
                    code: AsData::from_data(d.field_at(0, "code")?)?,
                })
            }
            "Unreadable" => Some(crate::sheet::value::Trouble::Unreadable),
            "Circle" => {
                Some(crate::sheet::value::Trouble::Circle {
                    through: AsData::from_data(d.field_at(0, "through")?)?,
                })
            }
            _ => None,
        }
    }
}

impl AsData for crate::sheet::value::Value {
    fn to_data(&self) -> Data {
        match self {
            crate::sheet::value::Value::Empty => Data::Variant("Empty", Vec::new()),
            crate::sheet::value::Value::Num { is } => {
                Data::Variant("Num", vec![("is", is.to_data())])
            }
            crate::sheet::value::Value::Str { is } => {
                Data::Variant("Str", vec![("is", is.to_data())])
            }
            crate::sheet::value::Value::Flag { is } => {
                Data::Variant("Flag", vec![("is", is.to_data())])
            }
            crate::sheet::value::Value::Bad { is } => {
                Data::Variant("Bad", vec![("is", is.to_data())])
            }
        }
    }
    fn from_data(d: &Data) -> Option<Self> {
        let Data::Variant(name, _) = d else { return None };
        match *name {
            "Empty" => Some(crate::sheet::value::Value::Empty),
            "Num" => {
                Some(crate::sheet::value::Value::Num {
                    is: AsData::from_data(d.field_at(0, "is")?)?,
                })
            }
            "Str" => {
                Some(crate::sheet::value::Value::Str {
                    is: AsData::from_data(d.field_at(0, "is")?)?,
                })
            }
            "Flag" => {
                Some(crate::sheet::value::Value::Flag {
                    is: AsData::from_data(d.field_at(0, "is")?)?,
                })
            }
            "Bad" => {
                Some(crate::sheet::value::Value::Bad {
                    is: AsData::from_data(d.field_at(0, "is")?)?,
                })
            }
            _ => None,
        }
    }
}

/// What the app stores of a world: each state by its key.
fn world_data(w: &World) -> Data {
    Data::Record(
        vec![
            ("cells", w.cells.to_data()),
            ("values", w.values.to_data()),
            ("readers", w.readers.to_data()),
            ("past", w.past.to_data()),
            ("future", w.future.to_data()),
        ],
    )
}

/// `w` with what the app stores from data, when every state is of its Rust type (claims are checked apart).
fn data_world(_w: World, d: &Data) -> Option<World> {
    Some(World {
        cells: AsData::from_data(d.field("cells")?)?,
        values: AsData::from_data(d.field("values")?)?,
        readers: AsData::from_data(d.field("readers")?)?,
        past: AsData::from_data(d.field("past")?)?,
        future: AsData::from_data(d.field("future")?)?,
    })
}

/// The app `apps.rust.SheetRust`: what its libraries' runtimes read.
pub static APP: App<Machine> = App {
    name: "SheetRust",
    executable: "sheet",
    variables: "SHEET",
    qualified: "apps.rust.SheetRust",
    module: "apps.rust",
    target: Some("rust"),
    shape: None,
    notes: &[
        Note {
            library: "pipe",
            name: "bin",
            args: &[
                NoteArg {
                    param: "name",
                    value: NoteValue::Text("sheet"),
                },
            ],
        },
    ],
    params: &[
        AppParam {
            name: "rules",
            decls: &[Decl::Rule(8)],
        },
    ],
    rules: &[
        Rule {
            name: "settle",
            qualified: "sheet.book.settle",
            why: Some(
                "works out the changed cells and everything that reads them, however far, each after all it reads; what is left then goes in a circle, and what only reads a circle comes after it",
            ),
            params: &[
                Param {
                    name: "changed",
                    ty: &TY_SET_CELL,
                    has_default: false,
                },
            ],
            result: &TY_UNIT,
            triggers: &[],
            uses: &["cells.read", "readers.read", "values.write"],
            writes: true,
            call: call_settle_0,
        },
        Rule {
            name: "go",
            qualified: "sheet.book.go",
            why: Some(
                "the one place where a cell changes. A step says what it finds, so one made for another sheet is refused. A formula is found by each block it reads, one cell or many: a block is kept whole, with its empty cells, because one of those may be filled later",
            ),
            params: &[
                Param {
                    name: "move",
                    ty: &TY_MOVE,
                    has_default: false,
                },
            ],
            result: &TY_UNIT,
            triggers: &[],
            uses: &[
                "cells.write",
                "values.write",
                "readers.write",
                "past.write",
                "future.write",
            ],
            writes: true,
            call: call_go_1,
        },
        Rule {
            name: "put",
            qualified: "sheet.book.put",
            why: Some("one cell is typed into; typing nothing empties it"),
            params: &[
                Param {
                    name: "at",
                    ty: &TY_CELL,
                    has_default: false,
                },
                Param {
                    name: "typed",
                    ty: &TY_TEXT,
                    has_default: false,
                },
            ],
            result: &TY_UNIT,
            triggers: &[],
            uses: &[
                "cells.write",
                "values.write",
                "readers.write",
                "past.write",
                "future.write",
            ],
            writes: true,
            call: call_put_2,
        },
        Rule {
            name: "open",
            qualified: "sheet.book.open",
            why: Some(
                "everything goes and a table comes, from A1 on, in one step: a file is opened",
            ),
            params: &[
                Param {
                    name: "rows",
                    ty: &TY_LIST_LIST_TEXT,
                    has_default: false,
                },
            ],
            result: &TY_UNIT,
            triggers: &[],
            uses: &[
                "cells.write",
                "values.write",
                "readers.write",
                "past.write",
                "future.write",
            ],
            writes: true,
            call: call_open_3,
        },
        Rule {
            name: "insert",
            qualified: "sheet.book.insert",
            why: Some(
                "an empty line comes before this one, and formulas go on reading the cells they read",
            ),
            params: &[
                Param {
                    name: "line",
                    ty: &TY_LINE,
                    has_default: false,
                },
            ],
            result: &TY_UNIT,
            triggers: &[],
            uses: &[
                "cells.write",
                "values.write",
                "readers.write",
                "past.write",
                "future.write",
            ],
            writes: true,
            call: call_insert_4,
        },
        Rule {
            name: "delete",
            qualified: "sheet.book.delete",
            why: Some(
                "a line goes with what is in it; a formula that read a cell of it says so",
            ),
            params: &[
                Param {
                    name: "line",
                    ty: &TY_LINE,
                    has_default: false,
                },
            ],
            result: &TY_UNIT,
            triggers: &[],
            uses: &[
                "cells.write",
                "values.write",
                "readers.write",
                "past.write",
                "future.write",
            ],
            writes: true,
            call: call_delete_5,
        },
        Rule {
            name: "undo",
            qualified: "sheet.book.undo",
            why: Some(
                "the last edit is taken back; what it changed is worked out like any other edit",
            ),
            params: &[],
            result: &TY_UNIT,
            triggers: &[],
            uses: &[
                "cells.write",
                "values.write",
                "readers.write",
                "past.write",
                "future.write",
            ],
            writes: true,
            call: call_undo_6,
        },
        Rule {
            name: "redo",
            qualified: "sheet.book.redo",
            why: Some("the last edit that was taken back is done again"),
            params: &[],
            result: &TY_UNIT,
            triggers: &[],
            uses: &[
                "cells.write",
                "values.write",
                "readers.write",
                "past.write",
                "future.write",
            ],
            writes: true,
            call: call_redo_7,
        },
        Rule {
            name: "run",
            qualified: "sheet.command.run",
            why: Some(
                "a CSV file in, a word for each edit, a CSV file out: what the cells show, or with `typed` as the last word what was typed into them. A formula as a word asks what it is worth then and there, and when one is asked only the answers come out, a line each",
            ),
            params: &[
                Param {
                    name: "input",
                    ty: &TY_TEXT,
                    has_default: false,
                },
                Param {
                    name: "words",
                    ty: &TY_LIST_TEXT,
                    has_default: false,
                },
            ],
            result: &TY_UNIT,
            triggers: &[
                Note {
                    library: "pipe",
                    name: "piped",
                    args: &[],
                },
            ],
            uses: &[
                "book.cells.write",
                "book.values.write",
                "book.readers.write",
                "book.past.write",
                "book.future.write",
                "out.write",
            ],
            writes: true,
            call: call_run_8,
        },
    ],
    fns: &[],
    externs: &[],
    states: &[
        State {
            key: "cells",
            qualified: "sheet.book.cells",
            ty: &TY_MAP_CELL_CONTENT,
        },
        State {
            key: "values",
            qualified: "sheet.book.values",
            ty: &TY_MAP_CELL_VALUE,
        },
        State {
            key: "readers",
            qualified: "sheet.book.readers",
            ty: &TY_MAP_BLOCK_SET_CELL,
        },
        State {
            key: "past",
            qualified: "sheet.book.past",
            ty: &TY_LIST_EDIT,
        },
        State {
            key: "future",
            qualified: "sheet.book.future",
            ty: &TY_LIST_EDIT,
        },
    ],
    hidden: Hidden { world: false, calls: &[] },
    wanted: &[],
    reads: &[
        Read {
            library: "pipe",
            handler: "out",
            op: "text",
            read: |m| Ok(crate::machine::out_text(m)?.to_data()),
        },
    ],
    sentence: |_| None,
    answers: None,
    world_data,
    data_world,
};

/// `Set[Cell]`.
pub static TY_SET_CELL: Ty = Ty {
    name: "Set[Cell]",
    wanted: "Set[Cell]",
    shape: Shape::Set(&TY_CELL),
    range: None,
    admits: |d| rt::data::admits::<BTreeSet<crate::sheet::cell::Cell>>(d, |_| true),
};

/// `Cell`.
pub static TY_CELL: Ty = Ty {
    name: "Cell",
    wanted: "Cell",
    shape: Shape::Record(&[("row", &TY_ROW_NO), ("col", &TY_COL_NO)]),
    range: None,
    admits: |d| rt::data::admits::<crate::sheet::cell::Cell>(d, |_| true),
};

/// `RowNo`.
pub static TY_ROW_NO: Ty = Ty {
    name: "RowNo",
    wanted: "1..=10000",
    shape: Shape::Int,
    range: Some((1, 10000)),
    admits: |d| rt::data::admits::<
        Int,
    >(d, |v| crate::conform::row_no(v).unwrap_or(false)),
};

/// `ColNo`.
pub static TY_COL_NO: Ty = Ty {
    name: "ColNo",
    wanted: "1..=702",
    shape: Shape::Int,
    range: Some((1, 702)),
    admits: |d| rt::data::admits::<
        Int,
    >(d, |v| crate::conform::col_no(v).unwrap_or(false)),
};

/// `()`.
pub static TY_UNIT: Ty = Ty {
    name: "()",
    wanted: "()",
    shape: Shape::Unit,
    range: None,
    admits: |d| rt::data::admits::<()>(d, |_| true),
};

/// `Move`.
pub static TY_MOVE: Ty = Ty {
    name: "Move",
    wanted: "Move",
    shape: Shape::Sum(&[("Do", &[("step", &TY_EDIT)]), ("Back", &[]), ("Again", &[])]),
    range: None,
    admits: |d| rt::data::admits::<crate::sheet::book::Move>(d, |_| true),
};

/// `Edit`.
pub static TY_EDIT: Ty = Ty {
    name: "Edit",
    wanted: "Map[Cell, Change]",
    shape: Shape::Map(&TY_CELL, &TY_CHANGE),
    range: None,
    admits: |d| rt::data::admits::<
        BTreeMap<crate::sheet::cell::Cell, crate::sheet::book::Change>,
    >(d, |_| true),
};

/// `Change`.
pub static TY_CHANGE: Ty = Ty {
    name: "Change",
    wanted: "Change",
    shape: Shape::Record(&[("was", &TY_OPTION_CONTENT), ("now", &TY_OPTION_CONTENT)]),
    range: None,
    admits: |d| rt::data::admits::<crate::sheet::book::Change>(d, |_| true),
};

/// `Option[Content]`.
pub static TY_OPTION_CONTENT: Ty = Ty {
    name: "Option[Content]",
    wanted: "Option[Content]",
    shape: Shape::Option(&TY_CONTENT),
    range: None,
    admits: |d| rt::data::admits::<Opt<crate::sheet::content::Content>>(d, |_| true),
};

/// `Content`.
pub static TY_CONTENT: Ty = Ty {
    name: "Content",
    wanted: "Content",
    shape: Shape::Sum(
        &[
            ("Figure", &[("is", &TY_LITERAL)]),
            ("Words", &[("is", &TY_TEXT)]),
            ("Answer", &[("is", &TY_BOOL)]),
            ("Formula", &[("is", &TY_EXPR)]),
            ("Unread", &[("typed", &TY_TEXT)]),
        ],
    ),
    range: None,
    admits: |d| rt::data::admits::<crate::sheet::content::Content>(d, |_| true),
};

/// `Literal`.
pub static TY_LITERAL: Ty = Ty {
    name: "Literal",
    wanted: "Literal",
    shape: Shape::Record(
        &[
            ("digits", &TY_RANGE_MINUS999999999999999999_999999999999999999),
            ("places", &TY_RANGE_0_18),
        ],
    ),
    range: None,
    admits: |d| rt::data::admits::<crate::sheet::number::Literal>(d, |_| true),
};

/// `-999999999999999999..=999999999999999999`.
pub static TY_RANGE_MINUS999999999999999999_999999999999999999: Ty = Ty {
    name: "-999999999999999999..=999999999999999999",
    wanted: "-999999999999999999..=999999999999999999",
    shape: Shape::Int,
    range: Some((-999999999999999999_i128, 999999999999999999_i128)),
    admits: |d| rt::data::admits::<
        Int,
    >(
        d,
        |v| {
            crate::conform::range_minus999999999999999999_999999999999999999(v)
                .unwrap_or(false)
        },
    ),
};

/// `0..=18`.
pub static TY_RANGE_0_18: Ty = Ty {
    name: "0..=18",
    wanted: "0..=18",
    shape: Shape::Int,
    range: Some((0, 18)),
    admits: |d| rt::data::admits::<
        Int,
    >(d, |v| crate::conform::range_0_18(v).unwrap_or(false)),
};

/// `Text`.
pub static TY_TEXT: Ty = Ty {
    name: "Text",
    wanted: "Text",
    shape: Shape::Text,
    range: None,
    admits: |d| rt::data::admits::<String>(d, |_| true),
};

/// `Bool`.
pub static TY_BOOL: Ty = Ty {
    name: "Bool",
    wanted: "Bool",
    shape: Shape::Bool,
    range: None,
    admits: |d| rt::data::admits::<bool>(d, |_| true),
};

/// `Expr`.
pub static TY_EXPR: Ty = Ty {
    name: "Expr",
    wanted: "Expr",
    shape: Shape::Sum(
        &[
            ("Amount", &[("is", &TY_UNSIGNED)]),
            ("Quote", &[("text", &TY_TEXT)]),
            ("Truth", &[("on", &TY_BOOL)]),
            ("Fault", &[("code", &TY_CODE)]),
            ("At", &[("cell", &TY_REF)]),
            ("Many", &[("area", &TY_AREA)]),
            ("Negated", &[("of", &TY_EXPR)]),
            ("Percent", &[("of", &TY_EXPR)]),
            ("Two", &[("op", &TY_OP), ("left", &TY_EXPR), ("right", &TY_EXPR)]),
            ("Call", &[("func", &TY_FUNC), ("args", &TY_LIST_EXPR)]),
            ("Unknown", &[("name", &TY_STRANGER), ("args", &TY_LIST_EXPR)]),
            ("Named", &[("name", &TY_NAME)]),
        ],
    ),
    range: None,
    admits: |d| rt::data::admits::<crate::sheet::formula::Expr>(d, |_| true),
};

/// `Unsigned`.
pub static TY_UNSIGNED: Ty = Ty {
    name: "Unsigned",
    wanted: "Literal where self.digits >= 0",
    shape: Shape::Record(
        &[
            ("digits", &TY_RANGE_MINUS999999999999999999_999999999999999999),
            ("places", &TY_RANGE_0_18),
        ],
    ),
    range: None,
    admits: |d| rt::data::admits::<
        crate::sheet::number::Literal,
    >(d, |v| crate::conform::unsigned(v).unwrap_or(false)),
};

/// `Code`.
pub static TY_CODE: Ty = Ty {
    name: "Code",
    wanted: "DivZero | NoValue | NoRef | NoName | NoNumber | NotThere",
    shape: Shape::Sum(
        &[
            ("DivZero", &[]),
            ("NoValue", &[]),
            ("NoRef", &[]),
            ("NoName", &[]),
            ("NoNumber", &[]),
            ("NotThere", &[]),
        ],
    ),
    range: None,
    admits: |d| rt::data::admits::<crate::sheet::formula::Code>(d, |_| true),
};

/// `Ref`.
pub static TY_REF: Ty = Ty {
    name: "Ref",
    wanted: "Ref",
    shape: Shape::Record(
        &[
            ("row", &TY_ROW_NO),
            ("col", &TY_COL_NO),
            ("row_fixed", &TY_BOOL),
            ("col_fixed", &TY_BOOL),
        ],
    ),
    range: None,
    admits: |d| rt::data::admits::<crate::sheet::formula::Ref>(d, |_| true),
};

/// `Area`.
pub static TY_AREA: Ty = Ty {
    name: "Area",
    wanted: "Corners where in_order(self)",
    shape: Shape::Record(&[("from", &TY_REF), ("to", &TY_REF)]),
    range: None,
    admits: |d| rt::data::admits::<
        crate::sheet::formula::Corners,
    >(d, |v| crate::conform::area(v).unwrap_or(false)),
};

/// `Op`.
pub static TY_OP: Ty = Ty {
    name: "Op",
    wanted: "Op",
    shape: Shape::Sum(
        &[
            ("Reckon", &[("by", &TY_RECKONING)]),
            ("Join", &[]),
            ("Compare", &[("by", &TY_COMPARING)]),
        ],
    ),
    range: None,
    admits: |d| rt::data::admits::<crate::sheet::formula::Op>(d, |_| true),
};

/// `Reckoning`.
pub static TY_RECKONING: Ty = Ty {
    name: "Reckoning",
    wanted: "Power | Times | Over | Plus | Minus",
    shape: Shape::Sum(
        &[("Power", &[]), ("Times", &[]), ("Over", &[]), ("Plus", &[]), ("Minus", &[])],
    ),
    range: None,
    admits: |d| rt::data::admits::<crate::sheet::formula::Reckoning>(d, |_| true),
};

/// `Comparing`.
pub static TY_COMPARING: Ty = Ty {
    name: "Comparing",
    wanted: "Same | Differs | Less | AtMost | More | AtLeast",
    shape: Shape::Sum(
        &[
            ("Same", &[]),
            ("Differs", &[]),
            ("Less", &[]),
            ("AtMost", &[]),
            ("More", &[]),
            ("AtLeast", &[]),
        ],
    ),
    range: None,
    admits: |d| rt::data::admits::<crate::sheet::formula::Comparing>(d, |_| true),
};

/// `Func`.
pub static TY_FUNC: Ty = Ty {
    name: "Func",
    wanted: "Sum | Min | Max | Count | Average | Round | If",
    shape: Shape::Sum(
        &[
            ("Sum", &[]),
            ("Min", &[]),
            ("Max", &[]),
            ("Count", &[]),
            ("Average", &[]),
            ("Round", &[]),
            ("If", &[]),
        ],
    ),
    range: None,
    admits: |d| rt::data::admits::<crate::sheet::formula::Func>(d, |_| true),
};

/// `List[Expr]`.
pub static TY_LIST_EXPR: Ty = Ty {
    name: "List[Expr]",
    wanted: "List[Expr]",
    shape: Shape::List(&TY_EXPR),
    range: None,
    admits: |d| rt::data::admits::<Vec<crate::sheet::formula::Expr>>(d, |_| true),
};

/// `Stranger`.
pub static TY_STRANGER: Ty = Ty {
    name: "Stranger",
    wanted: "Text where is_stranger(self)",
    shape: Shape::Text,
    range: None,
    admits: |d| rt::data::admits::<
        String,
    >(d, |v| crate::conform::stranger(v).unwrap_or(false)),
};

/// `Name`.
pub static TY_NAME: Ty = Ty {
    name: "Name",
    wanted: "Text where is_name(self)",
    shape: Shape::Text,
    range: None,
    admits: |d| rt::data::admits::<
        String,
    >(d, |v| crate::conform::name(v).unwrap_or(false)),
};

/// `List[List[Text]]`.
pub static TY_LIST_LIST_TEXT: Ty = Ty {
    name: "List[List[Text]]",
    wanted: "List[List[Text]]",
    shape: Shape::List(&TY_LIST_TEXT),
    range: None,
    admits: |d| rt::data::admits::<Vec<Vec<String>>>(d, |_| true),
};

/// `List[Text]`.
pub static TY_LIST_TEXT: Ty = Ty {
    name: "List[Text]",
    wanted: "List[Text]",
    shape: Shape::List(&TY_TEXT),
    range: None,
    admits: |d| rt::data::admits::<Vec<String>>(d, |_| true),
};

/// `Line`.
pub static TY_LINE: Ty = Ty {
    name: "Line",
    wanted: "Line",
    shape: Shape::Sum(
        &[("Row", &[("row", &TY_ROW_NO)]), ("Col", &[("col", &TY_COL_NO)])],
    ),
    range: None,
    admits: |d| rt::data::admits::<crate::sheet::cell::Line>(d, |_| true),
};

/// `Map[Cell, Content]`.
pub static TY_MAP_CELL_CONTENT: Ty = Ty {
    name: "Map[Cell, Content]",
    wanted: "Map[Cell, Content]",
    shape: Shape::Map(&TY_CELL, &TY_CONTENT),
    range: None,
    admits: |d| rt::data::admits::<
        BTreeMap<crate::sheet::cell::Cell, crate::sheet::content::Content>,
    >(d, |_| true),
};

/// `Map[Cell, Value]`.
pub static TY_MAP_CELL_VALUE: Ty = Ty {
    name: "Map[Cell, Value]",
    wanted: "Map[Cell, Value]",
    shape: Shape::Map(&TY_CELL, &TY_VALUE),
    range: None,
    admits: |d| rt::data::admits::<
        BTreeMap<crate::sheet::cell::Cell, crate::sheet::value::Value>,
    >(d, |_| true),
};

/// `Value`.
pub static TY_VALUE: Ty = Ty {
    name: "Value",
    wanted: "Value",
    shape: Shape::Sum(
        &[
            ("Empty", &[]),
            ("Num", &[("is", &TY_NUMBER)]),
            ("Str", &[("is", &TY_TEXT)]),
            ("Flag", &[("is", &TY_BOOL)]),
            ("Bad", &[("is", &TY_TROUBLE)]),
        ],
    ),
    range: None,
    admits: |d| rt::data::admits::<crate::sheet::value::Value>(d, |_| true),
};

/// `Number`.
pub static TY_NUMBER: Ty = Ty {
    name: "Number",
    wanted: "Number",
    shape: Shape::Record(&[("top", &TY_TOP), ("under", &TY_UNDER)]),
    range: None,
    admits: |d| rt::data::admits::<crate::sheet::number::Number>(d, |_| true),
};

/// `Top`.
pub static TY_TOP: Ty = Ty {
    name: "Top",
    wanted: "-1000000000000000000..=1000000000000000000",
    shape: Shape::Int,
    range: Some((-1000000000000000000_i128, 1000000000000000000_i128)),
    admits: |d| rt::data::admits::<Int>(d, |v| crate::conform::top(v).unwrap_or(false)),
};

/// `Under`.
pub static TY_UNDER: Ty = Ty {
    name: "Under",
    wanted: "1..=1000000000000000000",
    shape: Shape::Int,
    range: Some((1, 1000000000000000000_i128)),
    admits: |d| rt::data::admits::<Int>(d, |v| crate::conform::under(v).unwrap_or(false)),
};

/// `Trouble`.
pub static TY_TROUBLE: Ty = Ty {
    name: "Trouble",
    wanted: "Trouble",
    shape: Shape::Sum(
        &[
            ("Known", &[("code", &TY_CODE)]),
            ("Unreadable", &[]),
            ("Circle", &[("through", &TY_LIST_CELL)]),
        ],
    ),
    range: None,
    admits: |d| rt::data::admits::<crate::sheet::value::Trouble>(d, |_| true),
};

/// `List[Cell]`.
pub static TY_LIST_CELL: Ty = Ty {
    name: "List[Cell]",
    wanted: "List[Cell]",
    shape: Shape::List(&TY_CELL),
    range: None,
    admits: |d| rt::data::admits::<Vec<crate::sheet::cell::Cell>>(d, |_| true),
};

/// `Map[Block, Set[Cell]]`.
pub static TY_MAP_BLOCK_SET_CELL: Ty = Ty {
    name: "Map[Block, Set[Cell]]",
    wanted: "Map[Block, Set[Cell]]",
    shape: Shape::Map(&TY_BLOCK, &TY_SET_CELL),
    range: None,
    admits: |d| rt::data::admits::<
        BTreeMap<crate::sheet::cell::Block, BTreeSet<crate::sheet::cell::Cell>>,
    >(d, |_| true),
};

/// `Block`.
pub static TY_BLOCK: Ty = Ty {
    name: "Block",
    wanted: "Block",
    shape: Shape::Record(
        &[
            ("top", &TY_ROW_NO),
            ("left", &TY_COL_NO),
            ("bottom", &TY_ROW_NO),
            ("right", &TY_COL_NO),
        ],
    ),
    range: None,
    admits: |d| rt::data::admits::<crate::sheet::cell::Block>(d, |_| true),
};

/// `List[Edit]`.
pub static TY_LIST_EDIT: Ty = Ty {
    name: "List[Edit]",
    wanted: "List[Map[Cell, Change]]",
    shape: Shape::List(&TY_EDIT),
    range: None,
    admits: |d| rt::data::admits::<
        Vec<BTreeMap<crate::sheet::cell::Cell, crate::sheet::book::Change>>,
    >(d, |_| true),
};

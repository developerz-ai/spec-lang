//! Module `sheet.value`, printed by spec-lang. Each item names its declaration and where it is written; rebuild with `spec-lang build`, do not edit.

use crate::rt::{self, R, Show};

/// beside the usual errors: a formula that cannot be read, and one that needs its own answer, with the way round
///
/// Sum `sheet.value.Trouble`, `sheet/value.slg:10`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Trouble {
    Known { code: crate::sheet::formula::Code },
    Unreadable,
    Circle { through: Vec<crate::sheet::cell::Cell> },
}

impl Show for Trouble {
    fn show(&self) -> String {
        match self {
            Trouble::Known { code } => {
                rt::show::record("Known", &[("code", code.show())])
            }
            Trouble::Unreadable => "Unreadable".to_string(),
            Trouble::Circle { through } => {
                rt::show::record("Circle", &[("through", through.show())])
            }
        }
    }
}

/// Sum `sheet.value.Value`, `sheet/value.slg:13`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Value {
    Empty,
    Num { is: crate::sheet::number::Number },
    Str { is: String },
    Flag { is: bool },
    Bad { is: Trouble },
}

impl Show for Value {
    fn show(&self) -> String {
        match self {
            Value::Empty => "Empty".to_string(),
            Value::Num { is } => rt::show::record("Num", &[("is", is.show())]),
            Value::Str { is } => rt::show::record("Str", &[("is", is.show())]),
            Value::Flag { is } => rt::show::record("Flag", &[("is", is.show())]),
            Value::Bad { is } => rt::show::record("Bad", &[("is", is.show())]),
        }
    }
}

/// a circle is told from the cell that is asked: each one reads the next, and the last reads the first
///
/// Fn `sheet.value.trouble_text`, `sheet/value.slg:15`.
pub fn trouble_text(t: &Trouble) -> R<String> {
    Ok(
        match t {
            Trouble::Known { code, .. } => crate::sheet::formula::code_text(code)?,
            Trouble::Unreadable => String::from("#ERROR!"),
            Trouble::Circle { through: cells, .. } => {
                let way: String = rt::list::map(
                        &rt::list::concat(cells, &rt::list::take(cells, 1)?),
                        |it: &crate::sheet::cell::Cell| -> R<String> {
                            crate::sheet::cell::name(it)
                        },
                    )?
                    .join(" > ");
                format!("#CIRC! {}", way)
            }
        },
    )
}

/// Fn `sheet.value.flag_text`, `sheet/value.slg:29`.
pub fn flag_text(on: bool) -> R<String> {
    Ok(if on { String::from("TRUE") } else { String::from("FALSE") })
}

/// what a person sees in the cell, and what `&` joins
///
/// Fn `sheet.value.text`, `sheet/value.slg:31`.
pub fn text(v: &Value) -> R<String> {
    Ok(
        match v {
            Value::Empty => String::from(""),
            Value::Num { is: n, .. } => crate::sheet::number::text(n)?,
            Value::Str { is: t, .. } => t.to_owned(),
            Value::Flag { is: on, .. } => flag_text(*on)?,
            Value::Bad { is: t, .. } => trouble_text(t)?,
        },
    )
}

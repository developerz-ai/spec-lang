//! What only a List has; what it shares with Set and range is in `seq`.

use super::wrong_args;
use crate::display::show;
use crate::error::{Halt, Halted};
use crate::eval::runtime;
use crate::interp::Interp;
use crate::value::Value;
use spec_lang_diag::Diag;
use spec_lang_syntax::Span;
use spec_lang_world::room;

pub(super) fn list_prop(xs: &[Value], name: &str) -> Halted<Option<Value>> {
    Ok(match name {
        "size" => Some(Value::Int(xs.len() as i128)),
        "first" => Some(xs.first().cloned().ok_or_else(Halt::missing)?),
        "last" => Some(xs.last().cloned().ok_or_else(Halt::missing)?),
        _ => None,
    })
}

impl Interp<'_> {
    pub(super) fn list_get(&self, items: &[Value], name: &str, args: &[&Value], span: Span) -> Halted<Value> {
        Ok(match args {
            [Value::Int(i)] => self.option(usize::try_from(*i).ok().and_then(|i| items.get(i)).cloned()),
            _ => return Err(wrong_args(span, name, "one Int")),
        })
    }

    pub(super) fn list_join(&self, items: &[Value], name: &str, args: &[&Value], span: Span) -> Halted<Value> {
        Ok(match args {
            [Value::Text(sep)] => {
                let mut parts = Vec::new();
                for x in items {
                    match x {
                        Value::Text(t) => parts.push(&**t),
                        other => {
                            return Err(Diag::error("E-TYPE-MISMATCH", span, "`join` is on List[Text]")
                                .with_expected("Text", show(self.prog, other))
                                .into());
                        }
                    }
                }
                let size = room::joined(parts.len(), parts.iter().map(|t| t.len()).sum(), sep);
                room::cost(size, true).map_err(|why| runtime(span, why))?;
                Value::text(&parts.join(sep))
            }
            _ => return Err(wrong_args(span, name, "one Text")),
        })
    }
}

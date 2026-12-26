//! What a `for` visits and a method asks its function of: one item after another.

use super::too_large;
use crate::display::show;
use crate::error::{Halt, Halted};
use crate::interp::Interp;
use crate::value::Value;
use spec_lang_diag::Diag;
use spec_lang_syntax::Span;
use spec_lang_world::List;
use spec_lang_world::list::IntoIter;

/// More numbers than this in a range nobody goes through.
pub(crate) const MOST: i128 = 10_000_000;

/// The items of a value, as they were before the first is looked at. The numbers of a range are made when it is their
/// turn: who stops at the second of a million has not waited for the others.
pub(crate) enum Items {
    Listed(IntoIter<Value>),
    Made(std::vec::IntoIter<Value>),
    Numbers { next: i128, left: usize },
}

impl Iterator for Items {
    type Item = Value;

    fn next(&mut self) -> Option<Value> {
        match self {
            Items::Listed(items) => items.next(),
            Items::Made(items) => items.next(),
            Items::Numbers { next, left } => {
                *left = left.checked_sub(1)?;
                let n = *next;
                // After the last there may be no number.
                *next = n.saturating_add(1);
                Some(Value::Int(n))
            }
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let left = match self {
            Items::Listed(items) => items.len(),
            Items::Made(items) => items.len(),
            Items::Numbers { left, .. } => *left,
        };
        (left, Some(left))
    }
}

impl ExactSizeIterator for Items {}

impl Interp<'_> {
    pub(crate) fn items(&self, v: Value, span: Span) -> Halted<Items> {
        match v {
            Value::List(xs) | Value::Array(xs) => Ok(Items::Listed(xs.into_iter())),
            Value::Set(xs) => Ok(Items::Made(xs.iter().cloned().collect::<Vec<_>>().into_iter())),
            Value::Range(r) => {
                let (Value::Int(lo), Value::Int(hi)) = (&r.lo, &r.hi) else {
                    return Err(Halt::unsupported(span, "the elements of a range that is not of Int"));
                };
                let many = hi.saturating_sub(*lo).saturating_add(r.inclusive.into());
                if many > MOST + 1 {
                    return Err(too_large(span, "a range of more than ten million numbers"));
                }
                Ok(Items::Numbers { next: *lo, left: usize::try_from(many).unwrap_or(0) })
            }
            other => Err(Diag::error(
                "E-TYPE-MISMATCH",
                span,
                format!("`for` needs a List, Set or range, found {}", show(self.prog, &other)),
            )
            .into()),
        }
    }

    /// All of them at once. A range pays for its numbers.
    pub(crate) fn all_items(&self, v: Value, span: Span) -> Halted<List<Value>> {
        let is_made = !matches!(v, Value::Range(_));
        let items = self.items(v, span)?;
        if !is_made {
            self.pays_for(items.len() as u64, span)?;
        }
        Ok(items.collect())
    }
}

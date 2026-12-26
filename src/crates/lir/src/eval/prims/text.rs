//! `text.*`.

use super::{no_fit, takes};
use crate::eval::machine::{Halted, Machine, too_large};
use crate::eval::value::Value;
use crate::prim::Prim;
use spec_lang_syntax::Span;
use spec_lang_world::room;

/// Unicode `White_Space` (`char::is_whitespace`: 25 code points).
fn trim(t: &str) -> &str {
    t.trim_matches(char::is_whitespace)
}

impl<'l> Machine<'l> {
    pub(super) fn text_prim(&mut self, op: Prim, a: &[Value<'l>], span: Span) -> Halted<'l, Value<'l>> {
        use Value as V;
        Ok(match (op, a) {
            (Prim::TextLt, [V::Text(x), V::Text(y)]) => V::Bool(x < y),
            (Prim::TextLe, [V::Text(x), V::Text(y)]) => V::Bool(x <= y),
            (Prim::TextGt, [V::Text(x), V::Text(y)]) => V::Bool(x > y),
            (Prim::TextGe, [V::Text(x), V::Text(y)]) => V::Bool(x >= y),
            (Prim::TextSize, [V::Text(t)]) => V::Int(t.chars().count() as i128),
            (Prim::TextBytes, [V::Text(t)]) => V::Bytes(t.as_bytes().into()),
            (Prim::TextTrim, [V::Text(t)]) => V::text(trim(t)),
            (Prim::TextLower, [V::Text(t)]) => V::text(&t.to_lowercase()),
            (Prim::TextStartsWith, [V::Text(t), V::Text(x)]) => V::Bool(t.starts_with(&**x)),
            (Prim::TextContains, [V::Text(t), V::Text(x)]) => V::Bool(t.contains(&**x)),
            (Prim::TextMatches, [V::Text(t), V::Regex(pattern)]) => V::Bool(pattern.automaton.matches(t)),
            (Prim::TextSplit, [V::Text(t), V::Text(sep)]) if !sep.is_empty() => {
                V::list(t.split(&**sep).map(V::text).collect())
            }
            (Prim::TextSplit, _) => return Err(takes(span, op, "one non-empty Text")),
            (Prim::TextReplace, [V::Text(t), V::Text(old), V::Text(new)]) if !old.is_empty() => {
                let size = room::replaced(t, old, new);
                room::cost(size, true).map_err(|why| too_large(span, why))?;
                V::text(&t.replace(&**old, new))
            }
            (Prim::TextReplace, _) => return Err(takes(span, op, "two Text, the first not empty")),
            (Prim::TextTake | Prim::TextDrop, [V::Text(t), V::Int(n)]) => {
                let n = usize::try_from((*n).max(0)).unwrap_or(usize::MAX);
                let s: String =
                    if op == Prim::TextTake { t.chars().take(n).collect() } else { t.chars().skip(n).collect() };
                V::text(&s)
            }
            _ => return Err(no_fit(op, span)),
        })
    }
}

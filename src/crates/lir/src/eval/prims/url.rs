//! `url.*`: each cuts a part out of a text that is in the normal form of the URL standard, so none of them asks whether
//! it is one.

use super::no_fit;
use crate::eval::machine::{Halted, Machine};
use crate::eval::value::Value;
use crate::prim::Prim;
use spec_lang_syntax::Span;

/// `a` and `b` of `a?b`.
fn parted(text: &str, at: char) -> (&str, Option<&str>) {
    text.split_once(at).map_or((text, None), |(a, b)| (a, Some(b)))
}

impl<'l> Machine<'l> {
    pub(super) fn url(&mut self, op: Prim, a: &[Value<'l>], span: Span) -> Halted<'l, Value<'l>> {
        let [Value::Url(text)] = a else { return Err(no_fit(op, span)) };
        let (before, fragment) = parted(text, '#');
        let (before, query) = parted(before, '?');
        let (scheme, rest) = before.split_once("://").ok_or_else(|| no_fit(op, span))?;
        let (place, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
        let place = place.rsplit_once('@').map_or(place, |(_, place)| place);
        // The colons of `[::1]` are its own.
        let (host, port) = match place.rsplit_once(':') {
            Some((host, port)) if !port.ends_with(']') => (host, Some(port)),
            _ => (place, None),
        };
        let part = match op {
            Prim::UrlScheme => return Ok(Value::text(scheme)),
            Prim::UrlHost => return Ok(Value::text(host)),
            Prim::UrlPath => return Ok(Value::text(path)),
            Prim::UrlPort => match port {
                Some(n) => Some(Value::Int(n.parse().map_err(|_| no_fit(op, span))?)),
                None => None,
            },
            Prim::UrlQuery => query.map(Value::text),
            Prim::UrlFragment => fragment.map(Value::text),
            _ => return Err(no_fit(op, span)),
        };
        Ok(self.option(part))
    }
}

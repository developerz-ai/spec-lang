//! The paths of an app, from its manifest. That a path has one rule, that its names are parameters and that a word can
//! say each of them, `spec-lang build` has seen to.

use crate::rt::app::{App, Decl, Func, Hidden, Note, Param, Rule};
use crate::rt::data::Ty;
use crate::rt::program::Program;

pub const METHODS: [&str; 5] = ["GET", "POST", "PUT", "PATCH", "DELETE"];

/// Where a request has the value of a parameter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Path,
    Query,
    Body,
}

/// One parameter and its place among those of the call.
#[derive(Clone, Copy, Debug)]
pub struct Asked {
    pub param: &'static Param,
    pub at: usize,
    pub from: Place,
}

/// The rule that does it, or the `fn` that answers.
#[derive(Debug)]
pub enum Called<P: 'static> {
    Rule(&'static Rule<P>),
    Fn(&'static Func<P>),
}

impl<P> Called<P> {
    pub fn qualified(&self) -> &'static str {
        match self {
            Called::Rule(r) => r.qualified,
            Called::Fn(f) => f.qualified,
        }
    }

    pub fn why(&self) -> Option<&'static str> {
        match self {
            Called::Rule(r) => r.why,
            Called::Fn(f) => f.why,
        }
    }

    pub fn result(&self) -> &'static Ty {
        match self {
            Called::Rule(r) => r.result,
            Called::Fn(f) => f.result,
        }
    }

    fn params(&self) -> &'static [Param] {
        match self {
            Called::Rule(r) => r.params,
            Called::Fn(f) => f.params,
        }
    }

    fn triggers(&self) -> &'static [Note] {
        match self {
            Called::Rule(r) => r.triggers,
            Called::Fn(f) => f.triggers,
        }
    }
}

/// What answers one method of one path.
#[derive(Debug)]
pub struct Route<P: 'static> {
    pub method: &'static str,
    /// As the program has it, `/orders/{id}`.
    pub path: &'static str,
    pub called: Called<P>,
    /// All but the caller.
    pub params: Vec<Asked>,
    /// The parameter `by`.
    pub by: Option<Asked>,
    /// It has a label, so no line of the log says who asks.
    pub hides_caller: bool,
}

/// Which header a caller's key is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyIn {
    Bearer,
    Cookie(&'static str),
    Header(&'static str),
}

/// A `fn` that says whose a key is.
#[derive(Debug)]
pub struct Caller<P: 'static> {
    pub key: KeyIn,
    pub who: &'static Func<P>,
}

#[derive(Debug)]
pub struct Routes<P: 'static> {
    pub all: Vec<Route<P>>,
    pub callers: Vec<Caller<P>>,
}

/// A route, and what stands where its path has a name, decoded.
#[derive(Debug)]
pub struct Found<'a, P: 'static> {
    pub route: &'a Route<P>,
    pub words: Vec<(&'static str, String)>,
}

fn text(note: &Note) -> &'static str {
    note.args.first().and_then(|a| note.text(a.param)).unwrap_or_default()
}

fn is_name(part: &str) -> bool {
    part.starts_with('{')
}

fn parts(path: &str) -> impl Iterator<Item = &str> {
    path.split('/').skip(1)
}

impl<P: Program> Routes<P> {
    pub fn of(app: &'static App<P>) -> Self {
        let called = |d: &Decl| match d {
            Decl::Rule(i) => Called::Rule(&app.rules[*i]),
            Decl::Fn(i) => Called::Fn(&app.fns[*i]),
        };
        let named = app.param("rules").iter().chain(app.param("queries"));
        let all = named.flat_map(|d| routes(&app.hidden, || called(d))).collect();
        let callers = app.param("callers").iter().flat_map(|d| match called(d) {
            Called::Fn(who) => who.triggers.iter().filter_map(|n| Some(Caller { key: key(n)?, who })).collect(),
            Called::Rule(_) => Vec::new(),
        });
        Routes { all, callers: callers.collect() }
    }

    /// What answers the path by some method, the one that is meant first; `None` for a path that is no text.
    pub fn find(&self, path: &str) -> Option<Vec<Found<'_, P>>> {
        let given: Vec<String> = parts(path).map(|part| decoded(part.as_bytes())).collect::<Option<_>>()?;
        let fits = |route: &'_ Route<P>| {
            let own: Vec<&'static str> = parts(route.path).collect();
            if own.len() != given.len() {
                return None;
            }
            let mut words = Vec::new();
            for (own, given) in own.into_iter().zip(&given) {
                if is_name(own) && !given.is_empty() {
                    words.push((own.trim_matches(['{', '}']), given.clone()));
                } else if own != given {
                    return None;
                }
            }
            Some(words)
        };
        let fitting = self.all.iter().filter_map(|route| Some(Found { route, words: fits(route)? }));
        let mut found: Vec<Found<'_, P>> = fitting.collect();
        // At the first part in which two paths differ, the one with a word goes before the one with a name.
        found.sort_by_key(|f| parts(f.route.path).map(is_name).collect::<Vec<_>>());
        Some(found)
    }
}

fn routes<P>(hidden: &Hidden, called: impl Fn() -> Called<P>) -> Vec<Route<P>> {
    let one = |note: &'static Note| {
        let method = METHODS.into_iter().find(|m| note.name.strip_prefix("http.") == Some(&m.to_lowercase()))?;
        let (path, called) = (text(note), called());
        let named: Vec<&str> = parts(path).filter(|p| is_name(p)).map(|p| p.trim_matches(['{', '}'])).collect();
        let other = if matches!(method, "GET" | "DELETE") { Place::Query } else { Place::Body };
        let asked = |(at, param): (usize, &'static Param)| {
            let from = if named.contains(&param.name) { Place::Path } else { other };
            Asked { param, at, from }
        };
        let (mut by, params): (Vec<Asked>, Vec<Asked>) =
            called.params().iter().enumerate().map(asked).partition(|a| a.param.name == "by");
        let hides_caller = hidden.of(called.qualified()).contains(&"by");
        Some(Route { method, path, called, params, by: by.pop(), hides_caller })
    };
    called().triggers().iter().filter(|n| n.library == "http").filter_map(one).collect()
}

fn key(note: &'static Note) -> Option<KeyIn> {
    match (note.library, note.name) {
        ("http", "http.bearer") => Some(KeyIn::Bearer),
        ("http", "http.cookie") => Some(KeyIn::Cookie(text(note))),
        ("http", "http.header") => Some(KeyIn::Header(text(note))),
        _ => None,
    }
}

/// Percent-encoded UTF-8 as text; `None` when it is none.
pub fn decoded(text: &[u8]) -> Option<String> {
    let mut out = Vec::with_capacity(text.len());
    let mut rest = text;
    while let [first, after @ ..] = rest {
        rest = after;
        if *first != b'%' {
            out.push(*first);
            continue;
        }
        let hex = |b: &u8| char::from(*b).to_digit(16);
        let [high, low, after @ ..] = after else { return None };
        out.push(u8::try_from(hex(high)? * 16 + hex(low)?).ok()?);
        rest = after;
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
mod tests {
    use super::decoded;

    #[test]
    fn percent_encoded_utf8_is_text_and_nothing_else_is() {
        assert_eq!(decoded(b"a%2Fb%20%C3%A9%f0%9f%a6%80+").as_deref(), Some("a/b é🦀+"));
        for bad in [&b"%"[..], b"%4", b"%zz", b"%+1", b"%ff", b"%c3", b"%ed%a0%80", b"%c0%af"] {
            assert_eq!(decoded(bad), None, "{bad:?}");
        }
    }
}

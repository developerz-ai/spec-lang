//! What a request from outside calls: a runtime whose `runtime.conf` has `paths` answers at the path that a trigger gives
//! a declaration, `"/orders/{id}"`, and tells it the caller. Here is what such an app cannot have. The words that stand for
//! the caller, `by`, and for a parameter of a path, `{id}`, are the language's; which triggers are which, the library's.

use crate::library::Runtime;
use crate::model::{AppModel, Callable, ParamShape, Shape, TypeIndex};
use spec_lang_diag::Diag;
use spec_lang_lir::manifest::{Manifest, Note, NoteValue};
use std::collections::BTreeMap;

/// The parameter that nobody who asks can say.
const CALLER: &str = "by";

pub(crate) fn refused(runtime: &Runtime, app: &Manifest, model: &AppModel) -> Vec<Diag> {
    if runtime.get("paths").is_none() {
        return Vec::new();
    }
    let paths = Paths { runtime, model, named: model.named() };
    let mut out = Vec::new();
    let mut seen = Seen::default();
    for c in &paths.named {
        let asked: Vec<&Note> = c.triggers.iter().filter(|n| paths.is("paths", n)).collect();
        for note in &asked {
            let path = path_of(note);
            if path.split('/').any(|part| part.contains(['{', '}']) && names_in(part).next().is_none()) {
                out.push(refuse(
                    c,
                    format!("the path `{path}`: a name in braces is all that stands between two slashes"),
                ));
                continue;
            }
            out.extend(seen.taken(note, path, c));
            out.extend(paths.of_path(c, note, path));
        }
        if !asked.is_empty() {
            out.extend(paths.of_caller(c));
        }
        let says = c.triggers.iter().any(|n| paths.is("callers", n));
        if says && !paths.says_who(c) {
            let what = "a `fn` that says whose a key is takes one text and gives an `Option`".to_string();
            out.push(refuse(c, what));
        }
        if c.is_fn() && asked.is_empty() && !says {
            out.push(refuse(
                c,
                format!("a `fn` that the app `{}` names, and no trigger of it says when it is asked", app.name),
            ));
        }
    }
    out
}

fn refuse(c: &Callable, what: String) -> Diag {
    Diag::unsupported(c.info.span, what).with_decl(&c.info.qualified)
}

fn path_of(note: &Note) -> &str {
    match note.args.first().map(|a| &a.value) {
        Some(NoteValue::Text(path)) => path,
        _ => "",
    }
}

/// The names in braces of a path.
fn names_in(path: &str) -> impl Iterator<Item = &str> {
    let names = path.split('/').filter_map(|part| part.strip_prefix('{')?.strip_suffix('}'));
    names.filter(|name| !name.contains(['{', '}']))
}

struct Paths<'a> {
    runtime: &'a Runtime,
    model: &'a AppModel,
    named: Vec<&'a Callable>,
}

impl Paths<'_> {
    /// Whether `runtime.conf` lists the trigger under `key`.
    fn is(&self, key: &str, note: &Note) -> bool {
        note.library == self.runtime.library && self.runtime.list(key).any(|name| name == note.name)
    }

    fn shape(&self, t: TypeIndex) -> &Shape {
        &self.model.types[t].shape
    }

    /// One word, as it stands in a path.
    fn is_word(&self, t: TypeIndex) -> bool {
        match self.shape(t) {
            Shape::Bool | Shape::Int | Shape::Text | Shape::Time | Shape::Word => true,
            Shape::Sum { variants, .. } => variants.iter().all(|v| v.fields.is_empty()),
            _ => false,
        }
    }

    /// One word, none, or one for each item.
    fn are_words(&self, t: TypeIndex) -> bool {
        match self.shape(t) {
            Shape::Option(of) | Shape::List(of) | Shape::Set(of) => self.is_word(*of),
            _ => self.is_word(t),
        }
    }

    /// The parameters that the path names, and those that stand in words behind it.
    fn of_path(&self, c: &Callable, note: &Note, path: &str) -> Vec<Diag> {
        let in_path = |p: &ParamShape| names_in(path).any(|n| n == p.name);
        let words = self.is("words", note);
        let mut out = Vec::new();
        for p in &c.params {
            let shown = &self.model.types[p.ty].shown;
            if p.name == CALLER {
                if in_path(p) {
                    out.push(refuse(
                        c,
                        "a path with the caller in it: whoever asks could say that they are anybody".into(),
                    ));
                }
            } else if in_path(p) && !self.is_word(p.ty) {
                out.push(refuse(c, format!("the parameter `{}` in a path, a `{shown}`: it is not one word", p.name)));
            } else if !in_path(p) && words && !self.are_words(p.ty) {
                let what = format!(
                    "the parameter `{}` of `{}`, a `{shown}`: a query string has no words for one",
                    p.name, note.name
                );
                out.push(refuse(c, what));
            }
        }
        out
    }

    /// Whoever takes a caller is told by something that says who it is, and by nothing else.
    fn of_caller(&self, c: &Callable) -> Option<Diag> {
        let by = c.params.iter().find(|p| p.name == CALLER)?;
        let mut callers = self.named.iter().filter(|f| f.triggers.iter().any(|n| self.is("callers", n))).peekable();
        if callers.peek().is_none() {
            let what = format!("a `{CALLER}`, and the app names nothing that says who it is");
            let known: Vec<String> = self.runtime.list("callers").map(|n| format!("`@on({n}(..))`")).collect();
            return Some(refuse(c, what).with_note(format!("a `fn` with {} does", known.join(" or "))));
        }
        let of = |t: TypeIndex| if let Shape::Option(of) = self.shape(t) { *of } else { t };
        let other = callers.find(|f| of(f.result) != of(by.ty))?;
        let (asked, given) = (&self.model.types[of(by.ty)].shown, &self.model.types[of(other.result)].shown);
        Some(refuse(c, format!("a `{CALLER}` that is a `{asked}`, where `{}` says a `{given}`", other.info.qualified)))
    }

    /// `fn who(key: Text) -> Option[Id[User]]`.
    fn says_who(&self, c: &Callable) -> bool {
        let takes = matches!(c.params.as_slice(), [key] if *self.shape(key.ty) == Shape::Text);
        takes && matches!(self.shape(c.result), Shape::Option(_))
    }
}

/// The paths met so far. A name in braces is one for every method: a path is one place.
#[derive(Default)]
struct Seen<'a> {
    places: BTreeMap<String, Vec<(&'a Note, &'a str, &'a Callable)>>,
}

impl<'a> Seen<'a> {
    fn taken(&mut self, note: &'a Note, path: &'a str, c: &'a Callable) -> Option<Diag> {
        let bare: Vec<&str> = path.split('/').map(|part| if part.starts_with('{') { "{}" } else { part }).collect();
        let others = self.places.entry(bare.join("/")).or_default();
        let same = others.iter().find(|(n, ..)| n.name == note.name);
        let named = others.iter().find(|(_, other, _)| *other != path);
        let what = if let Some((_, _, first)) = same {
            Some(format!("a second `{}` of `{path}`, which `{}` answers", note.name, first.info.qualified))
        } else {
            named
                .map(|(_, other, first)| format!("the path `{path}`, which is `{other}` in `{}`", first.info.qualified))
        };
        others.push((note, path, c));
        what.map(|what| refuse(c, what))
    }
}

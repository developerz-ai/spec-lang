//! Why a request was not carried out. Nothing of it was, then.

use super::request::Request;
use super::tree::{At, File, Found, Tree};
use spec_lang_diag::{Diag, Severity};
use spec_lang_ident::{Handle, Hash, Space};
use spec_lang_syntax::{Diagnostic, SourceFile, SourceMap};
use spec_lang_wire::{Object, sha256, shown};

#[derive(Debug)]
pub struct Refused {
    pub errors: Vec<Diag>,
    /// The texts of the request, which the errors point into.
    pub sources: SourceMap,
    /// What the author has to read again.
    pub current: Vec<Current>,
    /// The request that does what this one meant.
    pub instead: Option<Request>,
}

impl Refused {
    pub(crate) fn new(errors: Vec<Diag>, sources: SourceMap) -> Refused {
        Refused { errors, sources, current: Vec::new(), instead: None }
    }
}

/// A declaration as it stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Current {
    pub decl: String,
    pub handle: Handle,
    pub text: String,
}

/// The handle of a text to the letter, `w:41f0...`: what an edit of it is based on.
pub(crate) fn written(text: &str) -> Handle {
    Space::Written.of(Hash(sha256(&[text.as_bytes()])))
}

impl Current {
    pub(crate) fn of(tree: &Tree, at: &At) -> Option<Current> {
        let text = tree.files.get(at.file)?.slice(tree.decl(at)?.span).to_string();
        Some(Current { decl: tree.name(at), handle: written(&text), text })
    }

    pub(crate) fn named(tree: &Tree, name: &str) -> Option<Current> {
        let Ok(Found::Decl(at)) = tree.find(name) else { return None };
        Current::of(tree, &at)
    }

    pub(crate) fn json(&self) -> Object {
        Object::new().set("decl", &self.decl).set("handle", self.handle.to_string()).set("text", &self.text)
    }
}

/// An error that belongs to one edit.
pub(crate) fn error(target: &str, why: impl Into<String>) -> Diag {
    Diag::new(Severity::Error, "E-EDIT", why).with_decl(target)
}

/// The texts of a request, `edits[0].with`: the span of an error in the text of edit `i` names file `i`.
pub(crate) fn texts(request: &Request) -> SourceMap {
    let mut map = SourceMap::new();
    for (i, e) in request.edits.iter().enumerate() {
        map.add(SourceFile::new(format!("edits[{i}].with"), e.change.with().unwrap_or_default(), 1));
    }
    map
}

pub(crate) fn syntax(target: &str, at: Option<&str>, errors: &[Diagnostic]) -> Vec<Diag> {
    let one = |e: &Diagnostic| {
        let d = Diag::syntax(e).with_decl(target);
        at.map_or(d.clone(), |at| d.with_at(at))
    };
    errors.iter().map(one).collect()
}

/// The files whose declarations are not all known, because they do not parse.
pub(crate) fn unread(files: &[File]) -> impl Iterator<Item = String> {
    files.iter().filter_map(|f| {
        let e = f.errors.first()?;
        let (line, _) = SourceFile::new("", f.text.as_str(), 1).line_col(e.span.lo);
        Some(format!("{}:{line} {e}, so a declaration there may be missing", shown(&f.path)))
    })
}

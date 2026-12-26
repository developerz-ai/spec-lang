//! What an author asks for, and its form in JSON (`src/README.md`, "Editing").

use spec_lang_wire::{Json, Object};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Several edits, all of them or none. Every name and place in them is of the program as it was read; every text is
/// for the program as it will be.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Request {
    pub edits: Vec<Edit>,
    /// What else the author went by, by name, with the handle it had.
    pub reads: BTreeMap<String, String>,
    /// Files as they are to be before the edits: what a diagnostic offered ([`crate::fix`]). No text says them.
    pub rewrites: BTreeMap<PathBuf, Rewrite>,
}

/// A file, and what becomes of it; `None` is no file. It is refused when the file is another one by then.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rewrite {
    pub from: Option<String>,
    pub to: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    /// A declaration or a module, by its name or an end of it that no other has.
    pub target: String,
    /// The handle the target had when it was read.
    pub base: Option<String>,
    pub change: Change,
}

/// A place in a declaration is one of [`super::part`], or the part's own text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    /// Put a text in the place of a part. Without one, the text says what of: a declaration in the place of the
    /// target, a note in the place of the one it is called like.
    Replace { at: Option<String>, with: String },
    /// Put a text beside what is there. In a module: declarations and `use` items. In a declaration, by a place, or
    /// without one: a note after the others, statements at the top of the body.
    Add { place: Option<Place>, with: String },
    /// Make a module of a text.
    Create { with: String },
    /// The target, or a part of it.
    Remove { at: Option<String> },
    /// The target into another module.
    Move { to: String },
    /// The target, or a part of it, to another place beside its like.
    Shift { at: Option<String>, place: Place },
    /// The target, or a name it binds: a variant, a field, a parameter, a local.
    Rename { at: Option<String>, to: String },
    /// Only the lock file: another tool gave the target the name `to` everywhere, and nothing says yet that both are one.
    Renamed { to: String },
}

/// Where something new goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    /// After the last of a row: `guard`, `case`, `body`.
    End(String),
    /// Beside a part, or in a module beside a declaration.
    Before(String),
    After(String),
}

/// The names of the operations, and the members each may have beside `op`, `target` and `base`.
pub const OPS: [(&str, &[&str]); 7] = [
    ("replace", &["at", "with"]),
    ("add", &["at", "before", "after", "with"]),
    ("create", &["with"]),
    ("remove", &["at"]),
    ("move", &["at", "to", "before", "after"]),
    ("rename", &["at", "to"]),
    ("renamed", &["to"]),
];

impl Request {
    /// Read `{"edits": [...], "reads": {...}}`; any other member is the caller's to take out first.
    pub fn read(members: &Object) -> Result<Request, String> {
        if let Some((unknown, _)) = members.iter().find(|(key, _)| !["edits", "reads"].contains(key)) {
            return Err(format!("no member `{unknown}` in a request"));
        }
        let edits = members.get("edits").and_then(Json::as_arr).ok_or("`edits` is a list of edits")?;
        if edits.is_empty() {
            return Err("`edits` is empty".into());
        }
        let edits = edits.iter().enumerate().map(|(i, e)| edit(e).map_err(|why| format!("edits[{i}]: {why}")));
        let reads = members.get("reads").map_or(Ok(BTreeMap::new()), |reads| {
            let handle = |(name, h): (&str, &Json)| Some((name.to_string(), h.as_str()?.to_string()));
            let all = reads.as_obj().and_then(|o| o.iter().map(handle).collect());
            all.ok_or("`reads` is an object of handles by name")
        })?;
        Ok(Request { edits: edits.collect::<Result<_, _>>()?, reads, rewrites: BTreeMap::new() })
    }
}

impl Request {
    /// What [`Request::read`] reads back.
    pub fn json(&self) -> Object {
        let reads: Object = self.reads.iter().collect();
        let edits: Json = self.edits.iter().map(Edit::json).collect();
        Object::new().set("edits", edits).set_opt("reads", (!reads.is_empty()).then_some(reads))
    }
}

impl Edit {
    fn json(&self) -> Object {
        let (op, at, place, to) = match &self.change {
            Change::Replace { at, .. } => ("replace", at.as_ref(), None, None),
            Change::Add { place, .. } => ("add", None, place.as_ref(), None),
            Change::Create { .. } => ("create", None, None, None),
            Change::Remove { at } => ("remove", at.as_ref(), None, None),
            Change::Move { to } => ("move", None, None, Some(to)),
            Change::Shift { at, place } => ("move", at.as_ref(), Some(place), None),
            Change::Rename { at, to } => ("rename", at.as_ref(), None, Some(to)),
            Change::Renamed { to } => ("renamed", None, None, Some(to)),
        };
        let named = Object::new().set("op", op).set("target", &self.target).set_opt("at", at);
        let placed = match place {
            None => named,
            Some(Place::End(row)) => named.set("at", row),
            Some(Place::Before(part)) => named.set("before", part),
            Some(Place::After(part)) => named.set("after", part),
        };
        placed.set_opt("to", to).set_opt("with", self.change.with()).set_opt("base", self.base.as_ref())
    }
}

fn edit(json: &Json) -> Result<Edit, String> {
    let members = json.as_obj().ok_or("not an object")?;
    let names = || OPS.map(|(name, _)| format!("`{name}`")).join(", ");
    let op = members.get("op").and_then(Json::as_str).ok_or_else(|| format!("`op` is one of {}", names()))?;
    let (_, takes) =
        OPS.iter().find(|(name, _)| *name == op).ok_or_else(|| format!("no `op` {op:?}: it is one of {}", names()))?;
    let known = |key: &str| ["op", "target", "base"].contains(&key) || takes.contains(&key);
    if let Some((unknown, _)) = members.iter().find(|(key, _)| !known(key)) {
        return Err(format!("`{op}` takes no `{unknown}`, only {}", takes.join(", ")));
    }
    let text = |key: &str| match members.get(key) {
        None => Ok(None),
        Some(value) => value.as_str().map(|s| Some(s.to_string())).ok_or_else(|| format!("`{key}` is a text")),
    };
    let needed = |key: &str| text(key)?.ok_or_else(|| format!("`{op}` needs `{key}`"));
    let change = Change::of(op, text("at")?, text("before")?, text("after")?, text("to")?, text("with")?)?;
    Ok(Edit { target: needed("target")?, base: text("base")?, change })
}

impl Change {
    /// The text it brings.
    pub(crate) fn with(&self) -> Option<&str> {
        match self {
            Change::Replace { with, .. } | Change::Add { with, .. } | Change::Create { with } => Some(with),
            Change::Remove { .. }
            | Change::Move { .. }
            | Change::Shift { .. }
            | Change::Rename { .. }
            | Change::Renamed { .. } => None,
        }
    }

    /// The operation `op` with the members it was given.
    pub fn of(
        op: &str,
        at: Option<String>,
        before: Option<String>,
        after: Option<String>,
        to: Option<String>,
        with: Option<String>,
    ) -> Result<Change, String> {
        let need = |what: Option<String>, key: &str| what.ok_or_else(|| format!("`{op}` needs `{key}`"));
        let beside = |before: Option<String>, after: Option<String>| match (before, after) {
            (Some(_), Some(_)) => Err("`before` and `after` are two places: name one".to_string()),
            (Some(part), None) => Ok(Some(Place::Before(part))),
            (None, part) => Ok(part.map(Place::After)),
        };
        Ok(match op {
            "replace" => Change::Replace { at, with: need(with, "with")? },
            "add" => {
                let place = match (at, beside(before, after)?) {
                    (Some(_), Some(_)) => {
                        return Err("`at` is a whole row, `before` and `after` are a place in one: name one".into());
                    }
                    (at, beside) => beside.or(at.map(Place::End)),
                };
                Change::Add { place, with: need(with, "with")? }
            }
            "create" => Change::Create { with: need(with, "with")? },
            "remove" => Change::Remove { at },
            "rename" => Change::Rename { at, to: need(to, "to")? },
            "renamed" => Change::Renamed { to: need(to, "to")? },
            "move" => match (to, beside(before, after)?) {
                (Some(to), None) if at.is_none() => Change::Move { to },
                (None, Some(place)) => Change::Shift { at, place },
                _ => {
                    return Err(
                        "`move` takes `to`, another module, or a place beside its like: `before` or `after`".into()
                    );
                }
            },
            other => return Err(format!("no operation {other:?}")),
        })
    }
}

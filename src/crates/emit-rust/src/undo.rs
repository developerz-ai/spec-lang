//! Writes to the machine. Each way the program writes a state (which one, where inside it, how) is one method of the
//! machine, which writes in place and logs what puts the old value back (`rt::undo`): no step copies the world.

use crate::atomic::Access;
use crate::cx::Cx;
use crate::names::{bare, ident};
use spec_lang_emit::names::pascal;
use spec_lang_ir::{HandlerId, StateId, TypeId};
use spec_lang_lir::node::PlaceStep;
use spec_lang_lir::{LTy, Prim, TypeDef};

/// What a write starts from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Root {
    State(StateId),
    /// One value of a handler's pretend state: the machine's field, the state's, its type.
    Handler {
        handler: String,
        field: String,
        ty: LTy,
    },
    /// The pretend that answers for a handler, where there are several.
    Answer(HandlerId),
}

/// A step into a value, its key apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Field(TypeId, u32),
    Key,
    Index,
    /// Into a list of a length its type says.
    ArrayIndex,
}

impl Step {
    pub fn of(step: &PlaceStep) -> Step {
        match step {
            PlaceStep::Field { ty, index } => Step::Field(*ty, *index),
            PlaceStep::MapKey(_) => Step::Key,
            PlaceStep::ListIndex(_) => Step::Index,
            PlaceStep::ArrayIndex(_) => Step::ArrayIndex,
        }
    }
}

/// How a write changes the value at its place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Set,
    /// `List.push`
    Push,
    /// `Set.insert`
    Insert,
    /// `Set.remove`
    Take,
    /// `Map.remove`
    Remove,
    Atomic(Access),
}

impl Change {
    /// The change an operation makes in place; `None` for one that builds a new value.
    pub fn of(op: Prim) -> Option<Change> {
        match op {
            Prim::ListPush => Some(Change::Push),
            Prim::SetInsert => Some(Change::Insert),
            Prim::SetRemove => Some(Change::Take),
            Prim::MapRemove => Some(Change::Remove),
            _ => None,
        }
    }

    fn verb(self) -> &'static str {
        match self {
            Change::Set => "set",
            Change::Push => "push",
            Change::Insert => "insert",
            Change::Take => "take",
            Change::Remove => "remove",
            Change::Atomic(access) => access.verb(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Write {
    root: Root,
    pub path: Vec<Step>,
    pub change: Change,
}

impl Write {
    /// Whether a key or an index must be there already.
    pub fn looks_up(&self) -> bool {
        looked_up(self) > 0
    }
}

/// Every way the printed code writes the machine, with its method's name.
#[derive(Debug, Default)]
pub struct Writes {
    items: Vec<(Write, String)>,
}

/// The name of a record's field.
fn field(cx: &Cx<'_>, ty: TypeId, index: u32) -> Option<(String, LTy)> {
    match &cx.lir.ty(ty).def {
        TypeDef::Record { fields } => fields.get(index as usize).map(|f| (ident(&f.name), f.ty.clone())),
        _ => None,
    }
}

pub fn field_name(cx: &Cx<'_>, ty: TypeId, index: u32) -> String {
    field(cx, ty, index).map_or_else(|| "missing".into(), |(n, _)| n)
}

/// The value a path leads to, as Rust: a place, or a `&mut` to one (`true`). A key or an index that is not there
/// fails `Missing` on the way, one outside an array stops `E-CLAIM`.
pub fn walk_into(cx: &Cx<'_>, root: &str, path: &[Step], keys: &[String]) -> (String, bool) {
    let mut keys = keys.iter();
    let mut key = || keys.next().cloned().unwrap_or_default();
    let mut at = (root.to_string(), false);
    for step in path {
        let amp = if at.1 { "" } else { "&mut " };
        at = match step {
            Step::Field(ty, i) => (format!("{}.{}", at.0, field_name(cx, *ty, *i)), false),
            Step::Key => (format!("rt::slot({amp}{}, &{})?", at.0, key()), true),
            Step::Index => (format!("rt::item({amp}{}, {})?", at.0, key()), true),
            Step::ArrayIndex => (format!("rt::array::item({amp}{}, {})?", at.0, key()), true),
        };
    }
    at
}

/// The place itself, as the left side of an assignment.
pub fn assignable(cx: &Cx<'_>, root: &str, path: &[Step], keys: &[String]) -> String {
    let (at, is_ref) = walk_into(cx, root, path, keys);
    if is_ref || ends_boxed(cx, path) { format!("*{at}") } else { at }
}

fn ends_boxed(cx: &Cx<'_>, path: &[Step]) -> bool {
    matches!(path.last(), Some(Step::Field(ty, i)) if cx.is_boxed(*ty, None, *i))
}

/// Whether the path leads to a field of 64 bits.
pub fn ends_in_word(cx: &Cx<'_>, path: &[Step]) -> bool {
    matches!(path.last(), Some(Step::Field(ty, i)) if cx.is_word(*ty, *i))
}

impl Writes {
    /// The method for this write, and whether it can fail (`Missing`).
    pub fn method(cx: &mut Cx<'_>, root: Root, path: Vec<Step>, change: Change) -> (String, bool) {
        let write = Write { root, path, change };
        let fails = looked_up(&write) > 0;
        if let Some((_, name)) = cx.writes.items.iter().find(|(w, _)| *w == write) {
            return (name.clone(), fails);
        }
        let mut words = vec![change.verb().to_string()];
        words.push(match &write.root {
            Root::State(s) => bare(cx.names.state(*s)).to_string(),
            Root::Handler { handler, field, .. } => format!("{}_{}", bare(handler), bare(field)),
            Root::Answer(h) => bare(cx.names.handler(*h)).to_string(),
        });
        words.extend(write.path.iter().map(|s| match s {
            Step::Field(ty, i) => bare(&field_name(cx, *ty, *i)).to_string(),
            Step::Key | Step::Index | Step::ArrayIndex => "at".into(),
        }));
        let base = words.join("_");
        let taken = |n: &String| cx.writes.items.iter().any(|(_, x)| pascal(x) == pascal(n));
        let numbered = (2..).map(|k| format!("{base}_{k}"));
        let name = std::iter::once(base.clone()).chain(numbered).find(|n| !taken(n)).unwrap_or(base);
        cx.writes.items.push((write, name.clone()));
        (name, fails)
    }
}

/// How many keys and indexes must be there already: all but one that a `Set` adds.
fn looked_up(w: &Write) -> usize {
    let on_the_way = w.path.iter().filter(|s| !matches!(s, Step::Field(..))).count();
    on_the_way - usize::from(adds_key(w))
}

fn adds_key(w: &Write) -> bool {
    w.change == Change::Set && w.path.last() == Some(&Step::Key)
}

/// The type of the root, then of the value each step leads to with the type of its key.
fn types(cx: &Cx<'_>, w: &Write) -> (LTy, Vec<LTy>) {
    let mut at = match &w.root {
        Root::State(s) => cx.lir.state(*s).ty.clone(),
        Root::Handler { ty, .. } => ty.clone(),
        Root::Answer(_) => LTy::Unit,
    };
    let mut keys = Vec::new();
    for step in &w.path {
        at = match (step, at) {
            (Step::Field(ty, i), _) => field(cx, *ty, *i).map_or(LTy::Unit, |(_, t)| t),
            (Step::Key, LTy::Map(k, v)) => {
                keys.push(*k);
                *v
            }
            (Step::Index, LTy::List(x)) | (Step::ArrayIndex, LTy::Array(x, _)) => {
                keys.push(LTy::Int);
                *x
            }
            (_, other) => other,
        };
    }
    (at, keys)
}

/// From this size, in bytes, an old value is not kept in the entry itself: what clippy lets the variants of a sum differ
/// by. Below it the copy costs less than a place on the heap.
const LARGE: usize = 200;

/// The `Undo` enum, and the machine's methods that log and take back: `(enum, methods, arms of put_back)`.
pub fn items(cx: &Cx<'_>) -> (String, String, String) {
    let (mut variants, mut methods, mut arms) = (Vec::new(), Vec::new(), Vec::new());
    for (w, name) in &cx.writes.items {
        let variant = pascal(name);
        if let Root::Answer(h) = w.root {
            let (t, field) = (crate::pretend::answer_type(cx, h), cx.names.handler(h));
            variants.push(format!("{variant}(Box<{t}>),"));
            methods.push(format!(
                "/// What the pretend of `{field}` keeps.\npub fn {name}(&mut self, value: {t}) {{ let old = std::mem::replace(&mut self.handlers.{field}, value); self.log.push(Undo::{variant}(Box::new(old))); }}"
            ));
            arms.push(format!("Undo::{variant}(old) => {{ self.handlers.{field} = *old; }}"));
            continue;
        }
        let (at, key_tys) = types(cx, w);
        let keys: Vec<String> = (0..key_tys.len()).map(|i| format!("k{i}")).collect();
        let owned = |k: usize| if cx.copy(&key_tys[k]) { keys[k].clone() } else { format!("{}.clone()", keys[k]) };
        let root = match &w.root {
            Root::State(s) => format!("self.{}", cx.state(*s)),
            Root::Handler { handler, field, .. } => format!("self.handlers.{handler}.{field}"),
            Root::Answer(h) => format!("self.handlers.{}", cx.names.handler(*h)),
        };
        if let (Change::Atomic(_), LTy::Atomic(of)) = (w.change, &at) {
            let key_tys: Vec<String> = key_tys.iter().map(|t| cx.ty(t, None)).collect();
            let (variant, method, arm) = crate::atomic::method(cx, (w, name), &root, (&keys, &key_tys), of);
            variants.push(variant);
            methods.push(method);
            arms.push(arm);
            continue;
        }
        let (value_ty, old_ty, change, back) = match w.change {
            // Of an atomic place only.
            Change::Atomic(_) => continue,
            Change::Set if adds_key(w) => {
                let last = keys.len() - 1;
                let (map, is_ref) = walk_into(cx, &root, &w.path[..w.path.len() - 1], &keys);
                let amp = if is_ref { "" } else { "&mut " };
                (
                    Some(cx.ty(&at, None)),
                    Some(format!("Option<{}>", cx.ty(&at, None))),
                    format!("let old = {map}.insert({}, value);", owned(last)),
                    format!("rt::undo::entry({amp}{map}, {}, old);", keys[last]),
                )
            }
            Change::Set => {
                let place = assignable(cx, &root, &w.path, &keys);
                let target = match walk_into(cx, &root, &w.path, &keys) {
                    (at, true) => at,
                    (_, false) => format!("&mut {place}"),
                };
                let ty = if ends_in_word(cx, &w.path) { "i64".into() } else { cx.ty(&at, None) };
                (
                    Some(ty.clone()),
                    Some(ty),
                    format!("let old = std::mem::replace({target}, value);"),
                    format!("{place} = old;"),
                )
            }
            Change::Push => {
                let (list, _) = walk_into(cx, &root, &w.path, &keys);
                let LTy::List(x) = &at else { continue };
                (Some(cx.ty(x, None)), None, format!("{list}.push(value);"), format!("{list}.pop();"))
            }
            Change::Insert => {
                let (set, _) = walk_into(cx, &root, &w.path, &keys);
                let LTy::Set(x) = &at else { continue };
                let t = cx.ty(x, None);
                let old = if cx.copy(x) { "value" } else { "value.clone()" };
                let change = format!("let old = {old}; if !{set}.insert(value) {{ return {}; }}", done(w));
                (Some(t.clone()), Some(t), change, format!("{set}.remove(&old);"))
            }
            Change::Take => {
                let (set, _) = walk_into(cx, &root, &w.path, &keys);
                let LTy::Set(x) = &at else { continue };
                let t = cx.ty(x, None);
                let change = format!("let Some(old) = {set}.take(&value) else {{ return {} }};", done(w));
                (Some(t.clone()), Some(t), change, format!("{set}.insert(old);"))
            }
            Change::Remove => {
                let (map, _) = walk_into(cx, &root, &w.path, &keys);
                let LTy::Map(k, v) = &at else { continue };
                let (k, v) = (cx.ty(k, None), cx.ty(v, None));
                let change = format!("let Some(old) = {map}.remove_entry(&value) else {{ return {} }};", done(w));
                (Some(k.clone()), Some(format!("({k}, {v})")), change, format!("{map}.insert(old.0, old.1);"))
            }
        };
        let mut params: Vec<String> =
            keys.iter().zip(&key_tys).map(|(k, t)| format!("{k}: {}", cx.ty(t, None))).collect();
        params.extend(value_ty.map(|t| format!("value: {t}")));
        // An entry is as large as the largest of them: a large value is behind a pointer.
        let size = match (w.change, &at) {
            (Change::Set, _) => cx.size(&at),
            (Change::Insert | Change::Take, LTy::Set(x)) => cx.size(x),
            (Change::Remove, LTy::Map(k, v)) => cx.size(k) + cx.size(v),
            _ => 0,
        };
        let is_large = size >= LARGE;
        let mut held: Vec<String> = key_tys.iter().map(|t| cx.ty(t, None)).collect();
        held.extend(old_ty.iter().map(|t| if is_large { format!("Box<{t}>") } else { t.clone() }));
        let entry = |old: &str| {
            let names: Vec<&str> = keys.iter().map(String::as_str).chain(old_ty.iter().map(|_| old)).collect();
            if names.is_empty() { format!("Undo::{variant}") } else { format!("Undo::{variant}({})", names.join(", ")) }
        };
        let decl = if held.is_empty() { variant.clone() } else { format!("{variant}({})", held.join(", ")) };
        let value = entry(if is_large { "Box::new(old)" } else { "old" });
        let back = if is_large { format!("let old = *old; {back}") } else { back };
        let fails = looked_up(w) > 0;
        let (ret, end) = if fails { (" -> R<()>", " Ok(())") } else { ("", "") };
        variants.push(format!("{decl},"));
        methods.push(format!(
            "/// {}\npub fn {name}(&mut self, {}){ret} {{ {change} self.log.push({value});{end} }}",
            describe(cx, w),
            params.join(", ")
        ));
        arms.push(format!("{} => {{ {back} }}", entry("old")));
    }
    let undo = format!(
        "/// What puts one write back: the keys that lead to its place, and what was there.\n#[derive(Clone, Debug)]\npub enum Undo {{ {} }}",
        variants.join(" ")
    );
    let arms =
        if arms.is_empty() { "match undo {}".into() } else { format!("match undo {{ {} }} Ok(())", arms.join(" ")) };
    (undo, methods.join("\n\n"), arms)
}

/// What a method gives when there was nothing to change.
fn done(w: &Write) -> &'static str {
    if looked_up(w) > 0 { "Ok(())" } else { "" }
}

/// The write as spec-lang would say it.
pub fn describe(cx: &Cx<'_>, w: &Write) -> String {
    let mut at = match &w.root {
        Root::State(s) => cx.lir.state(*s).info.qualified.clone(),
        Root::Handler { handler, field, .. } => format!("{handler}.{field}"),
        Root::Answer(h) => cx.names.handler(*h).to_string(),
    };
    for step in &w.path {
        match step {
            Step::Field(ty, i) => {
                at.push('.');
                at.push_str(bare(&field_name(cx, *ty, *i)));
            }
            Step::Key | Step::Index | Step::ArrayIndex => at.push_str("[..]"),
        }
    }
    match w.change {
        Change::Set => format!("`{at} = value`"),
        Change::Push => format!("`{at}.push(value)`"),
        Change::Insert => format!("`{at}.insert(value)`"),
        Change::Take | Change::Remove => format!("`{at}.remove(value)`"),
        Change::Atomic(Access::ReplaceIf) => format!("`{at}.replace_if(was, value, order)`"),
        Change::Atomic(access) => format!("`{at}.{}(value, order)`", access.verb()),
    }
}

//! `Atomic[T]`: `rt::atomic::Atomic`, and each access of one with the order that the program names.

use crate::code::{Code, Fx};
use crate::names::ident;
use crate::undo::{Change, Root, Step, Write, Writes, walk_into};
use spec_lang_emit::names::pascal;
use spec_lang_lir::node::{Expr, ExprKind, Place, PlaceRoot, Was};
use spec_lang_lir::{LTy, Prim};

/// One step that changes an atomic place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Store,
    Add,
    ReplaceIf,
}

impl Access {
    pub fn of(op: Prim) -> Option<Access> {
        match op {
            Prim::AtomicStore => Some(Access::Store),
            Prim::AtomicAdd => Some(Access::Add),
            Prim::AtomicReplaceIf => Some(Access::ReplaceIf),
            _ => None,
        }
    }

    pub fn verb(self) -> &'static str {
        match self {
            Access::Store => "store",
            Access::Add => "fetch_add",
            Access::ReplaceIf => "replace_if",
        }
    }

    /// What it takes of the type that the place holds.
    fn takes(self) -> &'static [&'static str] {
        match self {
            Access::Store | Access::Add => &["value"],
            Access::ReplaceIf => &["was", "value"],
        }
    }
}

/// What an order is called in Rust.
fn ordering(order: &Expr) -> &'static str {
    match &order.kind {
        ExprKind::Text(word) => match word.as_str() {
            "relaxed" => "rt::atomic::Ordering::Relaxed",
            "acquire" => "rt::atomic::Ordering::Acquire",
            "release" => "rt::atomic::Ordering::Release",
            _ => "rt::atomic::Ordering::SeqCst",
        },
        // The lowering writes the word itself.
        _ => "rt::atomic::Ordering::SeqCst",
    }
}

impl Fx<'_, '_> {
    /// A place that starts, and one that is read; `None` for any other operation.
    pub fn on_atomic(&mut self, op: Prim, args: &[Expr]) -> Option<Code> {
        let x = args.first()?;
        let text = match (op, args.get(1)) {
            (Prim::AtomicNew, _) => {
                let c = self.value(x);
                return Some(Code { text: format!("rt::atomic::Atomic::new({})", c.text), atomic: true, ..c });
            }
            (Prim::AtomicValue, _) => "get()".to_string(),
            (Prim::AtomicLoad, Some(order)) => format!("load({})", ordering(order)),
            _ => return None,
        };
        let c = self.expr(x);
        Some(Code { text: format!("{}.{text}", c.receiver()), atomic: true, place: false, simple: false, ..c })
    }

    /// One step on the place: its own, or the machine's method for it, which can take it back.
    pub fn step(&mut self, place: &Place, access: Access, args: &[Expr], was: Option<&Was>, out: &mut Vec<String>) {
        let mut given: Vec<String> = Vec::new();
        for x in args.iter().take(access.takes().len()) {
            let c = self.value(x);
            given.push(self.bind(c, out));
        }
        given.extend(args.last().map(|order| ordering(order).to_string()));
        let keys = self.keys(place, out);
        let path: Vec<Step> = place.path.iter().map(Step::of).collect();
        let mut fails = access == Access::ReplaceIf;
        let call = match &place.root {
            PlaceRoot::Local(name) => {
                let (at, _) = walk_into(self.cx, &ident(name), &path, &keys);
                format!("{at}.{}({})", access.verb(), given.join(", "))
            }
            PlaceRoot::State(s) => {
                let (method, misses) = Writes::method(self.cx, Root::State(*s), path, Change::Atomic(access));
                fails |= misses;
                format!("m.{method}({})", [keys, given].concat().join(", "))
            }
        };
        let call = if fails { format!("{call}?") } else { call };
        out.push(match was {
            Some(was) => format!("let {}: {} = {call};", ident(&was.name), self.ty(&was.read.ty)),
            None => format!("{call};"),
        });
    }
}

/// The machine's method for a step on an atomic place inside `root`: `(what undoes it, the method, the arm that does)`.
pub fn method(
    cx: &crate::cx::Cx<'_>,
    (w, name): (&Write, &str),
    root: &str,
    (keys, key_tys): (&[String], &[String]),
    of: &LTy,
) -> (String, String, String) {
    let (variant, of) = (pascal(name), cx.ty(of, None));
    let (at, is_ref) = walk_into(cx, root, &w.path, keys);
    let (Change::Atomic(access), amp) = (w.change, if is_ref { "" } else { "&mut " }) else {
        return Default::default();
    };
    let typed = keys.iter().zip(key_tys).map(|(k, t)| format!("{k}: {t}"));
    let taken = access.takes().iter().map(|x| format!("{x}: {of}"));
    let params: Vec<String> = typed.chain(taken).chain(["order: rt::atomic::Ordering".to_string()]).collect();
    let found = [keys, &["old".to_string()]].concat().join(", ");
    let (step, gives) = match access {
        Access::Store => ("let old = at.get(); at.store(value, order);", ""),
        Access::Add => ("let old = at.fetch_add(value, order);", "old"),
        Access::ReplaceIf => ("at.replace_if(was, value, order)?; let old = was;", ""),
    };
    let fails = access == Access::ReplaceIf || w.looks_up();
    let (ret, end) = match (gives, fails) {
        ("", false) => (String::new(), String::new()),
        ("", true) => (" -> R<()>".into(), " Ok(())".into()),
        (gives, false) => (format!(" -> {of}"), format!(" {gives}")),
        (gives, true) => (format!(" -> R<{of}>"), format!(" Ok({gives})")),
    };
    let method = format!(
        "/// {}\npub fn {name}(&mut self, {}){ret} {{ let at = {amp}{at}; {step} self.log.push(Undo::{variant}({found}));{end} }}",
        crate::undo::describe(cx, w),
        params.join(", ")
    );
    let held: Vec<&str> = key_tys.iter().map(String::as_str).chain([of.as_str()]).collect();
    let arm = format!("Undo::{variant}({found}) => {{ {at}.store(old, rt::atomic::Ordering::Relaxed); }}");
    (format!("{variant}({}),", held.join(", ")), method, arm)
}

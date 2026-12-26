//! Declarations. Pass 2 gives each a table entry and a name, pass 6 its signature, pass 7 its notes and body.
//! Here is which function does each step for which kind; the functions are in one file per kind.

mod app;
mod budget;
mod data;
mod device;
mod event;
mod flow;
mod func;
mod handler;
mod kind;
mod law;
mod layout;
mod note;
mod params;
mod parts;
mod rule;
mod task;
mod test;
mod type_;

pub use flow::variant_written;
pub(crate) use params::body_expr;
pub(crate) use rule::refusal;
pub(crate) use type_::{add_core, flatten_bar};

use super::cx::R;
use super::scope::Binding;
use super::told::Told;
use super::{Entry, Lowerer, Tree};
use crate::error::IrError;
use crate::expr::{Expr, ExprKind};
use crate::ids::*;
use crate::names::NameTarget;
use crate::program::*;
use spec_lang_syntax::Span;
use spec_lang_syntax::ast::{self, Tail};

impl Lowerer {
    fn placeholder(span: Span) -> Expr {
        Expr::new(ExprKind::Unit, span)
    }

    /// Pass 2: a table entry per declaration and its name in the module scope. Each entry, with its tree.
    pub(super) fn declare_module<'t>(&mut self, tree: &'t Tree) -> Vec<Entry<'t>> {
        let m = tree.module;
        let mut declared = Vec::new();
        for (decl, origin) in tree.decls() {
            let of_use = origin.is_some().then_some(tree.file.span.file);
            let Some(d) = self.declare_in(m, decl, origin.clone()) else { continue };
            if !self.prog.is_word(d) {
                self.prog.modules[m.index()].decls.push(d);
            }
            declared.push(Entry { d, decl, of_use });
            if let (DeclRef::Type(t), Tail::Children(members)) = (d, &decl.tail) {
                for member in members {
                    let Some(d) = self.declare_member(t, decl, member) else { continue };
                    // One that the use does not write has its span and is a part of it.
                    match &origin {
                        Some(o) if member.span == decl.span => {
                            self.add_part(d, Origin { role: member.name.name.clone(), ..o.clone() });
                        }
                        _ => self.record(member.name.span, NameTarget::Decl(d)),
                    }
                    self.prog.modules[m.index()].decls.push(d);
                    declared.push(Entry { d, decl: member, of_use });
                }
            }
        }
        declared
    }

    /// A declaration in the braces of the type `t`, which `of` declares. Its name is that of the type, a dot and its
    /// own.
    fn declare_member(&mut self, t: TypeId, of: &ast::Decl, decl: &ast::Decl) -> Option<DeclRef> {
        let m = self.prog.ty(t).info.module;
        let (kind, own) = (decl.kind.dotted(), &decl.name);
        if !matches!(kind.as_str(), "fn" | "rule" | "law" | "test") {
            let what = format!("a `{kind}` does not stand inside a type: its braces hold what is done with its values");
            self.err(
                IrError::error("E-KIND-FORM", decl.span, what)
                    .with_expected("`fn`, `rule`, `law` or `test`", &kind)
                    .with_note(format!("put the `{kind}` beside the type")),
            );
            return None;
        }
        if of.generics.is_some() && !matches!(kind.as_str(), "fn" | "rule") {
            let what = format!("nobody says here what `{}` is of: a `{kind}` runs at one type", of.name.name);
            self.err(
                IrError::error("E-KIND-FORM", decl.span, what)
                    .with_expected("`fn` or `rule`", &kind)
                    .with_note(format!("put the `{kind}` beside the type, and write the type arguments there")),
            );
            return None;
        }
        let taken = if of.params.iter().flatten().any(|p| p.name.name == own.name) {
            Some(format!("`{}` is a field of `{}` already", own.name, of.name.name))
        } else if matches!(own.name.as_str(), "with" | "is") {
            Some(format!("every value has `.{}(..)` already", own.name))
        } else {
            None
        };
        if let Some(what) = taken {
            self.err(IrError::error("E-NAME-AMBIG", own.span, what));
            return None;
        }
        let name = format!("{}.{}", of.name.name, own.name);
        let d = self.declare(m, decl, name.clone())?;
        self.prog.info_mut(d).owner = Some(t);
        // What the type is of, each member of it may name.
        let of_type = self.generics_of(of).unwrap_or_default();
        match d {
            DeclRef::Fn(f) => drop(self.prog.fns[f.index()].generics.splice(..0, of_type)),
            DeclRef::Rule(r) => self.prog.rules[r.index()].generics = of_type,
            _ => {}
        }
        if self.scopes.own[m.index()].insert(name.clone(), Binding::Decl(d)).is_some() {
            self.err(IrError::error("E-NAME-AMBIG", own.span, format!("{name} is declared twice")));
        }
        self.prog.members.insert((t, own.name.clone()), d);
        Some(d)
    }

    /// [`Self::declare`] with the name in the scope of `m`, and a word among those of `m`.
    pub(super) fn declare_in(&mut self, m: ModuleId, decl: &ast::Decl, origin: Option<Origin>) -> Option<DeclRef> {
        let d = self.declare(m, decl, decl.name.name.clone())?;
        let name = &decl.name;
        let words = &mut self.prog.modules[m.index()].words;
        match d {
            DeclRef::Note(n) => words.notes.push(n),
            DeclRef::Handler(h) => words.handlers.push(h),
            DeclRef::Pretend(h) => words.pretends.push(h),
            DeclRef::Kind(k) => words.kinds.push(k),
            _ => {}
        }
        if let Some(first) = self.first_of(m, &name.name, d, origin.as_ref()) {
            let what = format!("`{}` is declared twice", name.name);
            let before = format!("the first is at {}", self.prog.location(self.prog.info(first).name_span));
            self.err(IrError::error("E-NAME-AMBIG", name.span, what).with_note(before));
        }
        if let Some(o) = origin {
            let (of, is_named) = (o.expansion, o.role.is_empty());
            self.add_part(d, o);
            // The word of the use names the part that is called so, not those that have a role.
            let named = self.prog.expansions[of.index()].decl().filter(|_| is_named);
            named.into_iter().for_each(|d| self.record(name.span, NameTarget::Decl(d)));
        } else {
            self.record(name.span, NameTarget::Decl(d));
        }
        Some(d)
    }

    /// Makes `d` a part of the use that `origin` names.
    fn add_part(&mut self, d: DeclRef, origin: Origin) {
        self.prog.expansions[origin.expansion.index()].parts.push((origin.role.clone(), d));
        self.prog.info_mut(d).origin = Some(origin);
    }

    /// Whether `old` and `new`, both called alike in `m`, are the type and the state of one use of a kind. The name is
    /// bound to the type then, and to the state where a value or a place stands.
    fn shares_name(&mut self, m: ModuleId, old: Binding, new: DeclRef, origin: Option<&Origin>) -> bool {
        let (Binding::Decl(old), Some(origin)) = (old, origin) else { return false };
        let of_one_use = self.prog.info(old).origin.as_ref().is_some_and(|o| o.expansion == origin.expansion);
        let ((DeclRef::Type(t), DeclRef::State(s)) | (DeclRef::State(s), DeclRef::Type(t))) = (old, new) else {
            return false;
        };
        if of_one_use {
            self.scopes.stored.insert(t, s);
            let name = self.prog.ty(t).info.name.clone();
            self.scopes.own[m.index()].insert(name, Binding::Decl(DeclRef::Type(t)));
        }
        of_one_use
    }

    /// Names `d` in the scope of `m`. What has the name there already, if anything has that may not share it.
    fn first_of(&mut self, m: ModuleId, name: &str, d: DeclRef, origin: Option<&Origin>) -> Option<DeclRef> {
        let words = &self.prog.module(m).words;
        let same = |w: &DeclRef| *w != d && self.prog.info(*w).name == name;
        // `@page(20)`, `page Home()` and a call of `page` are no three meanings of one place: notes have names of their
        // own, and so have kinds.
        match d {
            DeclRef::Note(_) => words.notes.iter().map(|n| DeclRef::Note(*n)).find(same),
            DeclRef::Kind(_) => words.kinds.iter().map(|k| DeclRef::Kind(*k)).find(same),
            _ => match self.scopes.own[m.index()].insert(name.to_string(), Binding::Decl(d))? {
                old if self.shares_name(m, old, d, origin) => None,
                Binding::Decl(first) => Some(first),
                Binding::Variant(of, _) => Some(DeclRef::Type(of)),
                Binding::Module(_) => None,
            },
        }
    }

    fn declare(&mut self, m: ModuleId, decl: &ast::Decl, name: String) -> Option<DeclRef> {
        let kind = decl.kind.dotted();
        let info = DeclInfo {
            is_pub: decl.is_pub,
            uses_span: decl.notes.iter().find(|n| n.path.dotted() == "uses").map(|n| n.span),
            ..DeclInfo::new(m, name, decl.span, decl.name.span)
        };
        if let Tail::Children(_) = decl.tail
            && !matches!(kind.as_str(), "type" | "layout" | "note" | "handler" | "kind")
        {
            let what = format!("no declarations stand inside a `{kind}`: its body is behind `=`");
            self.err(IrError::error("E-KIND-FORM", decl.span, what));
            return None;
        }
        parts::surplus(&kind, decl).into_iter().for_each(|e| self.err(e));
        // Those of a template stand for types of a use: it has been read.
        let template = kind == "kind" || kind == "note" && matches!(decl.tail, Tail::Children(_));
        let generics = match self.declared_generics(decl) {
            _ if template => Vec::new(),
            Ok(generics) => generics,
            Err(e) => {
                self.err(e);
                return None;
            }
        };
        let r = match kind.as_str() {
            "type" => self.declare_type(info),
            "layout" => match self.declare_layout(info, decl) {
                Ok(d) => d,
                Err(e) => {
                    self.err(e);
                    return None;
                }
            },
            "const" => self.declare_const(info),
            "state" => self.declare_state(info),
            "fn" => self.declare_fn(info, generics),
            "rule" => self.declare_rule(info),
            "task" => self.declare_task(info),
            "test" => self.declare_test(info),
            "law" => self.declare_law(info),
            "app" => self.declare_app(info),
            "event" => self.declare_event(info),
            "flow" => self.declare_flow(info),
            "note" => DeclRef::Note(self.declare_note(info)),
            "handler" if matches!(decl.tail, Tail::Body(_)) => DeclRef::Pretend(self.declare_pretend(info)),
            "handler" => match self.declare_handler(info, decl) {
                Ok(h) => DeclRef::Handler(h),
                Err(e) => {
                    self.err(e.in_decl(&format!("{}.{}", self.prog.module(m).name, decl.name.name)));
                    return None;
                }
            },
            "kind" => DeclRef::Kind(self.declare_kind(info)),
            _ => {
                self.err(crate::expand::unknown(decl));
                return None;
            }
        };
        let callee = match r {
            DeclRef::Fn(f) => Some(crate::expr::Callee::Fn(f)),
            DeclRef::Rule(x) => Some(crate::expr::Callee::Rule(x)),
            DeclRef::Type(t) if decl.params.is_some() => Some(crate::expr::Callee::Record(t)),
            _ => None,
        };
        if let Some(c) = callee {
            // What only takes room in a layout is no field of its record.
            let named = |p: &&ast::Param| kind != "layout" || !p.name.name.starts_with('_');
            let params: Vec<&ast::Param> = decl.params.iter().flatten().filter(named).collect();
            self.sigs.insert(c, params.iter().map(|p| (p.name.name.clone(), p.default.is_some())).collect());
            self.written.insert(c, params.iter().map(|p| p.span).collect());
        }
        Some(r)
    }

    pub(crate) fn decl_module(&self, d: DeclRef) -> ModuleId {
        self.prog.info(d).module
    }

    pub(super) fn qualified_name(&self, d: DeclRef) -> String {
        self.prog.qualified(self.prog.info(d))
    }

    /// Pass 6: types of fields, parameters, states, results and words, and defaults.
    pub(super) fn lower_signature(&mut self, d: DeclRef, decl: &ast::Decl) {
        let goes_on = match d {
            DeclRef::Type(t) => self.prog.layout_of(t).is_none(),
            DeclRef::State(_)
            | DeclRef::Const(_)
            | DeclRef::Fn(_)
            | DeclRef::Rule(_)
            | DeclRef::Test(_)
            | DeclRef::Law(_)
            | DeclRef::Event(_) => true,
            _ => false,
        };
        self.signs = goes_on.then(|| self.qualified_name(d));
        let r = self.generics_in(d, decl).and_then(|generics| {
            self.generics = generics;
            self.signature(d, decl)
        });
        self.generics.clear();
        self.signs = None;
        if let Err(e) = r {
            let name = self.qualified_name(d);
            self.err(e.in_decl(&name));
        }
    }

    fn signature(&mut self, d: DeclRef, decl: &ast::Decl) -> R<()> {
        let m = self.decl_module(d);
        match d {
            DeclRef::Type(t) => self.type_signature(t, m, decl),
            DeclRef::State(s) => self.state_signature(s, m, decl),
            DeclRef::Const(c) => self.const_signature(c, m, decl),
            DeclRef::Fn(f) => self.fn_signature(f, m, decl),
            DeclRef::Rule(r) => self.rule_signature(r, m, decl),
            DeclRef::Test(t) => self.test_signature(t, m, decl),
            DeclRef::Law(l) => self.law_signature(l, m, decl),
            DeclRef::App(a) => self.app_signature(a, m, decl),
            DeclRef::Note(n) => self.note_signature(n, m, decl),
            DeclRef::Handler(h) => self.handler_signature(h, m, decl),
            DeclRef::Pretend(h) => self.pretend_signature(h, m, decl),
            DeclRef::Event(e) => self.event_signature(e, m, decl),
            DeclRef::Flow(f) => self.flow_signature(f, m, decl),
            DeclRef::Kind(k) => self.kind_signature(k, m, decl),
            DeclRef::Device(_) => Err(no_kind(decl)),
        }
    }

    /// The end of pass 6 for a word: what gives it its meaning can be a function.
    pub(super) fn lower_meaning(&mut self, d: DeclRef, decl: &ast::Decl) {
        let m = self.decl_module(d);
        let r = match d {
            DeclRef::Note(n) => self.note_meaning(n, m, decl),
            DeclRef::Handler(h) => self.trigger_meanings(h, m, decl),
            _ => Ok(()),
        };
        if let Err(e) = r {
            let name = self.qualified_name(d);
            self.err(e.in_decl(&name));
        }
    }

    /// Pass 7: notes and bodies.
    pub(super) fn lower_decl_body(&mut self, d: DeclRef, decl: &ast::Decl) {
        let goes_on = matches!(
            d,
            DeclRef::Fn(_)
                | DeclRef::Rule(_)
                | DeclRef::Test(_)
                | DeclRef::Law(_)
                | DeclRef::Const(_)
                | DeclRef::State(_)
        );
        self.told = goes_on.then(Told::default);
        let r = self.generics_in(d, decl).and_then(|generics| {
            self.generics = generics;
            self.decl_body(d, decl)
        });
        self.generics.clear();
        if r.is_err() {
            self.unread.push(d);
        }
        let told = self.told.take().unwrap_or_default();
        let last = r.err().filter(|e| !told.is_known(&self.prog, e));
        let name = self.qualified_name(d);
        self.errors.extend(told.errors.into_iter().chain(last).map(|e| e.in_decl(&name)));
    }

    fn decl_body(&mut self, d: DeclRef, decl: &ast::Decl) -> R<()> {
        let m = self.decl_module(d);
        let notes = self.read_notes(d, &decl.kind.dotted(), decl);
        self.or(notes, None, || ())?;
        match d {
            DeclRef::Type(_) => Ok(()),
            DeclRef::State(s) => self.state_body(s, m, decl),
            DeclRef::Const(c) => self.const_body(c, m, decl),
            DeclRef::Fn(f) => self.fn_body(f, m, decl),
            DeclRef::Rule(r) => self.rule_body(r, m, decl),
            DeclRef::Test(t) => self.test_body(t, m, decl),
            DeclRef::Law(l) => self.law_body(l, m, decl),
            DeclRef::App(a) => self.app_target(a, decl),
            // What a kind stands for is lowered where it is used.
            DeclRef::Event(_) | DeclRef::Note(_) | DeclRef::Kind(_) => Ok(()),
            DeclRef::Handler(h) => self.handler_body(h, decl),
            DeclRef::Pretend(h) => self.pretend_body(h, m, decl),
            DeclRef::Flow(f) => self.flow_body(f, m, decl),
            DeclRef::Device(_) => Err(no_kind(decl)),
        }
    }
}

/// A kind of the language that is not built.
fn no_kind(decl: &ast::Decl) -> IrError {
    IrError::error("E-KIND-UNKNOWN", decl.kind.span, format!("no kind `{}`", decl.kind.dotted()))
}

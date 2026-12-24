//! Whether the arms of a `match` take every value, and each of them one ([`crate::exhaust`]). Asked at the end, when the
//! type of the value is known.

use super::{Body, at};
use crate::exhaust::{Column, Fault, faults};
use crate::solve::Solver;
use crate::ty::Type;
use crate::{Member, Typed};
use spec_lang_diag::Diag;
use spec_lang_ir::{Callee, DeclInfo, Expr, ExprKind, ModuleId, Pattern, Program, Ty, TyArg, TypeDef, UseItem, within};
use spec_lang_syntax::Span;
use std::borrow::Cow;

/// One `match`.
pub(super) struct Arms<'p> {
    /// The value, and the type that is written for it where one is.
    of: &'p Expr,
    written: Option<Cow<'p, Ty>>,
    arms: Vec<(&'p Pattern, Span)>,
    pub(super) decl: &'p DeclInfo,
    at: Option<String>,
    /// The locals around it.
    locals: Vec<&'p str>,
}

impl<'p> Body<'_, 'p> {
    /// To be asked, of a `match` whose value and patterns are of one type.
    pub(super) fn ask_arms(&mut self, of: &'p Expr, arms: Vec<(&'p Pattern, Span)>) {
        let at = (!self.at.is_empty()).then(|| at(&self.at));
        let written = self.declared(of);
        let locals = self.locals.iter().map(|l| l.name).collect();
        self.it.matches.push(Arms { of, written, arms, decl: self.decl, at, locals });
    }

    /// Whether `f` finds no mistake.
    pub(super) fn is_sound(&mut self, f: impl FnOnce(&mut Self)) -> bool {
        let told = self.it.errors.len();
        f(self);
        self.it.errors.len() == told
    }

    /// The type somebody wrote for the value of `e`: it has the ranges that the type of an expression leaves out.
    fn declared(&self, e: &'p Expr) -> Option<Cow<'p, Ty>> {
        let p = self.p;
        match &e.kind {
            ExprKind::Local(name) => {
                self.locals.iter().rev().find(|l| l.name == name.as_str())?.written.map(Cow::Borrowed)
            }
            ExprKind::State(s) => Some(Cow::Borrowed(&p.state(*s).ty)),
            ExprKind::Const(c) => p.constant(*c).ty.as_ref().map(Cow::Borrowed),
            ExprKind::Call { callee: Callee::Fn(f), .. } if p.func(*f).generics.is_empty() => {
                p.func(*f).result.as_ref().map(Cow::Borrowed)
            }
            ExprKind::Call { callee: Callee::Rule(r), .. } => p.rule(*r).result.as_ref().map(Cow::Borrowed),
            ExprKind::Prop { recv, .. } => {
                let Some(Member::Field { ty, index }) = self.it.typed.member(e) else { return None };
                let TypeDef::Record(fields) = &p.ty(*ty).def else { return None };
                let args: Vec<TyArg> = match self.declared(recv).map(|t| spec_lang_ir::open(p, t).0) {
                    Some(t) => {
                        if let Ty::Named(_, args) = &*t {
                            args.clone()
                        } else {
                            Vec::new()
                        }
                    }
                    None if p.ty(*ty).generics.is_empty() => Vec::new(),
                    None => return None,
                };
                Some(fields.get(*index as usize)?.ty.subst(&args))
            }
            ExprKind::Index { recv, .. } => within(&spec_lang_ir::open(p, self.declared(recv)?).0, Ty::item),
            ExprKind::Tuple(items) => {
                let one = |x: &'p Expr| Some(self.declared(x)?.into_owned());
                Some(Cow::Owned(Ty::Tuple(items.iter().map(one).collect::<Option<_>>()?)))
            }
            _ => None,
        }
    }
}

impl Arms<'_> {
    /// What is wrong with the arms, now that all is known. `is_told`: a mistake in the declaration was found before.
    pub(super) fn mistakes(&self, p: &Program, typed: &Typed, solver: &Solver, is_told: bool) -> Vec<Diag> {
        let Some(found) = typed.ty(self.of).map(|t| solver.known(t)) else { return Vec::new() };
        if found == Type::Never || found.any(&|t| matches!(t, Type::Error)) {
            return Vec::new();
        }
        let is_open = self.written.is_none() && found.any(&|t| matches!(t, Type::Var(_)));
        let column = self.written.clone().map_or(Column::Found(found), Column::Written);
        let patterns: Vec<&Pattern> = self.arms.iter().map(|(pattern, _)| *pattern).collect();
        let finish = |d: Diag| {
            let mut d = d.with_decl(p.qualified(self.decl));
            d.at.clone_from(&self.at);
            d
        };
        let is_name = |name: &str| self.locals.contains(&name) || is_module_name(p, self.decl.module, name);
        let faults = faults(p, column, &patterns, &is_name);
        // Which values there are hangs on the part of the type that nothing says.
        if is_open && faults.iter().any(|f| matches!(f, Fault::Missing(_) | Fault::MissingMore(_))) {
            let open = Diag::error("E-TYPE-AMBIG", self.of.span, "nothing here says the whole type of this")
                .with_note("write it where the value comes from: on the `let`, or as the type of the parameter");
            return if is_told { Vec::new() } else { vec![finish(open)] };
        }
        faults.into_iter().filter_map(|f| self.say(p, f)).map(finish).collect()
    }

    fn say(&self, p: &Program, fault: Fault) -> Option<Diag> {
        let dead =
            |i: usize| self.arms.get(i).map(|(_, span)| Diag::error("E-MATCH-DEAD", *span, "this arm never runs"));
        Some(match fault {
            Fault::Dead(i, by) => {
                let arm = |j: usize| p.snippet(self.arms.get(j)?.1).split("=>").next().map(str::trim);
                dead(i)?.with_note(match by.and_then(arm) {
                    Some(by) => format!("`{by}` before it takes all its values"),
                    None => "those before it take all its values".to_string(),
                })
            }
            Fault::Never(i) => dead(i)?.with_note("no value of the type is like that"),
            Fault::Missing(ref values) | Fault::MissingMore(ref values) => {
                let mut named: Vec<String> =
                    values.iter().filter(|v| v.shown != "_").map(|v| format!("`{}`", v.shown)).collect();
                if named.len() < values.len() {
                    named.push("the other values".into());
                }
                let more = if let Fault::MissingMore(_) = fault { " and more" } else { "" };
                let text = format!("no arm takes {}{more}", named.join(", "));
                let d = Diag::error("E-MATCH-MISSING", self.of.span, text);
                match self.arms.last() {
                    Some((_, last)) => {
                        let arms: String = values.iter().map(|v| format!(" {};", v.arm)).collect();
                        d.with_edit(Span { lo: last.hi, ..*last }, arms)
                    }
                    None => d,
                }
            }
            Fault::GivenUp => {
                let what = "nobody can say whether the arms of this `match` take every value: there are too many ways through them";
                Diag::error("E-MATCH-MISSING", self.of.span, what).with_note("ask one part of the value at a time")
            }
        })
    }
}

/// Whether `name` means something in module `m`: what it declares, or what one of its `use` items brings.
fn is_module_name(p: &Program, m: ModuleId, name: &str) -> bool {
    let module = p.module(m);
    module.decls.iter().any(|d| p.info(*d).name == name)
        || module.uses.iter().any(|u| match u {
            UseItem::Module { alias: used, .. }
            | UseItem::Decl { name: used, .. }
            | UseItem::Vocabulary { name: used, .. } => used == name,
        })
}

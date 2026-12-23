//! Rule sets: `type Change = tank.up | tank.down;`, and what stands in a `Trace[...]`.
//!
//! A set may name another, and a signature may name either before it is declared. So every set gets its rules here,
//! before any signature is read, and who asks for one that has none yet is told so: never an empty set.

use super::cx::{BodyKind, Cx, R};
use super::cycle::cycles;
use super::decl::{body_expr, flatten_bar};
use super::scope::Binding;
use super::{Entry, Lowerer};
use crate::error::IrError;
use crate::ids::*;
use crate::program::TypeDef;
use crate::ty::TraceSet;
use spec_lang_syntax::Span;
use spec_lang_syntax::ast;
use std::collections::{BTreeMap, BTreeSet};

/// What one alternative names.
#[derive(Clone, Copy)]
enum Member {
    Rule(RuleId),
    Set(TypeId, Span),
}

impl Lowerer {
    /// Give every declared set its rules, whatever the order of the declarations. A set that reaches itself is
    /// `E-DECL-CYCLE`.
    pub(super) fn resolve_rule_sets(&mut self, decls: &[Entry<'_>]) {
        let mut open: BTreeMap<TypeId, Vec<Member>> = BTreeMap::new();
        for Entry { d, decl, .. } in decls {
            let DeclRef::Type(t) = *d else { continue };
            let (TypeDef::Rules(_), Some(body)) = (&self.prog.ty(t).def, body_expr(decl)) else { continue };
            match self.members(self.decl_module(*d), body) {
                Ok(members) => {
                    open.insert(t, members);
                }
                Err(e) => {
                    let name = self.prog.qualified(self.prog.info(*d));
                    self.err(e.in_decl(&name));
                }
            }
        }
        if !self.errors.is_empty() {
            return;
        }
        while !open.is_empty() {
            let known: Vec<(TypeId, Vec<RuleId>)> =
                open.iter().filter_map(|(t, members)| Some((*t, self.rules_of(members).ok()?))).collect();
            if known.is_empty() {
                let needs = |d: DeclRef| {
                    let members = if let DeclRef::Type(t) = d { open.get(&t) } else { None };
                    let sets = members.into_iter().flatten().filter_map(|m| match m {
                        Member::Set(t, _) => Some(DeclRef::Type(*t)),
                        Member::Rule(_) => None,
                    });
                    sets.collect()
                };
                let note = "a rule set is the rules it names, and this one names itself";
                let found = cycles(open.keys().map(|t| DeclRef::Type(*t)), needs);
                self.errors.extend(found.into_iter().map(|c| c.error(&self.prog, note)));
                return;
            }
            for (t, rules) in known {
                open.remove(&t);
                self.prog.types[t.index()].def = TypeDef::Rules(TraceSet { rules: rules.clone(), writers: Vec::new() });
                self.rule_sets.insert(t, rules);
            }
        }
    }

    /// `a | b.c | Change`: rules, and those of the sets it names; each rule once, where it is first named.
    pub(super) fn rule_set(&self, m: ModuleId, e: &ast::Expr) -> R<Vec<RuleId>> {
        self.rules_of(&self.members(m, e)?)
    }

    fn rules_of(&self, members: &[Member]) -> R<Vec<RuleId>> {
        let mut out = Vec::new();
        for member in members {
            match member {
                Member::Rule(r) => out.push(*r),
                Member::Set(t, span) => match self.rule_sets.get(t) {
                    Some(rules) => out.extend(rules),
                    None => {
                        let name = &self.prog.ty(*t).info.name;
                        let bug =
                            format!("the rules of `{name}` are read before they are known, a bug of the toolchain");
                        return Err(IrError::error("E-LOAD", *span, bug));
                    }
                },
            }
        }
        let mut seen = BTreeSet::new();
        out.retain(|r| seen.insert(*r));
        Ok(out)
    }

    fn members(&self, m: ModuleId, e: &ast::Expr) -> R<Vec<Member>> {
        let cx = Cx::new(m, BodyKind::Value);
        let mut alts = Vec::new();
        flatten_bar(e, &mut alts);
        let one = |a: &ast::Expr| match self.binding_of(&cx, a) {
            Some(Ok(Binding::Decl(DeclRef::Rule(r)))) => Ok(Member::Rule(r)),
            Some(Ok(Binding::Decl(DeclRef::Type(t)))) => match &self.prog.ty(t).def {
                TypeDef::Rules(_) => Ok(Member::Set(t, a.span)),
                _ => {
                    Err(IrError::error("E-NAME-KIND", a.span, "a trace names rules or rule sets, not a type of values"))
                }
            },
            Some(Ok(_)) => Err(IrError::error("E-NAME-KIND", a.span, "not a rule")),
            Some(Err(d)) => Err(d),
            None => match a.as_name() {
                Some(n) => Err(self.unknown_name(&cx, n, a.span)),
                None => Err(IrError::unsupported(a.span, "this member of a rule set")),
            },
        };
        alts.into_iter().map(one).collect()
    }
}

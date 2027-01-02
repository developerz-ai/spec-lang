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

/// What stands between the bars: rules and sets of them, and states, which only a trace takes.
struct Members {
    rules: Vec<Member>,
    states: Vec<(StateId, Span)>,
}

impl Lowerer {
    /// Give every declared set its rules, whatever the order of the declarations. A set that reaches itself is
    /// `E-DECL-CYCLE`.
    pub(super) fn resolve_rule_sets(&mut self, decls: &[Entry<'_>]) {
        let mut open: BTreeMap<TypeId, Vec<Member>> = BTreeMap::new();
        for Entry { d, decl, .. } in decls {
            let DeclRef::Type(t) = *d else { continue };
            let (TypeDef::Rules(_), Some(body)) = (&self.prog.ty(t).def, body_expr(decl)) else { continue };
            let read = self.members(self.decl_module(*d), body).and_then(|x| match x.states.first() {
                Some((s, at)) => {
                    let name = &self.prog.state(*s).info.name;
                    Err(IrError::error("E-NAME-KIND", *at, format!("`{name}` is a state, and this is a set of rules"))
                        .with_note(format!("name the rules that write it, or trace it: `t: Trace[{name}]`")))
                }
                None => Ok(x.rules),
            });
            match read {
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

    /// `Trace[a | b.c | Change | lines]`: rules, and those of the sets it names; each rule once, where it is first named.
    /// The rules that write a state are found when every body is read ([`Lowerer::find_writers`]).
    pub(super) fn trace_set(&self, m: ModuleId, e: &ast::Expr, args: &[ast::Arg]) -> R<TraceSet> {
        let [arg] = args else {
            let d = IrError::error("E-TYPE-ARITY", e.span, "`Trace[...]` takes one rule set: `Trace[a | b]`");
            let ([first, .., last], true) = (args, args.iter().all(|a| a.name.is_none())) else { return Err(d) };
            let names: Vec<&str> = args.iter().map(|a| self.prog.snippet(a.value.span)).collect();
            return Err(d.with_edit(first.value.span.to(last.value.span), names.join(" | ")));
        };
        let Members { rules, states } = self.members(m, &arg.value)?;
        Ok(TraceSet { writers: states.into_iter().map(|(s, _)| s).collect(), rules: self.rules_of(&rules)? })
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

    fn members(&self, m: ModuleId, e: &ast::Expr) -> R<Members> {
        let cx = Cx::new(m, BodyKind::Value);
        let mut alts = Vec::new();
        flatten_bar(e, &mut alts);
        let state = |b| match self.scopes.as_value(b) {
            Binding::Decl(DeclRef::State(s)) => Some(s),
            _ => None,
        };
        let mut out = Members { rules: Vec::new(), states: Vec::new() };
        for a in alts {
            let bound = match self.binding_of(&cx, a) {
                Some(bound) => bound?,
                None => {
                    return Err(match a.as_name() {
                        Some(n) => self.unknown_name(&cx, n, a.span),
                        None if let Some(d) = self.own_module(&cx, a.span) => d,
                        None => IrError::error(
                            "E-TYPE-MISMATCH",
                            a.span,
                            "between the `|` of a set of rules stand their names",
                        )
                        .with_expected("a rule or a set of rules", self.prog.snippet(a.span)),
                    });
                }
            };
            match bound {
                Binding::Decl(DeclRef::Rule(r)) => out.rules.push(Member::Rule(r)),
                Binding::Decl(DeclRef::Type(t)) if matches!(self.prog.ty(t).def, TypeDef::Rules(_)) => {
                    out.rules.push(Member::Set(t, a.span));
                }
                // A state, or `Trace[Seat]`, the name of a use that is a type and a state.
                bound => match (state(bound), bound) {
                    (Some(s), _) => out.states.push((s, a.span)),
                    (None, Binding::Decl(DeclRef::Type(_))) => {
                        let what = "a trace names rules, rule sets or states, not a type of values";
                        return Err(IrError::error("E-NAME-KIND", a.span, what));
                    }
                    (None, _) => return Err(IrError::error("E-NAME-KIND", a.span, "neither a rule nor a state")),
                },
            }
        }
        Ok(out)
    }
}

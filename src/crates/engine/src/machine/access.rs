//! `@access`: who may call (`docs/idea/27-authorization.md`).

use crate::error::Halted;
use crate::eval::Env;
use crate::interp::Interp;
use crate::machine::RefusedBy;
use crate::value::Failure;
use spec_lang_diag::Diag;
use spec_lang_ir::{DeclRef, Guard, RuleId, laws};
use spec_lang_syntax::Span;
use std::collections::BTreeSet;

impl Interp<'_> {
    /// Every clause holds of the caller, before anything else of the call is looked at.
    pub(crate) fn access(&mut self, env: &mut Env, of: DeclRef, clauses: &[Guard]) -> Halted<()> {
        clauses.iter().try_for_each(|c| {
            let mark = env.mark();
            let asked = self.clause(env, of, "access", c);
            env.truncate(mark);
            asked
        })
    }

    /// `d`, which says that a step gave `f`, with what refused it: an error alone, `NotFound` above all, does not.
    pub fn why_refused(&self, d: Diag, f: &Failure) -> Diag {
        let Some(last) = self.machine.refusal.as_ref().filter(|r| std::ptr::eq(&*r.failure, f)) else { return d };
        let rule = self.prog.qualified(self.prog.info(last.of));
        let d = d.with_note(match last.by {
            RefusedBy::Clause { note, at } => {
                let why = last.failed.as_ref().map_or(String::new(), |f| {
                    format!(": its condition fails with `{}`, which refuses as `false` does", f.name)
                });
                format!("`{rule}` refused it: `@{note}({})` does not hold{why}", self.source(at))
            }
            RefusedBy::Edge { flow, edge } => {
                let flow = self.prog.flow(flow);
                let who = flow.edges.get(edge as usize).and_then(|e| e.by);
                let who = who.map_or("?", |s| self.prog.func(s.f).info.name.as_str());
                format!("`{rule}` refused it: `by: {who}` of an `@edge` of `{}` does not hold", flow.info.name)
            }
            RefusedBy::Move { flow, from, to } => {
                let flow = self.prog.flow(flow);
                let [from, to] = [from, to].map(|tag| self.prog.flow_variant(flow, tag).unwrap_or("?"));
                format!("`{}` has no `@edge({from} -> {to}, via: ..)` for `{rule}`", flow.info.name)
            }
            RefusedBy::Row { state, op } => {
                let state = &self.prog.state(state).info.name;
                format!(
                    "`{rule}` refused it: the `@access` of `{state}` does not let the caller {} this row",
                    op.as_str()
                )
            }
        });
        match (last.of, last.by) {
            (DeclRef::Rule(r), RefusedBy::Clause { at, .. }) => {
                self.lets_in(r, at).into_iter().fold(d, |d, how| d.with_note(how))
            }
            _ => d,
        }
    }

    /// What of the world the `@guard` at `at` of `r` asks, and who changes it: a step that was meant to be let in has a
    /// call of one of them before it.
    fn lets_in(&self, r: RuleId, at: Span) -> Vec<String> {
        const LONG: usize = 40;
        let Some(guard) = self.prog.rule(r).guards.iter().find(|g| g.span == at) else { return Vec::new() };
        let mut out = Vec::new();
        for s in laws::asked(self.prog, &guard.cond) {
            let info = &self.prog.state(s).info;
            let writes = laws::writers(self.prog, &BTreeSet::from([s])).into_iter().filter(|w| *w != r);
            let writes: Vec<String> =
                writes.map(|w| format!("`{}`", self.prog.qualified(&self.prog.rule(w).info))).collect();
            let value = self.world.states.get(s.index()).map(|v| self.told(info.name_span, v));
            let value = value.filter(|v| v.chars().count() <= LONG).map(|v| format!("`{}` is `{v}` here", info.name));
            let by = match &writes[..] {
                [] => None,
                [one] => Some(format!("{one} writes it")),
                many => Some(format!("{} write it", many.join(", "))),
            };
            out.extend(match (value, by) {
                (Some(value), Some(by)) => Some(format!("{value}, and {by}")),
                (Some(value), None) => Some(value),
                (None, Some(by)) => Some(format!("it asks `{}`, and {by}", info.name)),
                (None, None) => None,
            });
        }
        out
    }
}

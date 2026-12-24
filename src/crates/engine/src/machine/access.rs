//! `@access`: who may call (`docs/idea/27-authorization.md`).

use crate::error::Halted;
use crate::eval::Env;
use crate::interp::Interp;
use crate::machine::RefusedBy;
use crate::value::Failure;
use spec_lang_diag::Diag;
use spec_lang_ir::{DeclRef, Guard};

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
        d.with_note(match last.by {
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
        })
    }
}

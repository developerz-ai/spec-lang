//! Calling a rule: atomic, with its guards before its body.

use super::Interp;
use crate::error::{Halt, Halted};
use crate::eval::Env;
use crate::machine::{Frame, Refusal, RefusedBy};
use crate::value::{Event, Value};
use spec_lang_diag::Diag;
use spec_lang_ir::*;

impl Interp<'_> {
    /// Call a rule: all its writes or none. A failure restores the world and
    /// every handler's pretend state (the lines it sent) as they were at this
    /// call, so a caller that handles the failure goes on without them; a
    /// success inside a rule joins the caller, whose own failure undoes both.
    /// Who calls from outside a rule commits ([`Self::rule_called`]).
    pub fn call_rule(&mut self, r: RuleId, targs: &[TyArg], args: Vec<Option<Value>>) -> Halted<Value> {
        let (world, handlers) = (self.world.clone(), self.handlers.clone());
        let asked = std::mem::take(&mut self.machine.asked);
        let frame = self.machine.frame.clone();
        // What a rule inside a rule writes is its own: it is the one a flow lets move.
        if let Frame::Rule(_) = frame {
            self.machine.frame = Frame::Rule(r);
        }
        let caller = self.machine.caller.clone();
        if let Some(within) = &mut self.machine.within {
            within.depth += 1;
        }
        let result = self.rule_body(r, targs, args);
        if let Some(within) = &mut self.machine.within {
            within.depth -= 1;
        }
        (self.machine.asked, self.machine.frame, self.machine.caller) = (asked, frame, caller);
        if result.is_err() {
            self.world = world;
            self.handlers = handlers;
        }
        result
    }

    /// The parts of a call in the order of [`RuleDecl`]: the first that does not hold ends it.
    fn rule_body(&mut self, r: RuleId, targs: &[TyArg], args: Vec<Option<Value>>) -> Halted<Value> {
        let d = self.prog.rule(r);
        let mut env = self.bind_in(Env::of(targs), &d.info, &d.params, args)?;
        self.made(DeclRef::Rule(r), &env);
        if let Some(within) = self.machine.within.as_mut().filter(|within| within.depth == 2) {
            within.calls.push(Event::call(r, env.values()));
        }
        let is_from_outside = self.machine.bound.is_none();
        self.machine.bound.get_or_insert_with(|| env.values());
        self.called_by(&env);
        self.access(&mut env, DeclRef::Rule(r), &d.access)?;
        let keyed = self.keyed(&mut env, r, d)?;
        if let Some(reply) = keyed.as_ref().map_or(Ok(None), |call| self.replay(call))? {
            // Done once, so this call changes no place.
            self.machine.left.clear();
            return Ok(reply);
        }
        self.entry_moves(&mut env, r, &d.entry_moves)?;
        let owed = self.check_pre(&mut env, &d.info, &d.pre);
        // One that a condition breaks on its way is the condition's mistake.
        let is_own = |e: &Diag| {
            d.pre.iter().any(|c| e.span == Some(c.span)) && e.decl.as_ref() == Some(&self.prog.qualified(&d.info))
        };
        self.machine.unowed =
            is_from_outside && matches!(&owed, Err(Halt::Fatal(e)) if e.code == "E-CLAIM-PRE" && is_own(e));
        owed?;
        d.guards.iter().try_for_each(|g| self.clause(&mut env, DeclRef::Rule(r), "guard", g))?;
        self.save_old(&mut env, &d.info, &d.post)?;
        let v = self.named_body(&mut env, d)?;
        self.check_result(&env, &d.info, &d.result, &v)?;
        self.check_post(&mut env, &d.info, &d.post, &v)?;
        if let Some(call) = keyed {
            self.keep_reply(call, &v);
        }
        let lent = d.params.iter().filter(|x| x.mode == Mode::Mut);
        self.machine.left = lent.filter_map(|x| env.get(x.name).cloned()).collect();
        Ok(v)
    }

    /// The call under way has these parameters. One that does not say who calls does what it does for whoever called.
    pub(crate) fn called_by(&mut self, env: &Env) {
        if let Some(by) = self.caller.and_then(|by| env.get(by)) {
            self.machine.caller = Some(by.clone());
        }
    }

    /// A clause of `@guard` or `@access`, as `note` says: a condition that is false, or fails, refuses the call with the
    /// error the clause names. The caller learns that name; the clause is for whoever reads the report of a test.
    pub(crate) fn clause(&mut self, env: &mut Env, of: DeclRef, note: &'static str, g: &Guard) -> Halted<()> {
        let holds = self.eval_often(env, &g.cond);
        // A condition that fails refuses as one that is false.
        let answer = holds.as_ref().unwrap_or(&Value::Bool(false));
        self.went(g.cond.span, answer);
        self.decides(note, g.cond.span, answer);
        match holds {
            Ok(Value::Bool(true)) => Ok(()),
            Ok(Value::Bool(false)) | Err(Halt::Fail(_)) => {
                let failure = self.failure(env, &g.error)?;
                let by = RefusedBy::Clause { note, at: g.span };
                let failed = holds.err().and_then(|h| if let Halt::Fail(f) = h { Some(f) } else { None });
                self.machine.refusal = Some(Refusal { failure: failure.clone(), of, by, failed });
                Err(Halt::Fail(failure))
            }
            Ok(other) => Err(Diag::error("E-TYPE-MISMATCH", g.cond.span, "the condition of a clause is a Bool")
                .with_decl(self.prog.qualified(self.prog.info(of)))
                .with_expected("Bool", crate::display::show(self.prog, &other))
                .into()),
            Err(h) => Err(h),
        }
    }
}

//! Calling a rule: atomic, with its guards before its body.

use super::{Interp, Outcome};
use crate::error::{Halt, Halted};
use crate::eval::Env;
use crate::value::Value;
use spec_lang_diag::Diag;
use spec_lang_ir::*;

impl Interp<'_> {
    /// Call a rule: all its writes or none. A failure restores the world and
    /// every handler's pretend state (the lines it sent) as they were at this
    /// call, so a caller that handles the failure goes on without them; a
    /// success inside a rule joins the caller, whose own failure undoes both.
    pub fn call_rule(&mut self, r: RuleId, args: Vec<Option<Value>>) -> Halted<Value> {
        let (world, handlers) = (self.world.clone(), self.handlers.clone());
        let result = self.rule_body(r, args);
        if result.is_err() {
            self.world = world;
            self.handlers = handlers;
        }
        result
    }

    /// [`Self::call_rule`] from outside, with every argument given.
    pub fn step(&mut self, r: RuleId, args: Vec<Value>) -> Halted<Outcome> {
        match self.call_rule(r, args.into_iter().map(Some).collect()) {
            Ok(v) => Ok(Outcome::Ok(v)),
            Err(Halt::Fail(f)) => Ok(Outcome::Refused(f)),
            Err(h) => Err(h),
        }
    }

    /// The parts of a call in the order of [`RuleDecl`]: the first that does not hold ends it.
    fn rule_body(&mut self, r: RuleId, args: Vec<Option<Value>>) -> Halted<Value> {
        let d = self.prog.rule(r);
        let mut env = self.bind(&d.info, &d.params, args)?;
        self.access(&mut env, &d.access)?;
        if let Some(reply) = self.replay(&mut env, d)? {
            return Ok(reply);
        }
        self.entry_moves(&mut env, &d.entry_moves)?;
        self.check_pre(&mut env, &d.info, &d.pre)?;
        d.guards.iter().try_for_each(|g| self.guard(&mut env, &d.info, g))?;
        self.save_old(&mut env, &d.post)?;
        let v = match d.kind {
            RuleKind::Rule => self.body(&mut env, &d.info, &d.body)?,
            RuleKind::Task => self.run_task(&mut env, d)?,
        };
        self.check_result(&env, &d.info, &d.result, &v)?;
        self.check_post(&mut env, &d.info, &d.post, &v)?;
        self.keep_reply(&mut env, d, &v)?;
        Ok(v)
    }

    /// A condition that is false, or fails, refuses the call with the error its clause names.
    fn guard(&mut self, env: &mut Env, decl: &DeclInfo, g: &Guard) -> Halted<()> {
        let holds = self.eval(env, &g.cond);
        // A condition that fails refuses as one that is false.
        self.went(g.cond.span, holds.as_ref().unwrap_or(&Value::Bool(false)));
        match holds {
            Ok(Value::Bool(true)) => Ok(()),
            Ok(Value::Bool(false)) | Err(Halt::Fail(_)) => Err(Halt::Fail(self.failure(env, &g.error)?)),
            Ok(other) => Err(Diag::error("E-TYPE-MISMATCH", g.cond.span, "a guard condition is a Bool")
                .with_decl(self.prog.qualified(decl))
                .with_expected("Bool", crate::display::show(self.prog, &other))
                .into()),
            Err(h) => Err(h),
        }
    }
}

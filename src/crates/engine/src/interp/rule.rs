//! Calling a rule: atomic, with its guards before its body.

use super::{Interp, Outcome};
use crate::error::{Halt, Halted};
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

    fn rule_body(&mut self, r: RuleId, args: Vec<Option<Value>>) -> Halted<Value> {
        let d = self.prog.rule(r);
        let mut env = self.bind(&d.info, &d.params, args)?;
        for g in &d.guards {
            match self.eval(&mut env, &g.cond) {
                Ok(Value::Bool(true)) => {}
                Ok(Value::Bool(false)) | Err(Halt::Fail(_)) => return Err(Halt::fail(&g.error)),
                Ok(other) => {
                    return Err(Diag::error("E-TYPE-MISMATCH", g.cond.span, "a guard condition is a Bool")
                        .with_decl(self.prog.qualified(&d.info))
                        .with_expected("Bool", crate::display::show(self.prog, &other))
                        .into());
                }
                Err(h) => return Err(h),
            }
        }
        if let Some(f) = &d.foreign {
            return Err(Halt::foreign(&self.prog.qualified(&d.info), f));
        }
        let v = self.eval(&mut env, &d.body)?;
        self.check_result(&d.info, &d.result, &v)?;
        Ok(v)
    }
}

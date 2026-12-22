//! The effects of a library's handler, run by its pretend.

use super::Interp;
use crate::error::Halted;
use crate::eval::Env;
use crate::value::Value;
use spec_lang_diag::Diag;
use spec_lang_ir::*;

impl Interp<'_> {
    /// Run an operation of a library handler with its pretend: bind the
    /// pretend's state and the arguments, run the arm, keep the new state.
    pub(crate) fn run_effect(&mut self, e: Effect, args: Vec<Value>, span: spec_lang_syntax::Span) -> Halted<Value> {
        let prog = self.prog;
        let h = prog.handler(e.handler);
        let name = prog.effect_name(e);
        let (Some(pretend), Some(op)) = (prog.pretend_of(e.handler), prog.effect_op(e)) else {
            let library = prog.declared_by(&h.info);
            return Err(Diag::error(
                "E-UNSUPPORTED",
                span,
                format!("`{name}`: library `{library}` has no pretend for handler `{}`", h.info.name),
            )
            .into());
        };
        let Some(Some(arm)) = pretend.arms.get(e.op as usize) else {
            return Err(Diag::error("E-UNSUPPORTED", span, format!("`{name}`: its pretend has no arm")).into());
        };
        for (p, a) in op.params.iter().flatten().zip(&args) {
            if let Some(reason) = self.conform(a, &p.ty)? {
                return Err(Diag::error("E-CLAIM", span, format!("argument `{}` of `{name}`: {reason}", p.name)).into());
            }
        }
        let mut env = Env::default();
        let state = self.handlers.get(e.handler.index()).cloned().unwrap_or_default();
        for (p, v) in pretend.state.iter().zip(state) {
            env.push(&p.name, v);
        }
        for (n, v) in arm.params.iter().zip(args) {
            env.push(n, v);
        }
        let v = self.eval(&mut env, &arm.body)?;
        let state: Vec<Value> = pretend.state.iter().filter_map(|p| env.get(&p.name).cloned()).collect();
        if let Some(slot) = self.handlers.get_mut(e.handler.index()) {
            *slot = state;
        }
        Ok(v)
    }
}

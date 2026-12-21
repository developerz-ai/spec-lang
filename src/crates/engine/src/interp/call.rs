//! Calling a `fn`: arguments bound and checked, the body, the result checked.

use super::Interp;
use crate::error::{Halt, Halted};
use crate::eval::Env;
use crate::value::Value;
use spec_lang_diag::Diag;
use spec_lang_ir::*;

impl Interp<'_> {
    /// Bind `args` to `params` as a call does: an absent one takes its
    /// default, with the earlier parameters in scope; then each is checked
    /// against its type, claims included.
    pub fn bind(&mut self, decl: &DeclInfo, params: &[Param], args: Vec<Option<Value>>) -> Halted<Env> {
        let mut env = Env::default();
        let mut vals = Vec::new();
        for (p, a) in params.iter().zip(args) {
            let v = match (a, &p.default) {
                (Some(v), _) => v,
                (None, Some(d)) => self.eval(&mut env, d)?,
                (None, None) => {
                    return Err(Diag::error("E-TYPE-ARITY", p.span, format!("missing argument `{}`", p.name)).into());
                }
            };
            env.push(&p.name, v.clone());
            vals.push(v);
        }
        for (p, a) in params.iter().zip(&vals) {
            if let Some(reason) = self.conform(a, &p.ty)? {
                return Err(Diag::error(
                    "E-CLAIM",
                    p.span,
                    format!("argument `{}` is not a {}: {reason}", p.name, crate::display::show_ty(self.prog, &p.ty)),
                )
                .with_decl(self.prog.qualified(decl))
                .with_expected(crate::display::show_ty(self.prog, &p.ty), crate::display::show(self.prog, a))
                .into());
            }
        }
        Ok(env)
    }

    /// Whether `v` is of the declared result type, claims included.
    pub fn check_result(&mut self, decl: &DeclInfo, result: &Option<Ty>, v: &Value) -> Halted<()> {
        if let Some(ty) = result
            && let Some(reason) = self.conform(v, ty)?
        {
            return Err(Diag::error(
                "E-CLAIM",
                decl.name_span,
                format!("the result is not a {}: {reason}", crate::display::show_ty(self.prog, ty)),
            )
            .with_decl(self.prog.qualified(decl))
            .with_expected(crate::display::show_ty(self.prog, ty), crate::display::show(self.prog, v))
            .into());
        }
        Ok(())
    }

    /// Call a `fn`. Arguments and result are checked against their types,
    /// claims included.
    pub fn call_fn(&mut self, f: FnId, args: Vec<Option<Value>>) -> Halted<Value> {
        let d = self.prog.func(f);
        let mut env = self.bind(&d.info, &d.params, args)?;
        if let Some(f) = &d.foreign {
            return Err(Halt::foreign(&self.prog.qualified(&d.info), f));
        }
        let v = self.eval(&mut env, &d.body)?;
        self.check_result(&d.info, &d.result, &v)?;
        Ok(v)
    }
}

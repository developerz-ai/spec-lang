//! Calling a `fn`: arguments bound and checked, the body, the result checked. What a rule's call shares with it.

use super::Interp;
use crate::error::{Halt, Halted};
use crate::eval::Env;
use crate::value::{Failure, Value};
use spec_lang_diag::Diag;
use spec_lang_ir::*;
use std::rc::Rc;

impl<'p> Interp<'p> {
    /// Bind `args` to `params` as a call does: an absent one takes its
    /// default, with the earlier parameters in scope; then each is checked
    /// against its type, claims included.
    pub fn bind(&mut self, decl: &DeclInfo, params: &[Param], args: Vec<Option<Value>>) -> Halted<Env> {
        self.bind_in(Env::default(), decl, params, args)
    }

    /// [`Self::bind`] in the locals of a body whose type arguments are known.
    pub(super) fn bind_in(
        &mut self,
        mut env: Env,
        decl: &DeclInfo,
        params: &[Param],
        args: Vec<Option<Value>>,
    ) -> Halted<Env> {
        let before = env.mark();
        env.reserve(params.len());
        for (p, a) in params.iter().zip(args) {
            let v = match (a, &p.default) {
                (Some(v), _) => v,
                (None, Some(d)) => {
                    let mark = env.mark();
                    let v = self.eval(&mut env, d);
                    env.truncate(mark);
                    v?
                }
                (None, None) => {
                    return Err(Diag::error("E-TYPE-ARITY", p.span, format!("missing argument `{}`", p.name)).into());
                }
            };
            env.push(p.name, v);
        }
        self.check_bound(&env, before, decl, params)?;
        Ok(env)
    }

    /// Whether each argument is of the type of its parameter, claims included. The first was bound when there were
    /// `before` locals.
    fn check_bound(&mut self, env: &Env, before: usize, decl: &DeclInfo, params: &[Param]) -> Halted<()> {
        for (i, p) in params.iter().enumerate() {
            let Some(a) = env.nth(before + i) else { break };
            let ty = env.ty(&p.ty);
            if self.is_plainly(a, &ty) {
                continue;
            }
            if let Some(reason) = self.conform(a, &ty, self.labels.at(p.span))? {
                return Err(Diag::error(
                    "E-CLAIM",
                    p.span,
                    format!("argument `{}` is not a {}: {reason}", p.name, crate::display::show_ty(self.prog, &ty)),
                )
                .with_decl(self.prog.qualified(decl))
                .with_expected(crate::display::show_ty(self.prog, &ty), self.told(p.span, a))
                .into());
            }
        }
        Ok(())
    }

    /// Whether `v` is of the declared result type, claims included.
    pub fn check_result(&mut self, env: &Env, decl: &DeclInfo, result: &Option<Ty>, v: &Value) -> Halted<()> {
        let Some(ty) = result.as_ref().map(|t| env.ty(t)) else { return Ok(()) };
        if self.is_plainly(v, &ty) {
            return Ok(());
        }
        if let Some(reason) = self.conform(v, &ty, self.labels.at(decl.name_span))? {
            return Err(Diag::error(
                "E-CLAIM",
                decl.name_span,
                format!("the result is not a {}: {reason}", crate::display::show_ty(self.prog, &ty)),
            )
            .with_decl(self.prog.qualified(decl))
            .with_expected(crate::display::show_ty(self.prog, &ty), self.told(decl.name_span, v))
            .into());
        }
        Ok(())
    }

    /// Call a `fn`. Arguments and result are checked against their types,
    /// claims included.
    pub fn call_fn(&mut self, f: FnId, targs: &[TyArg], args: Vec<Option<Value>>) -> Halted<Value> {
        let d = self.prog.func(f);
        let env = self.bind_in(Env::of(targs), &d.info, &d.params, args)?;
        self.run_fn(f, env)
    }

    /// What a refusal says to whoever is refused, `ticket 2 is not paid`: the sentence of its error, made of the data. None
    /// for an error without one or with an empty one, and where the sentence itself stops: the call was refused for a
    /// reason of its own, and that is told.
    pub fn sentence(&self, refused: &Failure) -> Option<Rc<str>> {
        let told = self.prog.sentence(refused.ty?)?;
        // A step of a test may name the error alone.
        if refused.data.len() != self.prog.func(told).params.len() {
            return None;
        }
        let data = refused.data.iter().cloned().map(Some).collect();
        match self.aside().call_fn(told, &[], data) {
            Ok(Value::Text(t)) if !t.is_empty() => Some(t),
            _ => None,
        }
    }

    /// The same where `env` has the arguments and nothing else, and nobody has looked at them yet.
    pub(super) fn call_anew(&mut self, f: FnId, env: Env) -> Halted<Value> {
        let d = self.prog.func(f);
        self.check_bound(&env, 0, &d.info, &d.params)?;
        self.run_fn(f, env)
    }

    fn run_fn(&mut self, f: FnId, mut env: Env) -> Halted<Value> {
        let d = self.prog.func(f);
        self.made(DeclRef::Fn(f), &env);
        let gave = if d.access.is_empty() {
            self.answer(&mut env, f)
        } else {
            // Whose the rows are is asked before the body, which counts itself.
            self.nest(d.access.first().map(|g| g.span), |it| it.query(&mut env, f, |it, env| it.answer(env, f)))
        };
        self.rooms.push(env.into_room());
        gave
    }

    /// The call of `f` whose arguments are `env`, for whoever may ask.
    fn answer(&mut self, env: &mut Env, f: FnId) -> Halted<Value> {
        let d = self.prog.func(f);
        self.check_pre(env, &d.info, &d.pre)?;
        self.cached(env, (f, d), |it, env| {
            it.save_old(env, &d.info, &d.post)?;
            let v = it.body(env, &d.info, &d.params, &d.body)?;
            it.check_result(env, &d.info, &d.result, &v)?;
            it.check_post(env, &d.info, &d.post, &v)?;
            Ok(v)
        })
    }

    /// A call has its arguments, and nothing of it has run.
    pub(crate) fn made(&self, to: DeclRef, env: &Env) {
        if let Some(watch) = &self.watch {
            watch.called(to, || env.values(), &self.world, &self.machine.installed);
        }
    }

    /// What the body of `decl` gives, in whichever form it is written.
    pub(crate) fn body(&mut self, env: &mut Env, decl: &DeclInfo, params: &[Param], body: &Body) -> Halted<Value> {
        self.went(decl.name_span, &Value::Bool(true));
        self.enters(decl, params, env);
        let gave = self.run_body(env, decl, body);
        self.leaves(decl, &gave);
        gave
    }

    fn run_body(&mut self, env: &mut Env, decl: &DeclInfo, body: &Body) -> Halted<Value> {
        match body {
            Body::Define(e) | Body::Machine(e) => self.eval(env, e),
            Body::Declared => Err(Halt::hole(&decl.name, decl.span)),
            Body::Foreign(f) => Err(Halt::foreign(&self.prog.qualified(decl), f)),
            Body::Native(Native::Engine(op)) => self.native(*op, env.values(), decl.span),
            Body::Native(op) => {
                Err(Halt::unsupported(decl.span, format!("`foreign {} \"{}\"`", op.stage(), op.symbol())))
            }
        }
    }
}

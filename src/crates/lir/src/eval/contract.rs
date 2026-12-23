//! `@pre`, `@post` and `old(..)`: what a call owes, and what it promises.

use super::machine::{Env, Halt, Halted, Machine};
use super::show::said;
use super::value::Value;
use crate::node::Expr;
use crate::program::{Contract, Info, Param, set_of};
use spec_lang_diag::Diag;

impl<'l> Machine<'l> {
    /// Before the guards of a rule and the body of a `fn`.
    pub(super) fn owes(
        &mut self,
        env: &mut Env<'l>,
        decl: &Info,
        params: &[Param],
        pre: &'l [Contract],
    ) -> Halted<'l, ()> {
        pre.iter().try_for_each(|c| self.kept(env, decl, params, c, None))
    }

    /// Behind the guards and before the body: each `old(..)` of `@post` becomes a local.
    pub(super) fn before(&mut self, env: &mut Env<'l>, decl: &Info, olds: &'l [(String, Expr)]) -> Halted<'l, ()> {
        for (name, before) in olds {
            let v = self.eval(env, before).map_err(|h| match h {
                Halt::Fail(f) => {
                    let what = format!("`old(..)` fails {} before the body", f.name);
                    let d = Diag::error("E-CLAIM-POST", before.span, what).with_decl(decl.qualified.clone());
                    d.with_note("it is read before every call, also where the condition does not come to it").into()
                }
                h => h,
            })?;
            env.push(name, v);
        }
        Ok(())
    }

    /// Of what the body gave.
    pub(super) fn promised(
        &mut self,
        env: &mut Env<'l>,
        decl: &Info,
        params: &[Param],
        post: &'l [Contract],
        result: &Value<'l>,
    ) -> Halted<'l, ()> {
        if post.is_empty() {
            return Ok(());
        }
        let mark = env.mark();
        env.push("result", result.clone());
        let kept = post.iter().try_for_each(|c| self.kept(env, decl, params, c, Some(result)));
        env.truncate(mark);
        kept
    }

    /// Whether a condition holds. One that fails has no answer, which is a no; no `else` handles it.
    fn kept(
        &mut self,
        env: &mut Env<'l>,
        decl: &Info,
        params: &[Param],
        c: &'l Contract,
        result: Option<&Value<'l>>,
    ) -> Halted<'l, ()> {
        let mark = env.mark();
        let holds = self.eval(env, &c.cond);
        env.truncate(mark);
        let what = match holds {
            Ok(Value::Bool(true)) => return Ok(()),
            Ok(_) => "is false".to_string(),
            Err(Halt::Fail(f)) => format!("fails {}", f.name),
            Err(h) => return Err(h),
        };
        let arg = |p: &Param| Some(format!("{}: {}", p.name, said(self.lir, set_of(&p.labels), env.get(&p.name)?)));
        let args: Vec<String> = params.iter().filter_map(arg).collect();
        let call = format!("{}({})", decl.name, args.join(", "));
        let (code, note, text) = match result {
            None => ("E-CLAIM-PRE", "pre", format!("in the call {call}")),
            Some(v) => ("E-CLAIM-POST", "post", format!("{call} gave {}", said(self.lir, set_of(&decl.labels), v))),
        };
        let d = Diag::error(code, c.span, format!("a `@{note}` of `{}` {what}", decl.name));
        Err(d.with_decl(decl.qualified.clone()).with_note(text).into())
    }
}

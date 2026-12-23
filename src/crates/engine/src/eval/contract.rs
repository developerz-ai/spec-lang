//! `@pre`, `@post` and `old`: what a call needs and what it promises (card, Notes).

use super::Env;
use crate::display::show_as;
use crate::error::{Halt, Halted};
use crate::interp::Interp;
use crate::value::Value;
use spec_lang_diag::Diag;
use spec_lang_ir::visit::walk_expr;
use spec_lang_ir::{Contract, DeclInfo, Expr, ExprKind, Name, Param};

impl Interp<'_> {
    /// Every `@pre` holds of the arguments, or the caller broke it.
    pub(crate) fn check_pre(&mut self, env: &mut Env, decl: &DeclInfo, pre: &[Contract]) -> Halted<()> {
        pre.iter().try_for_each(|c| self.kept(env, decl, c, "E-CLAIM-PRE", None))
    }

    /// What each `old(e)` of `post` is before the body, whether the condition comes to it or not.
    pub(crate) fn save_old(&mut self, env: &mut Env, decl: &DeclInfo, post: &[Contract]) -> Halted<()> {
        for c in post {
            let mut olds = Vec::new();
            walk_expr(self.prog, &c.cond, &mut |x| {
                if let ExprKind::Old(before) = &x.kind {
                    olds.push(&**before);
                }
            });
            for before in olds {
                let v = self.eval(env, before).map_err(|h| match h {
                    Halt::Fail(f) => {
                        let what = format!("`old(..)` fails {} before the body", f.name);
                        let d = Diag::error("E-CLAIM-POST", before.span, what).with_decl(self.prog.qualified(decl));
                        d.with_note("it is read before every call, also where the condition does not come to it").into()
                    }
                    h => h,
                })?;
                env.olds.push((before.id, v));
            }
        }
        Ok(())
    }

    /// `old(e)`: what [`Self::save_old`] kept.
    pub(crate) fn old(&mut self, env: &Env, before: &Expr) -> Halted<Value> {
        let kept = env.olds.iter().rev().find(|(id, _)| *id == before.id);
        kept.map(|(_, v)| v.clone()).ok_or_else(|| Halt::unsupported(before.span, "`old` outside a `@post`"))
    }

    /// Every `@post` holds of the result, or the body broke its promise.
    pub(crate) fn check_post(
        &mut self,
        env: &mut Env,
        decl: &DeclInfo,
        post: &[Contract],
        result: &Value,
    ) -> Halted<()> {
        if post.is_empty() {
            return Ok(());
        }
        let mark = env.mark();
        env.push(Name::new("result"), result.clone());
        let kept = post.iter().try_for_each(|c| self.kept(env, decl, c, "E-CLAIM-POST", Some(result)));
        env.truncate(mark);
        kept
    }

    /// Whether a condition holds. One that fails has no answer, which is a no.
    fn kept(
        &mut self,
        env: &mut Env,
        decl: &DeclInfo,
        c: &Contract,
        code: &'static str,
        result: Option<&Value>,
    ) -> Halted<()> {
        let mark = env.mark();
        let holds = self.eval(env, &c.cond);
        env.truncate(mark);
        let what = match holds {
            Ok(Value::Bool(true)) => return Ok(()),
            Ok(_) => "is false".to_string(),
            Err(Halt::Fail(f)) => format!("fails {}", f.name),
            Err(h) => return Err(h),
        };
        let call = format!("{}({})", decl.name, self.given(env, decl).join(", "));
        let (note, text) = match result {
            None => ("pre", format!("in the call {call}")),
            Some(v) => ("post", format!("{call} gave {}", self.told(decl.name_span, v))),
        };
        Err(Diag::error(code, c.span, format!("a `@{note}` of `{}` {what}", decl.name))
            .with_decl(self.prog.qualified(decl))
            .with_note(text)
            .into())
    }

    /// The arguments of a call of `decl`, each said as its parameter lets it.
    fn given(&self, env: &Env, decl: &DeclInfo) -> Vec<String> {
        let p = self.prog;
        let fns = p.fns.iter().map(|f| (&f.info, &f.params));
        let mut all = fns.chain(p.rules.iter().map(|r| (&r.info, &r.params)));
        let params = all.find(|(info, _)| info.name_span == decl.name_span).map(|(_, params)| &params[..]);
        let one = |x: &Param| {
            let labels = p.labels_of(&x.labels, &x.ty).join(self.labels.at(x.span));
            Some(format!("{}: {}", x.name, show_as(p, labels, env.get(x.name)?)))
        };
        params.unwrap_or_default().iter().filter_map(one).collect()
    }
}

//! What a law asks of a world and a world has not: a world has the states alone, `w.orders`, and no `fn` and no rule.

use super::Body;
use crate::over::{Over, Worlds, behind_the_bracket, given, written_args};
use crate::ty::erase;
use spec_lang_diag::Edit;
use spec_lang_ir::{DeclRef, Expr, ExprKind, FnId, Param, Ty};
use spec_lang_syntax::Span;

impl<'p> Body<'_, 'p> {
    /// How a law asks for `name`, which `e` asks of the world `recv`; `word` is where the name stands.
    pub(super) fn asked_of_a_world(
        &mut self,
        e: &Expr,
        recv: &Expr,
        name: &str,
        word: Span,
    ) -> Option<(String, Vec<Edit>)> {
        let (p, home) = (self.p, self.decl.module);
        let is_it = |d: &DeclRef| {
            matches!(d, DeclRef::Fn(_) | DeclRef::Rule(_)) && p.name_in(home, *d).is_some_and(|n| n == name)
        };
        let f = match p.own().find(is_it)? {
            DeclRef::Fn(f) => f,
            _ => {
                let says = format!(
                    "`{name}` is a rule, which a trace calls: a law reads what it replied, `t.steps.all(s => \
                     s.event.is({name}(..)) and s.reply.is(Ok(found)) implies ..)`"
                );
                return Some((says, Vec::new()));
            }
        };
        let world = p.snippet(recv.span);
        let written = |name: &str, values: &[String]| {
            let from = Span { hi: word.hi, ..recv.span };
            match behind_the_bracket(p, word).filter(|_| matches!(e.kind, ExprKind::Method { .. })) {
                Some(at) => {
                    let first = given(p, at, values).text;
                    Edit { span: Span { hi: at.hi, ..from }, text: format!("{name}({first}") }
                }
                None => Edit { span: from, text: format!("{name}({})", values.join(", ")) },
            }
        };
        if let Some(over) = Over::of(p, f) {
            let says = over.says(home, Some(&Worlds::One(world.to_string())), written_args(p, e.span, word))?;
            let edits = over.edits().zip(over.name(f)).map(|(mut all, name)| {
                all.push(written(&name, &over.in_a_world(world)));
                all
            });
            return Some((says, edits.unwrap_or_default()));
        }
        let values = self.given_by_a_world(e, f, world);
        let edit = values.as_deref().map(|values| written(name, values));
        let as_text = |edit: &Edit| format!("`{}{}`", edit.text, p.snippet(Span { lo: edit.span.hi, ..e.span }));
        let call = edit.as_ref().map_or_else(|| format!("`{name}(..)`"), as_text);
        Some((format!("a world has the states alone, and `{name}` is a `fn`: {call}"), edit.into_iter().collect()))
    }

    /// The states of `world` for the parameters of `f` that `e` leaves out and that have no default, as they stand before
    /// what `e` gives. `None` where that is not one state alone for each, or where they could not stand there.
    fn given_by_a_world(&mut self, e: &Expr, f: FnId, world: &str) -> Option<Vec<String>> {
        let args = if let ExprKind::Method { args, .. } = &e.kind { args.as_slice() } else { &[] };
        let params = &self.p.func(f).params;
        let is_named = |x: &Param| args.iter().any(|a| a.name.as_ref().is_some_and(|name| *name == x.name));
        let unnamed: Vec<&Expr> = args.iter().filter(|a| a.name.is_none()).map(|a| &a.value).collect();
        let open: Vec<(usize, &Param)> =
            params.iter().enumerate().filter(|(_, x)| x.default.is_none() && !is_named(x)).collect();
        // What `e` gives without a name is for the last of them.
        let left = &open[..open.len().saturating_sub(unnamed.len())];
        let is_first = left.iter().enumerate().all(|(i, (at, _))| i == *at);
        if !is_first && !unnamed.is_empty() {
            return None;
        }
        for (i, x) in unnamed.into_iter().enumerate() {
            let want = erase(self.p, &params.get(left.len() + i)?.ty, &[]);
            // Its type is found by now; a function has none by itself.
            if let Some(found) = self.it.typed.ty(x).cloned()
                && !self.it.solver.could(&found, &want)
            {
                return None;
            }
        }
        let one = |ty: &Ty| {
            let states = self.p.states.iter().filter(|s| s.info.module == self.decl.module);
            let mut fits = states.filter(|s| erase(self.p, &s.ty, &[]) == erase(self.p, ty, &[]));
            let name = &fits.next()?.info.name;
            fits.next().is_none().then(|| format!("{world}.{name}"))
        };
        let given = |(_, x): &(usize, &Param)| {
            let state = one(&x.ty)?;
            Some(if is_first { state } else { format!("{}: {state}", x.name) })
        };
        left.iter().map(given).collect()
    }
}

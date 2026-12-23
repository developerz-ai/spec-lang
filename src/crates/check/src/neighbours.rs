//! Two arguments of one type side by side, both lent or both not, neither with a name: swapped, they are a call as good as the one that was
//! meant (card, Expressions: name arguments after the first unless the type makes the order obvious).

use spec_lang_diag::Diag;
use spec_lang_ir::visit::{exprs_of, walk_block, walk_expr};
use spec_lang_ir::*;
use spec_lang_syntax::Span;

pub(crate) fn unnamed_neighbours(p: &Program, out: &mut Vec<Diag>) {
    for d in p.own() {
        let mut calls = Vec::new();
        let written = |e: &Expr| e.span.file == p.info(d).span.file;
        let mut met = |e: &Expr| calls.extend(swappable(p, e).filter(|_| written(e)));
        exprs_of(p, d).into_iter().for_each(|e| walk_expr(p, e, &mut met));
        if let DeclRef::Test(t) = d {
            walk_block(p, &p.test(t).body, &mut met);
        }
        out.extend(calls.into_iter().map(|c| c.with_decl(p.qualified(p.info(d)))));
    }
}

/// The warning for the call `e`, when two of its arguments could change places and nothing would show it.
fn swappable(p: &Program, e: &Expr) -> Option<Diag> {
    let ExprKind::Call { callee, args, .. } = &e.kind else { return None };
    let params = params(p, *callee)?;
    let given: Vec<(usize, &Expr)> =
        args.written().iter().filter_map(|i| Some((*i as usize, args.get(*i as usize)?.as_ref()?))).collect();
    // Built of literals, a record is a row of a table: the values are there to be compared with its fields.
    let row = matches!(callee, Callee::Record(_) | Callee::Variant(..)) && given.iter().all(|(_, x)| literal(x));
    if row {
        return None;
    }
    // Behind the first that has a name, each has one.
    let unnamed: Vec<(usize, Span)> =
        given.iter().skip(1).map_while(|(i, x)| Some((*i, unnamed(p, x.span)?))).collect();
    let first = unnamed.iter().position(|(i, _)| params[*i].1 == params[*i - 1].1)?;
    let ((i, at), (ty, _)) = (unnamed[first], params[unnamed[first].0].1);
    let ty = TyText { p, name: &|d| p.info(d).name.clone(), claim: &str::to_string }.ty(ty);
    let what = format!("`{}` and `{}` are both `{ty}`, and neither has its name here", params[i - 1].0, params[i].0);
    let named = unnamed[first..].iter().map(|(i, at)| (*at, format!("{}: ", params[*i].0)));
    let warning =
        Diag::warning("W-LINT-UNNAMED-ARG", at, what).with_expected(format!("`{}: ..`", params[i].0), "no name");
    Some(named.fold(warning, |w, (at, name)| w.with_edit(Span { hi: at.lo, ..at }, name)))
}

/// Each parameter of what is called: its name, and what an argument for it must be.
type Taken<'a> = Vec<(&'a str, (&'a Ty, Mode))>;

fn params(p: &Program, callee: Callee) -> Option<Taken<'_>> {
    match callee {
        Callee::Fn(f) => Some(of(&p.func(f).params)),
        Callee::Rule(r) => Some(of(&p.rule(r).params)),
        Callee::Effect(e) => Some(of(p.effect_op(e)?.params.as_deref()?)),
        Callee::Record(t) | Callee::Variant(t, _) => match (&p.ty(t).def, callee) {
            (TypeDef::Record(fs), _) => Some(fields(fs)),
            (TypeDef::Sum(variants), Callee::Variant(_, tag)) => Some(fields(&variants.get(tag as usize)?.fields)),
            _ => None,
        },
        Callee::Id | Callee::Token | Callee::Word(_) | Callee::OnType(..) => None,
    }
}

fn of(ps: &[Param]) -> Taken<'_> {
    ps.iter().map(|x| (x.name.as_str(), (&x.ty, x.mode))).collect()
}

fn fields(fs: &[Field]) -> Taken<'_> {
    fs.iter().map(|x| (x.name.as_str(), (&x.ty, Mode::Val))).collect()
}

fn literal(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Unit
        | ExprKind::Bool(_)
        | ExprKind::Int(_)
        | ExprKind::Num(_)
        | ExprKind::Text(_)
        | ExprKind::Lit(_)
        | ExprKind::Variant { .. } => true,
        ExprKind::Quant(x, _) | ExprKind::Unary(_, x) => literal(x),
        ExprKind::Call { callee: Callee::Record(_) | Callee::Variant(..), args, .. } => {
            args.iter().flatten().all(literal)
        }
        _ => false,
    }
}

/// The start of the argument whose value stands at `value`, behind a comma; `None` when it has a name.
fn unnamed(p: &Program, value: Span) -> Option<Span> {
    let text = &p.sources.get(value.file)?.text;
    let before = text.get(..value.lo as usize)?.trim_end_matches(|c: char| c.is_whitespace() || c == '(');
    let comma = before.strip_suffix(',')?.len() + 1;
    let gap = text[comma..].len() - text[comma..].trim_start().len();
    Some(Span { lo: u32::try_from(comma + gap).ok()?, ..value })
}

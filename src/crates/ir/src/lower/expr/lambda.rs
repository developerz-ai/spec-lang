//! Lambdas, written (`x => ...`) and implicit (`it`).

use crate::error::IrError;
use crate::expr::*;
use crate::ids::{LambdaId, next_id};
use crate::lower::Lowerer;
use crate::lower::cx::{Cx, R};
use crate::lower::expr::live::is_live;
use crate::lower::text::Piece;
use crate::name::Name;
use spec_lang_syntax::Span;
use spec_lang_syntax::ast::{self, ExprKind as AK};
use std::collections::BTreeSet;

/// `(n: Int) => ...`, as other languages write it. The edit leaves the names.
fn no_types(params: &ast::Expr, args: &[ast::Arg]) -> R<()> {
    let Some(first) = args.iter().find_map(|a| a.name.as_ref()) else { return Ok(()) };
    let mut found = IrError::error("E-TYPE-ARITY", first.span, "a parameter of a lambda is a name alone").with_note(
        "its type is what the call hands it; one that is kept says it at its place: `let f: (Int -> Int) = n => n + 1;`",
    );
    let names = args.iter().map(|a| a.name.as_ref().map(|n| n.name.as_str()).or(a.value.as_name()));
    if let Some(names) = names.collect::<Option<Vec<_>>>() {
        let alone = if let [one] = names.as_slice() { (*one).to_string() } else { format!("({})", names.join(", ")) };
        found = found.with_edit(params.span, alone);
    }
    Err(found)
}

impl Lowerer {
    pub(super) fn implicit_lambda(&mut self, cx: &mut Cx, e: &ast::Expr) -> R<Expr> {
        if cx.is_local("it", e.span) {
            return Err(IrError::error(
                "E-NAME-SHADOW",
                e.span,
                "`it` inside an argument that already has `it`: name one with `x => ...`",
            ));
        }
        let (body, old) = cx.in_lambda(|cx| {
            cx.push_implicit("it", e.span);
            self.lower_expr(cx, e)
        });
        let body = body?;
        self.nothing_old(cx, &old)?;
        let id = self.push_lambda(Lambda {
            params: vec!["it".into()],
            body: LambdaBody::Expr(body),
            module: cx.module,
            head: e.span,
            span: e.span,
        });
        Ok(Expr::new(ExprKind::Lambda(id), e.span))
    }

    pub(super) fn lower_lambda(
        &mut self,
        cx: &mut Cx,
        params: &ast::Expr,
        body: &ast::LambdaBody,
        span: Span,
    ) -> R<LambdaId> {
        let taken: Vec<&ast::Expr> = match &params.kind {
            AK::Group { args, .. } => {
                no_types(params, args)?;
                args.iter().map(|a| &a.value).collect()
            }
            _ => vec![params],
        };
        let mut names = Vec::new();
        let (body, old) = cx.in_lambda(|cx| {
            // A parameter that is a pattern has a name that nobody writes, and a `match` in front of the body.
            let mut apart = Vec::new();
            for x in taken {
                if let Some(n) = x.as_name() {
                    names.push(self.bind_local(cx, n, false, x.span)?);
                } else {
                    let name = Name::new(&format!("$item{}", cx.mark()));
                    cx.push_implicit(&name, x.span);
                    names.push(name);
                    apart.push((name, x));
                }
            }
            let apart = apart.into_iter().map(|(name, x)| Ok((name, x.span, self.lower_whole_pattern(cx, x)?)));
            let apart = apart.collect::<R<Vec<_>>>()?;
            let body = match body {
                ast::LambdaBody::Expr(e) => LambdaBody::Expr(self.lower_expr(cx, e)?),
                ast::LambdaBody::Block(b) => LambdaBody::Block(self.lower_block(cx, b)?),
            };
            Ok(behind(apart, body))
        });
        let body = body?;
        self.nothing_old(cx, &old)?;
        Ok(self.push_lambda(Lambda { params: names, body, module: cx.module, head: params.span, span }))
    }

    /// Refuses a lambda that is kept and reads a `var` around it. The edit names the value of this moment.
    fn nothing_old(&self, cx: &Cx, old: &[(String, Span)]) -> R<()> {
        let Some((name, at)) = old.first() else { return Ok(()) };
        let mut found =
            IrError::error("E-PLACE-CAPTURE", *at, format!("a lambda that is kept reads `{name}`, a `var` around it"))
                .with_note("it holds the value of this moment, whatever is written later: say so with a `let`");
        let now = |name: &str| format!("{name}_now");
        let names: BTreeSet<&str> = old.iter().map(|(name, _)| name.as_str()).collect();
        let is_free = |n: String| !cx.is_local(&n, *at) && self.scopes.lookup(cx.module, &n).is_err();
        let is_here = |s: &Span| old.iter().all(|(_, at)| at.file == s.file);
        if let Some(stmt) = cx.stmt.filter(|s| is_here(s) && names.iter().all(|n| is_free(now(n)))) {
            let lets: String = names.iter().map(|n| format!("let {} = {n}; ", now(n))).collect();
            found = found.with_edit(Span { hi: stmt.lo, ..stmt }, lets);
            for (name, at) in old {
                found = found.with_edit(*at, now(name));
            }
        }
        Err(found)
    }

    fn push_lambda(&mut self, l: Lambda) -> LambdaId {
        self.prog.lambdas.push(l);
        LambdaId(next_id(self.prog.lambdas.len() - 1))
    }

    /// The default of a parameter. `it` is the function that gives its argument back; only core writes it.
    pub(crate) fn lower_default(&mut self, cx: &mut Cx, e: &ast::Expr) -> R<Expr> {
        if self.core && e.as_name() == Some("it") { self.implicit_lambda(cx, e) } else { self.lower_expr(cx, e) }
    }

    /// Whether `it` occurs in `e` outside explicit lambdas and outside the
    /// arguments of nested function-taking calls (which own their own `it`).
    pub(super) fn mentions_it(&self, e: &ast::Expr) -> bool {
        match &e.kind {
            AK::Name(n) => n == "it",
            AK::Lambda(..) | AK::Num(_) | AK::Hole(_) => false,
            // One that does not parse says so when it is lowered.
            AK::Text(t) if t.prefix.is_none() && t.raw.contains('{') => self
                .pieces(t)
                .is_ok_and(|pieces| pieces.iter().any(|piece| matches!(piece, Piece::Expr(e) if self.mentions_it(e)))),
            AK::Text(_) => false,
            AK::Call(callee, args) => {
                if let AK::Field(recv, m) = &callee.kind
                    && (self.prog.core.members.takes_fn(&m.name) || is_live(&m.name))
                {
                    return self.mentions_it(recv);
                }
                self.mentions_it(callee) || args.iter().any(|a| self.mentions_it(&a.value))
            }
            AK::Group { args, .. } | AK::List(args) => args.iter().any(|a| self.mentions_it(&a.value)),
            AK::Field(r, _) => self.mentions_it(r),
            AK::Index(r, args) => self.mentions_it(r) || args.iter().any(|a| self.mentions_it(&a.value)),
            AK::Unary(_, x) | AK::Sup(x, _) | AK::Fail(x) => self.mentions_it(x),
            AK::Binary(_, l, r) | AK::Arrow(l, r) | AK::Else(l, r) => self.mentions_it(l) || self.mentions_it(r),
            AK::Compare(f, rest) => self.mentions_it(f) || rest.iter().any(|(_, x)| self.mentions_it(x)),
            AK::Cond(a, b, c) => self.mentions_it(a) || self.mentions_it(b) || self.mentions_it(c),
        }
    }
}

/// `body` where the names of the patterns are in scope, each held against the parameter of its name: `((a, b), n) => a`
/// is `($item0, n) => match $item0 { (a, b) => a; }`.
fn behind(apart: Vec<(Name, Span, Pattern)>, body: LambdaBody) -> LambdaBody {
    apart.into_iter().rev().fold(body, |body, (name, at, pattern)| {
        let value = match body {
            LambdaBody::Expr(x) => x,
            LambdaBody::Block(b) => {
                let span = b.span;
                Expr::new(ExprKind::Block(b), span)
            }
        };
        let span = value.span;
        let scrutinee = Box::new(Expr::new(ExprKind::Local(name), at));
        let arms = vec![Arm { pattern, value, of: 0, span: at.to(span) }];
        LambdaBody::Expr(Expr::new(ExprKind::Match { scrutinee, arms }, span))
    })
}

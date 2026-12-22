//! `task`: what only one may say. It calls and starts others, waits for several at once and tries again.

use crate::error::IrError;
use crate::expr::*;
use crate::ids::*;
use crate::lower::Lowerer;
use crate::lower::cx::{BodyKind, Cx, R};
use crate::lower::note::notes_named;
use crate::lower::scope::Binding;
use crate::num::Suffix;
use crate::program::*;
use spec_lang_syntax::Span;
use spec_lang_syntax::ast::{self, ExprKind as AK};

impl Lowerer {
    pub(super) fn declare_task(&mut self, info: DeclInfo) -> DeclRef {
        self.prog.rules.push(RuleDecl::new(info, RuleKind::Task));
        DeclRef::Rule(RuleId(next_id(self.prog.rules.len() - 1)))
    }

    /// Whether a body of this kind may call `r`: a rule waits for no task, and a `fn` calls neither.
    pub(crate) fn may_call(&self, body: BodyKind, r: RuleId, span: Span) -> R<()> {
        let of = self.prog.rule(r);
        let (what, may) = match of.kind {
            RuleKind::Rule => ("rule", matches!(body, BodyKind::Rule | BodyKind::Task | BodyKind::Test)),
            RuleKind::Task => ("task", matches!(body, BodyKind::Task | BodyKind::Test)),
        };
        if may {
            return Ok(());
        }
        let from = if what == "rule" { "a rule, a task or a test" } else { "a task or a test" };
        let e = IrError::error("E-EFFECT-KIND", span, format!("a {what} is called only from {from}"));
        Err(if body == BodyKind::Rule {
            e.with_note(format!("a rule starts one and does not wait for it: `{}.start(..)`", of.info.name))
        } else {
            e
        })
    }

    /// `ship.start(order)`: it runs once this has committed.
    pub(crate) fn lower_start(
        &mut self,
        cx: &mut Cx,
        r: RuleId,
        op: &ast::Ident,
        args: &[ast::Arg],
        span: Span,
    ) -> R<Expr> {
        let of = self.prog.rule(r);
        let name = &of.info.name;
        if of.kind != RuleKind::Task || op.name != "start" {
            let what = if of.kind == RuleKind::Task { "a task has `start` only" } else { "a rule has no members" };
            return Err(IrError::error("E-NAME-UNKNOWN", op.span, format!("{what}: no `{name}.{}`", op.name)));
        }
        if !matches!(cx.body, BodyKind::Rule | BodyKind::Task | BodyKind::Test) {
            let what = "a task is started by a rule, a task or a test";
            return Err(IrError::error("E-EFFECT-KIND", span, what));
        }
        let args = self.bind_args(cx, Callee::Rule(r), args, span)?;
        Ok(Expr::new(ExprKind::Start { task: r, args }, span))
    }

    /// `all(a(), b())` and `race(a(), timeout(5s))`. `None`: `name` is no such word, or a program declares it.
    pub(crate) fn lower_wait(&mut self, cx: &mut Cx, name: &str, args: &[ast::Arg], span: Span) -> R<Option<Expr>> {
        let is_race = match name {
            "all" => false,
            "race" => true,
            "timeout" => {
                let what = "`timeout(d)` stands last in a `race`: it is no call";
                return Err(IrError::error("E-NAME-KIND", span, what));
            }
            _ => return Ok(None),
        };
        if cx.body != BodyKind::Task {
            return Err(IrError::error(
                "E-EFFECT-KIND",
                span,
                format!("only a task waits: `{name}` stands in its body"),
            ));
        }
        let (args, timeout) = match args.split_last() {
            Some((last, before)) if is_race => match timeout_of(&last.value) {
                Some(d) => (before, Some(Box::new(self.lower_expr(cx, d?)?))),
                None => (args, None),
            },
            _ => (args, None),
        };
        if args.len() < 2 && !(is_race && timeout.is_some() && args.len() == 1) {
            let what = format!("`{name}` waits for several calls: give it two or more");
            return Err(IrError::error("E-TYPE-ARITY", span, what));
        }
        let mut branches: Vec<Branch> = Vec::new();
        for a in args {
            let named = a.name.as_ref().map(|n| n.name.clone());
            if branches.first().is_some_and(|b| b.name.is_some() != named.is_some()) {
                return Err(IrError::error("E-TYPE-ARITY", a.span, "either every branch has a name or none"));
            }
            if named.is_some() && (is_race || branches.iter().any(|b| b.name == named)) {
                let what = if is_race {
                    "only one branch of a `race` gives its value: none has a name"
                } else {
                    "two branches of one name"
                };
                return Err(IrError::error("E-TYPE-ARITY", a.span, what));
            }
            // What a branch binds is its own.
            let locals = cx.locals.len();
            let value = self.lower_expr(cx, &a.value)?;
            cx.locals.truncate(locals);
            branches.push(Branch { name: named, value, span: a.span });
        }
        let kind = if is_race { ExprKind::Race { branches, timeout } } else { ExprKind::All { branches } };
        Ok(Some(Expr::new(kind, span)))
    }

    /// Every `@retry(3, on: Late, backoff: 2s, exhausted: give_up)`, in the order they are written.
    pub(super) fn retries_of(&mut self, r: RuleId, m: ModuleId, decl: &ast::Decl) -> R<Vec<Retry>> {
        let mut out: Vec<Retry> = Vec::new();
        for (i, note) in notes_named(&decl.notes, "retry").enumerate() {
            let retry = self.retry_of(r, m, note).map_err(|e| e.with_at(format!("retry[{i}]")))?;
            // The first that fits an error counts, so one behind a clause for every error, or for the same, never does.
            let covers = |x: &&Retry| x.on.as_ref().is_none_or(|e| Some(&e.name) == retry.on.as_ref().map(|e| &e.name));
            if out.iter().any(|x| covers(&x)) {
                let what = "a `@retry` before this one takes every failure this one is for";
                return Err(IrError::error("E-NOTE-ARG", note.span, what));
            }
            out.push(retry);
        }
        Ok(out)
    }

    fn retry_of(&mut self, r: RuleId, m: ModuleId, note: &ast::Note) -> R<Retry> {
        let form = |span, what: &str| IrError::error("E-NOTE-ARG", span, what);
        let mut retry = Retry { tries: 0, on: None, backoff: Backoff::None, exhausted: None, span: note.span };
        for a in note.args.iter().flatten() {
            match a.name.as_ref().map(|n| n.name.as_str()) {
                None => {
                    let tries = self.literal(m, &a.value)?;
                    let tries = if let ExprKind::Int(n) = tries.kind { u32::try_from(n).ok() } else { None };
                    let tries = tries.filter(|n| *n > 0);
                    retry.tries = tries.ok_or_else(|| {
                        form(a.span, "how often it is tried at most, the first time included: 1 or more")
                    })?;
                }
                Some("on") => {
                    let Some(name) = a.value.as_name() else {
                        return Err(form(a.span, "`on:` is the name of a failure"));
                    };
                    retry.on = Some(ErrorRef { name: name.to_string(), ty: None, span: a.value.span });
                }
                Some("backoff") => retry.backoff = self.backoff_of(m, &a.value)?,
                Some("exhausted") => retry.exhausted = Some(self.exhausted_of(r, m, &a.value)?),
                Some(_) => return Err(form(a.span, "`@retry` does not take this argument")),
            }
        }
        Ok(retry)
    }

    /// `exponential`, or a time: a literal, or a constant that is one.
    fn backoff_of(&mut self, m: ModuleId, e: &ast::Expr) -> R<Backoff> {
        if e.as_name() == Some("exponential") && self.binding_of(&Cx::new(m, BodyKind::Value), e).is_none() {
            return Ok(Backoff::Exponential);
        }
        self.time_of(m, e, "`backoff:` is a time, as `30s`, or `exponential`").map(Backoff::Fixed)
    }

    /// The nanoseconds of a time that is written out, or of a constant that is one. Any other says `else_`.
    fn time_of(&mut self, m: ModuleId, e: &ast::Expr, else_: &str) -> R<i128> {
        match &self.literal(m, e)?.kind {
            ExprKind::Num(n) if matches!(n.suffix, Suffix::Time(_)) => {
                n.whole().map_err(|_| IrError::error("E-UNIT-ROUND", e.span, "a time is a whole number of nanoseconds"))
            }
            _ => Err(IrError::error("E-NOTE-ARG", e.span, else_)),
        }
    }

    /// `@within(30s, over: stop)` of a task: no step begins later than that after the attempt did.
    pub(super) fn within_of(&mut self, m: ModuleId, decl: &ast::Decl) -> R<Option<Within>> {
        let Some(note) = notes_named(&decl.notes, "within").next() else { return Ok(None) };
        let form = |span, what: &str| IrError::error("E-NOTE-ARG", span, what);
        let (mut limit, mut over) = (None, Over::Report);
        for a in note.args.iter().flatten() {
            match a.name.as_ref().map(|n| n.name.as_str()) {
                None => limit = Some(self.time_of(m, &a.value, "`@within` takes a time, as `30s`")?),
                Some("over") => {
                    over = match a.value.as_name() {
                        Some("report") => Over::Report,
                        Some("stop") => Over::Stop,
                        Some("refuse") => Over::Refuse,
                        _ => return Err(form(a.span, "`over:` is `report`, `stop` or `refuse`")),
                    }
                }
                Some(_) => return Err(IrError::unsupported(a.span, "`per:` of `@within` on a task")),
            }
        }
        let limit = limit.filter(|d| *d > 0).ok_or_else(|| form(note.span, "`@within` takes a time above `0s`"))?;
        if over == Over::Report {
            let what = "a `@within` that only reports: `over: stop` or `over: refuse` acts";
            return Err(IrError::unsupported(note.span, what));
        }
        Ok(Some(Within { limit, per: None, over, span: note.span }))
    }

    /// `e`, or of a constant what it stands for.
    fn literal(&mut self, m: ModuleId, e: &ast::Expr) -> R<Expr> {
        let value = self.lower_expr(&mut Cx::new(m, BodyKind::Value), e)?;
        Ok(if let ExprKind::Const(c) = value.kind { self.prog.constant(c).value.clone() } else { value })
    }

    /// The rule of `exhausted:`, whose parameters take those of the task with the same names.
    fn exhausted_of(&mut self, r: RuleId, m: ModuleId, e: &ast::Expr) -> R<Exhausted> {
        let rule = match self.binding_of(&Cx::new(m, BodyKind::Value), e).transpose()? {
            Some(Binding::Decl(DeclRef::Rule(x))) if self.prog.rule(x).kind == RuleKind::Rule => x,
            _ => return Err(IrError::error("E-NOTE-ARG", e.span, "`exhausted:` is the name of a rule")),
        };
        let (task, called) = (self.prog.rule(r), self.prog.rule(rule));
        let mut args = Vec::new();
        for p in &called.params {
            match task.params.iter().position(|q| q.name == p.name) {
                Some(i) => args.push(Some(next_id(i))),
                None if p.default.is_some() => args.push(None),
                None => {
                    let what =
                        format!("the task `{}` has no `{}` to give `{}`", task.info.name, p.name, called.info.name);
                    return Err(IrError::error("E-NOTE-ARG", e.span, what).with_note(
                        "the rule takes the task's parameters by name; one the task lacks needs a default",
                    ));
                }
            }
        }
        Ok(Exhausted { rule, args, span: e.span })
    }
}

/// `d` of `timeout(d)`, when `e` is one.
fn timeout_of(e: &ast::Expr) -> Option<R<&ast::Expr>> {
    let AK::Call(callee, args) = &e.kind else { return None };
    if callee.as_name() != Some("timeout") {
        return None;
    }
    Some(match args.as_slice() {
        [ast::Arg { name: None, value, .. }] => Ok(value),
        _ => Err(IrError::error("E-TYPE-ARITY", e.span, "`timeout` takes one time")),
    })
}

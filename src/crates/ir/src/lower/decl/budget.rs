//! `@within` and `@alloc`: what a call may cost; `@memo`: what is kept so that it costs less.

use crate::error::IrError;
use crate::expr::ExprKind;
use crate::ids::ModuleId;
use crate::lower::Lowerer;
use crate::lower::cx::R;
use crate::lower::note::{clauses, notes_named};
use crate::program::{Budget, Memo, Over, Within};
use spec_lang_syntax::ast;

impl Lowerer {
    /// What a call of `decl` may cost: `@within(20us)` `@alloc(none)`.
    pub(super) fn budget_of(&mut self, m: ModuleId, decl: &ast::Decl) -> R<Budget> {
        let no_alloc = notes_named(&decl.notes, "alloc").next().map(|n| n.span);
        if let Some(what) = clauses(&decl.notes, "alloc").find(|what| what.as_name() != Some("none")) {
            let wrong = "`@alloc` takes `none`: a call takes no memory, or as much as it needs";
            return Err(IrError::error("E-NOTE-ARG", what.span, wrong).with_edit(what.span, "none"));
        }
        Ok(Budget { within: self.within_of(m, decl)?, no_alloc })
    }

    /// `@memo(size: 1000)`: how many results are kept.
    pub(super) fn memo_of(&mut self, m: ModuleId, decl: &ast::Decl) -> R<Option<Memo>> {
        let Some(note) = notes_named(&decl.notes, "memo").next() else { return Ok(None) };
        let Some(size) = note.args.iter().flatten().map(|a| &a.value).next() else {
            return Err(IrError::error("E-NOTE-ARG", note.span, "`@memo` says how many results it keeps")
                .with_expected("@memo(size: 1000)", self.prog.snippet(note.span))
                .with_edit(note.span, "@memo(size: 1000)"));
        };
        match u64::try_from(self.const_int(m, size)?) {
            Ok(n) if n > 0 => Ok(Some(Memo { size: n, span: note.span })),
            _ => Err(IrError::error("E-NOTE-ARG", size.span, "`@memo` keeps one result or more")),
        }
    }

    /// `@within(30s, over: stop)` of a task: no step begins later than that after the attempt did. Without `over:` nothing
    /// ends and nothing fails: it is stated ([`Program::stated`]). So is that of a `fn` or a rule, which nothing can stop
    /// halfway; one too short to be timed alone says how many calls the time is for, `@within(0.5ms, per: 10_000)`.
    fn within_of(&mut self, m: ModuleId, decl: &ast::Decl) -> R<Option<Within>> {
        let Some(note) = notes_named(&decl.notes, "within").next() else { return Ok(None) };
        let form = |span, what: &str| IrError::error("E-NOTE-ARG", span, what);
        let kind = decl.kind.dotted();
        let (mut limit, mut per, mut over) = (None, None, Over::Report);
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
                Some(_) if kind == "task" => {
                    return Err(form(a.span, "a task is timed alone: `per:` counts the calls of a `fn` or a `rule`"));
                }
                Some(_) => {
                    let calls = if let ExprKind::Int(n) = self.literal(m, &a.value)?.kind { Some(n) } else { None };
                    let calls = calls.filter(|n| *n > 0);
                    per = Some(calls.ok_or_else(|| form(a.span, "`per:` takes how many calls, a number from 1"))?);
                }
            }
        }
        if over != Over::Report && kind != "task" {
            let what = format!("`over:` of `@within` on a `{kind}`, which only a task has a place to stop at");
            return Err(IrError::unsupported(note.span, what));
        }
        let limit = limit.filter(|d| *d > 0).ok_or_else(|| form(note.span, "`@within` takes a time above `0s`"))?;
        Ok(Some(Within { limit, per, over, span: note.span }))
    }
}

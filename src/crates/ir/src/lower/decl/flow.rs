//! `flow`, its edges, and the moves that a rule is known to try before it runs.

use crate::error::IrError;
use crate::expr::*;
use crate::ids::*;
use crate::lower::Lowerer;
use crate::lower::cx::{BodyKind, Cx, R};
use crate::lower::scope::Binding;
use crate::names::NameTarget;
use crate::num::Suffix;
use crate::program::*;
use crate::stands::{Reach, Stand};
use crate::visit::{walk_expr, walk_stmts_in_expr};
use spec_lang_syntax::Span;
use spec_lang_syntax::ast::{self, ExprKind as AK};

fn wrong(span: Span, what: impl Into<String>) -> IrError {
    IrError::error("E-FLOW-EDGE", span, what)
}

impl Lowerer {
    pub(super) fn declare_flow(&mut self, info: DeclInfo) -> DeclRef {
        self.prog.flows.push(FlowDecl { info, record: TypeId(0), field: 0, edges: Vec::new() });
        DeclRef::Flow(FlowId(next_id(self.prog.flows.len() - 1)))
    }

    /// `flow Life(at: Task.status);`: a field of a record that holds a sum.
    pub(super) fn flow_signature(&mut self, f: FlowId, m: ModuleId, decl: &ast::Decl) -> R<()> {
        let form = |span, what: &str| {
            IrError::error("E-KIND-FORM", span, what).with_expected("`flow Name(at: Record.field);`", "another form")
        };
        let [p] = decl.params.as_deref().unwrap_or(&[]) else {
            return Err(form(decl.name.span, "a flow is about one field"));
        };
        if let Some(n) = p.notes.first() {
            return Err(form(n.span, "what a flow is about takes no note"));
        }
        let (true, None, Some(at)) = (p.name.name == "at", &p.default, &p.ty) else {
            return Err(form(p.span, "a flow says what it is about as `at: Record.field`"));
        };
        let AK::Field(record, field) = &at.kind else {
            return Err(form(at.span, "a flow is about a field of a record"));
        };
        let of = match self.binding_of(&Cx::new(m, BodyKind::Value), record) {
            Some(b) => match b? {
                Binding::Decl(DeclRef::Type(t)) => t,
                _ => return Err(form(record.span, "a flow is about a field of a record")),
            },
            None => match record.as_name() {
                Some(n) => return Err(self.unknown_name(&Cx::new(m, BodyKind::Value), n, record.span)),
                None => return Err(form(record.span, "a flow is about a field of a record")),
            },
        };
        let name = &self.prog.ty(of).info.name;
        let TypeDef::Record(fields) = &self.prog.ty(of).def else {
            return Err(form(record.span, "a flow is about a field of a record"));
        };
        let Some(i) = fields.iter().position(|f| f.name == field.name) else {
            let has: Vec<&str> = fields.iter().map(|f| f.name.as_str()).collect();
            let what = format!("`{name}` has no field `{}`", field.name);
            return Err(IrError::error("E-NAME-UNKNOWN", field.span, what).with_expected(has.join(", "), &field.name));
        };
        if self.prog.sum_at(of, next_id(i)).is_none() {
            let what = format!("`{name}.{}` does not hold a sum, so it has no variants to move between", field.name);
            return Err(IrError::error("E-TYPE-MISMATCH", at.span, what));
        }
        let before = self.prog.flows.iter().take(f.index());
        if let Some(other) = before.filter(|o| o.record == of).find(|o| o.field as usize == i) {
            let what = format!("`{}` says already how `{name}.{}` moves", other.info.name, field.name);
            return Err(wrong(at.span, what).with_note("one flow has every edge of a field"));
        }
        let flow = &mut self.prog.flows[f.index()];
        (flow.record, flow.field) = (of, next_id(i));
        Ok(())
    }

    /// Every `@edge` of a flow.
    pub(super) fn flow_body(&mut self, f: FlowId, m: ModuleId, decl: &ast::Decl) -> R<()> {
        let flow = self.prog.flow(f);
        let Some(sum) = self.prog.flow_sum(flow) else { return Ok(()) };
        let mut edges: Vec<Edge> = Vec::new();
        for n in decl.notes.iter().filter(|n| n.path.dotted() == "edge") {
            let at = format!("edge[{}]", edges.len());
            let edge = self.edge(m, sum, n).map_err(|e| e.with_at(at.clone()))?;
            let same = |e: &&Edge| (e.from, e.to, e.via) == (edge.from, edge.to, edge.via);
            let sooner = edges.iter().find(|e| e.from == edge.from && e.after.is_some());
            if edge.after.is_some()
                && let Some(first) = sooner
            {
                let what =
                    format!("a record leaves by itself once: `{}` says when already", self.prog.snippet(first.span));
                return Err(wrong(n.span, what).with_at(at).with_note("the longer of two times is never reached"));
            }
            if edges.iter().any(|e| same(&e)) {
                return Err(wrong(n.span, "this move is there already").with_at(at));
            }
            edges.push(edge);
        }
        self.prog.flows[f.index()].edges = edges;
        Ok(())
    }

    /// `@edge(A -> B, via: rule, by: subject)` or `@edge(A -> B, after: 7d)`.
    fn edge(&mut self, m: ModuleId, sum: TypeId, n: &ast::Note) -> R<Edge> {
        let args = n.args.as_deref().unwrap_or(&[]);
        let arg = |name: &str| args.iter().find(|a| a.name.as_ref().is_some_and(|x| x.name == name));
        let named = |name: &str| arg(name).map(|a| &a.value);
        let Some(AK::Arrow(from, to)) = args.first().map(|a| &a.value.kind) else {
            return Err(wrong(args.first().map_or(n.span, |a| a.span), "an edge starts with the move: `A -> B`"));
        };
        let (from, to) = (self.variant_of(m, sum, from)?, self.variant_of(m, sum, to)?);
        let after = named("after").map(|t| self.stay(m, sum, to, t)).transpose()?;
        let Some(rule) = named("via") else {
            return match (after, named("by")) {
                (None, _) => Err(wrong(n.span, "nothing takes this edge: `via:` names a rule, `after:` a time")),
                (_, Some(by)) => Err(wrong(by.span, "nobody calls what falls due by itself, so there is no `by:`")),
                (Some(_), None) => Ok(Edge { from, to, via: None, by: None, by_at: None, after, span: n.span }),
            };
        };
        let via = match self.binding_of(&Cx::new(m, BodyKind::Value), rule) {
            Some(b) => match b? {
                Binding::Decl(DeclRef::Rule(r)) => r,
                _ => return Err(wrong(rule.span, "`via:` names a rule")),
            },
            None => match rule.as_name() {
                Some(name) => return Err(self.unknown_name(&Cx::new(m, BodyKind::Value), name, rule.span)),
                None => return Err(wrong(rule.span, "`via:` names a rule")),
            },
        };
        let by = named("by").map(|subject| self.subject(m, via, subject)).transpose()?;
        Ok(Edge { from, to, via: Some(via), by, by_at: arg("by").map(|a| a.span), after, span: n.span })
    }

    /// `after: 7d`, `after: WEEK`, in nanoseconds: how long a record has one variant before it takes the variant `to` by
    /// itself.
    fn stay(&self, m: ModuleId, sum: TypeId, to: u32, e: &ast::Expr) -> R<i128> {
        let written = self.const_text(m, e, |_, e| match &e.kind {
            AK::Num(s) => self.lower_number(s, e.span).map(Some),
            _ => Ok(None),
        })?;
        let after = match &written {
            Some(ExprKind::Num(n)) if matches!(n.suffix, Suffix::Time(_)) => n.whole().ok(),
            _ => None,
        };
        let Some(after) = after else {
            return Err(wrong(e.span, "`after:` is a length of time, written or a constant that is one: `7d`")
                .with_expected("7d", self.prog.snippet(e.span)));
        };
        if after == 0 {
            return Err(wrong(e.span, "after no time at all a record would never be in this variant"));
        }
        let TypeDef::Sum(variants) = &self.prog.ty(sum).def else { return Ok(after) };
        match variants.get(to as usize) {
            Some(v) if !v.fields.is_empty() => {
                let what = format!("`{}` holds data, and nobody is there to say it when the time is over", v.name);
                let sum = &self.prog.ty(sum).info.name;
                Err(wrong(e.span, what)
                    .with_note(format!("give `{sum}` a variant without data for it, as `Expired`, and move there")))
            }
            _ => Ok(after),
        }
    }

    /// `admin`, a `fn` that is asked about the caller of `via`, and about the row when it takes a second parameter.
    fn subject(&mut self, m: ModuleId, via: RuleId, e: &ast::Expr) -> R<Subject> {
        let f = match self.binding_of(&Cx::new(m, BodyKind::Value), e) {
            Some(b) => match b? {
                Binding::Decl(DeclRef::Fn(f)) => f,
                _ => return Err(wrong(e.span, "`by:` names a `fn` that is asked about the caller")),
            },
            None => match e.as_name() {
                Some(name) => return Err(self.unknown_name(&Cx::new(m, BodyKind::Value), name, e.span)),
                None => {
                    return Err(wrong(e.span, "`by:` names a `fn`, which is asked about the caller")
                        .with_note("a subject is named and not called: `by: admin`"));
                }
            },
        };
        let rule = self.prog.rule(via);
        if !rule.params.iter().any(|x| x.name == "by") {
            let what = format!("`{}` has no parameter `by`, so there is no caller to ask about", rule.info.name);
            return Err(wrong(e.span, what));
        }
        let asked = &self.prog.func(f).params;
        if !(1..=2).contains(&asked.len()) {
            let what =
                format!("`{}` is not asked about the caller: `fn {0}(by: ..) -> Bool`", self.prog.func(f).info.name);
            return Err(wrong(e.span, what).with_note("a second parameter is the record as it is before the move"));
        }
        Ok(Subject { f, takes_row: asked.len() == 2 })
    }

    /// `Paid`, for the sum is known here, or its whole name, `orders.Paid`.
    fn variant_of(&self, m: ModuleId, sum: TypeId, e: &ast::Expr) -> R<u32> {
        let decl = self.prog.ty(sum);
        let TypeDef::Sum(variants) = &decl.def else { return Err(wrong(e.span, "not a sum")) };
        if let Some(tag) = e.as_name().and_then(|n| variants.iter().position(|v| v.name == n)).map(next_id) {
            self.record(e.span, NameTarget::Variant(sum, tag));
            return Ok(tag);
        }
        let whole = self.binding_of(&Cx::new(m, BodyKind::Value), e);
        let Some(Ok(Binding::Variant(_, tag))) =
            whole.filter(|b| matches!(b, Ok(Binding::Variant(ty, _)) if *ty == sum))
        else {
            let has: Vec<&str> = variants.iter().map(|v| v.name.as_str()).collect();
            let found = self.prog.snippet(e.span);
            let what = format!("`{found}` is no variant of `{}`", decl.info.name);
            let d = wrong(e.span, what).with_expected(has.join(", "), found);
            return Err(match &e.kind {
                AK::Call(variant, _) if variant.as_name().is_some_and(|n| has.contains(&n)) => d
                    .with_edit(e.span, self.prog.snippet(variant.span))
                    .with_note("an edge names a variant without its data: it is for any"),
                _ => d,
            });
        };
        Ok(tag)
    }

    /// The moves that the body of each rule certainly tries, at a place its parameters name: who may make them is asked
    /// before it runs (`docs/idea/27-authorization.md`, step 5).
    pub(in crate::lower) fn find_entry_moves(&mut self) {
        if self.prog.flows.is_empty() {
            return;
        }
        let stands = self.prog.stands();
        let moves: Vec<Vec<EntryMove>> = self.prog.rules.iter().map(|r| entry_moves(&self.prog, &stands, r)).collect();
        for (rule, moves) in self.prog.rules.iter_mut().zip(moves) {
            rule.entry_moves = moves;
        }
    }
}

fn entry_moves(p: &Program, stands: &[Stand], r: &RuleDecl) -> Vec<EntryMove> {
    let Some(ExprKind::Block(body)) = r.body.expr().map(|e| &e.kind) else { return Vec::new() };
    let mut out = Vec::new();
    for s in &body.stmts {
        if leaves(p, s) {
            break;
        }
        let StmtKind::Assign { place, value } = &s.kind else { continue };
        if !place.path.iter().all(|step| !matches!(step, PlaceStep::Index(k) if !is_known_at_entry(p, r, k))) {
            continue;
        }
        let of = stands.iter().filter(|x| x.reach(p, place) == Reach::Field);
        out.extend(of.map(|x| EntryMove { flow: x.flow, place: place.clone(), to: variant_written(value) }));
    }
    out
}

/// Whether the rule may be over with `s` and have succeeded, so that what follows is no move it certainly tries. One that
/// fails before it moves is refused either way, as by a guard.
fn leaves(p: &Program, s: &Stmt) -> bool {
    let block = Expr::new(ExprKind::Block(Block { stmts: vec![s.clone()], span: s.span }), s.span);
    let mut found = false;
    walk_stmts_in_expr(p, &block, &mut |s| found |= matches!(s.kind, StmtKind::Return(_)));
    found
}

/// Whether `k` is made of the parameters of `r` and of constants, so that it is the same before the body as in it.
fn is_known_at_entry(p: &Program, r: &RuleDecl, k: &Expr) -> bool {
    let mut known = true;
    walk_expr(p, k, &mut |x| {
        known &= match &x.kind {
            ExprKind::Local(name) => r.params.iter().any(|x| x.name == *name),
            ExprKind::Call { callee, .. } => matches!(callee, Callee::Record(_) | Callee::Variant(..) | Callee::Id),
            ExprKind::Unit
            | ExprKind::Bool(_)
            | ExprKind::Int(_)
            | ExprKind::Num(_)
            | ExprKind::Text(_)
            | ExprKind::Lit(_)
            | ExprKind::Const(_)
            | ExprKind::Variant { .. }
            | ExprKind::Tuple(_)
            | ExprKind::Prop { .. } => true,
            _ => false,
        }
    });
    known
}

/// The variant that `value` writes out.
pub fn variant_written(value: &Expr) -> Option<u32> {
    match &value.kind {
        ExprKind::Variant { tag, .. } | ExprKind::Call { callee: Callee::Variant(_, tag), .. } => Some(*tag),
        _ => None,
    }
}

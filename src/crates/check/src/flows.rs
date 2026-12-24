//! Flows: every edge can be taken, and every move that is written out has one (`docs/idea/30-type-rules.md`, O-Flow).

use crate::effects::{Effects, may_tell_who};
use spec_lang_diag::{Diag, Edit};
use spec_lang_ir::visit::{walk_expr, walk_stmts_in_expr};
use spec_lang_ir::*;
use spec_lang_syntax::Span;
use std::collections::BTreeSet;

/// `fns`: what every `fn` does, through what it calls.
pub(crate) fn check_flows(p: &Program, fns: &[Effects]) -> Vec<Diag> {
    if p.flows.is_empty() {
        return Vec::new();
    }
    let stands = p.stands();
    let lost = p.nameless();
    let mut out: Vec<Diag> = lost.iter().map(|(f, s)| nameless(p, *f, *s)).collect();
    out.extend(stands.iter().filter_map(|s| hidden(p, s)));
    let writes: Vec<Vec<Write<'_>>> = (0..p.rules.len()).map(|r| writes(p, &stands, RuleId(next_id(r)))).collect();
    for (f, flow) in p.flows.iter().enumerate() {
        let f = FlowId(next_id(f));
        // Nobody can say which writes are moves of a record that has no name.
        if lost.iter().any(|(of, _)| *of == f) {
            continue;
        }
        let on_flow = |d: Diag| d.with_decl(p.qualified(&flow.info));
        let wrong = idle_edges(p, f, &writes).into_iter().chain(open_edges(p, flow)).chain(busy_subjects(p, fns, flow));
        out.extend(wrong.map(on_flow));
    }
    for (rule, writes) in p.rules.iter().zip(&writes) {
        out.extend(writes.iter().filter_map(|w| Some(no_edge(p, rule, w)?.with_decl(p.qualified(&rule.info)))));
    }
    out
}

/// A write of a rule that can move the records of a flow.
struct Write<'p> {
    rule: RuleId,
    flow: FlowId,
    reach: Reach,
    place: &'p Place,
    /// What an assignment writes.
    value: Option<&'p Expr>,
}

fn writes<'p>(p: &'p Program, stands: &[Stand], rule: RuleId) -> Vec<Write<'p>> {
    let mut found: Vec<(&Place, Option<&Expr>)> = Vec::new();
    if let Some(body) = p.rule(rule).body.expr() {
        walk_stmts_in_expr(p, body, &mut |s| match &s.kind {
            StmtKind::Assign { place, value } => found.push((place, Some(value))),
            StmtKind::Mutate { place, .. } | StmtKind::MemberCall { place, .. } => found.push((place, None)),
            _ => {}
        });
        // Whoever lends a place makes the moves of the call it is lent to.
        walk_expr(p, body, &mut |x| {
            if let ExprKind::Borrow { mutable: true, place } = &x.kind {
                found.push((place, None));
            }
        });
    }
    let reached = |(place, value): (&'p Place, Option<&'p Expr>)| {
        let reach = stands.iter().map(move |stand| (stand.flow, stand.reach(p, place)));
        let reach = reach.filter(|(_, reach)| *reach != Reach::None);
        reach.map(move |(flow, reach)| Write { rule, flow, reach, place, value }).collect::<Vec<_>>()
    };
    found.into_iter().flat_map(reached).collect()
}

/// What the edges of the flows can refuse of what each rule writes itself.
pub(crate) fn refusals(p: &Program) -> Vec<BTreeSet<&'static str>> {
    let stands = p.stands();
    let of = |r: usize| {
        let r = RuleId(next_id(r));
        let asks = |f: FlowId| p.flow(f).edges.iter().any(|e| e.via == Some(r) && e.by.is_some());
        let moves = writes(p, &stands, r).into_iter();
        moves.flat_map(|w| ["IllegalMove"].into_iter().chain(asks(w.flow).then_some("Forbidden"))).collect()
    };
    (0..p.rules.len()).map(of).collect()
}

/// One without a name of its own has no variant before and after: after `remove(0)`, the first of a list is another.
fn nameless(p: &Program, f: FlowId, s: StateId) -> Diag {
    let flow = p.flow(f);
    let (record, state) = (&p.ty(flow.record).info.name, p.qualified(&p.state(s).info));
    let what = format!("a flow follows one `{record}`, and in a list, a set or a key none has a name");
    Diag::error("E-FLOW-EDGE", flow.info.name_span, what).with_decl(p.qualified(&flow.info)).with_note(format!(
        "in the state `{state}` nothing says which `{record}` is which: keep them in a Map, each under its key"
    ))
}

/// A deadline writes its record as a statement would, and none reaches into an `Option`, a variant or a tuple.
fn hidden(p: &Program, stand: &Stand) -> Option<Diag> {
    let flow = p.flow(stand.flow);
    let (i, edge) = flow.edges.iter().enumerate().find(|(_, e)| e.after.is_some())?;
    if stand.hops.iter().all(|h| matches!(h, Hop::Field(_) | Hop::MapValue)) {
        return None;
    }
    let (record, state) = (&p.ty(flow.record).info.name, p.qualified(&p.state(stand.state).info));
    let what = format!(
        "`after:` finds a `{record}` by its fields and keys, and in `{state}` it stands in an `Option`, a variant or a tuple"
    );
    let note = format!("keep each `{record}` in a state of its own, a Map, and its key where it stood");
    Some(
        Diag::error("E-FLOW-EDGE", edge.span, what)
            .with_note(note)
            .with_decl(p.qualified(&flow.info))
            .with_at(format!("edge[{i}]")),
    )
}

/// An edge whose rule never writes what the flow is about.
fn idle_edges(p: &Program, f: FlowId, writes: &[Vec<Write<'_>>]) -> Vec<Diag> {
    let flow = p.flow(f);
    let idle = flow.edges.iter().enumerate().filter_map(|(i, e)| {
        let via = e.via?;
        if writes.get(via.index())?.iter().any(|w| w.flow == f) {
            return None;
        }
        let what = format!("`{}` never writes {}, so it takes no edge", p.rule(via).info.name, field_name(p, flow));
        Some(Diag::error("E-FLOW-EDGE", e.span, what).with_at(format!("edge[{i}]")))
    });
    idle.collect()
}

/// A subject that does more than read: whether a move is legal or not, asking has changed nothing.
fn busy_subjects(p: &Program, fns: &[Effects], flow: &FlowDecl) -> Vec<Diag> {
    let busy = flow.edges.iter().enumerate().filter_map(|(i, e)| {
        let subject = e.by?.f;
        let info = &p.func(subject).info;
        let labels = fns.get(subject.index())?.labels(p, info.module);
        let found = labels.into_iter().find(|l| !may_tell_who(p, l))?;
        let what = format!("`by: {}` only asks, so it cannot have the effect `{found}`", info.name);
        Some(Diag::error("E-EFFECT-KIND", e.span, what).with_at(format!("edge[{i}]")))
    });
    busy.collect()
}

/// Edges out of one variant by one rule that ask different people: which of them it takes is known only when it has run,
/// and who may is asked before.
fn open_edges(p: &Program, flow: &FlowDecl) -> Vec<Diag> {
    let mut out = Vec::new();
    for (i, e) in flow.edges.iter().enumerate() {
        let first = flow.edges[..i].iter().find(|x| x.via == e.via && x.from == e.from);
        let (Some(first), Some(via)) = (first.filter(|x| x.by != e.by), e.via) else { continue };
        let who = |e: &Edge| e.by.map_or("whoever may call it".to_string(), |s| format!("`{}`", p.func(s.f).info.name));
        let what = format!(
            "`{}` can leave `{}` by two edges, one for {} and one for {}: who may call it then?",
            p.rule(via).info.name,
            variant_name(p, flow, e.from),
            who(first),
            who(e)
        );
        let d = Diag::error("E-OPEN", e.span, what)
            .with_at(format!("edge[{i}]"))
            .with_note("the caller is asked about before the rule runs: give both edges one `by:`, or each a rule");
        let alike = |d: Diag, one: &Edge, other: &Edge| {
            let edits = asks_as(p, one, other).into_iter().collect();
            d.with_alternative(format!("both for {}", who(other)), edits)
        };
        out.push(alike(alike(d, e, first), first, e));
    }
    out
}

/// Edge `e` with the `by:` of another one.
fn asks_as(p: &Program, e: &Edge, other: &Edge) -> Option<Edit> {
    let by = other.by_at.map(|at| p.snippet(at));
    Some(match (e.by_at, by) {
        (Some(span), Some(by)) => Edit { span, text: by.to_string() },
        (None, by) => {
            let end = e.span.hi.checked_sub(1)?;
            Edit { span: Span::new(e.span.file, end, end), text: format!(", {}", by?) }
        }
        (Some(at), None) => {
            let before = p.snippet(Span::new(at.file, e.span.lo, at.lo)).trim_end().strip_suffix(',')?;
            let lo = e.span.lo + u32::try_from(before.len()).ok()?;
            Edit { span: Span::new(at.file, lo, at.hi), text: String::new() }
        }
    })
}

/// A write that no edge of its rule allows, whatever the field holds.
fn no_edge(p: &Program, rule: &RuleDecl, w: &Write<'_>) -> Option<Diag> {
    let (Reach::Field, Some(value)) = (w.reach, w.value) else { return None };
    let flow = p.flow(w.flow);
    let mine: BTreeSet<u32> = flow.edges.iter().filter(|e| e.via == Some(w.rule)).map(|e| e.to).collect();
    let mut found = Vec::new();
    let says_all = variants_written(value, &mut found);
    let bad: Option<(Span, String)> = match found.into_iter().find(|(tag, _)| !mine.contains(tag)) {
        Some((tag, at)) => Some((at, format!("to `{}`", variant_name(p, flow, tag)))),
        None if !says_all && mine.is_empty() => Some((w.place.span, "at all".to_string())),
        None => None,
    };
    let (at, to) = bad?;
    let what =
        format!("no `@edge` of `{}` lets `{}` move {} {to}", flow.info.name, rule.info.name, field_name(p, flow));
    let edge = format!("`@edge(.. -> .., via: {})`", rule.info.name);
    Some(Diag::error("E-FLOW-MOVE", at, what).with_note(format!("a legal move is an {edge} on the flow")))
}

/// Each variant that `value` writes out, in every branch. `false`: it can give one that is not written here.
fn variants_written(value: &Expr, out: &mut Vec<(u32, Span)>) -> bool {
    match &value.kind {
        ExprKind::If { then, els, .. } => variants_written(then, out) & variants_written(els, out),
        ExprKind::Match { arms, .. } => arms.iter().fold(true, |all, a| variants_written(&a.value, out) & all),
        ExprKind::Fail(_) => true,
        _ => match variant_written(value) {
            Some(tag) => {
                out.push((tag, value.span));
                true
            }
            None => false,
        },
    }
}

fn field_name(p: &Program, flow: &FlowDecl) -> String {
    let record = p.ty(flow.record);
    let field = match &record.def {
        TypeDef::Record(fields) => fields.get(flow.field as usize).map_or("?", |f| f.name.as_str()),
        _ => "?",
    };
    format!("`{}.{field}`", record.info.name)
}

fn variant_name<'p>(p: &'p Program, flow: &FlowDecl, tag: u32) -> &'p str {
    p.flow_variant(flow, tag).unwrap_or("?")
}

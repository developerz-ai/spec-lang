//! Types, claims, constants, states, functions and rules.

use super::atomic::held;
use super::instance::Args;
use super::lent::{self, Gives};
use super::{ClaimSlot, Code, Lowerer, R, refuse};
use crate::expand::Tick;
use crate::node::{Expr, ExprKind, Via};
use crate::program::*;
use crate::ty::{ClaimId, LTy};
use spec_lang_ir as ir;
use spec_lang_ir::{ConstId, EventId, FnId, RuleId, RuleKind, StateId, TypeId};
use spec_lang_syntax::Span;

/// Fields of a record or variant: types, checks and defaults (closed expressions).
fn fields<'p>(low: &mut Lowerer<'p>, decl: &str, fs: &'p [ir::Field]) -> R<Vec<Field>> {
    refuse::fields(fs)?;
    let mut out = Vec::new();
    for f in fs {
        let ty = low.erase(&f.ty);
        let check = low.dty(&f.ty);
        let default = match &f.default {
            Some(d) => Some(held(&ty, Code::new(low, decl.to_string()).expr(d)?)),
            None => None,
        };
        let labels = kinds(low.prog.labels_of(&f.labels, &f.ty));
        out.push(Field { name: f.name.to_string(), ty, check, default, labels });
    }
    Ok(out)
}

/// Whether what is being lowered is a generic declaration itself, not one made of it.
fn is_template(low: &Lowerer<'_>, generics: &[ir::Generic]) -> bool {
    !generics.is_empty() && low.targs.is_empty()
}

pub(super) fn lower_type(low: &mut Lowerer<'_>, id: TypeId) -> R<TypeDecl> {
    let prog = low.prog;
    let d = prog.ty(id);
    refuse::declaration(&d.info)?;
    let mut info = low.info(&d.info);
    // Those written on it alone: where its name stands, what is made of it stands too, `decode` of a layout, and the labels
    // of what that gives are not the type's.
    info.labels = kinds(ir::LabelSet::of(&d.info.labels));
    let builtin = id == prog.option_type || id == prog.result_type;
    let def = match &d.def {
        _ if is_template(low, &d.generics) => TypeDef::Template,
        _ if builtin => {
            let ir::TypeDef::Sum(vs) = &d.def else { return Err(spec_lang_diag::Diag::load("bad built-in type")) };
            let variants = vs.iter().map(|v| Variant { name: v.name.clone(), fields: Vec::new(), height: 1 }).collect();
            TypeDef::Sum { variants }
        }
        ir::TypeDef::Alias(t) => TypeDef::Alias { of: low.dty(t) },
        ir::TypeDef::Record(fs) => TypeDef::Record { fields: fields(low, &info.qualified, fs)? },
        ir::TypeDef::Sum(vs) => {
            let mut variants = Vec::new();
            for (tag, v) in vs.iter().enumerate() {
                let Some(height) = low.shapes.variant(id, super::id32(tag)) else {
                    return Err(spec_lang_diag::Diag::error(
                        "E-DECL-CYCLE",
                        v.span,
                        "a variant without a finite value",
                    )
                    .with_decl(info.qualified));
                };
                variants.push(Variant {
                    name: v.name.clone(),
                    fields: fields(low, &info.qualified, &v.fields)?,
                    height,
                });
            }
            TypeDef::Sum { variants }
        }
        ir::TypeDef::Rules(set) => TypeDef::RuleSet { rules: set.rules.clone() },
    };
    let layout = prog.layout_of(id).filter(|l| l.claim.is_some()).and_then(|l| {
        let least = l.least(prog)?;
        Some(Layout { room: l.size.map(|size| size.saturating_sub(least)), open: l.open(prog) })
    });
    let is_view = matches!(def, TypeDef::Record { .. } | TypeDef::Sum { .. }) && !low.targs.is_plain();
    let view_of = is_view.then(|| low.type_instance(id, Args::plain(low.targs.of.clone())));
    let sentence = prog.sentence(id);
    Ok(TypeDecl { info, builtin, recursive: low.shapes.is_recursive(id), layout, view_of, sentence, def })
}

pub(super) fn lower_claim(low: &mut Lowerer<'_>, id: ClaimId) -> R<Claim> {
    let prog = low.prog;
    let ClaimSlot { src, self_ty, of } = &low.claims[id.index()];
    let (src, self_ty) = (*src, self_ty.clone());
    let whole = ir::Ty::Where(Box::new(src.self_ty.clone()), of.clone());
    // Nothing in them is a parameter any more.
    low.targs = low.given(&of.args);
    let texts = match prog.fitting(&whole) {
        Some(ir::Patterned::Texts(texts)) => Some(texts),
        // The check stage lets no type through that is empty.
        Some(ir::Patterned::Nothing) | None => None,
    };
    let text = prog.snippet(src.expr.span).to_string();
    let decl = format!("{}: claim `{text}`", prog.module(src.module).name);
    let mut t = Code::new(low, decl);
    t.bind("self", self_ty.clone());
    let body = t.expr(&src.expr)?;
    Ok(Claim { module: src.module, self_ty, body, text, texts })
}

pub(super) fn lower_const(low: &mut Lowerer<'_>, id: ConstId) -> R<Const> {
    let prog = low.prog;
    let d = prog.constant(id);
    refuse::declaration(&d.info)?;
    let info = low.info(&d.info);
    let declared = d.ty.as_ref().map(|t| low.dty(t));
    let value = Code::new(low, info.qualified.clone()).expr(&d.value)?;
    Ok(Const { info, ty: value.ty.clone(), declared, value })
}

pub(super) fn lower_state(low: &mut Lowerer<'_>, id: StateId) -> R<State> {
    let prog = low.prog;
    let d = prog.state(id);
    refuse::declaration(&d.info)?;
    let info = low.info(&d.info);
    let ty = low.erase(&d.ty);
    let check = low.dty(&d.ty);
    let init = match &d.init {
        Some(e) => Some(held(&ty, Code::new(low, info.qualified.clone()).expr(e)?)),
        None => None,
    };
    Ok(State { info, ty, check, init, role: StateRole::Program, level: None })
}

/// Parameters: typed, checked, defaults with the earlier parameters in scope.
pub(super) fn params<'p>(t: &mut Code<'_, 'p>, ps: &'p [ir::Param]) -> R<Vec<Param>> {
    let mut out = Vec::new();
    for p in ps {
        let ty = t.low.erase(&p.ty);
        let check = t.low.dty(&p.ty);
        let default = match &p.default {
            Some(d) => Some(t.expr(d)?),
            None => None,
        };
        t.bind(&p.name, ty.clone());
        let labels = kinds(t.low.labels.at(p.span));
        let owned = match (p.mode, &p.ty) {
            (ir::Mode::Own, ir::Ty::Named(of, _)) => t.low.ledger(*of),
            _ => None,
        };
        out.push(Param { name: p.name.to_string(), ty, check, default, labels, trusted: false, owned });
    }
    Ok(out)
}

pub(super) fn lower_event(low: &mut Lowerer<'_>, id: EventId) -> R<Event> {
    let d = low.prog.event(id);
    refuse::declaration(&d.info)?;
    refuse::params(&d.params)?;
    let info = low.info(&d.info);
    let params = params(&mut Code::new(low, info.qualified.clone()), &d.params)?;
    Ok(Event { info, params, listeners: d.listeners.clone() })
}

fn extern_of(f: &ir::Foreign, uses: &[String]) -> Extern {
    let (library, symbol) = match f.symbol.split_once('#') {
        Some((l, s)) => (l.to_string(), s.to_string()),
        None => (String::new(), f.symbol.clone()),
    };
    Extern { lang: f.lang.clone(), library, symbol, effects: uses.to_vec() }
}

/// A body and its result: declared, or found from the body.
fn body<'p>(
    t: &mut Code<'_, 'p>,
    body: &'p ir::Body,
    decl: &ir::DeclInfo,
    result: &'p Option<ir::Ty>,
    uses: &[String],
    lower: impl FnOnce(&mut Code<'_, 'p>, &'p ir::Expr) -> R<Expr>,
) -> R<(Body, LTy, Option<crate::ty::DTy>)> {
    let declared = result.as_ref().map(|r| (t.low.erase(r), t.low.dty(r)));
    let x = match body {
        ir::Body::Define(e) | ir::Body::Machine(e) => lower(t, e)?,
        // A hole with the name of the declaration.
        ir::Body::Declared => Expr::new(ExprKind::Hole(decl.name.clone()), LTy::Never, decl.span),
        ir::Body::Foreign(f) => {
            let ty = declared.as_ref().map_or(LTy::Unit, |(l, _)| l.clone());
            return Ok((Body::Extern(extern_of(f, uses)), ty, declared.map(|(_, d)| d)));
        }
        ir::Body::Native(op) => {
            return Err(t.unsupported(decl.span, format!("`foreign {} \"{}\"`", op.stage(), op.symbol())));
        }
    };
    let ty = match &declared {
        Some((l, _)) => l.clone(),
        None if x.ty == LTy::Never => LTy::Unit,
        None => x.ty.clone(),
    };
    let is_machine = matches!(body, ir::Body::Machine(_));
    Ok((if is_machine { Body::Machine(x) } else { Body::Expr(x) }, ty, declared.map(|(_, d)| d)))
}

/// What stands around a body.
#[derive(Default)]
struct Contracts {
    pre: Vec<Contract>,
    olds: Vec<(String, Expr)>,
    post: Vec<Contract>,
}

/// The contracts of a declaration whose parameters are bound, and which gives a `result`.
fn contracts<'p>(
    t: &mut Code<'_, 'p>,
    pre: &'p [ir::Contract],
    post: &'p [ir::Contract],
    result: &LTy,
    lent: Option<(&'p [ir::Param], &Gives)>,
) -> R<Contracts> {
    let prog = t.low.prog;
    let one = |cond: Expr, c: &ir::Contract| Contract { cond, span: c.span, text: prog.snippet(c.span).to_string() };
    let pre = pre.iter().map(|c| Ok(one(t.expr(&c.cond)?, c))).collect::<R<Vec<_>>>()?;
    let mut before = Vec::new();
    for c in post {
        ir::visit::walk_expr(prog, &c.cond, &mut |x| {
            if let ir::ExprKind::Old(e) = &x.kind {
                before.push(&**e);
            }
        });
    }
    let mut olds = Vec::new();
    for e in before {
        olds.push((t.name("old"), t.expr(e)?));
        t.olds.extend(olds.last().map(|(name, _)| (e.id, name.clone())));
    }
    let mark = t.mark();
    olds.iter().for_each(|(name, e)| t.bind(name, e.ty.clone()));
    t.bind(lent::RESULT, result.clone());
    let post = post.iter().map(|c| {
        let cond = match lent {
            Some((params, gives)) => t.promised(params, gives, &c.cond)?,
            None => t.expr(&c.cond)?,
        };
        Ok(one(cond, c))
    });
    let post = post.collect::<R<Vec<_>>>()?;
    t.reset(mark);
    t.olds.clear();
    Ok(Contracts { pre, olds, post })
}

pub(super) fn lower_fn(low: &mut Lowerer<'_>, id: FnId) -> R<Func> {
    let prog = low.prog;
    let d = prog.func(id);
    refuse::func(d)?;
    let info = low.info(&d.info);
    let template = is_template(low, &d.generics);
    let mut t = Code::new(low, info.qualified.clone());
    let (params, guards, (body, result, result_check), contracts) = if template {
        (Vec::new(), Vec::new(), (Body::Template, LTy::Unit, None), Contracts::default())
    } else {
        let params = params(&mut t, &d.params)?;
        let guards = access(&mut t, &d.access)?;
        let made = body(&mut t, &d.body, &d.info, &d.result, &d.uses, |t, e| t.expr(e))?;
        let contracts = contracts(&mut t, &d.pre, &d.post, &made.1, None)?;
        (params, guards, made, contracts)
    };
    // `refuse::func` lets through nothing that would fill the empty ones.
    Ok(Func {
        info,
        params,
        result,
        result_check,
        result_trusted: false,
        guards,
        pre: contracts.pre,
        body,
        post: contracts.post,
        olds: contracts.olds,
        uses: d.uses.clone(),
        triggers: d.triggers.iter().filter_map(ir::Trigger::word).map(crate::manifest_of::note).collect::<R<_>>()?,
        budget: budget(&d.budget),
        memo: d.memo.filter(|_| !template).map(|m| m.size),
        copy_of: None,
        view_of: None,
    })
}

/// `core.crash()` as the call that a step of a trace is: it changes nothing, and nobody makes it.
pub(super) fn crash(low: &mut Lowerer<'_>) -> Rule {
    let d = low.prog.rule(low.prog.core.ids.crash);
    let info = low.info(&d.info);
    nothing(info, d.info.span)
}

/// A rule that does nothing.
fn nothing(info: Info, span: Span) -> Rule {
    Rule {
        info,
        params: Vec::new(),
        result: LTy::Unit,
        result_check: None,
        result_trusted: false,
        kind: RuleKind::Rule,
        guards: Vec::new(),
        replay: None,
        pre: Vec::new(),
        body: Body::Expr(Expr::new(ExprKind::Unit, LTy::Unit, span)),
        post: Vec::new(),
        olds: Vec::new(),
        uses: Vec::new(),
        triggers: Vec::new(),
        budget: Budget::default(),
        task: None,
        first_of: None,
        on_behalf: None,
        asked: Vec::new(),
    }
}

fn budget(b: &ir::Budget) -> Budget {
    let ir::Budget { within, no_alloc } = b;
    let within = within.as_ref().map(|w| Within { limit: w.limit, per: w.per, over: w.over });
    Budget { within, no_alloc: no_alloc.is_some() }
}

fn retry(r: &ir::Retry) -> Retry {
    let ir::Retry { tries, on, backoff, exhausted, span: _ } = r;
    let on = on.as_ref().map(|e| e.name.clone());
    Retry { tries: *tries, on, backoff: *backoff, exhausted: exhausted.clone() }
}

/// The clauses of an `@access`. None sees what another binds.
fn access<'p>(t: &mut Code<'_, 'p>, clauses: &'p [ir::Guard]) -> R<Vec<Guard>> {
    // `@access(true)` lets everybody in: it is for who reads the program.
    let asks = clauses.iter().filter(|g| !matches!(g.cond.kind, ir::ExprKind::Bool(true)));
    asks.map(|g| guard(t, &[], g, GuardKind::Access)).collect()
}

/// A clause that may read what those `before` it bind.
fn guard<'p>(t: &mut Code<'_, 'p>, before: &[&'p ir::Guard], g: &'p ir::Guard, kind: GuardKind) -> R<Guard> {
    let cond = t.behind(before, &g.cond, &|_, _| Ok(Expr::new(ExprKind::Bool(false), LTy::Bool, g.span)))?;
    let error = t.refusal(before, &g.error)?;
    Ok(Guard { cond, error, kind, span: g.span, via: Via::default() })
}

pub(super) fn lower_rule<'p>(low: &mut Lowerer<'p>, id: RuleId) -> R<Rule> {
    let prog = low.prog;
    let d = prog.rule(id);
    refuse::rule(d)?;
    let info = low.info(&d.info);
    if is_template(low, &d.generics) {
        return Ok(Rule { kind: d.kind, body: Body::Template, ..nothing(info, d.info.span) });
    }
    let gives = low.gives(id)?;
    let mut t = Code::new(low, info.qualified.clone());
    if let (Some(_), ir::Body::Foreign(f)) = (&gives, &d.body) {
        return Err(t.unsupported(f.span, "a `foreign` body that changes a place"));
    }
    let params = params(&mut t, &d.params)?;
    let replay = d.idempotent.as_ref().map(|key| t.expr(key)).transpose()?.map(|key| Replay { key });
    let written: Vec<&ir::Guard> = d.guards.iter().collect();
    let mut guards = access(&mut t, &d.access)?;
    let (mut edges, asked) = super::flows::edge_guards(&mut t, id, &d.entry_moves)?;
    guards.append(&mut edges);
    for (i, g) in d.guards.iter().enumerate() {
        guards.push(guard(&mut t, &written[..i], g, GuardKind::Guard)?);
    }
    let (body, result, result_check) = body(&mut t, &d.body, &d.info, &d.result, &d.uses, |t, e| {
        let asked = |t: &mut Code<'_, 'p>| t.naming(d, |t| t.behind(&written, e, &Code::refused));
        match &gives {
            Some(gives) => t.leaving(&d.params, gives, asked),
            None => asked(t),
        }
    })?;
    let (result, result_check) = match &gives {
        Some(gives) => (gives.ty(), gives.check(result_check, t.low.left(&d.params))),
        None => (result, result_check),
    };
    let post = gives.as_ref().map(|gives| (&d.params[..], gives));
    let contracts = contracts(&mut t, &d.pre, &d.post, &result, post)?;
    let mut triggers = Vec::new();
    for word in &d.triggers {
        match word {
            // Its event has it among its listeners.
            ir::Trigger::Event { .. } => {}
            ir::Trigger::Word { word, timer: None } => triggers.push(crate::manifest_of::note(word)?),
            // The kernel calls the rule.
            ir::Trigger::Word { word, timer: Some(timer) } => {
                let next = t.low.fn_instance(timer.next, Args::default());
                let args = t.exprs(&timer.args)?;
                let timeless = t.low.prog.is_the_same_at_any_time(id);
                t.low.ticks.push(Tick { rule: id, next, args, word: word.name.clone(), timeless });
            }
        }
    }
    // `refuse::rule` lets through nothing that would fill the empty ones.
    Ok(Rule {
        info,
        params,
        result,
        result_check,
        result_trusted: false,
        kind: d.kind,
        guards,
        replay,
        pre: contracts.pre,
        body,
        post: contracts.post,
        olds: contracts.olds,
        uses: d.uses.clone(),
        triggers,
        budget: budget(&d.budget),
        task: (d.kind == RuleKind::Task).then(|| Task { retry: d.retry.iter().map(retry).collect() }),
        first_of: None,
        on_behalf: None,
        asked,
    })
}

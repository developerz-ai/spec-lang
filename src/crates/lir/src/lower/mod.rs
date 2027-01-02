//! IR to LIR, each declaration on its own. Every type is the one the program was given (`spec_lang_types`): nothing is
//! typed here, so a program that is ill-typed never arrives. Anything the LIR cannot say is `E-UNSUPPORTED` at its span.

mod atomic;
mod bytes;
mod checks;
mod code;
mod cond;
mod decls;
mod device;
mod entries;
mod expr;
mod flows;
mod handlers;
mod instance;
mod lent;
mod member;
mod number;
mod owned;
mod pattern;
mod refuse;
mod shown;
mod stmt;
mod worlds;

use crate::eval::value::Value;
use crate::eval::{Env, Machine};
use crate::expand::{Tick, expand};
use crate::node::{Expr, ExprKind, Via};
use crate::program::*;
use crate::ty::{ClaimId, DTy, GenericArg, LTy};
use crate::walk::exprs;
use spec_lang_diag::Diag;
use spec_lang_ir as ir;
use spec_lang_ir::num::F64;
use spec_lang_ir::{ConstId, DeclRef, EventId, FnId, RangeTy, RuleId, StateId, Ty, TyArg};
use spec_lang_syntax::Span;
use spec_lang_types::{Checked, Labels, Typed};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) use code::{Code, R};
use instance::{Args, Instances};

/// Lower a whole program. Every error found is returned, deduplicated.
pub fn lower(program: &Checked) -> Result<Lir, Vec<Diag>> {
    let Checked { prog, typed, labels, .. } = program;
    let mut errors = refuse::program(prog);
    if !errors.is_empty() {
        return Err(errors);
    }
    let mut low = Lowerer {
        prog,
        typed,
        labels,
        shapes: ir::Shapes::of(prog),
        claims: Vec::new(),
        instances: Instances::default(),
        targs: Args::default(),
        flat: flat_names(prog),
        owned: owned::types(prog),
        ticks: Vec::new(),
        sizeless: None,
    };
    let own = prog.core.ids;
    let mut types = each(&mut errors, own.first_type.index(), |i| decls::lower_type(&mut low, ir::TypeId(i)));
    let consts = each(&mut errors, prog.consts.len(), |i| decls::lower_const(&mut low, ConstId(i)));
    let mut states = each(&mut errors, prog.states.len(), |i| decls::lower_state(&mut low, StateId(i)));
    states.append(&mut low.ledgers());
    states.append(&mut low.device_states(&states));
    let mut fns = each(&mut errors, own.first_fn.index(), |i| decls::lower_fn(&mut low, FnId(i)));
    let may_crash = prog.laws.iter().any(|l| checks::traces_crash(prog, l));
    low.instances.first_rule = own.first_rule.0 + u32::from(may_crash);
    let mut rules = each(&mut errors, own.first_rule.index(), |i| decls::lower_rule(&mut low, RuleId(i)));
    if may_crash {
        // A step of a trace can be one. Behind the program's rules it has the number that it has in the source's tree.
        if own.crash == own.first_rule {
            rules.push(decls::crash(&mut low));
        } else {
            errors.push(Diag::unsupported(prog.rule(own.crash).info.span, "a crash behind another rule of core"));
        }
    }
    let events = each(&mut errors, prog.events.len(), |i| decls::lower_event(&mut low, EventId(i)));
    let handlers =
        each(&mut errors, own.first_handler.index(), |i| handlers::lower_handler(&mut low, ir::HandlerId(i)));
    // An arm takes what its operation does, so a handler that did not lower leaves its pretends unread.
    let read = if handlers.len() == own.first_handler.index() { prog.pretends.len() } else { 0 };
    let pretends = each(&mut errors, read, |i| handlers::lower_pretend(&mut low, ir::PretendId(i), &handlers));
    let mut flows = each(&mut errors, prog.flows.len(), |i| flows::lower_flow(&mut low, ir::FlowId(i)));
    let asks = (0..).map(ir::StateId).zip(&prog.states).filter(|(_, s)| !s.access.is_empty());
    let rows = asks.map(|(state, s)| Rows { state, grants: s.access.clone() }).collect();
    let queries = (0..).map(ir::FnId).zip(&prog.fns).filter(|(_, f)| !f.access.is_empty()).map(|(id, _)| id).collect();
    let tests = each(&mut errors, prog.tests.len(), |i| checks::lower_test(&mut low, ir::TestId(i)));
    let laws = each(&mut errors, prog.laws.len(), |i| checks::lower_law(&mut low, ir::LawId(i)));
    let checks = checks::checks(&mut low).unwrap_or_else(|d| {
        errors.push(d);
        Vec::new()
    });
    // Claims and what is made on demand come last: lowering one can name another.
    let mut claims = Vec::new();
    let (mut claim, mut ty, mut func, mut rule) = (0, 0, 0, 0);
    loop {
        let at = if claim < low.claims.len() {
            let of = low.claims[claim].src.expr.span;
            keep(&mut errors, &mut claims, decls::lower_claim(&mut low, ClaimId(id32(claim))));
            claim += 1;
            of
        } else if let Some((of, args)) = low.instances.types.get(ty).cloned() {
            low.targs = args;
            errors.extend(refuse::word(prog, DeclRef::Type(of)));
            keep(&mut errors, &mut types, decls::lower_type(&mut low, of));
            ty += 1;
            prog.ty(of).info.name_span
        } else if let Some((of, args)) = low.instances.fns.get(func).cloned() {
            low.targs = args;
            errors.extend(refuse::word(prog, DeclRef::Fn(of)));
            keep(&mut errors, &mut fns, decls::lower_fn(&mut low, of));
            func += 1;
            prog.func(of).info.name_span
        } else if let Some((of, args)) = low.instances.rules.get(rule).cloned() {
            low.targs = args;
            keep(&mut errors, &mut rules, decls::lower_rule(&mut low, of));
            rule += 1;
            prog.rule(of).info.name_span
        } else {
            break;
        };
        if let Some(what) = low.sizeless.take() {
            errors.push(Diag::unsupported(at, what));
        }
        if low.instances.too_many() {
            errors.push(Diag::new(
                spec_lang_diag::Severity::Error,
                "E-UNSUPPORTED",
                "unsupported: so many type arguments",
            ));
            break;
        }
    }
    for (flow, d) in flows.iter_mut().zip(&prog.flows) {
        flow.records = low.instances_of(d.record);
    }
    let made = types.iter_mut().skip(own.first_type.index()).map(|t| &mut t.info);
    let made = made.chain(fns.iter_mut().skip(own.first_fn.index()).map(|f| &mut f.info));
    let made = made.map(|info| (&mut info.module, info.span));
    let modules = modules(prog, made.chain(claims.iter_mut().map(|c| (&mut c.module, c.body.span))).collect());
    let modules = modules.unwrap_or_else(|d| {
        errors.push(d);
        Vec::new()
    });
    if !errors.is_empty() {
        let mut seen = Vec::new();
        errors.retain(|d: &Diag| {
            let key = (d.code, d.span, d.message.clone());
            let new = !seen.contains(&key);
            seen.push(key);
            new
        });
        return Err(errors);
    }
    let (devices, ticks) = (low.devices(), std::mem::take(&mut low.ticks));
    let mut lir = Lir {
        modules,
        types,
        claims,
        consts,
        states,
        devices,
        fns,
        rules,
        tests,
        laws,
        checks,
        apps: Vec::new(),
        handlers,
        pretends,
        events,
        // The lowering takes no form yet that would fill these.
        flows,
        rows,
        queries,
        kernel: None,
        durations: Vec::new(),
        patterns: prog
            .patterns
            .iter()
            .map(|p| Pattern { text: p.text.clone(), automaton: p.automaton.clone() })
            .collect(),
        kinds: Vec::new(),
        vias: vec![Vec::new()],
        option_type: prog.option_type,
        result_type: prog.result_type,
        libraries: prog.libraries.iter().map(|l| Library { name: l.name.clone(), from: l.from.clone() }).collect(),
        sources: copy_sources(&prog.sources),
        labels: labels.clone(),
    };
    expand(&mut lir, ticks, !prog.apps.is_empty())?;
    let mut errors: Vec<Diag> = Vec::new();
    for l in lir.laws.iter().filter(|l| l.beside.is_some() && !lir.devices.is_empty()) {
        let what = "a law over two traces of a program with a device";
        errors.push(Diag::unsupported(l.info.span, what).with_decl(l.info.qualified.clone()));
    }
    if lir.tests.iter().map(|t| &t.given).chain(lir.laws.iter().map(|l| &l.given)).any(|given| given.len() > 1) {
        worlds::settle(&lir)?;
    }
    if lir.laws.iter().any(|l| l.timed) {
        lir.durations = durations(prog, &lir);
    }
    horizons(&mut lir);
    draw_no_constant_without_a_value(&mut lir);
    crate::names::instances(&mut lir);
    let facts = crate::facts::Facts::of(&lir);
    for a in &prog.apps {
        match crate::manifest_of::manifest(prog, &facts, a) {
            Ok(m) => lir.apps.push(m),
            Err(d) => errors.push(d.with_decl(prog.qualified(&a.info))),
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let intervals = crate::facts::bounds::mark(&mut lir);
    crate::trust::trust(&mut lir, &intervals);
    Ok(lir)
}

/// The modules of the program, and behind them each library of nothing but words of which something is in `made`: the
/// modules that types, functions and claims stand in, which get the number it has here.
fn modules(prog: &ir::Program, mut made: Vec<(&mut ir::ModuleId, Span)>) -> R<Vec<Module>> {
    let module = |m: &ir::Module, id: ir::ModuleId| Module {
        id,
        name: m.name.clone(),
        path: m.path.clone(),
        vocabularies: m.vocabularies.clone(),
    };
    let mut out: Vec<Module> = prog.modules.iter().filter(|m| !m.is_words_only()).map(|m| module(m, m.id)).collect();
    // They are the last, so no number given here is that of a later one.
    for words in prog.modules.iter().filter(|m| m.is_words_only()) {
        let id = ir::ModuleId(id32(out.len()));
        let mut first = None;
        for (m, span) in made.iter_mut().filter(|(m, _)| **m == words.id) {
            **m = id;
            first = first.or(Some(*span));
        }
        let Some(first) = first else { continue };
        if out.iter().any(|m| m.name == words.name) {
            return Err(Diag::unsupported(first, format!("a module with the name of the library `{}`", words.name)));
        }
        out.push(module(words, id));
    }
    Ok(out)
}

/// The lengths of time a trace may let pass (`README.md`, Lengths). A constant without a value fails where it is read.
fn durations(prog: &ir::Program, lir: &Lir) -> Vec<i128> {
    let mut all = prog.lengths();
    all.insert(0);
    let mut m = Machine::nowhere(lir);
    let own = prog.own().filter_map(|d| if let DeclRef::Const(c) = d { Some(lir.constant(c)) } else { None });
    all.extend(own.filter(|c| c.ty == LTy::Time).filter_map(|c| match m.eval(&mut Env::default(), &c.value) {
        Ok(Value::Time(t)) => Some(t),
        _ => None,
    }));
    all.into_iter().collect()
}

/// What a check mentions has the constants that a draw may take. One without a value fails where it is read, and is in none.
fn draw_no_constant_without_a_value(lir: &mut Lir) {
    let checks = lir.tests.iter().map(|t| &t.mentions).chain(lir.laws.iter().map(|l| &l.mentions));
    let mentioned: BTreeSet<ConstId> = checks.flat_map(|m| &m.consts).copied().collect();
    let mut m = Machine::nowhere(lir);
    let empty: BTreeSet<ConstId> = mentioned.into_iter().filter(|c| m.constant(*c).is_err()).collect();
    let checks = lir.tests.iter_mut().map(|t| &mut t.mentions).chain(lir.laws.iter_mut().map(|l| &mut l.mentions));
    checks.for_each(|m| m.consts.retain(|c| !empty.contains(c)));
}

/// Which laws ask what comes after their trace, and for how long at most (`README.md`, The fair end).
fn horizons(lir: &mut Lir) {
    let mut asked = Vec::new();
    for l in &lir.laws {
        let mut limits: Vec<Option<&Expr>> = Vec::new();
        exprs(&l.body, &mut |x| {
            if let ExprKind::Liveness { within, .. } = &x.kind {
                limits.push(within.as_deref());
            }
        });
        let mut m = Machine::nowhere(lir);
        let ahead = !limits.is_empty();
        let times = limits.into_iter().map(|d| match m.eval(&mut Env::default(), d?) {
            Ok(Value::Time(d)) => Some(d),
            _ => None,
        });
        asked.push((ahead, times.collect::<Option<Vec<i128>>>().and_then(|all| all.into_iter().max())));
    }
    for (l, (ahead, horizon)) in lir.laws.iter_mut().zip(asked) {
        (l.ahead, l.horizon) = (ahead, horizon);
    }
}

/// The program's files again, for [`Lir::sources`].
fn copy_sources(from: &spec_lang_syntax::SourceMap) -> spec_lang_syntax::SourceMap {
    let mut to = spec_lang_syntax::SourceMap::new();
    let mut id = 0;
    while let Some(f) = from.get(spec_lang_syntax::FileId(id)) {
        to.add(spec_lang_syntax::SourceFile::new(f.path.clone(), f.text.clone(), f.first_line));
        id += 1;
    }
    to
}

pub(crate) fn id32(i: usize) -> u32 {
    u32::try_from(i).unwrap_or(u32::MAX)
}

fn keep<T>(errors: &mut Vec<Diag>, out: &mut Vec<T>, lowered: R<T>) {
    match lowered {
        Ok(x) => out.push(x),
        Err(d) => errors.push(d),
    }
}

/// Declarations `0..n` lowered in their order, without those that have an error.
fn each<T>(errors: &mut Vec<Diag>, n: usize, mut lower: impl FnMut(u32) -> R<T>) -> Vec<T> {
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        keep(errors, &mut out, lower(id32(i)));
    }
    out
}

/// A claim found while building a declared type.
#[derive(Debug)]
pub(crate) struct ClaimSlot<'p> {
    /// Which claim of the program it is. Here claims are numbered by first use.
    pub(crate) of: ir::ClaimUse,
    pub(crate) src: &'p ir::Claim,
    pub(crate) self_ty: LTy,
}

/// Program-wide lowering state.
#[derive(Debug)]
pub(crate) struct Lowerer<'p> {
    pub(crate) prog: &'p ir::Program,
    pub(crate) typed: &'p Typed,
    pub(crate) labels: &'p Labels,
    pub(crate) shapes: ir::Shapes,
    pub(crate) claims: Vec<ClaimSlot<'p>>,
    pub(crate) instances: Instances,
    /// What the type parameters of the declaration being lowered stand for; none of a generic one, which is no body.
    pub(crate) targs: Args,
    /// A size that an instance gave an array and none can have, as it is said.
    pub(crate) sizeless: Option<String>,
    /// The types with a ledger.
    owned: Vec<ir::TypeId>,
    /// The triggers met so far that fall due by themselves.
    pub(crate) ticks: Vec<Tick>,
    /// What a part of a use of a kind, `Taken.status`, or a member of a type is called as one word: `Taken_status`.
    flat: BTreeMap<(ir::ModuleId, &'p str), String>,
}

/// One word for each name with a dot, which no other declaration of its module has.
fn flat_names(prog: &ir::Program) -> BTreeMap<(ir::ModuleId, &str), String> {
    let all: Vec<&ir::DeclInfo> = prog.own().map(|d| prog.info(d)).collect();
    let mut taken: BTreeSet<(ir::ModuleId, String)> = all.iter().map(|i| (i.module, i.name.clone())).collect();
    let mut out = BTreeMap::new();
    for i in all.iter().filter(|i| i.name.contains('.')) {
        let mut name = i.name.replace('.', "_");
        while !taken.insert((i.module, name.clone())) {
            name.push('_');
        }
        out.insert((i.module, i.name.as_str()), name);
    }
    out
}

impl<'p> Lowerer<'p> {
    pub(crate) fn info(&mut self, i: &ir::DeclInfo) -> Info {
        let prog = self.prog;
        let targs = self.targs.clone();
        let args: Vec<GenericArg> = targs.of.iter().filter_map(|a| self.generic_arg(a)).collect();
        let mut qualified = prog.qualified(i);
        if !args.is_empty() {
            let named = |d: DeclRef| prog.qualified(prog.info(d));
            let text = ir::TyText { p: prog, name: &named, claim: &str::to_string };
            let written = targs.said.iter().filter_map(|a| match a {
                TyArg::Ty(t) => Some(text.ty(t)),
                TyArg::Size(n) => n.known().map(|n| n.to_string()),
                TyArg::Dim(_) => None,
            });
            let written: Vec<String> = written.collect();
            qualified = format!("{qualified}[{}]", written.join(", "));
        }
        Info {
            module: i.module,
            name: self.flat.get(&(i.module, i.name.as_str())).unwrap_or(&i.name).clone(),
            qualified,
            is_pub: i.is_pub,
            why: i.why.clone(),
            span: i.span,
            args,
            assume: i.assume.as_ref().map(|a| a.reason.clone()),
            // `refuse::declaration` lets nothing through that would fill these.
            place: None,
            notes: Vec::new(),
            labels: kinds(ir::LabelSet::of(&i.labels).join(self.labels.at(i.name_span))),
            via: Via::default(),
        }
    }

    /// A declared type with its claims erased.
    pub(crate) fn erase(&mut self, t: &Ty) -> LTy {
        let t = spec_lang_types::erase(self.prog, t, &self.targs.of);
        // `refuse::types` lets through none that is no type here.
        self.lty(&t).unwrap_or(LTy::Never)
    }

    /// A declared type, its claims interned.
    pub(crate) fn dty(&mut self, t: &Ty) -> DTy {
        match t {
            Ty::Unit => DTy::Unit,
            Ty::Bool => DTy::Bool,
            Ty::Int => DTy::Int,
            Ty::Text => DTy::Text,
            Ty::Time => DTy::Time,
            Ty::Date => DTy::Date,
            Ty::Url => DTy::Url,
            Ty::Regex => DTy::Regex,
            Ty::Bytes => DTy::Bytes,
            Ty::Token => DTy::Token,
            Ty::Float => DTy::Float,
            Ty::Word(w) => DTy::Word(*w),
            Ty::Decimal(_) => number::digits(t).map_or(DTy::Exact, |scale| DTy::Decimal { scale }),
            Ty::Qty(of, unit) => {
                let of = match &**of {
                    Ty::Decimal(_) => number::digits(t).map_or(DTy::Exact, |scale| DTy::Decimal { scale }),
                    of => self.dty(of),
                };
                DTy::Qty(Box::new(of), unit.clone())
            }
            Ty::Named(id, args) => {
                let args = self.as_said(args);
                DTy::Named(self.type_instance(*id, args))
            }
            Ty::Param(i) => match self.targs.said.get(*i as usize).and_then(TyArg::ty).cloned() {
                Some(t) => self.dty(&t),
                None => DTy::Unit,
            },
            Ty::Func(params, result) => {
                DTy::Func(params.iter().map(|x| self.erase(x)).collect(), Box::new(self.erase(result)))
            }
            Ty::Option(x) => DTy::Option(Box::new(self.dty(x))),
            Ty::List(x) => DTy::List(Box::new(self.dty(x))),
            Ty::Array(x, _) => {
                let size = if let LTy::Array(_, n) = self.erase(t) { n } else { 0 };
                DTy::Array(Box::new(self.dty(x)), size)
            }
            Ty::Atomic(x) => DTy::Atomic(Box::new(self.dty(x))),
            Ty::Set(x) => DTy::Set(Box::new(self.dty(x))),
            Ty::Map(k, v) => DTy::Map(Box::new(self.dty(k)), Box::new(self.dty(v))),
            Ty::Tuple(ts) => DTy::Tuple(ts.iter().map(|x| self.dty(x)).collect()),
            Ty::Range(r) => self.range(r),
            Ty::Len(of, lo, hi) => {
                // Lowering has read both as numbers of 32 bits.
                let size = |n: &ir::Size| n.known().and_then(|n| u64::try_from(n).ok()).unwrap_or_default();
                DTy::Len { of: Box::new(self.dty(of)), lo: size(lo), hi: size(hi) }
            }
            Ty::Where(b, c) => {
                let base = self.dty(b);
                DTy::Where(Box::new(base), self.claim(c))
            }
            Ty::Trace(set) => DTy::Trace(set.rules.clone()),
            Ty::Id(_) => {
                if let LTy::Id(of) = self.erase(t) {
                    DTy::Id(of)
                } else {
                    DTy::Unit
                }
            }
            // `refuse::types` lets none of these through.
            Ty::Data | Ty::RangeOf(_) | Ty::Replicated(..) => DTy::Unit,
        }
    }

    /// `lo..=hi` as a type: its ends as values of it are stored. The front end takes no other end.
    fn range(&mut self, r: &RangeTy) -> DTy {
        let (ends, inclusive) = ([r.lo, r.hi], r.inclusive);
        let digits = match &r.base {
            Ty::Int | Ty::Time => Some(0),
            base => number::digits(base),
        };
        let Some(digits) = digits else {
            let [lo, hi] = ends.map(|end| F64::ratio(end.num(), end.den()));
            return DTy::FloatRange { of: Box::new(self.dty(&r.base)), lo, hi, inclusive };
        };
        let [lo, hi] = ends.map(|end| end.exactly(digits).unwrap_or_default());
        match &r.base {
            Ty::Int => DTy::Range { lo, hi, inclusive },
            base => DTy::Between { of: Box::new(self.dty(base)), lo, hi, inclusive },
        }
    }

    /// A claim of the program, interned: one of a generic declaration once for each instance.
    fn claim(&mut self, of: &ir::ClaimUse) -> ClaimId {
        let args = of.args.iter().map(|a| a.subst(&self.targs.said)).collect();
        let of = ir::ClaimUse { id: of.id, args };
        let i = self.claims.iter().position(|s| s.of == of).unwrap_or_else(|| {
            let src = self.prog.claim(of.id);
            let self_ty = self.erase(&src.self_ty.subst(&of.args));
            self.claims.push(ClaimSlot { of, src, self_ty });
            self.claims.len() - 1
        });
        ClaimId(id32(i))
    }

    /// A declared type without its aliases and claims, and those claims, the innermost first.
    pub(crate) fn open(&mut self, t: impl Into<Cow<'p, Ty>>) -> (Cow<'p, Ty>, Vec<ClaimId>) {
        let (inner, claims) = ir::open(self.prog, t);
        (inner, claims.iter().map(|c| self.claim(c)).collect())
    }

    /// What `d` gives: the type it writes, or that of its body.
    pub(crate) fn result(&mut self, d: DeclRef, written: Option<&Ty>) -> R<LTy> {
        if let Some(t) = written {
            return Ok(self.erase(t));
        }
        let typed = self.typed;
        let given = typed.results.get(&d).and_then(|t| self.lty(t));
        given.ok_or_else(|| {
            let info = self.prog.info(d);
            Diag::unsupported(info.name_span, "the type this declaration gives").with_decl(self.prog.qualified(info))
        })
    }
}

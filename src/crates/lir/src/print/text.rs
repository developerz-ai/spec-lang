//! The LIR as readable text: one declaration per paragraph, expressions in
//! a compact prefix form (`list.filter(xs, (t: Task) => ...)`), every
//! binding with its type. Stable: same program, same bytes.

use crate::facts::Callee;
use crate::manifest::{Named, Note, NoteValue};
use crate::node::*;
use crate::program::*;
use crate::ty::{DTy, LTy};
use spec_lang_ir::num::time_text;
use spec_lang_ir::{Backoff, Brand, FnId, Mentions, RuleId, StateId, TypeId, dim_text};

fn brand(b: &Brand, name: &dyn Fn(TypeId) -> String) -> String {
    match b {
        Brand::Type(id) => format!("Id[{}]", name(*id)),
        Brand::Name(n) => format!("Id[{n}]"),
        Brand::Param(i) => format!("Id[_{i}]"),
    }
}

fn dots(inclusive: bool) -> &'static str {
    if inclusive { "..=" } else { "..<" }
}

/// Renders a whole program.
#[derive(Debug)]
pub(super) struct Printer<'l> {
    lir: &'l Lir,
    out: String,
    /// Of some declarations alone: without the numbers that hang on what else the program has, and without what the
    /// optimiser found out from it.
    alone: bool,
    /// Calls of these rules are not said.
    unsaid: Vec<RuleId>,
}

/// The whole program as text.
pub fn program(lir: &Lir) -> String {
    let mut p = Printer { lir, out: String::new(), alone: false, unsaid: Vec::new() };
    p.all();
    p.out
}

impl<'l> Printer<'l> {
    pub(super) fn alone(lir: &'l Lir, unsaid: Vec<RuleId>) -> Printer<'l> {
        Printer { lir, out: String::new(), alone: true, unsaid }
    }

    /// One declaration.
    pub(super) fn declaration(&mut self, c: Callee) -> String {
        let lir = self.lir;
        match c {
            Callee::Fn(f) => self.func(lir.func(f)),
            Callee::Rule(r) => self.rule(lir.rule(r)),
            Callee::Const(k) => self.constant(lir.constant(k)),
            Callee::Claim(k) => {
                let c = lir.claim(k);
                let s = format!("claim {}: {} = {}", c.text, self.lty(&c.self_ty), self.expr(&c.body, 1));
                self.line(&s);
            }
        }
        std::mem::take(&mut self.out)
    }

    /// The number of a step, for its entry in a journal.
    fn site(&self, site: u32) -> String {
        if self.alone { String::new() } else { format!("#{site}") }
    }

    fn name(&self, id: TypeId) -> String {
        let t = self.lir.ty(id);
        if t.builtin { t.info.name.clone() } else { t.info.qualified.clone() }
    }

    fn lty(&self, t: &LTy) -> String {
        let list = |ts: &[LTy]| ts.iter().map(|x| self.lty(x)).collect::<Vec<_>>().join(", ");
        let rule = |r: &RuleId| {
            if self.alone { self.lir.rule(*r).info.qualified.clone() } else { format!("#{}", r.0) }
        };
        let rules = |rs: &[RuleId]| rs.iter().map(rule).collect::<Vec<_>>().join(" | ");
        match t {
            LTy::Unit => "()".into(),
            LTy::Bool => "Bool".into(),
            LTy::Int => "Int".into(),
            LTy::Text => "Text".into(),
            LTy::Time => "Time".into(),
            LTy::Decimal { scale } => format!("Decimal[{scale}]"),
            LTy::Exact => "Exact".into(),
            LTy::Word(w) => w.name().into(),
            LTy::Id(of) => brand(of, &|id| self.name(id)),
            LTy::Date => "Date".into(),
            LTy::Url => "Url".into(),
            LTy::Token => "Token".into(),
            LTy::Regex => "Regex".into(),
            LTy::Float => "Float".into(),
            LTy::Bytes => "Bytes".into(),
            LTy::Data => "Data".into(),
            LTy::Qty(x, unit) => format!("{}[{}]", self.lty(x), dim_text(unit)),
            LTy::Named(id) => self.name(*id),
            LTy::Option(x) => format!("Option[{}]", self.lty(x)),
            LTy::List(x) => format!("List[{}]", self.lty(x)),
            LTy::Array(x, n) => format!("Array[{}, {n}]", self.lty(x)),
            LTy::Atomic(x) => format!("Atomic[{}]", self.lty(x)),
            LTy::Set(x) => format!("Set[{}]", self.lty(x)),
            LTy::Map(k, v) => format!("Map[{}, {}]", self.lty(k), self.lty(v)),
            LTy::Tuple(ts) => format!("({})", list(ts)),
            LTy::Outcome(x) => format!("Outcome[{}]", self.lty(x)),
            // A range of `Int` says no more.
            LTy::Range(x) if **x == LTy::Int => "Range".into(),
            LTy::Range(x) => format!("Range[{}]", self.lty(x)),
            LTy::Func(ps, r) => format!("({}) -> {}", list(ps), self.lty(r)),
            LTy::Event(rs) => format!("Event[{}]", rules(rs)),
            LTy::Reply(rs) => format!("Reply[{}]", rules(rs)),
            LTy::Failure => "Failure".into(),
            LTy::Step(rs) => format!("Step[{}]", rules(rs)),
            LTy::World => "World".into(),
            LTy::Trace(rs) => format!("Trace[{}]", rules(rs)),
            LTy::Never => "Never".into(),
        }
    }

    fn dty(&self, t: &DTy) -> String {
        match t {
            DTy::Unit => "()".into(),
            DTy::Bool => "Bool".into(),
            DTy::Int => "Int".into(),
            DTy::Text => "Text".into(),
            DTy::Time => "Time".into(),
            DTy::Decimal { scale } => format!("Decimal[{scale}]"),
            DTy::Exact => "Exact".into(),
            DTy::Word(w) => w.name().into(),
            DTy::Id(of) => brand(of, &|id| self.name(id)),
            DTy::Date => "Date".into(),
            DTy::Url => "Url".into(),
            DTy::Token => "Token".into(),
            DTy::Regex => "Regex".into(),
            DTy::Float => "Float".into(),
            DTy::Bytes => "Bytes".into(),
            DTy::Data => "Data".into(),
            DTy::Qty(x, unit) => format!("{}[{}]", self.dty(x), dim_text(unit)),
            DTy::Named(id) => self.name(*id),
            DTy::Option(x) => format!("Option[{}]", self.dty(x)),
            DTy::List(x) => format!("List[{}]", self.dty(x)),
            DTy::Array(x, n) => format!("Array[{}, {n}]", self.dty(x)),
            DTy::Atomic(x) => format!("Atomic[{}]", self.dty(x)),
            DTy::Set(x) => format!("Set[{}]", self.dty(x)),
            DTy::Map(k, v) => format!("Map[{}, {}]", self.dty(k), self.dty(v)),
            DTy::Tuple(ts) => format!("({})", ts.iter().map(|x| self.dty(x)).collect::<Vec<_>>().join(", ")),
            DTy::Range { lo, hi, inclusive } => format!("{lo}{}{hi}", dots(*inclusive)),
            DTy::Between { of, lo, hi, inclusive } => format!("{}({lo}{}{hi})", self.dty(of), dots(*inclusive)),
            DTy::FloatRange { of, lo, hi, inclusive } => format!("{}({lo}{}{hi})", self.dty(of), dots(*inclusive)),
            DTy::Len { of, lo, hi } => format!("{}[{lo}..={hi}]", self.dty(of)),
            DTy::Func(ps, r) => {
                let params: Vec<String> = ps.iter().map(|x| self.lty(x)).collect();
                format!("({}) -> {}", params.join(", "), self.lty(r))
            }
            DTy::Unchecked(t) => self.lty(t),
            DTy::Where(b, c) if self.alone => format!("{} where {}", self.dty(b), self.lir.claim(*c).text),
            DTy::Where(b, c) => format!("{} where claim#{}", self.dty(b), c.0),
            DTy::Trace(rs) => {
                format!(
                    "Trace[{}]",
                    rs.iter().map(|r| self.lir.rule(*r).info.qualified.clone()).collect::<Vec<_>>().join(" | ")
                )
            }
        }
    }

    /// What a test or the traces of a law start from, a line for each item.
    fn givens(&mut self, given: &[Given]) {
        let lir = self.lir;
        for g in given {
            let s = match g {
                Given::Place { place, value } => {
                    let at = match place.whole_state() {
                        Some(state) => lir.state(state).info.qualified.clone(),
                        None => self.place(place, 2),
                    };
                    format!("  given {at} -> {}", self.expr(value, 2))
                }
                Given::Do(call) => format!("  given {}", self.expr(call, 2)),
                Given::Install { pretend, args } => {
                    format!("  given pretend {}({})", lir.pretends[pretend.index()].name, self.opt_args(args, 2))
                }
                Given::Test(id) => format!("  given test {}", lir.test(*id).info.qualified),
                Given::Join { test, takes, call } => {
                    let name = |(n, s): &(String, StateId)| format!("{n} = {}", lir.state(*s).info.qualified);
                    let takes: Vec<String> = takes.iter().map(name).collect();
                    let test = &lir.test(*test).info.qualified;
                    format!("  given test {test}, with {}: {}", takes.join(", "), self.expr(call, 2))
                }
            };
            self.line(&s);
        }
    }

    /// What the draws of a check lean on.
    fn mentions(&mut self, m: &Mentions) {
        let Mentions { ints, times, dates, urls, decimals, texts, consts } = m;
        let mut said: Vec<String> = ints.iter().map(i128::to_string).collect();
        said.extend(times.iter().map(|t| time_text(*t)));
        said.extend(dates.iter().map(|d| format!("date\"{d}\"")));
        said.extend(urls.iter().map(|t| format!("url\"{t}\"")));
        said.extend(decimals.iter().map(|n| n.text(None)));
        said.extend(texts.iter().map(|t| format!("{t:?}")));
        said.extend(consts.iter().map(|c| self.lir.constant(*c).info.qualified.clone()));
        self.line(&format!("  mentions {}", if said.is_empty() { "nothing".into() } else { said.join(", ") }));
    }

    fn line(&mut self, s: &str) {
        self.out.push_str(s);
        self.out.push('\n');
    }

    fn all(&mut self) {
        let lir = self.lir;
        for m in lir.modules.iter().skip(1) {
            let v =
                if m.vocabularies.is_empty() { String::new() } else { format!(" uses {}", m.vocabularies.join(", ")) };
            self.line(&format!("module {} ({}){v}", m.name, m.path));
        }
        self.line("");
        for t in lir.types.iter().filter(|t| !t.builtin) {
            let s = self.type_decl(t);
            self.line(&s);
        }
        for (i, c) in lir.claims.iter().enumerate() {
            let s = format!("claim#{i}(self: {}) = {}    // {}", self.lty(&c.self_ty), self.expr(&c.body, 1), c.text);
            self.line(&s);
        }
        self.line("");
        lir.consts.iter().for_each(|c| self.constant(c));
        for s in &lir.states {
            let init = match &s.init {
                Some(e) => self.expr(e, 1),
                None => "empty".into(),
            };
            let l = format!("state {}: {} check {} = {init}", s.info.qualified, self.lty(&s.ty), self.dty(&s.check));
            self.line(&l);
        }
        self.line("");
        lir.fns.iter().for_each(|f| self.func(f));
        lir.rules.iter().for_each(|r| self.rule(r));
        self.line("");
        for t in &lir.tests {
            let result = self.result(&t.result, &t.result_check);
            self.line(&format!("test {}({}) -> {result}", t.info.qualified, self.params(&t.params)));
            self.givens(&t.given);
            if !t.params.is_empty() {
                self.mentions(&t.mentions);
            }
            let b = self.block(&t.body, 1);
            self.line(&format!("  = {b}"));
        }
        for l in &lir.laws {
            let traced: Vec<String> = l.traced.iter().map(|r| lir.rule(*r).info.qualified.clone()).collect();
            let start: Vec<String> = l.start_rules.iter().map(|r| lir.rule(*r).info.qualified.clone()).collect();
            self.line(&format!("law {}({})", l.info.qualified, self.params(&l.params)));
            let traces = if l.beside.is_some() { "two traces of" } else { "traces" };
            self.line(&format!("  {traces} {}; start worlds from {}", traced.join(" | "), start.join(", ")));
            self.givens(&l.given);
            let under: Vec<&str> = l.starts_under.iter().map(|u| lir.law(*u).info.qualified.as_str()).collect();
            let asked = if l.whole_decides { "asked of each trace" } else { "asked of each prefix" };
            self.line(&format!(
                "  {asked}; a drawn start under {}",
                if under.is_empty() { "none".into() } else { under.join(", ") }
            ));
            self.mentions(&l.mentions);
            let b = self.expr(&l.body, 2);
            self.line(&format!("  = {b}"));
        }
        self.line("");
        for c in &lir.checks {
            let s = match &c.what {
                CheckWhat::Case { target, args, expect } => {
                    let callee = match target {
                        CaseTarget::Fn(f) => lir.func(*f).info.qualified.clone(),
                        CaseTarget::Test(t) => lir.test(*t).info.qualified.clone(),
                    };
                    format!(
                        "check {} [case]: {callee}({}) -> {}",
                        c.name,
                        self.opt_args(args, 1),
                        self.expected(expect, 1)
                    )
                }
                other => format!(
                    "check {} [{}]",
                    c.name,
                    match other {
                        CheckWhat::Property(_) => "property",
                        CheckWhat::Law(_) => "law",
                        _ => "test",
                    }
                ),
            };
            self.line(&s);
        }
        self.line("");
        for a in &lir.apps {
            let notes: Vec<String> = a.notes.iter().map(note).collect();
            self.line(&format!(
                "app {} target {} notes [{}]",
                a.qualified,
                a.target.clone().unwrap_or_else(|| "-".into()),
                notes.join(", ")
            ));
            for p in &a.params {
                let ds: Vec<String> = p.decls.iter().map(|d| self.named(*d)).collect();
                self.line(&format!("  {}: {}", p.name, ds.join(", ")));
            }
            let rs: Vec<String> = a.rules.iter().map(|r| lir.rule(*r).info.qualified.clone()).collect();
            self.line(&format!("  reaches {}", rs.join(", ")));
        }
        for e in &lir.events {
            let to: Vec<String> = e.listeners.iter().map(|l| lir.rule(l.rule).info.qualified.clone()).collect();
            self.line(&format!("event {}({}) to {}", e.info.qualified, self.params(&e.params), to.join(", ")));
        }
        for f in &lir.flows {
            // The field has the same type in each.
            let field = f.records.first().map(|r| &lir.ty(*r).def);
            let Some(TypeDef::Record { fields }) = field else { continue };
            let Some(LTy::Named(status)) = fields.get(f.field as usize).map(|f| &f.ty) else { continue };
            let edge = |e: &Edge| {
                let via = e.via.map(|r| format!(" via {}", lir.rule(r).info.qualified)).unwrap_or_default();
                let after = e.after.map(|d| format!(" after {d}ns")).unwrap_or_default();
                format!("{} -> {}{via}{after}", self.variant(*status, e.from), self.variant(*status, e.to))
            };
            let edges: Vec<String> = f.edges.iter().map(edge).collect();
            let of: Vec<String> = f.records.iter().map(|r| format!("{}#{}", self.name(*r), f.field)).collect();
            self.line(&format!("flow {} of {}", f.info.qualified, of.join(", ")));
            edges.iter().for_each(|e| self.line(&format!("  {e}")));
        }
        for r in &lir.rows {
            let of = &lir.state(r.state).info;
            let clauses: Vec<&str> = r.grants.iter().map(|g| lir.sources.slice(g.span)).collect();
            self.line(&format!("rows of {}: {}", of.qualified, clauses.join(", ")));
        }
        if let Some(k) = &lir.kernel {
            let rule = |r: RuleId| lir.rule(r).info.qualified.as_str();
            let state = |s: StateId| lir.state(s).info.qualified.as_str();
            self.line(&format!("kernel now {} queue {}", state(k.now), state(k.queue)));
            for w in &k.waits {
                let from = w.event.map_or("what a run left", |e| &lir.event(e).info.qualified);
                self.line(&format!("  {from} to {}", rule(w.rule)));
            }
            for f in &k.falls {
                self.line(&match f {
                    Fall::Timer(i) => format!("  due: the timer of {}", rule(k.timers[*i as usize].rule)),
                    Fall::Deadline(r) => format!("  due: {}", rule(*r)),
                    Fall::Wake(i) => format!("  due: a run of {} that sleeps", rule(k.runs[*i as usize].task)),
                });
            }
        }
        for k in &lir.kinds {
            let decls: Vec<String> = k.decls.iter().map(|(role, d)| format!("{role}: {}", self.named(*d))).collect();
            self.line(&format!("{}.{} {} ({})", k.library, k.kind, k.name, decls.join(", ")));
        }
    }

    fn constant(&mut self, c: &Const) {
        let s = format!("const {}: {} = {}", c.info.qualified, self.lty(&c.ty), self.expr(&c.value, 1));
        self.line(&s);
    }

    fn func(&mut self, f: &Func) {
        let head = format!(
            "fn {}({}) -> {}",
            f.info.qualified,
            self.params(&f.params),
            self.result(&f.result, &f.result_check)
        );
        self.line(&head);
        for t in &f.triggers {
            self.line(&format!("  on {}", note(t)));
        }
        self.guards(&f.guards);
        self.contracts(&f.pre, &f.olds, &f.post);
        self.budget(&f.budget);
        if let Some(n) = f.memo {
            self.line(&format!("  memo {n}"));
        }
        if let Some(c) = &f.copy_of {
            let of = |(s, _): &(StateId, FnId)| self.lir.state(*s).info.qualified.as_str();
            let states: Vec<&str> = c.views.iter().map(of).collect();
            self.line(&format!("  is {} over the rows of {}", self.lir.func(c.func).info.qualified, states.join(", ")));
        }
        if let Some(s) = f.view_of {
            self.line(&format!("  is the rows of {} that its caller may read", self.lir.state(s).info.qualified));
        }
        let b = self.body(&f.body);
        self.line(&format!("  = {b}"));
    }

    fn rule(&mut self, r: &Rule) {
        let lir = self.lir;
        let trig: Vec<String> = r.triggers.iter().map(note).collect();
        let head = format!(
            "{} {}({}) -> {}{}",
            r.kind.as_str(),
            r.info.qualified,
            self.params(&r.params),
            self.result(&r.result, &r.result_check),
            if trig.is_empty() { String::new() } else { format!(" on {}", trig.join(", ")) }
        );
        self.line(&head);
        self.guards(&r.guards);
        if let Some(x) = &r.replay {
            self.line(&format!("  replay by {}", self.expr(&x.key, 2)));
        }
        self.contracts(&r.pre, &r.olds, &r.post);
        self.budget(&r.budget);
        if let Some(t) = &r.task {
            for x in &t.retry {
                let on = x.on.as_deref().unwrap_or("any failure");
                let end = x.exhausted.as_ref().map(|e| format!(", then {}", lir.rule(e.rule).info.qualified));
                let wait = match x.backoff {
                    Backoff::None => "at once".to_string(),
                    Backoff::Fixed(d) => format!("after {d}ns"),
                    Backoff::Exponential => "later each time".to_string(),
                };
                self.line(&format!("  retry {} on {on} {wait}{}", x.tries, end.unwrap_or_default()));
            }
        }
        let b = self.body(&r.body);
        self.line(&format!("  = {b}"));
    }

    fn named(&self, d: Named) -> String {
        let lir = self.lir;
        let info = match d {
            Named::Rule(r) => &lir.rule(r).info,
            Named::Fn(f) => &lir.func(f).info,
            Named::Type(t) => &lir.ty(t).info,
            Named::Const(c) => &lir.constant(c).info,
            Named::State(s) => &lir.state(s).info,
            Named::Event(e) => &lir.event(e).info,
            Named::Flow(f) => &lir.flow(f).info,
        };
        info.qualified.clone()
    }

    fn guards(&mut self, guards: &[Guard]) {
        for g in guards {
            let data =
                if g.error.args.is_empty() { String::new() } else { format!("({})", self.args(&g.error.args, 2)) };
            let s = format!("  {} {} else {}{data}", g.kind.as_str(), self.expr(&g.cond, 2), g.error.name);
            self.line(&s);
        }
    }

    fn contracts(&mut self, pre: &[Contract], olds: &[(String, Expr)], post: &[Contract]) {
        let pre = pre.iter().map(|c| format!("  pre {}", self.expr(&c.cond, 2)));
        let olds = olds.iter().map(|(name, e)| format!("  old {name} = {}", self.expr(e, 2)));
        let post = post.iter().map(|c| format!("  post {}", self.expr(&c.cond, 2)));
        let lines: Vec<String> = pre.chain(olds).chain(post).collect();
        lines.iter().for_each(|l| self.line(l));
    }

    fn budget(&mut self, b: &Budget) {
        if let Some(w) = &b.within {
            self.line(&format!("  within {}ns, over {:?}", w.limit, w.over));
        }
        if b.no_alloc {
            self.line("  allocates nothing");
        }
    }

    pub(super) fn type_decl(&self, t: &TypeDecl) -> String {
        let fields = |fs: &[Field]| -> String {
            fs.iter()
                .map(|f| {
                    let d = f.default.as_ref().map(|e| format!(" = {}", self.expr(e, 1))).unwrap_or_default();
                    format!("{}: {}{d}", f.name, self.dty(&f.check))
                })
                .collect::<Vec<_>>()
                .join(", ")
        };
        let of = t.view_of.map(|of| format!(", values of {}", self.lir.ty(of).info.qualified)).unwrap_or_default();
        let said = match &t.def {
            TypeDef::Template => format!("type {}, generic", t.info.qualified),
            TypeDef::Alias { of } => format!("type {} = {}", t.info.qualified, self.dty(of)),
            TypeDef::Record { fields: fs } => format!("type {}({})", t.info.qualified, fields(fs)),
            TypeDef::Sum { variants } => {
                let vs: Vec<String> = variants
                    .iter()
                    .map(|v| {
                        if v.fields.is_empty() { v.name.clone() } else { format!("{}({})", v.name, fields(&v.fields)) }
                    })
                    .collect();
                format!("type {} = {}", t.info.qualified, vs.join(" | "))
            }
            TypeDef::RuleSet { rules } => format!(
                "type {} = rules {}",
                t.info.qualified,
                rules.iter().map(|r| self.lir.rule(*r).info.qualified.clone()).collect::<Vec<_>>().join(" | ")
            ),
        };
        said + &of
    }

    fn params(&self, ps: &[Param]) -> String {
        ps.iter()
            .map(|p| {
                let d = p.default.as_ref().map(|e| format!(" = {}", self.expr(e, 1))).unwrap_or_default();
                let own = if p.owned.is_some() { "own " } else { "" };
                format!("{}: {own}{} check {}{d}", p.name, self.lty(&p.ty), self.dty(&p.check))
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn result(&self, t: &LTy, check: &Option<DTy>) -> String {
        match check {
            Some(c) => format!("{} check {}", self.lty(t), self.dty(c)),
            None => self.lty(t),
        }
    }

    fn body(&self, b: &Body) -> String {
        match b {
            Body::Expr(e) => self.expr(e, 1),
            Body::Machine(e) => format!("machine {}", self.expr(e, 1)),
            Body::Template => "generic".into(),
            Body::Extern(x) => {
                format!("extern {} \"{}#{}\" effects [{}]", x.lang, x.library, x.symbol, x.effects.join(", "))
            }
        }
    }

    fn args(&self, xs: &[Expr], d: usize) -> String {
        xs.iter().map(|x| self.expr(x, d)).collect::<Vec<_>>().join(", ")
    }

    fn opt_args(&self, xs: &[Option<Expr>], d: usize) -> String {
        xs.iter().map(|x| x.as_ref().map_or("default".to_string(), |e| self.expr(e, d))).collect::<Vec<_>>().join(", ")
    }

    fn expected(&self, e: &Expected, d: usize) -> String {
        match e {
            Expected::Value(x) => self.expr(x, d),
            Expected::Fail { name, args } if args.is_empty() => format!("fail {name}"),
            Expected::Fail { name, args } => format!("fail {name}({})", self.args(args, d)),
        }
    }

    fn path(&self, p: &[PathStep]) -> String {
        let mut s = "$".to_string();
        for step in p {
            s.push_str(&match step {
                PathStep::VariantField { ty, tag, index } => format!(".{}#{tag}.{index}", self.name(*ty)),
                PathStep::Field { ty, index } => format!(".{}.{index}", self.name(*ty)),
                PathStep::TupleItem(i) => format!(".{i}"),
                PathStep::ErrorData(i) => format!(".data.{i}"),
                PathStep::EventArg { rule, index } => format!(".{}.{index}", self.lir.rule(*rule).info.qualified),
            });
        }
        s
    }

    fn pat(&self, p: &Pat, d: usize) -> String {
        if p.steps.is_empty() {
            return "_".into();
        }
        p.steps
            .iter()
            .map(|s| match s {
                PatStep::Tag { path, ty, tag } => {
                    let v = match &self.lir.ty(*ty).def {
                        TypeDef::Sum { variants } => variants.get(*tag as usize).map_or("?".into(), |v| v.name.clone()),
                        _ => "?".into(),
                    };
                    format!("{} is {v}", self.path(path))
                }
                PatStep::Event { path, rule } => {
                    format!("{} is {}", self.path(path), self.lir.rule(*rule).info.qualified)
                }
                PatStep::Error { path, name } => format!("{} is {name}", self.path(path)),
                PatStep::Equals { path, value } => format!("{} == {}", self.path(path), self.expr(value, d)),
                PatStep::Within { path, lo, hi, inclusive, .. } => {
                    format!("{} in {}{}{}", self.path(path), self.expr(lo, d), dots(*inclusive), self.expr(hi, d))
                }
                PatStep::Never => "never".into(),
                PatStep::Bind { name, path, ty } => format!("let {name}: {} = {}", self.lty(ty), self.path(path)),
            })
            .collect::<Vec<_>>()
            .join("; ")
    }

    fn expr(&self, e: &Expr, d: usize) -> String {
        let lir = self.lir;
        match &e.kind {
            ExprKind::Unit => "()".into(),
            ExprKind::Bool(b) => b.to_string(),
            ExprKind::Int(n) => n.to_string(),
            ExprKind::Float(x) => x.to_string(),
            ExprKind::Text(t) => format!("{t:?}"),
            ExprKind::Bytes(b) => format!("b\"{}\"", b.escape_ascii()),
            ExprKind::Interp(parts) => {
                let ps: Vec<String> = parts
                    .iter()
                    .map(|p| match p {
                        Part::Lit(s) => format!("{s:?}"),
                        Part::Show(x) => format!("show({})", self.expr(x, d)),
                    })
                    .collect();
                format!("concat({})", ps.join(", "))
            }
            ExprKind::Local(n) => n.clone(),
            ExprKind::Const(c) => lir.constant(*c).info.qualified.clone(),
            ExprKind::State(s) => format!("state {}", lir.state(*s).info.qualified),
            ExprKind::Variant { ty, tag } => self.variant(*ty, *tag),
            ExprKind::Some(x) => format!("Some({})", self.expr(x, d)),
            ExprKind::None => format!("none: {}", self.lty(&e.ty)),
            ExprKind::Construct { ty, tag, args } => {
                let n = match tag {
                    Some(t) => self.variant(*ty, *t),
                    None => self.name(*ty),
                };
                format!("new {n}({})", self.opt_args(args, d))
            }
            ExprKind::CallFn { func, args } => {
                format!("call {}({})", lir.func(*func).info.qualified, self.opt_args(args, d))
            }
            ExprKind::CallRule { rule, args } => {
                format!("rule {}({})", lir.rule(*rule).info.qualified, self.opt_args(args, d))
            }
            ExprKind::Effect { name, args, .. } => format!("effect {name}({})", self.args(args, d)),
            ExprKind::EffectRead { name, .. } => format!("effect {name}"),
            ExprKind::Prim { op, args, fits, .. } => {
                format!("{}{}({})", op.name(), if *fits && !self.alone { "!" } else { "" }, self.args(args, d))
            }
            ExprKind::Lambda(l) => {
                let ps: Vec<String> = l.params.iter().map(|(n, t)| format!("{n}: {}", self.lty(t))).collect();
                let cs: Vec<String> = l.captures.iter().map(|(n, _)| n.clone()).collect();
                let body = match &l.body {
                    LambdaBody::Expr(x) => self.expr(x, d),
                    LambdaBody::Block(b) => self.block(b, d),
                };
                let cap = if cs.is_empty() { String::new() } else { format!(" [{}]", cs.join(", ")) };
                format!("({}){cap} -> {} => {body}", ps.join(", "), self.lty(&l.result))
            }
            ExprKind::CallLambda { callee, args } => format!("apply({}, {})", self.expr(callee, d), self.args(args, d)),
            ExprKind::Field { recv, name, index, .. } => format!("{}.{name}#{index}", self.expr(recv, d)),
            ExprKind::VariantField { recv, name, .. } => format!("{}.{name}", self.expr(recv, d)),
            ExprKind::WorldState { recv, state } => {
                format!("{}[{}]", self.expr(recv, d), lir.state(*state).info.qualified)
            }
            ExprKind::EventArg { recv, name, .. } => format!("{}.arg({name})", self.expr(recv, d)),
            ExprKind::With { recv, changes, .. } => {
                let cs: Vec<String> = changes.iter().map(|(i, x)| format!("#{i}: {}", self.expr(x, d))).collect();
                format!("{}.with({})", self.expr(recv, d), cs.join(", "))
            }
            ExprKind::Is { value, pat } => format!("({} matches {{{}}})", self.expr(value, d), self.pat(pat, d)),
            ExprKind::If { cond, then, els } => {
                format!("(if {} then {} else {})", self.expr(cond, d), self.expr(then, d), self.expr(els, d))
            }
            ExprKind::Logic { op, left, right } => {
                format!("({} {} {})", self.expr(left, d), op.name(), self.expr(right, d))
            }
            ExprKind::Compare { first, links } => {
                let mut s = self.expr(first, d);
                for (op, x) in links {
                    s.push_str(&format!(" {} {}", op.name(), self.expr(x, d)));
                }
                format!("({s})")
            }
            ExprKind::Else { value, fallback, unwrap } => format!(
                "({} {} {})",
                self.expr(value, d),
                if *unwrap { "else_unwrap" } else { "else" },
                self.expr(fallback, d)
            ),
            ExprKind::Fail { name, args, .. } if args.is_empty() => format!("fail {name}"),
            ExprKind::Fail { name, args, .. } => format!("fail {name}({})", self.args(args, d)),
            ExprKind::Match { scrutinee, arms } => {
                let pad = "  ".repeat(d + 1);
                let mut s = format!("match {} {{\n", self.expr(scrutinee, d));
                for a in arms {
                    s.push_str(&format!("{pad}{{{}}} => {}\n", self.pat(&a.pat, d + 1), self.expr(&a.value, d + 1)));
                }
                s.push_str(&"  ".repeat(d));
                s.push('}');
                s
            }
            ExprKind::Block(b) => self.block(b, d),
            ExprKind::Hole(h) => format!("?{h}"),
            ExprKind::Tuple(xs) => format!("({})", self.args(xs, d)),
            ExprKind::List(xs) => format!("[{}]: {}", self.args(xs, d), self.lty(&e.ty)),
            ExprKind::SetOf(xs) => format!("Set({}): {}", self.args(xs, d), self.lty(&e.ty)),
            ExprKind::MapOf(ps) => {
                let s: Vec<String> =
                    ps.iter().map(|(k, v)| format!("{} -> {}", self.expr(k, d), self.expr(v, d))).collect();
                format!("Map({}): {}", s.join(", "), self.lty(&e.ty))
            }
            ExprKind::Range { lo, hi, inclusive } => {
                format!("{}{}{}", self.expr(lo, d), dots(*inclusive), self.expr(hi, d))
            }
            ExprKind::Project { value, path } => format!("({} at {})", self.expr(value, d), self.path(path)),
            ExprKind::TryCall(x) => format!("try({})", self.expr(x, d)),
            ExprKind::Cast(x) => format!("cast({}): {}", self.expr(x, d), self.lty(&e.ty)),
            ExprKind::Emit { event, args } => {
                format!("{}.emit({})", self.lir.event(*event).info.qualified, self.opt_args(args, d))
            }
            ExprKind::Start { task, args } => {
                format!("{}.start({})", self.lir.rule(*task).info.qualified, self.opt_args(args, d))
            }
            ExprKind::Step { site, call } => format!("step{}({})", self.site(*site), self.expr(call, d)),
            ExprKind::Await { site, start, .. } => format!("await{}({})", self.site(*site), self.expr(start, d)),
            ExprKind::Look { site, value } => format!("look{}({})", self.site(*site), self.expr(value, d)),
            ExprKind::All { site, branches } => format!("all{}({})", self.site(*site), self.args(branches, d)),
            ExprKind::Race { site, branches, timeout } => {
                let limit = timeout.as_ref().map(|x| format!("; timeout {}", self.expr(x, d))).unwrap_or_default();
                format!("race{}({}{limit})", self.site(*site), self.args(branches, d))
            }
            ExprKind::Engine { op, args } => format!("engine {}({})", op.symbol(), self.args(args, d)),
            ExprKind::Liveness { trace, here, within, pred } => {
                let from = here.as_ref().map(|x| format!(" from {}", self.expr(x, d))).unwrap_or_default();
                let limit = within.as_ref().map(|x| format!(" within {}", self.expr(x, d))).unwrap_or_default();
                format!("(eventually{limit} in {}{from}: {})", self.expr(trace, d), self.expr(pred, d))
            }
            ExprKind::ToData(x) => format!("data({})", self.expr(x, d)),
            ExprKind::FromData { value, to } => format!("({} as {})", self.expr(value, d), self.dty(to)),
            ExprKind::Iter { source, stages, sink } => {
                let stage = |s: &Stage| {
                    let name = match s {
                        Stage::Filter(_) => "filter",
                        Stage::Map(_) => "map",
                        Stage::FlatMap(_) => "flat_map",
                        Stage::Take(_) => "take",
                    };
                    format!(" |> {name}({})", self.expr(s.expr(), d))
                };
                let name = match sink {
                    Sink::List => "list",
                    Sink::Set => "set",
                    Sink::Count => "count",
                    Sink::Sum => "sum",
                    Sink::Any(_) => "any",
                    Sink::All(_) => "all",
                    Sink::Find(_) => "find",
                    Sink::Fold { .. } => "fold",
                };
                let last: Vec<String> = sink.exprs().into_iter().map(|x| self.expr(x, d)).collect();
                let passes: String = stages.iter().map(stage).collect();
                format!("iter({}){passes} |> {name}({})", self.expr(source, d), last.join(", "))
            }
        }
    }

    fn variant(&self, ty: TypeId, tag: u32) -> String {
        match &self.lir.ty(ty).def {
            TypeDef::Sum { variants } => {
                format!("{}.{}", self.name(ty), variants.get(tag as usize).map_or("?", |v| v.name.as_str()))
            }
            _ => "?".into(),
        }
    }

    fn place(&self, p: &Place, d: usize) -> String {
        let mut s = match &p.root {
            PlaceRoot::State(id) => format!("state {}", self.lir.state(*id).info.qualified),
            PlaceRoot::Local(n) => n.clone(),
        };
        for step in &p.path {
            s.push_str(&match step {
                PlaceStep::Field { index, .. } => format!(".#{index}"),
                PlaceStep::MapKey(k) => format!("[key {}]", self.expr(k, d)),
                PlaceStep::ListIndex(k) => format!("[at {}]", self.expr(k, d)),
                PlaceStep::ArrayIndex(k) => format!("[array at {}]", self.expr(k, d)),
            });
        }
        if let Some(c) = &p.check {
            s.push_str(&format!(" check {}", self.dty(c)));
        }
        if let Some(k) = &p.key {
            s.push_str(&format!(" key {}", self.dty(k)));
        }
        for (depth, claim) in &p.around {
            s.push_str(&format!(" around {depth} claim#{}", claim.0));
        }
        s
    }

    fn block(&self, b: &Block, d: usize) -> String {
        let pad = "  ".repeat(d + 1);
        let mut s = format!("{{ // gives {}\n", self.lty(&b.ty));
        let is_said = |st: &&Stmt| match &st.kind {
            StmtKind::Expr(Expr { kind: ExprKind::CallRule { rule, .. }, .. }) => !self.unsaid.contains(rule),
            _ => true,
        };
        for st in b.stmts.iter().filter(is_said) {
            s.push_str(&pad);
            s.push_str(&self.stmt(st, d + 1));
            s.push('\n');
        }
        s.push_str(&"  ".repeat(d));
        s.push('}');
        s
    }

    fn stmt(&self, s: &Stmt, d: usize) -> String {
        match &s.kind {
            StmtKind::Let { name, mutable, ty, check, value } => {
                let c = check.as_ref().map(|c| format!(" check {}", self.dty(c))).unwrap_or_default();
                format!(
                    "{} {name}: {}{c} = {};",
                    if *mutable { "var" } else { "let" },
                    self.lty(ty),
                    self.expr(value, d)
                )
            }
            StmtKind::Assign { place, value } => format!("{} := {};", self.place(place, d), self.expr(value, d)),
            StmtKind::Mutate { place, op, args, was } => {
                format!(
                    "{}{} := {}(<place>{});",
                    was.iter().map(|x| format!("let {} = {}; ", x.name, self.expr(&x.read, d))).collect::<String>(),
                    self.place(place, d),
                    op.name(),
                    args.iter().map(|a| format!(", {}", self.expr(a, d))).collect::<String>()
                )
            }
            StmtKind::Expr(e) => format!("{};", self.expr(e, d)),
            StmtKind::Return(None) => "return;".into(),
            StmtKind::Return(Some(e)) => format!("return {};", self.expr(e, d)),
            StmtKind::Assert(e) => format!("assert {};", self.expr(e, d)),
            StmtKind::For { var, ty, iter, body } => {
                format!("for {var}: {} in {} {}", self.lty(ty), self.expr(iter, d), self.block(body, d))
            }
            StmtKind::While { cond, body } => format!("while {} {}", self.expr(cond, d), self.block(body, d)),
            StmtKind::If { cond, then, els } => {
                let e = els.as_ref().map(|b| format!(" else {}", self.block(b, d))).unwrap_or_default();
                format!("if {} {}{e}", self.expr(cond, d), self.block(then, d))
            }
            StmtKind::Match { scrutinee, arms } => {
                let pad = "  ".repeat(d + 1);
                let arm =
                    |a: &StmtArm| format!("{pad}{{{}}} => {}\n", self.pat(&a.pat, d + 1), self.block(&a.body, d + 1));
                let arms: String = arms.iter().map(arm).collect();
                format!("match {} {{\n{arms}{}}}", self.expr(scrutinee, d), "  ".repeat(d))
            }
            StmtKind::Expect { subject, expect } => {
                format!("expect {} -> {};", self.expr(subject, d), self.expected(expect, d))
            }
        }
    }
}

fn note_value(v: &NoteValue) -> String {
    match v {
        NoteValue::Int(i) => i.to_string(),
        NoteValue::Text(t) => {
            let mut out = String::new();
            crate::eval::show::quote(t, &mut out);
            out
        }
        NoteValue::Quantity { value, unit } => format!("{value}{unit}"),
        NoteValue::Bool(b) => b.to_string(),
        NoteValue::Name(n) => n.clone(),
        NoteValue::List(xs) => format!("[{}]", xs.iter().map(note_value).collect::<Vec<_>>().join(", ")),
        NoteValue::Expr(_) => "an expression".into(),
        NoteValue::Variant { name, args } if args.is_empty() => name.clone(),
        NoteValue::Variant { name, args } => {
            format!("{name}({})", args.iter().map(|a| note_value(&a.value)).collect::<Vec<_>>().join(", "))
        }
    }
}

/// A note as written: `cli("add")`, `tick(60Hz)`.
pub fn note(n: &Note) -> String {
    let args: Vec<String> = n.args.iter().map(|a| note_value(&a.value)).collect();
    format!("{}({})", n.name, args.join(", "))
}

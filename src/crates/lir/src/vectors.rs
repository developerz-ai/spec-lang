//! The programs of `vectors/world/*.json` as a LIR: every form that waits or falls due, before any source lowers to one.
//!
//! What a file says of a program is in `vectors/programs.py`. Its tests expect what the model gave, so a side that runs
//! them agrees with the model step by step, and by the digests of `vectors/digests.tsv` with all of it.

use crate::build::{self, lir, nowhere, param};
use crate::expand::{Tick, expand};
use crate::node::*;
use crate::program::*;
use crate::{DTy, LTy, Prim};
use spec_lang_ir::num::Rounding;
use spec_lang_ir::{
    Backoff, Brand, EngineOp, EventId, Exhausted, FlowId, FnId, HandlerId, LawId, Listener, Mentions, ModuleId, Over,
    PretendId, RuleId, RuleKind, StateId, TestId, TypeId,
};
use spec_lang_syntax::Span;
use spec_lang_wire::Json;
use std::collections::BTreeSet;

/// The program of a file, expanded. The error names what this reader does not know.
pub fn world(json: &Json) -> Result<Lir, String> {
    let (mut lir, ticks) = unexpanded(json)?;
    expand(&mut lir, ticks, false).map_err(|d| format!("{d:?}"))?;
    Ok(lir)
}

/// The same with its events, tasks and flows as a source has them, and what its timers ask for.
pub fn unexpanded(json: &Json) -> Result<(Lir, Vec<Tick>), String> {
    let mut r = Reader::new(json).ok_or("a program without a name")?;
    r.declarations().ok_or_else(|| format!("{}: a declaration", r.name))?;
    r.tests().ok_or_else(|| format!("{}: a test", r.name))?;
    r.laws().ok_or_else(|| format!("{}: a law", r.name))?;
    Ok((r.lir, r.ticks))
}

const LOG: StateId = StateId(0);
const ROWS: StateId = StateId(1);
const WIRE: HandlerId = HandlerId(0);
/// The operations of [`WIRE`].
const SEND: u32 = 0;
const ASK: u32 = 1;
const SENT: u32 = 2;
const JOT: u32 = 3;
const SURE: u32 = 4;
/// After how many nanoseconds a `B` of `flows` falls due.
const TWO_DAYS: i128 = 172_800_000_000_000;

struct Types {
    rounding: TypeId,
    leg: TypeId,
    dead: TypeId,
    status: TypeId,
    row: TypeId,
}

struct Reader<'j> {
    json: &'j Json,
    name: String,
    lir: Lir,
    ticks: Vec<Tick>,
    types: Types,
    /// The locals in scope and what each stands for.
    scope: Vec<(String, Expr)>,
    /// How long `log` is at the end of each test read so far.
    logged: Vec<i128>,
}

fn e(kind: ExprKind, ty: LTy) -> Expr {
    Expr::new(kind, ty, nowhere())
}
fn s(kind: StmtKind) -> Stmt {
    Stmt::new(kind, nowhere())
}
fn int(n: i128) -> Expr {
    e(ExprKind::Int(n), LTy::Int)
}
fn time(n: i128) -> Expr {
    e(ExprKind::Int(n), LTy::Time)
}
fn unit() -> Expr {
    e(ExprKind::Unit, LTy::Unit)
}
fn text(t: &str) -> Expr {
    e(ExprKind::Text(t.into()), LTy::Text)
}
fn prim(op: Prim, args: Vec<Expr>, ty: LTy) -> Expr {
    Expr::prim(op, args, ty, nowhere())
}
fn local(name: &str, ty: LTy) -> Expr {
    e(ExprKind::Local(name.into()), ty)
}
fn engine(op: EngineOp, args: Vec<Expr>, ty: LTy) -> Expr {
    e(ExprKind::Engine { op, args }, ty)
}
fn block(stmts: Vec<Stmt>) -> Block {
    Block { stmts, ty: LTy::Unit, span: nowhere() }
}
fn bind(name: &str, value: Expr) -> Stmt {
    s(StmtKind::Let { name: name.into(), mutable: false, ty: value.ty.clone(), check: None, value })
}
fn equals(a: Expr, b: Expr) -> Expr {
    prim(Prim::Eq, vec![a, b], LTy::Bool)
}

/// `list.all(name => holds)`.
fn all_of(list: Expr, name: &str, item: LTy, holds: Expr) -> Expr {
    let each = Lambda {
        params: vec![(name.into(), item.clone())],
        captures: Vec::new(),
        result: LTy::Bool,
        body: LambdaBody::Expr(holds),
    };
    let each = e(ExprKind::Lambda(Box::new(each)), LTy::func(vec![item], LTy::Bool));
    prim(Prim::ListAll, vec![list, each], LTy::Bool)
}

fn id32(i: usize) -> u32 {
    u32::try_from(i).unwrap_or(u32::MAX)
}

/// `list[0]`, and what is after it.
fn head(j: &Json) -> Option<(&str, &[Json])> {
    let (what, args) = j.as_arr()?.split_first()?;
    Some((what.as_str()?, args))
}

/// An empty span: it says what stands before what, and names no text.
fn place(n: usize) -> Span {
    let at = id32(n);
    Span { lo: at, hi: at, ..nowhere() }
}

fn all<'a, T>(xs: impl IntoIterator<Item = &'a Json>, f: impl FnMut(&'a Json) -> Option<T>) -> Option<Vec<T>> {
    xs.into_iter().map(f).collect()
}

impl<'j> Reader<'j> {
    fn new(json: &'j Json) -> Option<Reader<'j>> {
        let name = json.get("name")?.as_str()?.to_string();
        let mut lir = lir(Vec::new(), Vec::new());
        (lir.modules[1].name, lir.modules[1].path) = (name.clone(), format!("{name}.slg"));
        let mut r = Reader {
            json,
            name,
            lir,
            ticks: Vec::new(),
            types: Types { rounding: TypeId(0), leg: TypeId(0), dead: TypeId(0), status: TypeId(0), row: TypeId(0) },
            scope: Vec::new(),
            logged: Vec::new(),
        };
        r.types.rounding = r.sum(0, "Rounding", &["floor", "ceil", "trunc", "away", "half_even", "half_away"]);
        r.types.leg = r.sum(0, "Leg", &["reply", "request"]);
        let dead = [("task", LTy::Text, DTy::Text), ("key", LTy::Text, DTy::Text), ("attempt", LTy::Int, DTy::Int)];
        let ended = [("error", LTy::Text, DTy::Text), ("at", LTy::Time, DTy::Time)];
        r.types.dead = r.record(0, "Dead", dead.into_iter().chain(ended));
        r.types.status = r.sum(1, "Status", &["A", "B", "C"]);
        let status = r.types.status;
        r.types.row = r.record(1, "Row", [("status", LTy::Named(status), DTy::Named(status))]);
        let texts = (LTy::list(LTy::Text), DTy::List(Box::new(DTy::Text)));
        let row = r.types.row;
        let rows = (LTy::map(LTy::Int, LTy::Named(row)), DTy::Map(Box::new(DTy::Int), Box::new(DTy::Named(row))));
        let used = r.uses_rows();
        for (name, (ty, check)) in [("log", texts), ("rows", rows)].into_iter().take(if used { 2 } else { 1 }) {
            let info = r.info(1, name);
            r.lir.states.push(State { info, ty, check, init: None, role: StateRole::Program, level: None });
        }
        Some(r)
    }

    fn uses_rows(&self) -> bool {
        let text = self.json.to_string();
        self.json.get("flow").is_some() || ["\"put\"", "\"rows\""].iter().any(|word| text.contains(word))
    }

    // ---- declarations ----

    fn info(&self, module: u32, name: &str) -> Info {
        let of = &self.lir.modules[module as usize].name;
        Info { module: ModuleId(module), qualified: format!("{of}.{name}"), ..build::info(name) }
    }

    fn add_type(&mut self, module: u32, name: &str, def: TypeDef) -> TypeId {
        let info = self.info(module, name);
        self.lir.types.push(TypeDecl {
            info,
            builtin: false,
            recursive: false,
            layout: None,
            view_of: None,
            sentence: None,
            def,
        });
        TypeId(id32(self.lir.types.len() - 1))
    }

    fn sum(&mut self, module: u32, name: &str, variants: &[&str]) -> TypeId {
        let variant = |v: &&str| Variant { name: (*v).into(), fields: Vec::new(), height: 1 };
        self.add_type(module, name, TypeDef::Sum { variants: variants.iter().map(variant).collect() })
    }

    fn record<'n>(&mut self, module: u32, name: &str, fields: impl IntoIterator<Item = (&'n str, LTy, DTy)>) -> TypeId {
        let field = |(name, ty, check): (&str, LTy, DTy)| Field {
            name: name.into(),
            ty,
            check,
            default: None,
            labels: Vec::new(),
        };
        self.add_type(module, name, TypeDef::Record { fields: fields.into_iter().map(field).collect() })
    }

    fn decls(&self) -> Option<&'j [Json]> {
        self.json.get("decls")?.as_arr()
    }

    fn named_rule(&self, name: &str) -> Option<RuleId> {
        let at = self.decls()?.iter().position(|d| d.get("name").and_then(Json::as_str) == Some(name))?;
        Some(RuleId(id32(at)))
    }

    fn named_event(&self, name: &str) -> Option<EventId> {
        let at = self.json.get("events")?.as_obj()?.iter().position(|(n, _)| n == name)?;
        Some(EventId(id32(at)))
    }

    /// What a call of this declaration gives: an Int, when its body ends in `return`.
    fn result(&self, rule: RuleId) -> LTy {
        let body = self.decls().and_then(|ds| ds.get(rule.index())).and_then(|d| d.get("body"));
        let gives = |op: &Json| head(op).is_some_and(|(what, _)| what == "return");
        if body.and_then(Json::as_arr).is_some_and(|ops| ops.iter().any(gives)) { LTy::Int } else { LTy::Unit }
    }

    fn param_names(&self, rule: RuleId) -> Option<Vec<&'j str>> {
        all(self.decls()?.get(rule.index())?.get("params")?.as_arr()?, |p| p.as_arr()?.first()?.as_str())
    }

    fn declarations(&mut self) -> Option<()> {
        let text = self.json.to_string();
        if ["send", "ask", "sent", "jot", "sure"].iter().any(|op| text.contains(&format!("\"{op}\""))) {
            self.wire();
        }
        for (name, params) in self.json.get("events").into_iter().flat_map(Json::as_obj).flat_map(|o| o.iter()) {
            let params = all(params.as_arr()?, |p| Some(param(p.as_str()?, LTy::Int, DTy::Int)))?;
            let info = self.info(1, name);
            self.lir.events.push(Event { info, params, listeners: Vec::new() });
        }
        for d in self.decls()? {
            let mut made = self.declaration(d)?;
            made.info.span = place(2 * self.lir.rules.len() + 1);
            self.lir.rules.push(made);
        }
        if let Some(edges) = self.json.get("flow") {
            // It stands before the declaration of this number.
            let at = self.json.get("flow_at").and_then(Json::as_int).and_then(|n| usize::try_from(n).ok());
            let at = place(2 * at.unwrap_or(self.lir.rules.len()));
            let edges = all(edges.as_arr()?, |x| self.edge(x, at))?;
            let info = self.info(1, "Life");
            self.lir.flows.push(Flow { info, records: vec![self.types.row], field: 0, edges });
        }
        for (i, d) in self.decls()?.iter().enumerate() {
            for on in d.get("on").and_then(Json::as_arr).unwrap_or_default() {
                self.trigger(RuleId(id32(i)), on)?;
            }
        }
        Some(())
    }

    /// `libs/wire`, whose `vocab.slg` says what each operation is.
    fn wire(&mut self) {
        let n = || param("n", LTy::Int, DTy::Int);
        let op = |name: &str, kind, params, result, fails: Option<&str>| HandlerOp {
            name: name.into(),
            kind,
            params,
            result,
            uses: Vec::new(),
            fails: fails.map(Into::into),
            open: false,
            native: None,
            span: nowhere(),
        };
        let sent = LTy::list(LTy::Int);
        self.lir.handlers.push(Handler {
            name: "wire".into(),
            library: "wire".into(),
            labels: Vec::new(),
            ops: vec![
                op("send", OpKind::Task, Some(vec![n()]), LTy::Unit, Some("Unreachable")),
                op("ask", OpKind::Task, Some(vec![n()]), LTy::Int, Some("Unreachable")),
                op("sent", OpKind::Test, None, sent.clone(), None),
                op("jot", OpKind::Rule, Some(vec![n()]), LTy::Unit, None),
                op("sure", OpKind::Task, Some(vec![n()]), LTy::Int, None),
            ],
            pretend: Some(PretendId(0)),
        });
        let keep = Place {
            root: PlaceRoot::Local("sent".into()),
            path: Vec::new(),
            ty: sent.clone(),
            check: None,
            trusted: false,
            key: None,
            around: Vec::new(),
        };
        let given = || local("n", LTy::Int);
        let keep = s(StmtKind::Mutate { place: keep, op: Prim::ListPush, args: vec![given()], was: None });
        let keep = || e(ExprKind::Block(block(vec![keep.clone()])), LTy::Unit);
        let arm = |params: Vec<(String, LTy)>, body| Some(PretendArm { params, body });
        let one = || vec![("n".to_string(), LTy::Int)];
        let state = Param {
            default: Some(e(ExprKind::List(Vec::new()), sent.clone())),
            ..param("sent", sent.clone(), DTy::List(Box::new(DTy::Int)))
        };
        self.lir.pretends.push(Pretend {
            name: "PretendWire".into(),
            span: nowhere(),
            handler: WIRE,
            config: Vec::new(),
            state: vec![state],
            records: vec![true],
            arms: vec![
                arm(one(), keep()),
                arm(one(), prim(Prim::IntAdd, vec![given(), int(1000)], LTy::Int)),
                arm(Vec::new(), local("sent", sent)),
                arm(one(), keep()),
                arm(one(), prim(Prim::IntAdd, vec![given(), int(2000)], LTy::Int)),
            ],
        });
    }

    fn edge(&self, j: &Json, span: Span) -> Option<Edge> {
        let via = match j.get("via") {
            Some(r) => Some(self.named_rule(r.as_str()?)?),
            None => None,
        };
        let after = j.get("after").and_then(Json::as_int);
        let [from, to] = [self.tag(j.get("from")?)?, self.tag(j.get("to")?)?];
        Some(Edge { from, to, via, by: None, after, span })
    }

    fn tag(&self, status: &Json) -> Option<u32> {
        ["A", "B", "C"].iter().position(|s| Some(*s) == status.as_str()).map(id32)
    }

    fn trigger(&mut self, rule: RuleId, on: &Json) -> Option<()> {
        let (what, args) = head(on)?;
        match what {
            "event" => {
                let event = self.named_event(args.first()?.as_str()?)?;
                let names: Vec<&str> = self.lir.event(event).params.iter().map(|p| p.name.as_str()).collect();
                let args =
                    self.param_names(rule)?.iter().map(|p| names.iter().position(|n| n == p).map(id32)).collect();
                self.lir.events[event.index()].listeners.push(Listener { rule, args });
            }
            "every" | "tick" => {
                let n = args.first()?.as_int()?;
                let (next, arg) =
                    if what == "every" { (self.next_every(), time(n)) } else { (self.next_tick(), int(n)) };
                // Only a law that looks ahead asks, and none of these does.
                self.ticks.push(Tick { rule, next, args: vec![arg], word: what.to_string(), timeless: false });
            }
            _ => return None,
        }
        Some(())
    }

    /// One of core's functions, made once.
    fn core_fn(&mut self, name: &str, params: Vec<Param>, body: Expr) -> FnId {
        let qualified = format!("core.{name}");
        if let Some(i) = self.lir.fns.iter().position(|f| f.info.qualified == qualified) {
            return FnId(id32(i));
        }
        let info = self.info(0, name);
        self.lir.fns.push(Func { info, ..build::func(name, params, body) });
        FnId(id32(self.lir.fns.len() - 1))
    }

    /// `next_every` of `libs/core`: the first multiple of `d` after `after`.
    fn next_every(&mut self) -> FnId {
        let [after, d] = [local("after", LTy::Time), local("d", LTy::Time)];
        let passed = self.div(after, d.clone(), Rounding::Floor);
        let next = prim(Prim::IntAdd, vec![passed, int(1)], LTy::Int);
        let body = prim(Prim::IntMul, vec![next, d], LTy::Time);
        self.core_fn("next_every", vec![param("after", LTy::Time, DTy::Time), param("d", LTy::Time, DTy::Time)], body)
    }

    /// `next_tick` of `libs/core`.
    fn next_tick(&mut self) -> FnId {
        const SECOND: i128 = 1_000_000_000;
        let [after, rate] = [local("after", LTy::Time), local("rate", LTy::Int)];
        let from = prim(Prim::IntAdd, vec![self.nanoseconds(after), int(1)], LTy::Int);
        let k = self.div(prim(Prim::IntMul, vec![from, rate.clone()], LTy::Int), int(SECOND), Rounding::Ceil);
        let at = self.div(prim(Prim::IntMul, vec![k, int(SECOND)], LTy::Int), rate, Rounding::Floor);
        let body = prim(Prim::IntMul, vec![at, time(1)], LTy::Time);
        self.core_fn("next_tick", vec![param("after", LTy::Time, DTy::Time), param("rate", LTy::Int, DTy::Int)], body)
    }

    fn div(&self, a: Expr, b: Expr, how: Rounding) -> Expr {
        let ty = self.types.rounding;
        let tag = Rounding::ALL.iter().position(|r| *r == how).map_or(0, id32);
        let how = e(ExprKind::Variant { ty, tag }, LTy::Named(ty));
        prim(Prim::IntDivRound, vec![a, b, how], LTy::Int)
    }

    /// `t.div(1ns, floor)`.
    fn nanoseconds(&self, t: Expr) -> Expr {
        self.div(t, time(1), Rounding::Floor)
    }

    fn declaration(&mut self, d: &Json) -> Option<Rule> {
        let name = d.get("name")?.as_str()?;
        let id = self.named_rule(name)?;
        self.scope.clear();
        let mut params = Vec::new();
        for p in d.get("params")?.as_arr()? {
            let [name, range, default @ ..] = p.as_arr()? else { return None };
            let [lo, hi] = range.as_arr()? else { return None };
            let default = all(default, |e| self.value(e))?.pop();
            let name = name.as_str()?;
            let check = DTy::Range { lo: lo.as_int()?, hi: hi.as_int()?, inclusive: true };
            params.push(Param { default, ..param(name, LTy::Int, check) });
            self.scope.push((name.to_string(), local(name, LTy::Int)));
        }
        let mut guards = Vec::new();
        for (key, kind) in [("access", GuardKind::Access), ("guards", GuardKind::Guard)] {
            for clause in d.get(key).and_then(Json::as_arr).unwrap_or_default() {
                let [cond, error] = clause.as_arr()? else { return None };
                let name = error.as_str().unwrap_or("NotFound").to_string();
                let error = Refusal { name, ty: None, args: Vec::new() };
                guards.push(Guard { cond: self.value(cond)?, error, kind, span: nowhere(), via: Via::default() });
            }
        }
        let replay = match d.get("key") {
            Some(key) => Some(Replay { key: self.value(key)? }),
            None => None,
        };
        let kind = if d.get("kind")?.as_str()? == "task" { RuleKind::Task } else { RuleKind::Rule };
        let retry = all(d.get("retry").and_then(Json::as_arr).unwrap_or_default(), |r| self.retry(id, r))?;
        let within = match d.get("within") {
            Some(w) => Some(within(w)?),
            None => None,
        };
        let result = self.result(id);
        let mut body = self.block(d.get("body")?)?;
        body.ty = result.clone();
        Some(Rule {
            info: self.info(1, name),
            params,
            kind,
            guards,
            replay,
            budget: Budget { within, no_alloc: false },
            task: (kind == RuleKind::Task).then_some(Task { retry }),
            ..build::rule(name, Vec::new(), e(ExprKind::Block(body), result))
        })
    }

    fn retry(&self, task: RuleId, j: &Json) -> Option<Retry> {
        let backoff = match j.get("backoff") {
            None => Backoff::None,
            Some(Json::Int(d)) => Backoff::Fixed(*d),
            Some(_) => Backoff::Exponential,
        };
        let exhausted = match j.get("exhausted") {
            None => None,
            Some(rule) => {
                let rule = self.named_rule(rule.as_str()?)?;
                let own = self.param_names(task)?;
                let place = |p: &str| own.iter().position(|n| *n == p).map(id32);
                let args = self.param_names(rule)?.into_iter().map(|p| place(p).map(Some)).collect::<Option<_>>()?;
                Some(Exhausted { rule, args, span: nowhere() })
            }
        };
        let on = j.get("on").and_then(Json::as_str).map(Into::into);
        Some(Retry { tries: u32::try_from(j.get("tries")?.as_int()?).ok()?, on, backoff, exhausted })
    }

    // ---- bodies ----

    fn block(&mut self, ops: &Json) -> Option<Block> {
        let mark = self.scope.len();
        let mut stmts = Vec::new();
        for op in ops.as_arr()? {
            self.statement(op, &mut stmts)?;
        }
        self.scope.truncate(mark);
        Some(block(stmts))
    }

    fn state(&self, id: StateId) -> Expr {
        e(ExprKind::State(id), self.lir.state(id).ty.clone())
    }

    fn row(&self, status: &Json) -> Option<Expr> {
        let (row, status) = (self.types.row, self.status(status)?);
        let args = vec![Some(status)];
        Some(e(ExprKind::Construct { ty: row, tag: None, args }, LTy::Named(row)))
    }

    fn status(&self, name: &Json) -> Option<Expr> {
        let ty = self.types.status;
        Some(e(ExprKind::Variant { ty, tag: self.tag(name)? }, LTy::Named(ty)))
    }

    /// `rows`, `rows[key]` or `rows[key].status`, to be written.
    fn place(&self, path: Vec<PlaceStep>) -> Place {
        let state = self.lir.states.get(ROWS.index());
        let (ty, check) = match path.len() {
            0 => state.map(|s| (s.ty.clone(), s.check.clone())).unwrap_or((LTy::Unit, DTy::Unit)),
            1 => (LTy::Named(self.types.row), DTy::Named(self.types.row)),
            _ => (LTy::Named(self.types.status), DTy::Named(self.types.status)),
        };
        Place {
            root: PlaceRoot::State(ROWS),
            path,
            ty,
            check: Some(check),
            trusted: false,
            key: None,
            around: Vec::new(),
        }
    }

    fn statement(&mut self, op: &Json, out: &mut Vec<Stmt>) -> Option<()> {
        let (what, args) = head(op)?;
        match what {
            "log" => {
                let line = self.template(args.first()?.as_str()?)?;
                let State { ty, check, .. } = self.lir.state(LOG);
                let (ty, check, key) = (ty.clone(), Some(check.clone()), None);
                let place = Place {
                    root: PlaceRoot::State(LOG),
                    path: Vec::new(),
                    ty,
                    check,
                    trusted: false,
                    key,
                    around: Vec::new(),
                };
                out.push(s(StmtKind::Mutate { place, op: Prim::ListPush, args: vec![line], was: None }));
            }
            "fail" => {
                let fail = ExprKind::Fail { name: args.first()?.as_str()?.into(), ty: None, args: Vec::new() };
                out.push(s(StmtKind::Expr(e(fail, LTy::Never))));
            }
            "return" => out.push(s(StmtKind::Return(Some(self.value(args.first()?)?)))),
            "if" => {
                let [cond, then, els] = args else { return None };
                let cond = self.value(cond)?;
                let (then, els) = (self.block(then)?, self.block(els)?);
                let els = (!els.stmts.is_empty()).then_some(els);
                out.push(s(StmtKind::If { cond, then, els }));
            }
            "while" => {
                let [cond, body] = args else { return None };
                let cond = self.value(cond)?;
                out.push(s(StmtKind::While { cond, body: self.block(body)? }));
            }
            "look" => {
                let value = self.log_size();
                self.bind(args.first()?.as_str()?, value, out);
            }
            "emit" => {
                let [event, values] = args else { return None };
                let event = self.named_event(event.as_str()?)?;
                let args = all(values.as_arr()?, |v| self.value(v).map(Some))?;
                out.push(s(StmtKind::Expr(e(ExprKind::Emit { event, args }, LTy::Unit))));
            }
            "put" => {
                let [key, status] = args else { return None };
                let place = self.place(vec![PlaceStep::MapKey(self.value(key)?)]);
                out.push(s(StmtKind::Assign { place, value: self.row(status)? }));
            }
            "move" => {
                let [key, status] = args else { return None };
                let field = PlaceStep::Field { ty: self.types.row, index: 0 };
                let place = self.place(vec![PlaceStep::MapKey(self.value(key)?), field]);
                out.push(s(StmtKind::Assign { place, value: self.status(status)? }));
            }
            "drop" => {
                let args = vec![self.value(args.first()?)?];
                out.push(s(StmtKind::Mutate { place: self.place(Vec::new()), op: Prim::MapRemove, args, was: None }));
            }
            "let" => {
                let [name, call] = args else { return None };
                let value = self.call(call)?;
                self.bind(name.as_str()?, value, out);
            }
            "do" => out.push(s(StmtKind::Expr(self.call(args.first()?)?))),
            "all" => {
                let [names, calls] = args else { return None };
                let names = all(names.as_arr()?, Json::as_str)?;
                let branches = all(calls.as_arr()?, |c| self.call(c))?;
                let tys: Vec<LTy> = branches.iter().map(|b| b.ty.clone()).collect();
                let got = format!("all_{}", names.join("_"));
                let ty = LTy::Tuple(tys.clone());
                out.push(bind(&got, e(ExprKind::All { site: 0, branches }, ty.clone())));
                for ((i, name), item) in (0..).zip(names).zip(tys) {
                    let value = Box::new(local(&got, ty.clone()));
                    let part = e(ExprKind::Project { value, path: vec![PathStep::TupleItem(i)] }, item);
                    self.scope.push((name.into(), part));
                }
            }
            _ => return None,
        }
        Some(())
    }

    fn bind(&mut self, name: &str, value: Expr, out: &mut Vec<Stmt>) {
        self.scope.push((name.into(), local(name, value.ty.clone())));
        out.push(bind(name, value));
    }

    fn log_size(&self) -> Expr {
        prim(Prim::ListSize, vec![self.state(LOG)], LTy::Int)
    }

    fn now(&self) -> Expr {
        self.nanoseconds(engine(EngineOp::ClockNow, Vec::new(), LTy::Time))
    }

    fn template(&self, t: &str) -> Option<Expr> {
        let mut parts = Vec::new();
        for (i, piece) in t.split(['{', '}']).enumerate() {
            match (i % 2, piece) {
                (0, "") => {}
                (0, lit) => parts.push(Part::Lit(lit.into())),
                (_, "now") => parts.push(Part::Show(self.now())),
                (_, "seen") => parts.push(Part::Show(self.log_size())),
                (_, name) => parts.push(Part::Show(self.local(name)?)),
            }
        }
        Some(e(ExprKind::Interp(parts), LTy::Text))
    }

    fn local(&self, name: &str) -> Option<Expr> {
        self.scope.iter().rev().find(|(n, _)| n == name).map(|(_, x)| x.clone())
    }

    fn value(&self, j: &Json) -> Option<Expr> {
        if let Json::Int(n) = j {
            return Some(int(*n));
        }
        if let Json::Str(name) = j {
            return self.local(name);
        }
        let (what, args) = head(j)?;
        let two = |op: Prim, ty: LTy| match args {
            [a, b] => Some(prim(op, vec![self.value(a)?, self.value(b)?], ty)),
            _ => None,
        };
        match what {
            "now" => Some(self.now()),
            "seen" => Some(self.log_size()),
            "is" => {
                let [key, status] = args else { return None };
                let row = prim(Prim::MapIndex, vec![self.state(ROWS), self.value(key)?], LTy::Named(self.types.row));
                let (ty, name) = (self.types.row, "status".into());
                let field = ExprKind::Field { recv: Box::new(row), ty, index: 0, name };
                Some(equals(e(field, LTy::Named(self.types.status)), self.status(status)?))
            }
            "has" => Some(prim(Prim::MapHas, vec![self.state(ROWS), self.value(args.first()?)?], LTy::Bool)),
            "not" => Some(prim(Prim::Not, vec![self.value(args.first()?)?], LTy::Bool)),
            "add" => two(Prim::IntAdd, LTy::Int),
            "lt" => two(Prim::IntLt, LTy::Bool),
            "eq" => two(Prim::Eq, LTy::Bool),
            _ => None,
        }
    }

    fn arguments(&self, values: &Json) -> Option<Vec<Option<Expr>>> {
        all(values.as_arr()?, |v| self.value(v).map(Some))
    }

    /// A call, and all that a task waits for.
    fn call(&self, j: &Json) -> Option<Expr> {
        let (what, args) = head(j)?;
        let effect = |op: u32, name: &str, ty| {
            let args = vec![self.value(args.first()?)?];
            Some(e(ExprKind::Effect { handler: WIRE, op, name: format!("wire.{name}"), args }, ty))
        };
        match what {
            "else" => {
                let [call, fallback] = args else { return None };
                let (value, fallback) = (self.call(call)?, self.value(fallback)?);
                let ty = fallback.ty.clone();
                Some(e(ExprKind::Else { value: Box::new(value), fallback: Box::new(fallback), unwrap: false }, ty))
            }
            "race" => {
                let [calls, limit] = args else { return None };
                let branches = all(calls.as_arr()?, |c| self.call(c))?;
                let ty = branches.iter().map(|b| &b.ty).find(|t| **t != LTy::Unit).cloned().unwrap_or(LTy::Unit);
                let timeout = limit.as_int().map(|d| Box::new(time(d)));
                Some(e(ExprKind::Race { site: 0, branches, timeout }, ty))
            }
            "call" => {
                let [name, values] = args else { return None };
                let rule = self.named_rule(name.as_str()?)?;
                Some(e(ExprKind::CallRule { rule, args: self.arguments(values)? }, self.result(rule)))
            }
            "start" => {
                let [name, values] = args else { return None };
                let task = self.named_rule(name.as_str()?)?;
                Some(e(ExprKind::Start { task, args: self.arguments(values)? }, LTy::Unit))
            }
            "now" => Some(self.now()),
            "id" => Some(engine(EngineOp::IdFresh, Vec::new(), LTy::Id(Brand::Name("Thing".into())))),
            "int" | "under" => {
                let [lo, hi] = args else { return None };
                let (lo, hi) = (Box::new(self.value(lo)?), Box::new(self.value(hi)?));
                let range = e(ExprKind::Range { lo, hi, inclusive: what == "int" }, LTy::range(LTy::Int));
                Some(engine(EngineOp::RandomInt, vec![range], LTy::Int))
            }
            "token" => Some(engine(EngineOp::RandomToken, Vec::new(), LTy::Token)),
            "send" => effect(SEND, "send", LTy::Unit),
            "ask" => effect(ASK, "ask", LTy::Int),
            "sure" => effect(SURE, "sure", LTy::Int),
            "jot" => effect(JOT, "jot", LTy::Unit),
            _ => None,
        }
    }

    // ---- tests ----

    fn named_test(&self, name: &str) -> Option<usize> {
        let tests = self.json.get("tests")?.as_arr()?;
        tests.iter().position(|t| t.get("name").and_then(Json::as_str) == Some(name))
    }

    fn check(&mut self, name: &str, kind: CheckKind, what: CheckWhat) {
        let decl = format!("{}.{name}", self.name);
        self.lir.checks.push(Check { name: decl.clone(), module: self.name.clone(), kind, decl, what });
    }

    fn tests(&mut self) -> Option<()> {
        self.scope.clear();
        for (i, t) in self.json.get("tests")?.as_arr()?.iter().enumerate() {
            let name = t.get("name")?.as_str()?;
            let given = all(t.get("given")?.as_arr()?, |g| self.given(g))?;
            let mut size = self.ends_with(t)?;
            let mut stmts = Vec::new();
            for step in t.get("steps")?.as_arr()? {
                self.step(step, &mut size, &mut stmts)?;
            }
            if self.lir.states.len() > ROWS.index() {
                let expect = Expected::Value(self.state(ROWS));
                stmts.push(s(StmtKind::Expect { subject: self.state(ROWS), expect }));
            }
            self.logged.push(size);
            let info = self.info(1, name);
            let (body, result) = (block(stmts), LTy::Unit);
            self.lir.tests.push(Test {
                info,
                params: Vec::new(),
                result,
                result_check: None,
                given,
                body,
                mentions: Mentions::default(),
            });
            self.check(name, CheckKind::Test, CheckWhat::Test(TestId(id32(i))));
        }
        Some(())
    }

    /// How long `log` is where the test begins: as long as at the end of the one it goes on from.
    fn ends_with(&self, test: &Json) -> Option<i128> {
        let Some(("test", args)) = test.get("given")?.as_arr()?.first().and_then(head) else { return Some(0) };
        let parent = self.json.get("tests")?.as_arr()?.get(self.named_test(args.first()?.as_str()?)?)?;
        let lines = |s: &Json| s.get("log").and_then(Json::as_arr).map(<[Json]>::len);
        let own: usize = parent.get("steps")?.as_arr()?.iter().filter_map(lines).sum();
        Some(self.ends_with(parent)? + i128::try_from(own).ok()?)
    }

    fn given(&self, g: &Json) -> Option<Given> {
        let (what, args) = head(g)?;
        match what {
            "test" => Some(Given::Test(TestId(id32(self.named_test(args.first()?.as_str()?)?)))),
            "at" => Some(Given::Do(engine(EngineOp::ClockAt, vec![time(args.first()?.as_int()?)], LTy::Unit))),
            "seed" => Some(Given::Do(engine(EngineOp::RandomSeed, vec![int(args.first()?.as_int()?)], LTy::Unit))),
            "rows" => {
                let row = |r: &Json| match r.as_arr()? {
                    [key, status] => Some((self.value(key)?, self.row(status)?)),
                    _ => None,
                };
                let rows = all(args.first()?.as_arr()?, row)?;
                let value = e(ExprKind::MapOf(rows), self.lir.state(ROWS).ty.clone());
                Some(Given::Place { place: self.place(Vec::new()), value })
            }
            _ => None,
        }
    }

    /// One step, and what it added to `log`.
    fn step(&self, step: &Json, size: &mut i128, out: &mut Vec<Stmt>) -> Option<()> {
        let subject = self.subject(step.get("do")?)?;
        let gives = match step.get("gives")? {
            Json::Null => None,
            pair => head(pair),
        };
        match gives {
            None => out.push(s(StmtKind::Expr(subject))),
            Some(("stop", _)) => {
                out.push(s(StmtKind::Expr(subject)));
                return Some(());
            }
            Some(("ok", [value])) => {
                let value = result(value, &subject.ty)?;
                out.push(s(StmtKind::Expect { subject, expect: Expected::Value(value) }));
            }
            Some(("fail", [name])) => {
                let expect = Expected::Fail { name: name.as_str()?.into(), args: Vec::new() };
                out.push(s(StmtKind::Expect { subject, expect }));
            }
            Some(_) => return None,
        }
        let new = all(step.get("log")?.as_arr()?, |l| Some(text(l.as_str()?)))?;
        let (subject, value) = if new.is_empty() {
            (self.log_size(), int(*size))
        } else {
            let ty = LTy::list(LTy::Text);
            let added = prim(Prim::ListDrop, vec![self.state(LOG), int(*size)], ty.clone());
            *size += i128::try_from(new.len()).ok()?;
            (added, e(ExprKind::List(new), ty))
        };
        out.push(s(StmtKind::Expect { subject, expect: Expected::Value(value) }));
        Some(())
    }

    fn subject(&self, j: &Json) -> Option<Expr> {
        let (what, args) = head(j)?;
        let number = || args.first()?.as_int();
        let act = |op, arg| Some(engine(op, vec![arg], LTy::Unit));
        match what {
            "call" | "start" => self.call(j),
            "advance" => act(EngineOp::ClockAdvance, time(number()?)),
            "at" => act(EngineOp::ClockAt, time(number()?)),
            "seed" => act(EngineOp::RandomSeed, int(number()?)),
            "conflict" => act(EngineOp::StoreConflict, int(number()?)),
            "duplicate" => act(EngineOp::NetDuplicate, int(number()?)),
            "drain" => Some(engine(EngineOp::TasksDrain, Vec::new(), LTy::Unit)),
            "drop" => {
                let (ty, tag) = (self.types.leg, u32::from(args.get(1)?.as_str()? == "request"));
                let leg = e(ExprKind::Variant { ty, tag }, LTy::Named(ty));
                Some(engine(EngineOp::NetDrop, vec![int(number()?), leg], LTy::Unit))
            }
            "sent" => {
                let read = ExprKind::EffectRead { handler: WIRE, op: SENT, name: "wire.sent".into() };
                Some(e(read, LTy::list(LTy::Int)))
            }
            "dead" => Some(self.dead()),
            _ => None,
        }
    }

    /// `tasks.dead.map("{it.task} {it.key} {it.attempt} {it.error} {it.at.div(1ns, floor)}")`.
    fn dead(&self) -> Expr {
        let dead = LTy::Named(self.types.dead);
        let field = |(index, name, ty): (u32, &str, LTy)| {
            let recv = Box::new(local("it", dead.clone()));
            e(ExprKind::Field { recv, ty: self.types.dead, index, name: name.into() }, ty)
        };
        let shown = [(0, "task", LTy::Text), (1, "key", LTy::Text), (2, "attempt", LTy::Int), (3, "error", LTy::Text)];
        let at = self.nanoseconds(field((4, "at", LTy::Time)));
        let mut parts = Vec::new();
        for x in shown.map(field).into_iter().chain([at]) {
            if !parts.is_empty() {
                parts.push(Part::Lit(" ".into()));
            }
            parts.push(Part::Show(x));
        }
        let body = LambdaBody::Expr(e(ExprKind::Interp(parts), LTy::Text));
        let line = Lambda { params: vec![("it".into(), dead.clone())], captures: Vec::new(), result: LTy::Text, body };
        let line = e(ExprKind::Lambda(Box::new(line)), LTy::func(vec![dead.clone()], LTy::Text));
        let runs = engine(EngineOp::TasksDead, Vec::new(), LTy::list(dead));
        prim(Prim::ListMap, vec![runs, line], LTy::list(LTy::Text))
    }

    // ---- laws ----

    /// A law of these files holds of every trace.
    fn laws(&mut self) -> Option<()> {
        self.lir.durations = all(self.json.get("durations")?.as_arr()?, Json::as_int)?;
        for (i, l) in self.json.get("laws").and_then(Json::as_arr).unwrap_or_default().iter().enumerate() {
            let name = l.get("name")?.as_str()?;
            let named = all(l.get("trace")?.as_arr()?, Json::as_str)?;
            let crash = named.contains(&"crash");
            let traced = named.into_iter().filter(|n| *n != "crash").map(|n| self.named_rule(n));
            let traced = traced.collect::<Option<Vec<_>>>()?;
            let caused = self.caused(&traced);
            let timed = l.get("timed")?.as_bool()?;
            let starts = all(l.get("starts")?.as_arr()?, Json::as_str)?;
            let start_rules = starts.into_iter().map(|n| self.named_rule(n)).collect::<Option<_>>()?;
            let ints = all(l.get("mentions")?.as_arr()?, Json::as_int)?;
            let is_beside = l.get("beside").is_some();
            let says = l.get("says")?.as_str()?;
            let trace = |name| param(name, LTy::Trace(caused.clone()), DTy::Trace(traced.clone()));
            let (mut params, mut body) = (vec![trace("t")], self.law_body("t", says, &caused)?);
            if is_beside {
                params.push(trace("u"));
                let (left, right) = (Box::new(body), Box::new(self.law_body("u", says, &caused)?));
                body = e(ExprKind::Logic { op: Logic::And, left, right }, LTy::Bool);
            }
            let edges = self.lir.flows.iter().flat_map(|f| (0..).zip(&f.edges)).filter(|(_, x)| x.after.is_some());
            let deadlines = edges.filter(|_| timed).map(|(i, _)| (FlowId(0), i)).collect();
            self.lir.laws.push(Law {
                info: self.info(1, name),
                params,
                trace: Some(0),
                beside: is_beside.then_some(1),
                given: Vec::new(),
                traced,
                fires: Vec::new(),
                start_rules,
                whole_decides: !is_beside,
                starts_under: Vec::new(),
                binds_stored: false,
                caused,
                deadlines,
                crash,
                calls_out: Vec::new(),
                timed,
                things: Vec::new(),
                mentions: Mentions { ints, ..Mentions::default() },
                ahead: false,
                horizon: None,
                prompt: false,
                body,
            });
            self.check(name, CheckKind::Law, CheckWhat::Law(LawId(id32(i))));
        }
        Some(())
    }

    /// What a law says of its trace of this name, whose rules are `caused`.
    fn law_body(&self, trace: &str, says: &str, caused: &[RuleId]) -> Option<Expr> {
        let trace = local(trace, LTy::Trace(caused.to_vec()));
        let step = LTy::Step(caused.to_vec());
        let steps = prim(Prim::TraceSteps, vec![trace.clone()], LTy::list(step.clone()));
        let at = prim(Prim::StepAt, vec![local("s", step.clone())], LTy::Time);
        let after = |state, ty| {
            let recv = Box::new(prim(Prim::StepAfter, vec![local("s", step.clone())], LTy::World));
            e(ExprKind::WorldState { recv, state }, ty)
        };
        let holds = match says {
            // `t.states.size == t.steps.size + 1`
            "counts" => {
                let states = prim(Prim::TraceStates, vec![trace], LTy::list(LTy::World));
                let [states, steps] = [states, steps].map(|list| prim(Prim::ListSize, vec![list], LTy::Int));
                return Some(equals(states, prim(Prim::IntAdd, vec![steps, int(1)], LTy::Int)));
            }
            // `t.steps.all(s => s.after.log.last == "now {s.at.div(1ns, floor)}")`
            "tells" => {
                let now =
                    e(ExprKind::Interp(vec![Part::Lit("now ".into()), Part::Show(self.nanoseconds(at))]), LTy::Text);
                equals(prim(Prim::ListLast, vec![after(LOG, LTy::list(LTy::Text))], LTy::Text), now)
            }
            // `t.steps.all(s => s.at == 0s)`
            "still" => equals(at, e(ExprKind::Int(0), LTy::Time)),
            // `t.steps.all(s => s.at > 2day implies s.after.rows.values.all(r => r.status != B))`
            "placed" => {
                let later = prim(Prim::IntGt, vec![at, e(ExprKind::Int(TWO_DAYS), LTy::Time)], LTy::Bool);
                let row = LTy::Named(self.types.row);
                let rows = after(ROWS, LTy::map(LTy::Int, row.clone()));
                let rows = prim(Prim::MapValues, vec![rows], LTy::list(row.clone()));
                let recv = Box::new(local("r", row.clone()));
                let status = ExprKind::Field { recv, ty: self.types.row, index: 0, name: "status".into() };
                let status = e(status, LTy::Named(self.types.status));
                let gone = prim(Prim::Ne, vec![status, self.status(&Json::from("B"))?], LTy::Bool);
                let (left, right) = (Box::new(later), Box::new(all_of(rows, "r", row, gone)));
                e(ExprKind::Logic { op: Logic::Implies, left, right }, LTy::Bool)
            }
            _ => return None,
        };
        Some(all_of(steps, "s", step, holds))
    }

    /// These and all that they lead to: calls, starts, the listeners of what they emit, what a task leaves behind.
    fn caused(&self, traced: &[RuleId]) -> Vec<RuleId> {
        let mut found = traced.to_vec();
        let mut seen: BTreeSet<RuleId> = found.iter().copied().collect();
        let mut at = 0;
        while let Some(rule) = found.get(at).map(|r| self.lir.rule(*r)) {
            let mut next = Vec::new();
            if let Some(e) = rule.body.expr() {
                crate::walk::exprs(e, &mut |x| match &x.kind {
                    ExprKind::CallRule { rule, .. } => next.push(*rule),
                    ExprKind::Start { task, .. } => next.push(*task),
                    ExprKind::Emit { event, .. } => {
                        next.extend(self.lir.event(*event).listeners.iter().map(|l| l.rule));
                    }
                    _ => {}
                });
            }
            next.extend(rule.task.iter().flat_map(|t| &t.retry).filter_map(|r| r.exhausted.as_ref()).map(|x| x.rule));
            found.extend(next.into_iter().filter(|r| seen.insert(*r)));
            at += 1;
        }
        found
    }
}

fn within(j: &Json) -> Option<Within> {
    let [limit, over] = j.as_arr()? else { return None };
    let over = match over.as_str()? {
        "report" => Over::Report,
        "stop" => Over::Stop,
        "refuse" => Over::Refuse,
        _ => return None,
    };
    Some(Within { limit: limit.as_int()?, per: None, over })
}

/// What a step gave, as an expression of its type.
fn result(j: &Json, ty: &LTy) -> Option<Expr> {
    match (j, ty) {
        (Json::Null, _) => Some(unit()),
        (Json::Int(n), _) => Some(int(*n)),
        (Json::Str(t), _) => Some(text(t)),
        (Json::Arr(items), LTy::List(of)) => Some(e(ExprKind::List(all(items, |x| result(x, of))?), ty.clone())),
        _ => None,
    }
}

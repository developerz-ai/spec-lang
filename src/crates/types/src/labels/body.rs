//! One body: what each value in it is made of, and under which conditions each statement runs.

use super::flow::Flow;
use super::handed::{Given, flows};
use super::place::{Holds, foreign};
use super::{Pass, grow};
use crate::Member;
use crate::divisor::params_of;
use crate::ty::Type;
use spec_lang_ir::{
    Args, Block, Callee, CmpOp, DeclInfo, DeclRef, Expr, ExprKind, InterpPart, LabelSet, LambdaBody, LambdaId, Mode,
    Param, Place, PlaceRoot, PlaceStep, RuleId, Stmt, StmtKind, TypeDef,
};
use spec_lang_syntax::Span;

/// Members of a list that ask whether two of its items are the same.
const COMPARE: &[&str] = &["contains", "distinct"];
/// Members that put the items themselves in an order where no function says by what.
const ORDER: &[&str] = &["sort", "min", "max", "sum"];

pub(super) struct Walk<'a, 'p> {
    pub(super) pass: &'a mut Pass<'p>,
    /// Whose parameters the flows of this body name: a `fn` or a rule.
    pub(super) decl: Option<DeclRef>,
    pub(super) env: Vec<(&'p str, Flow)>,
    /// The conditions that decide whether what comes next runs.
    pub(super) under: Flow,
    /// What `return` gives.
    pub(super) gives: Flow,
    /// What a pretend keeps between two calls: a place like a state, and it says its label.
    pub(super) kept: &'p [Param],
    /// There was a `return`, so whether what comes after runs hangs on the conditions it stood under.
    left: bool,
}

impl<'a, 'p> Walk<'a, 'p> {
    pub(super) fn new(pass: &'a mut Pass<'p>, decl: Option<DeclRef>) -> Self {
        Walk { pass, decl, env: Vec::new(), under: Flow::NONE, gives: Flow::NONE, kept: &[], left: false }
    }

    pub(super) fn block(&mut self, b: &'p Block) {
        let mark = self.env.len();
        b.stmts.iter().for_each(|s| self.stmt(s));
        self.env.truncate(mark);
    }

    /// Runs `f` where `cond` decides whether it runs. If it can `return`, `cond` decides of the rest too.
    fn given(&mut self, cond: Flow, f: impl FnOnce(&mut Self)) {
        let (under, left) = (self.under, std::mem::take(&mut self.left));
        self.under = under.join(cond);
        f(self);
        if !self.left {
            self.under = under;
        }
        self.left |= left;
    }

    /// `e`, which decides what runs.
    fn condition(&mut self, e: &'p Expr) -> Flow {
        let (flow, p) = (self.expr(e), self.pass.p);
        flow.step(&mut self.pass.steps, e.span, || format!("`{}` decides what runs", p.snippet(e.span)))
    }

    fn stmt(&mut self, s: &'p Stmt) {
        match &s.kind {
            StmtKind::Let { name, ty, value, .. } => {
                let mut flow = self.expr(value).join(self.under);
                if let Some(ty) = ty {
                    flow = flow.join(self.pass.typed_as(ty, s.span));
                }
                let flow = flow.step(&mut self.pass.steps, s.span, || format!("it is `{name}`"));
                self.env.push((name, flow));
                self.pass.note(self.decl, s.span, flow);
            }
            StmtKind::Assign { place, value } => {
                let flow = self.expr(value);
                self.write(place, flow, value.span);
                self.pass.out.same(s.span, place.span);
            }
            StmtKind::Mutate { place, args, .. } => {
                let flow = args.iter().fold(Flow::NONE, |out, x| out.join(self.expr(x)));
                self.write(place, flow, s.span);
                self.pass.out.same(s.span, place.span);
            }
            StmtKind::MemberCall { place, args, .. } => {
                let flow = args.iter().fold(Flow::NONE, |out, x| out.join(self.expr(&x.value)));
                self.write(place, flow, s.span);
                self.pass.out.same(s.span, place.span);
            }
            StmtKind::Expr(e) | StmtKind::Assert(e) => {
                self.expr(e);
            }
            StmtKind::Return(e) => {
                let flow = e.as_ref().map_or(Flow::NONE, |e| self.expr(e));
                self.gives = self.gives.join(flow).join(self.under);
                self.left = true;
            }
            StmtKind::For { var, iter, body } => {
                let items = self.expr(iter);
                self.again(items, |w| {
                    w.env.push((var, items));
                    w.block(body);
                    w.env.pop();
                    items
                });
            }
            StmtKind::While { cond, body } => {
                self.again(Flow::NONE, |w| {
                    let cond = w.condition(cond);
                    w.given(cond, |w| w.block(body));
                    cond
                });
            }
            StmtKind::If { cond, then, els } => {
                let mark = self.env.len();
                let flow = self.condition(cond);
                self.given(flow, |w| {
                    w.block(then);
                    els.iter().for_each(|b| w.block(b));
                });
                self.env.truncate(mark);
            }
            StmtKind::Match { scrutinee, arms } => {
                let value = self.expr(scrutinee);
                self.given(value, |w| {
                    for a in arms {
                        let mark = w.env.len();
                        let asked = w.pattern(&a.pattern, value);
                        w.given(asked, |w| w.block(&a.body));
                        w.env.truncate(mark);
                    }
                });
            }
            StmtKind::Expect { subject, expect } => {
                self.expr(subject);
                self.expect(expect);
            }
        }
    }

    /// Runs the body of a loop until one more round brings nothing new into what it changes, or decides whether it runs.
    fn again(&mut self, first: Flow, mut round: impl FnMut(&mut Self) -> Flow) {
        let mut cond = first;
        loop {
            let (before, under): (Vec<Flow>, _) = (self.env.iter().map(|(_, f)| *f).collect(), self.under);
            self.given(cond, |w| cond = cond.join(round(w)));
            if self.under == under && self.env.iter().zip(&before).all(|((_, now), then)| now == then) {
                return;
            }
        }
    }

    /// Adds to the local `name`, and gives all it may be now.
    pub(super) fn put(&mut self, name: &str, more: Flow) -> Flow {
        let Some((_, known)) = self.env.iter_mut().rev().find(|(n, _)| *n == name) else { return more };
        *known = known.join(more);
        *known
    }

    pub(super) fn local(&self, name: &str) -> Flow {
        self.env.iter().rev().find(|(n, _)| *n == name).map_or(Flow::NONE, |(_, f)| *f)
    }

    // ---- expressions ----

    /// The labels of the value of `e`. Those that its type says of a part are apart: [`Flow::inside`].
    pub(super) fn expr(&mut self, e: &'p Expr) -> Flow {
        let mut flow = self.kind(e);
        // `it.before[k]`: the world stands for the one state its module has.
        if let Some(s) = self.pass.typed.only_state(e) {
            flow = flow.join(self.pass.state(s));
        }
        self.pass.note(self.decl, e.span, flow);
        let inside = self.inside(e, flow);
        flow.holding(inside)
    }

    pub(super) fn all(&mut self, xs: impl IntoIterator<Item = &'p Expr>) -> Flow {
        xs.into_iter().fold(Flow::NONE, |out, x| out.join(self.expr(x)))
    }

    /// `e`, looked at with all that is in it: compared, or made a text.
    fn whole(&mut self, e: &'p Expr) -> Flow {
        let flow = self.expr(e);
        flow.join(flow.inside())
    }

    /// The labels of what is in `e`, whose own are `flow`, by its type. What a type parameter stands for the caller knows,
    /// and `flow` brings it along.
    fn inside(&mut self, e: &'p Expr, flow: Flow) -> Flow {
        let Some(ty) = self.pass.typed.ty(e) else { return flow.inside() };
        let open = if is_open(ty) { flow.inside() } else { Flow::NONE };
        let set = self.pass.whole(ty);
        if set.is_empty() {
            return open;
        }
        let p = self.pass.p;
        let what = || match ty {
            Type::Failure | Type::Result(_) => {
                format!("`{}` may be any error that is raised, and one has `{set}` data", p.snippet(e.span))
            }
            _ => format!("a part of `{}` is `{set}`", p.snippet(e.span)),
        };
        open.join(Flow::of(set, self.pass.steps.add(None, e.span, what)))
    }

    fn kind(&mut self, e: &'p Expr) -> Flow {
        let p = self.pass.p;
        match &e.kind {
            ExprKind::Unit
            | ExprKind::Bool(_)
            | ExprKind::Int(_)
            | ExprKind::Num(_)
            | ExprKind::Text(_)
            | ExprKind::Lit(_)
            | ExprKind::Variant { .. }
            | ExprKind::Generic(_)
            | ExprKind::Hole { .. }
            | ExprKind::DeviceWrites(_) => Flow::NONE,
            ExprKind::Interp(parts) => {
                let mut out = Flow::NONE;
                for part in parts {
                    if let InterpPart::Expr(x) = part {
                        let flow = self.whole(x);
                        let text = Holds { says: LabelSet { pii: true, secret: false }, ..Holds::open("a text") };
                        self.goes(flow, x.span, &text);
                        out = out.join(flow);
                    }
                }
                out
            }
            ExprKind::Local(name) | ExprKind::Take { name, .. } => self.local(name),
            ExprKind::Const(c) => self.pass.consts[c.index()],
            ExprKind::State(s) => {
                let state = self.pass.state(*s);
                self.read_at(state, e.span)
            }
            ExprKind::EffectRead(op) => self.pass.answer(op.handler, op.op),
            ExprKind::Call { callee, args, .. } => self.call(*callee, args, e.span),
            ExprKind::CallValue { callee, args } => {
                let given = self.all(args);
                self.apply(given);
                self.expr(callee).join(given)
            }
            ExprKind::Method { recv, name, args } => self.member(e, recv, name, args.iter().map(|a| &a.value)),
            ExprKind::Prop { recv, name } => self.member(e, recv, name, std::iter::empty()),
            ExprKind::Index { recv, key } => self.expr(recv).join(self.expr(key)),
            ExprKind::With { recv, fields } => {
                let mut out = self.expr(recv);
                let of = match self.pass.typed.ty(recv) {
                    Some(Type::Named(t, _)) => Some(&p.ty(*t).def),
                    _ => None,
                };
                for (name, x) in fields {
                    let field = match of {
                        Some(TypeDef::Record(fs)) => fs.iter().find(|f| f.name == *name),
                        _ => None,
                    };
                    let says = field.map_or(LabelSet::NONE, |f| p.labels_of(&f.labels, &f.ty));
                    out = out.join(self.expr(x).without(says));
                }
                out
            }
            ExprKind::Lambda(l) => {
                let given = self.pass.applied;
                self.lambda(*l, given)
            }
            ExprKind::TryCall(x)
            | ExprKind::Old(x)
            | ExprKind::ArrayFill(x)
            | ExprKind::Premise(x)
            | ExprKind::Unary(_, x)
            | ExprKind::Mint { value: x, .. }
            | ExprKind::LiveValues { world: x, .. } => self.expr(x),
            ExprKind::Binary(_, l, r) | ExprKind::Around { x: l, by: r } | ExprKind::Range { lo: l, hi: r, .. } => {
                self.expr(l).join(self.expr(r))
            }
            ExprKind::Compare(first, rest) => {
                let mut out = self.whole(first);
                for (op, x) in rest {
                    // `k in m` asks for the keys only.
                    out = out.join(if *op == CmpOp::In { self.expr(x) } else { self.whole(x) });
                }
                out
            }
            ExprKind::Is { value, pattern, .. } => {
                let value = self.expr(value);
                value.join(self.pattern(pattern, value))
            }
            ExprKind::Tuple(xs) | ExprKind::List(xs) | ExprKind::SetOf(xs) => self.all(xs),
            ExprKind::MapOf(pairs) => self.all(pairs.iter().flat_map(|(k, v)| [k, v])),
            ExprKind::If { cond, then, els } => {
                let mark = self.env.len();
                let mut out = self.condition(cond);
                self.given(out, |w| out = out.join(w.expr(then)).join(w.expr(els)));
                self.env.truncate(mark);
                out
            }
            ExprKind::Else { value, fallback, .. } => {
                let mut out = self.expr(value);
                self.given(out, |w| out = out.join(w.expr(fallback)));
                out
            }
            ExprKind::Fail(f) => {
                self.fails(f);
                Flow::NONE
            }
            ExprKind::Match { scrutinee, arms } => {
                let value = self.expr(scrutinee);
                let mut out = value;
                self.given(value, |w| {
                    for a in arms {
                        let mark = w.env.len();
                        let asked = w.pattern(&a.pattern, value);
                        w.given(asked, |w| out = out.join(asked).join(w.expr(&a.value)));
                        w.env.truncate(mark);
                    }
                });
                out
            }
            ExprKind::Block(b) => self.value_of(b),
            ExprKind::Emit { event, args } => {
                let e = p.event(*event);
                let given = self.sent(&e.info, &e.params, args, &format!("the event `{}`", e.info.name));
                for l in &e.listeners {
                    let of = |i: &Option<u32>| i.and_then(|i| given.get(i as usize)).copied().unwrap_or_default();
                    let heard: Vec<Flow> = l.args.iter().map(of).collect();
                    self.give(DeclRef::Rule(l.rule), &heard);
                }
                Flow::NONE
            }
            ExprKind::Start { task, args } => {
                let d = p.rule(*task);
                let given = self.sent(&d.info, &d.params, args, &format!("the task `{}`", d.info.name));
                self.give(DeclRef::Rule(*task), &given);
                Flow::NONE
            }
            ExprKind::All { branches } => self.all(branches.iter().map(|b| &b.value)),
            ExprKind::Race { branches, timeout } => {
                self.all(branches.iter().map(|b| &b.value).chain(timeout.as_deref()))
            }
            ExprKind::Liveness { trace, here, within, pred } => {
                let world = here.iter().fold(self.local(trace), |out, name| out.join(self.local(name)));
                self.apply(world);
                self.all(within.as_deref().into_iter().chain([&**pred])).join(world)
            }
            ExprKind::Borrow { place, .. } => self.read(place),
            ExprKind::Atomic { place, args, .. } => {
                let given = self.all(args);
                self.write(place, given, e.span);
                self.read(place).join(given)
            }
            ExprKind::Device { value, .. } => {
                if let Some(x) = value {
                    let flow = self.expr(x);
                    self.goes(flow, x.span, &Holds::open("a register"));
                }
                Flow::NONE
            }
        }
    }

    /// The value of a block is its `return`.
    fn value_of(&mut self, b: &'p Block) -> Flow {
        let (gives, left) = (std::mem::take(&mut self.gives), std::mem::take(&mut self.left));
        let under = self.under;
        self.block(b);
        (self.under, self.left) = (under, left);
        std::mem::replace(&mut self.gives, gives)
    }

    /// What stands in a place with labels, read at `at`.
    fn read_at(&mut self, flow: Flow, at: Span) -> Flow {
        let p = self.pass.p;
        flow.step(&mut self.pass.steps, at, || format!("`{}` reads it", p.snippet(at)))
    }

    /// What `place` holds.
    fn read(&mut self, place: &'p Place) -> Flow {
        let keys = self.keys(place);
        let root = match &place.root {
            PlaceRoot::State(s) => self.pass.state(*s),
            PlaceRoot::Local { name, .. } => self.local(name),
            PlaceRoot::Device(_) => Flow::NONE,
        };
        let fields = self.pass.typed.fields(place);
        fields.iter().fold(root.join(keys), |out, (ty, i)| out.join(self.pass.field_of(*ty, None, *i)))
    }

    pub(super) fn keys(&mut self, place: &'p Place) -> Flow {
        self.all(place.path.iter().filter_map(|step| match step {
            PlaceStep::Index(k) => Some(k),
            PlaceStep::Field(_) => None,
        }))
    }

    /// The body of `l` where each of its parameters is `given`.
    fn lambda(&mut self, l: LambdaId, given: Flow) -> Flow {
        let l = self.pass.p.lambda(l);
        let mark = self.env.len();
        self.env.extend(l.params.iter().map(|name| (name.as_str(), given)));
        let out = match &l.body {
            LambdaBody::Expr(x) => self.expr(x),
            LambdaBody::Block(b) => self.value_of(b),
        };
        self.env.truncate(mark);
        out
    }

    /// Somebody calls a function value and gives it `given`. Which one is not known, so every one may get it.
    fn apply(&mut self, given: Flow) {
        let flow = self.pass.settled(self.decl, given.join(self.under));
        self.pass.changed |= grow(&mut self.pass.applied, flow);
    }

    fn call(&mut self, callee: Callee, args: &'p Args, at: Span) -> Flow {
        let p = self.pass.p;
        match callee {
            Callee::Fn(f) => {
                let d = p.func(f);
                let given = self.arguments(args);
                let sent =
                    if d.body.foreign().is_some() { self.foreign_gets(&d.info, &d.params, args) } else { Vec::new() };
                if d.body.expr().is_none() || p.is_core(&d.info) {
                    let all =
                        given.into_iter().flatten().map(|(_, flow)| flow).chain(sent).fold(Flow::NONE, Flow::join);
                    self.apply(all);
                    return d.result.as_ref().map_or(all, |ty| all.join(self.pass.typed_as(ty, d.info.name_span)));
                }
                self.gives(DeclRef::Fn(f), &given, at)
            }
            Callee::Rule(r) if self.decl.is_none() => {
                // A call from outside, which a trace shows: its parameters say what they get.
                let d = p.rule(r);
                let mut given = vec![None; d.params.len()];
                for (i, x) in d.params.iter().enumerate() {
                    let Some(a) = args.get(i).and_then(Option::as_ref) else { continue };
                    let flow = self.expr(a);
                    given[i] = Some(flow);
                    let mut place = self.pass.taken(x, &d.info, &format!("`{}`", d.info.name));
                    place.says = place.says.join(self.pass.rules[r.index()].params[i].set());
                    self.goes(flow, a.span, &place);
                }
                let given = self.filled(DeclRef::Rule(r), given);
                self.lent(r, args, &given);
                self.pass.rules[r.index()].result.called(&self.pass.rules[r.index()].params, Flow::NONE)
            }
            Callee::Rule(r) => {
                let d = p.rule(r);
                if d.body.foreign().is_some() {
                    self.foreign_gets(&d.info, &d.params, args);
                }
                let given = self.arguments(args);
                let filled = self.filled(DeclRef::Rule(r), flows(&given));
                self.lent(r, args, &filled);
                self.gives(DeclRef::Rule(r), &given, at)
            }
            Callee::Record(t) => match &p.ty(t).def {
                TypeDef::Record(fields) => self.made(fields, args),
                TypeDef::Alias(_) | TypeDef::Sum(_) | TypeDef::Rules(_) => self.all(args.iter().flatten()),
            },
            Callee::Variant(t, tag) => match &p.ty(t).def {
                TypeDef::Sum(variants) if (tag as usize) < variants.len() => {
                    self.made(&variants[tag as usize].fields, args)
                }
                _ => self.all(args.iter().flatten()),
            },
            Callee::Effect(op) => {
                let params = p.effect_op(op).and_then(|o| o.params.as_deref()).unwrap_or(&[]);
                let name = p.effect_name(op);
                let told = |set| format!("whether `{name}` is called tells of a `{set}` value");
                if let Some((d, set)) = self.tells(self.under, at, told) {
                    self.says(d, set, self.under);
                }
                let given = self.sent(&p.handler(op.handler).info, params, args, &format!("`{name}`"));
                given.into_iter().fold(self.pass.answer(op.handler, op.op), Flow::join)
            }
            Callee::Id | Callee::Token | Callee::Word(_) | Callee::OnType(..) => self.all(args.iter().flatten()),
        }
    }

    /// What a body in another language gets, which nobody here reads.
    fn foreign_gets(&mut self, info: &DeclInfo, params: &'p [Param], args: &'p Args) -> Vec<Flow> {
        self.sent(info, params, args, &foreign(info))
    }

    /// What `r` leaves in the places it is lent, where its parameters get `given`.
    fn lent(&mut self, r: RuleId, args: &'p Args, given: &[Flow]) {
        let d = self.pass.p.rule(r);
        for (i, x) in d.params.iter().enumerate().filter(|(_, x)| x.mode == Mode::Mut) {
            let Some(Expr { kind: ExprKind::Borrow { place, .. }, span, .. }) = args.get(i).and_then(Option::as_ref)
            else {
                continue;
            };
            let how = || format!("`{}` leaves it there as `{}`", d.info.name, x.name);
            let left = self.pass.rules[r.index()].left[i].called(given, Flow::NONE);
            let left = left.step(&mut self.pass.steps, *span, how);
            self.write(place, left, *span);
        }
    }

    /// All that the parameters of `d` get, where `None` is one that takes its default.
    pub(super) fn filled(&mut self, d: DeclRef, given: Vec<Option<Flow>>) -> Vec<Flow> {
        let defaults = self.pass.known(d).map_or_else(Vec::new, |known| known.defaults.clone());
        let mut args: Vec<Flow> = Vec::new();
        for ((given, default), x) in given.into_iter().zip(defaults).zip(params_of(self.pass.p, d)) {
            args.push(given.unwrap_or_else(|| self.pass.left_out(x, default, &args, Flow::NONE)));
        }
        args
    }

    /// What a call of `d`, whose body the program has, gives.
    fn gives(&mut self, d: DeclRef, given: &Given, at: Span) -> Flow {
        let mut args = self.filled(d, flows(given));
        let (p, name) = (self.pass.p, &self.pass.p.info(d).name);
        let is_given = given.iter().map(Option::is_some);
        for ((arg, x), _) in args.iter_mut().zip(params_of(p, d)).zip(is_given).filter(|(_, is_given)| *is_given) {
            // Two parameters may get one value: a step is told from another by where it is.
            *arg = arg.step(&mut self.pass.steps, x.span, || format!("`{name}` gets it as `{}`", x.name));
        }
        // The step into a library is one of the condition of this call, and of no other.
        let under = self.under;
        self.hands(d, given, at);
        self.give(d, &args);
        self.under = under;
        let result = self.pass.known(d).map_or(Flow::NONE, |known| known.result);
        result.called(&args, Flow::NONE).step(&mut self.pass.steps, at, || format!("`{name}` gives what it made of it"))
    }

    /// `recv.name` and `recv.name(args)`.
    fn member(&mut self, e: &'p Expr, recv: &'p Expr, name: &str, args: impl Iterator<Item = &'p Expr>) -> Flow {
        let of = self.expr(recv);
        let member = self.pass.typed.member(e);
        match member {
            Some(Member::Field { ty, index }) => {
                let field = self.pass.field_of(*ty, None, *index);
                of.join(self.read_at(field, e.span))
            }
            Some(Member::VariantField { ty, by_tag }) => {
                let places = (0..).zip(by_tag).filter_map(|(tag, i)| Some((tag, (*i)?)));
                let field = places.fold(Flow::NONE, |out, (tag, i)| out.join(self.pass.field_of(*ty, Some(tag), i)));
                of.join(self.read_at(field, e.span))
            }
            Some(Member::WorldState(s)) => of.join(self.pass.state(*s)),
            Some(Member::EventArg { by_rule }) => {
                let places = by_rule.iter().filter_map(|(r, i)| Some((*r, (*i)? as usize)));
                places.fold(of, |out, (r, i)| out.join(self.pass.rules[r.index()].params[i]))
            }
            Some(Member::Decl(d @ (DeclRef::Fn(_) | DeclRef::Rule(_)))) => {
                let mut given: Given = vec![Some((recv.span, of))];
                given.extend(args.map(|x| Some(self.argument(x))));
                self.gives(*d, &given, e.span)
            }
            Some(Member::Trace) if name == "reply" => {
                let all = self.pass.rules.iter().map(|r| r.result.called(&r.params, Flow::NONE));
                all.fold(of, Flow::join)
            }
            _ => self.core(of, name, args),
        }
    }

    /// A member that core has: it looks at the value, and at what is in it through the functions it is given.
    fn core(&mut self, of: Flow, name: &str, args: impl Iterator<Item = &'p Expr>) -> Flow {
        let (functions, plain): (Vec<_>, Vec<_>) =
            args.partition(|x| matches!(self.pass.typed.ty(x), Some(Type::Func(..))));
        let mut out = of.join(self.all(plain));
        for f in &functions {
            if let ExprKind::Lambda(l) = &f.kind {
                // What it gives may come back to it: `fold`.
                let once = self.lambda(*l, out);
                let flow = self.lambda(*l, out.join(once));
                self.pass.note(self.decl, f.span, flow);
                out = out.join(flow);
            } else {
                self.apply(out);
                out = out.join(self.expr(f));
            }
        }
        if COMPARE.contains(&name) || ORDER.contains(&name) && functions.is_empty() {
            out = out.join(of.inside());
        }
        out
    }
}

/// Whether something in a value of this type is of a type that only the caller knows. An id has nothing of what it is of.
fn is_open(ty: &Type) -> bool {
    match ty {
        Type::Param(_) => true,
        Type::Id(_) => false,
        _ => ty.inside().into_iter().any(is_open),
    }
}

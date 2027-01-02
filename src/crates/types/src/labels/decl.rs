//! One declaration: what its body is told, and what is learned of it.

use super::body::Walk;
use super::flow::Flow;
use super::place::{Holds, foreign};
use super::{Pass, grow};
use spec_lang_ir::{
    Body, Case, ConstId, Contract, DeclInfo, DeclRef, Expect, FnId, Given, Guard, LawId, Mode, Param, PretendId,
    RuleId, RuleKind, StateId, TestId, Trigger, Ty,
};

/// What one reading of a body says of its declaration.
struct Learned {
    defaults: Vec<Flow>,
    result: Flow,
    left: Vec<Flow>,
}

impl<'a, 'p> Walk<'a, 'p> {
    pub(super) fn constant(pass: &'a mut Pass<'p>, c: ConstId) {
        let d = pass.p.constant(c);
        let declared = d.ty.as_ref().map_or(Flow::NONE, |ty| pass.typed_as(ty, d.info.name_span));
        let flow = Walk::new(pass, None).expr(&d.value).join(declared);
        pass.changed |= grow(&mut pass.consts[c.index()], flow);
        pass.note(None, d.info.name_span, flow);
    }

    pub(super) fn state(pass: &'a mut Pass<'p>, s: StateId) {
        let d = pass.p.state(s);
        let says = pass.p.labels_of(&d.info.labels, &d.ty);
        pass.out.add(d.info.name_span, says);
        let mut walk = Walk::new(pass, None);
        if let Some(init) = &d.init {
            let flow = walk.expr(init);
            let state = Holds { name: format!("the state `{}`", d.info.name), says, written: Some(d.info.span) };
            walk.goes(flow, init.span, &state);
        }
    }

    pub(super) fn func(pass: &'a mut Pass<'p>, f: FnId) {
        let d = pass.p.func(f);
        if pass.p.is_core(&d.info) {
            return;
        }
        let mut walk = Walk::new(pass, Some(DeclRef::Fn(f)));
        let defaults = walk.params(&d.params);
        walk.foreign_defaults(&d.info, &d.params, &d.body, &defaults);
        d.triggers.iter().for_each(|t| {
            walk.all(t.exprs());
        });
        walk.guards(&d.access);
        walk.contracts(&d.pre);
        let mut result = walk.body(&d.body);
        if let Some(ty) = &d.result {
            result = result.join(walk.pass.typed_as(ty, d.info.name_span));
        }
        walk.after(&d.post, result);
        walk.cases(&d.cases);
        Self::known(pass, DeclRef::Fn(f), &d.params, Learned { defaults, result, left: Vec::new() });
    }

    pub(super) fn rule(pass: &'a mut Pass<'p>, r: RuleId) {
        let p = pass.p;
        let d = p.rule(r);
        let mut walk = Walk::new(pass, Some(DeclRef::Rule(r)));
        let defaults = walk.params(&d.params);
        walk.foreign_defaults(&d.info, &d.params, &d.body, &defaults);
        for t in &d.triggers {
            walk.all(t.exprs());
            if let Trigger::Event { event, .. } = t {
                walk.heard(*event, r);
            }
        }
        walk.guards(&d.access);
        let key = walk.all(&d.idempotent);
        if d.kind == RuleKind::Task {
            let key = walk.pass.settled(walk.decl, key);
            walk.pass.changed |= grow(&mut walk.pass.dead, key);
            walk.pass.changed |= grow(&mut walk.pass.keys, key);
        }
        for m in &d.entry_moves {
            walk.keys(&m.place);
        }
        walk.contracts(&d.pre);
        walk.guards(&d.guards);
        let mut result = walk.body(&d.body);
        // Somebody else's body leaves there of all it gets.
        let is_here = d.body.expr().is_some();
        let left = |x: &Param| match x.mode {
            Mode::Mut if is_here => walk.local(&x.name),
            Mode::Mut => result,
            Mode::Val | Mode::Own | Mode::Ref => Flow::NONE,
        };
        let left = d.params.iter().map(left).collect();
        if let Some(ty) = &d.result {
            result = result.join(walk.pass.typed_as(ty, d.info.name_span));
        }
        walk.after(&d.post, result);
        for out in d.retry.iter().filter_map(|r| r.exhausted.as_ref()) {
            // A commit of its own, which a trace shows as a call.
            let to = p.rule(out.rule);
            for (x, i) in to.params.iter().zip(&out.args).filter_map(|(x, i)| Some((x, (*i)?))) {
                let place = walk.pass.taken(x, &to.info, &format!("`{}`", to.info.name));
                walk.goes(Flow::param(i as usize), out.span, &place);
            }
            let given = out.args.iter().map(|i| i.map(|i| Flow::param(i as usize))).collect();
            let given = walk.filled(DeclRef::Rule(out.rule), given);
            walk.give(DeclRef::Rule(out.rule), &given);
        }
        Self::known(pass, DeclRef::Rule(r), &d.params, Learned { defaults, result, left });
    }

    /// Keeps what was learned of `d`.
    fn known(pass: &mut Pass<'p>, d: DeclRef, params: &[Param], learned: Learned) {
        // Under which conditions it is called says nothing of what it gives: the caller joins its own.
        let args: Vec<Flow> = (0..params.len()).map(Flow::param).collect();
        let result = learned.result.called(&args, Flow::NONE);
        let left: Vec<Flow> = learned.left.into_iter().map(|x| x.called(&args, Flow::NONE)).collect();
        let name = pass.p.info(d).name_span;
        // Whoever leaves a parameter out gives it its default: the program, and also a command, a request, the clock, an
        // event or `run`, which stand in no call that is read here. So each declaration gets its own defaults.
        let Some((given, under)) = pass.known(d).map(|known| (known.params.clone(), known.under)) else { return };
        let defaults = params.iter().zip(&learned.defaults);
        let defaults: Vec<Flow> = defaults.map(|(x, flow)| pass.left_out(x, *flow, &given, under)).collect();
        let Some(known) = pass.known(d) else { return };
        let mut new = grow(&mut known.result, result);
        for (known, default) in known.params.iter_mut().zip(defaults) {
            new |= grow(known, default);
        }
        for (known, more) in
            known.defaults.iter_mut().zip(learned.defaults).chain(known.left.iter_mut().zip(left.iter().copied()))
        {
            new |= grow(known, more);
        }
        pass.changed |= new;
        for (i, x) in params.iter().enumerate() {
            let left = left.get(i).copied().unwrap_or(Flow::NONE);
            pass.note(Some(d), x.span, Flow::param(i).join(left));
        }
        pass.note(Some(d), name, result);
    }

    pub(super) fn test(pass: &'a mut Pass<'p>, t: TestId) {
        let d = pass.p.test(t);
        let mut walk = Walk::new(pass, None);
        walk.outside(&d.params);
        for g in &d.given {
            match g {
                Given::Place { place, value, .. } => {
                    let flow = walk.expr(value);
                    walk.write(place, flow, value.span);
                }
                Given::Do { call, .. } => {
                    walk.expr(call);
                }
                Given::Install { pretend, args, .. } => {
                    let to = walk.pass.p.pretend(*pretend);
                    walk.sent(&to.info, &to.config, args, &format!("the pretend `{}`", to.info.name));
                }
                Given::Test { .. } => {}
            }
        }
        walk.block(&d.body);
        let gives = walk.gives;
        walk.cases(&d.cases);
        pass.note(None, d.info.name_span, gives);
    }

    /// What answers for a handler in a test. An operation is told what its declaration says, and gives what it says.
    pub(super) fn pretend(pass: &'a mut Pass<'p>, x: PretendId) {
        let p = pass.p;
        let d = p.pretend(x);
        if p.is_core(&d.info) {
            return;
        }
        let handler = p.handler(d.handler);
        let mut walk = Walk::new(pass, None);
        walk.outside(&d.config);
        for x in &d.state {
            if let Some(first) = &x.default {
                let flow = walk.expr(first);
                walk.goes(flow, first.span, &walk.pass.kept(x));
            }
            let flow = walk.pass.param(x);
            walk.env.push((&x.name, flow));
            walk.pass.note(None, x.span, flow);
        }
        walk.kept = &d.state;
        let mark = walk.env.len();
        for (op, arm) in handler.ops.iter().zip(&d.arms) {
            let Some(arm) = arm else { continue };
            for (name, x) in arm.params.iter().zip(op.params.iter().flatten()) {
                let flow = walk.pass.param(x);
                walk.env.push((name, flow));
            }
            let flow = walk.expr(&arm.body);
            walk.env.truncate(mark);
            if let Some(ty) = &op.result {
                let name = format!("the answer of `{}.{}`", handler.info.name, op.name);
                let says = p.labels_of(&[], ty);
                walk.goes(flow, arm.body.span, &Holds { name, says, written: None });
            }
        }
    }

    pub(super) fn law(pass: &'a mut Pass<'p>, l: LawId) {
        let d = pass.p.law(l);
        let mut walk = Walk::new(pass, None);
        walk.outside(&d.params);
        walk.expr(&d.body);
    }

    /// The claims of a `ty` are asked of a value with these labels.
    pub(super) fn claims(pass: &'a mut Pass<'p>, ty: &Ty, flow: Flow) {
        let p = pass.p;
        let mut walk = Walk::new(pass, None);
        for claim in p.claims_of(ty) {
            walk.env.push(("self", flow));
            walk.expr(&p.claim(claim).expr);
            walk.env.pop();
        }
    }

    /// The parameters of what nobody in the program calls: they have what is written on them, and what their defaults have.
    fn outside(&mut self, params: &'p [Param]) {
        for x in params {
            let flow = self.all(&x.default).join(self.pass.param(x));
            self.env.push((&x.name, flow));
            self.pass.note(None, x.span, flow);
        }
    }

    /// Each parameter by its place, and its default of those before it.
    fn params(&mut self, params: &'p [Param]) -> Vec<Flow> {
        self.under = Flow::under();
        let mut defaults = Vec::new();
        for (i, x) in params.iter().enumerate() {
            defaults.push(x.default.as_ref().map_or(Flow::NONE, |d| self.expr(d)));
            let written = self.pass.param(x);
            self.env.push((&x.name, Flow::param(i).join(written)));
        }
        defaults
    }

    /// A body in another language gets the defaults too, and nobody here reads what it does with them.
    fn foreign_defaults(&mut self, info: &DeclInfo, params: &[Param], body: &Body, defaults: &[Flow]) {
        if body.foreign().is_some() {
            let before: Vec<Flow> = (0..params.len()).map(Flow::param).collect();
            for (x, flow) in params.iter().zip(defaults) {
                let flow = self.pass.left_out(x, *flow, &before, Flow::under());
                let place = self.pass.taken(x, info, &foreign(info));
                self.goes(flow, x.span, &place);
            }
        }
    }

    fn body(&mut self, b: &'p Body) -> Flow {
        match b.expr() {
            Some(e) => self.expr(e).join(self.gives),
            // Somebody else's: of all it gets.
            None => self.env.iter().fold(Flow::NONE, |out, (_, f)| out.join(*f)),
        }
    }

    /// What a refusal tells is one bit of its condition: it is let through, and so what runs after it hangs on nothing.
    fn guards(&mut self, guards: &'p [Guard]) {
        for g in guards {
            self.expr(&g.cond);
            self.fails(&g.error);
        }
    }

    fn contracts(&mut self, all: &'p [Contract]) {
        self.all(all.iter().map(|c| &c.cond));
    }

    fn after(&mut self, post: &'p [Contract], result: Flow) {
        self.env.push(("result", result));
        self.contracts(post);
        self.env.pop();
    }

    fn cases(&mut self, cases: &'p [Case]) {
        for c in cases {
            self.all(c.args.iter().flatten());
            self.expect(&c.expect);
        }
    }

    pub(super) fn expect(&mut self, e: &'p Expect) {
        match e {
            Expect::Value(x) => self.expr(x),
            Expect::Fail(f) => self.all(f.args.iter().flatten()),
        };
    }
}

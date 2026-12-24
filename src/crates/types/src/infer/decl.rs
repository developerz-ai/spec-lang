//! Declarations: what each writes about types, and every body, default and note of it that is an expression.

use super::order::order;
use super::say::Why;
use super::{Body, Infer, Part};
use crate::ty::{Type, TypeArg, erase};
use spec_lang_ir::visit::claims_in;
use spec_lang_ir::{
    Body as Code, Case, ClaimId, Contract, DeclInfo, DeclRef, EventDecl, Expr, ExprId, Field, FlowDecl, Given, Guard,
    HandlerId, LawId, NoteSig, OpKind, Param, PretendId, Program, StateDecl, StateId, Trigger, Ty, TypeDef, TypeId,
    TypedArg, Who,
};
use spec_lang_syntax::Span;
use std::collections::BTreeMap;

impl<'p> Infer<'p> {
    pub(super) fn declarations(&mut self) {
        for d in order(self.p) {
            self.declaration(d);
            self.notes(d);
        }
        self.callers();
        // The toolchain performs what core's handlers say, but an argument that a call leaves out is an expression there.
        for h in self.p.handlers.iter().filter(|h| self.p.is_core(&h.info)) {
            for ps in h.ops.iter().filter_map(|op| op.params.as_deref()) {
                if ps.iter().any(|x| x.default.is_some()) {
                    self.body(&h.info).params(ps);
                }
            }
        }
        // Words, those of a library too.
        for sig in self.p.notes.iter().filter(|sig| !self.p.is_core(&sig.info)) {
            self.note(sig);
        }
        for h in (0..).map(HandlerId).zip(&self.p.handlers).filter(|(_, h)| !self.p.is_core(&h.info)) {
            self.handler(h.0);
        }
        for h in (0..).map(PretendId).zip(&self.p.pretends).filter(|(_, h)| !self.p.is_core(&h.info)) {
            self.pretend(h.0);
        }
    }

    fn body(&mut self, decl: &'p DeclInfo) -> Body<'_, 'p> {
        Body::new(self, decl)
    }

    fn declaration(&mut self, d: DeclRef) {
        let p = self.p;
        match d {
            DeclRef::Type(t) => {
                let mut b = self.body(p.info(d)).with_generics(&p.ty(t).generics);
                b.type_(t);
                if let Some(claim) = p.layout_of(t).and_then(|l| l.claim.as_ref()) {
                    b.claimed(claim.id);
                }
            }
            DeclRef::Const(c) => {
                let c = p.constant(c);
                let given = self.body(&c.info).value(&c.value, c.ty.as_ref());
                self.inferred(d, c.ty.as_ref(), given);
            }
            DeclRef::State(s) => {
                let s = p.state(s);
                let mut b = self.body(&s.info);
                match &s.init {
                    Some(init) => {
                        b.value(init, Some(&s.ty));
                    }
                    None => b.written(&s.ty),
                }
            }
            DeclRef::Fn(f) => {
                let f = p.func(f);
                let mut b = self.body(&f.info).with_generics(&f.generics);
                b.params(&f.params);
                b.access(&f.access);
                b.contracts(Part::Pre, &f.pre);
                let given = b.code(&f.body, f.result.as_ref());
                b.post(&f.post, f.result.as_ref(), &given);
                self.inferred(d, f.result.as_ref(), given);
                for (i, row) in f.cases.iter().enumerate() {
                    // A row is a call from outside: each says for itself what the type parameters stand for.
                    let own = self.body(&f.info).part(Part::Case(i), |b| b.type_args_of_row(d, &f.generics, row.span));
                    let result = self.result(d, f.result.as_ref(), &own);
                    self.body(&f.info).case(i, row, &f.params, &own, &result);
                    if let DeclRef::Fn(id) = d
                        && !own.is_empty()
                    {
                        self.typed.rows.insert((id, i), own);
                    }
                }
            }
            DeclRef::Rule(r) => {
                let r = p.rule(r);
                let mut b = self.body(&r.info).with_generics(&r.generics);
                b.params(&r.params);
                for timer in r.triggers.iter().filter_map(Trigger::timer) {
                    // The first is the time after which it is due.
                    for (x, a) in p.func(timer.next).params.iter().skip(1).zip(&timer.args) {
                        b.check(a, &erase(p, &x.ty, &[]), Why::Written);
                    }
                }
                b.access(&r.access);
                b.part(Part::Key, |b| {
                    r.idempotent.iter().for_each(|key| {
                        b.synth(key);
                    });
                });
                r.entry_moves.iter().for_each(|m| {
                    b.place(&m.place);
                });
                b.contracts(Part::Pre, &r.pre);
                b.guards(&r.guards);
                r.entries.iter().for_each(|e| b.entry(&e.place));
                let given = b.code(&r.body, r.result.as_ref());
                b.post(&r.post, r.result.as_ref(), &given);
                self.inferred(d, r.result.as_ref(), given);
            }
            DeclRef::Test(t) => {
                let t = p.test(t);
                let mut b = self.body(&t.info).undisturbed();
                t.given.iter().enumerate().for_each(|(i, g)| b.part(Part::Given(i), |b| b.given(g)));
                b.params(&t.params);
                let goal = t.result.as_ref().map(|r| {
                    b.written(r);
                    erase(p, r, &[])
                });
                let given =
                    b.part(Part::Body, |b| b.value_block(&t.body, goal.as_ref().map(|want| (want, Why::Result))));
                self.inferred(d, t.result.as_ref(), given);
                let result = self.result(d, t.result.as_ref(), &[]);
                for (i, row) in t.cases.iter().enumerate() {
                    self.body(&t.info).undisturbed().case(i, row, &t.params, &[], &result);
                }
            }
            DeclRef::Law(l) => self.law(l),
            DeclRef::Event(e) => self.event(p.event(e)),
            // Nothing but notes; and words, which `declarations` types with those of libraries.
            DeclRef::App(_) | DeclRef::Handler(_) | DeclRef::Pretend(_) | DeclRef::Note(_) | DeclRef::Kind(_) => {}
            DeclRef::Flow(f) => self.flow(p.flow(f)),
            // `ir` refuses it: it gives no program that has one.
            DeclRef::Device(_) => {
                let info = p.info(d);
                self.body(info).unsupported(info.name_span, format!("kind `{}`", p.kind_of(d)));
            }
        }
    }

    /// `d` gives a `given`. Whoever used it before it was typed was told an unknown, which this solves.
    fn inferred(&mut self, d: DeclRef, written: Option<&Ty>, given: Type) {
        if written.is_none() {
            let given = if given == Type::Never { Type::Unit } else { self.solver.settle(given) };
            let used = self.result(d, None, &[]);
            if !self.solver.unify(&used, &given) {
                let info = self.p.info(d);
                let mut b = self.body(info);
                let d =
                    b.not_of(info.name_span, &used, &given, Why::Result).with_note("it calls itself: write its result");
                b.wrong(d);
            }
        }
    }

    /// An event, and each parameter of its listeners that it fills.
    fn event(&mut self, e: &'p EventDecl) {
        let p = self.p;
        self.body(&e.info).params(&e.params);
        for l in &e.listeners {
            let rule = p.rule(l.rule);
            for (x, from) in rule.params.iter().zip(&l.args) {
                let Some(from) = from.and_then(|i| e.params.get(i as usize)) else { continue };
                let (want, given) = (erase(p, &x.ty, &[]), erase(p, &from.ty, &[]));
                if !self.solver.unify(&want, &given) {
                    let mut b = self.body(&rule.info);
                    let d = b.not_of(x.span, &want, &given, Why::Told { name: &x.name, by: &e.info.name });
                    b.wrong(d);
                }
            }
        }
    }

    /// The subjects of a flow's edges: each is asked about the caller of its rule, and may be about the record as it is.
    fn flow(&mut self, f: &'p FlowDecl) {
        let p = self.p;
        for (i, edge) in f.edges.iter().enumerate() {
            let (Some(by), Some(via)) = (edge.by, edge.via) else { continue };
            let subject = p.func(by.f);
            let caller = p.rule(via).params.iter().find(|x| x.name == "by").map(|x| erase(p, &x.ty, &[]));
            let told = caller.into_iter().chain(by.takes_row.then(|| Type::Named(f.record, Vec::new())));
            let asked = subject.params.iter().zip(told).map(|(x, given)| {
                (erase(p, &x.ty, &[]), given, Why::Argument { name: &x.name, of: &subject.info.name })
            });
            let answer = self.result(DeclRef::Fn(by.f), subject.result.as_ref(), &[]);
            let answer = (Type::Bool, answer, Why::Truth("who may make a move"));
            for (want, given, why) in asked.chain([answer]).collect::<Vec<_>>() {
                if !self.solver.unify(&want, &given) {
                    self.body(&f.info).part(Part::Edge(i), |b| {
                        let d = b.not_of(edge.span, &want, &given, why);
                        b.wrong(d);
                    });
                }
            }
        }
    }

    /// Whoever calls is asked about the rows that the call reaches: they are of the type that those rows ask about.
    fn callers(&mut self) {
        let p = self.p;
        let guarded = (0..).map(StateId).zip(&p.states).filter(|(_, s)| !s.access.is_empty());
        let asks: BTreeMap<StateId, Type> = guarded.filter_map(|(id, s)| Some((id, self.rows(s)?))).collect();
        if asks.is_empty() {
            return;
        }
        for d in p.own() {
            let params = match d {
                DeclRef::Rule(r) => &p.rule(r).params,
                DeclRef::Fn(f) if !p.func(f).access.is_empty() => &p.func(f).params,
                _ => continue,
            };
            let Some(by) = params.iter().find(|x| x.name == "by") else { continue };
            for s in p.rows_asked(d) {
                let Some(want) = asks.get(&s) else { continue };
                let given = erase(p, &by.ty, &[]);
                if !self.solver.unify(want, &given) {
                    let mut b = self.body(p.info(d));
                    let d = b.not_of(by.span, want, &given, Why::Caller(&p.state(s).info.name));
                    b.wrong(d);
                }
            }
        }
    }

    /// Who may do what with a row of `s`: every subject is asked about a caller of one type, which this gives.
    fn rows(&mut self, s: &'p StateDecl) -> Option<Type> {
        let p = self.p;
        let row = p.row_of(&s.ty)?;
        let caller = self.solver.fresh();
        for (i, grant) in s.access.iter().enumerate() {
            let mut told = Vec::new();
            match grant.who {
                Who::Field(n) => {
                    let Some(ty) = p.field_of_row(&row, n) else { continue };
                    told.push((caller.clone(), erase(p, &ty, &[]), Why::Caller(&s.info.name)));
                }
                Who::Subject(by) => {
                    let subject = p.func(by.f);
                    let given = [caller.clone(), erase(p, &row, &[])];
                    let asked = subject.params.iter().zip(given);
                    told.extend(asked.map(|(x, given)| {
                        (erase(p, &x.ty, &[]), given, Why::Argument { name: &x.name, of: &subject.info.name })
                    }));
                    let answer = self.result(DeclRef::Fn(by.f), subject.result.as_ref(), &[]);
                    told.push((Type::Bool, answer, Why::Truth("who may do something with a row")));
                }
            }
            for (want, given, why) in told {
                if !self.solver.unify(&want, &given) {
                    self.body(&s.info).part(Part::Access(i), |b| {
                        let d = b.not_of(grant.span, &want, &given, why);
                        b.wrong(d);
                    });
                }
            }
        }
        Some(caller)
    }

    fn law(&mut self, l: LawId) {
        let l = self.p.law(l);
        let mut b = self.body(&l.info).undisturbed();
        l.given.iter().enumerate().for_each(|(i, g)| b.part(Part::Given(i), |b| b.given(g)));
        b.params(&l.params);
        b.part(Part::Body, |b| b.check(&l.body, &Type::Bool, Why::Truth("a law")));
    }

    /// The declaration of a note: the types of its parameters, and their defaults.
    fn note(&mut self, sig: &'p NoteSig) {
        let mut b = self.body(&sig.info);
        sig.params.iter().filter_map(|x| x.ty.declared()).for_each(|t| b.written(t));
        sig.typed_defaults().into_iter().for_each(|arg| b.noted(&sig.info.name, arg));
    }

    /// The arguments of the notes on `d`.
    fn notes(&mut self, d: DeclRef) {
        let p = self.p;
        let on = p.note_uses(d).into_iter().map(|word| (word, false));
        for (word, read) in on.chain(p.notes_read(d).iter().map(|word| (word, true))) {
            let sig = p.note(word.note);
            let given: Vec<ExprId> = word.typed_given(sig).iter().map(|arg| arg.expr.id).collect();
            // What a kind reads and is no constant means what it says in the part where the kind puts it.
            for arg in word.typed(sig).into_iter().filter(|arg| arg.constant || !read) {
                let said = self.errors.len();
                let mut b = self.body(p.info(d));
                // A constant has a value where it is written, so it sees no parameter.
                if !arg.constant {
                    params_of(p, d).iter().for_each(|x| b.bind(&x.name, erase(p, &x.ty, &[])));
                }
                b.noted(&word.name, arg);
                // A default is an expression of each use. What is wrong with it is said where it is declared.
                if !given.contains(&arg.expr.id) {
                    self.errors.truncate(said);
                }
            }
        }
    }

    fn handler(&mut self, h: HandlerId) {
        let h = self.p.handler(h);
        for op in &h.ops {
            let mut b = self.body(&h.info);
            b.params(op.params.as_deref().unwrap_or_default());
            op.result.iter().for_each(|t| b.written(t));
        }
    }

    fn pretend(&mut self, h: PretendId) {
        let p = self.p;
        let h = p.pretend(h);
        let mut b = self.body(&h.info);
        b.params(&h.config);
        b.params(&h.state);
        for (op, arm) in p.handler(h.handler).ops.iter().zip(&h.arms) {
            let Some(arm) = arm else { continue };
            b.scope(|b| {
                for (name, x) in arm.params.iter().zip(op.params.iter().flatten()) {
                    b.bind(name, erase(p, &x.ty, &[]));
                }
                match (&op.result, op.kind) {
                    (Some(t), _) => {
                        b.check(&arm.body, &erase(p, t, &[]), Why::Result);
                    }
                    // What it does; it gives nothing back.
                    (None, OpKind::Rule | OpKind::Fn | OpKind::Task | OpKind::Test) => {
                        b.synth(&arm.body);
                    }
                }
            });
        }
    }
}

fn params_of(p: &Program, d: DeclRef) -> &[Param] {
    match d {
        DeclRef::Fn(f) => &p.func(f).params,
        DeclRef::Rule(r) => &p.rule(r).params,
        DeclRef::Test(t) => &p.test(t).params,
        DeclRef::Law(l) => &p.law(l).params,
        DeclRef::Event(e) => &p.event(e).params,
        DeclRef::Type(_)
        | DeclRef::Const(_)
        | DeclRef::State(_)
        | DeclRef::App(_)
        | DeclRef::Flow(_)
        | DeclRef::Handler(_)
        | DeclRef::Pretend(_)
        | DeclRef::Note(_)
        | DeclRef::Kind(_)
        | DeclRef::Device(_) => &[],
    }
}

impl<'p> Body<'_, 'p> {
    /// An argument of the note `of`.
    fn noted(&mut self, of: &'p str, arg: TypedArg<'p>) {
        match arg.ty {
            Some(t) => {
                let want = erase(self.p, t, &[]);
                self.check(arg.expr, &want, Why::Noted { name: &arg.param.name, of });
            }
            None => {
                self.synth(arg.expr);
            }
        }
    }

    /// A type the declaration writes: each claim in it is a `Bool` about `self`, each key in it can be one.
    pub(super) fn written(&mut self, t: &'p Ty) {
        self.keys_in(t);
        self.instances_in(t);
        let mut claims = Vec::new();
        claims_in(t, &mut claims);
        claims.into_iter().for_each(|c| self.claimed(c));
    }

    /// A claim is a `Bool` about `self`.
    pub(super) fn claimed(&mut self, c: ClaimId) {
        let claim = self.p.claim(c);
        let locals = std::mem::take(&mut self.locals);
        self.bind("self", erase(self.p, &claim.self_ty, &[]));
        self.check(&claim.expr, &Type::Bool, Why::Truth("a claim"));
        self.locals = locals;
    }

    fn keys_in(&mut self, t: &'p Ty) {
        if let Ty::Map(key, _) | Ty::Set(key) = t {
            self.keyed(&erase(self.p, key, &[]), self.decl.name_span);
        }
        t.inside().into_iter().for_each(|t| self.keys_in(t));
    }

    /// An expression with the type written on it, if there is one: gives the type it has.
    fn value(&mut self, e: &'p Expr, written: Option<&'p Ty>) -> Type {
        match written {
            Some(t) => {
                self.written(t);
                let want = erase(self.p, t, &[]);
                self.check(e, &want, Why::Written);
                want
            }
            None => self.synth(e),
        }
    }

    fn type_(&mut self, t: TypeId) {
        match &self.p.ty(t).def {
            TypeDef::Alias(t) => self.written(t),
            TypeDef::Record(fields) => self.fields(fields),
            TypeDef::Sum(variants) => variants.iter().for_each(|v| self.fields(&v.fields)),
            TypeDef::Rules(_) => {}
        }
    }

    fn fields(&mut self, fields: &'p [Field]) {
        for f in fields {
            self.part(Part::Param(&f.name), |b| {
                b.written(&f.ty);
                if let Some(d) = &f.default {
                    b.check(d, &erase(b.p, &f.ty, &[]), Why::Written);
                }
            });
        }
    }

    /// The parameters are locals from here on, each for the defaults behind it.
    fn params(&mut self, params: &'p [Param]) {
        for x in params {
            let t = erase(self.p, &x.ty, &[]);
            self.part(Part::Param(&x.name), |b| {
                b.written(&x.ty);
                if let Some(d) = &x.default {
                    b.check(d, &t, Why::Written);
                }
            });
            self.bind_written(&x.name, t, &x.ty);
        }
    }

    /// What a clause binds is gone behind it.
    fn access(&mut self, clauses: &'p [Guard]) {
        for (i, g) in clauses.iter().enumerate() {
            self.part(Part::Access(i), |b| {
                b.scope(|b| b.check(&g.cond, &Type::Bool, Why::Truth("the condition of an `@access`")));
                b.failure(&g.error);
            });
        }
    }

    fn guards(&mut self, guards: &'p [Guard]) {
        for (i, g) in guards.iter().enumerate() {
            self.part(Part::Guard(i), |b| {
                b.check(&g.cond, &Type::Bool, Why::Truth("the condition of a guard"));
                b.failure(&g.error);
            });
        }
    }

    /// What a condition binds is gone behind it.
    fn contracts(&mut self, part: fn(usize) -> Part<'p>, all: &'p [Contract]) {
        for (i, c) in all.iter().enumerate() {
            self.part(part(i), |b| {
                b.scope(|b| b.check(&c.cond, &Type::Bool, Why::Truth("the condition of a contract")));
            });
        }
    }

    /// The conditions of a `@post`, which know the `result`: what is written, or what the body gives.
    fn post(&mut self, post: &'p [Contract], written: Option<&'p Ty>, given: &Type) {
        let result = written.map_or_else(|| given.clone(), |t| erase(self.p, t, &[]));
        self.scope(|b| {
            b.bind("result", result);
            b.contracts(Part::Post, post);
        });
    }

    /// What the body gives: the written result when there is one.
    fn code(&mut self, body: &'p Code, written: Option<&'p Ty>) -> Type {
        let want = written.map(|t| {
            self.written(t);
            erase(self.p, t, &[])
        });
        match body {
            Code::Define(e) | Code::Machine(e) => self.part(Part::Body, |b| {
                let given = b.expr(e, want.as_ref().map(|t| (t, Why::Result)));
                written.into_iter().for_each(|t| b.fits(e, t));
                if want.is_none() && b.decl.is_pub { b.gives_nothing(e, given) } else { given }
            }),
            // A backend, or whoever derives it, answers for the result.
            Code::Declared | Code::Foreign(_) => want.unwrap_or(Type::Unit),
            Code::Native(_) => self.unsupported(self.decl.span, "a body the toolchain performs"),
        }
    }

    /// What a `pub` declaration gives, its signature says: without `->`, nothing.
    fn gives_nothing(&mut self, body: &Expr, given: Type) -> Type {
        let given = self.known(&given);
        if matches!(given, Type::Unit | Type::Never | Type::Error) {
            return given;
        }
        let name = self.decl.name_span;
        let head = self.p.snippet(Span { hi: body.span.lo, ..name });
        let mut d = self.not_of(name, &Type::Unit, &given, Why::Unwritten);
        // `f(n: Int) = n`: the result stands between the parameters and the `=`.
        if let Some(head) = head.trim_end().strip_suffix('=') {
            let at = name.lo + u32::try_from(head.trim_end().len()).unwrap_or(0);
            d = d.with_edit(Span { lo: at, hi: at, ..name }, format!(" -> {}", self.text(&given)));
        }
        self.wrong(d)
    }

    /// Row `i` of a table: a call with the type arguments `own` that gives a `result`.
    fn case(&mut self, i: usize, row: &'p Case, params: &'p [Param], own: &[TypeArg], result: &Type) {
        let name = &self.decl.name;
        self.part(Part::Case(i), |b| {
            for (arg, x) in row.args.iter().zip(params) {
                if let Some(arg) = arg {
                    b.check(arg, &erase(b.p, &x.ty, own), Why::Argument { name: &x.name, of: name });
                }
            }
            b.expected(&row.expect, result);
        });
    }

    fn given(&mut self, g: &'p Given) {
        match g {
            Given::Place { place, value, .. } => {
                let t = self.place(place);
                self.check(value, &t, Why::Place);
            }
            Given::Test { .. } => {}
            Given::Do { call, .. } => drop(self.synth(call)),
            Given::Install { pretend, args, span } => self.install(self.p.pretend(*pretend), args, *span),
        }
    }
}

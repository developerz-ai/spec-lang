//! `@alloc(none)`: a call takes no memory that is not there when it begins (`docs/idea/05-effects-and-trust.md`,
//! "Absence is a fact"). So a body that says it makes, grows or copies nothing whose size nobody knows before, a text, a
//! list, a set, a map, and calls nothing that does. What nobody here can look into, a foreign body, a function that is
//! handed in, an operation of a handler, is refused too: it says so itself, or it is not called.
//!
//! This is the meaning of the body, not a measurement: what a backend adds is for the backend to keep. What `@pre` and
//! `@post` ask is asked beside the call, and is no part of it.

use crate::effects::Effects;
use spec_lang_diag::Diag;
use spec_lang_ir::visit::{in_expect, inside};
use spec_lang_ir::*;
use spec_lang_syntax::Span;
use spec_lang_types::{Member, Type, TypeArg, Typed, erase};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// `rules` are the effects of each rule.
pub(crate) fn check_budgets(p: &Program, typed: &Typed, rules: &[Effects]) -> Vec<Diag> {
    let mut out = Vec::new();
    // Of a body that is not here it is stated, and whoever gives the body answers for it.
    let bound: Vec<DeclRef> = p.own().filter(|d| says(p, *d) && body(p, *d).and_then(Body::expr).is_some()).collect();
    if bound.is_empty() {
        return out;
    }
    let shapes = Shapes::of(p);
    let mut bodies = Bodies { p, typed, rules, shapes: &shapes, seen: BTreeMap::new() };
    for d in bound {
        let name = &p.info(d).name;
        let does = bodies.of(d).clone();
        let own = does.takes.iter().map(|(at, what)| {
            Diag::error("E-BUDGET", *at, format!("`{name}` says that it allocates nothing, and {what}"))
        });
        out.extend(own.map(|e| e.with_decl(p.qualified(p.info(d)))));
        let mut told = BTreeSet::new();
        for (callee, at) in &does.calls {
            let Some(path) = bodies.path(*callee).filter(|_| told.insert(*callee)) else { continue };
            let called = &p.info(*callee).name;
            let what = format!("`{name}` says that it allocates nothing, and `{called}` does");
            let e = Diag::error("E-BUDGET", *at, what).with_note(path);
            out.push(e.with_decl(p.qualified(p.info(d))));
        }
    }
    out
}

/// Whether `d` says `@alloc(none)`.
fn says(p: &Program, d: DeclRef) -> bool {
    match d {
        DeclRef::Fn(f) => p.func(f).budget.no_alloc.is_some(),
        DeclRef::Rule(r) => p.rule(r).budget.no_alloc.is_some(),
        _ => false,
    }
}

fn body(p: &Program, d: DeclRef) -> Option<&Body> {
    match d {
        DeclRef::Fn(f) => Some(&p.func(f).body),
        DeclRef::Rule(r) => Some(&p.rule(r).body),
        _ => None,
    }
}

/// What a body does with memory.
#[derive(Clone, Default)]
struct Does {
    /// Each place where it takes some, and how: "`+` makes a Text".
    takes: Vec<(Span, String)>,
    calls: Vec<(DeclRef, Span)>,
}

struct Bodies<'p> {
    p: &'p Program,
    typed: &'p Typed,
    rules: &'p [Effects],
    shapes: &'p Shapes,
    seen: BTreeMap<DeclRef, Does>,
}

impl Bodies<'_> {
    fn of(&mut self, d: DeclRef) -> &Does {
        let (p, typed, rules, shapes) = (self.p, self.typed, self.rules, self.shapes);
        self.seen.entry(d).or_insert_with(|| {
            let mut walk = Walk { p, typed, rules, shapes, d, vars: BTreeMap::new(), does: Does::default() };
            walk.decl(d);
            walk.does
        })
    }

    /// How a call of `d` comes to take memory, by the fewest calls; `None` when it does not. One that says so itself is
    /// looked at where it stands.
    fn path(&mut self, d: DeclRef) -> Option<String> {
        let p = self.p;
        let mut came: BTreeMap<DeclRef, Option<DeclRef>> = BTreeMap::from([(d, None)]);
        let mut todo = VecDeque::from([d]);
        while let Some(d) = todo.pop_front() {
            if says(p, d) {
                continue;
            }
            let does = self.of(d);
            if let Some((at, what)) = does.takes.first() {
                let mut names = vec![format!("`{}`", p.info(d).name)];
                let mut at_first = d;
                while let Some(Some(from)) = came.get(&at_first) {
                    names.push(format!("`{}`", p.info(*from).name));
                    at_first = *from;
                }
                names.reverse();
                let where_ = if p.is_core(p.info(d)) { String::new() } else { format!(" ({})", p.location(*at)) };
                return Some(format!("{}: {what}{where_}", names.join(" calls ")));
            }
            for (callee, _) in does.calls.clone() {
                came.entry(callee).or_insert_with(|| {
                    todo.push_back(callee);
                    Some(d)
                });
            }
        }
        None
    }
}

/// What the place `e` is a part of.
fn root(e: &Expr) -> &Expr {
    match &e.kind {
        ExprKind::Index { recv, .. } | ExprKind::Prop { recv, .. } => root(recv),
        _ => e,
    }
}

/// What becomes of a value.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Is {
    /// Looked at, and left where it is.
    Read,
    /// Looked at for as long as this body goes on, or the rule that it calls: a copy where that writes what it is in.
    Held(DeclRef),
    /// Kept: in a `var`, a state, another value, the result.
    Kept,
}

struct Walk<'p> {
    p: &'p Program,
    typed: &'p Typed,
    rules: &'p [Effects],
    shapes: &'p Shapes,
    /// Whose body it is.
    d: DeclRef,
    /// The types of the locals, for what is written through one, and whether one can be.
    vars: BTreeMap<Name, (Type, bool)>,
    does: Does,
}

impl<'p> Walk<'p> {
    fn decl(&mut self, d: DeclRef) {
        let p = self.p;
        let (info, params, guards, body, result) = match d {
            DeclRef::Fn(f) => {
                let f = p.func(f);
                (&f.info, &f.params, [&f.access[..], &[]], &f.body, &f.result)
            }
            DeclRef::Rule(r) => {
                let r = p.rule(r);
                (&r.info, &r.params, [&r.access[..], &r.guards[..]], &r.body, &r.result)
            }
            _ => return,
        };
        for x in params {
            self.vars.insert(x.name, (erase(p, &x.ty, &[]), x.mode == Mode::Mut));
            x.default.iter().for_each(|e| self.expr(e, Is::Kept));
        }
        for g in guards.into_iter().flatten() {
            self.expr(&g.cond, Is::Read);
            g.error.args.iter().flatten().for_each(|e| self.expr(e, Is::Kept));
        }
        match body {
            Body::Define(e) | Body::Machine(e) => self.expr(e, Is::Kept),
            Body::Foreign(_) => {
                self.takes(info.name_span, "its body is `foreign`, which nobody here can look into".into())
            }
            Body::Declared => self.takes(info.name_span, "its body is not written here".into()),
            // The toolchain performs it: what it gives tells what it takes.
            Body::Native(_) => {
                if let Some(what) = result.as_ref().and_then(|t| self.sizeless(&erase(p, t, &[]))) {
                    self.takes(info.name_span, format!("it makes {what}"));
                }
            }
        }
    }

    fn takes(&mut self, at: Span, how: String) {
        self.does.takes.push((at, how));
    }

    /// `a Text` for a type whose values are of any size, or hold one that is.
    fn sizeless(&self, t: &Type) -> Option<String> {
        self.sizeless_in(t, &mut BTreeSet::new())
    }

    fn sizeless_in(&self, t: &Type, met: &mut BTreeSet<TypeId>) -> Option<String> {
        let p = self.p;
        match t {
            Type::Text => Some("a Text".into()),
            Type::Bytes => Some("Bytes".into()),
            Type::List(_) => Some("a List".into()),
            Type::Set(_) => Some("a Set".into()),
            Type::Map(..) => Some("a Map".into()),
            Type::Data | Type::Url | Type::Regex | Type::Token => Some("a text".into()),
            Type::Func(..) => Some("a function".into()),
            Type::Param(_) => Some("a value of any type".into()),
            Type::Named(id, args) => {
                let decl = p.ty(*id);
                if self.shapes.nests(*id) {
                    return Some(format!("a `{}`, which holds others of its kind", decl.info.name));
                }
                if !met.insert(*id) {
                    return None;
                }
                let fields: Vec<&Ty> = match &decl.def {
                    TypeDef::Record(fields) => fields.iter().map(|f| &f.ty).collect(),
                    TypeDef::Sum(variants) => variants.iter().flat_map(|v| &v.fields).map(|f| &f.ty).collect(),
                    // Erased: a name stands for a record or a sum here.
                    TypeDef::Alias(_) | TypeDef::Rules(_) => Vec::new(),
                };
                let inside = fields.into_iter().find_map(|t| self.sizeless_in(&erase(p, t, args), met));
                inside.map(|what| format!("a `{}`, which holds {what}", decl.info.name))
            }
            // What a run is told by, and no value of a program.
            Type::Failure
            | Type::Result(_)
            | Type::Event(_)
            | Type::Reply(_)
            | Type::Step(_)
            | Type::Trace(_)
            | Type::World(_) => Some("what a run has done".into()),
            Type::Option(_)
            | Type::Tuple(_)
            | Type::Group(_)
            | Type::RangeOf(_)
            | Type::Atomic(_)
            | Type::Array(..)
            | Type::Unit
            | Type::Bool
            | Type::Time
            | Type::Date
            | Type::Int(_)
            | Type::Word(_)
            | Type::Decimal(..)
            | Type::Float(_)
            | Type::Never
            | Type::Var(_)
            | Type::Error => t.inside().into_iter().find_map(|t| self.sizeless_in(t, met)),
            // An id is a number, whatever it is of, and so is how many items an array has.
            Type::Id(_) | Type::Brand(_) | Type::Size(_) => None,
        }
    }

    /// What `e` gives, when that is of any size.
    fn gives(&self, e: &Expr) -> Option<String> {
        self.sizeless(self.typed.ty(e)?)
    }

    fn all(&mut self, es: impl IntoIterator<Item = &'p Expr>, is: Is) {
        es.into_iter().for_each(|e| self.expr(e, is));
    }

    fn expr(&mut self, e: &'p Expr, is: Is) {
        let at = e.span;
        match &e.kind {
            // A part of something that is there: kept, it is a second one.
            ExprKind::Local(_) | ExprKind::State(_) | ExprKind::Index { .. } | ExprKind::Prop { .. } => {
                self.parts(e, Is::Read);
                let made = match &e.kind {
                    ExprKind::Prop { name, .. } if matches!(self.typed.member(e), Some(Member::Core(_))) => {
                        self.gives(e).map(|what| format!("`{name}` makes {what}"))
                    }
                    _ if self.is_copied(e, is) => self.gives(e).map(|what| format!("this copies {what}")),
                    _ => None,
                };
                made.into_iter().for_each(|how| self.takes(at, how));
            }
            ExprKind::Interp(parts) => {
                if parts.iter().any(|x| matches!(x, InterpPart::Expr(_))) {
                    self.takes(at, "a text with something in braces is a new one".into());
                }
                self.parts(e, Is::Read);
            }
            ExprKind::Call { callee, args, .. } => self.call(e, *callee, args),
            ExprKind::CallValue { callee, args } => {
                self.takes(at, "nothing tells what a function does that is handed in".into());
                self.expr(callee, Is::Read);
                self.all(args, Is::Read);
            }
            ExprKind::Method { recv, name, args } => {
                self.expr(recv, Is::Read);
                for a in args {
                    match &a.value.kind {
                        ExprKind::Lambda(id) => self.lambda(*id),
                        _ => self.expr(&a.value, Is::Read),
                    }
                }
                if let Some(what) = self.gives(e) {
                    self.takes(at, format!("`{name}` makes {what}"));
                }
            }
            ExprKind::With { recv, fields } => {
                self.expr(recv, Is::Kept);
                self.all(fields.iter().map(|(_, x)| x), Is::Kept);
            }
            ExprKind::EffectRead(effect) => self.operation(e, *effect),
            ExprKind::TryCall(x) => {
                self.takes(at, "`try_call` keeps what a failure says".into());
                self.expr(x, Is::Read);
            }
            ExprKind::Lambda(_) => self.takes(at, "a function that is kept holds what is around it".into()),
            ExprKind::Binary(_, l, r) => {
                self.all([&**l, &**r], Is::Read);
                if let Some(what) = self.gives(e) {
                    self.takes(at, format!("this makes {what}"));
                }
            }
            ExprKind::Tuple(xs) => self.all(xs, Is::Kept),
            ExprKind::ArrayFill(x) => self.expr(x, Is::Kept),
            ExprKind::List(xs) | ExprKind::SetOf(xs) => {
                self.all(xs, Is::Kept);
                if !xs.is_empty()
                    && let Some(what) = self.gives(e)
                {
                    self.takes(at, format!("this makes {what}"));
                }
            }
            ExprKind::MapOf(entries) => {
                self.all(entries.iter().flat_map(|(k, v)| [k, v]), Is::Kept);
                if !entries.is_empty() {
                    self.takes(at, "this makes a Map".into());
                }
            }
            ExprKind::If { cond, then, els } => {
                self.expr(cond, Is::Read);
                self.all([&**then, &**els], is);
            }
            ExprKind::Else { value, fallback, .. } => self.all([&**value, &**fallback], is),
            ExprKind::Match { scrutinee, arms } => {
                self.expr(scrutinee, Is::Held(self.d));
                self.all(arms.iter().map(|a| &a.value), is);
            }
            ExprKind::Block(b) => self.block(b),
            ExprKind::Fail(f) => self.all(f.args.iter().flatten(), Is::Kept),
            ExprKind::Emit { .. } => self.queued(e, "an event waits in a queue until its rules have run"),
            ExprKind::Start { .. } => self.queued(e, "a task that is started waits in a queue"),
            ExprKind::All { .. } | ExprKind::Race { .. } => self.queued(e, "each branch keeps where it stands"),
            _ => self.parts(e, Is::Read),
        }
    }

    /// Whether what stands at the place `e` has to be there a second time.
    fn is_copied(&self, e: &Expr, is: Is) -> bool {
        let by = match is {
            Is::Read => return false,
            Is::Kept => return true,
            Is::Held(by) => by,
        };
        match &root(e).kind {
            ExprKind::State(s) => matches!(by, DeclRef::Rule(r) if self.rules[r.index()].writes.contains(s)),
            // A rule that is called sees no local but what it is lent, and that is lent to it alone.
            ExprKind::Local(name) => by == self.d && self.vars.get(name).is_some_and(|(_, changes)| *changes),
            _ => false,
        }
    }

    fn parts(&mut self, e: &'p Expr, is: Is) {
        inside(self.p, e, &mut |x| self.expr(x, is));
    }

    fn queued(&mut self, e: &'p Expr, why: &str) {
        self.takes(e.span, why.into());
        self.parts(e, Is::Kept);
    }

    /// The body of a function that a member of core runs at once: it stands where it is called.
    fn lambda(&mut self, id: LambdaId) {
        match &self.p.lambda(id).body {
            LambdaBody::Expr(e) => self.expr(e, Is::Read),
            LambdaBody::Block(b) => self.block(b),
        }
    }

    fn call(&mut self, e: &'p Expr, callee: Callee, args: &'p Args) {
        let given = || args.iter().flatten();
        match callee {
            Callee::Fn(f) => {
                self.does.calls.push((DeclRef::Fn(f), e.span));
                self.all(given(), Is::Read);
            }
            Callee::Rule(r) => {
                self.does.calls.push((DeclRef::Rule(r), e.span));
                self.all(given(), Is::Held(DeclRef::Rule(r)));
            }
            Callee::Effect(effect) => {
                self.operation(e, effect);
            }
            Callee::Record(t) | Callee::Variant(t, _) => {
                self.all(given(), Is::Kept);
                let holds = |x: &Expr| self.typed.ty(x).is_some_and(|x| self.reaches(x, t));
                if self.shapes.is_recursive(t) && given().any(holds) {
                    let what = format!("a `{0}` is made that holds another `{0}`", self.p.ty(t).info.name);
                    self.takes(e.span, what);
                }
            }
            Callee::Id | Callee::Token | Callee::Word(_) | Callee::OnType(..) => self.all(given(), Is::Read),
        }
    }

    /// Whether a value of type `x` holds one of the type `t`: an id only says which.
    fn reaches(&self, x: &Type, t: TypeId) -> bool {
        match x {
            Type::Id(_) => false,
            Type::Named(id, _) if *id == t || self.shapes.nests(*id) => true,
            _ => x.inside().into_iter().any(|x| self.reaches(x, t)),
        }
    }

    /// The clock is read into a number; what any other operation does, its handler alone knows.
    fn operation(&mut self, e: &'p Expr, effect: Effect) {
        self.parts(e, Is::Read);
        let handler = self.p.handler(effect.handler);
        let op = handler.ops.get(effect.op as usize);
        if op.is_some_and(|op| op.native == Some(EngineOp::ClockNow)) {
            return;
        }
        let name = op.map_or("", |op| &op.name);
        self.takes(e.span, format!("nothing tells what `{}.{name}` does", handler.info.name));
    }

    fn block(&mut self, b: &'p Block) {
        b.stmts.iter().for_each(|s| self.stmt(s));
    }

    fn stmt(&mut self, s: &'p Stmt) {
        match &s.kind {
            StmtKind::Let { name, mutable, value, .. } => {
                if let Some(t) = self.typed.ty(value) {
                    self.vars.insert(*name, (t.clone(), *mutable));
                }
                self.expr(value, if *mutable { Is::Kept } else { Is::Held(self.d) });
            }
            StmtKind::Assign { place, value } => {
                self.keys(place);
                self.expr(value, Is::Kept);
                if matches!(place.path.last(), Some(PlaceStep::Index(_)))
                    && matches!(self.holder(place), Some(Type::Map(..)))
                {
                    self.takes(s.span, "a key that is new makes the Map grow".into());
                }
            }
            StmtKind::Mutate { place, op, args } => {
                self.keys(place);
                match op {
                    MutOp::Push | MutOp::Insert => {
                        self.all(args, Is::Kept);
                        let what = self.p.snippet(place.span);
                        self.takes(s.span, format!("`{what}` grows"));
                    }
                    MutOp::Remove => self.all(args, Is::Read),
                }
            }
            StmtKind::MemberCall { place, args, .. } => {
                self.keys(place);
                self.all(args.iter().map(|a| &a.value), Is::Read);
            }
            StmtKind::Expr(e) | StmtKind::Assert(e) => self.expr(e, Is::Read),
            StmtKind::Return(e) => self.all(e, Is::Kept),
            StmtKind::For { iter, body, .. } => {
                self.expr(iter, Is::Held(self.d));
                self.block(body);
            }
            StmtKind::While { cond, body } => {
                self.expr(cond, Is::Read);
                self.block(body);
            }
            StmtKind::If { cond, then, els } => {
                self.expr(cond, Is::Read);
                self.block(then);
                els.iter().for_each(|b| self.block(b));
            }
            StmtKind::Match { scrutinee, arms } => {
                self.expr(scrutinee, Is::Held(self.d));
                arms.iter().for_each(|a| self.block(&a.body));
            }
            StmtKind::Expect { subject, expect } => {
                self.expr(subject, Is::Read);
                in_expect(expect, &mut |x| self.expr(x, Is::Read));
            }
        }
    }

    fn keys(&mut self, place: &'p Place) {
        for step in &place.path {
            if let PlaceStep::Index(key) = step {
                self.expr(key, Is::Read);
            }
        }
    }

    /// The type of what the last step of `place` is a part of.
    fn holder(&self, place: &Place) -> Option<Type> {
        let p = self.p;
        let mut t = match &place.root {
            PlaceRoot::State(s) => erase(p, &p.state(*s).ty, &[]),
            PlaceRoot::Local { name, .. } => self.vars.get(name)?.0.clone(),
            PlaceRoot::Device(_) => return None,
        };
        let (_, before) = place.path.split_last()?;
        for step in before {
            t = match (step, t) {
                (PlaceStep::Field(f), Type::Named(id, args)) => self.field(id, &args, f)?,
                (PlaceStep::Index(_), Type::Map(_, v)) => *v,
                (PlaceStep::Index(_), Type::List(v) | Type::Array(v, _)) => *v,
                _ => return None,
            };
        }
        Some(t)
    }

    fn field(&self, id: TypeId, args: &[TypeArg], name: &Name) -> Option<Type> {
        let TypeDef::Record(fields) = &self.p.ty(id).def else { return None };
        fields.iter().find(|f| f.name == *name).map(|f| erase(self.p, &f.ty, args))
    }
}

//! Who owns a value of `own T` (`docs/idea/30-type-rules.md`, section 7). A rule with an `own` result makes its caller
//! the owner. In a `machine` body every owned value ends exactly once: handed on, given back, or consumed by whatever
//! else reads it; nothing runs at the end of a scope that would release it. Above, it is a value like others that may
//! be handed on once.
//!
//! One walk over each body, in the order it runs. A loop is walked once: what it hands on, a second round has not.

use spec_lang_diag::Diag;
use spec_lang_ir::visit::{in_expect, inside};
use spec_lang_ir::*;
use spec_lang_syntax::Span;
use spec_lang_types::Owned;

pub(crate) fn check_owned(p: &Program) -> (Vec<Diag>, Owned) {
    let (mut out, mut owned) = (Vec::new(), Owned::default());
    let owns = |r: &RuleDecl| r.result_own || r.params.iter().any(|x| x.mode == Mode::Own);
    if !p.rules.iter().any(owns) {
        return (out, owned);
    }
    for d in p.own() {
        let mut walk = Walk {
            p,
            owned: &mut owned,
            out: Vec::new(),
            locals: Vec::new(),
            lambda: None,
            machine: false,
            gives: None,
            over: false,
        };
        match d {
            DeclRef::Rule(r) => walk.rule(p.rule(r)),
            DeclRef::Test(t) => walk.block(&p.test(t).body),
            _ => continue,
        }
        out.extend(walk.out.into_iter().map(|e| e.with_decl(p.qualified(p.info(d)))));
    }
    (out, owned)
}

/// A local that owns, or owned, its value.
#[derive(Clone, Debug)]
struct Local {
    name: Name,
    ty: TypeId,
    /// Where it became the owner.
    at: Span,
    /// Where the value left it.
    gone: Option<Span>,
}

/// What a value is wanted for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum For {
    Reading,
    /// What takes it owns it from then on.
    Owning,
}

struct Walk<'p, 'o> {
    p: &'p Program,
    owned: &'o mut Owned,
    out: Vec<Diag>,
    locals: Vec<Local>,
    /// In a lambda: how many of them stand outside it.
    lambda: Option<usize>,
    machine: bool,
    /// The type of an `own` result.
    gives: Option<TypeId>,
    /// Nothing behind this point runs.
    over: bool,
}

impl<'p> Walk<'p, '_> {
    fn rule(&mut self, r: &'p RuleDecl) {
        let named = |t: &Ty| if let Ty::Named(t, _) = t { Some(*t) } else { None };
        self.gives = r.result.as_ref().filter(|_| r.result_own).and_then(named);
        for x in r.params.iter().filter(|x| x.mode == Mode::Own) {
            let Some(ty) = named(&x.ty) else { continue };
            self.locals.push(Local { name: x.name, ty, at: x.span, gone: None });
        }
        match &r.body {
            Body::Machine(e) => {
                self.machine = true;
                self.expr(e, For::Reading);
                self.leaves(0, "at the end of the body");
            }
            Body::Define(e) => self.expr(e, For::Reading),
            // A backend, or whoever derives it, answers for what it takes.
            Body::Declared | Body::Foreign(_) | Body::Native(_) => {}
        }
    }

    /// The call `e` is, whose result its caller owns: `alloc()`, `alloc() else fail Full`.
    fn makes_owner(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Call { callee: Callee::Rule(r), .. } => self.p.rule(*r).result_own,
            ExprKind::Else { value, fallback, .. } => {
                self.makes_owner(value) && (matches!(fallback.kind, ExprKind::Fail(_)) || self.gives_owned(fallback))
            }
            _ => false,
        }
    }

    /// Whether the value of `e` has an owner who hands it on.
    fn gives_owned(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Local(n) => self.locals.iter().any(|l| l.name == *n),
            _ => self.makes_owner(e),
        }
    }

    fn block(&mut self, b: &'p Block) {
        let from = self.locals.len();
        b.stmts.iter().for_each(|s| self.stmt(s));
        self.leaves(from, "at the end of its block");
        self.locals.truncate(from);
    }

    /// Those bound since `from` end here.
    fn leaves(&mut self, from: usize, when: &str) {
        if !self.machine || self.over {
            return;
        }
        for l in self.locals.iter().skip(from).filter(|l| l.gone.is_none()) {
            let what = format!("`{}` still owns its value {when}, and nobody releases it", l.name);
            self.out.push(Diag::error("E-PLACE-LEAK", l.at, what).with_note(HOW));
        }
    }

    fn stmt(&mut self, s: &'p Stmt) {
        match &s.kind {
            StmtKind::Let { name, mutable, value, .. } => {
                let ty = if self.gives_owned(value) { self.type_of(value) } else { None };
                match ty {
                    Some(_) if *mutable && self.machine => {
                        self.expr(value, For::Owning);
                        let what = format!("`{name}` would own a value, and a `var` may be written over");
                        self.out.push(Diag::error("E-PLACE-LEAK", s.span, what).with_note("bind it with `let`"));
                    }
                    Some(ty) if !*mutable => {
                        self.expr(value, For::Owning);
                        self.locals.push(Local { name: *name, ty, at: s.span, gone: None });
                    }
                    _ => self.expr(value, For::Reading),
                }
            }
            StmtKind::Return(value) => {
                match (value, self.gives) {
                    (Some(e), Some(_)) if self.lambda.is_none() && self.gives_owned(e) => self.expr(e, For::Owning),
                    (Some(e), Some(ty)) if self.lambda.is_none() => {
                        self.expr(e, For::Reading);
                        self.owned.mints.insert(e.id, ty);
                    }
                    (e, _) => e.iter().for_each(|e| self.expr(e, For::Reading)),
                }
                // One in a lambda leaves the lambda.
                if self.lambda.is_none() {
                    self.leaves(0, "where the body returns");
                    self.over = true;
                }
            }
            StmtKind::Match { scrutinee, arms } => {
                self.expr(scrutinee, For::Reading);
                let ways = arms.iter().map(|a| move |it: &mut Self| it.block(&a.body)).collect();
                self.either(ways, s.span);
            }
            StmtKind::If { cond, then, els } => {
                self.expr(cond, For::Reading);
                self.either(
                    vec![Some(then), els.as_ref()]
                        .into_iter()
                        .map(|b| {
                            move |it: &mut Self| {
                                b.into_iter().for_each(|b| it.block(b));
                            }
                        })
                        .collect(),
                    s.span,
                );
            }
            StmtKind::For { iter, body, .. } => {
                self.expr(iter, For::Reading);
                self.round(|it| it.block(body));
            }
            StmtKind::While { cond, body } => self.round(|it| {
                it.expr(cond, For::Reading);
                it.block(body);
            }),
            StmtKind::Expect { subject, expect } => {
                let before = self.locals.clone();
                self.expr(subject, For::Reading);
                if matches!(expect, Expect::Fail(_)) {
                    self.given_back(subject, &before);
                }
                in_expect(expect, &mut |x| self.expr(x, For::Reading));
            }
            StmtKind::Assign { place, value } => {
                self.keys(place);
                self.expr(value, For::Reading);
            }
            StmtKind::Mutate { place, args, .. } => {
                self.keys(place);
                args.iter().for_each(|x| self.expr(x, For::Reading));
            }
            StmtKind::MemberCall { place, args, .. } => {
                self.keys(place);
                args.iter().for_each(|a| self.expr(&a.value, For::Reading));
            }
            StmtKind::Expr(e) | StmtKind::Assert(e) => self.expr(e, For::Reading),
        }
    }

    fn keys(&mut self, place: &'p Place) {
        for step in &place.path {
            if let PlaceStep::Index(key) = step {
                self.expr(key, For::Reading);
            }
        }
    }

    /// The type of the value `e` hands on.
    fn type_of(&self, e: &Expr) -> Option<TypeId> {
        match &e.kind {
            ExprKind::Local(n) => self.locals.iter().find(|l| l.name == *n).map(|l| l.ty),
            ExprKind::Call { callee: Callee::Rule(r), .. } => match self.p.rule(*r).result {
                Some(Ty::Named(t, _)) => Some(t),
                _ => None,
            },
            ExprKind::Else { value, .. } => self.type_of(value),
            _ => None,
        }
    }

    fn expr(&mut self, e: &'p Expr, wanted: For) {
        match &e.kind {
            ExprKind::Local(name) => self.local(e, name, wanted),
            ExprKind::Call { callee, args, .. } => {
                let rule = if let Callee::Rule(r) = callee { Some(self.p.rule(*r)) } else { None };
                for (i, a) in args.iter().enumerate() {
                    let Some(a) = a else { continue };
                    let x = rule.and_then(|r| r.params.get(i)).filter(|x| x.mode == Mode::Own);
                    match x {
                        None => self.expr(a, For::Reading),
                        Some(_) if self.gives_owned(a) => self.expr(a, For::Owning),
                        Some(x) => {
                            self.expr(a, For::Reading);
                            let what = format!("`{}` takes an owned value, and nobody owns this one", x.name);
                            self.out.push(Diag::error("E-TYPE-MISMATCH", a.span, what).with_note(FROM));
                        }
                    }
                }
                if self.machine && wanted == For::Reading && rule.is_some_and(|r| r.result_own) {
                    let what = "the call gives an owned value, and nobody holds it";
                    self.out.push(Diag::error("E-PLACE-LEAK", e.span, what).with_note("bind it: `let x = ..;`"));
                }
            }
            ExprKind::Borrow { place, .. } => {
                self.keys(place);
                if let PlaceRoot::Local { name, .. } = &place.root {
                    self.held(name, place.span);
                }
            }
            ExprKind::Else { value, fallback, .. } => {
                let before = self.locals.clone();
                self.expr(value, wanted);
                let (after, over) = (self.locals.clone(), self.over);
                self.given_back(value, &before);
                self.expr(fallback, wanted);
                self.join(vec![(after, over), (self.locals.clone(), self.over)], fallback.span);
            }
            ExprKind::TryCall(call) => {
                let before = self.locals.clone();
                self.expr(call, For::Reading);
                let after = self.locals.clone();
                self.given_back(call, &before);
                self.join(vec![(after, self.over), (self.locals.clone(), self.over)], e.span);
            }
            ExprKind::Binary(BinOp::And | BinOp::Or | BinOp::Implies, l, r) => {
                self.expr(l, For::Reading);
                self.either(
                    vec![Some(&**r), None]
                        .into_iter()
                        .map(|x| {
                            move |it: &mut Self| {
                                x.into_iter().for_each(|x| it.expr(x, For::Reading));
                            }
                        })
                        .collect(),
                    r.span,
                );
            }
            ExprKind::If { cond, then, els } => {
                self.expr(cond, For::Reading);
                let ways = [then, els].into_iter().map(|x| move |it: &mut Self| it.expr(x, wanted)).collect();
                self.either(ways, e.span);
            }
            ExprKind::Match { scrutinee, arms } => {
                self.expr(scrutinee, For::Reading);
                let ways = arms.iter().map(|a| move |it: &mut Self| it.expr(&a.value, wanted)).collect();
                self.either(ways, e.span);
            }
            ExprKind::Block(b) => self.block(b),
            ExprKind::Lambda(id) => {
                let (lambda, over) = (self.lambda.replace(self.locals.len()), self.over);
                match &self.p.lambda(*id).body {
                    LambdaBody::Expr(x) => self.expr(x, For::Reading),
                    LambdaBody::Block(b) => self.block(b),
                }
                (self.lambda, self.over) = (lambda, over);
            }
            ExprKind::Fail(_) => {
                self.parts(e);
                // The world is as it was before the call: whoever owned a value owns it again.
                self.over = true;
            }
            _ => self.parts(e),
        }
    }

    fn parts(&mut self, e: &'p Expr) {
        inside(self.p, e, &mut |x| self.expr(x, For::Reading));
    }

    /// A use of a local: of one that owns nothing there is nothing to say.
    fn local(&mut self, e: &Expr, name: &str, wanted: For) {
        let Some(i) = self.locals.iter().rposition(|l| l.name == name) else { return };
        if !self.held(name, e.span) {
            return;
        }
        let how = match wanted {
            For::Owning => Take::Move,
            For::Reading if self.machine => Take::Consume(self.locals[i].ty),
            For::Reading => return,
        };
        if self.lambda.is_some_and(|outside| i < outside) {
            let what = format!("a lambda may run twice or never, and `{name}` ends once");
            self.out.push(Diag::error("E-PLACE-CAPTURE", e.span, what).with_note("read what it needs before it"));
        }
        self.owned.takes.insert(e.id, how);
        self.locals[i].gone = Some(e.span);
    }

    /// Whether `name` has its value still, or never owned one.
    fn held(&mut self, name: &str, at: Span) -> bool {
        let Some(l) = self.locals.iter().rev().find(|l| l.name == name) else { return true };
        let Some(gone) = l.gone else { return true };
        if !self.over {
            let what = format!("the value of `{name}` is gone since {}", self.p.location(gone));
            self.out.push(Diag::error("E-PLACE-MOVED", at, what).with_note(HOW));
        }
        false
    }

    /// The call `e` failed: what it was handed by name is its caller's again.
    fn given_back(&mut self, e: &Expr, before: &[Local]) {
        let ExprKind::Call { args, .. } = &e.kind else { return };
        let handed =
            args.iter().flatten().filter_map(|a| if let ExprKind::Local(n) = &a.kind { Some(n) } else { None });
        for name in handed {
            if let (Some(l), Some(was)) =
                (self.locals.iter_mut().rfind(|l| l.name == *name), before.iter().rfind(|l| l.name == *name))
            {
                l.gone = was.gone;
            }
        }
    }

    /// One of `ways` runs.
    fn either<F: FnOnce(&mut Self)>(&mut self, ways: Vec<F>, at: Span) {
        let (before, over) = (self.locals.clone(), self.over);
        let mut ends = Vec::new();
        for way in ways {
            (self.locals, self.over) = (before.clone(), over);
            way(self);
            ends.push((std::mem::take(&mut self.locals), self.over));
        }
        self.join(ends, at);
    }

    /// Goes on from whichever of `ends` was reached. In a `machine` body they agree on what is still owned.
    fn join(&mut self, ends: Vec<(Vec<Local>, bool)>, at: Span) {
        let mut reached = ends.iter().filter(|(_, over)| !over).map(|(locals, _)| locals);
        let Some(first) = reached.next() else {
            if let Some((locals, _)) = ends.into_iter().next() {
                (self.locals, self.over) = (locals, true);
            }
            return;
        };
        let mut locals = first.clone();
        for other in reached {
            for (l, o) in locals.iter_mut().zip(other) {
                if l.gone.is_some() == o.gone.is_some() {
                    continue;
                }
                let gone = l.gone.or(o.gone);
                if self.machine
                    && let Some(gone) = gone
                {
                    let where_ = self.p.location(gone);
                    let what = format!("`{}` ends on one way, at {where_}, and is still owned on another", l.name);
                    self.out.push(Diag::error("E-PLACE-LEAK", at, what).with_note(HOW));
                }
                l.gone = gone;
            }
        }
        (self.locals, self.over) = (locals, false);
    }

    /// The body of a loop: it may run again, or never.
    fn round(&mut self, body: impl FnOnce(&mut Self)) {
        let (before, over) = (self.locals.clone(), self.over);
        body(self);
        if !self.over {
            for (l, was) in self.locals.iter().zip(&before) {
                if let (Some(gone), None) = (l.gone, was.gone) {
                    let what = format!("the next round has no `{}` any more", l.name);
                    self.out.push(Diag::error("E-PLACE-MOVED", gone, what).with_note(HOW));
                }
            }
        } else {
            self.locals = before;
        }
        self.over = over;
    }
}

const HOW: &str = "hand it on to a rule that takes `own`, or return it, once on every way";
const FROM: &str = "a value is owned from the call of a rule that gives `-> own T`: `let x = alloc();`";

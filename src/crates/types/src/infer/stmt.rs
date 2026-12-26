//! Statements, the blocks they stand in, and the places they write.

use super::expr::Goal;
use super::member::{arguments, head};
use super::say::Why;
use super::{Body, Local, Part, Returns};
use crate::ty::{Type, TypeArg, erase};
use spec_lang_diag::Diag;
use spec_lang_ir::{
    Arm, Block, Expect, Expr, ExprKind, MutOp, Place, PlaceRoot, PlaceStep, Stmt, StmtArm, StmtKind, TypeDef,
};
use spec_lang_syntax::Span;

impl<'p> Body<'_, 'p> {
    /// A block that is a value: what its `return`s give.
    #[inline(never)]
    pub(super) fn value_block(&mut self, b: &'p Block, goal: Goal<'_, 'p>) -> Type {
        let (want, why) = match goal {
            Some((want, why)) => (want.clone(), why),
            None => (self.fresh(), Why::Result),
        };
        self.returns.push(Returns { want: want.clone(), why, seen: false });
        let ends = self.block(b);
        let seen = self.returns.pop().is_some_and(|r| r.seen);
        if ends {
            // What a statement does that is told to be wrong nobody knows: it may leave.
            let is_known = !b.stmts.iter().any(|s| matches!(&s.kind, StmtKind::Expr(e) if e.is_wrong()));
            if !self.unify(&want, &Type::Unit) && is_known {
                let close = Span { lo: b.span.hi.saturating_sub(1), ..b.span };
                let d = Diag::error("E-TYPE-MISMATCH", close, "the block can end here without a value")
                    .with_expected(self.text(&want), "()")
                    .with_note("every way through it ends in a `return` or a `fail`");
                // The last value stands there, as in languages where a block gives it.
                return match b.stmts.last().map(|s| &s.kind) {
                    Some(StmtKind::Expr(e)) if self.it.typed.ty(e).is_some_and(|t| self.it.solver.could(t, &want)) => {
                        let start = Span { hi: e.span.lo, ..e.span };
                        self.wrong(d.with_edit(start, "return "))
                    }
                    _ => self.wrong(d),
                };
            }
            return want;
        }
        if seen { want } else { Type::Never }
    }

    /// Whether the end of the block can be reached.
    fn block(&mut self, b: &'p Block) -> bool {
        self.scope(|body| {
            let mut ends = true;
            for (i, s) in b.stmts.iter().enumerate() {
                let reached = ends;
                ends = body.part(Part::Stmt(i), |body| {
                    if !reached {
                        body.wrong(
                            Diag::error("E-MATCH-DEAD", s.span, "this never runs: what stands before it always leaves")
                                .with_note("remove it, or the `return` or `fail` before it"),
                        );
                    }
                    body.stmt(s)
                });
                if !reached {
                    // Said once.
                    return false;
                }
            }
            ends
        })
    }

    /// Whether what stands behind the statement can be reached.
    fn stmt(&mut self, s: &'p Stmt) -> bool {
        match &s.kind {
            StmtKind::Let { name, ty, value, .. } => {
                let t = match ty {
                    Some(ty) => {
                        self.written(ty);
                        let want = erase(self.p, ty, &[]);
                        self.check(value, &want, Why::Written);
                        self.fits(value, ty);
                        want
                    }
                    None => self.synth(value),
                };
                let never = t == Type::Never;
                let t = self.held(t);
                self.locals.push(Local { name, ty: t, written: ty.as_ref(), guessed: ty.is_none() });
                !never
            }
            StmtKind::Assign { place, value } => {
                let want = self.place(place);
                if let Type::Atomic(_) = self.it.solver.shallow(&want)
                    && !self.undisturbed
                {
                    let what = "an atomic place changes in one step, in the order that the change names";
                    let note = format!("`{}.store(.., release);` in a `machine` body", self.p.snippet(place.span));
                    self.wrong(Diag::error("E-PLACE-ASSIGN", s.span, what).with_note(note));
                }
                let given = self.check(value, &want, Why::Place);
                self.fits_at(value, place);
                given != Type::Never
            }
            StmtKind::Mutate { place, op, args } => {
                let t = self.place(place);
                self.mutate(place, &t, *op, args.iter().collect(), s.span);
                true
            }
            StmtKind::MemberCall { place, name, args } => {
                self.member_call(place, name, args, s.span);
                true
            }
            StmtKind::Match { scrutinee, arms } => self.match_stmt(scrutinee, arms),
            StmtKind::Expr(e) => self.alone(e) != Type::Never,
            StmtKind::Return(value) => {
                self.give(value.as_ref(), s.span);
                false
            }
            StmtKind::Assert(e) => {
                self.check(e, &Type::Bool, Why::Truth("an assertion"));
                true
            }
            StmtKind::For { var, iter, body } => {
                let item = self.item_of(iter);
                self.scope(|b| {
                    b.bind(var, item);
                    b.block(body);
                });
                true
            }
            StmtKind::While { cond, body } => {
                self.scope(|b| {
                    b.check(cond, &Type::Bool, Why::Truth("a condition"));
                    b.block(body);
                });
                !matches!(cond.kind, ExprKind::Bool(true))
            }
            StmtKind::If { cond, then, els } => {
                let then = self.scope(|b| {
                    b.check(cond, &Type::Bool, Why::Truth("a condition"));
                    b.part(Part::Then, |b| b.block(then))
                });
                let els = els.as_ref().is_none_or(|els| self.part(Part::Else, |b| b.other_branch(els)));
                then || els
            }
            StmtKind::Expect { subject, expect } => {
                self.step(subject, expect);
                true
            }
        }
    }

    /// `else if` is one statement in a block of its own, which no source writes.
    fn other_branch(&mut self, b: &'p Block) -> bool {
        match b.stmts.as_slice() {
            [s] if s.span == b.span => self.stmt(s),
            _ => self.block(b),
        }
    }

    fn give(&mut self, value: Option<&'p Expr>, span: Span) {
        let Some(r) = self.returns.last_mut() else {
            self.unsupported(span, "a `return` outside a body");
            return;
        };
        r.seen = true;
        let (want, why) = (r.want.clone(), r.why);
        match value {
            Some(e) => {
                self.check(e, &want, why);
            }
            None if self.unify(&want, &Type::Unit) => {}
            None => {
                let d = self.not_of(span, &want, &Type::Unit, why);
                self.wrong(d);
            }
        }
    }

    /// `subject -> value;`, `subject -> fail E;`.
    fn step(&mut self, subject: &'p Expr, expect: &'p Expect) {
        let t = self.synth(subject);
        let t = self.held(t);
        self.expected(expect, &t);
    }

    pub(super) fn expected(&mut self, expect: &'p Expect, given: &Type) {
        match expect {
            Expect::Value(x) => {
                self.check(x, given, Why::Expected);
                self.comparable(given, x.span);
            }
            Expect::Fail(f) => self.failure(f),
        }
    }

    fn match_stmt(&mut self, scrutinee: &'p Expr, arms: &'p [StmtArm]) -> bool {
        let value = self.scrutinee(scrutinee, arms.iter().map(|a| &a.pattern));
        let mut sound = value != Type::Error;
        let mut ends = arms.is_empty();
        for arm in arms {
            ends |= self.part(Part::Arm(arm.of), |b| {
                b.scope(|b| {
                    sound &= b.is_sound(|b| b.pattern(&arm.pattern, &value));
                    b.block(&arm.body)
                })
            });
        }
        if sound {
            self.ask_arms(scrutinee, arms.iter().map(|a| (&a.pattern, a.span)).collect());
        }
        ends
    }

    /// A `match` whose arms are values, as a statement: each arm is one by itself, so they may be of several types.
    /// It is of their type where they have one.
    fn match_alone(&mut self, e: &'p Expr, scrutinee: &'p Expr, arms: &'p [Arm]) -> Type {
        let value = self.scrutinee(scrutinee, arms.iter().map(|a| &a.pattern));
        let mut sound = value != Type::Error;
        let mut all = Type::Never;
        for arm in arms {
            let t = self.part(Part::Arm(arm.of), |b| {
                b.scope(|b| {
                    sound &= b.is_sound(|b| b.pattern(&arm.pattern, &value));
                    b.alone(&arm.value)
                })
            });
            all = match (all, t) {
                (Type::Never, t) => t,
                (all, Type::Never) => all,
                (all, t) if self.known(&all) == self.known(&t) => all,
                _ => Type::Unit,
            };
        }
        if sound {
            self.ask_arms(scrutinee, arms.iter().map(|a| (&a.pattern, a.span)).collect());
        }
        self.it.set(e, &all);
        all
    }

    /// A value as a statement. A hole in the place of statements gives nothing.
    fn alone(&mut self, e: &'p Expr) -> Type {
        match &e.kind {
            ExprKind::Match { scrutinee, arms } => self.match_alone(e, scrutinee, arms),
            ExprKind::Hole { ty: None, .. } => self.check(e, &Type::Unit, Why::Place),
            _ => self.synth(e),
        }
    }

    /// `for x in iter`: what `x` is.
    fn item_of(&mut self, iter: &'p Expr) -> Type {
        let t = self.synth(iter);
        match self.known(&t) {
            Type::List(item) | Type::Set(item) | Type::Array(item, _) => *item,
            Type::RangeOf(of) if matches!(*of, Type::Int(_)) => *of,
            Type::Never | Type::Error => Type::Error,
            Type::Var(_) => self.ambiguous(iter.span, "`for`"),
            other => {
                self.blame(iter);
                let text = self.text(&other);
                let mut d = Diag::error("E-TYPE-MISMATCH", iter.span, "`for` goes over a List, a Set or a range")
                    .with_expected("a List, a Set or a range", text);
                if let Type::Map(..) = other {
                    d = d.with_note("of a Map, over its `keys` or its `values`");
                }
                self.wrong(d)
            }
        }
    }

    // ---- places ----

    /// The type of a place that is written.
    pub(super) fn place(&mut self, place: &'p Place) -> Type {
        let errors = self.it.errors.len();
        let t = self.place_type(place, false);
        if self.it.errors.len() > errors
            && let PlaceRoot::Local { name, .. } = &place.root
        {
            self.blame_local(name);
        }
        t
    }

    /// An entry that a note names. That of a set is one of its items, which no statement writes into.
    pub(super) fn entry(&mut self, place: &'p Place) {
        self.place_type(place, true);
    }

    fn place_type(&mut self, place: &'p Place, is_named: bool) -> Type {
        let p = self.p;
        let mut t = match &place.root {
            PlaceRoot::State(s) => erase(p, &p.state(*s).ty, &[]),
            PlaceRoot::Local { name, .. } => match self.local(name) {
                Some(t) => t.clone(),
                None => return self.unsupported(place.span, format!("`{name}`, which has no value here")),
            },
            PlaceRoot::Device(d) => Type::Named(p.device(*d).ty, Vec::new()),
        };
        for step in &place.path {
            t = match (step, self.known(&t)) {
                (PlaceStep::Index(k), Type::Map(key, item)) => {
                    self.check(k, &key, Why::Key);
                    *item
                }
                (PlaceStep::Index(k), Type::List(item) | Type::Array(item, _)) => {
                    self.count(k, Why::Position);
                    *item
                }
                (PlaceStep::Index(k), Type::Set(item)) if is_named => {
                    self.check(k, &item, Why::Key);
                    *item
                }
                (PlaceStep::Index(k), Type::Error) => {
                    self.synth(k);
                    Type::Error
                }
                (PlaceStep::Index(k), other) => {
                    self.synth(k);
                    let d = Diag::error("E-TYPE-MISMATCH", place.span, format!("{} has no index", self.text(&other)))
                        .with_expected("a Map or a List", self.text(&other));
                    self.wrong(d)
                }
                (PlaceStep::Field(_), Type::Error) => Type::Error,
                (PlaceStep::Field(name), other) => self.field_place(&other, name, place.span),
            };
        }
        t
    }

    fn field_place(&mut self, t: &Type, name: &str, span: Span) -> Type {
        let text = self.text(t);
        if let Type::Named(ty, args) = t {
            match &self.p.ty(*ty).def {
                TypeDef::Record(fields) => {
                    if let Some((i, f)) = (0..).zip(fields).find(|(_, f)| f.name == name) {
                        self.it.typed.places.entry((span.file, span.lo)).or_default().push((*ty, i));
                        return erase(self.p, &f.ty, args);
                    }
                    let mut d = Diag::error("E-TYPE-MISMATCH", span, format!("{text} has no field `{name}`"));
                    if let Some(n) = spec_lang_ir::nearest(name, fields.iter().map(|f| &f.name)) {
                        let word = Span { lo: span.hi - u32::try_from(name.len()).unwrap_or(0), ..span };
                        if self.p.snippet(word) == name {
                            d = d.with_edit(word, n.clone());
                        }
                        d = d.with_note(format!("did you mean `{n}`?"));
                    }
                    return self.wrong(d);
                }
                TypeDef::Sum(_) => {
                    let d = Diag::error("E-TYPE-MISMATCH", span, format!("which variant of {text} it is may change"))
                        .with_note("write the whole value: `place = Variant(..)`");
                    return self.wrong(d);
                }
                TypeDef::Alias(_) | TypeDef::Rules(_) => {}
            }
        }
        self.wrong(
            Diag::error("E-TYPE-MISMATCH", span, format!("{text} has no field to write"))
                .with_expected("a record", text),
        )
    }

    /// `place.push(x)`, `place.insert(..)`, `place.remove(k)`: the rows of the type of the place.
    pub(super) fn mutate(&mut self, place: &'p Place, t: &Type, op: MutOp, args: Vec<&'p Expr>, span: Span) {
        let t = self.known(t);
        let name = match op {
            MutOp::Push => "push",
            MutOp::Insert => "insert",
            MutOp::Remove => "remove",
        };
        let row = head(&t).and_then(|h| self.p.core.members.get(h, name));
        let Some(params) = row.and_then(|sig| sig.params.as_ref()) else {
            args.into_iter().for_each(|x| {
                self.synth(x);
            });
            if t != Type::Error {
                let text = self.text(&t);
                let mut d = Diag::error("E-TYPE-MISMATCH", place.span, format!("{text} has no `{name}`"));
                if let PlaceRoot::Local { name, .. } = &place.root {
                    self.blame_local(name);
                }
                if let (Type::Map(..), MutOp::Insert | MutOp::Push) = (&t, op) {
                    d = d.with_note("an entry of a Map is written: `m[k] = v;`");
                }
                self.wrong(d);
            }
            return;
        };
        let types: Vec<TypeArg> = arguments(&t);
        for (i, x) in params.iter().enumerate() {
            match args.get(i) {
                Some(a) => {
                    let want = erase(self.p, &x.ty, &types);
                    if self.check(a, &want, Why::Argument { name: &x.name, of: name }) == Type::Error
                        && let PlaceRoot::Local { name, .. } = &place.root
                    {
                        self.blame_local(name);
                    }
                }
                None => {
                    self.wrong(Diag::error("E-TYPE-ARITY", span, format!("missing argument `{}`", x.name)));
                }
            }
        }
        if let Some(more) = args.get(params.len()) {
            self.synth(more);
            let text = format!("too many arguments: `{name}` takes {}", params.len());
            self.wrong(Diag::error("E-TYPE-ARITY", more.span, text));
        }
    }
}

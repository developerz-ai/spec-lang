//! Lowering statements, blocks, values and places.

use super::Lowerer;
use super::cx::{BodyKind, Cx, R};
use super::expr::looped;
use super::names::Named;
use super::pattern::sides_of;
use super::scope::Binding;
use crate::error::IrError;
use crate::expr::*;
use crate::ids::{DeclRef, RuleId};
use crate::name::Name;
use crate::names::NameTarget;
use crate::program::Mode;
use crate::ty::Ty;
use spec_lang_syntax::Span;
use spec_lang_syntax::ast::{self, ExprKind as AK, StmtKind as SK};

const SIDES: &str = "each side of `|` is an arm with the same value, so all bind the same names";

impl Lowerer {
    pub(crate) fn lower_block(&mut self, cx: &mut Cx, b: &ast::Block) -> R<Block> {
        let mark = cx.mark();
        let mut stmts = Vec::new();
        let mut result = Ok(());
        for (i, s) in b.stmts.iter().enumerate() {
            let at = |e: IrError| e.with_at(format!("stmt[{i}]"));
            let lowered = self.placed(at, |lw| {
                let lowered = lw.lower_stmt(cx, s);
                lw.or(lowered, Some(s.span), || Stmt { kind: StmtKind::Expr(Expr::wrong(s.span)), span: s.span })
            });
            match lowered {
                Ok(st) => stmts.push(st),
                Err(e) => {
                    result = Err(e);
                    break;
                }
            }
        }
        cx.pop_to(mark);
        result.map(|()| Block { stmts, span: b.span })
    }

    /// `value: expr ";" | block | match`, as an expression.
    pub(crate) fn lower_value(&mut self, cx: &mut Cx, v: &ast::Value) -> R<Expr> {
        match v {
            ast::Value::Expr(e) => self.lower_expr(cx, e),
            ast::Value::Block(b) => Ok(Expr::new(ExprKind::Block(self.lower_block(cx, b)?), b.span)),
            ast::Value::Match(m) => {
                let is = self.lower_match(cx, m);
                self.or(is, Some(m.scrutinee.span), || Expr::wrong(m.scrutinee.span))
            }
        }
    }

    fn lower_match(&mut self, cx: &mut Cx, m: &ast::Match) -> R<Expr> {
        let scrutinee = Box::new(self.lower_expr(cx, &m.scrutinee)?);
        let arms = self.lower_arms(cx, m, |lw, cx, value| lw.lower_value(cx, value))?;
        let arms = arms.into_iter().map(|(pattern, value, of, span)| Arm { pattern, value, of, span }).collect();
        Ok(Expr::new(ExprKind::Match { scrutinee, arms }, m.span))
    }

    /// A `match` with a `return` that leaves the declaration.
    fn lower_match_stmt(&mut self, cx: &mut Cx, m: &ast::Match, span: Span) -> R<Stmt> {
        let scrutinee = self.lower_expr(cx, &m.scrutinee)?;
        let arms = self.lower_arms(cx, m, |lw, cx, value| match value {
            ast::Value::Block(b) => lw.lower_block(cx, b),
            ast::Value::Match(m) => Ok(Block { stmts: vec![lw.lower_match_stmt(cx, m, m.span)?], span: m.span }),
            ast::Value::Expr(e) => Ok(Block { stmts: vec![lw.lower_expr_stmt(cx, e, e.span)?], span: e.span }),
        })?;
        let arms = arms.into_iter().map(|(pattern, body, of, span)| StmtArm { pattern, body, of, span }).collect();
        Ok(Stmt { kind: StmtKind::Match { scrutinee, arms }, span })
    }

    /// The arms of a `match`, each with what `value` makes of its value where the names of its pattern are in scope. A
    /// side of `0 | 1 => ..` is an arm by itself, with the value of both.
    fn lower_arms<T>(
        &mut self,
        cx: &mut Cx,
        m: &ast::Match,
        mut value: impl FnMut(&mut Self, &mut Cx, &ast::Value) -> R<T>,
    ) -> R<Vec<(Pattern, T, usize, Span)>> {
        let mut arms: Vec<(Pattern, T, usize, Span)> = Vec::new();
        let mut before = None;
        for (i, a) in m.arms.iter().enumerate() {
            let sides = sides_of(&a.pattern)?;
            let last = sides.len() - 1;
            let mut names: Option<Vec<(String, Span)>> = None;
            for (k, side) in sides.iter().enumerate() {
                let span = match k {
                    _ if last == 0 => a.span,
                    // What is put behind the last arm stands behind its value.
                    _ if k == last => Span { hi: a.span.hi, ..side.span },
                    _ => side.span,
                };
                if let (Some(at), Some((all, ..))) = (before, arms.last()) {
                    self.reachable(cx, span, at, all)?;
                }
                before = Some(side.span);
                let mark = cx.mark();
                let pattern = self.lower_pattern(cx, side, &mut Vec::new());
                let arm = pattern.and_then(|pattern| {
                    self.same_names(cx, mark, side.span, &mut names)?;
                    Ok((pattern, value(self, cx, &a.value)?, i, span))
                });
                cx.pop_to(mark);
                arms.push(arm?);
            }
        }
        Ok(arms)
    }

    /// Whether the side at `side` binds the `names` that the first one did, so that each of them is there in the value of
    /// the arm. A name is one local, whichever side gave it.
    fn same_names(&self, cx: &mut Cx, mark: usize, side: Span, names: &mut Option<Vec<(String, Span)>>) -> R<()> {
        let here: Vec<(String, Span)> = cx.locals[mark..].iter().map(|l| (l.name.clone(), l.bound)).collect();
        let Some(first) = names else {
            *names = Some(here);
            return Ok(());
        };
        let lacks = |of: &[(String, Span)], (name, _): &&(String, Span)| of.iter().all(|(n, _)| n != name);
        if let Some((name, at)) = here.iter().find(|n| lacks(first, n)) {
            let what = format!("only this side of `|` binds `{name}`");
            return Err(IrError::error("E-NAME-UNKNOWN", *at, what).with_note(SIDES));
        }
        if let Some((name, _)) = first.iter().find(|n| lacks(&here, n)) {
            let what = format!("this side of `|` does not bind `{name}`");
            return Err(IrError::error("E-NAME-UNKNOWN", side, what).with_note(SIDES));
        }
        for l in &mut cx.locals[mark..] {
            if let Some((_, bound)) = first.iter().find(|(n, _)| *n == l.name) {
                self.record(l.bound, NameTarget::Local(*bound));
                l.bound = *bound;
            }
        }
        Ok(())
    }

    /// `arm` runs for some value: the arm before it does not match every one.
    fn reachable(&self, cx: &Cx, arm: Span, before: Span, last: &Pattern) -> R<()> {
        let dead = |why: String| IrError::error("E-MATCH-DEAD", arm, format!("this arm never runs: {why}"));
        match last {
            Pattern::Wild => Err(dead("`_` matches every value".to_string())),
            Pattern::Bind(n, _) => {
                let d = dead(format!("`{n}` is a new name, which binds every value"));
                Err(match self.nearest_variant(cx, n) {
                    Some(v) => d.with_edit(before, v.clone()).with_note(format!("did you mean the variant `{v}`?")),
                    None => d,
                })
            }
            Pattern::Value(_)
            | Pattern::Variant { .. }
            | Pattern::Record { .. }
            | Pattern::Tuple(..)
            | Pattern::Range { .. }
            | Pattern::Failure { .. }
            | Pattern::Call { .. } => Ok(()),
        }
    }

    pub(crate) fn lower_stmt(&mut self, cx: &mut Cx, s: &ast::Stmt) -> R<Stmt> {
        let around = cx.stmt.replace(s.span);
        let out = self.stmt(cx, s);
        cx.stmt = around;
        out
    }

    fn stmt(&mut self, cx: &mut Cx, s: &ast::Stmt) -> R<Stmt> {
        let kind = match &s.kind {
            SK::Let { mutable, name, ty: ty_of, value } => {
                let value = self.lower_value(cx, value)?;
                let (mut ty, mut is_known) = (None, false);
                if let Some(t) = ty_of {
                    let got = self.lower_ty(cx.module, t);
                    is_known = got.is_ok();
                    // What is wrong in the value is told all the same, and nothing of what the name is used for.
                    let other = if is_known { Ty::Unit } else { self.unknown_ty() };
                    ty = Some(self.or(got, None, || other)?);
                }
                let is = self.bind_local(cx, &name.name, *mutable, name.span)?;
                if let Some(ty) = ty.as_ref().filter(|_| is_known) {
                    cx.type_last(ty);
                }
                StmtKind::Let { name: is, mutable: *mutable, ty, value }
            }
            SK::Return(v) => StmtKind::Return(match v {
                Some(v) => Some(self.lower_value(cx, v)?),
                None => None,
            }),
            SK::Assert(e) => StmtKind::Assert(self.lower_expr(cx, e)?),
            SK::Expr(e) => return self.lower_expr_stmt(cx, e, s.span),
            SK::Assign { place, value } => {
                let place = self.lower_place(cx, place).map_err(|e| no_place(place, e));
                let value = self.lower_value(cx, value)?;
                StmtKind::Assign { place: place?, value }
            }
            SK::For { var, iter, body } => {
                let around = cx.visits.len();
                let visit = looped(cx, iter, &var.name);
                let iter = self.lower_expr(cx, iter)?;
                let mark = cx.mark();
                cx.visits.extend(visit);
                let bound = self.bind_local(cx, &var.name, false, var.span);
                let body = bound.and_then(|is| Ok((is, self.lower_block(cx, body)?)));
                cx.visits.truncate(around);
                cx.pop_to(mark);
                let (var, body) = body?;
                StmtKind::For { var, iter, body }
            }
            SK::While { cond, body } => {
                let mark = cx.mark();
                // It is asked again each round, so what is put before the statement is not what it needs.
                let around = cx.stmt.take();
                let cond = self.lower_condition(cx, cond);
                cx.stmt = around;
                let cond = cond?;
                let body = self.lower_block(cx, body);
                cx.pop_to(mark);
                StmtKind::While { cond, body: body? }
            }
            SK::If(i) => return self.lower_if(cx, i),
            SK::Match(m) => {
                if returns(m) {
                    return self.lower_match_stmt(cx, m, s.span);
                }
                StmtKind::Expr(self.lower_match(cx, m)?)
            }
        };
        Ok(Stmt { kind, span: s.span })
    }

    fn lower_if(&mut self, cx: &mut Cx, i: &ast::IfStmt) -> R<Stmt> {
        let mark = cx.mark();
        let cond = self.lower_condition(cx, &i.cond)?;
        let then = self.lower_block(cx, &i.then);
        cx.pop_to(mark);
        let then = then?;
        let els = match &i.els {
            None => None,
            Some(ast::Else::Block(b)) => Some(self.lower_block(cx, b)?),
            Some(ast::Else::If(inner)) => {
                let s = self.lower_if(cx, inner)?;
                Some(Block { stmts: vec![s], span: inner.span })
            }
        };
        Ok(Stmt { kind: StmtKind::If { cond, then, els }, span: i.span })
    }

    fn lower_expr_stmt(&mut self, cx: &mut Cx, e: &ast::Expr, span: Span) -> R<Stmt> {
        if let AK::Arrow(subject, expected) = &e.kind {
            if cx.body != BodyKind::Test {
                let what = "`call -> value;` asks what the call answers, and only a test asks";
                return Err(IrError::error("E-TYPE-MISMATCH", e.span, what)
                    .with_note("it is a step of a test: `test t = { up() -> 1; }`"));
            }
            let subject = self.lower_expr(cx, subject)?;
            let expect = self.lower_expect(cx, expected)?;
            return Ok(Stmt { kind: StmtKind::Expect { subject, expect }, span });
        }
        if let AK::Call(callee, args) = &e.kind
            && let AK::Field(recv, m) = &callee.kind
        {
            let op = match m.name.as_str() {
                "push" => Some(MutOp::Push),
                "insert" => Some(MutOp::Insert),
                "remove" => Some(MutOp::Remove),
                _ => None,
            };
            // `board.remove(2)` is the rule `remove` of module `board`, `Seat.insert(row)` a part of a use of a kind: no
            // mutation.
            let of_place = self.module_of(cx, recv).is_none() && self.part_of(cx, recv, m).is_none();
            // Only the type of the place says whether `x.insert(1)` is the member of a program's type.
            if of_place && self.changes_place(&m.name) && self.is_place(cx, recv) {
                let place = self.lower_place(cx, recv)?;
                let mut out = Vec::new();
                for a in args {
                    let value = self.lower_arg(cx, &a.value)?;
                    out.push(Arg { name: a.name.as_ref().map(|n| n.name.clone()), value, span: a.span });
                }
                let kind = StmtKind::MemberCall { place, name: m.name.clone(), args: out };
                return Ok(Stmt { kind, span });
            }
            if let Some(op) = op
                && of_place
            {
                let place = self.lower_place(cx, recv)?;
                let args = self.lower_positional(cx, args)?;
                return Ok(Stmt { kind: StmtKind::Mutate { place, op, args }, span });
            }
        }
        Ok(Stmt { kind: StmtKind::Expr(self.lower_expr(cx, e)?), span })
    }

    /// What a step or a case expects: `fail E` or a value.
    pub(crate) fn lower_expect(&mut self, cx: &mut Cx, e: &ast::Expr) -> R<Expect> {
        match &e.kind {
            // The name alone asks for that error, whatever it carries.
            AK::Fail(x) => Ok(Expect::Fail(match self.error_at(cx, x) {
                Some(error) => Failure { error: error?, args: Args::positional(Vec::new()) },
                None => self.lower_failure(cx, x)?,
            })),
            _ => Ok(Expect::Value(self.lower_expr(cx, e)?)),
        }
    }

    /// Whether some type of the program has a member `name` that changes the value it is called on.
    fn changes_place(&self, name: &str) -> bool {
        let of = |r: RuleId| self.prog.rule(r).params.first().is_some_and(|x| x.mode == Mode::Mut);
        self.prog.members_named(name).any(|d| matches!(d, DeclRef::Rule(r) if of(r)))
    }

    /// A place that is written, or that a call changes.
    pub(super) fn lower_place(&mut self, cx: &mut Cx, e: &ast::Expr) -> R<Place> {
        self.place_of(cx, e, true)
    }

    /// A place that is read where it is: any local, any state.
    pub(super) fn lower_read(&mut self, cx: &mut Cx, e: &ast::Expr) -> R<Place> {
        self.place_of(cx, e, false)
    }

    fn place_of(&mut self, cx: &mut Cx, e: &ast::Expr, writes: bool) -> R<Place> {
        let whole = |root| Ok(Place { root, path: Vec::new(), span: e.span });
        let of_state = |it: &mut Self, cx: &Cx, st| {
            if writes { it.state_place(cx, st, e) } else { whole(PlaceRoot::State(st)) }
        };
        match &e.kind {
            AK::Name(n) => match self.resolve(cx, n, e.span) {
                Ok(Named::Local) if !writes => {
                    cx.reads(n, e.span);
                    whole(PlaceRoot::Local { name: cx.called(n, e.span), ty: None })
                }
                Ok(Named::Local) => match cx.place_root(n, e.span) {
                    Some(root) => {
                        cx.writes(n, e.span)?;
                        whole(root)
                    }
                    None => Err(self.unchanging(cx, n, e.span)),
                },
                Ok(Named::Bind(b)) if let Binding::Decl(DeclRef::State(st)) = self.scopes.as_value(b) => {
                    of_state(self, cx, st)
                }
                Ok(_) => Err(IrError::error("E-PLACE-ASSIGN", e.span, format!("`{n}` is not a place"))),
                Err(why) => {
                    let d = self.unresolved(cx, n, e.span, why);
                    // What is meant may be near; else nothing declares it yet.
                    let declared = if cx.body == BodyKind::Rule {
                        format!("what a rule changes is declared beside it: `state {n}: Int = 0;`")
                    } else {
                        format!("a local that changes is declared before: `var {n} = 0;`")
                    };
                    Err(if d.notes.is_empty() && d.edits.is_empty() { d.with_note(declared) } else { d })
                }
            },
            AK::Field(_, name) if let Some((d, _)) = self.register_named(cx, e) => {
                if cx.body != BodyKind::Test {
                    let what = format!("a register changes by an access: `{}.write(..)`", self.prog.snippet(e.span));
                    return Err(IrError::error("E-PLACE-ASSIGN", e.span, what));
                }
                let path = vec![PlaceStep::Field(Name::new(&name.name))];
                Ok(Place { root: PlaceRoot::Device(d), path, span: e.span })
            }
            AK::Field(recv, name) => {
                if let Some(Ok(Binding::Decl(DeclRef::State(st)))) = self.part_of(cx, recv, name) {
                    return of_state(self, cx, st);
                }
                if let Some(m) = self.module_of(cx, recv) {
                    let member = self.member(m, &name.name, name.span)?;
                    return match self.scopes.as_value(member) {
                        Binding::Decl(DeclRef::State(st)) => of_state(self, cx, st),
                        _ => Err(IrError::error("E-PLACE-ASSIGN", e.span, "not a place")),
                    };
                }
                let mut p = self.place_of(cx, recv, writes)?;
                p.path.push(PlaceStep::Field(Name::new(&name.name)));
                p.span = e.span;
                Ok(p)
            }
            AK::Index(recv, args) => {
                let key = self.one_key(cx, recv, args, e.span)?;
                let mut p = self.place_of(cx, recv, writes)?;
                p.path.push(PlaceStep::Index(self.lower_expr(cx, &key.value)?));
                p.span = e.span;
                Ok(p)
            }
            _ => Err(IrError::error(
                "E-PLACE-ASSIGN",
                e.span,
                "not a place: a `var` or a `state`, then fields and indexes",
            )),
        }
    }

    /// A local that no statement changes: a `let` can be a `var`, what a caller, a `for` or a pattern gives is copied.
    fn unchanging(&self, cx: &Cx, name: &str, at: Span) -> IrError {
        let kind = cx.local(name, at).map(|l| l.bound).and_then(|word| {
            let before = self.prog.sources.get(word.file)?.text.get(..word.lo as usize)?.trim_end();
            let lo = u32::try_from(before.strip_suffix("let")?.len()).ok()?;
            Some(Span::new(word.file, lo, lo + 3))
        });
        match kind {
            Some(kind) => {
                IrError::error("E-PLACE-ASSIGN", at, format!("`{name}` is a `let`: only a `var` or a `state` changes"))
                    .with_edit(kind, "var")
            }
            None => IrError::error(
                "E-PLACE-ASSIGN",
                at,
                format!("`{name}` is given here: only a `var` or a `state` changes"),
            )
            .with_note(format!("a copy can change: `var now = {name};`")),
        }
    }

    fn state_place(&self, cx: &Cx, st: crate::ids::StateId, e: &ast::Expr) -> R<Place> {
        let owner = self.prog.state(st).info.module;
        if cx.body != BodyKind::Rule || owner != cx.module {
            let name = self.prog.qualified(&self.prog.state(st).info);
            return Err(IrError::error(
                "E-STATE-FOREIGN",
                e.span,
                format!("state {name} is written only by rules of {}", self.prog.module(owner).name),
            )
            .with_note(if cx.body == BodyKind::Fn {
                "a `fn` gives an answer and changes nothing: what changes a state is a `rule`".to_string()
            } else if cx.body == BodyKind::Test {
                format!(
                    "a test begins with a value of it by `@given({} -> ..)`, and changes it by a call",
                    self.prog.state(st).info.name
                )
            } else if cx.body == BodyKind::Arm {
                "a pretend stands for what is outside of the program: what it remembers is its own, `(kept: mut Int = 0)`"
                    .to_string()
            } else if owner == cx.module {
                "here it is read: call a rule that writes it".to_string()
            } else {
                format!(
                    "so its laws hold whoever calls: call a rule of {} here, or write one there",
                    self.prog.module(owner).name
                )
            }));
        }
        Ok(Place { root: PlaceRoot::State(st), path: Vec::new(), span: e.span })
    }
}

/// Whether a `return` leaves the statement `match` from one of its arms. One inside a lambda or a value of its own
/// leaves only that.
fn returns(m: &ast::Match) -> bool {
    fn block(b: &ast::Block) -> bool {
        b.stmts.iter().any(|s| match &s.kind {
            SK::Return(_) => true,
            SK::Match(m) => returns(m),
            SK::For { body, .. } | SK::While { body, .. } => block(body),
            SK::If(i) => branch(i),
            _ => false,
        })
    }
    fn branch(i: &ast::IfStmt) -> bool {
        block(&i.then)
            || match &i.els {
                Some(ast::Else::Block(b)) => block(b),
                Some(ast::Else::If(i)) => branch(i),
                None => false,
            }
    }
    m.arms.iter().any(|a| match &a.value {
        ast::Value::Block(b) => block(b),
        ast::Value::Match(m) => returns(m),
        ast::Value::Expr(_) => false,
    })
}

/// `x = 1;` of Python, where `x` is new: a name says how it begins.
fn no_place(place: &ast::Expr, e: IrError) -> IrError {
    let is_new = e.code == "E-NAME-UNKNOWN" && e.edits.is_empty() && place.as_name().is_some();
    if !is_new {
        return e;
    }
    e.with_edit(Span { hi: place.span.lo, ..place.span }, "let ")
        .with_note("a new name begins with `let`, or with `var` when it changes")
}

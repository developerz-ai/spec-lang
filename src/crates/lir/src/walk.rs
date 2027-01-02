//! Walks over LIR trees, in source order: every expression, every statement, and what a piece of a body says of its
//! locals and of how it ends.

use crate::node::*;
use crate::program::{CheckWhat, Contract, Field, Func, Given, Guard, Lir, Param, Rule, TypeDecl, TypeDef};
use crate::ty::LTy;
use std::collections::BTreeSet;

/// A piece of a body: what a question about locals is asked of.
#[derive(Clone, Copy, Debug)]
pub enum Piece<'a> {
    Expr(&'a Expr),
    /// Statements from some point of a block to its end.
    Stmts(&'a [Stmt]),
}

impl<'a> From<&'a Expr> for Piece<'a> {
    fn from(e: &'a Expr) -> Self {
        Piece::Expr(e)
    }
}
impl<'a> From<&'a [Stmt]> for Piece<'a> {
    fn from(s: &'a [Stmt]) -> Self {
        Piece::Stmts(s)
    }
}
impl<'a> From<&'a Block> for Piece<'a> {
    fn from(b: &'a Block) -> Self {
        Piece::Stmts(&b.stmts)
    }
}
impl<'a> From<&'a LambdaBody> for Piece<'a> {
    fn from(b: &'a LambdaBody) -> Self {
        match b {
            LambdaBody::Expr(e) => Piece::Expr(e),
            LambdaBody::Block(b) => Piece::Stmts(&b.stmts),
        }
    }
}

// ---- expressions and statements ----

/// What stands directly inside an expression.
enum Child<'a> {
    Expr(&'a Expr),
    Pat(&'a Pat),
    Arm(&'a Arm),
    Lambda(&'a Lambda),
    Block(&'a Block),
}

fn children<'a>(e: &'a Expr, f: &mut dyn FnMut(Child<'a>)) {
    match &e.kind {
        ExprKind::Unit
        | ExprKind::Bool(_)
        | ExprKind::Int(_)
        | ExprKind::Float(_)
        | ExprKind::Text(_)
        | ExprKind::Bytes(_)
        | ExprKind::Local(_)
        | ExprKind::Const(_)
        | ExprKind::State(_)
        | ExprKind::Variant { .. }
        | ExprKind::None
        | ExprKind::EffectRead { .. }
        | ExprKind::Hole(_) => {}
        ExprKind::Interp(parts) => {
            for p in parts {
                match p {
                    Part::Lit(_) => {}
                    Part::Show(x) => f(Child::Expr(x)),
                }
            }
        }
        ExprKind::Some(x)
        | ExprKind::TryCall(x)
        | ExprKind::Cast(x)
        | ExprKind::ToData(x)
        | ExprKind::Project { value: x, .. }
        | ExprKind::Step { call: x, .. }
        | ExprKind::Await { start: x, .. }
        | ExprKind::Look { value: x, .. }
        | ExprKind::FromData { value: x, .. } => f(Child::Expr(x)),
        ExprKind::Construct { args, .. }
        | ExprKind::CallFn { args, .. }
        | ExprKind::CallRule { args, .. }
        | ExprKind::Emit { args, .. }
        | ExprKind::Start { args, .. } => args.iter().flatten().for_each(|a| f(Child::Expr(a))),
        ExprKind::Effect { args, .. }
        | ExprKind::Prim { args, .. }
        | ExprKind::Fail { args, .. }
        | ExprKind::All { branches: args, .. }
        | ExprKind::Engine { args, .. }
        | ExprKind::Tuple(args)
        | ExprKind::List(args)
        | ExprKind::SetOf(args) => args.iter().for_each(|a| f(Child::Expr(a))),
        ExprKind::Lambda(l) => f(Child::Lambda(l)),
        ExprKind::CallLambda { callee, args } => {
            f(Child::Expr(callee));
            args.iter().for_each(|a| f(Child::Expr(a)));
        }
        ExprKind::Field { recv, .. }
        | ExprKind::VariantField { recv, .. }
        | ExprKind::WorldState { recv, .. }
        | ExprKind::EventArg { recv, .. } => f(Child::Expr(recv)),
        ExprKind::With { recv, changes, .. } => {
            f(Child::Expr(recv));
            changes.iter().for_each(|(_, x)| f(Child::Expr(x)));
        }
        ExprKind::Is { value, pat } => {
            f(Child::Expr(value));
            f(Child::Pat(pat));
        }
        ExprKind::If { cond, then, els } => [cond, then, els].into_iter().for_each(|x| f(Child::Expr(x))),
        ExprKind::Logic { left, right, .. } => [left, right].into_iter().for_each(|x| f(Child::Expr(x))),
        ExprKind::Compare { first, links } => {
            f(Child::Expr(first));
            links.iter().for_each(|(_, x)| f(Child::Expr(x)));
        }
        ExprKind::Else { value, fallback, .. } => [value, fallback].into_iter().for_each(|x| f(Child::Expr(x))),
        ExprKind::Match { scrutinee, arms } => {
            f(Child::Expr(scrutinee));
            arms.iter().for_each(|a| f(Child::Arm(a)));
        }
        ExprKind::Block(b) => f(Child::Block(b)),
        ExprKind::MapOf(pairs) => pairs.iter().flat_map(|(k, v)| [k, v]).for_each(|x| f(Child::Expr(x))),
        ExprKind::Range { lo, hi, .. } => [lo, hi].into_iter().for_each(|x| f(Child::Expr(x))),
        ExprKind::Race { branches, timeout, .. } => {
            timeout.iter().for_each(|x| f(Child::Expr(x)));
            branches.iter().for_each(|x| f(Child::Expr(x)));
        }
        ExprKind::Liveness { trace, here, within, pred } => {
            f(Child::Expr(trace));
            here.iter().chain(within).for_each(|x| f(Child::Expr(x)));
            f(Child::Expr(pred));
        }
        ExprKind::Iter { source, stages, sink } => {
            f(Child::Expr(source));
            stages.iter().map(Stage::expr).chain(sink.exprs()).for_each(|x| f(Child::Expr(x)));
        }
    }
}

/// `e` and every expression inside it, lambdas and blocks included.
pub fn exprs<'a>(e: &'a Expr, f: &mut dyn FnMut(&'a Expr)) {
    f(e);
    children(e, &mut |c| match c {
        Child::Expr(x) => exprs(x, f),
        Child::Pat(p) => pat_exprs(p, f),
        Child::Arm(a) => {
            pat_exprs(&a.pat, f);
            exprs(&a.value, f);
        }
        Child::Lambda(l) => match &l.body {
            LambdaBody::Expr(x) => exprs(x, f),
            LambdaBody::Block(b) => block_exprs(b, f),
        },
        Child::Block(b) => block_exprs(b, f),
    });
}

/// The expressions `e` evaluates itself, one level down: its arguments, its patterns' values, every arm. Not what is
/// in a lambda, which making it does not run, nor in a block, which has statements.
pub fn operands<'a>(e: &'a Expr, f: &mut dyn FnMut(&'a Expr)) {
    children(e, &mut |c| match c {
        Child::Expr(x) => f(x),
        Child::Pat(p) => pat_values(p).for_each(&mut *f),
        Child::Arm(a) => {
            pat_values(&a.pat).for_each(&mut *f);
            f(&a.value);
        }
        Child::Lambda(_) | Child::Block(_) => {}
    });
}

/// Every expression of every statement of a block.
pub fn block_exprs<'a>(b: &'a Block, f: &mut dyn FnMut(&'a Expr)) {
    b.stmts.iter().for_each(|s| stmt_exprs(s, f));
}

/// Every expression of one statement, its nested blocks included.
pub fn stmt_exprs<'a>(s: &'a Stmt, f: &mut dyn FnMut(&'a Expr)) {
    match &s.kind {
        StmtKind::Let { value, .. } => exprs(value, f),
        StmtKind::Assign { place, value } => {
            place_exprs(place, f);
            exprs(value, f);
        }
        StmtKind::Mutate { place, args, was, .. } => {
            place_exprs(place, f);
            args.iter().for_each(|a| exprs(a, f));
            was.iter().for_each(|x| exprs(&x.read, f));
        }
        StmtKind::Expr(e) | StmtKind::Assert(e) => exprs(e, f),
        StmtKind::Return(v) => v.iter().for_each(|e| exprs(e, f)),
        StmtKind::For { iter, body, .. } => {
            exprs(iter, f);
            block_exprs(body, f);
        }
        StmtKind::While { cond, body } => {
            exprs(cond, f);
            block_exprs(body, f);
        }
        StmtKind::If { cond, then, els } => {
            exprs(cond, f);
            block_exprs(then, f);
            els.iter().for_each(|b| block_exprs(b, f));
        }
        StmtKind::Match { scrutinee, arms } => {
            exprs(scrutinee, f);
            for a in arms {
                pat_exprs(&a.pat, f);
                block_exprs(&a.body, f);
            }
        }
        StmtKind::Expect { subject, expect } => {
            exprs(subject, f);
            expected_exprs(expect, f);
        }
    }
}

fn expected_exprs<'a>(e: &'a Expected, f: &mut dyn FnMut(&'a Expr)) {
    match e {
        Expected::Value(x) => exprs(x, f),
        Expected::Fail { args, .. } => args.iter().for_each(|a| exprs(a, f)),
    }
}

fn pat_exprs<'a>(p: &'a Pat, f: &mut dyn FnMut(&'a Expr)) {
    pat_values(p).for_each(|v| exprs(v, f));
}

/// The values a pattern compares with, in order.
pub fn pat_values(p: &Pat) -> impl Iterator<Item = &Expr> {
    p.steps
        .iter()
        .flat_map(|s| match s {
            PatStep::Equals { value, .. } => [Some(value), None],
            PatStep::Within { lo, hi, .. } => [Some(lo), Some(hi)],
            PatStep::Tag { .. }
            | PatStep::Event { .. }
            | PatStep::Error { .. }
            | PatStep::Never
            | PatStep::Bind { .. } => [None, None],
        })
        .flatten()
}

fn place_exprs<'a>(p: &'a Place, f: &mut dyn FnMut(&'a Expr)) {
    keys(p).for_each(|k| exprs(k, f));
}

/// The keys of a place's path, in order.
pub fn keys(p: &Place) -> impl Iterator<Item = &Expr> {
    p.path.iter().filter_map(|s| match s {
        PlaceStep::Field { .. } => None,
        PlaceStep::MapKey(k) | PlaceStep::ListIndex(k) | PlaceStep::ArrayIndex(k) => Some(k),
    })
}

/// Every statement of a piece: those of nested blocks, of lambdas and of blocks used as values too.
pub fn stmts<'a>(p: impl Into<Piece<'a>>, f: &mut dyn FnMut(&'a Stmt)) {
    match p.into() {
        Piece::Expr(e) => exprs(e, &mut |x| block_stmts(x, f)),
        Piece::Stmts(list) => {
            own_stmts(list, f);
            list.iter().for_each(|s| stmt_exprs(s, &mut |x| block_stmts(x, f)));
        }
    }
}

/// The statements of the block `x` is, if it is one; the caller walks into expressions.
pub(crate) fn block_stmts<'a>(x: &'a Expr, f: &mut dyn FnMut(&'a Stmt)) {
    match &x.kind {
        ExprKind::Block(b) => own_stmts(&b.stmts, f),
        ExprKind::Lambda(l) => match &l.body {
            LambdaBody::Block(b) => own_stmts(&b.stmts, f),
            LambdaBody::Expr(_) => {}
        },
        // Any other holds expressions, not statements.
        _ => {}
    }
}

/// These statements and those of the `if`, `match`, `for` and `while` among them.
pub(crate) fn own_stmts<'a>(list: &'a [Stmt], f: &mut dyn FnMut(&'a Stmt)) {
    for s in list {
        f(s);
        nested(s).into_iter().for_each(|b| own_stmts(&b.stmts, f));
    }
}

/// The blocks of an `if`, a `match`, a `for` or a `while`.
pub(crate) fn nested(s: &Stmt) -> Vec<&Block> {
    match &s.kind {
        StmtKind::For { body, .. } | StmtKind::While { body, .. } => vec![body],
        StmtKind::If { then, els, .. } => std::iter::once(then).chain(els).collect(),
        StmtKind::Match { arms, .. } => arms.iter().map(|a| &a.body).collect(),
        StmtKind::Let { .. }
        | StmtKind::Assign { .. }
        | StmtKind::Mutate { .. }
        | StmtKind::Expr(_)
        | StmtKind::Return(_)
        | StmtKind::Assert(_)
        | StmtKind::Expect { .. } => Vec::new(),
    }
}

// ---- the whole program ----

fn param_exprs<'a>(ps: &'a [Param], f: &mut dyn FnMut(&'a Expr)) {
    ps.iter().filter_map(|p| p.default.as_ref()).for_each(|e| exprs(e, f));
}

fn contract_exprs<'a>(cs: &'a [Contract], f: &mut dyn FnMut(&'a Expr)) {
    cs.iter().for_each(|c| exprs(&c.cond, f));
}

fn guard_exprs<'a>(gs: &'a [Guard], f: &mut dyn FnMut(&'a Expr)) {
    for g in gs {
        exprs(&g.cond, f);
        g.error.args.iter().for_each(|a| exprs(a, f));
    }
}

/// Every expression of a `fn`: its body, and what runs around it.
pub fn fn_exprs<'a>(d: &'a Func, f: &mut dyn FnMut(&'a Expr)) {
    param_exprs(&d.params, f);
    guard_exprs(&d.guards, f);
    contract_exprs(&d.pre, f);
    d.olds.iter().for_each(|(_, e)| exprs(e, f));
    d.body.expr().into_iter().for_each(|e| exprs(e, f));
    contract_exprs(&d.post, f);
}

/// The same of a rule.
pub fn rule_exprs<'a>(d: &'a Rule, f: &mut dyn FnMut(&'a Expr)) {
    param_exprs(&d.params, f);
    guard_exprs(&d.guards, f);
    d.replay.iter().for_each(|r| exprs(&r.key, f));
    contract_exprs(&d.pre, f);
    d.olds.iter().for_each(|(_, e)| exprs(e, f));
    d.body.expr().into_iter().for_each(|e| exprs(e, f));
    contract_exprs(&d.post, f);
}

/// Every expression that stands in a type: what a field is where nobody says it.
pub fn type_exprs<'a>(t: &'a TypeDecl, f: &mut dyn FnMut(&'a Expr)) {
    let mut fields = |fs: &'a [Field]| fs.iter().filter_map(|x| x.default.as_ref()).for_each(|e| exprs(e, f));
    match &t.def {
        TypeDef::Record { fields: fs } => fields(fs),
        TypeDef::Sum { variants } => variants.iter().for_each(|v| fields(&v.fields)),
        TypeDef::Alias { .. } | TypeDef::RuleSet { .. } | TypeDef::Template => {}
    }
}

/// Every expression of a program: of its declarations, its checks and its handlers' pretends.
pub fn program_exprs<'a>(lir: &'a Lir, f: &mut dyn FnMut(&'a Expr)) {
    lir.types.iter().for_each(|t| type_exprs(t, f));
    lir.claims.iter().for_each(|c| exprs(&c.body, f));
    lir.consts.iter().for_each(|c| exprs(&c.value, f));
    lir.states.iter().filter_map(|s| s.init.as_ref()).for_each(|e| exprs(e, f));
    lir.fns.iter().for_each(|d| fn_exprs(d, f));
    lir.rules.iter().for_each(|d| rule_exprs(d, f));
    lir.events.iter().for_each(|e| param_exprs(&e.params, f));
    for h in &lir.handlers {
        h.ops.iter().filter_map(|o| o.params.as_ref()).for_each(|ps| param_exprs(ps, f));
    }
    for p in &lir.pretends {
        param_exprs(&p.config, f);
        param_exprs(&p.state, f);
        p.arms.iter().flatten().for_each(|a| exprs(&a.body, f));
    }
    check_exprs(lir, f);
}

/// Those of its tests, laws and rows of examples.
pub fn check_exprs<'a>(lir: &'a Lir, f: &mut dyn FnMut(&'a Expr)) {
    for t in &lir.tests {
        param_exprs(&t.params, f);
        given_exprs(&t.given, f);
        block_exprs(&t.body, f);
    }
    for l in &lir.laws {
        param_exprs(&l.params, f);
        given_exprs(&l.given, f);
        exprs(&l.body, f);
    }
    for c in &lir.checks {
        match &c.what {
            CheckWhat::Case { args, expect, .. } => {
                args.iter().flatten().for_each(|e| exprs(e, f));
                expected_exprs(expect, f);
            }
            CheckWhat::Test(_) | CheckWhat::Property(_) | CheckWhat::Law(_) => {}
        }
    }
}

fn given_exprs<'a>(given: &'a [Given], f: &mut dyn FnMut(&'a Expr)) {
    for g in given {
        match g {
            Given::Place { place, value } => {
                place_exprs(place, f);
                exprs(value, f);
            }
            Given::Test(_) => {}
            Given::Do(call) | Given::Join { call, .. } => exprs(call, f),
            Given::Install { args, .. } => args.iter().flatten().for_each(|a| exprs(a, f)),
        }
    }
}

// ---- locals ----

/// The locals a piece uses and does not bind itself, by source name. A lambda copies what it captures when it is
/// made, so what its body does to a captured local is a read here, never a write.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Locals {
    pub read: BTreeSet<String>,
    /// Assigned or changed in place; also in `read` when the old value matters (`xs.push(1)`, `p.x = 2`).
    pub written: BTreeSet<String>,
}

/// The locals of a piece that come from outside it. Asked of the statements after a `var`, it says whether that
/// `var` is ever assigned, whatever a nested block calls its own locals.
pub fn locals<'a>(p: impl Into<Piece<'a>>) -> Locals {
    let mut free = Free::default();
    match p.into() {
        Piece::Expr(e) => free.expr(e),
        Piece::Stmts(s) => free.scoped(|f| s.iter().for_each(|s| f.stmt(s))),
    }
    free.found
}

/// Every local some statement of the piece assigns, the piece's own and its lambdas' included, by source name.
pub fn assigned<'a>(p: impl Into<Piece<'a>>) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    stmts(p, &mut |s| match &s.kind {
        StmtKind::Assign { place, .. } | StmtKind::Mutate { place, .. } => match &place.root {
            PlaceRoot::Local(n) => {
                out.insert(n.clone());
            }
            PlaceRoot::State(_) => {}
        },
        StmtKind::Let { .. }
        | StmtKind::Expr(_)
        | StmtKind::Return(_)
        | StmtKind::Assert(_)
        | StmtKind::For { .. }
        | StmtKind::While { .. }
        | StmtKind::If { .. }
        | StmtKind::Match { .. }
        | StmtKind::Expect { .. } => {}
    });
    out
}

/// Whether the piece reads or writes the outer local `name`.
pub fn mentions<'a>(p: impl Into<Piece<'a>>, name: &str) -> bool {
    let l = locals(p);
    l.read.contains(name) || l.written.contains(name)
}

/// Finds free locals: a stack of the names in scope, and what was used while not in it.
#[derive(Default)]
struct Free<'a> {
    bound: Vec<&'a str>,
    found: Locals,
}

impl<'a> Free<'a> {
    fn scoped(&mut self, f: impl FnOnce(&mut Self)) {
        let mark = self.bound.len();
        f(self);
        self.bound.truncate(mark);
    }

    fn read(&mut self, n: &str) {
        if !self.bound.contains(&n) {
            self.found.read.insert(n.to_string());
        }
    }

    fn write(&mut self, n: &str) {
        if !self.bound.contains(&n) {
            self.found.written.insert(n.to_string());
        }
    }

    fn expr(&mut self, e: &'a Expr) {
        if let ExprKind::Local(n) = &e.kind {
            self.read(n);
        }
        // An `Is` binds for the rest of its pattern only.
        self.scoped(|me| {
            children(e, &mut |c| match c {
                Child::Expr(x) => me.expr(x),
                Child::Pat(p) => me.pat(p),
                Child::Arm(a) => me.scoped(|me| {
                    me.pat(&a.pat);
                    me.expr(&a.value);
                }),
                Child::Lambda(l) => me.lambda(l),
                Child::Block(b) => me.block(b),
            });
        });
    }

    fn lambda(&mut self, l: &'a Lambda) {
        let outer = std::mem::take(&mut self.found.written);
        self.scoped(|me| {
            me.bound.extend(l.params.iter().map(|(n, _)| n.as_str()));
            match &l.body {
                LambdaBody::Expr(x) => me.expr(x),
                LambdaBody::Block(b) => me.block(b),
            }
        });
        let captured = std::mem::replace(&mut self.found.written, outer);
        self.found.read.extend(captured);
    }

    fn pat(&mut self, p: &'a Pat) {
        for s in &p.steps {
            match s {
                PatStep::Equals { value, .. } => self.expr(value),
                PatStep::Within { lo, hi, .. } => {
                    self.expr(lo);
                    self.expr(hi);
                }
                PatStep::Bind { name, .. } => self.bound.push(name),
                PatStep::Tag { .. } | PatStep::Event { .. } | PatStep::Error { .. } | PatStep::Never => {}
            }
        }
    }

    fn block(&mut self, b: &'a Block) {
        self.scoped(|me| b.stmts.iter().for_each(|s| me.stmt(s)));
    }

    fn place(&mut self, p: &'a Place, old_value: bool) {
        keys(p).for_each(|k| self.expr(k));
        match &p.root {
            PlaceRoot::Local(n) => {
                if old_value || !p.path.is_empty() {
                    self.read(n);
                }
                self.write(n);
            }
            PlaceRoot::State(_) => {}
        }
    }

    fn stmt(&mut self, s: &'a Stmt) {
        match &s.kind {
            StmtKind::Let { name, value, .. } => {
                self.expr(value);
                self.bound.push(name);
            }
            StmtKind::Assign { place, value } => {
                self.expr(value);
                self.place(place, false);
            }
            StmtKind::Mutate { place, args, was, .. } => {
                args.iter().for_each(|a| self.expr(a));
                self.place(place, true);
                if let Some(was) = was {
                    self.expr(&was.read);
                    self.bound.push(&was.name);
                }
            }
            StmtKind::Expr(e) | StmtKind::Assert(e) => self.expr(e),
            StmtKind::Return(v) => v.iter().for_each(|e| self.expr(e)),
            StmtKind::For { var, iter, body, .. } => {
                self.expr(iter);
                self.scoped(|me| {
                    me.bound.push(var);
                    me.block(body);
                });
            }
            StmtKind::While { cond, body } => {
                self.expr(cond);
                self.block(body);
            }
            StmtKind::If { cond, then, els } => {
                self.expr(cond);
                self.block(then);
                els.iter().for_each(|b| self.block(b));
            }
            StmtKind::Match { scrutinee, arms } => {
                self.expr(scrutinee);
                for a in arms {
                    self.scoped(|me| {
                        me.pat(&a.pat);
                        me.block(&a.body);
                    });
                }
            }
            StmtKind::Expect { subject, expect } => {
                self.expr(subject);
                match expect {
                    Expected::Value(x) => self.expr(x),
                    Expected::Fail { args, .. } => args.iter().for_each(|a| self.expr(a)),
                }
            }
        }
    }
}

// ---- how statements end ----

/// Whether running the statements never reaches their end: a `return`, a failure or a hole on every path. A `while`
/// counts as ending, whatever its condition.
pub fn diverges(list: &[Stmt]) -> bool {
    list.iter().any(|s| match &s.kind {
        StmtKind::Return(_) => true,
        StmtKind::If { cond, then, els } => {
            never(cond) || diverges(&then.stmts) && els.as_ref().is_some_and(|b| diverges(&b.stmts))
        }
        StmtKind::Match { scrutinee, arms } => {
            never(scrutinee) || !arms.is_empty() && arms.iter().all(|a| diverges(&a.body.stmts))
        }
        StmtKind::Let { value, .. } | StmtKind::Assign { value, .. } => never(value),
        StmtKind::Expr(e) | StmtKind::Assert(e) => never(e),
        StmtKind::Mutate { args, .. } => args.iter().any(never),
        StmtKind::For { iter, .. } => never(iter),
        StmtKind::While { cond, .. } => never(cond),
        // Its subject may fail and the step still pass.
        StmtKind::Expect { .. } => false,
    })
}

fn never(e: &Expr) -> bool {
    e.ty == LTy::Never
}

/// Whether a `return` is among the statements or in their `if`, `match`, `for` or `while`: one that leaves the block they
/// belong to. A `return` in a block used as a value or in a lambda leaves only that.
pub fn returns(list: &[Stmt]) -> bool {
    let mut found = false;
    own_stmts(list, &mut |s| found |= matches!(s.kind, StmtKind::Return(_)));
    found
}
